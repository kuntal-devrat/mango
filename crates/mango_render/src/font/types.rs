//! Font types, styles, metrics entries, and cache keys.

use std::sync::Arc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use fontdue::Font;
use quick_cache::Weighter;
use quick_cache::sync::Cache;

static WEB_FONT_EPOCH: AtomicU64 = AtomicU64::new(0);

/// Returns the current web font generation counter.
/// Increments every time a new web font face is loaded and registered.
pub fn web_font_epoch() -> u64 {
    WEB_FONT_EPOCH.load(Ordering::Relaxed)
}

/// Signals that new web fonts were registered or mutated, requiring layout/display-list invalidation.
pub fn bump_web_font_epoch() {
    WEB_FONT_EPOCH.fetch_add(1, Ordering::SeqCst);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FontWeight {
    Regular,
    Bold,
}

/// A cached rasterized glyph with its metrics and 8-bit coverage bitmap.
#[derive(Clone)]
pub struct CachedGlyph {
    pub metrics: fontdue::Metrics,
    pub bitmap: std::sync::Arc<[u8]>,
}

/// Discriminant key for cached rasterized glyphs (either Unicode character or OpenType glyph index).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GlyphKey {
    Char(char),
    Index { glyph_id: u16, font_ptr: usize },
}

pub(crate) type GlyphCacheKey = (FontFamily, FontWeight, u32, GlyphKey);

#[derive(Clone)]
pub(crate) struct GlyphWeighter;

impl Weighter<GlyphCacheKey, CachedGlyph> for GlyphWeighter {
    fn weight(&self, _key: &GlyphCacheKey, val: &CachedGlyph) -> u64 {
        val.bitmap.len().max(1) as u64
    }
}

pub(crate) const MAX_GLYPH_CACHE_BYTES: usize = 16 * 1024 * 1024;
static GLYPH_CACHE: OnceLock<Cache<GlyphCacheKey, CachedGlyph, GlyphWeighter>> = OnceLock::new();

pub(crate) fn glyph_cache() -> &'static Cache<GlyphCacheKey, CachedGlyph, GlyphWeighter> {
    GLYPH_CACHE
        .get_or_init(|| Cache::with_weighter(32_768, MAX_GLYPH_CACHE_BYTES as u64, GlyphWeighter))
}

pub(crate) fn store_in_glyph_cache(key: GlyphCacheKey, cached: CachedGlyph) {
    glyph_cache().insert(key, cached);
}

/// Clears the glyph cache.
pub fn clear_glyph_cache() {
    if let Some(c) = GLYPH_CACHE.get() {
        c.clear();
    }
}

