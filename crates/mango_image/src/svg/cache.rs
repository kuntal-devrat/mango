//! Caching, global symbol registration, and high-level SVG rendering entrypoints.

use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

use mango_core::Color;
use tiny_skia::{Color as SkiaColor, Pixmap, Transform};

use super::ast::{AspectRatioAlign, MeetOrSlice, SvgDocument, SvgNode, SvgSymbol};
use crate::image_decode::DecodedImage;

/// Bounded memory cache for rendered SVG pixmaps.
struct SvgCacheEntry {
    image: DecodedImage,
    last_accessed: std::sync::atomic::AtomicU64,
}

static SVG_ACCESS_TICK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

pub(crate) struct BoundedSvgRenderStore<K: std::hash::Hash + Eq + Clone> {
    entries: HashMap<K, SvgCacheEntry>,
    total_bytes: usize,
    max_bytes: usize,
}

impl<K: std::hash::Hash + Eq + Clone> BoundedSvgRenderStore<K> {
    fn new(max_bytes: usize) -> Self {
        Self {
            entries: HashMap::with_capacity(256),
            total_bytes: 0,
            max_bytes,
        }
    }

    fn insert(&mut self, key: K, img: DecodedImage) {
        let entry_bytes = img.pixels.len() * 4;
        if entry_bytes > self.max_bytes {
            return;
        }

        if let Some(old) = self.entries.remove(&key) {
            self.total_bytes = self.total_bytes.saturating_sub(old.image.pixels.len() * 4);
        }

        while (self.total_bytes + entry_bytes > self.max_bytes || self.entries.len() >= 512)
            && !self.entries.is_empty()
        {
            let oldest_key = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| {
                    entry
                        .last_accessed
                        .load(std::sync::atomic::Ordering::Relaxed)
                })
                .map(|(k, _)| k.clone());

            let Some(k) = oldest_key else {
                break;
            };
            if let Some(removed) = self.entries.remove(&k) {
                self.total_bytes = self
                    .total_bytes
                    .saturating_sub(removed.image.pixels.len() * 4);
            }
        }

        self.total_bytes += entry_bytes;
        let tick = SVG_ACCESS_TICK.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.entries.insert(
            key,
            SvgCacheEntry {
                image: img,
                last_accessed: std::sync::atomic::AtomicU64::new(tick),
            },
        );
    }

    fn get(&self, key: &K) -> Option<&DecodedImage> {
        let entry = self.entries.get(key)?;
        entry.last_accessed.store(
            SVG_ACCESS_TICK.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            std::sync::atomic::Ordering::Relaxed,
        );
        Some(&entry.image)
    }

    #[cfg(test)]
    pub(crate) fn contains_key(&self, key: &K) -> bool {
        self.entries.contains_key(key)
    }
}

pub(crate) struct SvgDocStore {
    entries: HashMap<String, std::sync::Arc<SvgDocument>>,
    total_source_bytes: usize,
}

impl SvgDocStore {
    const MAX_SOURCE_BYTES: usize = 8 * 1024 * 1024;

    fn new() -> Self {
        Self {
            entries: HashMap::with_capacity(128),
            total_source_bytes: 0,
        }
    }

    fn get(&self, key: &str) -> Option<std::sync::Arc<SvgDocument>> {
        self.entries.get(key).cloned()
    }

    #[cfg(test)]
    pub(crate) fn contains_key(&self, key: &str) -> bool {
        self.entries.contains_key(key)
    }

    fn insert(&mut self, key: String, value: std::sync::Arc<SvgDocument>) {
        let bytes = key.len();
        if bytes > Self::MAX_SOURCE_BYTES {
            return;
        }
        if let Some(old) = self.entries.remove(&key) {
            // The key owns the source string; recover its size from the old
            // entry by conservatively rebuilding the total below if needed.
            let _ = old;
            self.total_source_bytes = self.entries.keys().map(String::len).sum();
        }
        while self.total_source_bytes + bytes > Self::MAX_SOURCE_BYTES && !self.entries.is_empty() {
            if let Some(oldest) = self.entries.keys().next().cloned() {
                self.entries.remove(&oldest);
                self.total_source_bytes = self.entries.keys().map(String::len).sum();
            }
        }
        self.total_source_bytes += bytes;
        self.entries.insert(key, value);
    }

