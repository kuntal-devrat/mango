use mango_css::computed::ComputedStyle;
use mango_paint::{FontFamily, FontWeight};
use smol_str::SmolStr;
use std::cell::RefCell;

const LINE_HEIGHT_L1_SIZE: usize = 64;
const LINE_HEIGHT_L1_MASK: usize = LINE_HEIGHT_L1_SIZE - 1;

#[derive(Clone, Copy)]
pub(crate) struct StyleFontMetrics {
    pub family: FontFamily,
    pub weight: FontWeight,
    pub ascent: f32,
    pub descent: f32,
    pub line_height: f32,
}

#[derive(Clone)]
struct StyleMetricsL1Entry {
    epoch: u64,
    font_size_bits: u32,
    explicit_lh_bits: u32,
    is_bold: bool,
    font_family_key: SmolStr,
    metrics: StyleFontMetrics,
}

#[derive(Clone, Copy)]
struct LineHeightL1Entry {
    epoch: u64,
    family: FontFamily,
    weight: FontWeight,
    font_size_bits: u32,
    line_height: f32,
}

thread_local! {
    static NORMAL_LINE_HEIGHT_CACHE: RefCell<[Option<LineHeightL1Entry>; LINE_HEIGHT_L1_SIZE]> =
        const { RefCell::new([const { None }; LINE_HEIGHT_L1_SIZE]) };
    static STYLE_METRICS_L1: RefCell<[Option<StyleMetricsL1Entry>; LINE_HEIGHT_L1_SIZE]> =
        const { RefCell::new([const { None }; LINE_HEIGHT_L1_SIZE]) };
}

#[inline(always)]
fn style_metrics_slot(
    family_str: &str,
    font_size_bits: u32,
    explicit_lh_bits: u32,
    is_bold: bool,
) -> usize {
    let mut h: usize = (font_size_bits as usize)
        .wrapping_mul(0x9e37_79b9)
        .wrapping_add((explicit_lh_bits as usize).wrapping_mul(0x517c_c1b7))
        .wrapping_add(is_bold as usize);
    for &b in family_str.as_bytes() {
        h = (h ^ (b as usize)).wrapping_mul(0x100000001b3);
    }
    h & LINE_HEIGHT_L1_MASK
}

/// Resolves `(FontFamily, FontWeight, ascent, descent, used_line_height)` for `style`
/// in a single thread-local cache lookup.
#[inline]
pub(crate) fn style_font_metrics(style: &ComputedStyle) -> StyleFontMetrics {
    let epoch = mango_text::web_font_epoch();
    let size_bits = style.font_size.to_bits();
    let explicit_lh_bits = style
        .line_height
        .map(|v| v.max(0.0).to_bits())
        .unwrap_or(u32::MAX);
    let is_bold = is_bold_weight(style.font_weight, style.font_size);
    let slot = style_metrics_slot(
        style.font_family.as_str(),
        size_bits,
        explicit_lh_bits,
        is_bold,
    );
    if let Some(cached) = STYLE_METRICS_L1.with(|cache| {
        let cache = cache.borrow();
        if let Some(entry) = &cache[slot]
            && entry.epoch == epoch
            && entry.font_size_bits == size_bits
            && entry.explicit_lh_bits == explicit_lh_bits
            && entry.is_bold == is_bold
            && entry.font_family_key.as_str() == style.font_family.as_str()
        {
            return Some(entry.metrics);
        }
        None
    }) {
        return cached;
    }

    let family = font_family_for(style);
    let weight = if is_bold {
        FontWeight::Bold
    } else {
        FontWeight::Regular
    };
    let (ascent, descent, gap) =
        mango_text::font_manager().font_metrics(family, weight, style.font_size);
    let line_height = style
        .line_height
        .map(|v| v.max(0.0))
        .unwrap_or_else(|| (ascent + descent + gap).max(1.0));
    let metrics = StyleFontMetrics {
        family,
        weight,
        ascent,
        descent,
        line_height,
    };
    STYLE_METRICS_L1.with(|cache| {
        if let Ok(mut cache) = cache.try_borrow_mut() {
            cache[slot] = Some(StyleMetricsL1Entry {
                epoch,
                font_size_bits: size_bits,
                explicit_lh_bits,
                is_bold,
                font_family_key: SmolStr::new(style.font_family.as_str()),
                metrics,
            });
        }
    });
    metrics
}

