use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::runtime::JsRuntime;

/// Maximum execution budget granted to a script (default 30s, up to 60s for multi-MB scripts).
/// Conforms to Chromium's hung renderer watchdog standard (30s).
const MAX_LARGE_SCRIPT_TIMEOUT: Duration = Duration::from_secs(60);
/// Scripts below this size are considered small and use their caller-provided
/// timeout unchanged.
const LARGE_SCRIPT_THRESHOLD: usize = 20_000;

/// RAII watchdog that terminates a V8 isolate if an execution exceeds its
/// budget, then always clears the termination flag and joins the watchdog
/// thread on all exit paths (success, error, panic, or early return).
pub(crate) struct ExecutionWatchdog {
    tx: Option<Sender<()>>,
    handle: Option<JoinHandle<()>>,
    timed_out: std::sync::Arc<AtomicBool>,
    isolate: deno_core::v8::IsolateHandle,
}

impl ExecutionWatchdog {
    pub(crate) fn new(
        isolate: deno_core::v8::IsolateHandle,
        timeout: Duration,
        thread_name: &str,
    ) -> Self {
        let (tx, rx) = channel();
        let timed_out = std::sync::Arc::new(AtomicBool::new(false));
        let watchdog_timed_out = timed_out.clone();
        let watchdog_isolate = isolate.clone();
        let handle = std::thread::Builder::new()
            .name(thread_name.to_string())
            .spawn(move || match rx.recv_timeout(timeout) {
                Ok(()) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    watchdog_timed_out.store(true, Ordering::SeqCst);
                    watchdog_isolate.terminate_execution();
                }
            })
            .ok();

        Self {
            tx: Some(tx),
            handle,
            timed_out,
            isolate,
        }
    }

    /// Stops the watchdog, joins its thread, clears any pending V8 termination,
    /// and reports whether the timeout actually fired.
    pub(crate) fn finish(mut self) -> bool {
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(());
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
        // A watchdog may have fired just as execution completed. Always clear
        // the isolate-wide termination flag so one timeout cannot poison every
        // later script in the same page.
        self.isolate.cancel_terminate_execution();
        self.timed_out.load(Ordering::SeqCst)
    }
}

impl Drop for ExecutionWatchdog {
    fn drop(&mut self) {
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(());
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
        self.isolate.cancel_terminate_execution();
    }
}

impl JsRuntime {
    const MAX_HEAP_BYTES: usize = 1024 * 1024 * 1024;

    fn enforce_heap_budget(&mut self) -> Result<(), String> {
        if self.execution_disabled {
            return Err("page JavaScript disabled after memory budget exceeded".to_string());
        }
        let used = self
            .runtime
            .v8_isolate()
            .get_heap_statistics()
            .used_heap_size();
        if used > Self::MAX_HEAP_BYTES {
            self.gc();
            let used_after = self
                .runtime
                .v8_isolate()
                .get_heap_statistics()
                .used_heap_size();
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

    /// Executes an ES Module script and resolves any top-level exports or promises.
    pub fn execute_module(&mut self, source: &str) -> Result<(), String> {
        self.execute_module_with_name_and_timeout(
            "<module>",
            source,
            std::time::Duration::from_secs(30),
        )
    }

    /// Executes an ES Module script with a specified timeout.
    pub fn execute_module_with_timeout(
        &mut self,
        source: &str,
        timeout: std::time::Duration,
    ) -> Result<(), String> {
        self.execute_module_with_name_and_timeout("<module>", source, timeout)
    }

    /// Executes an ES Module script with a given specifier name and timeout.
    pub fn execute_module_with_name_and_timeout(
        &mut self,
        name: &str,
        source: &str,
        timeout: std::time::Duration,
    ) -> Result<(), String> {
        self.enforce_heap_budget()?;
        let effective_timeout = Self::compute_scaled_timeout(source.len(), timeout);
        let _guard = self.enter_isolate();
        let isolate_handle = self.runtime.v8_isolate().thread_safe_handle();
        let watchdog = ExecutionWatchdog::new(
            isolate_handle,
            effective_timeout,
            "mango-js-module-watchdog",
        );

        let prev_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        static MODULE_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let specifier_str = if name.starts_with("http://") || name.starts_with("https://") {
            name.to_string()
        } else {
            format!(
                "mango://module_{}.js",
                MODULE_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            )
        };
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let url = deno_core::url::Url::parse(&specifier_str)
                .map_err(|e| format!("URL parse error: {e}"))?;
            let mod_id = pollster::block_on(
                self.runtime
                    .load_side_es_module_from_code(&url, source.to_string()),
            )
            .map_err(|e| {
                log::warn!("load_side_es_module_from_code error for {url}: {e:?}");
                format!("Module load error: {e}")
            })?;

            let eval_res = self.runtime.mod_evaluate(mod_id);
            pollster::block_on(eval_res).map_err(|e| {
                log::warn!("mod_evaluate error for {url}: {e:?}");
                format!("Module eval error: {e}")
            })?;
            Ok::<(), String>(())
        }));
        std::panic::set_hook(prev_hook);
        let timed_out = watchdog.finish();

