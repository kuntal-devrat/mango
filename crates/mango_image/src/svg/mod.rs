//! Pure-Rust SVG parser and vector rasterizer using `tiny-skia`.

pub mod ast;
pub mod cache;
pub mod clip;
pub mod gradient;
pub mod path;
pub mod render;
pub mod resvg_adapter;
pub mod text;
pub mod xml;
pub mod xml_attrs;
pub mod xml_leaf;

#[cfg(test)]
mod tests;

pub use ast::{
    AspectRatioAlign, MeetOrSlice, PreserveAspectRatio, SvgClipPath, SvgDocument, SvgGradient,
    SvgNode, SvgRenderState, SvgStop, SvgSymbol, SvgTextAnchor, SvgTspan,
};
pub use cache::{
    clear_global_svg_symbols, get_global_svg_symbol, get_svg_aspect_ratio,
    get_svg_intrinsic_dimensions, prune_svg_caches, prune_svg_render_cache,
    register_global_svg_symbol, render_svg,
};
pub use path::parse_svg_path;
