//! In-memory LRU cache for text measurements powered by `quick_cache`.
//!
//! Avoids redundant per-character metric lookups and complex script shaping
//! across recurring words and phrases during layout passes.

use std::sync::OnceLock;

use quick_cache::Equivalent;
use quick_cache::sync::Cache;

use smol_str::SmolStr;

use super::emoji::is_emoji_char;
use super::manager::FontManager;
use super::types::{FontFamily, FontWeight, web_font_epoch};

struct MeasureMemoryTrace {
    enabled: bool,
    text: Option<String>,
    rss_start_kib: usize,
    started: Option<std::time::Instant>,
}

static TRACE_INITIALIZED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static TRACE_ENABLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn is_trace_enabled() -> bool {
    if !TRACE_INITIALIZED.load(std::sync::atomic::Ordering::Relaxed) {
        let enabled = std::env::var_os("MANGO_FONT_TRACE").is_some_and(|value| value == "1")
            || std::env::var_os("MANGO_LAYOUT_TRACE").is_some_and(|value| value == "1");
        TRACE_ENABLED.store(enabled, std::sync::atomic::Ordering::Relaxed);
        TRACE_INITIALIZED.store(true, std::sync::atomic::Ordering::Relaxed);
        enabled
    } else {
        TRACE_ENABLED.load(std::sync::atomic::Ordering::Relaxed)
    }
}

impl MeasureMemoryTrace {
    fn new(text: &str) -> Self {
        Self {
            enabled: true,
            text: Some(text.chars().take(32).collect()),
            rss_start_kib: measure_process_rss_kib(),
            started: Some(std::time::Instant::now()),
        }
    }
}

impl Drop for MeasureMemoryTrace {
    fn drop(&mut self) {
        if !self.enabled {
            return;
        }
        let Some(started) = self.started else {
            return;
        };
        let rss_end_kib = measure_process_rss_kib();
        let delta_kib = rss_end_kib as isize - self.rss_start_kib as isize;
        if delta_kib >= 2048 || started.elapsed() >= std::time::Duration::from_millis(50) {
            eprintln!(
                "[FONT MEASURE TRACE] text={:?} rss_delta={} KiB elapsed={:?}",
                self.text.as_deref().unwrap_or(""),
                delta_kib,
                started.elapsed()
            );
        }
    }
}

fn measure_process_rss_kib() -> usize {
    #[cfg(target_os = "linux")]
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if let Some(value) = line.strip_prefix("VmRSS:")
                && let Some(kb) = value.split_whitespace().next()
                && let Ok(kb) = kb.parse()
            {
                return kb;
            }
        }
    }
    0
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TextMeasureKey {
    pub epoch: u64,
    pub family: FontFamily,
    pub weight: FontWeight,
    pub font_size_bits: u32,
    pub spacing_bits: u32,
    pub text: SmolStr,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct TextMeasureKeyRef<'a> {
    pub epoch: u64,
    pub family: FontFamily,
    pub weight: FontWeight,
    pub font_size_bits: u32,
    pub spacing_bits: u32,
    pub text: &'a str,
}

impl Equivalent<TextMeasureKey> for TextMeasureKeyRef<'_> {
    fn equivalent(&self, key: &TextMeasureKey) -> bool {
        self.epoch == key.epoch
            && self.family == key.family
            && self.weight == key.weight
            && self.font_size_bits == key.font_size_bits
            && self.spacing_bits == key.spacing_bits
            && self.text == key.text.as_str()
    }
}

static TEXT_MEASURE_CACHE: OnceLock<Cache<TextMeasureKey, (f32, f32)>> = OnceLock::new();

const L1_SIZE: usize = 1024;
const L1_MASK: usize = L1_SIZE - 1;
const L1_INLINE_CAP: usize = 48;

struct L1Entry {
    epoch: u64,
    family: FontFamily,
    weight: FontWeight,
    font_size_bits: u32,
    spacing_bits: u32,
    inline_len: u8,
    inline_buf: [u8; L1_INLINE_CAP],
    overflow: Option<SmolStr>,
    dims: (f32, f32),
}

impl L1Entry {
    #[inline]
    fn from_str(
        epoch: u64,
        family: FontFamily,
        weight: FontWeight,
        font_size_bits: u32,
        spacing_bits: u32,
        text: &str,
        dims: (f32, f32),
    ) -> Self {
        let bytes = text.as_bytes();
        let mut inline_buf = [0u8; L1_INLINE_CAP];
        let (inline_len, overflow) = if bytes.len() <= L1_INLINE_CAP {
            inline_buf[..bytes.len()].copy_from_slice(bytes);
            (bytes.len() as u8, None)
        } else {
            (0, Some(SmolStr::new(text)))
        };
        Self {
            epoch,
            family,
            weight,
            font_size_bits,
            spacing_bits,
            inline_len,
            inline_buf,
            overflow,
            dims,
        }
    }

