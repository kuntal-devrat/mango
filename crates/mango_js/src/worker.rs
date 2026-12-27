//! Multi-threaded Web Workers implementation for the Mango browser engine.
//!
//! Provides true multi-threaded background JavaScript execution adhering to the
//! W3C Web Workers specification. Each `Worker` instance runs in a dedicated OS thread
//! with an independent QuickJS runtime, communicating bidirectionally with the main
//! thread through thread-safe message channels.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use crate::op_compat::OpState;

/// Inbound messages sent from the main thread to a background worker thread.
#[derive(Debug)]
pub enum WorkerInboundMsg {
    PostMessage(String),
    Terminate,
}

/// Handle to an active background worker thread.
pub struct WorkerHandle {
    pub id: u64,
    pub tx: Sender<WorkerInboundMsg>,
    pub _thread: Option<JoinHandle<()>>,
    interrupt: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
}

/// Stored binary payload and MIME type backing a `blob:` URL.
#[derive(Debug, Clone)]
pub struct BlobEntry {
    pub bytes: Vec<u8>,
    pub content_type: String,
}

/// Thread-safe registry mapping `blob:` URLs to their backing binary payloads.
pub type BlobRegistry = Arc<Mutex<HashMap<String, BlobEntry>>>;

/// Thread-safe manager for all active Web Workers in the page.
#[derive(Clone, Default)]
pub struct WorkerManager {
    workers: Arc<Mutex<HashMap<u64, WorkerHandle>>>,
    blob_urls: BlobRegistry,
}

