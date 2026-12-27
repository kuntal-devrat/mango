//! HTML5 Canvas 2D backing store and vector rasterization engine.

pub mod base64;
pub mod context;
pub mod drawing;
pub mod gradient;
pub mod pixel;
pub mod registry;
pub mod state;
pub mod text;

#[cfg(test)]
mod tests;

pub use context::Canvas2D;
pub use gradient::{CanvasColorStop, RadialGradient};
pub use pixel::ImageDataRect;
pub use registry::{
    CanvasBlitRect, clear_canvas_registry, copy_canvas_to_canvas, get_canvas_dimensions,
    get_canvas_pixels, remove_canvas, remove_canvases_for_document, resize_canvas, with_canvas_mut,
};
pub use state::{CanvasPaintStyle, CanvasState};
