//! DNS resolution and thread-safe resolution caching.

use std::collections::HashMap;
use std::net::{SocketAddr, ToSocketAddrs};
use std::sync::RwLock;
use std::time::{Duration, Instant};

/// Default time-to-live for DNS cache entries (5 minutes).
const DEFAULT_DNS_TTL: Duration = Duration::from_secs(300);

/// Maximum number of DNS cache entries.
const MAX_DNS_CACHE_ENTRIES: usize = 512;

/// Default timeout for a single DNS lookup (prevents UI hangs on dead DNS).
pub const DNS_LOOKUP_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Clone)]
struct InflightSignal {
    sync_notify: std::sync::Arc<(std::sync::Mutex<bool>, std::sync::Condvar)>,
    async_notify: std::sync::Arc<tokio::sync::Notify>,
}

impl InflightSignal {
    fn new() -> Self {
        Self {
            sync_notify: std::sync::Arc::new((
                std::sync::Mutex::new(false),
                std::sync::Condvar::new(),
            )),
            async_notify: std::sync::Arc::new(tokio::sync::Notify::new()),
        }
    }

    fn notify_all(&self) {
        if let Ok(mut done) = self.sync_notify.0.lock() {
            *done = true;
            self.sync_notify.1.notify_all();
        }
        self.async_notify.notify_waiters();
    }
}

/// RAII cleanup guard for in-flight DNS requests that ensures waiting threads are
/// notified and cleaned up even in the event of error or panic.
struct InflightGuard<'a> {
    inflight: &'a std::sync::Mutex<HashMap<String, InflightSignal>>,
    key: String,
    signal: InflightSignal,
}

impl<'a> Drop for InflightGuard<'a> {
    fn drop(&mut self) {
        if let Ok(mut map) = self.inflight.lock() {
            map.remove(&self.key);
        }
        self.signal.notify_all();
    }
}

/// A thread-safe in-memory cache for DNS lookups.
pub struct DnsCache {
    entries: RwLock<HashMap<String, (Vec<SocketAddr>, Instant)>>,
    ttl: Duration,
    /// Hosts with a lookup currently in flight (singleflight dedup with event notifications).
    inflight: std::sync::Mutex<HashMap<String, InflightSignal>>,
}

impl Default for DnsCache {
    fn default() -> Self {
        Self::new()
    }
}

impl DnsCache {
    /// Creates a new DNS cache with default 5-minute TTL.
    pub fn new() -> Self {
        Self {
            entries: RwLock::new(HashMap::new()),
            ttl: DEFAULT_DNS_TTL,
            inflight: std::sync::Mutex::new(HashMap::new()),
        }
    }

    /// Checks the cache for fresh resolution results.
    fn get_cached(&self, cache_key: &str) -> Option<Vec<SocketAddr>> {
        if let Ok(guard) = self.entries.read()
            && let Some((addrs, timestamp)) = guard.get(cache_key)
            && timestamp.elapsed() < self.ttl
        {
            Some(addrs.clone())
        } else {
            None
        }
    }

    /// Stores fresh resolution results in the cache with bounded eviction.
    fn store_cached(&self, cache_key: String, addrs: Vec<SocketAddr>) {
        if let Ok(mut guard) = self.entries.write() {
            if guard.len() >= MAX_DNS_CACHE_ENTRIES {
                let ttl = self.ttl;
                guard.retain(|_, (_, ts)| ts.elapsed() < ttl);
            }
            if guard.len() >= MAX_DNS_CACHE_ENTRIES {
                // Batch-evict the oldest 10% of entries to avoid O(n) scan on every insert.
                let to_evict = (MAX_DNS_CACHE_ENTRIES / 10).max(1);
                let mut entries_by_age: Vec<(String, Instant)> =
                    guard.iter().map(|(k, (_, ts))| (k.clone(), *ts)).collect();
                entries_by_age.sort_by_key(|(_, ts)| *ts);
                for (k, _) in entries_by_age.into_iter().take(to_evict) {
                    guard.remove(&k);
                }
            }
            guard.insert(cache_key, (addrs, Instant::now()));
        }
    }