impl WorkerManager {
    pub fn new() -> Self {
        Self {
            workers: Arc::new(Mutex::new(HashMap::new())),
            blob_urls: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Registers text content for a `blob:` URL so workers can load inline blob scripts.
    pub fn register_blob(&self, url: String, content: String) {
        self.register_blob_bytes(url, content.into_bytes(), "text/javascript".to_string());
    }

    /// Registers raw binary content and MIME type for a `blob:` URL.
    pub fn register_blob_bytes(&self, url: String, bytes: Vec<u8>, content_type: String) {
        if let Ok(mut map) = self.blob_urls.lock() {
            map.insert(
                url,
                BlobEntry {
                    bytes,
                    content_type,
                },
            );
        }
    }

    /// Unregisters a `blob:` URL (called by `URL.revokeObjectURL`).
    pub fn revoke_blob(&self, url: &str) {
        if let Ok(mut map) = self.blob_urls.lock() {
            map.remove(url);
        }
    }

    /// Looks up the binary payload and MIME type for a registered `blob:` URL.
    pub fn get_blob_entry(&self, url: &str) -> Option<BlobEntry> {
        self.blob_urls.lock().ok()?.get(url).cloned()
    }

    /// Looks up UTF-8 text content for a registered `blob:` URL.
    pub fn get_blob(&self, url: &str) -> Option<String> {
        let entry = self.get_blob_entry(url)?;
        Some(String::from_utf8_lossy(&entry.bytes).into_owned())
    }

    /// Returns a shared handle to the blob URL registry.
    pub fn blob_urls(&self) -> BlobRegistry {
        self.blob_urls.clone()
    }

    /// Spawns a dedicated OS thread running an independent V8 runtime for the worker.
    pub fn create_worker(
        &self,
        id: u64,
        script_url: &str,
        page_url: &str,
        tasks: Arc<Mutex<Vec<String>>>,
    ) {
        let (tx, rx) = mpsc::channel::<WorkerInboundMsg>();
        let target_script = script_url.to_string();
        let base_url = page_url.to_string();
        let blobs = self.blob_urls.clone();
        let main_tasks = tasks.clone();
        let interrupt = Arc::new(AtomicBool::new(false));
        let worker_interrupt = interrupt.clone();
        let running = Arc::new(AtomicBool::new(true));
        let worker_running = running.clone();

        let thread_handle = thread::Builder::new()
            .name(format!("mango-worker-{}", id))
            .spawn(move || {
                run_worker_thread(
                    id,
                    target_script,
                    base_url,
                    rx,
                    blobs,
                    main_tasks,
                    worker_interrupt,
                    worker_running,
                );
            })
            .ok();

        let handle = WorkerHandle {
            id,
            tx,
            _thread: thread_handle,
            interrupt,
            running,
        };

        if let Ok(mut map) = self.workers.lock() {
            map.insert(id, handle);
        }
    }

    /// Sends a serialized JSON message from the main thread into the background worker.
    pub fn post_message(&self, id: u64, message_json: &str) -> Result<(), String> {
        let map = self.workers.lock().map_err(|e| e.to_string())?;
        if let Some(worker) = map.get(&id) {
            worker
                .tx
                .send(WorkerInboundMsg::PostMessage(message_json.to_string()))
                .map_err(|e| format!("Failed to send to worker: {e}"))
        } else {
            Err(format!("Worker id {} not found", id))
        }
    }

    /// Shuts down the background worker thread immediately.
    pub fn terminate(&self, id: u64) {
        let worker_opt = if let Ok(mut map) = self.workers.lock() {
            map.remove(&id)
        } else {
            None
        };
        if let Some(mut worker) = worker_opt {
            self.stop_worker(&worker);
            let _ = worker.tx.send(WorkerInboundMsg::Terminate);
            // Dropping JoinHandle detaches. Never block the caller (often the
            // browser/UI thread) waiting for page-controlled worker code.
            worker._thread.take();
        }
    }

    /// Shuts down all active background worker threads immediately.
    pub fn terminate_all(&self) {
        let workers = self
            .workers
            .lock()
            .map(|mut map| map.drain().map(|(_, w)| w).collect::<Vec<_>>());
        if let Ok(workers) = workers {
            for mut worker in workers {
                self.stop_worker(&worker);
                let _ = worker.tx.send(WorkerInboundMsg::Terminate);
                worker._thread.take();
            }
        }
    }

    fn stop_worker(&self, worker: &WorkerHandle) {
        worker.running.store(false, Ordering::Release);
        worker.interrupt.store(true, Ordering::SeqCst);
    }
}

impl Drop for WorkerManager {
    fn drop(&mut self) {
        self.terminate_all();
    }
}

/// Resolves script content from a URL (blob, data, HTTP, local path, or inline text).
/// Returns true if `url` is an absolute URL reference, i.e. it starts with a
/// scheme such as `https:`, `blob:` or `data:`.
fn has_url_scheme(url: &str) -> bool {
    let bytes = url.as_bytes();
    if bytes.is_empty() || !bytes[0].is_ascii_alphabetic() {
        return false;
    }
    for &b in bytes {
        if b == b':' {
            return true;
        }
        if !(b.is_ascii_alphanumeric() || b == b'+' || b == b'-' || b == b'.') {
            return false;
        }
    }
    false
}

/// Collapses `.` and `..` segments, keeping the leading slash for absolute paths.
fn remove_dot_segments(path: &str) -> String {
    let leading_slash = path.starts_with('/');
    let mut segments: Vec<&str> = Vec::new();
    for segment in path.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                segments.pop();
            }
            other => segments.push(other),
        }
    }
    let joined = segments.join("/");
    if leading_slash {
        let trailing_slash = path.ends_with('/') && !joined.is_empty();
        if trailing_slash {
            format!("/{joined}/")
        } else {
            format!("/{joined}")
        }
    } else {
        joined
    }
}

