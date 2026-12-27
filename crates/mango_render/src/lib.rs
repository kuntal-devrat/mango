//! # mango_render
//!
//! Display list generation and painting pipeline. Converts a layout tree
//! into a flat list of draw commands, then rasterizes them to a pixel buffer.
//!
//! ## Font & Image Rendering
//! - **`font`**: TrueType font loading and glyph rasterization via `fontdue`.
//! - **`image_decode`**: PNG/JPEG/GIF/WebP image decoding via the `image` crate.

#![allow(
    clippy::type_complexity,
    clippy::too_many_arguments,
    clippy::manual_clamp,
    clippy::needless_range_loop,
    clippy::field_reassign_with_default,
    clippy::unnecessary_cast,
    clippy::collapsible_if
)]

pub mod color;
pub mod compositor;
pub mod damage;
pub mod font;
pub mod image_decode;
pub mod layer;
pub mod painter;
pub mod text;
pub mod tile;

pub mod canvas;
pub mod pdf;
pub mod svg;
#[cfg(feature = "webrender")]
pub mod webrender;

pub use canvas::{
    Canvas2D, CanvasColorStop, CanvasPaintStyle, CanvasState, RadialGradient,
    clear_canvas_registry, copy_canvas_to_canvas, get_canvas_dimensions, get_canvas_pixels,
    remove_canvas, remove_canvases_for_document, resize_canvas, with_canvas_mut,
};
pub use compositor::SoftwareCompositor;
pub use damage::{DamageRegion, MAX_DAMAGE_RECTS};
/// The paint vocabulary now lives in `mango_paint`; re-exported while callers migrate.
pub mod display_list {
    pub use mango_paint::*;
}
pub use font::{
    FontFamily, FontManager, FontStyle, FontWeight, TextDecoration, bump_web_font_epoch,
    decode_font_bytes, font_manager, is_arabic_char, is_complex_char, is_devanagari_char,
    is_thai_char, prune_web_fonts, segment_thai_syllables, shape_arabic, shape_complex_script,
    shape_devanagari, shape_thai, web_font_epoch,
};
pub use image_decode::{
    DecodedImage, ImageCacheMemory, cache_image, decode_data_uri, decode_image_bytes,
    get_cached_image, image_cache_memory, percent_decode, prune_image_caches,
    trim_transient_caches_after_navigation,
};
pub use layer::{LayerKind, LayerTree, RenderLayer};
pub use mango_paint::{BorderWidths, DiffOp, DisplayCommand, DisplayList, DisplayListDiff};
pub use painter::{
    invert_matrix, is_inside_rounded_rect, is_point_inside_clip_path, paint, paint_damage,
    paint_with_clip, paint_with_transform_and_clip,
};
pub use pdf::{PageSize, PdfOptions, print_to_pdf, render_to_pdf};
pub use svg::{
    SvgSymbol, clear_global_svg_symbols, get_global_svg_symbol, get_svg_aspect_ratio,
    get_svg_intrinsic_dimensions, prune_svg_caches, register_global_svg_symbol, render_svg,
};
pub use tile::{DEFAULT_TILE_SIZE, Tile, TileCoord, TileGrid};
#[cfg(feature = "webrender")]
pub use webrender::{WebRenderEngine, render_with_webrender};