    fn clear(&mut self) {
        self.entries.clear();
        self.total_source_bytes = 0;
    }
}

type SvgRenderKey = (String, u32, u32, u32);
type SvgRenderCacheStore = RwLock<BoundedSvgRenderStore<SvgRenderKey>>;

static SVG_DOC_CACHE: OnceLock<RwLock<SvgDocStore>> = OnceLock::new();
static SVG_RENDER_CACHE: OnceLock<SvgRenderCacheStore> = OnceLock::new();

pub(crate) fn svg_doc_cache() -> &'static RwLock<SvgDocStore> {
    SVG_DOC_CACHE.get_or_init(|| RwLock::new(SvgDocStore::new()))
}

pub(crate) fn svg_render_cache() -> &'static SvgRenderCacheStore {
    SVG_RENDER_CACHE.get_or_init(|| RwLock::new(BoundedSvgRenderStore::new(16 * 1024 * 1024)))
}

/// Evicts cached rendered SVG pixmaps while retaining parsed SVG documents,
/// intrinsic dimensions, and globally registered symbols. Used after
/// navigation so page-specific bitmaps do not accumulate across pages without
/// forcing the next page to re-parse shared sprite definitions.
pub fn prune_svg_render_cache() {
    if let Ok(mut cache) = svg_render_cache().write() {
        cache.entries.clear();
        cache.total_bytes = 0;
    }
}

/// Evicts all cached SVG DOMs and rendered SVG pixmaps to reclaim memory.
pub fn prune_svg_caches() {
    if let Ok(mut cache) = svg_doc_cache().write() {
        cache.clear();
    }
    if let Ok(mut cache) = svg_render_cache().write() {
        cache.entries.clear();
        cache.total_bytes = 0;
    }
}