/// Resolves a worker script reference against the creating document's URL.
///
/// `new Worker("worker.js")` and `importScripts("/resources/testharness.js")`
/// are both resolved against the document (or worker) base URL, exactly like
/// the URL parser would. Anything that cannot be a URL reference (inline
/// script source) and any non-HTTP base is passed through untouched.
fn resolve_worker_url(url: &str, base: &str) -> String {
    if url.is_empty() || has_url_scheme(url) {
        return url.to_string();
    }
    let is_remote_base = base.starts_with("http://") || base.starts_with("https://");
    // Inline script source, not a URL reference (only outside HTTP(S) origins).
    if !is_remote_base
        && (url.contains(char::is_whitespace) || url.contains(';') || url.contains('{'))
    {
        return url.to_string();
    }
    let Ok(base_url) = mango_net::Url::parse(base) else {
        return url.to_string();
    };
    let scheme = base_url.scheme.as_str();
    if scheme != "http" && scheme != "https" {
        return url.to_string();
    }
    let host = base_url.host.clone().unwrap_or_default();
    let origin = match base_url.port {
        Some(port) => format!("{scheme}://{host}:{port}"),
        None => format!("{scheme}://{host}"),
    };
    if let Some(network_path) = url.strip_prefix("//") {
        return format!("{scheme}://{network_path}");
    }
    if url.starts_with('/') {
        return format!("{origin}{}", remove_dot_segments(url));
    }
    let path = base_url.path.as_str();
    let directory = match path.rfind('/') {
        Some(index) => &path[..=index],
        None => "/",
    };
    format!(
        "{origin}{}",
        remove_dot_segments(&format!("{directory}{url}"))
    )
}

pub(crate) fn resolve_script_content(
    script_url: &str,
    base_url: &str,
    blobs: &BlobRegistry,
) -> Result<String, String> {
    let resolved_url = resolve_worker_url(script_url.trim(), base_url);
    let trimmed = resolved_url.as_str();

    // 1. Check blob URL cache
    if trimmed.starts_with("blob:") {
        if let Ok(map) = blobs.lock() {
            if let Some(entry) = map.get(trimmed) {
                return Ok(String::from_utf8_lossy(&entry.bytes).into_owned());
            }
        }
        return Err(format!("Blob URL not found: {}", trimmed));
    }

    // 2. Data URI (via Servo's `data-url` crate in `mango_net`)
    if trimmed
        .get(..5)
        .is_some_and(|p| p.eq_ignore_ascii_case("data:"))
    {
        if let Ok(bytes) = mango_net::resource_loader::decode_data_uri_bytes(trimmed) {
            return Ok(String::from_utf8_lossy(&bytes).into_owned());
        }
    }

    // 3. HTTP / HTTPS network fetch
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        if let Ok(url) = mango_net::Url::parse(trimmed) {
            // WHATWG HTML § 10.2.2: Enforce Same-Origin Policy on Worker script URL
            if (base_url.starts_with("http://") || base_url.starts_with("https://"))
                && let Ok(base) = mango_net::Url::parse(base_url)
            {
                if base.scheme != url.scheme || base.host != url.host || base.port != url.port {
                    return Err(format!(
                        "Same-Origin Policy violation: Worker script origin ({:?}:{:?}) does not match document origin ({:?}:{:?})",
                        url.host, url.port, base.host, base.port
                    ));
                }
            }

            let client = mango_net::HttpClient::new();
            if let Ok(resp) = client.request("GET", &url, &[], None) {
                if resp.status >= 200 && resp.status < 300 {
                    // Check Content-Type: reject HTML error pages / non-JS responses per WHATWG § 10.2.4
                    if let Some(ct) = resp.headers.get("content-type") {
                        let ct_lower = ct.to_ascii_lowercase();
                        if ct_lower.contains("text/html") {
                            return Err(format!("Worker script returned HTML content-type: {ct}"));
                        }
                    }
                    return Ok(String::from_utf8_lossy(&resp.body).to_string());
                } else {
                    return Err(format!(
                        "Worker script fetch failed with HTTP status {}",
                        resp.status
                    ));
                }
            }
        }
    }

    // 4. Local filesystem read (strictly forbidden for remote http:// or https:// origins)
    let is_remote_origin = base_url.starts_with("http://") || base_url.starts_with("https://");
    if !is_remote_origin {
        // Try relative to base URL if base_url is a file path
        if base_url.starts_with("file://") {
            let path = &base_url[7..];
            let p = std::path::Path::new(path);
            if let Some(parent) = p.parent() {
                let joined = parent.join(trimmed);
                if let Ok(canonical) = joined.canonicalize() {
                    if let Ok(parent_canonical) = parent.canonicalize() {
                        if canonical.starts_with(&parent_canonical) {
                            if let Ok(content) = std::fs::read_to_string(&canonical) {
                                return Ok(content);
                            }
                        }
                    }
                }
            }
        }

        // Direct local filesystem read (only allowed in tests with non-traversing relative paths)
        if base_url.is_empty() && !trimmed.contains("..") && !trimmed.starts_with('/') {
            if let Ok(content) = std::fs::read_to_string(trimmed) {
                return Ok(content);
            }
        }
    }

    // 5. If it looks like raw executable JavaScript (e.g., inline code passed in tests), use it
    // only for non-HTTP(S) test origins.
    if !is_remote_origin
        && (trimmed.contains(';')
            || trimmed.contains('{')
            || trimmed.contains("self.")
            || trimmed.contains("postMessage"))
    {
        return Ok(trimmed.to_string());
    }

    Err(format!(
        "Could not load worker script from '{}'",
        script_url
    ))
}

