//! Mango browser library module exports.

#![allow(
    clippy::collapsible_if,
    clippy::extend_with_drain,
    clippy::type_complexity,
    clippy::needless_range_loop
)]

pub mod app;
pub mod browser;
pub use mango_cdp as cdp;
pub mod chrome_ui;
pub mod config;
pub mod context_menu;
pub use mango_devtools as devtools;
pub mod extensions;
pub mod form_handler;
pub use mango_navigation as navigation;
pub use mango_navigation as navigation_actor;
pub use mango_compositor as renderer_actor;
pub use mango_compositor::scroll as scroll;
pub mod tab;
pub mod webdriver;

/// Releases unused heap pages held by the configured allocator.
pub fn trim_memory() {
    browser::trim_allocator_memory();
}
