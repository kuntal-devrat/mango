//! QuickJS (`rquickjs`) JavaScript runtime backend for Mango.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mango_html::dom::Document;
use rquickjs::context::EvalOptions;
use rquickjs::loader::{ImportAttributes, Loader, Resolver};
use rquickjs::module::Declared;
use rquickjs::{
    CatchResultExt, Coerced, Context, Ctx, Error as QjsError, FromJs, Function, Module, Runtime,
    Value,
};

use crate::console::{self, ConsoleBuffer};
use crate::dom_bindings::{self, DomDirtyFlag, SharedDocument};
use crate::event_loop::EventLoop;
use crate::op_compat::OpState;
use crate::web_apis::{self, SharedEventLoop, SharedLocalStorage, SharedStatusText};

/// Maximum execution budget granted to a script (default 30s, up to 60s for multi-MB scripts).
const MAX_LARGE_SCRIPT_TIMEOUT: Duration = Duration::from_secs(60);
/// Scripts below this size are considered small and use their caller-provided timeout unchanged.
const LARGE_SCRIPT_THRESHOLD: usize = 20_000;

/// Keyboard / mouse event modifier flags.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EventModifiers {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
}

impl EventModifiers {
    pub const NONE: Self = Self {
        ctrl: false,
        shift: false,
        alt: false,
        meta: false,
    };
}

static TOKIO_RT: std::sync::OnceLock<tokio::runtime::Runtime> = std::sync::OnceLock::new();

thread_local! {
    static CURRENT_GUARD: std::cell::RefCell<Option<tokio::runtime::EnterGuard<'static>>> = const { std::cell::RefCell::new(None) };
}

/// Ensures that a Tokio runtime context is active for the current thread.
pub fn ensure_tokio_runtime() {
    if tokio::runtime::Handle::try_current().is_err() {
        let rt = TOKIO_RT.get_or_init(|| {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("failed to initialize tokio runtime for JS")
        });
        CURRENT_GUARD.with(|cell| {
            let mut guard = cell.borrow_mut();
            if guard.is_none() {
                *guard = Some(rt.enter());
            }
        });
    }
}

/// Page-local module source cache (byte-bounded).
struct ModuleCache {
    entries: HashMap<String, String>,
    bytes: usize,
}

impl ModuleCache {
    #[cfg(target_pointer_width = "32")]
    const MAX_BYTES: usize = 8 * 1024 * 1024;
    #[cfg(not(target_pointer_width = "32"))]
    const MAX_BYTES: usize = 32 * 1024 * 1024;

    fn new() -> Self {
        Self {
            entries: HashMap::new(),
            bytes: 0,
        }
    }

    fn insert(&mut self, key: String, value: String) {
        let size = value.len();
        if size > Self::MAX_BYTES {
            return;
        }
        if let Some(old) = self.entries.remove(&key) {
            self.bytes = self.bytes.saturating_sub(old.len());
        }
        while self.bytes + size > Self::MAX_BYTES {
            let Some(old_key) = self.entries.keys().next().cloned() else {
                break;
            };
            if let Some(old) = self.entries.remove(&old_key) {
                self.bytes = self.bytes.saturating_sub(old.len());
            }
        }
        self.bytes += size;
        self.entries.insert(key, value);
    }
}

/// ES Module resolver & loader supporting HTTP, HTTPS, import maps, and stub fallbacks.
#[derive(Clone)]
pub struct MangoModuleLoader {
    page_url: String,
    import_maps: Arc<Mutex<HashMap<String, String>>>,
    client: Arc<mango_net::HttpClient>,
    cache: Arc<Mutex<ModuleCache>>,
    module_loads: Arc<AtomicUsize>,
    resource_cache: Option<Arc<mango_net::ResourceCache>>,
}

impl MangoModuleLoader {
    pub fn new(page_url: &str, import_maps: Arc<Mutex<HashMap<String, String>>>) -> Self {
        Self::with_resource_cache(page_url, import_maps, None)
    }

    pub fn with_resource_cache(
        page_url: &str,
        import_maps: Arc<Mutex<HashMap<String, String>>>,
        resource_cache: Option<Arc<mango_net::ResourceCache>>,
    ) -> Self {
        Self {
            page_url: page_url.to_string(),
            import_maps,
            client: Arc::new(mango_net::HttpClient::with_timeout(Duration::from_millis(
                1500,
            ))),
            cache: Arc::new(Mutex::new(ModuleCache::new())),
            module_loads: Arc::new(AtomicUsize::new(0)),
            resource_cache,
        }
    }

    fn resolve_specifier(&self, specifier: &str, referrer: &str) -> Result<String, String> {
        let mapped = if let Ok(maps) = self.import_maps.lock() {
            if let Some(target) = maps.get(specifier) {
                target.clone()
            } else {
                let mut prefix_match = None;
                for (k, v) in maps.iter() {
                    if k.ends_with('/') && specifier.starts_with(k) {
                        prefix_match = Some(format!("{}{}", v, &specifier[k.len()..]));
                        break;
                    }
                }
                prefix_match.unwrap_or_else(|| specifier.to_string())
            }
        } else {
            specifier.to_string()
        };

        if let Ok(u) = url::Url::parse(&mapped) {
            return Ok(u.to_string());
        }

        let ref_url = if referrer.is_empty()
            || referrer == "."
            || referrer == "about:blank"
            || referrer.starts_with('<')
            || !referrer.contains("://")
        {
            &self.page_url
        } else {
            referrer
        };

        if let Ok(base) = url::Url::parse(ref_url)
            && let Ok(joined) = base.join(&mapped)
        {
            return Ok(joined.to_string());
        }

        if ref_url != self.page_url
            && let Ok(base) = url::Url::parse(&self.page_url)
            && let Ok(joined) = base.join(&mapped)
        {
            return Ok(joined.to_string());
        }

        if !mapped.starts_with('/')
            && !mapped.starts_with("./")
            && !mapped.starts_with("../")
            && !mapped.starts_with("http://")
            && !mapped.starts_with("https://")
        {
            let clean_id: String = mapped
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                .collect();
            return Ok(format!("mango://stub/{clean_id}.js"));
        }

        Err(format!(
            "Failed to resolve module '{specifier}' from '{referrer}'"
        ))
    }

