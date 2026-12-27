//! Global font manager singleton, face selection, family resolution, and text measurement.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, OnceLock, RwLock};

use fontdue::{Font, FontSettings};

use super::emoji::is_emoji_char;
use super::loader::{
    DEFAULT_FALLBACK_FONTS, FONT_AHEM, FONT_MONO, FONT_SANS, FONT_SANS_BOLD, FONT_SERIF,
    FONT_SERIF_BOLD, decompress_font_bytes, generic_family_fallback, load_system_font_bytes,
    script_candidates_for_char, system_font_filenames_for_family,
};
use super::types::{
    FONT_ACCESS_TICK, FontFamily, FontWeight, MAX_WEB_FONT_FAMILIES, WebFontEntry,
    bump_web_font_epoch, web_font_epoch,
};

/// Global singleton for the font manager.
static FONT_MANAGER: OnceLock<FontManager> = OnceLock::new();

/// Returns a reference to the global [`FontManager`] singleton.
///
/// Initializes on first call by parsing the embedded TTF font data.
pub fn font_manager() -> &'static FontManager {
    FONT_MANAGER.get_or_init(FontManager::new)
}

/// Prunes custom web fonts loaded across navigations, reclaiming heap allocations.
pub fn prune_web_fonts() {
    font_manager().prune_web_fonts();
}

/// Manages loaded font faces and provides text measurement and glyph rasterization.
pub struct FontManager {
    pub(crate) sans_regular: Arc<Font>,
    pub sans_regular_data: Arc<[u8]>,
    pub(crate) sans_bold: Arc<Font>,
    pub sans_bold_data: Arc<[u8]>,
    pub(crate) serif_regular: Arc<Font>,
    pub serif_regular_data: Arc<[u8]>,
    pub(crate) serif_bold: Arc<Font>,
    pub serif_bold_data: Arc<[u8]>,
    pub(crate) mono: Arc<Font>,
    pub mono_data: Arc<[u8]>,
    pub(crate) fallback_fonts: RwLock<Vec<Arc<Font>>>,
    pub(crate) fallback_data: RwLock<Vec<Arc<[u8]>>>,
    pub(crate) unloaded_fallbacks: RwLock<Vec<&'static str>>,
    pub(crate) missing_glyphs: RwLock<HashSet<char>>,
    pub(crate) web_fonts: RwLock<HashMap<u32, WebFontEntry>>,
    pub(crate) family_to_id: RwLock<HashMap<String, u32>>,
    /// Memoised `font-family` → [`FontFamily`] lookups.
    ///
    /// Style resolution and the display-list builder resolve the same handful of
    /// family strings thousands of times per layout. Resolving allocates (the
    /// string is lowercased and split), so it must not run per text command.
    /// Entries are dropped whenever a font is registered or pruned, which bumps
    /// the web-font epoch.
    pub(crate) resolved_families: RwLock<(u64, HashMap<String, FontFamily>)>,
    pub(crate) next_font_id: AtomicU32,
}

impl Default for FontManager {
    fn default() -> Self {
        Self::new()
    }
}

impl FontManager {
    /// Creates a new `FontManager` prioritizing native platform system fonts,
    /// with graceful fallback to embedded DejaVu fonts.
    pub fn new() -> Self {
        let settings = FontSettings::default();

        let load_face = |filenames: &[&str], embedded: &'static [u8]| -> (Arc<Font>, Arc<[u8]>) {
            let data: Arc<[u8]> = filenames
                .iter()
                .find_map(|&f| load_system_font_bytes(f))
                .unwrap_or_else(|| Arc::from(embedded));
            let font =
                Arc::new(Font::from_bytes(&data[..], settings).expect("Failed to parse font"));
            (font, data)
        };
        let (sans_regular, sans_regular_data) = load_face(&["arial.ttf", "segoeui.ttf"], FONT_SANS);
        let (sans_bold, sans_bold_data) =
            load_face(&["arialbd.ttf", "segoeuib.ttf"], FONT_SANS_BOLD);
        let (serif_regular, serif_regular_data) =
            load_face(&["times.ttf", "georgia.ttf"], FONT_SERIF);
        let (serif_bold, serif_bold_data) =
            load_face(&["timesbd.ttf", "georgiab.ttf"], FONT_SERIF_BOLD);
        let (mono, mono_data) = load_face(&["consola.ttf", "cour.ttf"], FONT_MONO);