impl super::manager::FontManager {
    /// Retrieves a rasterized glyph from the glyph cache, or rasterizes and caches it.
    pub fn get_or_rasterize_glyph(
        &self,
        family: FontFamily,
        weight: FontWeight,
        font: &Font,
        ch: char,
        px_size: f32,
    ) -> CachedGlyph {
        let size_key = (px_size * 10.0).round() as u32;
        let key = (family, weight, size_key, GlyphKey::Char(ch));

        if let Some(cached) = glyph_cache().get(&key) {
            return cached;
        }

        let is_ahem = match family {
            FontFamily::Custom(id) => {
                if let Ok(web_fonts) = self.web_fonts.read() {
                    web_fonts
                        .get(&id)
                        .map(|e| e.family_name.eq_ignore_ascii_case("Ahem"))
                        .unwrap_or(false)
                } else {
                    false
                }
            }
            _ => false,
        };

        let (mut metrics, bitmap) = font.rasterize(ch, px_size);
        if is_ahem && metrics.width > 0 && metrics.height > 0 && !bitmap.is_empty() {
            let target_w = metrics.bounds.width.round().max(1.0) as usize;
            let target_h = metrics.bounds.height.round().max(1.0) as usize;
            let solid = vec![255u8; target_w * target_h];
            metrics.width = target_w;
            metrics.height = target_h;
            metrics.xmin = metrics.bounds.xmin.round() as i32;
            metrics.ymin = metrics.bounds.ymin.round() as i32;
            let cached = CachedGlyph {
                metrics,
                bitmap: solid.into(),
            };
            store_in_glyph_cache(key, cached.clone());
            return cached;
        }
        let final_bitmap: std::sync::Arc<[u8]> = if weight == FontWeight::Bold
            && std::ptr::eq(font, self.select_font(family, FontWeight::Regular).as_ref())
            && metrics.width > 0
            && metrics.height > 0
            && !bitmap.is_empty()
            && !ch.is_whitespace()
        {
            let offset = if px_size >= 48.0 {
                3
            } else if px_size >= 28.0 {
                2
            } else {
                1
            };
            let old_w = metrics.width;
            let h = metrics.height;
            let new_w = old_w + offset;
            let mut smeared = vec![0u8; new_w * h];
            for y in 0..h {
                for x in 0..old_w {
                    let cov = bitmap[y * old_w + x];
                    if cov > 0 {
                        for off in 0..=offset {
                            let dst_idx = y * new_w + x + off;
                            smeared[dst_idx] = smeared[dst_idx].max(cov);
                        }
                    }
                }
            }
            metrics.width = new_w;
            metrics.advance_width += offset as f32;
            smeared.into()
        } else {
            bitmap.into()
        };

        let cached = CachedGlyph {
            metrics,
            bitmap: final_bitmap,
        };
        store_in_glyph_cache(key, cached.clone());
        cached
    }

    /// Retrieves an indexed rasterized glyph from the glyph cache, or rasterizes and caches it.
    pub fn get_or_rasterize_glyph_indexed(
        &self,
        family: FontFamily,
        weight: FontWeight,
        font: &Font,
        glyph_id: u16,
        px_size: f32,
    ) -> CachedGlyph {
        let size_key = (px_size * 10.0).round() as u32;
        let key = (
            family,
            weight,
            size_key,
            GlyphKey::Index {
                glyph_id,
                font_ptr: font as *const Font as usize,
            },
        );

        if let Some(cached) = glyph_cache().get(&key) {
            return cached;
        }

        let (metrics, bitmap) = font.rasterize_indexed(glyph_id, px_size);
        let cached = CachedGlyph {
            metrics,
            bitmap: bitmap.into(),
        };
        store_in_glyph_cache(key, cached.clone());
        cached
    }
}

/// Font style selection (normal vs. italic/oblique).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FontStyle {
    #[default]
    Normal,
    Italic,
    Oblique,
}

/// CSS text decoration line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextDecoration {
    #[default]
    None,
    Underline,
    LineThrough,
    Overline,
}

/// Font family selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FontFamily {
    SansSerif,
    Serif,
    Monospace,
    Custom(u32),
}

impl FontFamily {
    /// Maps a CSS `font-family` property string to a `FontFamily`.
    pub fn from_css_name(name: &str) -> Self {
        super::manager::FontManager::resolve_family(name)
    }
}

/// Text antialiasing mode (ClearType-style subpixel LCD vs. grayscale).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextAntialias {
    #[default]
    Grayscale,
    SubpixelLcd,
}

pub(crate) const MAX_WEB_FONT_FAMILIES: usize = 64;
pub(crate) static FONT_ACCESS_TICK: AtomicU64 = AtomicU64::new(1);

pub(crate) struct WebFontEntry {
    #[allow(dead_code)]
    pub(crate) family_name: String,
    pub(crate) regular: Vec<Arc<Font>>,
    pub(crate) regular_data: Vec<Arc<[u8]>>,
    pub(crate) bold: Vec<Arc<Font>>,
    pub(crate) bold_data: Vec<Arc<[u8]>>,
    pub(crate) is_system: bool,
    pub(crate) last_accessed: AtomicU64,
}
