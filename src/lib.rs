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
pub use mango_chrome as chrome;
pub use mango_chrome::forms as form_handler;
pub use mango_chrome::menu as context_menu;
pub use mango_chrome::ui as chrome_ui;
pub mod config;
pub use mango_devtools as devtools;
pub use mango_extensions as extensions;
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