#[inline(always)]
fn line_height_slot(family: FontFamily, weight: FontWeight, font_size_bits: u32) -> usize {
    let fam_bits: usize = match family {
        FontFamily::SansSerif => 0x1111,
        FontFamily::Serif => 0x2222,
        FontFamily::Monospace => 0x3333,
        FontFamily::Custom(id) => 0x4444_0000 ^ (id as usize),
    };
    let wt_bits: usize = match weight {
        FontWeight::Regular => 0,
        FontWeight::Bold => 1,
    };
    ((font_size_bits as usize)
        .wrapping_mul(0x9e37_79b9)
        .wrapping_add(fam_bits)
        .wrapping_add(wt_bits.wrapping_mul(0x517c_c1b7)))
        & LINE_HEIGHT_L1_MASK
}

pub fn is_combining_mark(ch: char) -> bool {
    matches!(ch,
        '\u{0300}'..='\u{036F}' // Combining Diacritical Marks
        | '\u{1AB0}'..='\u{1AFF}' // Combining Diacritical Marks Extended
        | '\u{1DC0}'..='\u{1DFF}' // Combining Diacritical Marks Supplement
        | '\u{20D0}'..='\u{20FF}' // Combining Diacritical Marks for Symbols
        | '\u{FE20}'..='\u{FE2F}' // Combining Half Marks
        | '\u{0E31}' | '\u{0E34}'..='\u{0E3A}' | '\u{0E47}'..='\u{0E4E}' // Thai combining vowels and tones
        | '\u{064B}'..='\u{065F}' | '\u{0670}' // Arabic Tashkeel (Fatha, Damma, Kasra, Shadda, Sukun)
        | '\u{0591}'..='\u{05BD}' | '\u{05BF}' | '\u{05C1}' | '\u{05C2}' | '\u{05C4}' | '\u{05C5}' | '\u{05C7}' // Hebrew Niqqud / Cantillation
        | '\u{0901}'..='\u{0903}' | '\u{093C}' | '\u{093E}'..='\u{094C}' | '\u{094D}' | '\u{0951}'..='\u{0954}' // Devanagari vowel signs & virama
    )
}

/// Returns true if a character belongs to CJK writing systems (which break lines at character boundaries).
pub fn is_cjk_char(ch: char) -> bool {
    if is_combining_mark(ch) {
        return false;
    }
    matches!(ch,
        '\u{4E00}'..='\u{9FFF}'   // CJK Unified Ideographs
        | '\u{3400}'..='\u{4DBF}' // CJK Extension A
        | '\u{20000}'..='\u{2FA1F}' // CJK Extension B-I
        | '\u{F900}'..='\u{FAFF}' // CJK Compatibility
        | '\u{3040}'..='\u{309F}' // Hiragana
        | '\u{30A0}'..='\u{30FF}' // Katakana
        | '\u{31F0}'..='\u{31FF}' // Katakana Extensions
        | '\u{AC00}'..='\u{D7AF}' // Hangul Syllables
        | '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}' // Hangul Jamo
        | '\u{3100}'..='\u{312F}' // Bopomofo
    )
}

/// Returns true if a character is CJK closing punctuation (which cannot begin a line).
pub fn is_cjk_closing_punct(ch: char) -> bool {
    matches!(
        ch,
        '）' | '」'
            | '』'
            | '】'
            | '》'
            | '”'
            | '’'
            | '〕'
            | '〗'
            | '〙'
            | '。'
            | '，'
            | '、'
            | '；'
            | '：'
            | '！'
            | '？'
            | ')'
            | ']'
            | '}'
            | '>'
            | '!'
            | '?'
            | ','
            | '.'
            | ':'
            | ';'
    )
}