struct WorkerState {
    id: u64,
    script_url: String,
    base_url: String,
    blobs: BlobRegistry,
    main_tasks: Arc<Mutex<Vec<String>>>,
    is_running: Arc<AtomicBool>,
    timers: Vec<(u64, std::time::Instant)>,
}

fn op_worker_schedule_timer(state: &mut OpState, id: u64, delay_ms: f64) {
    if let Some(ws) = state.try_borrow_mut::<WorkerState>() {
        let ms = if delay_ms.is_finite() && delay_ms > 0.0 {
            delay_ms.ceil() as u64
        } else {
            0
        };
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(ms);
        if let Some(entry) = ws.timers.iter_mut().find(|(tid, _)| *tid == id) {
            entry.1 = deadline;
        } else {
            ws.timers.push((id, deadline));
        }
    }
}

fn op_worker_cancel_timer(state: &mut OpState, id: u64) {
    if let Some(ws) = state.try_borrow_mut::<WorkerState>() {
        ws.timers.retain(|(tid, _)| *tid != id);
    }
}

fn op_worker_native_post_message(state: &mut OpState, text: String) {
    if let Some(ws) = state.try_borrow::<WorkerState>() {
        let escaped = serde_json::to_string(&text).unwrap_or_else(|_| format!("\"{}\"", text));
        let cmd = format!(
            "if (typeof _mangoDispatchWorkerMessage === 'function') _mangoDispatchWorkerMessage({}, {});",
            ws.id, escaped
        );
        if let Ok(mut q) = ws.main_tasks.lock() {
            q.push(cmd);
        }
        mango_core::wake_event_loop();
    }
}

fn op_worker_native_close(state: &mut OpState) {
    if let Some(ws) = state.try_borrow::<WorkerState>() {
        ws.is_running.store(false, Ordering::Relaxed);
    }
}

fn op_worker_load_script(state: &mut OpState, url: String) -> Option<String> {
    if let Some(ws) = state.try_borrow::<WorkerState>() {
        let base = if ws.script_url.starts_with("http://") || ws.script_url.starts_with("https://") {
            &ws.script_url
        } else {
            &ws.base_url
        };
        resolve_script_content(&url, base, &ws.blobs).ok()
    } else {
        None
    }
}