    fn load_source(&self, spec: &str) -> String {
        if spec.starts_with("mango://stub/") {
            return "export default {};".to_string();
        }
        if let Ok(cache) = self.cache.lock()
            && let Some(src) = cache.entries.get(spec)
        {
            return src.clone();
        }
        if let Some(rc) = &self.resource_cache
            && let Some(cached) = rc.get(spec)
        {
            let code = String::from_utf8_lossy(&cached.body).into_owned();
            if let Ok(mut cache) = self.cache.lock() {
                cache.insert(spec.to_string(), code.clone());
            }
            return code;
        }
        if spec.starts_with("http://") || spec.starts_with("https://") {
            self.module_loads.fetch_add(1, Ordering::Relaxed);
            if let Ok(u) = mango_net::Url::parse(spec)
                && let Ok(resp) = self.client.fetch(&u)
                && resp.status >= 200
                && resp.status < 400
            {
                let code = String::from_utf8_lossy(&resp.body).into_owned();
                if let Ok(mut cache) = self.cache.lock() {
                    cache.insert(spec.to_string(), code.clone());
                }
                return code;
            }
        }
        if let Some(path) = spec.strip_prefix("file://")
            && let Ok(code) = std::fs::read_to_string(path)
        {
            return code;
        }
        "export default {};".to_string()
    }
}

impl Resolver for MangoModuleLoader {
    fn resolve<'js>(
        &mut self,
        _ctx: &Ctx<'js>,
        base: &str,
        name: &str,
        _attributes: Option<ImportAttributes<'js>>,
    ) -> rquickjs::Result<String> {
        self.resolve_specifier(name, base)
            .map_err(|msg| QjsError::new_resolving_message(base, name, msg))
    }
}

impl Loader for MangoModuleLoader {
    fn load<'js>(
        &mut self,
        ctx: &Ctx<'js>,
        name: &str,
        _attributes: Option<ImportAttributes<'js>>,
    ) -> rquickjs::Result<Module<'js, Declared>> {
        let source = self.load_source(name);
        Module::declare(ctx.clone(), name, source)
    }
}

/// Shared thread-local watchdog backed by a single reusable background thread per thread so
/// script/eval/timer/rAF/event invocations do not spawn and join OS threads per call, and
/// concurrent `JsRuntime` instances on different threads never clobber each other's deadline.
struct WatchdogShared {
    deadline: Option<std::time::Instant>,
    interrupt: Option<Arc<AtomicBool>>,
    timed_out: bool,
    generation: u64,
    shutdown: bool,
}

type WatchdogPair = Arc<(Mutex<WatchdogShared>, std::sync::Condvar)>;

struct SharedWatchdog {
    pair: WatchdogPair,
}

impl SharedWatchdog {
    fn new() -> Self {
        let pair = Arc::new((
            Mutex::new(WatchdogShared {
                deadline: None,
                interrupt: None,
                timed_out: false,
                generation: 0,
                shutdown: false,
            }),
            std::sync::Condvar::new(),
        ));
        let worker_pair = Arc::clone(&pair);
        let _ = std::thread::Builder::new()
            .name("mango-js-watchdog".to_string())
            .spawn(move || {
                let (lock, cv) = &*worker_pair;
                let mut guard = match lock.lock() {
                    Ok(g) => g,
                    Err(e) => e.into_inner(),
                };
                loop {
                    if guard.shutdown {
                        break;
                    }
                    match guard.deadline {
                        None => {
                            guard = match cv.wait(guard) {
                                Ok(g) => g,
                                Err(e) => e.into_inner(),
                            };
                        }
                        Some(deadline) => {
                            let now = std::time::Instant::now();
                            if now >= deadline {
                                guard.timed_out = true;
                                if let Some(ref flag) = guard.interrupt {
                                    flag.store(true, Ordering::SeqCst);
                                }
                                guard.deadline = None;
                            } else {
                                let wait = deadline.duration_since(now);
                                let (g, _) = match cv.wait_timeout(guard, wait) {
                                    Ok(res) => res,
                                    Err(e) => e.into_inner(),
                                };
                                guard = g;
                            }
                        }
                    }
                }
            });
        SharedWatchdog { pair }
    }

    fn current_pair() -> WatchdogPair {
        thread_local! {
            static THREAD_WATCHDOG: SharedWatchdog = SharedWatchdog::new();
        }
        THREAD_WATCHDOG.with(|wd| Arc::clone(&wd.pair))
    }
}

impl Drop for SharedWatchdog {
    fn drop(&mut self) {
        let (lock, cv) = &*self.pair;
        let mut guard = match lock.lock() {
            Ok(g) => g,
            Err(e) => e.into_inner(),
        };
        guard.shutdown = true;
        guard.deadline = None;
        guard.interrupt = None;
        cv.notify_one();
    }
}

/// RAII watchdog guard that arms the calling thread's watchdog thread for the duration of a call.
pub(crate) struct ExecutionWatchdog {
    pair: WatchdogPair,
    interrupt: Arc<AtomicBool>,
    generation: u64,
    finished: bool,
}

impl ExecutionWatchdog {
    pub(crate) fn new(interrupt: Arc<AtomicBool>, timeout: Duration, _thread_name: &str) -> Self {
        interrupt.store(false, Ordering::Release);
        let pair = SharedWatchdog::current_pair();
        let (lock, cv) = &*pair;
        let generation = {
            let mut guard = match lock.lock() {
                Ok(g) => g,
                Err(e) => e.into_inner(),
            };
            guard.generation = guard.generation.wrapping_add(1);
            guard.timed_out = false;
            guard.interrupt = Some(interrupt.clone());
            guard.deadline = std::time::Instant::now().checked_add(timeout);
            let generation = guard.generation;
            cv.notify_one();
            generation
        };
        Self {
            pair,
            interrupt,
            generation,
            finished: false,
        }
    }

    pub(crate) fn finish(mut self) -> bool {
        self.finished = true;
        let (lock, cv) = &*self.pair;
        let timed_out = {
            let mut guard = match lock.lock() {
                Ok(g) => g,
                Err(e) => e.into_inner(),
            };
            if guard.generation == self.generation {
                guard.deadline = None;
                guard.interrupt = None;
                cv.notify_one();
                guard.timed_out
            } else {
                false
            }
        };
        self.interrupt.store(false, Ordering::SeqCst);
        timed_out
    }
}

impl Drop for ExecutionWatchdog {
    fn drop(&mut self) {
        if !self.finished {
            let (lock, cv) = &*self.pair;
            let mut guard = match lock.lock() {
                Ok(g) => g,
                Err(e) => e.into_inner(),
            };
            if guard.generation == self.generation {
                guard.deadline = None;
                guard.interrupt = None;
                cv.notify_one();
            }
            self.interrupt.store(false, Ordering::SeqCst);
        }
    }
}