/// Render an SVG XML string into a [`DecodedImage`] of `(target_w, target_h)` pixels.
/// Caches both parsed SVG DOMs and rendered pixmaps to avoid re-parsing on every paint.
///
/// When `currentColor` is used in SVG attributes (`fill="currentColor"` or `stroke="currentColor"`),
/// it resolves to the provided `current_color`.
pub fn render_svg(
    svg_xml: &str,
    target_w: u32,
    target_h: u32,
    current_color: Color,
) -> Option<DecodedImage> {
    if target_w == 0 || target_h == 0 {
        return None;
    }

    let color_key = current_color.to_argb_u32();
    let cache_key = (svg_xml.to_string(), target_w, target_h, color_key);

    // 1. Check rendered pixmap cache
    if let Ok(cache) = svg_render_cache().read()
        && let Some(img) = cache.get(&cache_key)
    {
        return Some(img.clone());
    }

    // 2. Extract and resolve symbols for resvg
    extract_and_register_symbols(svg_xml);
    let resolved_svg = resolve_and_inject_symbols(svg_xml);

    // 3. Try rendering via resvg first for comprehensive SVG 1.1 / SVG 2 vector conformance
    if let Some(decoded) =
        super::resvg_adapter::render_svg_resvg(&resolved_svg, target_w, target_h, current_color)
    {
        if let Ok(mut cache) = svg_render_cache().write() {
            cache.insert(cache_key, decoded.clone());
        }
        return Some(decoded);
    }

    // 4. Fallback to bespoke parser if resvg fails
    let doc: std::sync::Arc<SvgDocument> = {
        let parsed_opt = if let Ok(cache) = svg_doc_cache().read() {
            cache.get(svg_xml)
        } else {
            None
        };

        if let Some(d) = parsed_opt {
            d
        } else {
            let parsed = SvgDocument::parse(svg_xml)?;
            let arc_doc = std::sync::Arc::new(parsed);
            if let Ok(mut cache) = svg_doc_cache().write() {
                cache.insert(svg_xml.to_string(), arc_doc.clone());
            }
            arc_doc
        }
    };

    let mut pixmap = Pixmap::new(target_w, target_h)?;
    pixmap.fill(SkiaColor::TRANSPARENT);

    // Determine coordinate transformation
    let (vb_x, vb_y, vb_w, vb_h) = if let Some(vb) = doc.view_box {
        vb
    } else {
        let w = doc.width.unwrap_or(target_w as f32);
        let h = doc.height.unwrap_or(target_h as f32);
        (0.0, 0.0, w, h)
    };

    if vb_w <= 0.0 || vb_h <= 0.0 {
        return None;
    }

    // Compute scale and offsets according to preserveAspectRatio rules
    let scale_x_raw = target_w as f32 / vb_w;
    let scale_y_raw = target_h as f32 / vb_h;

    let par = doc.preserve_aspect_ratio.unwrap_or_default();
    let (scale_x, scale_y, offset_x, offset_y) = match par.align {
        AspectRatioAlign::None => (scale_x_raw, scale_y_raw, 0.0, 0.0),
        align => {
            let scale = match par.meet_or_slice {
                MeetOrSlice::Meet => scale_x_raw.min(scale_y_raw),
                MeetOrSlice::Slice => scale_x_raw.max(scale_y_raw),
            };
            let diff_x = target_w as f32 - vb_w * scale;
            let diff_y = target_h as f32 - vb_h * scale;
            let ox = match align {
                AspectRatioAlign::XMinYMin
                | AspectRatioAlign::XMinYMid
                | AspectRatioAlign::XMinYMax => 0.0,
                AspectRatioAlign::XMidYMin
                | AspectRatioAlign::XMidYMid
                | AspectRatioAlign::XMidYMax => diff_x / 2.0,
                AspectRatioAlign::XMaxYMin
                | AspectRatioAlign::XMaxYMid
                | AspectRatioAlign::XMaxYMax => diff_x,
                AspectRatioAlign::None => 0.0,
            };
            let oy = match align {
                AspectRatioAlign::XMinYMin
                | AspectRatioAlign::XMidYMin
                | AspectRatioAlign::XMaxYMin => 0.0,
                AspectRatioAlign::XMinYMid
                | AspectRatioAlign::XMidYMid
                | AspectRatioAlign::XMaxYMid => diff_y / 2.0,
                AspectRatioAlign::XMinYMax
                | AspectRatioAlign::XMidYMax
                | AspectRatioAlign::XMaxYMax => diff_y,
                AspectRatioAlign::None => 0.0,
            };
            (scale, scale, ox, oy)
        }
    };

    let transform = Transform::from_translate(offset_x, offset_y)
        .pre_scale(scale_x, scale_y)
        .pre_translate(-vb_x, -vb_y);

    let initial_state = doc.root_state.clone();

    doc.render(&mut pixmap, transform, &initial_state, current_color);

    let decoded = pixmap_to_decoded_image(&pixmap);

    // Store in render cache
    if let Ok(mut cache) = svg_render_cache().write() {
        cache.insert(cache_key, decoded.clone());
    }

    Some(decoded)
}

/// Converts a premultiplied RGBA `tiny_skia::Pixmap` to straight-alpha `0xAARRGGBB` `DecodedImage`.
pub(crate) fn pixmap_to_decoded_image(pixmap: &Pixmap) -> DecodedImage {
    let pixels: std::sync::Arc<[u32]> = pixmap
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| {
            let a = c[3] as u32;
            match a {
                0 => 0,
                255 => 0xFF00_0000 | ((c[0] as u32) << 16) | ((c[1] as u32) << 8) | (c[2] as u32),
                _ => {
                    let half = a / 2;
                    let r = ((c[0] as u32 * 255 + half) / a).min(255);
                    let g = ((c[1] as u32 * 255 + half) / a).min(255);
                    let b = ((c[2] as u32 * 255 + half) / a).min(255);
                    (a << 24) | (r << 16) | (g << 8) | b
                }
            }
        })
        .collect();

    DecodedImage {
        width: pixmap.width(),
        height: pixmap.height(),
        pixels,
    }
}

