//! Font subsystem: TrueType font loading, text measurement, and glyph rasterization.

pub mod base64;
pub mod emoji;
mod family_cache;
pub mod loader;
pub mod manager;
pub mod measure_cache;
pub mod rasterize;
pub mod segmentation;
pub mod shaping;
pub mod types;
pub mod variable;

#[cfg(test)]
mod tests;

pub use base64::base64_decode;
pub use emoji::{
    ColorEmojiBitmap, get_or_rasterize_color_emoji, is_emoji_char, rasterize_color_emoji,
};
pub use loader::decode_font_bytes;
pub use manager::{FontManager, font_manager, prune_web_fonts};
pub use mango_paint::{FontFamily, FontStyle, FontWeight, TextDecoration};
pub use measure_cache::clear_text_measure_cache;
pub use shaping::{
    is_arabic_char, is_complex_char, is_devanagari_char, is_thai_char, segment_thai_syllables,
    shape_arabic, shape_complex_script, shape_devanagari, shape_thai,
};
pub use types::{CachedGlyph, TextAntialias, bump_web_font_epoch, resolve_family, web_font_epoch};
pub use variable::{VariableFontAxis, VariableFontMetadata, interpolate_axis, parse_fvar_table};
