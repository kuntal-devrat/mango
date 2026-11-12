//! V8 pre-compiled startup snapshot for instantaneous JS isolate creation.
//!
//! Compiles the 48 JavaScript DOM shim and Web API files into a V8 heap snapshot blob
//! once per process lifecycle, allowing tab isolates, workers, and benchmarks to initialize
//! in <1 millisecond with zero runtime script parsing or concatenation.

use std::sync::OnceLock;

static V8_SNAPSHOT: OnceLock<&'static [u8]> = OnceLock::new();

/// Returns the static pre-compiled V8 startup snapshot bytes.
///
/// If not already initialized, compiles the Mango prelude, DOM shim,
/// and Web APIs into a snapshot isolate, serializes the heap, and caches
/// the resulting slice for all subsequent isolates.
pub fn get_or_create_v8_snapshot() -> &'static [u8] {
    V8_SNAPSHOT.get_or_init(|| {
        let mut runtime = deno_core::JsRuntimeForSnapshot::new(deno_core::RuntimeOptions {
            extensions: vec![crate::ops::init_extension()],
            ..Default::default()
        });

        runtime
            .execute_script("<prelude>", crate::ops::PRELUDE_JS)
            .expect("failed to install Mango prelude into snapshot");
        runtime
            .execute_script("<dom_shim>", crate::dom_bindings::DOM_SHIM)
            .expect("failed to install Mango DOM shim into snapshot");
        let web_shim = crate::web_apis::build_web_apis_shim("about:blank");
        runtime
            .execute_script("<web_apis>", web_shim)
            .expect("failed to install Mango Web APIs shim into snapshot");

        let snapshot = runtime.snapshot();
        Box::leak(snapshot)
    })
}

/// Pre-warms the V8 startup snapshot in the background or during browser startup.
pub fn prewarm_v8_snapshot() {
    let _ = get_or_create_v8_snapshot();
}