pub(crate) fn format_caught_error(err: rquickjs::CaughtError<'_>) -> String {
    match err {
        rquickjs::CaughtError::Exception(exc) => {
            let msg = exc.message().unwrap_or_default();
            let stack = exc.stack().unwrap_or_default();
            if stack.is_empty() {
                if msg.is_empty() {
                    format!("{exc:?}")
                } else {
                    msg
                }
            } else {
                format!("{msg}\n{stack}")
            }
        }
        rquickjs::CaughtError::Value(val) => format!("{val:?}"),
        rquickjs::CaughtError::Error(e) => e.to_string(),
    }
}

/// The Mango JavaScript runtime — one per page (QuickJS backend).
pub struct JsRuntime {
    pub(crate) ctx: Context,
    pub(crate) rt: Runtime,
    pub(crate) op_state: Rc<RefCell<OpState>>,
    pub(crate) interrupt: Arc<AtomicBool>,
    pub(crate) event_loop: SharedEventLoop,
    pub(crate) console_buffer: ConsoleBuffer,
    pub(crate) document: SharedDocument,
    pub(crate) dom_dirty: DomDirtyFlag,
    pub(crate) host_relayout_needed: dom_bindings::HostRelayoutFlag,
    pub(crate) status_text: SharedStatusText,
    pub(crate) pending_nav: web_apis::SharedPendingNav,
    pub(crate) pending_open: web_apis::SharedPendingOpenWindow,
    pub(crate) pending_scroll: web_apis::SharedPendingScroll,
    pub(crate) raf_pending: web_apis::SharedRafPending,
    pub(crate) observers_active: web_apis::SharedObserversActive,
    /// Shared localStorage backing store — the browser may persist this to disk.
    pub local_storage: SharedLocalStorage,
    /// Shared sessionStorage backing store — tab-scoped, in-memory.
    pub session_storage: web_apis::SharedSessionStorage,
    /// Layout geometry published by the browser for measurement APIs.
    pub(crate) layout_bounds: dom_bindings::LayoutBounds,
    /// Layout margins published by the browser for getComputedStyle.
    pub(crate) layout_margins: dom_bindings::LayoutMargins,
    /// Resolved grid tracks published by the browser for getComputedStyle.
    pub(crate) layout_grid_tracks: dom_bindings::LayoutGridTracks,
    /// Scrollable extents published by the browser for scrollWidth / scrollHeight.
    pub(crate) layout_scroll_sizes: dom_bindings::LayoutScrollSizes,
    /// Cached parsed stylesheets for getComputedStyle.
    pub(crate) cached_stylesheets: dom_bindings::CachedStylesheets,
    /// External stylesheets supplied by the browser for getComputedStyle.
    pub(crate) external_stylesheets: dom_bindings::ExternalStylesheets,
    /// Snapshot of CSS `@keyframes` animations and loaded keyframe names.
    pub(crate) css_animations: dom_bindings::CssAnimationsState,
    /// Current window/viewport scroll offset.
    pub(crate) viewport_scroll: dom_bindings::ViewportScroll,
    /// On-demand layout provider callback invoked when measurement APIs query dirty DOM.
    pub(crate) layout_callback: dom_bindings::LayoutCallback,
    /// On-demand layout provider callback updating both box bounds and used margins.
    pub(crate) layout_margins_callback: dom_bindings::LayoutWithMarginsCallback,
    /// On-demand layout provider callback updating bounds, margins, and grid tracks.
    pub(crate) layout_full_callback: dom_bindings::LayoutFullCallback,
    /// Hit-test provider callback invoked when `document.elementFromPoint` queries geometry.
    pub(crate) hit_test_callback: dom_bindings::HitTestCallback,
    /// Shared cookie jar backing `document.cookie`.
    pub(crate) cookie_jar: dom_bindings::CookieStore,
    /// Thread-safe manager for Web Workers.
    pub worker_manager: crate::worker::WorkerManager,
    /// Thread-safe manager for WebSockets.
    pub ws_manager: mango_net::WebSocketManager,
    /// Thread-safe broker for BroadcastChannel instances.
    pub broadcast_channel_hub: crate::broadcast_channel::BroadcastChannelHub,
    /// Thread-safe manager for SharedWorker instances.
    pub shared_worker_hub: crate::shared_worker::SharedWorkerHub,
    /// Thread-safe coordinator for Web Locks API.
    pub web_locks_engine: crate::web_locks::WebLocksEngine,
    /// Registered import maps for ES module resolution.
    pub(crate) import_maps: Arc<Mutex<HashMap<String, String>>>,
    /// Once exceeded, page script execution is disabled for this document.
    pub(crate) execution_disabled: bool,
    /// Last garbage collection instant for periodic idle cleanup.
    pub(crate) last_gc: std::time::Instant,
}

impl JsRuntime {
    #[cfg(target_pointer_width = "32")]
    const MAX_HEAP_BYTES: usize = 96 * 1024 * 1024;
    #[cfg(not(target_pointer_width = "32"))]
    const MAX_HEAP_BYTES: usize = 512 * 1024 * 1024;

    /// Returns the configured watchdog timeout, honoring `MANGO_JS_WATCHDOG_SECS` if set.
    pub fn get_watchdog_timeout(default_secs: u64) -> Duration {
        std::env::var("MANGO_JS_WATCHDOG_SECS")
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .map(Duration::from_secs)
            .unwrap_or_else(|| Duration::from_secs(default_secs))
    }

    pub fn new(document: Document, viewport_width: f32, viewport_height: f32) -> Self {
        Self::new_with_url(document, viewport_width, viewport_height, "about:blank")
    }

    pub fn new_with_url(
        document: Document,
        viewport_width: f32,
        viewport_height: f32,
        page_url: &str,
    ) -> Self {
        Self::new_with_url_and_storage(
            document,
            viewport_width,
            viewport_height,
            page_url,
            Arc::new(Mutex::new(HashMap::new())),
        )
    }

    pub fn new_with_url_and_storage(
        document: Document,
        viewport_width: f32,
        viewport_height: f32,
        page_url: &str,
        local_storage: SharedLocalStorage,
    ) -> Self {
        Self::new_with_url_storage_and_cookies(
            document,
            viewport_width,
            viewport_height,
            page_url,
            local_storage,
            Arc::new(Mutex::new(mango_net::CookieJar::new())),
        )
    }

