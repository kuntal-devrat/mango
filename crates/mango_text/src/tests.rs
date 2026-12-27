use mango_core::Color;

use super::loader::{FONT_MONO, FONT_SANS};
use super::*;

#[test]
fn test_font_manager_initializes() {
    let fm = font_manager();
    let (w, h) = fm.measure_text("Hello", 16.0, FontWeight::Regular, FontFamily::SansSerif);
    assert!(w > 0.0, "text width should be positive");
    assert!(h > 0.0, "text height should be positive");
}

#[test]
fn test_proportional_measurement() {
    let fm = font_manager();
    let (w_wide, _) = fm.measure_text("WWWWW", 16.0, FontWeight::Regular, FontFamily::SansSerif);
    let (w_narrow, _) = fm.measure_text("iiiii", 16.0, FontWeight::Regular, FontFamily::SansSerif);
    assert!(
        w_wide > w_narrow,
        "W ({w_wide}) should be wider than i ({w_narrow})"
    );
}

#[test]
fn test_bold_measurement() {
    let fm = font_manager();
    let (w_regular, _) = fm.measure_text("Hello", 16.0, FontWeight::Regular, FontFamily::SansSerif);
    let (w_bold, _) = fm.measure_text("Hello", 16.0, FontWeight::Bold, FontFamily::SansSerif);
    println!("w_regular={}, w_bold={}", w_regular, w_bold);
    assert!(w_regular > 0.0);
    assert!(w_bold > 0.0);
}

#[test]
fn test_serif_measurement() {
    let fm = font_manager();
    let (w_serif, h_serif) =
        fm.measure_text("Moby-Dick", 16.0, FontWeight::Regular, FontFamily::Serif);
    let (w_serif_bold, _) = fm.measure_text("Moby-Dick", 16.0, FontWeight::Bold, FontFamily::Serif);
    assert!(w_serif > 0.0, "serif width should be positive");
    assert!(h_serif > 0.0, "serif height should be positive");
    assert!(w_serif_bold > 0.0, "serif bold width should be positive");
}

#[test]
fn test_mono_measurement() {
    let fm = font_manager();
    let w_a = fm
        .select_font(FontFamily::Monospace, FontWeight::Regular)
        .metrics('a', 16.0)
        .advance_width;
    let w_m = fm
        .select_font(FontFamily::Monospace, FontWeight::Regular)
        .metrics('M', 16.0)
        .advance_width;
    assert!(
        (w_a - w_m).abs() < 0.01,
        "monospace chars should have equal width: a={w_a}, M={w_m}"
    );
}

#[test]
fn test_rasterize_text_no_panic() {
    let fm = font_manager();
    let mut buffer = vec![0xFFFFFFu32; 200 * 50];
    fm.rasterize_text(
        &mut buffer,
        200,
        50,
        5,
        5,
        "Hello World!",
        Color::BLACK,
        16.0,
        FontWeight::Regular,
        FontFamily::SansSerif,
        FontStyle::Normal,
        0.0,
    );
    let modified = buffer.iter().filter(|&&px| px != 0xFFFFFF).count();
    assert!(
        modified > 0,
        "rasterize_text should have painted some pixels"
    );
}

#[test]
fn test_resolve_family() {
    assert_eq!(
        FontManager::resolve_family("monospace"),
        FontFamily::Monospace
    );
    assert_eq!(
        FontManager::resolve_family("Courier New"),
        FontFamily::Monospace
    );
    assert_eq!(FontManager::resolve_family("Arial"), FontFamily::SansSerif);
    assert_eq!(
        FontManager::resolve_family("sans-serif"),
        FontFamily::SansSerif
    );
    assert_eq!(FontManager::resolve_family("serif"), FontFamily::Serif);
    assert_eq!(
        FontManager::resolve_family("Times New Roman"),
        FontFamily::Serif
    );
    let georgia = FontManager::resolve_family("Georgia");
    assert!(
        georgia == FontFamily::Serif || matches!(georgia, FontFamily::Custom(_)),
        "Georgia should resolve to Custom(id) if installed on system, or fallback to Serif"
    );
}

