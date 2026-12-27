//! Multi-context Shared Workers implementation (WHATWG HTML § 10.1.2).
//!
//! Provides singleton background JavaScript worker threads shared across multiple
//! browsing contexts (tabs, windows, iframes) of the same origin.
//! Communication is mediated through entangled `MessagePort` instances passed
//! via the `connect` event.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use crate::op_compat::OpState;

static NEXT_PORT_ID: AtomicU64 = AtomicU64::new(1);

/// Inbound messages to the shared worker thread.
#[derive(Debug)]
pub enum SharedWorkerInboundMsg {
    ConnectPort(u64),
    PostMessage { port_id: u64, message: String },
    ClosePort(u64),
    Terminate,
}

/// Key that uniquely identifies a singleton SharedWorker.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SharedWorkerKey {
    pub origin: String,
    pub script_url: String,
    pub name: String,
}

impl SharedWorkerKey {
    pub fn new(
        origin: impl Into<String>,
        script_url: impl Into<String>,
        name: impl Into<String>,
    ) -> Self {
        Self {
            origin: origin.into(),
            script_url: script_url.into(),
            name: name.into(),
        }
    }
}

/// Active handle to a shared worker background thread.
pub struct SharedWorkerHandle {
    pub tx: Sender<SharedWorkerInboundMsg>,
    pub thread: Option<JoinHandle<()>>,
    pub ports: Vec<u64>,
}

/// Hub managing all active singleton SharedWorker threads across the browser.
#[derive(Clone, Default)]
pub struct SharedWorkerHub {
    workers: Arc<Mutex<HashMap<SharedWorkerKey, SharedWorkerHandle>>>,
    port_to_key: Arc<Mutex<HashMap<u64, SharedWorkerKey>>>,
    controls: Arc<Mutex<HashMap<SharedWorkerKey, Arc<SharedWorkerControl>>>>,
}

struct SharedWorkerControl {
    running: Arc<AtomicBool>,
    interrupt: Arc<AtomicBool>,
}