    pub fn new_with_url_storage_and_cookies(
        document: Document,
        viewport_width: f32,
        viewport_height: f32,
        page_url: &str,
        local_storage: SharedLocalStorage,
        cookie_jar: dom_bindings::CookieStore,
    ) -> Self {
        Self::new_with_url_storage_session_and_cookies(
            document,
            viewport_width,
            viewport_height,
            page_url,
            local_storage,
            Arc::new(Mutex::new(HashMap::new())),
            cookie_jar,
        )
    }

    pub fn new_with_url_storage_session_and_cookies(
        document: Document,
        viewport_width: f32,
        viewport_height: f32,
        page_url: &str,
        local_storage: SharedLocalStorage,
        session_storage: web_apis::SharedSessionStorage,
        cookie_jar: dom_bindings::CookieStore,
    ) -> Self {
        Self::new_with_full_context(
            document,
            viewport_width,
            viewport_height,
            page_url,
            local_storage,
            session_storage,
            cookie_jar,
            None,
        )
    }

    pub fn new_with_full_context(
        document: Document,
        viewport_width: f32,
        viewport_height: f32,
        page_url: &str,
        local_storage: SharedLocalStorage,
        session_storage: web_apis::SharedSessionStorage,
        cookie_jar: dom_bindings::CookieStore,
        resource_cache: Option<Arc<mango_net::ResourceCache>>,
    ) -> Self {
        ensure_tokio_runtime();

        let mut document = document;
        if document.document_url.is_none() && !page_url.is_empty() {
            document.document_url = Some(page_url.to_string());
        }
        let shared_doc: SharedDocument = Rc::new(RefCell::new(document));
        let dom_dirty: DomDirtyFlag = Rc::new(RefCell::new(false));
        let host_relayout_needed = dom_bindings::HostRelayoutFlag::new();
        let event_loop: SharedEventLoop = Rc::new(RefCell::new(EventLoop::new()));
        let console_buffer = console::new_console_buffer();
        let status_text: SharedStatusText = Rc::new(RefCell::new(String::new()));
        let pending_nav: web_apis::SharedPendingNav = Rc::new(RefCell::new(None));
        let pending_open: web_apis::SharedPendingOpenWindow = Rc::new(RefCell::new(None));
        let pending_scroll: web_apis::SharedPendingScroll = Rc::new(RefCell::new(None));
        let raf_pending: web_apis::SharedRafPending = Rc::new(std::cell::Cell::new(false));
        let observers_active = web_apis::SharedObserversActive::new(false);
        let layout_bounds = dom_bindings::LayoutBounds::new();
        let layout_margins = dom_bindings::LayoutMargins::new();
        let layout_grid_tracks = dom_bindings::LayoutGridTracks::new();
        let layout_scroll_sizes = dom_bindings::LayoutScrollSizes::new();
        let cached_stylesheets = dom_bindings::CachedStylesheets::new();
        let external_stylesheets = dom_bindings::ExternalStylesheets::new();
        let css_animations = dom_bindings::CssAnimationsState::new();
        let viewport_scroll: dom_bindings::ViewportScroll = Rc::new(RefCell::new((0.0, 0.0)));
        let layout_callback: dom_bindings::LayoutCallback = Rc::new(RefCell::new(None));
        let layout_margins_callback: dom_bindings::LayoutWithMarginsCallback =
            Rc::new(RefCell::new(None));
        let layout_full_callback: dom_bindings::LayoutFullCallback = Rc::new(RefCell::new(None));
        let hit_test_callback: dom_bindings::HitTestCallback = Rc::new(RefCell::new(None));
        let worker_manager = crate::worker::WorkerManager::new();
        let ws_manager = mango_net::WebSocketManager::new();
        let broadcast_channel_hub = crate::broadcast_channel::BroadcastChannelHub::new();
        let shared_worker_hub = crate::shared_worker::SharedWorkerHub::new();
        let web_locks_engine = crate::web_locks::WebLocksEngine::new();
        let import_maps = Arc::new(Mutex::new(HashMap::new()));

        let rt = Runtime::new().expect("failed to initialize QuickJS runtime");
        rt.set_memory_limit(Self::MAX_HEAP_BYTES);
        rt.set_max_stack_size(2 * 1024 * 1024);

        let interrupt = Arc::new(AtomicBool::new(false));
        let interrupt_cb = interrupt.clone();
        rt.set_interrupt_handler(Some(Box::new(move || interrupt_cb.load(Ordering::Relaxed))));

        let loader = MangoModuleLoader::with_resource_cache(
            page_url,
            import_maps.clone(),
            resource_cache,
        );
        rt.set_loader(loader.clone(), loader);

        rt.set_host_promise_rejection_tracker(Some(Box::new(
            |ctx, promise, reason, is_handled| {
                let globals = ctx.globals();
                let event_type = if is_handled {
                    "rejectionhandled"
                } else {
                    "unhandledrejection"
                };
                if let (Ok(ctor), Ok(dispatch)) = (
                    globals.get::<_, Function<'_>>("PromiseRejectionEvent"),
                    globals.get::<_, Function<'_>>("dispatchEvent"),
                ) {
                    if let Ok(init) = rquickjs::Object::new(ctx.clone()) {
                        let _ = init.set("promise", promise);
                        let _ = init.set("reason", reason);
                        let _ = init.set("cancelable", !is_handled);
                        if let Ok(evt) = ctor.call::<_, rquickjs::Object<'_>>((event_type, init)) {
                            let _ = evt.set("_trusted", true);
                            let _ = dispatch.call::<_, ()>((evt,));
                        }
                    }
                }
            },
        )));

        let ctx = Context::full(&rt).expect("failed to initialize QuickJS context");

        let op_state = Rc::new(RefCell::new(OpState::new()));
        {
            let mut state = op_state.borrow_mut();
            state.put(shared_doc.clone());
            state.put(dom_dirty.clone());
            state.put(host_relayout_needed.clone());
            state.put(event_loop.clone());
            state.put(console_buffer.clone());
            state.put(status_text.clone());
            state.put(pending_nav.clone());
            state.put(pending_open.clone());
            state.put(pending_scroll.clone());
            state.put(raf_pending.clone());
            state.put(observers_active.clone());
            state.put(crate::ops::web::OpLocalStorage(local_storage.clone()));
            state.put(crate::ops::web::OpSessionStorage(session_storage.clone()));
            state.put(layout_bounds.clone());
            state.put(layout_margins.clone());
            state.put(layout_grid_tracks.clone());
            state.put(layout_scroll_sizes.clone());
            state.put(cached_stylesheets.clone());
            state.put(external_stylesheets.clone());
            state.put(css_animations.clone());
            state.put(viewport_scroll.clone());
            state.put(layout_callback.clone());
            state.put(layout_margins_callback.clone());
            state.put(layout_full_callback.clone());
            state.put(hit_test_callback.clone());
            state.put(cookie_jar.clone());
            state.put(mango_net::HttpClient::with_timeout_and_cookie_jar(
                Duration::from_secs(30),
                cookie_jar.clone(),
            ));
            state.put(worker_manager.clone());
            state.put(ws_manager.clone());
            state.put(broadcast_channel_hub.clone());
            state.put(shared_worker_hub.clone());
            state.put(web_locks_engine.clone());
            state.put(crate::ops::web::CrossOriginIsolationState(false));
            state.put(crate::ops::dom::PageUrl(page_url.to_string()));
        }