    /// Raw blocking resolution running with timeout.
    fn resolve_raw_timeout(
        &self,
        host: &str,
        port: u16,
        timeout: Duration,
    ) -> Result<Vec<SocketAddr>, String> {
        let cache_key = format!("{host}:{port}");
        // If a Tokio runtime is active on the current thread, execute via spawn_blocking with timeout
        // to avoid unconstrained OS thread leakage upon lookup timeout.
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            let host_port = cache_key.clone();
            let host_name = host.to_string();
            let result = std::thread::scope(|s| {
                let join_handle = s.spawn(move || {
                    handle.block_on(async move {
                        tokio::time::timeout(timeout, async move {
                            tokio::task::spawn_blocking(move || {
                                let mut last_err = None;
                                for attempt in 0..3 {
                                    match host_port.to_socket_addrs() {
                                        Ok(iter) => {
                                            let mut addrs: Vec<SocketAddr> = iter.collect();
                                            addrs.sort_by_key(
                                                |addr| if addr.is_ipv4() { 0 } else { 1 },
                                            );
                                            if !addrs.is_empty() {
                                                return Ok(addrs);
                                            }
                                        }
                                        Err(e) => {
                                            let msg = e.to_string();
                                            let is_transient = msg
                                                .to_ascii_lowercase()
                                                .contains("temporary failure")
                                                || msg
                                                    .to_ascii_lowercase()
                                                    .contains("name resolution")
                                                || msg.to_ascii_lowercase().contains("try again");
                                            last_err = Some(e);
                                            if is_transient && attempt < 2 {
                                                std::thread::sleep(Duration::from_millis(
                                                    150 * (attempt + 1) as u64,
                                                ));
                                                continue;
                                            }
                                            break;
                                        }
                                    }
                                }
                                let err_msg =
                                    last_err.map(|e| e.to_string()).unwrap_or_else(|| {
                                        "Unknown DNS resolution failure".to_string()
                                    });
                                Err(format!(
                                    "DNS resolution failed for '{host_name}': {err_msg}"
                                ))
                            })
                            .await
                            .map_err(|e| format!("DNS resolution task panicked: {e}"))?
                        })
                        .await
                        .map_err(|_| format!("DNS resolution timed out after {:?}", timeout))?
                    })
                });
                join_handle
                    .join()
                    .unwrap_or_else(|_| Err("DNS worker panicked".to_string()))
            })?;

            if result.is_empty() {
                return Err(format!("No IP addresses found for host '{host}'"));
            }
            self.store_cached(cache_key, result.clone());
            return Ok(result);
        }

        let (tx, rx) = std::sync::mpsc::channel();
        let host_port = cache_key.clone();
        let host_name = host.to_string();

        std::thread::Builder::new()
            .name("mango-dns-lookup".to_string())
            .spawn(move || {
                let mut last_err = None;
                for attempt in 0..3 {
                    match host_port.to_socket_addrs() {
                        Ok(iter) => {
                            let mut addrs: Vec<SocketAddr> = iter.collect();
                            // Prefer IPv4 addresses first to prevent IPv6 route unreachability failures
                            // on dual-stack hosts without external IPv6 routing (Happy Eyeballs ordering).
                            addrs.sort_by_key(|addr| if addr.is_ipv4() { 0 } else { 1 });
                            if !addrs.is_empty() {
                                let _ = tx.send(Ok(addrs));
                                return;
                            }
                        }
                        Err(e) => {
                            let msg = e.to_string();
                            let is_transient =
                                msg.to_ascii_lowercase().contains("temporary failure")
                                    || msg.to_ascii_lowercase().contains("name resolution")
                                    || msg.to_ascii_lowercase().contains("try again");
                            last_err = Some(e);
                            if is_transient && attempt < 2 {
                                std::thread::sleep(Duration::from_millis(
                                    150 * (attempt + 1) as u64,
                                ));
                                continue;
                            }
                            break;
                        }
                    }
                }
                let err_msg = last_err
                    .map(|e| e.to_string())
                    .unwrap_or_else(|| "Unknown DNS resolution failure".to_string());
                let _ = tx.send(Err(format!(
                    "DNS resolution failed for '{host_name}': {err_msg}"
                )));
            })
            .map_err(|e| format!("Failed to spawn DNS thread: {e}"))?;