        let fallback_names: Vec<&'static str> = DEFAULT_FALLBACK_FONTS.to_vec();

        let mgr = Self {
            sans_regular,
            sans_regular_data,
            sans_bold,
            sans_bold_data,
            serif_regular,
            serif_regular_data,
            serif_bold,
            serif_bold_data,
            mono,
            mono_data,
            fallback_fonts: RwLock::new(Vec::new()),
            fallback_data: RwLock::new(Vec::new()),
            unloaded_fallbacks: RwLock::new(fallback_names),
            missing_glyphs: RwLock::new(HashSet::new()),
            web_fonts: RwLock::new(HashMap::new()),
            family_to_id: RwLock::new(HashMap::new()),
            resolved_families: RwLock::new((0, HashMap::new())),
            next_font_id: AtomicU32::new(1),
        };
        let _ = mgr.register_web_font("Ahem", FontWeight::Regular, FONT_AHEM);
        let _ = mgr.register_web_font("Ahem", FontWeight::Bold, FONT_AHEM);
        mgr
    }

    /// Selects the appropriate font face based on family and weight.
    pub fn select_font(&self, family: FontFamily, weight: FontWeight) -> Arc<Font> {
        match family {
            FontFamily::Monospace => Arc::clone(&self.mono),
            FontFamily::Serif => match weight {
                FontWeight::Bold => Arc::clone(&self.serif_bold),
                FontWeight::Regular => Arc::clone(&self.serif_regular),
            },
            FontFamily::SansSerif => match weight {
                FontWeight::Bold => Arc::clone(&self.sans_bold),
                FontWeight::Regular => Arc::clone(&self.sans_regular),
            },
            FontFamily::Custom(id) => {
                if let Ok(web_fonts) = self.web_fonts.read()
                    && let Some(entry) = web_fonts.get(&id)
                {
                    entry.last_accessed.store(
                        FONT_ACCESS_TICK.fetch_add(1, Ordering::Relaxed),
                        Ordering::Relaxed,
                    );
                    let font_opt = match weight {
                        FontWeight::Bold => entry.bold.first().or_else(|| entry.regular.first()),
                        FontWeight::Regular => entry.regular.first().or_else(|| entry.bold.first()),
                    };
                    if let Some(font) = font_opt {
                        return Arc::clone(font);
                    }
                }
                match weight {
                    FontWeight::Bold => Arc::clone(&self.sans_bold),
                    FontWeight::Regular => Arc::clone(&self.sans_regular),
                }
            }
        }
    }

    /// Returns the raw font byte data for the specified family and weight.
    pub fn select_font_data(&self, family: FontFamily, weight: FontWeight) -> Arc<[u8]> {
        match family {
            FontFamily::Monospace => Arc::clone(&self.mono_data),
            FontFamily::Serif => match weight {
                FontWeight::Bold => Arc::clone(&self.serif_bold_data),
                FontWeight::Regular => Arc::clone(&self.serif_regular_data),
            },
            FontFamily::SansSerif => match weight {
                FontWeight::Bold => Arc::clone(&self.sans_bold_data),
                FontWeight::Regular => Arc::clone(&self.sans_regular_data),
            },
            FontFamily::Custom(id) => {
                if let Ok(web_fonts) = self.web_fonts.read()
                    && let Some(entry) = web_fonts.get(&id)
                {
                    let data_opt = match weight {
                        FontWeight::Bold => entry
                            .bold_data
                            .first()
                            .or_else(|| entry.regular_data.first()),
                        FontWeight::Regular => entry
                            .regular_data
                            .first()
                            .or_else(|| entry.bold_data.first()),
                    };
                    if let Some(data) = data_opt {
                        return Arc::clone(data);
                    }
                }
                match weight {
                    FontWeight::Bold => Arc::clone(&self.sans_bold_data),
                    FontWeight::Regular => Arc::clone(&self.sans_regular_data),
                }
            }
        }
    }

    /// Shapes text using OpenType tables (GSUB / GPOS) via `rustybuzz`.
    pub fn shape_text(
        &self,
        text: &str,
        font_size: f32,
        weight: FontWeight,
        family: FontFamily,
        letter_spacing: f32,
    ) -> super::shaping::ShapedRun {
        let data = if let Some(ch) = text.chars().find(|&c| super::shaping::is_complex_char(c)) {
            self.select_font_data_for_char(family, weight, ch)
        } else {
            self.select_font_data(family, weight)
        };
        super::shaping::shape_text_with_font_data(&data, 0, text, font_size, letter_spacing)
            .unwrap_or_default()
    }

    /// Returns the raw font byte data corresponding to the font face selected for `ch`.
    pub fn select_font_data_for_char(
        &self,
        family: FontFamily,
        weight: FontWeight,
        ch: char,
    ) -> Arc<[u8]> {
        let primary = self.select_font(family, weight);
        if ch.is_ascii_whitespace() || primary.lookup_glyph_index(ch) != 0 {
            return self.select_font_data(family, weight);
        }

        if let FontFamily::Custom(id) = family
            && let Ok(web_fonts) = self.web_fonts.read()
            && let Some(entry) = web_fonts.get(&id)
        {
            let faces = match weight {
                FontWeight::Bold => entry
                    .bold
                    .iter()
                    .zip(entry.bold_data.iter())
                    .chain(entry.regular.iter().zip(entry.regular_data.iter())),
                FontWeight::Regular => entry
                    .regular
                    .iter()
                    .zip(entry.regular_data.iter())
                    .chain(entry.bold.iter().zip(entry.bold_data.iter())),
            };
            for (face, data) in faces {
                if face.lookup_glyph_index(ch) != 0 {
                    return Arc::clone(data);
                }
            }
        }

        let _ = self.select_font_for_char(family, weight, ch);

        if let Ok(loaded_fonts) = self.fallback_fonts.read()
            && let Ok(loaded_data) = self.fallback_data.read()
        {
            for (fb, data) in loaded_fonts.iter().zip(loaded_data.iter()) {
                if fb.lookup_glyph_index(ch) != 0 {
                    return Arc::clone(data);
                }
            }
        }

        self.select_font_data(family, weight)
    }

    fn try_load_fallback(&self, name: &str, ch: char) -> Option<Arc<Font>> {
        let trace = std::env::var_os("MANGO_FONT_TRACE").is_some_and(|v| v == "1")
            || std::env::var_os("MANGO_LAYOUT_TRACE").is_some_and(|v| v == "1");
        let started = std::time::Instant::now();
        let font_data = load_system_font_bytes(name)?;
        let byte_len = font_data.len();
        // Check the font's cmap before fontdue expands every glyph outline.
        // A fallback font that cannot render this character must never incur
        // the large per-glyph geometry cost or remain resident in the manager.
        let has_glyph = rustybuzz::ttf_parser::Face::parse(&font_data, 0)
            .ok()
            .is_some_and(|face| face.glyph_index(ch).is_some());
        if !has_glyph {
            if trace {
                eprintln!(
                    "[FONT TRACE] fallback_skip={} bytes={} reason=no-glyph char=U+{:04X} elapsed={:?}",
                    name,
                    byte_len,
                    ch as u32,
                    started.elapsed()
                );
            }
            return None;
        }

        // CJK collections contain tens of thousands of outlines. Full scale
        // subdivision and GSUB alternates make fontdue eagerly expand them to
        // hundreds of MiB even though browser fallback text is normally 16px.
        // CJK is not GSUB-shaped in this engine, so keep its fallback geometry
        // tuned to common text sizes and omit substitution-only outlines.
        let is_large_cjk = name.contains("CJK") || name == "DroidSansFallbackFull.ttf";
        let settings = if is_large_cjk {
            FontSettings {
                scale: 16.0,
                load_substitutions: false,
                ..FontSettings::default()
            }
        } else {
            FontSettings::default()
        };
        let parsed = Font::from_bytes(Arc::clone(&font_data), settings);
        if trace {
            let rss_kib = std::fs::read_to_string("/proc/self/status")
                .ok()
                .and_then(|status| {
                    status.lines().find_map(|line| {
                        line.strip_prefix("VmRSS:")
                            .and_then(|value| value.split_whitespace().next())
                            .and_then(|value| value.parse::<usize>().ok())
                    })
                })
                .unwrap_or(0);
            eprintln!(
                "[FONT TRACE] fallback_attempt={} bytes={} parsed={} scale={} substitutions={} rss={} KiB elapsed={:?}",
                name,
                byte_len,
                parsed.is_ok(),
                settings.scale,
                settings.load_substitutions,
                rss_kib,
                started.elapsed()
            );
        }
        let font = parsed.ok()?;
        let font = Arc::new(font);
        // Acquire both write locks in a fixed order before pushing so `fallback_fonts`
        // and `fallback_data` stay strictly index-aligned under concurrency.
        if let (Ok(mut loaded), Ok(mut loaded_data)) =
            (self.fallback_fonts.write(), self.fallback_data.write())
        {
            loaded.push(Arc::clone(&font));
            loaded_data.push(font_data);
        }
        Some(font)
    }

    /// Selects a font face that contains a glyph for `ch`, falling back to platform Indic/CJK/symbol fonts.
    pub fn select_font_for_char(
        &self,
        family: FontFamily,
        weight: FontWeight,
        ch: char,
    ) -> Arc<Font> {
        let primary = self.select_font(family, weight);
        if ch.is_ascii_whitespace() || primary.lookup_glyph_index(ch) != 0 {
            return primary;
        }

        if let FontFamily::Custom(id) = family
            && let Ok(web_fonts) = self.web_fonts.read()
            && let Some(entry) = web_fonts.get(&id)
        {
            let faces = match weight {
                FontWeight::Bold => entry.bold.iter().chain(entry.regular.iter()),
                FontWeight::Regular => entry.regular.iter().chain(entry.bold.iter()),
            };
            for face in faces {
                if face.lookup_glyph_index(ch) != 0 {
                    return Arc::clone(face);
                }
            }
        }

        if let Ok(missing) = self.missing_glyphs.read()
            && missing.contains(&ch)
        {
            return primary;
        }

        if super::emoji::is_private_use(ch) {
            if let Ok(mut missing) = self.missing_glyphs.write() {
                missing.insert(ch);
            }
            return primary;
        }

        if let Ok(loaded) = self.fallback_fonts.read() {
            for fb in loaded.iter() {
                if fb.lookup_glyph_index(ch) != 0 {
                    return Arc::clone(fb);
                }
            }
        }

        let script_candidates = script_candidates_for_char(ch);
        if let Ok(mut pending) = self.unloaded_fallbacks.write() {
            // Double-check loaded fallbacks under write lock in case another thread loaded them
            if let Ok(loaded) = self.fallback_fonts.read() {
                for fb in loaded.iter() {
                    if fb.lookup_glyph_index(ch) != 0 {
                        return Arc::clone(fb);
                    }
                }
            }

            let mut found_font = None;

            if !script_candidates.is_empty() {
                for &target_name in script_candidates {
                    if let Some(pos) = pending
                        .iter()
                        .position(|&name| name.eq_ignore_ascii_case(target_name))
                    {
                        let name = pending.remove(pos);
                        if let Some(font) = self.try_load_fallback(name, ch)
                            && font.lookup_glyph_index(ch) != 0
                        {
                            found_font = Some(font);
                            break;
                        }
                    }
                }
            }

            if found_font.is_none() {
                let mut remaining = Vec::with_capacity(pending.len());
                for name in pending.drain(..) {
                    if found_font.is_none() {
                        if let Some(font) = self.try_load_fallback(name, ch) {
                            if font.lookup_glyph_index(ch) != 0 {
                                found_font = Some(font);
                            } else {
                                // Keep the font in `remaining`? It's already loaded in
                                // `fallback_fonts`, so don't drop unloaded fonts we didn't check.
                            }
                            continue;
                        }
                        // Failed to load or missing for this char: keep for other queries only if not permanently missing.
                        remaining.push(name);
                    } else {
                        remaining.push(name);
                    }
                }
                *pending = remaining;
            }

            if let Some(fb) = found_font {
                return fb;
            }
        }

        // Final re-check before permanently caching as missing
        if let Ok(loaded) = self.fallback_fonts.read() {
            for fb in loaded.iter() {
                if fb.lookup_glyph_index(ch) != 0 {
                    return Arc::clone(fb);
                }
            }
        }

        if let Ok(mut missing) = self.missing_glyphs.write() {
            missing.insert(ch);
        }

        primary
    }

    /// Returns the font's (ascent, descent, line_gap) in pixels at the specified font size.
    pub fn font_metrics(
        &self,
        family: FontFamily,
        weight: FontWeight,
        font_size: f32,
    ) -> (f32, f32, f32) {
        if font_size <= 0.0 {
            return (0.0, 0.0, 0.0);
        }
        let mgr_ptr = self as *const FontManager as usize;
        let epoch = super::types::web_font_epoch();
        let size_bits = font_size.to_bits();
        if let Some(cached) =
            super::family_cache::get_cached_metrics(mgr_ptr, epoch, family, weight, size_bits)
        {
            return cached;
        }
        let font = self.select_font(family, weight);
        let px_size = font_size.max(1.0);
        let metrics = if let Some(lm) = font.horizontal_line_metrics(px_size) {
            (lm.ascent, lm.descent.abs(), lm.line_gap)
        } else {
            (px_size * 0.8, px_size * 0.2, 0.0)
        };
        super::family_cache::put_cached_metrics(mgr_ptr, epoch, family, weight, size_bits, metrics);
        metrics
    }

    /// Registers a downloadable web font (WOFF2, WOFF1, TrueType, or OpenType) into the font manager.
    pub fn register_web_font(
        &self,
        family_name: &str,
        weight: FontWeight,
        font_data: &[u8],
    ) -> Result<u32, String> {
        let raw_bytes: Cow<[u8]> = if font_data.starts_with(b"data:") {
            if let Ok(data_str) = std::str::from_utf8(font_data) {
                if let Some(comma_idx) = data_str.find(',') {
                    let metadata = &data_str[..comma_idx];
                    let payload = &data_str[comma_idx + 1..];
                    if metadata.contains(";base64") {
                        if let Some(dec) = crate::base64::base64_decode(payload) {
                            Cow::Owned(dec)
                        } else {
                            return Err("Invalid base64 encoding in font data URI".to_string());
                        }
                    } else {
                        Cow::Borrowed(payload.as_bytes())
                    }
                } else {
                    return Err("Invalid font data URI: missing comma".to_string());
                }
            } else {
                return Err("Invalid UTF-8 in font data URI".to_string());
            }
        } else {
            Cow::Borrowed(font_data)
        };

        let key = family_name
            .trim()
            .trim_matches('\'')
            .trim_matches('"')
            .to_ascii_lowercase();

        let mut family_map = self.family_to_id.write().map_err(|e| e.to_string())?;
        let mut web_fonts = self.web_fonts.write().map_err(|e| e.to_string())?;

        if let Some(&existing_id) = family_map.get(&key)
            && let Some(entry) = web_fonts.get(&existing_id)
        {
            const MAX_WEB_FONT_SLICES: usize = 32;
            let (slice_count, exact_match) = match weight {
                FontWeight::Bold => (
                    entry.bold.len(),
                    entry
                        .bold_data
                        .iter()
                        .any(|d| d.as_ref() == raw_bytes.as_ref()),
                ),
                FontWeight::Regular => (
                    entry.regular.len(),
                    entry
                        .regular_data
                        .iter()
                        .any(|d| d.as_ref() == raw_bytes.as_ref()),
                ),
            };
            if exact_match || slice_count >= MAX_WEB_FONT_SLICES {
                return Ok(existing_id);
            }
        }

        let decompressed = decompress_font_bytes(&raw_bytes)?;
        let font = Arc::new(
            Font::from_bytes(decompressed.as_ref(), FontSettings::default())
                .map_err(|e| format!("Failed to parse TrueType/OpenType font tables: {}", e))?,
        );
        let font_data: Arc<[u8]> = Arc::from(decompressed.as_ref());

        let id = if let Some(&existing_id) = family_map.get(&key) {
            if let Some(entry) = web_fonts.get_mut(&existing_id) {
                entry.last_accessed.store(
                    FONT_ACCESS_TICK.fetch_add(1, Ordering::Relaxed),
                    Ordering::Relaxed,
                );
                match weight {
                    FontWeight::Bold => {
                        entry.bold.push(Arc::clone(&font));
                        entry.bold_data.push(Arc::clone(&font_data));
                    }
                    FontWeight::Regular => {
                        entry.regular.push(Arc::clone(&font));
                        entry.regular_data.push(Arc::clone(&font_data));
                    }
                }
            }
            existing_id
        } else {
            if web_fonts.len() >= MAX_WEB_FONT_FAMILIES {
                let oldest_id = web_fonts
                    .iter()
                    .filter(|(_, entry)| !entry.is_system)
                    .min_by_key(|(_, entry)| entry.last_accessed.load(Ordering::Relaxed))
                    .map(|(id, _)| *id);
                if let Some(old_id) = oldest_id
                    && let Some(removed) = web_fonts.remove(&old_id)
                {
                    let key = removed
                        .family_name
                        .trim()
                        .trim_matches('\'')
                        .trim_matches('"')
                        .to_ascii_lowercase();
                    family_map.remove(&key);
                    drop(removed);
                }
            }

            let new_id = self.next_font_id.fetch_add(1, Ordering::Relaxed);
            let mut entry = WebFontEntry {
                family_name: family_name.to_string(),
                regular: Vec::new(),
                regular_data: Vec::new(),
                bold: Vec::new(),
                bold_data: Vec::new(),
                is_system: false,
                last_accessed: std::sync::atomic::AtomicU64::new(
                    FONT_ACCESS_TICK.fetch_add(1, Ordering::Relaxed),
                ),
            };
            match weight {
                FontWeight::Bold => {
                    entry.bold.push(Arc::clone(&font));
                    entry.bold_data.push(Arc::clone(&font_data));
                }
                FontWeight::Regular => {
                    entry.regular.push(Arc::clone(&font));
                    entry.regular_data.push(Arc::clone(&font_data));
                }
            }
            family_map.insert(key, new_id);
            web_fonts.insert(new_id, entry);
            new_id
        };

        bump_web_font_epoch();
        Ok(id)
    }

    /// Checks if a custom web font family has been registered.
    pub fn has_web_font(&self, family_name: &str) -> bool {
        let key = family_name
            .trim()
            .trim_matches('\'')
            .trim_matches('"')
            .to_ascii_lowercase();
        self.family_to_id
            .read()
            .map(|m| m.contains_key(&key))
            .unwrap_or(false)
    }

    /// Checks if a specific weight for a custom web font family has been registered.
    pub fn has_web_font_weight(&self, family_name: &str, weight: FontWeight) -> bool {
        let key = family_name
            .trim()
            .trim_matches('\'')
            .trim_matches('"')
            .to_ascii_lowercase();
        if let Ok(family_map) = self.family_to_id.read()
            && let Some(&id) = family_map.get(&key)
            && let Ok(web_fonts) = self.web_fonts.read()
            && let Some(entry) = web_fonts.get(&id)
        {
            return match weight {
                FontWeight::Bold => !entry.bold.is_empty(),
                FontWeight::Regular => !entry.regular.is_empty(),
            };
        }
        false
    }

    /// Returns human-readable description of a font family including loaded weights.
    pub fn debug_family_name(&self, family: FontFamily) -> String {
        match family {
            FontFamily::SansSerif => "SansSerif".to_string(),
            FontFamily::Serif => "Serif".to_string(),
            FontFamily::Monospace => "Monospace".to_string(),
            FontFamily::Custom(id) => self
                .web_fonts
                .read()
                .ok()
                .and_then(|m| {
                    m.get(&id).map(|e| {
                        format!(
                            "{}(has_reg={}, has_bold={})",
                            e.family_name,
                            !e.regular.is_empty(),
                            !e.bold.is_empty()
                        )
                    })
                })
                .unwrap_or_else(|| format!("Custom({})", id)),
        }
    }

    /// Maps a CSS `font-family` string to a `FontFamily` enum via the global FontManager.
    pub fn resolve_family(family_str: &str) -> FontFamily {
        font_manager().resolve_family_for(family_str)
    }

    /// Maps a CSS `font-family` string to a `FontFamily` enum, prioritizing registered web fonts
    /// and named platform system fonts (`Verdana`, `Segoe UI`, `Arial`, etc.).
    ///
    /// Results are memoised per web-font epoch: the resolution walks the family
    /// list, lowercases it and consults a lock-protected map, which is far too
    /// expensive to repeat for every text node in a display list.
    pub fn resolve_family_for(&self, family_str: &str) -> FontFamily {
        let mgr_ptr = self as *const FontManager as usize;
        let epoch = super::types::web_font_epoch();
        if let Some(family) = super::family_cache::get_cached_family(mgr_ptr, epoch, family_str) {
            return family;
        }
        {
            let cache = match self.resolved_families.read() {
                Ok(cache) => cache,
                Err(poisoned) => poisoned.into_inner(),
            };
            if cache.0 == epoch
                && let Some(&family) = cache.1.get(family_str)
            {
                super::family_cache::put_cached_family(mgr_ptr, epoch, family_str, family);
                return family;
            }
        }

        let family = self.resolve_family_uncached(family_str);

        {
            let mut cache = match self.resolved_families.write() {
                Ok(cache) => cache,
                Err(poisoned) => poisoned.into_inner(),
            };
            if cache.0 != epoch {
                cache.0 = epoch;
                cache.1.clear();
            }
            // Page CSS controls this string, so keep the cache bounded.
            if cache.1.len() < 512 {
                cache.1.insert(family_str.to_string(), family);
            }
        }
        super::family_cache::put_cached_family(mgr_ptr, epoch, family_str, family);
        family
    }

    fn resolve_family_uncached(&self, family_str: &str) -> FontFamily {
        for item in family_str.split(',') {
            let mut clean = item
                .trim()
                .trim_matches('\'')
                .trim_matches('"')
                .to_ascii_lowercase();
            if clean.is_empty() {
                continue;
            }

            if matches!(
                clean.as_str(),
                "system-ui" | "-apple-system" | "blinkmacsystemfont"
            ) {
                clean = "segoe ui".to_string();
            }

            if let Ok(family_map) = self.family_to_id.read()
                && let Some(&id) = family_map.get(&clean)
            {
                return FontFamily::Custom(id);
            }

            if clean == "sans-serif" {
                return FontFamily::SansSerif;
            } else if clean == "serif" {
                return FontFamily::Serif;
            } else if clean == "monospace" {
                return FontFamily::Monospace;
            } else if clean == "cursive" || clean == "fantasy" {
                return FontFamily::SansSerif;
            }

            if let Some((reg_file, bold_file)) = system_font_filenames_for_family(clean.as_str()) {
                if clean == "arial" || clean == "helvetica" {
                    return FontFamily::SansSerif;
                }
                if clean == "times new roman" || clean == "times" {
                    return FontFamily::Serif;
                }
                if clean == "courier new" || clean == "courier" {
                    return FontFamily::Monospace;
                }

                if let Ok(family_map) = self.family_to_id.read()
                    && let Some(&id) = family_map.get(&clean)
                {
                    return FontFamily::Custom(id);
                }

                // Load and parse font files without holding `family_to_id` write lock.
                if let Some(reg_bytes) = load_system_font_bytes(reg_file)
                    && let Ok(reg_font) = Font::from_bytes(&reg_bytes[..], FontSettings::default())
                {
                    let reg_font = Arc::new(reg_font);
                    let reg_data: Arc<[u8]> = Arc::clone(&reg_bytes);
                    let bold_data: Option<Arc<[u8]>> = load_system_font_bytes(bold_file);
                    let bold_font: Option<Arc<Font>> = bold_data.as_ref().and_then(|b| {
                        Font::from_bytes(&b[..], FontSettings::default())
                            .ok()
                            .map(Arc::new)
                    });

                    let mut family_map = match self.family_to_id.write() {
                        Ok(m) => m,
                        Err(_) => continue,
                    };
                    if let Some(&id) = family_map.get(&clean) {
                        return FontFamily::Custom(id);
                    }
                    let new_id = self.next_font_id.fetch_add(1, Ordering::Relaxed);
                    if let Ok(mut web_fonts) = self.web_fonts.write() {
                        family_map.insert(clean.clone(), new_id);
                        if clean == "segoe ui" {
                            family_map.insert("segoe".to_string(), new_id);
                            family_map.insert("system-ui".to_string(), new_id);
                            family_map.insert("-apple-system".to_string(), new_id);
                            family_map.insert("blinkmacsystemfont".to_string(), new_id);
                        }
                        let bold_vec = bold_font.into_iter().collect();
                        let bold_data_vec = bold_data.into_iter().collect();
                        web_fonts.insert(
                            new_id,
                            WebFontEntry {
                                family_name: clean,
                                regular: vec![reg_font],
                                regular_data: vec![reg_data],
                                bold: bold_vec,
                                bold_data: bold_data_vec,
                                is_system: true,
                                last_accessed: std::sync::atomic::AtomicU64::new(
                                    FONT_ACCESS_TICK.fetch_add(1, Ordering::Relaxed),
                                ),
                            },
                        );
                        return FontFamily::Custom(new_id);
                    }
                }
            }
        }

        generic_family_fallback(&family_str.to_lowercase())
    }

    /// Prunes custom web fonts loaded across navigations, reclaiming heap allocations.
    pub fn prune_web_fonts(&self) {
        if let Ok(mut family_map) = self.family_to_id.write()
            && let Ok(mut web_fonts) = self.web_fonts.write()
        {
            let to_remove: Vec<(u32, String)> = web_fonts
                .iter()
                .filter(|(_, entry)| !entry.is_system)
                .map(|(id, entry)| (*id, entry.family_name.clone()))
                .collect();

            for (id, family_name) in to_remove {
                let key = family_name
                    .trim()
                    .trim_matches('\'')
                    .trim_matches('"')
                    .to_ascii_lowercase();
                family_map.remove(&key);
                if let Some(removed) = web_fonts.remove(&id) {
                    drop(removed);
                }
            }
            bump_web_font_epoch();
        }
    }

    /// Returns the current generation counter of loaded web fonts.
    pub fn web_font_epoch(&self) -> u64 {
        web_font_epoch()
    }

    /// Measures the total width and height of a text string at the given font size.
    pub fn measure_text(
        &self,
        text: &str,
        font_size: f32,
        weight: FontWeight,
        family: FontFamily,
    ) -> (f32, f32) {
        self.measure_text_with_spacing(text, font_size, weight, family, 0.0)
    }

    /// Measures the total width and height of a text string at the given font size,
    /// adding `letter_spacing` after each character.
    pub fn measure_text_with_spacing(
        &self,
        text: &str,
        font_size: f32,
        weight: FontWeight,
        family: FontFamily,
        letter_spacing: f32,
    ) -> (f32, f32) {
        super::measure_cache::measure_text_with_spacing_cached(
            self,
            text,
            font_size,
            weight,
            family,
            letter_spacing,
        )
    }

    /// Measures text using default SansSerif family (for UI elements).
    pub fn measure_text_sans(&self, text: &str, font_size: f32, weight: FontWeight) -> (f32, f32) {
        self.measure_text(text, font_size, weight, FontFamily::SansSerif)
    }

    /// Measures the advance width of a single character.
    pub fn measure_char_width(
        &self,
        ch: char,
        font_size: f32,
        weight: FontWeight,
        family: FontFamily,
    ) -> f32 {
        if font_size <= 0.0 || super::emoji::is_zero_width_or_format(ch) {
            return 0.0;
        }
        if is_emoji_char(ch) {
            return font_size.max(1.0);
        }
        let font = self.select_font_for_char(family, weight, ch);
        let metrics = font.metrics(ch, font_size.max(1.0));
        let synth_extra = if weight == FontWeight::Bold
            && std::ptr::eq(
                font.as_ref(),
                self.select_font(family, FontWeight::Regular).as_ref(),
            )
            && !ch.is_whitespace()
        {
            if font_size >= 28.0 { 2.0 } else { 1.0 }
        } else {
            0.0
        };
        metrics.advance_width + synth_extra
    }
}

// SAFETY: FontManager contains thread-safe types (`Arc<Font>`, `RwLock<...>`, `AtomicU32`).
// `fontdue::Font` is immutable and safe to share across threads, and we never mutate fonts after construction.
unsafe impl Send for FontManager {}
// SAFETY: All internal mutable state is synchronized via `RwLock` or `AtomicU32`.
unsafe impl Sync for FontManager {}