impl SharedWorkerHub {
    pub fn new() -> Self {
        Self {
            workers: Arc::new(Mutex::new(HashMap::new())),
            port_to_key: Arc::new(Mutex::new(HashMap::new())),
            controls: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Allocates a unique ID for a new MessagePort connection.
    pub fn next_port_id(&self) -> u64 {
        NEXT_PORT_ID.fetch_add(1, Ordering::Relaxed)
    }

    /// Connects to an existing shared worker or spawns a new dedicated thread.
    pub fn connect(
        &self,
        key: SharedWorkerKey,
        port_id: u64,
        task_queue: Arc<Mutex<Vec<String>>>,
        blobs: crate::worker::BlobRegistry,
    ) -> Result<(), String> {
        let mut workers = self.workers.lock().map_err(|e| e.to_string())?;

        // Track port to worker mapping
        if let Ok(mut map) = self.port_to_key.lock() {
            map.insert(port_id, key.clone());
        }

        if let Some(handle) = workers.get_mut(&key) {
            handle.ports.push(port_id);
            handle
                .tx
                .send(SharedWorkerInboundMsg::ConnectPort(port_id))
                .map_err(|e| format!("Failed to send connect to shared worker: {e}"))?;
            return Ok(());
        }

        // Spawn new shared worker OS thread
        let (tx, rx) = mpsc::channel::<SharedWorkerInboundMsg>();
        let worker_key = key.clone();
        let target_script = key.script_url.clone();
        let origin = key.origin.clone();
        let name = key.name.clone();
        let control = Arc::new(SharedWorkerControl {
            running: Arc::new(AtomicBool::new(true)),
            interrupt: Arc::new(AtomicBool::new(false)),
        });
        if let Ok(mut controls) = self.controls.lock() {
            controls.insert(worker_key.clone(), control.clone());
        }
        let worker_control = control;

        let thread_handle = thread::Builder::new()
            .name(format!("mango-shared-worker-{}", key.name))
            .spawn(move || {
                run_shared_worker_thread(
                    name,
                    target_script,
                    origin,
                    rx,
                    blobs,
                    task_queue,
                    worker_control,
                );
            })
            .ok();

        // Send initial connect
        let _ = tx.send(SharedWorkerInboundMsg::ConnectPort(port_id));

        let handle = SharedWorkerHandle {
            tx,
            thread: thread_handle,
            ports: vec![port_id],
        };
        workers.insert(worker_key, handle);
        Ok(())
    }

    /// Posts a message from a client MessagePort into the shared worker thread.
    pub fn post_message(&self, port_id: u64, message: &str) -> Result<(), String> {
        let key = {
            let map = self.port_to_key.lock().map_err(|e| e.to_string())?;
            map.get(&port_id)
                .cloned()
                .ok_or_else(|| format!("Unknown port {}", port_id))?
        };

        let workers = self.workers.lock().map_err(|e| e.to_string())?;
        if let Some(handle) = workers.get(&key) {
            handle
                .tx
                .send(SharedWorkerInboundMsg::PostMessage {
                    port_id,
                    message: message.to_string(),
                })
                .map_err(|e| format!("Failed to post to shared worker: {e}"))
        } else {
            Err("Shared worker not found".to_string())
        }
    }

    /// Closes a port connection to a shared worker.
    pub fn close_port(&self, port_id: u64) {
        let key_opt = if let Ok(mut map) = self.port_to_key.lock() {
            map.remove(&port_id)
        } else {
            None
        };

        if let Some(key) = key_opt
            && let Ok(mut workers) = self.workers.lock()
            && let Some(handle) = workers.get_mut(&key)
        {
            let _ = handle.tx.send(SharedWorkerInboundMsg::ClosePort(port_id));
            handle.ports.retain(|&p| p != port_id);
            if handle.ports.is_empty() {
                // Remove under the map lock, then interrupt outside it. A
                // worker may be running arbitrary page code and must never
                // make the caller (often the UI thread) wait in join().
                if let Some(mut handle) = workers.remove(&key) {
                    let control = self
                        .controls
                        .lock()
                        .ok()
                        .and_then(|mut map| map.remove(&key));
                    if let Some(control) = control {
                        stop_shared_worker(&control);
                    }
                    let _ = handle.tx.send(SharedWorkerInboundMsg::Terminate);
                    handle.thread.take();
                }
            }
        }
    }

    /// Shuts down all active shared workers immediately.
    pub fn terminate_all(&self) {
        let workers = self
            .workers
            .lock()
            .map(|mut workers| workers.drain().collect::<Vec<_>>());
        if let Ok(workers) = workers {
            let controls = self
                .controls
                .lock()
                .map(|mut controls| std::mem::take(&mut *controls))
                .unwrap_or_default();
            if let Ok(mut ports) = self.port_to_key.lock() {
                ports.clear();
            }
            for (key, mut handle) in workers {
                if let Some(control) = controls.get(&key) {
                    stop_shared_worker(control);
                }
                let _ = handle.tx.send(SharedWorkerInboundMsg::Terminate);
                handle.thread.take();
            }
        }
    }

    /// Returns the number of currently active shared workers.
    pub fn active_count(&self) -> usize {
        self.workers.lock().map(|w| w.len()).unwrap_or(0)
    }
}

impl Drop for SharedWorkerHub {
    fn drop(&mut self) {
        self.terminate_all();
    }
}

// ── Shared Worker V8 Thread Runner ───────────────────────────────────────────

struct SharedWorkerState {
    _name: String,
    base_url: String,
    blobs: crate::worker::BlobRegistry,
    main_tasks: Arc<Mutex<Vec<String>>>,
    is_running: Arc<AtomicBool>,
}

fn op_shared_worker_post_port_message(state: &mut OpState, port_id: u32, text: String) {
    if let Some(ws) = state.try_borrow::<SharedWorkerState>() {
        let escaped = serde_json::to_string(&text).unwrap_or_else(|_| format!("\"{}\"", text));
        let cmd = format!(
            "if (typeof _mangoDispatchSharedPortMessage === 'function') {{ \
                _mangoDispatchSharedPortMessage({}, {}); \
            }}",
            port_id, escaped
        );
        if let Ok(mut q) = ws.main_tasks.lock() {
            q.push(cmd);
        }
        mango_core::wake_event_loop();
    }
}

fn op_shared_worker_close(state: &mut OpState) {
    if let Some(ws) = state.try_borrow::<SharedWorkerState>() {
        ws.is_running.store(false, Ordering::Relaxed);
    }
}

fn op_shared_worker_load_script(state: &mut OpState, url: String) -> Option<String> {
    if let Some(ws) = state.try_borrow::<SharedWorkerState>() {
        crate::worker::resolve_script_content(&url, &ws.base_url, &ws.blobs).ok()
    } else {
        None
    }
}

fn install_shared_worker_ops<'js>(
    ctx: &rquickjs::Ctx<'js>,
    op_state: std::rc::Rc<std::cell::RefCell<OpState>>,
) -> rquickjs::Result<()> {
    use crate::ops::quickjs_bridge::{FromQjsArg, ensure_deno_ops_object, make_js_op};
    use rquickjs::Value;
    let ops = ensure_deno_ops_object(ctx)?;

    {
        let st = std::rc::Rc::clone(&op_state);
        ops.set(
            "op_shared_worker_post_port_message",
            make_js_op(ctx, move |ctx, args| {
                let port_id = u32::from_qjs_arg(
                    &ctx,
                    args.0
                        .first()
                        .cloned()
                        .unwrap_or_else(|| Value::new_undefined(ctx.clone())),
                )?;
                let text = String::from_qjs_arg(
                    &ctx,
                    args.0
                        .get(1)
                        .cloned()
                        .unwrap_or_else(|| Value::new_undefined(ctx.clone())),
                )?;
                op_shared_worker_post_port_message(&mut st.borrow_mut(), port_id, text);
                Ok(Value::new_undefined(ctx.clone()))
            })?,
        )?;
    }
    {
        let st = std::rc::Rc::clone(&op_state);
        ops.set(
            "op_shared_worker_close",
            make_js_op(ctx, move |ctx, _args| {
                op_shared_worker_close(&mut st.borrow_mut());
                Ok(Value::new_undefined(ctx.clone()))
            })?,
        )?;
    }
    {
        let st = std::rc::Rc::clone(&op_state);
        ops.set(
            "op_shared_worker_load_script",
            make_js_op(ctx, move |ctx, args| {
                let url = String::from_qjs_arg(
                    &ctx,
                    args.0
                        .first()
                        .cloned()
                        .unwrap_or_else(|| Value::new_undefined(ctx.clone())),
                )?;
                match op_shared_worker_load_script(&mut st.borrow_mut(), url) {
                    Some(code) => Ok(rquickjs::String::from_str(ctx.clone(), &code)?.into_value()),
                    None => Ok(Value::new_null(ctx.clone())),
                }
            })?,
        )?;
        ops.set(
            "op_shared_worker_random_bytes",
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

fn run_shared_worker_thread(
    name: String,
    script_url: String,
    base_url: String,
    rx: Receiver<SharedWorkerInboundMsg>,
    blobs: crate::worker::BlobRegistry,
    main_tasks: Arc<Mutex<Vec<String>>>,
    control: Arc<SharedWorkerControl>,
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
    let interrupt_cb = control.interrupt.clone();
    rt.set_interrupt_handler(Some(Box::new(move || interrupt_cb.load(Ordering::Relaxed))));
    let Ok(ctx) = rquickjs::Context::full(&rt) else {
        return;
    };

    let op_state = std::rc::Rc::new(std::cell::RefCell::new(OpState::new()));
    op_state.borrow_mut().put(SharedWorkerState {
        _name: name.clone(),
        base_url: base_url.clone(),
        blobs: blobs.clone(),
        main_tasks: main_tasks.clone(),
        is_running: control.running.clone(),
    });

    let _ = ctx.with(|ctx| install_shared_worker_ops(&ctx, op_state.clone()));

    let exec_sw = |label: &str, code: &str| {
        use rquickjs::CatchResultExt;
        ctx.with(|ctx| {
            let mut opts = rquickjs::context::EvalOptions::default();
            opts.global = true;
            opts.strict = false;
            opts.filename = Some(label.to_string());
            let _ = ctx.eval_with_options::<(), _>(code, opts).catch(&ctx);
        });
    };

    // Install SharedWorkerGlobalScope shim
    let href_json = serde_json::to_string(&script_url).unwrap_or_else(|_| "\"\"".to_string());
    let init_shim = format!(
        r#"
        const _ops = Deno.core.ops;
        globalThis.self = globalThis;
        globalThis.name = {:?};
        globalThis.onconnect = null;
        globalThis._ports = {{}};
        globalThis._listeners = {{}};
        var _swHref = {};
        globalThis.location = {{
            href: _swHref,
            origin: "null",
            protocol: "about:",
            host: "",
            hostname: "",
            pathname: _swHref,
            search: "",
            hash: "",
            toString: function() {{ return this.href; }}
        }};
        try {{
            var _lm = /^([a-zA-Z][a-zA-Z0-9+.-]*:)\/\/([^\/?#]*)([^?#]*)(\?[^#]*)?(#.*)?$/.exec(_swHref);
            if (_lm) {{
                globalThis.location = {{
                    href: _swHref,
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
        }} catch(e) {{}}
        globalThis.crypto = {{
            getRandomValues: function(buf) {{
                if (buf && buf.length !== undefined) {{
                    if (buf.length > 65536) {{
                        throw new RangeError("Failed to execute 'getRandomValues': The ArrayBufferView's byte length exceeds 65536.");
                    }}
                    var bytes = _ops.op_shared_worker_random_bytes(buf.length);
                    for (var i = 0; i < buf.length; i++) buf[i] = bytes[i];
                }}
                return buf;
            }},
            randomUUID: function() {{
                var bytes = _ops.op_shared_worker_random_bytes(16);
                bytes[6] = (bytes[6] & 0x0f) | 0x40;
                bytes[8] = (bytes[8] & 0x3f) | 0x80;
                var hex = [];
                for (var i = 0; i < 16; i++) hex.push((bytes[i] + 0x100).toString(16).slice(1));
                return hex.slice(0, 4).join("") + "-" + hex.slice(4, 6).join("") + "-" + hex.slice(6, 8).join("") + "-" + hex.slice(8, 10).join("") + "-" + hex.slice(10, 16).join("");
            }}
        }};
        globalThis.importScripts = function() {{
            for (var i = 0; i < arguments.length; i++) {{
                var code = _ops.op_shared_worker_load_script(String(arguments[i]));
                if (code == null) throw new Error("importScripts failed to load script: " + arguments[i]);
                (0, eval)(code);
            }}
        }};

        globalThis.addEventListener = function(type, fn) {{
            if (!this._listeners[type]) this._listeners[type] = [];
            this._listeners[type].push(fn);
        }};
        globalThis.removeEventListener = function(type, fn) {{
            if (!this._listeners[type]) return;
            this._listeners[type] = this._listeners[type].filter(f => f !== fn);
        }};
        globalThis.dispatchEvent = function(evt) {{
            if (evt.type === 'connect' && typeof this.onconnect === 'function') {{
                try {{ this.onconnect(evt); }} catch(e) {{}}
            }}
            const list = this._listeners[evt.type] || [];
            for (const f of list) {{
                try {{ f.call(this, evt); }} catch(e) {{}}
            }}
            return true;
        }};

        function SharedWorkerPort(portId) {{
            this._portId = portId;
            this._onmessage = null;
            this._listeners = {{}};
            this._started = false;
            this._queue = [];
            this._closed = false;
        }}
        Object.defineProperty(SharedWorkerPort.prototype, 'onmessage', {{
            get: function() {{ return this._onmessage; }},
            set: function(fn) {{
                this._onmessage = typeof fn === 'function' ? fn : null;
                if (this._onmessage) this.start();
            }},
            configurable: true,
            enumerable: true
        }});
        SharedWorkerPort.prototype.start = function() {{
            if (this._closed) return;
            this._started = true;
            while (this._queue.length > 0) {{
                const msg = this._queue.shift();
                this._dispatch(msg);
            }}
        }};
        SharedWorkerPort.prototype.close = function() {{
            this._closed = true;
            this._queue = [];
            delete globalThis._ports[this._portId];
        }};
        SharedWorkerPort.prototype.postMessage = function(data) {{
            if (this._closed) return;
            var payload = JSON.stringify(data);
            _ops.op_shared_worker_post_port_message(this._portId, payload === undefined ? "null" : payload);
        }};
        SharedWorkerPort.prototype.addEventListener = function(t, fn) {{
            if (!this._listeners[t]) this._listeners[t] = [];
            this._listeners[t].push(fn);
        }};
        SharedWorkerPort.prototype._dispatch = function(data) {{
            if (this._closed) return;
            const ev = (typeof globalThis.MessageEvent === 'function')
                ? new globalThis.MessageEvent('message', {{ data: data }})
                : {{ type: 'message', data: data }};
            if (typeof this._onmessage === 'function') {{
                try {{ this._onmessage(ev); }} catch(e) {{}}
            }}
            const list = this._listeners['message'] || [];
            for (const f of list) {{
                try {{ f.call(this, ev); }} catch(e) {{}}
            }}
        }};

        globalThis._mangoConnectPort = function(portId) {{
            const port = new SharedWorkerPort(portId);
            globalThis._ports[portId] = port;
            const evt = {{
                type: 'connect',
                ports: [port]
            }};
            globalThis.dispatchEvent(evt);
        }};

        globalThis._mangoDeliverPortMessage = function(portId, jsonStr) {{
            const port = globalThis._ports[portId];
            if (port) {{
                var data;
                try {{ data = JSON.parse(jsonStr); }} catch(e) {{ data = jsonStr; }}
                if (port._started || port.onmessage) {{
                    port._dispatch(data);
                }} else {{
                    port._queue.push(data);
                }}
            }}
        }};

        globalThis.close = function() {{
            _ops.op_shared_worker_close();
        }};
        "#,
        name, href_json
    );

    if !control.running.load(Ordering::Acquire) {
        return;
    }
    exec_sw("<shared-worker-init>", &init_shim);
    exec_sw("<worker_platform>", crate::web_apis::WORKER_WEB_APIS_SHIM);

    // Fetch and execute the worker script
    let script_source = crate::worker::resolve_script_content(&script_url, &base_url, &blobs)
        .unwrap_or_else(|e| {
            let msg = serde_json::to_string(&format!("Failed to load shared worker: {e}"))
                .unwrap_or_else(|_| "\"Failed to load shared worker\"".to_string());
            format!("console.error({msg});")
        });

    if control.running.load(Ordering::Acquire) {
        exec_sw(&script_url, &script_source);
    }

    // Event pump: block when idle instead of polling at 200 Hz.
    while control.running.load(Ordering::Acquire) {
        let first_msg = match rx.recv() {
            Ok(msg) => msg,
            Err(_) => break,
        };
        let mut msg_opt = Some(first_msg);
        while let Some(msg) = msg_opt {
            match msg {
                SharedWorkerInboundMsg::ConnectPort(port_id) => {
                    let code = format!("globalThis._mangoConnectPort({});", port_id);
                    exec_sw("<connect>", &code);
                }
                SharedWorkerInboundMsg::PostMessage { port_id, message } => {
                    let escaped =
                        serde_json::to_string(&message).unwrap_or_else(|_| "\"\"".to_string());
                    let code = format!(
                        "globalThis._mangoDeliverPortMessage({}, {});",
                        port_id, escaped
                    );
                    exec_sw("<message>", &code);
                }
                SharedWorkerInboundMsg::ClosePort(port_id) => {
                    let code = format!("delete globalThis._ports[{}];", port_id);
                    exec_sw("<close>", &code);
                }
                SharedWorkerInboundMsg::Terminate => {
                    return;
                }
            }
            if !control.running.load(Ordering::Acquire) {
                return;
            }
            msg_opt = match rx.try_recv() {
                Ok(next) => Some(next),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => return,
            };
        }

        // Run pending async jobs once per batch
        if control.running.load(Ordering::Acquire)
            && rt.is_job_pending()
            && !control.interrupt.load(Ordering::Relaxed)
        {
            ctx.with(|ctx| {
                let _ = ctx.drain_jobs();
            });
        }
    }
}

fn stop_shared_worker(control: &SharedWorkerControl) {
    control.running.store(false, Ordering::Release);
    control.interrupt.store(true, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_shared_worker_key_equality() {
        let k1 = SharedWorkerKey::new("https://example.com", "/worker.js", "hub");
        let k2 = SharedWorkerKey::new("https://example.com", "/worker.js", "hub");
        let k3 = SharedWorkerKey::new("https://other.com", "/worker.js", "hub");
        assert_eq!(k1, k2);
        assert_ne!(k1, k3);
    }

    #[test]
    fn test_worker_remote_origin_does_not_execute_url_string_as_inline_code() {
        let blobs = Arc::new(Mutex::new(HashMap::new()));
        let res = crate::worker::resolve_script_content(
            "foo;alert(1)",
            "https://example.com/app.html",
            &blobs,
        );
        assert!(
            res.is_err(),
            "remote origin worker URL containing ';' must not execute as inline code"
        );
    }
}