#[test]
fn test_web_font_registration_and_resolution() {
    let fm = font_manager();
    assert!(!fm.has_web_font("CustomWikipediaSans"));

    let font_id = fm
        .register_web_font("CustomWikipediaSans", FontWeight::Regular, FONT_SANS)
        .expect("should register TTF bytes as web font");

    assert!(fm.has_web_font("CustomWikipediaSans"));
    assert!(fm.has_web_font("customwikipediasans"));

    let resolved = fm.resolve_family_for("'CustomWikipediaSans', sans-serif");
    assert_eq!(resolved, FontFamily::Custom(font_id));

    let (w, h) = fm.measure_text("Wikipedia Parity", 18.0, FontWeight::Regular, resolved);
    assert!(w > 0.0);
    assert!(h > 0.0);
}

#[test]
fn test_web_font_registration_via_data_uri() {
    let fm = font_manager();
    let result = fm.register_web_font(
        "BadFont",
        FontWeight::Regular,
        b"data:font/woff2;base64,AAAA",
    );
    assert!(result.is_err());

    let ahem_b64 = concat!(
        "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"
    );
    let woff2_b64 = format!("data:font/woff2;base64,{}", ahem_b64);
    let valid_result =
        fm.register_web_font("WptValidMetrics", FontWeight::Regular, woff2_b64.as_bytes());
    let font_id = valid_result.expect("should register valid WOFF2 font");
    let resolved = fm.resolve_family_for("'WptValidMetrics', sans-serif");
    assert_eq!(resolved, FontFamily::Custom(font_id));

    let (ascent, descent, gap) = fm.font_metrics(resolved, FontWeight::Regular, 50.0);
    assert_eq!(ascent, 40.0, "Ascent at 50px must be 40.0 (80% of 50px)");
    assert_eq!(descent, 10.0, "Descent at 50px must be 10.0 (20% of 50px)");
    assert_eq!(gap, 0.0);
}

#[test]
fn test_glyph_caching() {
    let fm = font_manager();
    let font = fm.select_font(FontFamily::SansSerif, FontWeight::Regular);
    let g1 =
        fm.get_or_rasterize_glyph(FontFamily::SansSerif, FontWeight::Regular, &font, 'M', 16.0);
    let g2 =
        fm.get_or_rasterize_glyph(FontFamily::SansSerif, FontWeight::Regular, &font, 'M', 16.0);
    assert_eq!(g1.metrics.width, g2.metrics.width);
    assert_eq!(g1.metrics.height, g2.metrics.height);
    assert_eq!(g1.bitmap.len(), g2.bitmap.len());
    assert!(std::sync::Arc::ptr_eq(&g1.bitmap, &g2.bitmap));
}

#[test]
fn test_indic_font_fallback() {
    let fm = font_manager();
    let indic_languages = [
        ("Hindi", "हिन्दी"),
        ("Bengali", "বাংলা"),
        ("Telugu", "తెలుగు"),
        ("Marathi", "मराठी"),
        ("Tamil", "தமிழ்"),
        ("Gujarati", "ગુજરાતી"),
        ("Kannada", "ಕನ್ನಡ"),
        ("Malayalam", "മലയാളം"),
        ("Punjabi", "ਪੰਜਾਬੀ"),
    ];

    for (lang, text) in indic_languages {
        assert!(
            text.chars().any(super::shaping::is_indic_char),
            "Characters in {lang} must be recognized as Indic"
        );

        let (w, h) = fm.measure_text(text, 14.0, FontWeight::Regular, FontFamily::SansSerif);
        assert!(w > 0.0, "{lang} measured width must be > 0: got {w}");
        assert!(h > 0.0, "{lang} measured height must be > 0: got {h}");

        let run = fm.shape_text(text, 14.0, FontWeight::Regular, FontFamily::SansSerif, 0.0);
        assert!(!run.glyphs.is_empty(), "{lang} must shape into glyphs");
        assert!(run.width > 0.0, "{lang} shaped run width must be > 0");

        let mut buf = vec![0u32; 200 * 50];
        fm.rasterize_text(
            &mut buf,
            200,
            50,
            0,
            0,
            text,
            Color::WHITE,
            14.0,
            FontWeight::Regular,
            FontFamily::SansSerif,
            FontStyle::Normal,
            0.0,
        );
        assert!(
            buf.iter().any(|&p| p != 0),
            "{lang} must render non-zero pixels"
        );
    }
}