    #[inline(always)]
    fn matches_str(&self, text: &str) -> bool {
        match &self.overflow {
            Some(s) => s.as_str() == text,
            None => &self.inline_buf[..self.inline_len as usize] == text.as_bytes(),
        }
    }
}

thread_local! {
    static L1_CACHE: std::cell::RefCell<Vec<Option<L1Entry>>> =
        std::cell::RefCell::new((0..L1_SIZE).map(|_| None).collect());
}

#[inline(always)]
fn fast_text_hash(text: &str, font_size_bits: u32, weight: FontWeight, spacing_bits: u32) -> usize {
    let wt_mix = match weight {
        FontWeight::Regular => 0x1111_usize,
        FontWeight::Bold => 0x9e37_79b9_usize,
    };
    let mut h = (font_size_bits as usize)
        .wrapping_mul(0x517cc1b727220a95)
        .wrapping_add(wt_mix)
        .wrapping_add((spacing_bits as usize).wrapping_mul(0x94d049bb));
    for &b in text.as_bytes() {
        h = (h ^ (b as usize)).wrapping_mul(0x100000001b3);
    }
    h
}

#[inline]
fn put_l1_entry(l1_idx: usize, key: &TextMeasureKeyRef<'_>, dims: (f32, f32)) {
    L1_CACHE.with(|cache| {
        if let Ok(mut c) = cache.try_borrow_mut() {
            c[l1_idx] = Some(L1Entry::from_str(
                key.epoch,
                key.family,
                key.weight,
                key.font_size_bits,
                key.spacing_bits,
                key.text,
                dims,
            ));
        }
    });
}

fn cache() -> &'static Cache<TextMeasureKey, (f32, f32)> {
    TEXT_MEASURE_CACHE.get_or_init(|| Cache::new(32_768))
}

/// Clears the text measurement cache.
pub fn clear_text_measure_cache() {
    if let Some(c) = TEXT_MEASURE_CACHE.get() {
        c.clear();
    }
    L1_CACHE.with(|c| {
        if let Ok(mut c) = c.try_borrow_mut() {
            for slot in c.iter_mut() {
                *slot = None;
            }
        }
    });
}