const MAX_GLOBAL_SVG_SYMBOLS: usize = 256;
const MAX_GLOBAL_SVG_RAW_SYMBOL_BYTES: usize = 64 * 1024;
const MAX_GLOBAL_SVG_RAW_TOTAL_BYTES: usize = 2 * 1024 * 1024;

#[derive(Default)]
struct BoundedRawSymbolStore {
    entries: HashMap<String, String>,
    total_bytes: usize,
}

impl BoundedRawSymbolStore {
    fn insert(&mut self, id: String, raw: String) {
        if id.is_empty() || raw.len() > MAX_GLOBAL_SVG_RAW_SYMBOL_BYTES {
            return;
        }
        if let Some(old) = self.entries.remove(&id) {
            self.total_bytes = self.total_bytes.saturating_sub(old.len());
        }
        while (self.entries.len() >= MAX_GLOBAL_SVG_SYMBOLS
            || self.total_bytes + raw.len() > MAX_GLOBAL_SVG_RAW_TOTAL_BYTES)
            && !self.entries.is_empty()
        {
            if let Some(evict_key) = self.entries.keys().next().cloned()
                && let Some(evicted) = self.entries.remove(&evict_key)
            {
                self.total_bytes = self.total_bytes.saturating_sub(evicted.len());
            }
        }
        self.total_bytes += raw.len();
        self.entries.insert(id, raw);
    }

    fn clear(&mut self) {
        self.entries.clear();
        self.total_bytes = 0;
    }
}

static GLOBAL_SVG_SYMBOLS: OnceLock<RwLock<HashMap<String, SvgSymbol>>> = OnceLock::new();
static GLOBAL_SVG_RAW_SYMBOLS: OnceLock<RwLock<BoundedRawSymbolStore>> = OnceLock::new();

fn global_svg_symbols() -> &'static RwLock<HashMap<String, SvgSymbol>> {
    GLOBAL_SVG_SYMBOLS.get_or_init(|| RwLock::new(HashMap::new()))
}

fn global_svg_raw_symbols() -> &'static RwLock<BoundedRawSymbolStore> {
    GLOBAL_SVG_RAW_SYMBOLS.get_or_init(|| RwLock::new(BoundedRawSymbolStore::default()))
}

/// Registers an SVG symbol in the global cross-SVG symbol registry.
pub fn register_global_svg_symbol(id: String, symbol: SvgSymbol) {
    if !id.is_empty()
        && let Ok(mut lock) = global_svg_symbols().write()
    {
        if !lock.contains_key(&id)
            && lock.len() >= MAX_GLOBAL_SVG_SYMBOLS
            && let Some(evict_key) = lock.keys().next().cloned()
        {
            lock.remove(&evict_key);
        }
        lock.insert(id, symbol);
    }
}

/// Looks up an SVG symbol in the global cross-SVG symbol registry by ID.
pub fn get_global_svg_symbol(id: &str) -> Option<SvgSymbol> {
    let clean = id.trim_start_matches('#');
    let lock = global_svg_symbols().read().ok()?;
    lock.get(clean).cloned()
}