        ctx.with(|ctx| {
            crate::ops::quickjs_bridge::install_ops(&ctx, op_state.clone())
                .expect("Failed to install QuickJS ops");

            // Precompile static JS shims once per process into QuickJS bytecode so new
            // tabs/runtimes deserialize bytecode via JS_ReadObject instead of re-parsing ~1.8 MB.
            let run_cached_bytecode =
                |label: &str, code: &str, cache: &std::sync::OnceLock<Vec<u8>>| {
                    let bytes = cache.get_or_init(|| {
                        let Ok(compile_rt) = Runtime::new() else {
                            return Vec::new();
                        };
                        let Ok(compile_ctx) = Context::full(&compile_rt) else {
                            return Vec::new();
                        };
                        let Ok(csrc) = std::ffi::CString::new(code) else {
                            return Vec::new();
                        };
                        let Ok(cfile) = std::ffi::CString::new(label) else {
                            return Vec::new();
                        };
                        compile_ctx.with(|cctx| unsafe {
                            let raw = cctx.as_raw().as_ptr();
                            let compiled = rquickjs::qjs::JS_Eval(
                                raw,
                                csrc.as_ptr(),
                                csrc.as_bytes().len() as _,
                                cfile.as_ptr(),
                                (rquickjs::qjs::JS_EVAL_TYPE_GLOBAL
                                    | rquickjs::qjs::JS_EVAL_FLAG_COMPILE_ONLY)
                                    as i32,
                            );
                            if rquickjs::qjs::JS_IsException(compiled) {
                                let exc = rquickjs::qjs::JS_GetException(raw);
                                rquickjs::qjs::JS_FreeValue(raw, exc);
                                return Vec::new();
                            }
                            let mut size: rquickjs::qjs::size_t = 0;
                            let ptr = rquickjs::qjs::JS_WriteObject(
                                raw,
                                &mut size,
                                compiled,
                                rquickjs::qjs::JS_WRITE_OBJ_BYTECODE as i32,
                            );
                            rquickjs::qjs::JS_FreeValue(raw, compiled);
                            if ptr.is_null() || size == 0 {
                                return Vec::new();
                            }
                            let out = std::slice::from_raw_parts(ptr, size as usize).to_vec();
                            rquickjs::qjs::js_free(raw, ptr.cast());
                            out
                        })
                    });

                    if !bytes.is_empty() {
                        let res = unsafe {
                            let raw = ctx.as_raw().as_ptr();
                            let obj = rquickjs::qjs::JS_ReadObject(
                                raw,
                                bytes.as_ptr(),
                                bytes.len() as _,
                                rquickjs::qjs::JS_READ_OBJ_BYTECODE as i32,
                            );
                            if rquickjs::qjs::JS_IsException(obj) {
                                Err(rquickjs::CaughtError::from_error(
                                    &ctx,
                                    rquickjs::Error::Exception,
                                ))
                            } else {
                                let val = rquickjs::qjs::JS_EvalFunction(raw, obj);
                                if rquickjs::qjs::JS_IsException(val) {
                                    let exc_val = rquickjs::Value::from_raw(
                                        ctx.clone(),
                                        rquickjs::qjs::JS_GetException(raw),
                                    );
                                    Err(rquickjs::CaughtError::Value(exc_val))
                                } else {
                                    rquickjs::qjs::JS_FreeValue(raw, val);
                                    Ok(())
                                }
                            }
                        };
                        match res {
                            Ok(()) => return,
                            Err(e) => {
                                let msg = format_caught_error(e);
                                eprintln!("Failed to install {label} (bytecode): {msg}");
                                panic!("Failed to install {label}: {msg}");
                            }
                        }
                    }

                    let mut opts = EvalOptions::default();
                    opts.global = true;
                    opts.strict = false;
                    opts.filename = Some(label.to_string());
                    if let Err(e) = ctx.eval_with_options::<(), _>(code, opts).catch(&ctx) {
                        let msg = format_caught_error(e);
                        eprintln!("Failed to install {label}: {msg}");
                        panic!("Failed to install {label}: {msg}");
                    }
                };

            let run_setup = |label: &str, code: &str| {
                let mut opts = EvalOptions::default();
                opts.global = true;
                opts.strict = false;
                opts.filename = Some(label.to_string());
                if let Err(e) = ctx.eval_with_options::<(), _>(code, opts).catch(&ctx) {
                    let msg = format_caught_error(e);
                    eprintln!("Failed to install {label}: {msg}");
                    panic!("Failed to install {label}: {msg}");
                }
            };

            static PRELUDE_BC: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
            static DOM_SHIM_BC: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
            static WEB_APIS_BC: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();

            run_cached_bytecode("<prelude>", crate::ops::PRELUDE_JS, &PRELUDE_BC);
            run_cached_bytecode("<dom_shim>", crate::dom_bindings::DOM_SHIM, &DOM_SHIM_BC);
            let safe_url = page_url.replace('\\', "\\\\").replace('"', "\\\"");
            let url_init = format!("globalThis._mangoPageUrl = \"{safe_url}\";");
            run_setup("<page_url>", &url_init);
            // Execute the static template directly without cloning/replacing ~1 MB per runtime.
            run_cached_bytecode(
                "<web_apis>",
                crate::web_apis::WEB_APIS_SHIM_TEMPLATE,
                &WEB_APIS_BC,
            );

            let init_script = format!(
                r#"if (typeof _mangoSetLocation === 'function') _mangoSetLocation("{safe_url}");
globalThis.innerWidth = {viewport_width};
globalThis.innerHeight = {viewport_height};
if (typeof globalThis.window !== 'undefined') {{
    globalThis.window.innerWidth = {viewport_width};
    globalThis.window.innerHeight = {viewport_height};
}}
(function() {{
    if (typeof Window !== 'undefined' && Window.prototype && typeof EventTarget !== 'undefined' && EventTarget.prototype) {{
        var _inLookup = false;
        var _wp = new Proxy(EventTarget.prototype, {{
            has: function(t, p) {{
                if (_inLookup) return p in t;
                if (typeof p === 'string' && p.length > 0 && typeof document !== 'undefined') {{
                    if (p in t) return true;
                    if (p.charCodeAt(0) === 95) return false;
                    _inLookup = true;
                    try {{
                        if (typeof document.getElementById === 'function') {{
                            var el = document.getElementById(p);
                            if (el) {{ _inLookup = false; return true; }}
                        }}
                        if (typeof document.getElementsByName === 'function') {{
                            var l = document.getElementsByName(p);
                            if (l && l.length > 0) {{ _inLookup = false; return true; }}
                        }}
                    }} catch(e) {{}}
                    finally {{ _inLookup = false; }}
                }}
                return p in t;
            }},
            get: function(t, p, r) {{
                if (_inLookup) return Reflect.get(t, p, r);
                if (typeof p === 'string' && p.length > 0 && typeof document !== 'undefined') {{
                    if (p in t) return Reflect.get(t, p, r);
                    if (p.charCodeAt(0) === 95) return undefined;
                    _inLookup = true;
                    try {{
                        if (typeof document.getElementById === 'function') {{
                            var el = document.getElementById(p);
                            if (el) {{ _inLookup = false; return el; }}
                        }}
                        if (typeof document.getElementsByName === 'function') {{
                            var l = document.getElementsByName(p);
                            if (l && l.length > 0) {{
                                _inLookup = false;
                                return l.length === 1 ? l[0] : l;
                            }}
                        }}
                    }} catch(e) {{}}
                    finally {{ _inLookup = false; }}
                }}
                return Reflect.get(t, p, r);
            }}
        }});
        try {{
            Object.setPrototypeOf(Window.prototype, _wp);
        }} catch(e) {{}}
    }}
}})();"#
            );
            run_setup("<init>", &init_script);
        });