        if timed_out {
            log::warn!(
                "JS module '{name}' timed out after {:?} and was safely terminated",
                effective_timeout
            );
            return Err(format!(
                "JS module execution timed out after {:?}",
                effective_timeout
            ));
        }

        match res {
            Ok(Ok(_)) => {
                let heap = self
                    .runtime
                    .v8_isolate()
                    .get_heap_statistics()
                    .used_heap_size();
                log::debug!(
                    "ES Module '{name}' executed successfully ({} bytes, {} MiB V8 heap)",
                    source.len(),
                    heap / (1024 * 1024)
                );
                deno_core::v8::scope!(scope, self.runtime.v8_isolate());
                scope.perform_microtask_checkpoint();
                Ok(())
            }
            Ok(Err(err_msg)) => {
                log::warn!("{err_msg}");
                Err(err_msg)
            }
            Err(panic_err) => {
                let msg = if let Some(s) = panic_err.downcast_ref::<&str>() {
                    s.to_string()
                } else if let Some(s) = panic_err.downcast_ref::<String>() {
                    s.clone()
                } else {
                    "Unknown JS module panic".to_string()
                };
                let err_msg = format!("JS Module Panic in '{name}' caught safely: {msg}");
                log::warn!("{err_msg}");
                Err(err_msg)
            }
        }
    }

    /// Executes a JavaScript source string (e.g., inline `<script>` content or DOM event dispatch)
    /// with an automatic watchdog timeout to prevent UI freezes and Wayland Force Quit dialogs.
    pub fn execute_script(&mut self, source: &str) -> Result<(), String> {
        self.execute_script_with_name_and_timeout(
            "<script>",
            source,
            std::time::Duration::from_secs(30),
        )
    }

    /// Executes a lightweight internal JavaScript source string without spawning an OS watchdog thread.
    /// Reserved strictly for trusted internal runtime setup (e.g., currentScript state updates).
    pub fn execute_internal_script(&mut self, source: &str) -> Result<(), String> {
        let _guard = self.enter_isolate();
        let prev_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.runtime
                .execute_script("<internal>", source.to_string())
        }));
        std::panic::set_hook(prev_hook);
        match res {
            Ok(Ok(_)) => Ok(()),
            Ok(Err(e)) => Err(e.to_string()),
            Err(_) => Err("Internal script panic".to_string()),
        }
    }

    /// Sets or clears the active currentScript node in JavaScript window scope.
    pub fn set_current_script(&mut self, node_id: Option<mango_html::NodeId>) {
        if let Some(nid) = node_id {
            let js_id = mango_html::node_id_to_js(nid);
            let _ = self.execute_internal_script(&format!(
                "if (typeof globalThis.__setCurrentScript === 'function') globalThis.__setCurrentScript({js_id});"
            ));
        } else {
            let _ = self.execute_internal_script(
                "if (typeof globalThis.__setCurrentScript === 'function') globalThis.__setCurrentScript(null);"
            );
        }
    }

    /// Sets the active currentScript by external URL in JavaScript window scope.
    pub fn set_current_script_url(&mut self, url: &str) {
        if let Ok(json_name) = serde_json::to_string(url) {
            let _ = self.execute_internal_script(&format!(
                "if (typeof globalThis.__setCurrentScriptUrl === 'function') globalThis.__setCurrentScriptUrl({json_name});"
            ));
        }
    }

    /// Computes a scaled execution timeout based on script size.
    /// Small scripts (< 20 KB) retain their caller-provided base timeout.
    /// Large scripts receive an additional 2 ms per KB of source, with an upper
    /// ceiling of MAX_LARGE_SCRIPT_TIMEOUT (60s). Caller-provided timeouts are never reduced.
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

    /// Executes a named JavaScript source string with a maximum execution timeout.
    /// If the script exceeds the timeout, it is safely terminated via V8 isolate handle,
    /// preventing laptop freezes and OS 'Force Quit' dialogs.
    pub fn execute_script_with_name_and_timeout(
        &mut self,
        name: &str,
        source: &str,
        timeout: std::time::Duration,
    ) -> Result<(), String> {
        self.enforce_heap_budget()?;
        let effective_timeout = Self::compute_scaled_timeout(source.len(), timeout);
        let _guard = self.enter_isolate();
        let isolate_handle = self.runtime.v8_isolate().thread_safe_handle();
        let watchdog =
            ExecutionWatchdog::new(isolate_handle, effective_timeout, "mango-js-watchdog");

        let prev_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let name_owned = name.to_string();
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let result = self.runtime.execute_script(name_owned, source.to_string());
            if result.is_ok() {
                deno_core::v8::scope!(scope, self.runtime.v8_isolate());
                scope.perform_microtask_checkpoint();
            }
            result
        }));
        std::panic::set_hook(prev_hook);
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

        match res {
            Ok(Ok(_)) => {
                let heap = self
                    .runtime
                    .v8_isolate()
                    .get_heap_statistics()
                    .used_heap_size();
                log::debug!(
                    "Script '{name}' executed successfully ({} bytes, {} MiB V8 heap)",
                    source.len(),
                    heap / (1024 * 1024)
                );
                Ok(())
            }
            Ok(Err(e)) => {
                let err_str = e.to_string();
                if err_str.contains("execution terminated") {
                    log::warn!("JS execution of '{name}' was terminated");
                    return Err(format!("JS execution of '{name}' was terminated"));
                }
                if err_str.contains("Cannot use import statement outside a module")
                    || err_str.contains("Unexpected token 'export'")
                {
                    log::info!("Script '{name}' contains ES module syntax, executing as ES module");
                    return self.execute_module_with_name_and_timeout(
                        name,
                        source,
                        effective_timeout,
                    );
                }
                let err_msg = format!("JS Error in '{name}': {e}");
                log::warn!("{err_msg}");
                Err(err_msg)
            }
            Err(panic_err) => {
                let msg = if let Some(s) = panic_err.downcast_ref::<&str>() {
                    s.to_string()
                } else if let Some(s) = panic_err.downcast_ref::<String>() {
                    s.clone()
                } else {
                    "Unknown JS panic".to_string()
                };
                let err_msg = format!("JS Panic in '{name}' caught safely: {msg}");
                log::warn!("{err_msg}");
                Err(err_msg)
            }
        }
    }

    /// Executes a JavaScript source string with a maximum execution timeout.
    /// If the script exceeds the timeout, it is safely terminated via V8 isolate handle,
    /// preventing laptop freezes and OS 'Force Quit' dialogs.
    pub fn execute_script_with_timeout(
        &mut self,
        source: &str,
        timeout: std::time::Duration,
    ) -> Result<(), String> {
        self.execute_script_with_name_and_timeout("<script>", source, timeout)
    }

    /// Evaluates a JavaScript expression and returns its string result.
    pub fn eval(&mut self, source: &str) -> Result<String, String> {
        let _guard = self.enter_isolate();
        let effective_timeout =
            Self::compute_scaled_timeout(source.len(), std::time::Duration::from_secs(5));
        let isolate_handle = self.runtime.v8_isolate().thread_safe_handle();
        let watchdog =
            ExecutionWatchdog::new(isolate_handle, effective_timeout, "mango-eval-watchdog");
        let prev_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let result = self.runtime.execute_script("<eval>", source.to_string());
            if result.is_ok() {
                deno_core::v8::scope!(scope, self.runtime.v8_isolate());
                scope.perform_microtask_checkpoint();
            }
            result
        }));
        std::panic::set_hook(prev_hook);
        if watchdog.finish() {
            return Err("JavaScript evaluation timed out".to_string());
        }

        match res {
            Ok(Ok(global_val)) => {
                let context_global = self.runtime.main_context();
                deno_core::v8::scope!(scope, self.runtime.v8_isolate());
                let context_local = deno_core::v8::Local::new(scope, context_global);
                let scope = &mut deno_core::v8::ContextScope::new(scope, context_local);
                let local = deno_core::v8::Local::new(scope, global_val);
                let str_val = local.to_rust_string_lossy(scope);
                Ok(str_val)
            }
            Ok(Err(e)) => {
                let err_msg = format!("JS Error: {e}");
                log::warn!("{err_msg}");
                Err(err_msg)
            }
            Err(panic_err) => {
                let msg = if let Some(s) = panic_err.downcast_ref::<&str>() {
                    s.to_string()
                } else if let Some(s) = panic_err.downcast_ref::<String>() {
                    s.clone()
                } else {
                    "Unknown JS panic".to_string()
                };
                let err_msg = format!("JS Panic caught safely: {msg}");
                log::warn!("{err_msg}");
                Err(err_msg)
            }
        }
    }

    /// Runs an idle garbage collection cycle if at least 30 seconds elapsed since the last one.
    pub fn maybe_idle_gc(&mut self) {
        if self.last_gc.elapsed() >= std::time::Duration::from_secs(30) {
            self.last_gc = std::time::Instant::now();
            self.idle_gc();
        } else {
            self.set_idle(true);
        }
    }

    /// Performs idle garbage collection, clears kept objects, and compacts the V8 heap.
    pub fn idle_gc(&mut self) {
        {
            let _guard = self.enter_isolate();
            let isolate = self.runtime.v8_isolate();
            isolate.clear_kept_objects();
            isolate.low_memory_notification();
            deno_core::v8::scope!(scope, self.runtime.v8_isolate());
            scope.perform_microtask_checkpoint();
        }
        self.run_jobs();
        self.set_idle(true);
    }

    /// Processes any expired timers and drains promise microtasks.
    /// Returns `true` if the DOM was mutated.
    pub fn tick(&mut self) -> bool {
        // 1. Drain any pending microtasks from prior scripts/events before running macrotasks.
        self.run_jobs();

        // 2. Notify observers (ResizeObserver / IntersectionObserver) of pending changes.
        if self.observers_active.get() {
            let _ = self.execute_script_with_name_and_timeout(
                "<observers>",
                "if (typeof _mangoNotifyObservers === 'function') _mangoNotifyObservers();",
                std::time::Duration::from_millis(1000),
            );
            self.run_jobs();
        }

        const MAX_CALLBACKS_PER_TICK: usize = 5;
        const CALLBACK_TIMEOUT: std::time::Duration = std::time::Duration::from_millis(2500);
        let scripts = self
            .event_loop
            .borrow_mut()
            .drain_due_limited(MAX_CALLBACKS_PER_TICK);
        for s in scripts {
            let _ = self.execute_script_with_name_and_timeout("<event_loop>", &s, CALLBACK_TIMEOUT);
            // After each macrotask runs, drain microtasks per HTML event loop specification.
            self.run_jobs();
        }

        let waker = std::task::Waker::noop();
        let mut cx = std::task::Context::from_waker(waker);
        {
            let isolate_ptr: *mut deno_core::v8::Isolate = &mut **self.runtime.v8_isolate();
            // SAFETY: `isolate_ptr` is a valid pointer derived from the active `deno_core` runtime's isolate.
            // Entering the isolate prepares it for polling operations and is balanced by the subsequent `exit()`.
            unsafe {
                (*isolate_ptr).enter();
            }
            let _ = self
                .runtime
                .poll_event_loop(&mut cx, deno_core::PollEventLoopOptions::default());
            // SAFETY: `isolate_ptr` was entered immediately before polling; exiting restores the idle state.
            unsafe {
                (*isolate_ptr).exit();
            }
        }
        self.run_jobs();

        let dirty = *self.dom_dirty.borrow();
        if dirty {
            *self.dom_dirty.borrow_mut() = false;
            *self.cached_stylesheets.borrow_mut() = None;
        }
        dirty
    }

    /// Returns true if any requestAnimationFrame callbacks are queued.
    pub fn has_pending_animation_frames(&self) -> bool {
        self.raf_pending.get()
    }

    /// Invokes pending requestAnimationFrame callbacks with the specified timestamp in milliseconds.
    /// Immediately runs microtask checkpoint afterwards. Returns true if callbacks ran or DOM mutated.
    pub fn run_animation_frame_callbacks(&mut self, timestamp: f64) -> bool {
        // Microtasks from previous code must resolve before requestAnimationFrame.
        self.run_jobs();

        self.raf_pending.set(false);
        let code = format!(
            "if (typeof _mangoRunAnimationFrames === 'function') _mangoRunAnimationFrames({}); else 0;",
            timestamp
        );
        let _ = self.execute_script_with_name_and_timeout(
            "<raf>",
            &code,
            std::time::Duration::from_millis(2500),
        );
        // After RAF callbacks run, run microtasks again before painting.
        self.run_jobs();

        // Deliver any ResizeObserver / IntersectionObserver changes triggered by RAF.
        if self.observers_active.get() {
            let _ = self.execute_script_with_name_and_timeout(
                "<observers>",
                "if (typeof _mangoNotifyObservers === 'function') _mangoNotifyObservers();",
                std::time::Duration::from_millis(1000),
            );
            self.run_jobs();
        }

        let dirty = *self.dom_dirty.borrow();
        if dirty {
            *self.dom_dirty.borrow_mut() = false;
            *self.cached_stylesheets.borrow_mut() = None;
        }
        dirty
    }

    /// Whether any timer, animation frame, or queued task is still waiting to be expedited.
    pub fn has_pending_event_loop_work(&self) -> bool {
        self.has_pending_animation_frames()
            || self
                .event_loop
                .borrow()
                .has_expeditable_work(std::time::Duration::from_millis(250))
    }

    /// Runs exactly one animation-frame turn with pending timers expedited.
    pub fn run_animation_frame(&mut self) {
        self.run_animation_frame_callbacks(0.0);
        self.event_loop.borrow_mut().expedite_timers();
        let _ = self.tick();
        self.run_jobs();
    }

    /// Runs up to `max_frames` event-loop turns, treating every pending timer
    /// (including `requestAnimationFrame` callbacks) as already due.
    ///
    /// This is the deterministic equivalent of waiting through animation frames:
    /// it exercises the same callback code without depending on wall-clock time,
    /// which keeps reftest runs fast and repeatable.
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

    /// Drains any queued Promise microtasks, MutationObserver callbacks, or deferred jobs.
    pub fn run_jobs(&mut self) {
        let isolate_handle = self.runtime.v8_isolate().thread_safe_handle();
        let watchdog = ExecutionWatchdog::new(
            isolate_handle,
            std::time::Duration::from_secs(5),
            "mango-job-queue-watchdog",
        );
        {
            let _guard = self.enter_isolate();
            deno_core::v8::scope!(scope, self.runtime.v8_isolate());
            scope.perform_microtask_checkpoint();
        }

        let waker = std::task::Waker::noop();
        let mut cx = std::task::Context::from_waker(waker);
        {
            let isolate_ptr: *mut deno_core::v8::Isolate = &mut **self.runtime.v8_isolate();
            // SAFETY: `isolate_ptr` is a valid pointer derived from the active `deno_core` runtime's isolate.
            // Entering the isolate prepares it for polling operations and is balanced by the subsequent `exit()`.
            unsafe {
                (*isolate_ptr).enter();
            }
            let _ = self
                .runtime
                .poll_event_loop(&mut cx, deno_core::PollEventLoopOptions::default());
            // SAFETY: `isolate_ptr` was entered immediately before polling; exiting restores the idle state.
            unsafe {
                (*isolate_ptr).exit();
            }
        }
        if watchdog.finish() {
            log::warn!("JavaScript job queue exceeded its budget");
        }
    }

    /// Clears all timers (called on page navigation).
    pub fn clear_timers(&mut self) {
        self.event_loop.borrow_mut().clear_all();
    }

    /// Returns true if there are pending timers.
    pub fn has_pending_timers(&self) -> bool {
        self.event_loop.borrow().has_pending_timers() || self.has_pending_animation_frames()
    }

    /// Returns the earliest deadline when a timer, animation frame, or background task needs execution.
    pub fn next_timer_deadline(&self) -> Option<std::time::Instant> {
        let timer_deadline = self.event_loop.borrow().next_deadline();
        if self.has_pending_animation_frames() {
            let raf_deadline = std::time::Instant::now() + std::time::Duration::from_millis(16);
            match timer_deadline {
                Some(td) => Some(td.min(raf_deadline)),
                None => Some(raf_deadline),
            }
        } else {
            timer_deadline
        }
    }

    /// Returns the V8 heap usage in bytes, for tab memory accounting.
    pub fn heap_size_bytes(&mut self) -> usize {
        let _guard = self.enter_isolate();
        self.runtime
            .v8_isolate()
            .get_heap_statistics()
            .used_heap_size()
    }

    /// Returns V8's used, physical, reserved, external, and malloced heap bytes.
    pub fn heap_memory_stats(&mut self) -> [usize; 5] {
        let _guard = self.enter_isolate();
        let stats = self.runtime.v8_isolate().get_heap_statistics();
        [
            stats.used_heap_size(),
            stats.total_physical_size(),
            stats.total_heap_size(),
            stats.external_memory(),
            stats.malloced_memory(),
        ]
    }

    /// Marks the isolate idle without injecting memory pressure every frame.
    /// V8 schedules incremental collection itself; forced reclamation belongs
    /// on the infrequent sustained-idle path.
    pub fn perform_idle_gc_step(&mut self) {
        self.set_idle(true);
    }

    /// Requests an aggressive memory purge and compaction when the page is completely idle.
    pub fn purge_memory(&mut self) {
        {
            let _guard = self.enter_isolate();
            let isolate = self.runtime.v8_isolate();
            isolate.clear_kept_objects();
            isolate.low_memory_notification();
            isolate.memory_pressure_notification(deno_core::v8::MemoryPressureLevel::Critical);
            deno_core::v8::scope!(scope, self.runtime.v8_isolate());
            scope.perform_microtask_checkpoint();
        }
        self.run_jobs();
        self.set_idle(true);
    }

    /// Forces a complete garbage collection cycle to free unreferenced JS objects.
    pub fn force_gc(&mut self) {
        self.gc();
    }

    /// Requests an aggressive V8 low memory notification garbage collection and compaction cycle.
    pub fn gc(&mut self) {
        {
            let _guard = self.enter_isolate();
            let isolate = self.runtime.v8_isolate();
            isolate.clear_kept_objects();
            isolate.low_memory_notification();
            isolate.memory_pressure_notification(deno_core::v8::MemoryPressureLevel::Critical);
            isolate
                .request_garbage_collection_for_testing(deno_core::v8::GarbageCollectionType::Full);
            // FinalizationRegistry callbacks are queued as microtasks/tasks
            // after the collection. Run the checkpoint now; the event-loop
            // drain below executes the cleanup tasks V8 posts for finalized
            // wrappers.
            deno_core::v8::scope!(scope, self.runtime.v8_isolate());
            scope.perform_microtask_checkpoint();
        }
        self.run_jobs();
        self.set_idle(true);
    }
}