#[test]
fn test_multilingual_font_fallback() {
    let fm = font_manager();
    let samples = [
        ("Chinese", "芒果浏览器"),
        ("Japanese", "こんにちは世界"),
        ("Korean", "안녕하세요"),
        ("Arabic", "العربية"),
        ("Thai", "ภาษาไทย"),
        ("Hebrew", "שלום עולם"),
        ("Emoji", "🥭🚀"),
    ];

    for (lang, text) in samples {
        let (w, h) = fm.measure_text(text, 16.0, FontWeight::Regular, FontFamily::SansSerif);
        assert!(w > 0.0, "Language {lang} width must be > 0, got {w}");
        assert!(h > 0.0, "Language {lang} height must be > 0, got {h}");

        let mut buf = vec![0u32; 300 * 60];
        fm.rasterize_text(
            &mut buf,
            300,
            60,
            0,
            0,
            text,
            Color::WHITE,
            16.0,
            FontWeight::Regular,
            FontFamily::SansSerif,
            FontStyle::Normal,
            0.0,
        );
        assert!(
            buf.iter().any(|&p| p != 0),
            "Language {lang} must rasterize non-zero pixels"
        );
    }
}

#[test]
fn test_subpixel_text_rendering() {
    let fm = font_manager();
    let mut buffer = vec![0xFFFFFFu32; 200 * 50];
    fm.rasterize_text_subpixel(
        &mut buffer,
        200,
        50,
        10,
        10,
        "ClearType Subpixel",
        Color::BLACK,
        16.0,
        FontWeight::Regular,
        FontFamily::SansSerif,
        FontStyle::Normal,
        0.0,
    );

    let modified = buffer.iter().filter(|&&px| px != 0xFFFFFF).count();
    assert!(modified > 0, "Subpixel rendering must modify buffer pixels");

    let has_colored_subpixel_edges = buffer.iter().any(|&px| {
        let r = (px >> 16) & 0xFF;
        let g = (px >> 8) & 0xFF;
        let b = px & 0xFF;
        r != g || g != b
    });
    assert!(
        has_colored_subpixel_edges,
        "Subpixel rendering must yield distinct R, G, B channels on edge pixels"
    );
}

#[test]
fn test_color_emoji_rendering() {
    assert!(is_emoji_char('🥭'));
    assert!(is_emoji_char('🚀'));
    assert!(is_emoji_char('😀'));
    assert!(is_emoji_char('🔥'));
    assert!(is_emoji_char('🎉'));
    assert!(is_emoji_char('⭐'));
    assert!(is_emoji_char('\u{2764}'));
    assert!(!is_emoji_char('A'));
    assert!(!is_emoji_char('7'));

    let mango_emoji = rasterize_color_emoji('🥭', 24);
    assert_eq!(mango_emoji.width, 24);
    assert_eq!(mango_emoji.height, 24);
    assert!(!mango_emoji.pixels.is_empty());

    let has_warm_orange = mango_emoji.pixels.iter().any(|&p| {
        let r = (p >> 16) & 0xFF;
        let g = (p >> 8) & 0xFF;
        let b = p & 0xFF;
        r > 200 && g > 80 && g < 220 && b < 80
    });
    let has_green_leaf = mango_emoji.pixels.iter().any(|&p| {
        let r = (p >> 16) & 0xFF;
        let g = (p >> 8) & 0xFF;
        let b = p & 0xFF;
        g > r && g > b && g > 80
    });
    assert!(
        has_warm_orange,
        "Mango emoji must contain golden/orange body pixels"
    );
    assert!(has_green_leaf, "Mango emoji must contain green leaf pixels");

    let fm = font_manager();
    let mut buf = vec![0xFFFFFFu32; 100 * 40];
    fm.rasterize_text(
        &mut buf,
        100,
        40,
        5,
        5,
        "🥭 Rocket 🚀",
        Color::BLACK,
        20.0,
        FontWeight::Regular,
        FontFamily::SansSerif,
        FontStyle::Normal,
        0.0,
    );
    let non_white = buf.iter().filter(|&&p| p != 0xFFFFFF).count();
    assert!(non_white > 0, "Emoji text rasterization must draw pixels");
}