fn install_worker_ops<'js>(
    ctx: &rquickjs::Ctx<'js>,
    op_state: std::rc::Rc<std::cell::RefCell<OpState>>,
) -> rquickjs::Result<()> {
    use crate::ops::quickjs_bridge::{FromQjsArg, ensure_deno_ops_object, make_js_op};
    use rquickjs::Value;
    let ops = ensure_deno_ops_object(ctx)?;

    {
        let st = std::rc::Rc::clone(&op_state);
        ops.set(
            "op_worker_native_post_message",
            make_js_op(ctx, move |ctx, args| {
                let raw = args
                    .0
                    .first()
                    .cloned()
                    .unwrap_or_else(|| Value::new_undefined(ctx.clone()));
                let text = String::from_qjs_arg(&ctx, raw)?;
                op_worker_native_post_message(&mut st.borrow_mut(), text);
                Ok(Value::new_undefined(ctx.clone()))
            })?,
        )?;
    }
    {
        let st = std::rc::Rc::clone(&op_state);
        ops.set(
            "op_worker_native_close",
            make_js_op(ctx, move |ctx, _args| {
                op_worker_native_close(&mut st.borrow_mut());
                Ok(Value::new_undefined(ctx.clone()))
            })?,
        )?;
    }
    {
        let st = std::rc::Rc::clone(&op_state);
        ops.set(
            "op_worker_load_script",
            make_js_op(ctx, move |ctx, args| {
                let raw = args
                    .0
                    .first()
                    .cloned()
                    .unwrap_or_else(|| Value::new_undefined(ctx.clone()));
                let url = String::from_qjs_arg(&ctx, raw)?;
                match op_worker_load_script(&mut st.borrow_mut(), url) {
                    Some(code) => Ok(rquickjs::String::from_str(ctx.clone(), &code)?.into_value()),
                    None => Ok(Value::new_null(ctx.clone())),
                }
            })?,
        )?;
    }
    {
        let st = std::rc::Rc::clone(&op_state);
        ops.set(
            "op_worker_schedule_timer",
            make_js_op(ctx, move |ctx, args| {
                let id = args
                    .0
                    .first()
                    .and_then(|v| v.as_number())
                    .map(|n| n.max(0.0) as u64)
                    .unwrap_or(0);
                let delay = args
                    .0
                    .get(1)
                    .and_then(|v| v.as_number())
                    .unwrap_or(0.0);
                op_worker_schedule_timer(&mut st.borrow_mut(), id, delay);
                Ok(Value::new_undefined(ctx.clone()))
            })?,
        )?;
    }
    {
        let st = std::rc::Rc::clone(&op_state);
        ops.set(
            "op_worker_cancel_timer",
            make_js_op(ctx, move |ctx, args| {
                let id = args
                    .0
                    .first()
                    .and_then(|v| v.as_number())
                    .map(|n| n.max(0.0) as u64)
                    .unwrap_or(0);
                op_worker_cancel_timer(&mut st.borrow_mut(), id);
                Ok(Value::new_undefined(ctx.clone()))
            })?,
        )?;
        ops.set(
            "op_worker_random_bytes",
            make_js_op(ctx, move |ctx, args| {
                let len = args
                    .0
                    .first()
                    .and_then(|v| v.as_number())
                    .map(|n| n.max(0.0) as usize)
                    .unwrap_or(0)
                    .min(65536);
                let bytes = crate::ops::web::op_mango_random_bytes(len as u32);
                let arr = rquickjs::Array::new(ctx.clone())?;
                for (i, b) in bytes.into_iter().enumerate() {
                    arr.set(i, b as i32)?;
                }
                Ok(arr.into_value())
            })?,
        )?;
    }
    Ok(())
}

