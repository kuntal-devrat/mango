//! WebRender hardware/software accelerated rendering backend for Mango.
//!
//! Translates high-level [`crate::display_list::DisplayList`] commands into
//! WebRender display items and manages a genuine WebRender [`webrender::Renderer`]
//! backed by `swgl` and OpenGL.

pub mod builder;
pub mod engine;
pub mod types;

#[cfg(test)]
mod tests;

pub use builder::{BuiltFrame, build_webrender_display_list};
pub use engine::{WebRenderEngine, render_with_webrender};
pub use types::*;