/// Returns true if a character is CJK opening punctuation (which cannot end a line).
pub fn is_cjk_opening_punct(ch: char) -> bool {
    matches!(
        ch,
        '（' | '「'
            | '『'
            | '【'
            | '《'
            | '“'
            | '‘'
            | '〔'
            | '〖'
            | '〘'
            | '('
            | '['
            | '{'
            | '<'
    )
}

/// Returns true if a character belongs to an RTL script (Arabic or Hebrew).
pub fn is_rtl_char(ch: char) -> bool {
    matches!(ch,
        '\u{0590}'..='\u{05FF}' // Hebrew
        | '\u{0600}'..='\u{06FF}' // Arabic
        | '\u{0750}'..='\u{077F}' // Arabic Supplement
        | '\u{08A0}'..='\u{08FF}' // Arabic Extended-A
        | '\u{FB50}'..='\u{FDFF}' // Arabic Presentation Forms-A
        | '\u{FE70}'..='\u{FEFF}' // Arabic Presentation Forms-B
    )
}

/// Shapes complex scripts (Arabic, Devanagari, Thai) and visually orders RTL text with paragraph direction using UAX#9.
pub fn shape_and_bidi_text_with_dir(text: &str, is_rtl_dir: bool) -> String {
    let shaped = crate::shaping::shape_complex_script(text);
    if !shaped.chars().any(is_rtl_char) && !is_rtl_dir {
        return shaped;
    }
    crate::bidi::reorder_bidi_text(&shaped, is_rtl_dir)
}

/// Shapes complex scripts and visually orders RTL text for LTR rasterization.
pub fn shape_and_bidi_text(text: &str) -> String {
    shape_and_bidi_text_with_dir(text, false)
}

/// Returns true if a font weight should be rendered with bold glyphs.
/// Weights >= 600 are bold; medium (500) is bold only for large display headings (>= 32px).
pub fn is_bold_weight(weight: mango_css::values::FontWeight, font_size: f32) -> bool {
    match weight {
        mango_css::values::FontWeight::Bold | mango_css::values::FontWeight::Bolder => true,
        mango_css::values::FontWeight::Numeric(w) => w >= 600 || (w >= 420 && font_size >= 32.0),
        _ => false,
    }
}

/// Resolves the render weight for a computed style (CSS 400/700 → Regular/Bold).
pub(crate) fn font_weight_for(style: &ComputedStyle) -> FontWeight {
    if is_bold_weight(style.font_weight, style.font_size) {
        FontWeight::Bold
    } else {
        FontWeight::Regular
    }
}

/// Resolves the render font family for a computed style.
pub(crate) fn font_family_for(style: &ComputedStyle) -> FontFamily {
    mango_text::resolve_family(&style.font_family)
}

/// The used line height of a run: the declared `line-height`, or the font's own
/// `ascent + descent + line-gap` for `normal` — which is how Chromium computes it,
/// rather than a fixed multiple of the font size (CSS 2.1 §10.8.1).
pub(crate) fn used_line_height(
    style: &ComputedStyle,
    family: FontFamily,
    weight: FontWeight,
) -> f32 {
    if let Some(explicit) = style.line_height {
        return explicit.max(0.0);
    }
    let epoch = mango_text::web_font_epoch();
    let size_bits = style.font_size.to_bits();
    let slot = line_height_slot(family, weight, size_bits);
    if let Some(cached) = NORMAL_LINE_HEIGHT_CACHE.with(|cache| {
        let cache = cache.borrow();
        if let Some(entry) = cache[slot]
            && entry.epoch == epoch
            && entry.family == family
            && entry.weight == weight
            && entry.font_size_bits == size_bits
        {
            return Some(entry.line_height);
        }
        None
    }) {
        return cached;
    }
    let (ascent, descent, gap) =
        mango_text::font_manager().font_metrics(family, weight, style.font_size);
    let line_height = (ascent + descent + gap).max(1.0);
    NORMAL_LINE_HEIGHT_CACHE.with(|cache| {
        if let Ok(mut cache) = cache.try_borrow_mut() {
            cache[slot] = Some(LineHeightL1Entry {
                epoch,
                family,
                weight,
                font_size_bits: size_bits,
                line_height,
            });
        }
    });
    line_height
}