        let addrs = match rx.recv_timeout(timeout) {
            Ok(Ok(addrs)) => addrs,
            Ok(Err(e)) => return Err(e),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                return Err(format!("DNS resolution timed out after {:?}", timeout));
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                return Err("DNS resolution worker disconnected".to_string());
            }
        };

        if addrs.is_empty() {
            return Err(format!("No IP addresses found for host '{host}'"));
        }

        self.store_cached(cache_key, addrs.clone());
        Ok(addrs)
    }

    /// Raw non-blocking resolution running in a tokio blocking thread pool.
    async fn resolve_async_raw(&self, host: &str, port: u16) -> Result<Vec<SocketAddr>, String> {
        let cache_key = format!("{host}:{port}");
        let host_port = cache_key.clone();
        let host_name = host.to_string();
        let addrs: Vec<SocketAddr> = tokio::task::spawn_blocking(move || {
            let mut last_err = None;
            for attempt in 0..3 {
                match host_port.to_socket_addrs() {
                    Ok(iter) => {
                        let mut addrs: Vec<SocketAddr> = iter.collect();
                        addrs.sort_by_key(|addr| if addr.is_ipv4() { 0 } else { 1 });
                        if !addrs.is_empty() {
                            return Ok(addrs);
                        }
                    }
                    Err(e) => {
                        let msg = e.to_string();
                        let is_transient = msg.to_ascii_lowercase().contains("temporary failure")
                            || msg.to_ascii_lowercase().contains("name resolution")
                            || msg.to_ascii_lowercase().contains("try again");
                        last_err = Some(e);
                        if is_transient && attempt < 2 {
                            std::thread::sleep(Duration::from_millis(150 * (attempt + 1) as u64));
                            continue;
                        }
                        break;
                    }
                }
            }
            let err_msg = last_err
                .map(|e| e.to_string())
                .unwrap_or_else(|| "Unknown DNS resolution failure".to_string());
            Err(format!(
                "DNS resolution failed for '{host_name}': {err_msg}"
            ))
        })
        .await
        .map_err(|e| format!("DNS resolution thread task panicked: {e}"))??;

        if addrs.is_empty() {
            return Err(format!("No IP addresses found for host '{host}'"));
        }

        self.store_cached(cache_key, addrs.clone());
        Ok(addrs)
    }

    /// Resolves a hostname and port into socket addresses synchronously with singleflight deduplication.
    pub fn resolve(&self, host: &str, port: u16) -> Result<Vec<SocketAddr>, String> {
        self.resolve_singleflight(host, port, DNS_LOOKUP_TIMEOUT)
    }

    /// Asynchronously resolves a hostname and port with singleflight deduplication.
    pub async fn resolve_async(&self, host: &str, port: u16) -> Result<Vec<SocketAddr>, String> {
        self.resolve_async_timeout(host, port, DNS_LOOKUP_TIMEOUT)
            .await
    }

    /// Resolves a hostname with a timeout limit and singleflight deduplication.
    pub fn resolve_timeout(
        &self,
        host: &str,
        port: u16,
        timeout: Duration,
    ) -> Result<Vec<SocketAddr>, String> {
        self.resolve_singleflight(host, port, timeout)
    }

    /// Clears all entries from the DNS cache.
    pub fn clear(&self) {
        if let Ok(mut guard) = self.entries.write() {
            guard.clear();
        }
    }

    /// Synchronous singleflight resolve: concurrent callers for the same
    /// `host:port` wait for the in-flight lookup instead of issuing duplicate
    /// system DNS queries. Bounded by `timeout`.
    pub fn resolve_singleflight(
        &self,
        host: &str,
        port: u16,
        timeout: Duration,
    ) -> Result<Vec<SocketAddr>, String> {
        let cache_key = format!("{host}:{port}");
        if let Some(addrs) = self.get_cached(&cache_key) {
            return Ok(addrs);
        }

        let (signal, is_leader) = {
            let mut inflight = self.inflight.lock().map_err(|e| e.to_string())?;
            if let Some(existing) = inflight.get(&cache_key) {
                (existing.clone(), false)
            } else {
                let sig = InflightSignal::new();
                inflight.insert(cache_key.clone(), sig.clone());
                (sig, true)
            }
        };

        if !is_leader {
            let (lock, cvar) = &*signal.sync_notify;
            let mut done = lock.lock().map_err(|e| e.to_string())?;
            let deadline = Instant::now() + timeout;
            while !*done {
                let now = Instant::now();
                if now >= deadline {
                    return Err(format!(
                        "DNS singleflight wait timed out after {:?} for '{host}'",
                        timeout
                    ));
                }
                let remaining = deadline - now;
                let (new_guard, timeout_result) = cvar
                    .wait_timeout(done, remaining)
                    .map_err(|e| e.to_string())?;
                done = new_guard;
                if timeout_result.timed_out() && !*done {
                    return Err(format!(
                        "DNS singleflight wait timed out after {:?} for '{host}'",
                        timeout
                    ));
                }
            }
            return self
                .get_cached(&cache_key)
                .ok_or_else(|| format!("DNS resolution failed for '{host}' in primary resolver"));
        }

        let _guard = InflightGuard {
            inflight: &self.inflight,
            key: cache_key.clone(),
            signal,
        };

        self.resolve_raw_timeout(host, port, timeout)
    }

    /// Async singleflight resolve with timeout. Never blocks the executor:
    /// the blocking lookup runs via [`Self::resolve_async_raw`] and concurrent
    /// callers for the same host coalesce onto the cached result.
    pub async fn resolve_async_timeout(
        &self,
        host: &str,
        port: u16,
        timeout: Duration,
    ) -> Result<Vec<SocketAddr>, String> {
        let cache_key = format!("{host}:{port}");
        if let Some(addrs) = self.get_cached(&cache_key) {
            return Ok(addrs);
        }

        let (signal, is_leader) = {
            let mut inflight = self.inflight.lock().map_err(|e| e.to_string())?;
            if let Some(existing) = inflight.get(&cache_key) {
                (existing.clone(), false)
            } else {
                let sig = InflightSignal::new();
                inflight.insert(cache_key.clone(), sig.clone());
                (sig, true)
            }
        };

        if !is_leader {
            // Re-check cache before awaiting notification so a leader that finished
            // between dropping the `inflight` lock and creating `notified()` cannot cause a hang.
            if let Some(addrs) = self.get_cached(&cache_key) {
                return Ok(addrs);
            }
            let wait_fut = signal.async_notify.notified();
            tokio::pin!(wait_fut);
            wait_fut.as_mut().enable();
            if let Some(addrs) = self.get_cached(&cache_key) {
                return Ok(addrs);
            }
            tokio::time::timeout(timeout, wait_fut).await.map_err(|_| {
                format!(
                    "DNS singleflight wait timed out after {:?} for '{host}'",
                    timeout
                )
            })?;
            return self
                .get_cached(&cache_key)
                .ok_or_else(|| format!("DNS resolution failed for '{host}' in primary resolver"));
        }

        let _guard = InflightGuard {
            inflight: &self.inflight,
            key: cache_key.clone(),
            signal,
        };

        let fut = self.resolve_async_raw(host, port);
        tokio::time::timeout(timeout, fut)
            .await
            .map_err(|_| format!("DNS resolution timed out after {:?} for '{host}'", timeout))?
    }

    /// Async resolve with the default lookup timeout plus singleflight.
    pub async fn resolve_async_singleflight(
        &self,
        host: &str,
        port: u16,
    ) -> Result<Vec<SocketAddr>, String> {
        self.resolve_async_timeout(host, port, DNS_LOOKUP_TIMEOUT)
            .await
    }
}