/// Measures text width and height with LRU caching to eliminate repeated shaping.
pub fn measure_text_with_spacing_cached(
    fm: &FontManager,
    text: &str,
    font_size: f32,
    weight: FontWeight,
    family: FontFamily,
    letter_spacing: f32,
) -> (f32, f32) {
    let _memory_trace = if is_trace_enabled() {
        Some(MeasureMemoryTrace::new(text))
    } else {
        None
    };
    if font_size <= 0.0 || text.is_empty() {
        return (0.0, 0.0);
    }
    let epoch = web_font_epoch();
    let font_size_bits = font_size.to_bits();
    let spacing_bits = letter_spacing.to_bits();

    let l1_idx = fast_text_hash(text, font_size_bits, weight, spacing_bits) & L1_MASK;
    let l1_hit = L1_CACHE.with(|cache| {
        if let Ok(c) = cache.try_borrow()
            && let Some(entry) = &c[l1_idx]
            && entry.epoch == epoch
            && entry.family == family
            && entry.weight == weight
            && entry.font_size_bits == font_size_bits
            && entry.spacing_bits == spacing_bits
            && entry.matches_str(text)
        {
            return Some(entry.dims);
        }
        None
    });
    if let Some(cached) = l1_hit {
        return cached;
    }

    let lookup_key = TextMeasureKeyRef {
        epoch,
        family,
        weight,
        font_size_bits,
        spacing_bits,
        text,
    };
    if let Some(cached) = cache().get(&lookup_key) {
        put_l1_entry(l1_idx, &lookup_key, cached);
        return cached;
    }

    let primary_font = fm.select_font(family, weight);
    let reg_font = if weight == FontWeight::Regular {
        std::sync::Arc::clone(&primary_font)
    } else {
        fm.select_font(family, FontWeight::Regular)
    };
    let is_synth_bold = weight == FontWeight::Bold && std::sync::Arc::ptr_eq(&primary_font, &reg_font);
    let px_size = font_size.max(1.0);
    let is_ascii = text.is_ascii();

    if !is_synth_bold
        && !is_ascii
        && !text.contains('\n')
        && !text.chars().any(is_emoji_char)
        && text.chars().any(super::shaping::is_complex_char)
    {
        let runs = super::segmentation::segment_script_runs(text);
        let mut total_w = 0.0f32;
        let mut max_h = px_size * 1.2;
        let mut all_measured = true;

        for run in runs {
            if run.script.is_complex() {
                let data = fm.select_font_data_for_char(family, weight, run.representative_char);
                let font = fm.select_font_for_char(family, weight, run.representative_char);
                if let Some(shaped) = super::shaping::shape_text_with_font_data(
                    &data,
                    0,
                    run.text,
                    px_size,
                    letter_spacing,
                ) {
                    total_w += shaped.width;
                    if let Some(lm) = font.horizontal_line_metrics(px_size) {
                        max_h = max_h.max(lm.new_line_size);
                    }
                } else {
                    all_measured = false;
                    break;
                }
            } else {
                for ch in run.text.chars() {
                    let fallback_font;
                    let font_ref =
                        if ch.is_ascii_whitespace() || primary_font.lookup_glyph_index(ch) != 0 {
                            primary_font.as_ref()
                        } else {
                            fallback_font = fm.select_font_for_char(family, weight, ch);
                            fallback_font.as_ref()
                        };
                    let metrics = font_ref.metrics(ch, px_size);
                    total_w += metrics.advance_width + letter_spacing;
                }
            }
        }

        if all_measured && total_w > 0.0 {
            let dims = (total_w, max_h);
            put_l1_entry(l1_idx, &lookup_key, dims);
            cache().insert(
                TextMeasureKey {
                    epoch,
                    family,
                    weight,
                    font_size_bits,
                    spacing_bits,
                    text: SmolStr::new(text),
                },
                dims,
            );
            return dims;
        }
    }

    let shaped_text;
    let text_to_measure = if !is_ascii && text.chars().any(super::shaping::is_complex_char) {
        shaped_text = super::shaping::shape_complex_script(text);
        &shaped_text
    } else {
        text
    };

    let mut total_width = 0.0f32;
    for ch in text_to_measure.chars() {
        if ch == '\n' {
            continue;
        }
        if !is_ascii {
            if super::emoji::is_zero_width_or_format(ch) {
                continue;
            }
            if is_emoji_char(ch) {
                total_width += px_size + letter_spacing;
                continue;
            }
        }
        let fallback_font;
        let font_ref = if ch.is_ascii_whitespace() || primary_font.lookup_glyph_index(ch) != 0 {
            primary_font.as_ref()
        } else {
            fallback_font = fm.select_font_for_char(family, weight, ch);
            fallback_font.as_ref()
        };
        let metrics = font_ref.metrics(ch, px_size);
        let synth_extra =
            if is_synth_bold && std::ptr::eq(font_ref, reg_font.as_ref()) && !ch.is_whitespace() {
                if px_size >= 48.0 {
                    3.0
                } else if px_size >= 28.0 {
                    2.0
                } else {
                    1.0
                }
            } else {
                0.0
            };
        total_width += metrics.advance_width + synth_extra + letter_spacing;
    }

    let line_metrics = primary_font.horizontal_line_metrics(px_size);
    let height = line_metrics
        .map(|lm| lm.new_line_size)
        .unwrap_or(px_size * 1.2);

    let dims = (total_width, height);
    put_l1_entry(l1_idx, &lookup_key, dims);
    cache().insert(
        TextMeasureKey {
            epoch,
            family,
            weight,
            font_size_bits,
            spacing_bits,
            text: SmolStr::new(text),
        },
        dims,
    );
    dims
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_text_measure_cache_lookup_ref() {
        clear_text_measure_cache();
        let fm = FontManager::new();
        let dims1 = measure_text_with_spacing_cached(
            &fm,
            "Hello World with enough characters to exceed 22 bytes inline buffer!",
            16.0,
            FontWeight::Regular,
            FontFamily::SansSerif,
            0.0,
        );
        assert!(dims1.0 > 0.0);
        assert!(dims1.1 > 0.0);

        // Second call must hit the cache via TextMeasureKeyRef without heap allocation
        let dims2 = measure_text_with_spacing_cached(
            &fm,
            "Hello World with enough characters to exceed 22 bytes inline buffer!",
            16.0,
            FontWeight::Regular,
            FontFamily::SansSerif,
            0.0,
        );
        assert_eq!(dims1, dims2);
    }
}