#[test]
fn test_variable_font_axis_interpolation() {
    let mut ttf = Vec::new();
    ttf.extend_from_slice(&[0x00, 0x01, 0x00, 0x00]);
    ttf.extend_from_slice(&1u16.to_be_bytes());
    ttf.extend_from_slice(&[0x00, 0x10, 0x00, 0x00, 0x00, 0x00]);

    let fvar_offset = 12 + 16;
    ttf.extend_from_slice(b"fvar");
    ttf.extend_from_slice(&0u32.to_be_bytes());
    ttf.extend_from_slice(&(fvar_offset as u32).to_be_bytes());
    let fvar_len = 16 + 20;
    ttf.extend_from_slice(&(fvar_len as u32).to_be_bytes());

    ttf.extend_from_slice(&1u16.to_be_bytes());
    ttf.extend_from_slice(&0u16.to_be_bytes());
    ttf.extend_from_slice(&16u16.to_be_bytes());
    ttf.extend_from_slice(&2u16.to_be_bytes());
    ttf.extend_from_slice(&1u16.to_be_bytes());
    ttf.extend_from_slice(&20u16.to_be_bytes());
    ttf.extend_from_slice(&0u16.to_be_bytes());
    ttf.extend_from_slice(&0u16.to_be_bytes());

    ttf.extend_from_slice(b"wght");
    ttf.extend_from_slice(&(100i32 * 65536).to_be_bytes());
    ttf.extend_from_slice(&(400i32 * 65536).to_be_bytes());
    ttf.extend_from_slice(&(900i32 * 65536).to_be_bytes());
    ttf.extend_from_slice(&0u16.to_be_bytes());
    ttf.extend_from_slice(&256u16.to_be_bytes());

    let meta = parse_fvar_table(&ttf).expect("fvar table should parse successfully");
    assert_eq!(meta.axes.len(), 1);
    let wght = &meta.axes[0];
    assert_eq!(&wght.tag, b"wght");
    assert_eq!(wght.tag_str, "wght");
    assert!((wght.min_value - 100.0).abs() < 0.01);
    assert!((wght.default_value - 400.0).abs() < 0.01);
    assert!((wght.max_value - 900.0).abs() < 0.01);

    assert_eq!(interpolate_axis(wght, 400.0), 0.0);
    assert!((interpolate_axis(wght, 100.0) - (-1.0)).abs() < 0.001);
    assert!((interpolate_axis(wght, 900.0) - 1.0).abs() < 0.001);
    assert!((interpolate_axis(wght, 650.0) - 0.5).abs() < 0.001);
}

#[test]
fn test_render_ddg_snippet_glyphs() {
    let fm = font_manager();
    let family = fm.resolve_family_for("sans-serif");
    let text = "while guaranteeing memory-safety and thread-safety, empowering developers to debug at compile-time. In addition to that Rust has great documentation and a user-friendly";
    let mut buf = vec![0xFFFFFFFFu32; 1000 * 100];
    fm.rasterize_text_clipped(
        &mut buf,
        1000,
        100,
        10,
        20,
        text,
        Color::BLACK,
        14.0,
        FontWeight::Regular,
        family,
        FontStyle::Normal,
        0.0,
        mango_core::Rect::new(0.0, 0.0, 1000.0, 100.0),
    );
    let rendered_dark_pixels = buf.iter().filter(|&&px| px != 0xFFFFFFFF).count();
    assert!(
        rendered_dark_pixels > 100,
        "expected glyph rasterization to draw pixels into buffer, got {rendered_dark_pixels}"
    );
}

#[test]
fn test_web_font_multiple_slices() {
    let fm = FontManager::new();
    let id = fm
        .register_web_font("TestSliceFamily", FontWeight::Regular, FONT_SANS)
        .unwrap();
    let id2 = fm
        .register_web_font("TestSliceFamily", FontWeight::Regular, FONT_MONO)
        .unwrap();
    assert_eq!(id, id2);

    let web_fonts = fm.web_fonts.read().unwrap();
    let entry = web_fonts.get(&id).expect("custom family should exist");
    assert_eq!(
        entry.regular.len(),
        2,
        "distinct @font-face subsets for the same family/weight must both be kept"
    );
    drop(web_fonts);

    let (w, _) = fm.measure_text_with_spacing(
        "Install",
        18.0,
        FontWeight::Regular,
        FontFamily::Custom(id),
        0.0,
    );
    assert!(w > 0.0);
}