/// Global DNS cache singleton.
static GLOBAL_DNS_CACHE: std::sync::OnceLock<DnsCache> = std::sync::OnceLock::new();

/// Returns a reference to the global DNS cache.
pub fn global_dns_cache() -> &'static DnsCache {
    GLOBAL_DNS_CACHE.get_or_init(DnsCache::new)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_localhost() {
        let cache = DnsCache::new();
        let addrs = cache.resolve("localhost", 80).unwrap();
        assert!(
            !addrs.is_empty(),
            "localhost should resolve to at least one address"
        );
        // Verify cache hit
        let cached = cache.resolve("localhost", 80).unwrap();
        assert_eq!(addrs, cached);
    }

    #[tokio::test]
    async fn test_resolve_async_localhost() {
        let cache = DnsCache::new();
        let addrs = cache.resolve_async("localhost", 80).await.unwrap();
        assert!(
            !addrs.is_empty(),
            "async localhost should resolve to at least one address"
        );
        let cached = cache.resolve_async("localhost", 80).await.unwrap();
        assert_eq!(addrs, cached);
    }

    #[test]
    fn test_resolve_timeout() {
        let cache = DnsCache::new();
        let addrs = cache
            .resolve_timeout("localhost", 80, Duration::from_secs(2))
            .unwrap();
        assert!(!addrs.is_empty());
    }

    #[test]
    fn test_singleflight_concurrent_deduplication() {
        use std::sync::Arc;
        let cache = Arc::new(DnsCache::new());
        let mut handles = Vec::new();

        for _ in 0..10 {
            let c = Arc::clone(&cache);
            handles.push(std::thread::spawn(move || {
                c.resolve("localhost", 80)
                    .expect("resolve localhost failed")
            }));
        }

        let mut all_results = Vec::new();
        for h in handles {
            all_results.push(h.join().expect("thread panicked"));
        }

        assert_eq!(all_results.len(), 10);
        let first = &all_results[0];
        assert!(!first.is_empty());
        for res in &all_results[1..] {
            assert_eq!(res, first);
        }
    }
}