/// Scans an SVG XML string for `<symbol id="...">` definitions and registers them globally.
pub fn extract_and_register_symbols(svg_xml: &str) {
    if !svg_xml.contains("<symbol") {
        return;
    }
    let mut pos = 0;
    while let Some(start_idx) = svg_xml[pos..].find("<symbol") {
        let abs_start = pos + start_idx;
        if let Some(end_rel) = svg_xml[abs_start..].find("</symbol>") {
            let abs_end = abs_start + end_rel + "</symbol>".len();
            let symbol_block = &svg_xml[abs_start..abs_end];
            if let Some(id_idx) = symbol_block.find("id=\"") {
                let id_start = id_idx + "id=\"".len();
                if let Some(id_end_rel) = symbol_block[id_start..].find('"') {
                    let id = &symbol_block[id_start..id_start + id_end_rel];
                    if let Ok(mut lock) = global_svg_raw_symbols().write() {
                        lock.insert(id.to_string(), symbol_block.to_string());
                    }
                }
            } else if let Some(id_idx) = symbol_block.find("id='") {
                let id_start = id_idx + "id='".len();
                if let Some(id_end_rel) = symbol_block[id_start..].find('\'') {
                    let id = &symbol_block[id_start..id_start + id_end_rel];
                    if let Ok(mut lock) = global_svg_raw_symbols().write() {
                        lock.insert(id.to_string(), symbol_block.to_string());
                    }
                }
            }
            pos = abs_end;
        } else {
            break;
        }
    }
}

/// Resolves `<use href="#id"/>` cross-SVG symbol references by injecting registered symbol `<defs>`.
pub fn resolve_and_inject_symbols(svg_xml: &str) -> std::borrow::Cow<'_, str> {
    if !svg_xml.contains("<use") {
        return std::borrow::Cow::Borrowed(svg_xml);
    }
    let mut injected_defs = String::new();
    if let Ok(sym_map) = global_svg_raw_symbols().read() {
        for (id, sym_xml) in sym_map.entries.iter() {
            let pattern1 = format!("#{id}\"");
            let pattern2 = format!("#{id}'");
            if (svg_xml.contains(&pattern1) || svg_xml.contains(&pattern2))
                && !svg_xml.contains(sym_xml)
            {
                injected_defs.push_str(sym_xml);
            }
        }
    }
    if injected_defs.is_empty() {
        return std::borrow::Cow::Borrowed(svg_xml);
    }
    if let Some(svg_close) = svg_xml.find('>') {
        let mut result = String::with_capacity(svg_xml.len() + injected_defs.len() + 16);
        result.push_str(&svg_xml[..=svg_close]);
        result.push_str("<defs>");
        result.push_str(&injected_defs);
        result.push_str("</defs>");
        result.push_str(&svg_xml[svg_close + 1..]);
        std::borrow::Cow::Owned(result)
    } else {
        std::borrow::Cow::Borrowed(svg_xml)
    }
}

/// Clears all globally registered SVG symbols.
pub fn clear_global_svg_symbols() {
    if let Ok(mut lock) = global_svg_symbols().write() {
        lock.clear();
    }
    if let Ok(mut lock) = global_svg_raw_symbols().write() {
        lock.clear();
    }
}

