//! Image decoding and SVG rasterization engine for Mango.

pub mod image_decode;
pub mod svg;

pub use image_decode::{
    AnimatedImage, AnimationFrame, DecodedImage, ImageCacheMemory, ProgressiveScan, base64_decode,
    base64_encode, cache_animated_image, cache_image, cache_scaled_image, create_placeholder,
    decode_animated_gif, decode_animated_image_bytes, decode_data_uri, decode_image_async,
    decode_image_bytes, decode_progressive_jpeg_scans, get_animated_frame,
    get_cached_animated_image, get_cached_image, get_or_decode_async, get_or_resize_cached,
    get_scaled_image, image_cache_memory, is_progressive_jpeg, percent_decode, prune_image_caches,
    trim_transient_caches_after_navigation,
};

pub use svg::{
    SvgSymbol, clear_global_svg_symbols, get_global_svg_symbol, get_svg_aspect_ratio,
    get_svg_intrinsic_dimensions, prune_svg_caches, register_global_svg_symbol, render_svg,
};