/// Execution loop inside the dedicated background worker OS thread.
fn run_worker_thread(
    id: u64,
    script_url: String,
    base_url: String,
    rx: Receiver<WorkerInboundMsg>,
    blobs: BlobRegistry,
    main_tasks: Arc<Mutex<Vec<String>>>,
    interrupt: Arc<AtomicBool>,
    is_running: Arc<AtomicBool>,
) {
    let tokio_rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .ok();
    let _guard = tokio_rt.as_ref().map(|r| r.enter());

    let Ok(rt) = rquickjs::Runtime::new() else {
        return;
    };
    #[cfg(target_pointer_width = "32")]
    rt.set_memory_limit(64 * 1024 * 1024);
    #[cfg(not(target_pointer_width = "32"))]
    rt.set_memory_limit(256 * 1024 * 1024);
    rt.set_max_stack_size(2 * 1024 * 1024);
    let interrupt_cb = interrupt.clone();
    rt.set_interrupt_handler(Some(Box::new(move || interrupt_cb.load(Ordering::Relaxed))));
    let Ok(ctx) = rquickjs::Context::full(&rt) else {
        return;
    };

    let op_state = std::rc::Rc::new(std::cell::RefCell::new(OpState::new()));
    op_state.borrow_mut().put(WorkerState {
        id,
        script_url: script_url.clone(),
        base_url: base_url.clone(),
        blobs: blobs.clone(),
        main_tasks: main_tasks.clone(),
        is_running: is_running.clone(),
        timers: Vec::new(),
    });

    let _ = ctx.with(|ctx| install_worker_ops(&ctx, op_state.clone()));

    let exec_worker = |label: &str, code: &str| -> Result<(), String> {
        use rquickjs::CatchResultExt;
        ctx.with(|ctx| {
            let mut opts = rquickjs::context::EvalOptions::default();
            opts.global = true;
            opts.strict = false;
            opts.filename = Some(label.to_string());
            ctx.eval_with_options::<(), _>(code, opts)
                .catch(&ctx)
                .map_err(crate::runtime::quickjs_runtime::format_caught_error)
        })
    };

    // Install worker global environment shim
    let href_json = serde_json::to_string(&script_url).unwrap_or_else(|_| "\"\"".to_string());
    let init_shim = format!(
        r#"
        const _ops = Deno.core.ops;
        globalThis.self = globalThis;
        globalThis.onmessage = null;
        globalThis.onerror = null;
        globalThis._workerListeners = {{}};

        // WorkerGlobalScope / DedicatedWorkerGlobalScope. Feature detection (in
        // the test harness and in libraries) identifies a dedicated worker by
        // testing `self instanceof DedicatedWorkerGlobalScope`, so the global
        // object has to satisfy that.
        globalThis.WorkerGlobalScope = function WorkerGlobalScope() {{
            throw new TypeError("Illegal constructor");
        }};
        globalThis.DedicatedWorkerGlobalScope = function DedicatedWorkerGlobalScope() {{
            throw new TypeError("Illegal constructor");
        }};
        globalThis.DedicatedWorkerGlobalScope.prototype = Object.create(globalThis.WorkerGlobalScope.prototype, {{
            constructor: {{ value: globalThis.DedicatedWorkerGlobalScope, writable: true, configurable: true }}
        }});
        try {{
            Object.defineProperty(globalThis.WorkerGlobalScope, Symbol.hasInstance, {{
                value: function (value) {{ return value === globalThis; }},
                configurable: true
            }});
            Object.defineProperty(globalThis.DedicatedWorkerGlobalScope, Symbol.hasInstance, {{
                value: function (value) {{ return value === globalThis; }},
                configurable: true
            }});
        }} catch (e) {{}}
        try {{
            Object.setPrototypeOf(globalThis, globalThis.DedicatedWorkerGlobalScope.prototype);
        }} catch (e) {{}}

        if (typeof globalThis.console === 'undefined') {{
            globalThis.console = {{
                log: function() {{}},
                warn: function() {{}},
                error: function() {{}},
                info: function() {{}},
                debug: function() {{}}
            }};
        }}

        var _timerId = 1;
        var _activeTimers = Object.create(null);
        globalThis._mangoRunWorkerTimer = function(id) {{
            var entry = _activeTimers[id];
            if (!entry) return;
            if (!entry.repeat) {{
                delete _activeTimers[id];
            }} else {{
                _ops.op_worker_schedule_timer(id, entry.delay);
            }}
            try {{
                if (typeof entry.fn === 'function') entry.fn.apply(globalThis, entry.args);
            }} catch(e) {{
                if (typeof globalThis._reportException === 'function') globalThis._reportException(e);
                else if (typeof console !== 'undefined') console.error(e);
            }}
        }};
        globalThis.setTimeout = function(fn, delay) {{
            var id = _timerId++;
            var args = Array.prototype.slice.call(arguments, 2);
            var ms = Math.max(0, Number(delay) || 0);
            _activeTimers[id] = {{ fn: fn, args: args, repeat: false, delay: ms }};
            _ops.op_worker_schedule_timer(id, ms);
            return id;
        }};
        globalThis.clearTimeout = function(id) {{
            var n = Number(id) || 0;
            delete _activeTimers[n];
            _ops.op_worker_cancel_timer(n);
        }};
        globalThis.setInterval = function(fn, delay) {{
            var id = _timerId++;
            var args = Array.prototype.slice.call(arguments, 2);
            var ms = Math.max(0, Number(delay) || 0);
            _activeTimers[id] = {{ fn: fn, args: args, repeat: true, delay: ms }};
            _ops.op_worker_schedule_timer(id, ms);
            return id;
        }};
        globalThis.clearInterval = globalThis.clearTimeout;

        var _workerHref = {href_json};
        var _parsedLoc = null;
        try {{
            var _lm = /^([a-zA-Z][a-zA-Z0-9+.-]*:)\/\/([^\/?#]*)([^?#]*)(\?[^#]*)?(#.*)?$/.exec(_workerHref);
            if (_lm) {{
                _parsedLoc = {{
                    href: _workerHref,
                    origin: _lm[1] + "//" + _lm[2],
                    protocol: _lm[1],
                    host: _lm[2],
                    hostname: _lm[2].replace(/:\d+$/, ""),
                    pathname: _lm[3] || "/",
                    search: _lm[4] || "",
                    hash: _lm[5] || "",
                    toString: function() {{ return this.href; }}
                }};
            }}
        }} catch (e) {{}}
        globalThis.location = _parsedLoc || {{
            href: _workerHref,
            origin: "null",
            protocol: "about:",
            host: "",
            hostname: "",
            pathname: _workerHref,
            search: "",
            hash: "",
            toString: function() {{ return this.href; }}
        }};

        globalThis.crypto = {{
            getRandomValues: function(buf) {{
                if (buf && buf.length !== undefined) {{
                    if (buf.length > 65536) {{
                        throw new RangeError("Failed to execute 'getRandomValues': The ArrayBufferView's byte length exceeds 65536.");
                    }}
                    var bytes = _ops.op_worker_random_bytes(buf.length);
                    for (var i = 0; i < buf.length; i++) buf[i] = bytes[i];
                }}
                return buf;
            }},
            randomUUID: function() {{
                var bytes = _ops.op_worker_random_bytes(16);
                bytes[6] = (bytes[6] & 0x0f) | 0x40;
                bytes[8] = (bytes[8] & 0x3f) | 0x80;
                var hex = [];
                for (var i = 0; i < 16; i++) {{
                    hex.push((bytes[i] + 0x100).toString(16).slice(1));
                }}
                return hex.slice(0, 4).join("") + "-" + hex.slice(4, 6).join("") + "-" + hex.slice(6, 8).join("") + "-" + hex.slice(8, 10).join("") + "-" + hex.slice(10, 16).join("");
            }}
        }};

        var _workerT0 = Date.now();
        globalThis.performance = {{
            now: function() {{ return Date.now() - _workerT0; }},
            timeOrigin: _workerT0
        }};

        globalThis.addEventListener = function(type, fn) {{
            if (!globalThis._workerListeners[type]) globalThis._workerListeners[type] = [];
            globalThis._workerListeners[type].push(fn);
        }};
        globalThis.removeEventListener = function(type, fn) {{
            if (!globalThis._workerListeners[type]) return;
            globalThis._workerListeners[type] = globalThis._workerListeners[type].filter(function(f) {{ return f !== fn; }});
        }};
        globalThis.dispatchEvent = function(evt) {{
            var t = evt.type;
            if (t === 'message' && typeof globalThis.onmessage === 'function') {{
                try {{ globalThis.onmessage(evt); }} catch(e) {{}}
            }}
            if (t === 'error' && typeof globalThis.onerror === 'function') {{
                try {{ globalThis.onerror(evt); }} catch(e) {{}}
            }}
            var list = globalThis._workerListeners[t] || [];
            for (var i = 0; i < list.length; i++) {{
                try {{ list[i](evt); }} catch(e) {{}}
            }}
        }};

        globalThis.postMessage = function(data) {{
            var json = JSON.stringify(data);
            _ops.op_worker_native_post_message(json);
        }};
        globalThis.close = function() {{
            _ops.op_worker_native_close();
        }};

        globalThis.importScripts = function() {{
            for (var i = 0; i < arguments.length; i++) {{
                var code = _ops.op_worker_load_script(String(arguments[i]));
                if (code == null) {{
                    throw new Error("importScripts failed to load script: " + arguments[i]);
                }}
                (0, eval)(code);
            }}
        }};

        globalThis._handleIncomingMessage = function(jsonStr) {{
            var data;
            try {{ data = JSON.parse(jsonStr); }} catch(e) {{ data = jsonStr; }}
            var evt = (typeof globalThis.MessageEvent === 'function')
                ? new globalThis.MessageEvent('message', {{ data: data }})
                : {{ type: 'message', data: data }};
            // Dispatched by the platform, not by script.
            try {{ evt._trusted = true; }} catch(e) {{}}
            globalThis.dispatchEvent(evt);
        }};
    "#
    );
    let _ = exec_worker("<worker_init>", &init_shim);
    if let Err(e) = exec_worker("<worker_platform>", crate::web_apis::WORKER_WEB_APIS_SHIM) {
        eprintln!("worker platform shim failed to install: {e}");
    }

    let pump_worker_jobs = || {
        if rt.is_job_pending() && !interrupt.load(Ordering::Relaxed) {
            ctx.with(|ctx| {
                let _ = ctx.drain_jobs();
            });
        }
    };

    // Resolve and execute initial worker script
    let initial_code = resolve_script_content(&script_url, &base_url, &blobs);
    match initial_code {
        _ if !is_running.load(Ordering::Relaxed) => {}
        Ok(code) => {
            if let Err(e) = exec_worker("<worker_script>", &code) {
                let err_msg = serde_json::to_string(&format!("Worker script error: {e}"))
                    .unwrap_or_else(|_| "\"Worker script error\"".to_string());
                let cmd = format!(
                    "if (typeof _mangoDispatchWorkerError === 'function') _mangoDispatchWorkerError({}, {});",
                    id, err_msg
                );
                if let Ok(mut q) = main_tasks.lock() {
                    q.push(cmd);
                }
                mango_core::wake_event_loop();
            } else {
                pump_worker_jobs();
            }
        }
        Err(e) => {
            let err_msg = serde_json::to_string(&format!("Worker load error: {e}"))
                .unwrap_or_else(|_| "\"Worker load error\"".to_string());
            let cmd = format!(
                "if (typeof _mangoDispatchWorkerError === 'function') _mangoDispatchWorkerError({}, {});",
                id, err_msg
            );
            if let Ok(mut q) = main_tasks.lock() {
                q.push(cmd);
            }
            mango_core::wake_event_loop();
        }
    }

    pump_worker_jobs();

    // Message & timer loop: drain incoming messages and scheduled timers.
    while is_running.load(Ordering::Relaxed) {
        let mut due_ids: Vec<u64> = Vec::new();
        let next_wait = {
            let now = std::time::Instant::now();
            let mut state = op_state.borrow_mut();
            if let Some(ws) = state.try_borrow_mut::<WorkerState>() {
                ws.timers.sort_by_key(|(_, d)| *d);
                let mut i = 0;
                while i < ws.timers.len() {
                    if ws.timers[i].1 <= now {
                        due_ids.push(ws.timers.remove(i).0);
                    } else {
                        i += 1;
                    }
                }
                ws.timers
                    .iter()
                    .map(|(_, d)| *d)
                    .min()
                    .map(|earliest| earliest.saturating_duration_since(now))
            } else {
                None
            }
        };

        if !due_ids.is_empty() {
            for timer_id in due_ids {
                let code = format!("_mangoRunWorkerTimer({timer_id});");
                let _ = exec_worker("<worker_timer>", &code);
                pump_worker_jobs();
            }
            continue;
        }

        let msg_res = match next_wait {
            Some(dur) => match rx.recv_timeout(dur) {
                Ok(m) => Ok(Some(m)),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Ok(None),
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Err(()),
            },
            None => match rx.recv() {
                Ok(m) => Ok(Some(m)),
                Err(_) => Err(()),
            },
        };

        match msg_res {
            Ok(Some(WorkerInboundMsg::PostMessage(json_data))) => {
                let escaped =
                    serde_json::to_string(&json_data).unwrap_or_else(|_| "\"\"".to_string());
                let code = format!("_handleIncomingMessage({});", escaped);
                let _ = exec_worker("<worker_message>", &code);
                pump_worker_jobs();
            }
            Ok(Some(WorkerInboundMsg::Terminate)) | Err(_) => {
                break;
            }
            Ok(None) => {}
        }
    }
}
