//! Non-DOM Web API bindings for the Mango JS runtime.

pub mod crypto;
pub mod storage;
pub mod types;

pub(crate) use crypto::*;
pub use storage::*;
pub use types::*;

pub const WEB_APIS_SHIM_TEMPLATE: &str = concat!(
    include_str!("js/01_window_player.js"),
    include_str!("js/02_environment.js"),
    include_str!("js/03_timers_media_css.js"),
    include_str!("js/03b_url_fonts.js"),
    include_str!("js/04_encoding_crypto_data.js"),
    include_str!("js/05_streams.js"),
    include_str!("js/06_fetch.js"),
    include_str!("js/06b_cache.js"),
    include_str!("js/07_xhr_websocket.js"),
    include_str!("js/08_dom_nodes.js"),
    include_str!("js/08b_dom_nodes_methods.js"),
    include_str!("js/09_dom_elements.js"),
    include_str!("js/09a_dom_elements_animations.js"),
    include_str!("js/09c_dom_elements_metrics.js"),
    include_str!("js/09b_dom_attr_nodes.js"),
    include_str!("js/10_dom_svg_html.js"),
    include_str!("js/10c_dom_script_xml.js"),
    include_str!("js/11_dom_other.js"),
    include_str!("js/11b_dom_types.js"),
    include_str!("js/12_observers_events.js"),
    include_str!("js/12b_events_dispatch.js"),
    include_str!("js/13_components_workers.js"),
    include_str!("js/14_workers_channels_locks.js"),
    include_str!("js/15_indexeddb_core.js"),
    include_str!("js/16_indexeddb_ops.js"),
    include_str!("js/17_intl.js"),
    include_str!("js/18_audio_canvas.js"),
    include_str!("js/19_webcodecs.js"),
    include_str!("js/20_opfs_transport_coi.js"),
    include_str!("js/21_test_driver.js"),
    include_str!("js/22_cssom_rules.js"),
    include_str!("js/23_cssom_parser.js"),
    include_str!("js/24_svg_interfaces.js"),
    include_str!("js/25_observable.js"),
    include_str!("js/25b_observable_ops.js"),
);

/// Platform shims for dedicated worker globals. Workers have no `document`, so
/// they cannot reuse the window shim; they get the worker-specific platform
/// primitives plus the document-independent Web APIs (Observable).
pub const WORKER_WEB_APIS_SHIM: &str = concat!(
    include_str!("js/worker_platform.js"),
    include_str!("js/25_observable.js"),
    include_str!("js/25b_observable_ops.js"),
);

pub fn build_web_apis_shim(page_url: &str) -> String {
    let safe_url = page_url.replace('\\', "\\\\").replace('"', "\\\"");
    WEB_APIS_SHIM_TEMPLATE.replace("__MANGO_PAGE_URL__", &safe_url)
}