#[test]
fn test_prune_web_fonts() {
    let fm = FontManager::new();
    let family_name = "PrunableWebFont";
    let id = fm
        .register_web_font(family_name, FontWeight::Regular, FONT_SANS)
        .expect("register web font should succeed");

    assert!(fm.has_web_font(family_name));
    let resolved = fm.resolve_family_for(family_name);
    assert_eq!(resolved, FontFamily::Custom(id));

    fm.prune_web_fonts();
    assert!(!fm.has_web_font(family_name));

    let sans = fm.resolve_family_for("sans-serif");
    assert_eq!(sans, FontFamily::SansSerif);
    let (w, h) = fm.measure_text("Hello", 16.0, FontWeight::Regular, sans);
    assert!(w > 0.0 && h > 0.0);
}

#[test]
fn test_arabic_shaping_and_ligatures() {
    use super::shaping::{shape_arabic, shape_complex_script};

    // "كتب": Kaf (\u{0643}), Teh (\u{062A}), Beh (\u{0628})
    // Kaf connects to Teh (initial: \u{FEDB})
    // Teh connects Kaf and Beh (medial: \u{FE98})
    // Beh connects from Teh (final: \u{FE90})
    let shaped = shape_arabic("كتب");
    assert_eq!(shaped, "\u{FEDB}\u{FE98}\u{FE90}");

    // Lam-Alef ligature: Lam (\u{0644}) + Alef (\u{0627}) -> \u{FEFB}
    let lam_alef = shape_arabic("لا");
    assert_eq!(lam_alef, "\u{FEFB}");

    // Lam-Alef with Tashkeel transparency: Lam (\u{0644}) + Fatha (\u{064E}) + Alef (\u{0627})
    let lam_fatha_alef = shape_arabic("\u{0644}\u{064E}\u{0627}");
    assert_eq!(lam_fatha_alef, "\u{FEFB}\u{064E}");

    // Full complex shaper delegation
    let shaped_full = shape_complex_script("كتب لا");
    assert_eq!(shaped_full, "\u{FEDB}\u{FE98}\u{FE90} \u{FEFB}");
}

#[test]
fn test_devanagari_matra_reordering_and_conjuncts() {
    use super::shaping::{shape_complex_script, shape_devanagari};

    // Ka (\u{0915}) + I-matra (\u{093F}) -> I-matra + Ka (\u{093F}\u{0915})
    let ki = shape_devanagari("कि");
    assert_eq!(ki, "\u{093F}\u{0915}");

    // Ka (\u{0915}) + Virama (\u{094D}) + Ssa (\u{0937}) -> KSSA ligature (\u{0915}\u{094D}\u{0937})
    let ksha = shape_devanagari("क्ष");
    assert_eq!(ksha, "\u{0915}\u{094D}\u{0937}");

    // Nukta composition: Dda (\u{0921}) + Nukta (\u{093C}) -> Rra (\u{095C})
    let rra = shape_devanagari("\u{0921}\u{093C}");
    assert_eq!(rra, "\u{095C}");

    let shaped_full = shape_complex_script("किताब");
    assert_eq!(shaped_full, "\u{093F}\u{0915}\u{0924}\u{093E}\u{092C}");
}

#[test]
fn test_thai_vowel_normalization_and_segmentation() {
    use super::shaping::{segment_thai_syllables, shape_complex_script, shape_thai};

    // Out-of-order Tone + Above Vowel -> canonical Consonant + Above Vowel + Tone
    let raw = "\u{0E01}\u{0E48}\u{0E34}";
    let thai_norm = shape_thai(raw);
    assert_eq!(thai_norm, "\u{0E01}\u{0E34}\u{0E48}");

    let shaped_full = shape_complex_script(raw);
    assert_eq!(shaped_full, "\u{0E01}\u{0E34}\u{0E48}");

    let syllables = segment_thai_syllables("ภาษาไทย");
    assert!(!syllables.is_empty());
}