        Self {
            ctx,
            rt,
            op_state,
            interrupt,
            event_loop,
            console_buffer,
            document: shared_doc,
            dom_dirty,
            host_relayout_needed,
            status_text,
            pending_nav,
            pending_open,
            pending_scroll,
            raf_pending,
            observers_active,
            local_storage,
            session_storage,
            layout_bounds,
            layout_margins,
            layout_grid_tracks,
            layout_scroll_sizes,
            cached_stylesheets,
            external_stylesheets,
            css_animations,
            viewport_scroll,
            layout_callback,
            layout_margins_callback,
            layout_full_callback,
            hit_test_callback,
            cookie_jar,
            worker_manager,
            ws_manager,
            broadcast_channel_hub,
            shared_worker_hub,
            web_locks_engine,
            import_maps,
            execution_disabled: false,
            last_gc: std::time::Instant::now(),
        }
    }

    pub(crate) fn drain_pending_jobs(&self) {
        if self.rt.is_job_pending() && !self.interrupt.load(Ordering::Relaxed) {
            self.ctx.with(|ctx| {
                let _ = ctx.drain_jobs();
            });
        }
    }

    fn enforce_heap_budget(&mut self) -> Result<(), String> {
        if self.execution_disabled {
            return Err("page JavaScript disabled after memory budget exceeded".to_string());
        }
        let used = self.heap_size_bytes();
        if used > Self::MAX_HEAP_BYTES {
            self.gc();
            let used_after = self.heap_size_bytes();
            if used_after > Self::MAX_HEAP_BYTES {
                self.execution_disabled = true;
                self.clear_timers();
                log::error!(
                    "Disabling page JavaScript at {} MiB (budget {} MiB)",
                    used_after / (1024 * 1024),
                    Self::MAX_HEAP_BYTES / (1024 * 1024)
                );
                return Err("page JavaScript memory budget exceeded".to_string());
            }
        }
        Ok(())
    }

    /// Registers mappings from a `<script type="importmap">` JSON string.
    pub fn register_import_map(&mut self, json_str: &str) {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(json_str)
            && let Some(imports) = val.get("imports").and_then(|v| v.as_object())
            && let Ok(mut map) = self.import_maps.lock()
        {
            for (k, v) in imports {
                if let Some(target) = v.as_str() {
                    map.insert(k.clone(), target.to_string());
                }
            }
        }
    }

    pub fn invalidate_cached_stylesheets(&self) {
        self.cached_stylesheets.borrow_mut().take();
    }

    pub fn worker_manager(&self) -> crate::worker::WorkerManager {
        self.worker_manager.clone()
    }

    pub fn ws_manager(&self) -> mango_net::WebSocketManager {
        self.ws_manager.clone()
    }

    pub fn broadcast_channel_hub(&self) -> crate::broadcast_channel::BroadcastChannelHub {
        self.broadcast_channel_hub.clone()
    }

    pub fn shared_worker_hub(&self) -> crate::shared_worker::SharedWorkerHub {
        self.shared_worker_hub.clone()
    }

    pub fn web_locks_engine(&self) -> crate::web_locks::WebLocksEngine {
        self.web_locks_engine.clone()
    }

    pub fn set_idle(&mut self, _is_idle: bool) {}

    /// Computes a scaled execution timeout based on script size.
    pub fn compute_scaled_timeout(source_len: usize, base_timeout: Duration) -> Duration {
        if source_len < LARGE_SCRIPT_THRESHOLD {
            return base_timeout;
        }
        let extra_kb = (source_len - LARGE_SCRIPT_THRESHOLD) / 1024;
        let extra_ms = (extra_kb as u64) * 2;
        let scaled = base_timeout.saturating_add(Duration::from_millis(extra_ms));
        let cap = MAX_LARGE_SCRIPT_TIMEOUT.max(base_timeout);
        scaled.min(cap)
    }

    pub fn execute_module(&mut self, source: &str) -> Result<(), String> {
        self.execute_module_with_name_and_timeout("<module>", source, Duration::from_secs(30))
    }

    pub fn execute_module_with_timeout(
        &mut self,
        source: &str,
        timeout: Duration,
    ) -> Result<(), String> {
        self.execute_module_with_name_and_timeout("<module>", source, timeout)
    }

    pub fn execute_module_with_name_and_timeout(
        &mut self,
        name: &str,
        source: &str,
        timeout: Duration,
    ) -> Result<(), String> {
        self.enforce_heap_budget()?;
        let effective_timeout = Self::compute_scaled_timeout(source.len(), timeout);
        let watchdog = ExecutionWatchdog::new(
            self.interrupt.clone(),
            effective_timeout,
            "mango-js-module-watchdog",
        );

        static MODULE_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let specifier = if name.starts_with("http://") || name.starts_with("https://") {
            name.to_string()
        } else {
            format!(
                "mango://module_{}.js",
                MODULE_COUNTER.fetch_add(1, Ordering::Relaxed)
            )
        };

        let result: Result<(), String> = self.ctx.with(|ctx| {
            match Module::evaluate(ctx.clone(), specifier.as_str(), source).catch(&ctx) {
                Ok(_promise) => Ok(()),
                Err(e) => Err(format!("Module eval error: {}", format_caught_error(e))),
            }
        });
        if result.is_ok() {
            self.drain_pending_jobs();
        }
        let timed_out = watchdog.finish();
        if timed_out {
            return Err(format!(
                "JS module execution timed out after {:?}",
                effective_timeout
            ));
        }
        result
    }

    pub fn execute_script(&mut self, source: &str) -> Result<(), String> {
        self.execute_script_with_name_and_timeout("<script>", source, Duration::from_secs(30))
    }

    pub fn execute_internal_script(&mut self, source: &str) -> Result<(), String> {
        self.ctx.with(|ctx| {
            let mut opts = EvalOptions::default();
            opts.global = true;
            opts.strict = false;
            opts.filename = Some("<internal>".to_string());
            ctx.eval_with_options::<(), _>(source, opts)
                .catch(&ctx)
                .map_err(format_caught_error)
        })
    }

    pub fn set_current_script(&mut self, node_id: Option<mango_html::NodeId>) {
        let code = match node_id {
            Some(id) => {
                let js_id = mango_html::dom::node_id_to_js(id);
                format!(
                    "if (typeof globalThis.__setCurrentScript === 'function') globalThis.__setCurrentScript({js_id});"
                )
            }
            None => "if (typeof globalThis.__setCurrentScript === 'function') globalThis.__setCurrentScript(null);".to_string(),
        };
        let _ = self.execute_internal_script(&code);
    }

    pub fn set_current_script_url(&mut self, url: &str) {
        if let Ok(json_name) = serde_json::to_string(url) {
            let _ = self.execute_internal_script(&format!(
                "if (typeof globalThis.__setCurrentScriptUrl === 'function') globalThis.__setCurrentScriptUrl({json_name});"
            ));
        }
    }

    pub fn execute_script_with_timeout(
        &mut self,
        source: &str,
        timeout: Duration,
    ) -> Result<(), String> {
        self.execute_script_with_name_and_timeout("<script>", source, timeout)
    }

    pub fn execute_script_with_name_and_timeout(
        &mut self,
        name: &str,
        source: &str,
        timeout: Duration,
    ) -> Result<(), String> {
        self.enforce_heap_budget()?;
        let effective_timeout = Self::compute_scaled_timeout(source.len(), timeout);
        let watchdog = ExecutionWatchdog::new(
            self.interrupt.clone(),
            effective_timeout,
            "mango-js-watchdog",
        );

        let result: Result<(), String> = self.ctx.with(|ctx| {
            let mut opts = EvalOptions::default();
            opts.global = true;
            opts.strict = false;
            opts.filename = Some(name.to_string());
            ctx.eval_with_options::<(), _>(source, opts)
                .catch(&ctx)
                .map_err(format_caught_error)
        });
        if result.is_ok() {
            self.drain_pending_jobs();
        }
        let timed_out = watchdog.finish();

        if timed_out {
            log::warn!(
                "JS execution of '{name}' timed out after {:?} and was safely terminated",
                effective_timeout
            );
            return Err(format!(
                "JS execution timed out after {:?}",
                effective_timeout
            ));
        }

        match result {
            Ok(()) => Ok(()),
            Err(err_str) => {
                if err_str.contains("interrupted") {
                    return Err(format!("JS execution of '{name}' was terminated"));
                }
                if (err_str.contains("import") && err_str.contains("module"))
                    || (err_str.contains("export") && err_str.contains("module"))
                    || err_str.contains("unexpected token 'export'")
                    || err_str.contains("unsupported keyword: export")
                    || err_str.contains("unsupported keyword: import")
                {
                    return self.execute_module_with_name_and_timeout(
                        name,
                        source,
                        effective_timeout,
                    );
                }
                let err_msg = format!("JS Error in '{name}': {err_str}");
                log::warn!("{err_msg}");
                Err(err_msg)
            }
        }
    }

    /// Evaluates a JavaScript expression and returns its string result.
    pub fn eval(&mut self, source: &str) -> Result<String, String> {
        let effective_timeout = Self::compute_scaled_timeout(source.len(), Duration::from_secs(5));
        let watchdog = ExecutionWatchdog::new(
            self.interrupt.clone(),
            effective_timeout,
            "mango-eval-watchdog",
        );
        let result: Result<String, String> = self.ctx.with(|ctx| {
            let mut opts = EvalOptions::default();
            opts.global = true;
            opts.strict = false;
            opts.filename = Some("<eval>".to_string());
            let val: Value<'_> = ctx
                .eval_with_options(source, opts)
                .catch(&ctx)
                .map_err(|e| format!("JS Error: {}", format_caught_error(e)))?;
            let s = if val.is_undefined() {
                "undefined".to_string()
            } else if val.is_null() {
                "null".to_string()
            } else if let Some(s) = val.as_string() {
                s.to_string().unwrap_or_default()
            } else {
                Coerced::<String>::from_js(&ctx, val)
                    .map(|c| c.0)
                    .unwrap_or_default()
            };
            Ok(s)
        });
        if result.is_ok() {
            self.drain_pending_jobs();
        }
        if watchdog.finish() {
            return Err("JavaScript evaluation timed out".to_string());
        }
        result
    }

    pub fn maybe_idle_gc(&mut self) {
        if self.last_gc.elapsed() >= Duration::from_secs(30) {
            self.last_gc = std::time::Instant::now();
            self.idle_gc();
        }
    }

    fn prune_detached_wrappers(&mut self) {
        let _ = self.execute_internal_script(
            "if (typeof globalThis._pruneDetachedPinnedWrappers === 'function') globalThis._pruneDetachedPinnedWrappers();",
        );
    }

    pub fn idle_gc(&mut self) {
        self.prune_detached_wrappers();
        self.rt.run_gc();
        self.run_jobs();
    }

    /// Processes any expired timers and drains promise microtasks.
    /// Returns `true` if the DOM was mutated.
    pub fn tick(&mut self) -> bool {
        self.run_jobs();

        const MAX_CALLBACKS_PER_TICK: usize = 5;
        let callback_timeout = Self::get_watchdog_timeout(5);
        let scripts = self
            .event_loop
            .borrow_mut()
            .drain_due_limited(MAX_CALLBACKS_PER_TICK);
        for s in scripts {
            let _ = self.execute_script_with_name_and_timeout("<event_loop>", &s, callback_timeout);
            self.run_jobs();
        }

        let dirty = *self.dom_dirty.borrow();
        if dirty {
            *self.dom_dirty.borrow_mut() = false;
        }
        dirty
    }

    pub fn has_pending_animation_frames(&self) -> bool {
        self.raf_pending.get()
    }

    pub fn set_host_drives_observers(&mut self, host_driven: bool) {
        let script = if host_driven {
            "globalThis._mangoHostDrivesObservers = true;"
        } else {
            "globalThis._mangoHostDrivesObservers = false;"
        };
        let _ = self.execute_script(script);
    }

    pub fn run_animation_frame_callbacks_only(&mut self, timestamp: f64) -> bool {
        self.run_jobs();

        self.raf_pending.set(false);
        let code = format!(
            "if (typeof _mangoRunAnimationFrames === 'function') _mangoRunAnimationFrames({}); else 0;",
            timestamp
        );
        let _ =
            self.execute_script_with_name_and_timeout("<raf>", &code, Duration::from_millis(2500));
        self.run_jobs();

        let dirty = *self.dom_dirty.borrow();
        if dirty {
            *self.dom_dirty.borrow_mut() = false;
        }
        dirty
    }

    pub fn run_animation_frame_callbacks(&mut self, timestamp: f64) -> bool {
        self.run_jobs();

        self.raf_pending.set(false);
        let code = format!(
            "if (typeof _mangoRunAnimationFrames === 'function') _mangoRunAnimationFrames({}); else 0;",
            timestamp
        );
        let _ =
            self.execute_script_with_name_and_timeout("<raf>", &code, Duration::from_millis(2500));
        self.run_jobs();

        if self.observers_active.get() {
            let _ = self.execute_script_with_name_and_timeout(
                "<observers>",
                "if (typeof _mangoNotifyObservers === 'function') _mangoNotifyObservers();",
                Duration::from_millis(1000),
            );
            self.run_jobs();
        }

        let dirty = *self.dom_dirty.borrow();
        if dirty {
            *self.dom_dirty.borrow_mut() = false;
        }
        dirty
    }

    pub fn notify_observers(&mut self) -> bool {
        if !self.observers_active.get() {
            return false;
        }
        let _ = self.execute_script_with_name_and_timeout(
            "<observers>",
            "if (typeof _mangoNotifyObservers === 'function') _mangoNotifyObservers();",
            Duration::from_millis(1000),
        );
        self.run_jobs();
        let dirty = *self.dom_dirty.borrow();
        if dirty {
            *self.dom_dirty.borrow_mut() = false;
        }
        dirty
    }

    pub fn has_pending_event_loop_work(&self) -> bool {
        self.has_pending_animation_frames()
            || self
                .event_loop
                .borrow()
                .has_expeditable_work(Duration::from_millis(250))
    }

    pub fn run_animation_frame(&mut self) {
        self.run_animation_frame_callbacks(0.0);
        self.event_loop.borrow_mut().expedite_timers();
        let _ = self.tick();
        self.run_jobs();
    }

    pub fn pump_event_loop(&mut self, max_frames: usize) {
        for _ in 0..max_frames {
            self.run_animation_frame_callbacks(0.0);
            let pending = self.event_loop.borrow_mut().expedite_timers();
            if pending == 0 && !self.has_pending_animation_frames() {
                self.run_jobs();
                break;
            }
            let _ = self.tick();
            self.run_jobs();
        }
    }

    pub fn run_jobs(&mut self) {
        let watchdog = ExecutionWatchdog::new(
            self.interrupt.clone(),
            Self::get_watchdog_timeout(5),
            "mango-job-queue-watchdog",
        );
        self.drain_pending_jobs();
        if watchdog.finish() {
            log::warn!("JavaScript job queue exceeded its budget");
        }
    }

    pub fn clear_timers(&mut self) {
        self.event_loop.borrow_mut().clear_all();
    }

    pub fn has_pending_timers(&self) -> bool {
        self.event_loop.borrow().has_pending_timers() || self.has_pending_animation_frames()
    }

    pub fn has_due_timers(&self) -> bool {
        self.event_loop.borrow().has_due_timers()
    }

    pub fn next_timer_deadline(&self) -> Option<std::time::Instant> {
        let timer_deadline = self.event_loop.borrow().next_deadline();
        if self.has_pending_animation_frames() {
            let raf_deadline = std::time::Instant::now() + Duration::from_millis(16);
            match timer_deadline {
                Some(td) => Some(td.min(raf_deadline)),
                None => Some(raf_deadline),
            }
        } else {
            timer_deadline
        }
    }

    pub fn heap_size_bytes(&mut self) -> usize {
        self.rt.memory_usage().memory_used_size.max(0) as usize
    }

    /// Returns QuickJS used, malloced, reserved, atom, and object memory bytes.
    pub fn heap_memory_stats(&mut self) -> [usize; 5] {
        let u = self.rt.memory_usage();
        [
            u.memory_used_size.max(0) as usize,
            u.malloc_size.max(0) as usize,
            u.malloc_limit.max(0) as usize,
            u.atom_size.max(0) as usize,
            u.obj_size.max(0) as usize,
        ]
    }

    pub fn perform_idle_gc_step(&mut self) {
        self.prune_detached_wrappers();
        self.rt.run_gc();
        self.run_jobs();
    }

    pub fn purge_memory(&mut self) {
        self.prune_detached_wrappers();
        self.rt.run_gc();
        self.run_jobs();
    }

    pub fn force_gc(&mut self) {
        self.gc();
    }

    pub fn gc(&mut self) {
        self.prune_detached_wrappers();
        self.rt.run_gc();
        self.run_jobs();
    }
}

impl Drop for JsRuntime {
    fn drop(&mut self) {
        self.clear_timers();
        if let Ok(doc) = self.document.try_borrow() {
            mango_canvas::remove_canvases_for_document(doc.id());
        }
        self.worker_manager.terminate_all();
        // Free any secondary realm JSContexts before the owning JSRuntime drops.
        if let Ok(mut state) = self.op_state.try_borrow_mut()
            && let Some(table) = state.try_borrow_mut::<crate::ops::realm::RealmTable>()
        {
            table.clear();
        }
    }
}