/// Extracts intrinsic dimensions (width, height) from an SVG document if specified.
pub fn get_svg_intrinsic_dimensions(svg_xml: &str) -> (Option<f32>, Option<f32>) {
    let doc: std::sync::Arc<SvgDocument> = {
        let cached = if let Ok(cache) = svg_doc_cache().read() {
            cache.get(svg_xml)
        } else {
            None
        };
        if let Some(d) = cached {
            d
        } else if let Some(parsed) = SvgDocument::parse(svg_xml) {
            let arc_doc = std::sync::Arc::new(parsed);
            if let Ok(mut cache) = svg_doc_cache().write() {
                cache.insert(svg_xml.to_string(), arc_doc.clone());
            }
            arc_doc
        } else {
            return (None, None);
        }
    };

    match (doc.width, doc.height, doc.view_box) {
        (Some(w), Some(h), _) if w > 0.0 && h > 0.0 => return (Some(w), Some(h)),
        (Some(w), None, Some((_, _, vb_w, vb_h))) if w > 0.0 && vb_h > 0.0 => {
            return (Some(w), Some(w / (vb_w / vb_h)));
        }
        (None, Some(h), Some((_, _, vb_w, vb_h))) if h > 0.0 && vb_h > 0.0 => {
            return (Some(h * (vb_w / vb_h)), Some(h));
        }
        (Some(w), None, _) if w > 0.0 => return (Some(w), None),
        (None, Some(h), _) if h > 0.0 => return (None, Some(h)),
        (None, None, Some((_, _, vb_w, vb_h))) if vb_w > 0.0 && vb_h > 0.0 => {
            return (Some(vb_w), Some(vb_h));
        }
        _ => {}
    }
    for child in &doc.children {
        if let SvgNode::Use {
            href,
            width,
            height,
            ..
        } = child
        {
            let sym_id = href.split('#').next_back().unwrap_or(href).trim();
            let sym = doc
                .symbols
                .get(sym_id)
                .cloned()
                .or_else(|| get_global_svg_symbol(sym_id));
            let sym_vb = sym.and_then(|s| s.view_box);
            match (*width, *height, sym_vb) {
                (Some(w), Some(h), _) => return (Some(w), Some(h)),
                (Some(w), None, Some((_, _, vb_w, vb_h))) if vb_h > 0.0 => {
                    return (Some(w), Some(w / (vb_w / vb_h)));
                }
                (None, Some(h), Some((_, _, vb_w, vb_h))) if vb_h > 0.0 => {
                    return (Some(h * (vb_w / vb_h)), Some(h));
                }
                (Some(w), None, _) => return (Some(w), None),
                (None, Some(h), _) => return (None, Some(h)),
                (None, None, Some((_, _, vb_w, vb_h))) if vb_w > 0.0 && vb_h > 0.0 => {
                    return (Some(vb_w), Some(vb_h));
                }
                _ => {}
            }
        }
    }
    if (svg_xml.contains(" width=") || svg_xml.contains(" height="))
        && (svg_xml.contains("<svg") || svg_xml.contains("<symbol"))
        && let Some((w, h)) = super::resvg_adapter::get_svg_intrinsic_dimensions_resvg(svg_xml)
    {
        return (Some(w), Some(h));
    }
    (None, None)
}

/// Extracts the intrinsic aspect ratio (width / height) from the SVG viewBox or dimensions.
pub fn get_svg_aspect_ratio(svg_xml: &str) -> Option<f32> {
    if svg_xml.trim().is_empty() {
        return None;
    }
    let doc: std::sync::Arc<SvgDocument> = {
        let cached = if let Ok(cache) = svg_doc_cache().read() {
            cache.get(svg_xml)
        } else {
            None
        };
        if let Some(d) = cached {
            d
        } else {
            let parsed = SvgDocument::parse(svg_xml)?;
            let arc_doc = std::sync::Arc::new(parsed);
            if let Ok(mut cache) = svg_doc_cache().write() {
                cache.insert(svg_xml.to_string(), arc_doc.clone());
            }
            arc_doc
        }
    };

    if let Some((_, _, vb_w, vb_h)) = doc.view_box
        && vb_h > 0.0
        && vb_w > 0.0
    {
        return Some(vb_w / vb_h);
    }
    if let (Some(w), Some(h)) = (doc.width, doc.height)
        && h > 0.0
        && w > 0.0
    {
        return Some(w / h);
    }
    for child in &doc.children {
        if let SvgNode::Use { href, .. } = child {
            let sym_id = href.split('#').next_back().unwrap_or(href.as_str()).trim();
            let sym = doc
                .symbols
                .get(sym_id)
                .cloned()
                .or_else(|| get_global_svg_symbol(sym_id));
            if let Some((_, _, vb_w, vb_h)) = sym.and_then(|s| s.view_box)
                && vb_h > 0.0
                && vb_w > 0.0
            {
                return Some(vb_w / vb_h);
            }
        }
    }
    None
}