#[test]
fn test_variation_selector_and_zero_width_metrics() {
    use super::emoji::{is_emoji_char, is_variation_selector, is_zero_width_or_format};

    // Variation selector \u{FE0F} is NOT treated as standalone emoji
    assert!(!is_emoji_char('\u{FE0F}'));
    assert!(is_variation_selector('\u{FE0F}'));
    assert!(is_zero_width_or_format('\u{FE0F}'));
    assert!(is_zero_width_or_format('\u{200B}'));
    assert!(is_zero_width_or_format('\u{200D}'));

    let fm = font_manager();
    // Measuring a string with variation selectors should not double-count width
    let (w1, _) = fm.measure_text("Test", 16.0, FontWeight::Regular, FontFamily::SansSerif);
    let (w2, _) = fm.measure_text(
        "Test\u{FE0F}",
        16.0,
        FontWeight::Regular,
        FontFamily::SansSerif,
    );
    assert_eq!(w1, w2);
}

#[test]
fn test_zero_and_negative_font_size_metrics() {
    let fm = font_manager();
    let (w0, h0) = fm.measure_text(
        "Hello World",
        0.0,
        FontWeight::Regular,
        FontFamily::SansSerif,
    );
    assert_eq!(w0, 0.0);
    assert_eq!(h0, 0.0);

    let (wn, hn) = fm.measure_text(
        "Hello World",
        -10.0,
        FontWeight::Regular,
        FontFamily::SansSerif,
    );
    assert_eq!(wn, 0.0);
    assert_eq!(hn, 0.0);

    let adv = fm.measure_char_width(' ', 0.0, FontWeight::Regular, FontFamily::SansSerif);
    assert_eq!(adv, 0.0);

    let (ascent, descent, line_gap) =
        fm.font_metrics(FontFamily::SansSerif, FontWeight::Regular, 0.0);
    assert_eq!(ascent, 0.0);
    assert_eq!(descent, 0.0);
    assert_eq!(line_gap, 0.0);
}

#[test]
fn test_rustybuzz_shaping_and_kerning() {
    let fm = font_manager();
    let run = fm.shape_text(
        "AV AV",
        24.0,
        FontWeight::Regular,
        FontFamily::SansSerif,
        0.0,
    );
    assert_eq!(run.glyphs.len(), 5);
    assert!(
        run.width > 0.0,
        "Shaped run width should be positive: got {}",
        run.width
    );

    // Letter spacing should expand width
    let run_spaced = fm.shape_text(
        "AV AV",
        24.0,
        FontWeight::Regular,
        FontFamily::SansSerif,
        2.0,
    );
    assert!(
        run_spaced.width > run.width,
        "Letter spacing must increase advance width: {} vs {}",
        run_spaced.width,
        run.width
    );
}

#[test]
fn test_rustybuzz_complex_script_shaping() {
    let fm = font_manager();
    let run_arabic = fm.shape_text("باب", 18.0, FontWeight::Regular, FontFamily::SansSerif, 0.0);
    assert!(
        !run_arabic.glyphs.is_empty(),
        "Arabic shaping via rustybuzz should produce glyphs"
    );
    assert!(run_arabic.width > 0.0);
}

#[test]
fn test_rasterize_hindi_and_indic_text() {
    let fm = font_manager();
    let text = "हिन्दी";
    let mut buf = vec![0xFFFFFFu32; 200 * 50];
    fm.rasterize_text(
        &mut buf,
        200,
        50,
        10,
        10,
        text,
        Color::BLACK,
        16.0,
        FontWeight::Regular,
        FontFamily::SansSerif,
        FontStyle::Normal,
        0.0,
    );
    let non_white = buf.iter().filter(|&&p| p != 0xFFFFFF).count();
    let font = fm.select_font_for_char(FontFamily::SansSerif, FontWeight::Regular, 'ह');
    assert_ne!(
        font.lookup_glyph_index('ह'),
        0,
        "Hindi glyph must be present in fallback font"
    );
    assert!(non_white > 0, "Hindi text rasterization must draw pixels");
}
