use super::*;

/// Evaluates multi-color or extended `color-mix(...)` expressions into a [`ColorVal`].
pub fn parse_color_mix_val(raw: &str) -> Option<ColorVal> {
    let trimmed = raw.trim();
    let inner = trimmed
        .strip_prefix("color-mix(")?
        .strip_suffix(')')?
        .trim();
    let parts = split_commas_depth0(inner);
    if parts.len() < 2 {
        return None;
    }

    let (space, hue_method, color_parts) = if let Some(sp) = parts[0].trim().strip_prefix("in ") {
        let mut in_words = sp.split_whitespace();
        let space_str = in_words.next()?;
        let space = ColorSpace::parse(space_str)?;
        let hue_method = in_words.collect::<Vec<_>>().join(" ").to_ascii_lowercase();
        (space, hue_method, &parts[1..])
    } else if let Some(sp) = parts[0].trim().strip_prefix("IN ") {
        let mut in_words = sp.split_whitespace();
        let space_str = in_words.next()?;
        let space = ColorSpace::parse(space_str)?;
        let hue_method = in_words.collect::<Vec<_>>().join(" ").to_ascii_lowercase();
        (space, hue_method, &parts[1..])
    } else {
        // Absence of colorspace means OKLab.
        (ColorSpace::Oklab, String::new(), &parts[..])
    };

    fn parse_pct_expr(s: &str) -> Option<f32> {
        let t = s.trim();
        if let Some(num) = t.strip_suffix('%') {
            num.trim().parse::<f32>().ok().map(|n| n.clamp(0.0, 100.0))
        } else if t.starts_with("calc(") && t.ends_with(')') {
            let inner = t[5..t.len() - 1].trim();
            if let Some(num) = inner.strip_suffix('%') {
                num.trim().parse::<f32>().ok().map(|n| n.clamp(0.0, 100.0))
            } else {
                let mut parser = MathParser::new(inner, &[], 100.0);
                parser.parse_expr().map(|v| v.val.clamp(0.0, 100.0))
            }
        } else {
            None
        }
    }

    fn split_color_and_pct(p: &str) -> (&str, Option<f32>) {
        let p = p.trim();
        if p.is_empty() {
            return (p, None);
        }

        // Case 1: starts with calc(...)
        if p.starts_with("calc(") {
            let mut depth = 0;
            let mut close_idx = None;
            for (i, ch) in p.char_indices() {
                if ch == '(' {
                    depth += 1;
                } else if ch == ')' {
                    depth -= 1;
                    if depth == 0 {
                        close_idx = Some(i);
                        break;
                    }
                }
            }
            if let Some(idx) = close_idx {
                let pct_part = &p[..=idx];
                let rem = p[idx + 1..].trim();
                if !rem.is_empty() {
                    if let Some(pct) = parse_pct_expr(pct_part) {
                        return (rem, Some(pct));
                    }
                }
            }
        }

        // Case 2: ends with calc(...)
        if p.ends_with(')') {
            let mut depth = 0;
            let mut open_idx = None;
            for (i, ch) in p.char_indices().rev() {
                if ch == ')' {
                    depth += 1;
                } else if ch == '(' {
                    depth -= 1;
                    if depth == 0 {
                        open_idx = Some(i);
                        break;
                    }
                }
            }
            if let Some(idx) = open_idx {
                let before = p[..idx].trim_end();
                if before.ends_with("calc") {
                    let calc_start = before.len() - 4;
                    let pct_part = &p[calc_start..];
                    let color_part = p[..calc_start].trim();
                    if let Some(pct) = parse_pct_expr(pct_part) {
                        return (color_part, Some(pct));
                    }
                }
            }
        }

        // Case 3: simple whitespace split outside parens
        if let Some((first, rem)) = p.split_once(' ') {
            if let Some(pct) = parse_pct_expr(first) {
                return (rem.trim(), Some(pct));
            }
        }
        if let Some((rem, last)) = p.rsplit_once(' ') {
            if let Some(pct) = parse_pct_expr(last) {
                return (rem.trim(), Some(pct));
            }
        }

        (p, None)
    }

    // Special case for single-color color-mix(in space, <color> [pct])
    if color_parts.len() == 1 {
        let p = color_parts[0].trim();
        let (color_str, pct) = split_color_and_pct(p);
        let c = parse_color_val(color_str)?;
        let mut converted = convert_color(&c, space);
        if let Some(p) = pct {
            let mult = p / 100.0;
            if !converted.alpha.is_nan() {
                converted.alpha *= mult;
            } else {
                converted.alpha = mult;
            }
        }
        return Some(converted);
    }

    struct Entry {
        val: ColorVal,
        percent: Option<f32>,
    }

    let mut entries = Vec::new();
    for part in color_parts {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }

        let (color_str, pct) = split_color_and_pct(p);
        let val = parse_color_val(color_str)?;
        entries.push(Entry { val, percent: pct });
    }

    if entries.is_empty() {
        return None;
    }

    // Calculate normalized weights per CSS Color 5 § 2.2
    let mut total_specified = 0.0;
    let mut count_unspecified = 0;
    for e in &entries {
        if let Some(p) = e.percent {
            total_specified += p;
        } else {
            count_unspecified += 1;
        }
    }

    let mut weights = Vec::with_capacity(entries.len());
    let mut alpha_mult = 1.0;

    if total_specified > 100.0 {
        for e in &entries {
            let p = e.percent.unwrap_or(0.0);
            weights.push(p / total_specified);
        }
    } else if count_unspecified > 0 {
        let rem = 100.0 - total_specified;
        let each = rem / count_unspecified as f32;
        for e in &entries {
            let p = e.percent.unwrap_or(each);
            weights.push(p / 100.0);
        }
    } else {
        if total_specified == 0.0 {
            let mut acc = entries[0].val;
            for i in 1..entries.len() {
                acc =
                    interpolate_color_mix(space, &hue_method, &acc, 0.5, &entries[i].val, 0.5, 1.0);
            }
            if !acc.alpha.is_nan() {
                acc.alpha = 0.0;
            }
            return Some(acc);
        } else {
            alpha_mult = total_specified / 100.0;
            for e in &entries {
                let p = e.percent.unwrap_or(0.0);
                weights.push(p / total_specified);
            }
        }
    }

    if entries.len() == 2 {
        let mixed = interpolate_color_mix(
            space,
            &hue_method,
            &entries[0].val,
            weights[0],
            &entries[1].val,
            weights[1],
            alpha_mult,
        );
        return Some(mixed);
    }

    // Multi-color mixing
    let mut acc = convert_color(&entries[0].val, space);
    let mut acc_w = weights[0];
    for i in 1..entries.len() {
        let w_sum = acc_w + weights[i];
        if w_sum > 1e-6 {
            let w1 = acc_w / w_sum;
            let w2 = weights[i] / w_sum;
            acc = interpolate_color_mix(space, &hue_method, &acc, w1, &entries[i].val, w2, 1.0);
            acc_w = w_sum;
        }
    }
    if (alpha_mult - 1.0).abs() > 1e-4 && !acc.alpha.is_nan() {
        acc.alpha *= alpha_mult;
    }
    Some(acc)
}

fn format_modern_color_val(r: &ColorVal) -> String {
    if !r.has_none()
        && (r.space == ColorSpace::Hsl || r.space == ColorSpace::Hwb || r.space == ColorSpace::Srgb)
    {
        let srgb = convert_color(r, ColorSpace::Srgb);
        let r_str = format_num(srgb.c1);
        let g_str = format_num(srgb.c2);
        let b_str = format_num(srgb.c3);
        if srgb.alpha.is_nan() {
            format!("color(srgb {r_str} {g_str} {b_str} / none)")
        } else if (srgb.alpha - 1.0).abs() < 1e-4 {
            format!("color(srgb {r_str} {g_str} {b_str})")
        } else {
            format!(
                "color(srgb {r_str} {g_str} {b_str} / {})",
                format_alpha_float(srgb.alpha)
            )
        }
    } else {
        format_color_val(r)
    }
}

fn evaluate_color_mix_canonical(raw: &str) -> Option<String> {
    parse_color_mix_val(raw).map(|c| format_modern_color_val(&c))
}

/// Evaluates relative color syntax with exact CSS Color 5 canonical computed rules.
fn evaluate_relative_color(trimmed: &str) -> Option<String> {
    parse_relative_color_val(trimmed).map(|r| format_modern_color_val(&r))
}

pub fn parse_relative_color_val(trimmed: &str) -> Option<ColorVal> {
    let lower: std::borrow::Cow<'_, str> = if trimmed.bytes().any(|b| b.is_ascii_uppercase()) {
        std::borrow::Cow::Owned(trimmed.to_ascii_lowercase())
    } else {
        std::borrow::Cow::Borrowed(trimmed)
    };
    let is_rcs = lower.contains("from ");
    if !is_rcs {
        return None;
    }

    let paren_idx = trimmed.find('(')?;
    let fn_name = trimmed[..paren_idx].trim().to_ascii_lowercase();
    let inner = trimmed[paren_idx + 1..trimmed.len() - 1].trim();
    let after_from = inner.strip_prefix("from ")?.trim();

    // Extract origin color string and remaining channel tokens
    let (origin_str, channel_exprs) = if after_from.starts_with("hsl(")
        || after_from.starts_with("hsla(")
        || after_from.starts_with("hwb(")
        || after_from.starts_with("lab(")
        || after_from.starts_with("lch(")
        || after_from.starts_with("oklab(")
        || after_from.starts_with("oklch(")
        || after_from.starts_with("rgb(")
        || after_from.starts_with("rgba(")
        || after_from.starts_with("color(")
        || after_from.starts_with("color-mix(")
    {
        let mut depth = 0;
        let mut end = 0;
        for (i, ch) in after_from.char_indices() {
            if ch == '(' {
                depth += 1;
            } else if ch == ')' {
                depth -= 1;
                if depth == 0 {
                    end = i;
                    break;
                }
            }
        }
        if end > 0 {
            (&after_from[..=end], after_from[end + 1..].trim())
        } else {
            return None;
        }
    } else {
        after_from.split_once(' ')?
    };

    // Determine target space
    let (target_space, rest_channels) = if fn_name == "color" {
        let (sp_str, rest) = channel_exprs.split_once(' ')?;
        let sp = ColorSpace::parse(sp_str)?;
        (sp, rest.trim())
    } else {
        let sp = match fn_name.as_str() {
            "rgb" | "rgba" => ColorSpace::Srgb,
            "hsl" | "hsla" => ColorSpace::Hsl,
            "hwb" => ColorSpace::Hwb,
            "lab" => ColorSpace::Lab,
            "lch" => ColorSpace::Lch,
            "oklab" => ColorSpace::Oklab,
            "oklch" => ColorSpace::Oklch,
            _ => return None,
        };
        (sp, channel_exprs)
    };

    let orig_color_val = parse_color_val(origin_str)?;
    let orig_in_space = convert_color(&orig_color_val, target_space);

    fn split_slash_paren_aware(s: &str) -> (&str, Option<&str>) {
        let mut depth = 0;
        for (i, c) in s.char_indices() {
            match c {
                '(' => depth += 1,
                ')' => {
                    if depth > 0 {
                        depth -= 1
                    }
                }
                '/' if depth == 0 => {
                    return (s[..i].trim(), Some(s[i + 1..].trim()));
                }
                _ => {}
            }
        }
        (s.trim(), None)
    }

    fn split_paren_aware(s: &str) -> Vec<&str> {
        let mut result = Vec::new();
        let mut depth = 0;
        let mut start = None;
        for (i, c) in s.char_indices() {
            match c {
                '(' => depth += 1,
                ')' => {
                    if depth > 0 {
                        depth -= 1
                    }
                }
                _ if depth == 0 && c.is_whitespace() => {
                    if let Some(st) = start {
                        result.push(&s[st..i]);
                        start = None;
                    }
                    continue;
                }
                _ => {}
            }
            if start.is_none() && !c.is_whitespace() {
                start = Some(i);
            }
        }
        if let Some(st) = start {
            result.push(&s[st..]);
        }
        result
    }

    let (channels_part, alpha_part) = split_slash_paren_aware(rest_channels);
    let parts = split_paren_aware(channels_part);
    if parts.len() < 3 {
        return None;
    }

    let vars: Vec<(&'static str, f32)> = match target_space {
        ColorSpace::Srgb | ColorSpace::SrgbLinear => {
            if fn_name == "rgb" || fn_name == "rgba" {
                vec![
                    (
                        "r",
                        if orig_in_space.c1.is_nan() {
                            f32::NAN
                        } else {
                            orig_in_space.c1 * 255.0
                        },
                    ),
                    (
                        "g",
                        if orig_in_space.c2.is_nan() {
                            f32::NAN
                        } else {
                            orig_in_space.c2 * 255.0
                        },
                    ),
                    (
                        "b",
                        if orig_in_space.c3.is_nan() {
                            f32::NAN
                        } else {
                            orig_in_space.c3 * 255.0
                        },
                    ),
                    ("alpha", orig_in_space.alpha),
                ]
            } else {
                vec![
                    ("r", orig_in_space.c1),
                    ("g", orig_in_space.c2),
                    ("b", orig_in_space.c3),
                    ("alpha", orig_in_space.alpha),
                ]
            }
        }
        ColorSpace::DisplayP3
        | ColorSpace::DisplayP3Linear
        | ColorSpace::A98Rgb
        | ColorSpace::ProphotoRgb
        | ColorSpace::Rec2020 => {
            vec![
                ("r", orig_in_space.c1),
                ("g", orig_in_space.c2),
                ("b", orig_in_space.c3),
                ("alpha", orig_in_space.alpha),
            ]
        }
        ColorSpace::Hsl => {
            vec![
                ("h", orig_in_space.c1),
                ("s", orig_in_space.c2),
                ("l", orig_in_space.c3),
                ("alpha", orig_in_space.alpha),
            ]
        }
        ColorSpace::Hwb => {
            vec![
                ("h", orig_in_space.c1),
                ("w", orig_in_space.c2),
                ("b", orig_in_space.c3),
                ("alpha", orig_in_space.alpha),
            ]
        }
        ColorSpace::Lab | ColorSpace::Oklab => {
            vec![
                ("l", orig_in_space.c1),
                ("a", orig_in_space.c2),
                ("b", orig_in_space.c3),
                ("alpha", orig_in_space.alpha),
            ]
        }
        ColorSpace::Lch | ColorSpace::Oklch => {
            vec![
                ("l", orig_in_space.c1),
                ("c", orig_in_space.c2),
                ("h", orig_in_space.c3),
                ("alpha", orig_in_space.alpha),
            ]
        }
        ColorSpace::XyzD65 | ColorSpace::XyzD50 => {
            vec![
                ("x", orig_in_space.c1),
                ("y", orig_in_space.c2),
                ("z", orig_in_space.c3),
                ("alpha", orig_in_space.alpha),
            ]
        }
    };

    let eval_channel = |expr: &str, ch_idx: usize| -> Option<f32> {
        let t = expr.trim();
        if t.eq_ignore_ascii_case("none") {
            return Some(f32::NAN);
        }
        let pct_scale = match target_space {
            ColorSpace::Lab => match ch_idx {
                0 => 100.0,
                1 | 2 => 125.0,
                _ => 1.0,
            },
            ColorSpace::Oklab => match ch_idx {
                0 => 1.0,
                1 | 2 => 0.4,
                _ => 1.0,
            },
            ColorSpace::Lch => match ch_idx {
                0 => 100.0,
                1 => 150.0,
                2 => 360.0,
                _ => 1.0,
            },
            ColorSpace::Oklch => match ch_idx {
                0 => 1.0,
                1 => 0.4,
                2 => 360.0,
                _ => 1.0,
            },
            ColorSpace::Hsl | ColorSpace::Hwb => match ch_idx {
                0 => 360.0,
                1 | 2 => 100.0,
                _ => 1.0,
            },
            ColorSpace::Srgb if fn_name == "rgb" || fn_name == "rgba" => 255.0,
            _ => 1.0,
        };
        let mut parser = MathParser::new(t, &vars, pct_scale);
        let res = parser.parse_expr()?;
        if fn_name == "rgb" || fn_name == "rgba" {
            Some(res.val / 255.0)
        } else {
            Some(res.val)
        }
    };

    let c1 = eval_channel(parts[0], 0)?;
    let c2 = eval_channel(parts[1], 1)?;
    let c3 = eval_channel(parts[2], 2)?;

    let alpha = if let Some(a_str) = alpha_part {
        let t = a_str.trim();
        if t.eq_ignore_ascii_case("none") {
            f32::NAN
        } else {
            let mut parser = MathParser::new(t, &vars, 1.0);
            parser.parse_expr()?.val
        }
    } else {
        orig_in_space.alpha
    };

    let result = ColorVal::new(target_space, c1, c2, c3, alpha);
    Some(result)
}

/// Canonical CSS Color Module 4 & 5 parser powered by `lightningcss` with exact computed value preservation.
pub fn parse_color_lightning(s: &str) -> Option<Color> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }

    // Fast path: Zero-allocation lookup for CSS Color Level 4 named colors and transparent
    if let Some(named) = Color::from_named(trimmed) {
        return Some(named);
    }

    // CSS Color 4 system colors resolve against the used color scheme.
    if let Some(system) = crate::values::color::system::resolve_system_color_light(trimmed) {
        return Some(system);
    }

    let lower: std::borrow::Cow<'_, str> = if trimmed.bytes().any(|b| b.is_ascii_uppercase()) {
        std::borrow::Cow::Owned(trimmed.to_ascii_lowercase())
    } else {
        std::borrow::Cow::Borrowed(trimmed)
    };

    // CSS Color 5 dynamic colors that `lightningcss` does not evaluate yet.
    if let Some(inner) = strip_color_fn(trimmed, "light-dark") {
        return crate::values::color::canonical::resolve_light_dark(inner);
    }
    if let Some(inner) = strip_color_fn(trimmed, "contrast-color") {
        return crate::values::color::canonical::resolve_contrast_color(inner);
    }
    if let Some(inner) = strip_color_fn(trimmed, "alpha") {
        return crate::values::color::canonical::resolve_alpha(inner);
    }

    // Bare identifiers that are not named/system colors are not colors. Without
    // this guard `lightningcss` degrades unknown keywords to transparent, which
    // made `color: auto` look like a valid (invisible) color.
    if !lower.contains('(') && !lower.starts_with('#') {
        return None;
    }

    let is_rcs = lower.contains("from ");

    // Check relative color syntax
    if is_rcs {
        if let Some(canonical) = evaluate_relative_color(trimmed) {
            return Some(wide_color_with_canonical(&canonical));
        }
    }

    // For color-mix, evaluate via canonical evaluator.
    let is_color_mix = lower.starts_with("color-mix(");
    if is_color_mix {
        if let Some(canonical) = evaluate_color_mix_canonical(trimmed) {
            return Some(wide_color_with_canonical(&canonical));
        }
    }

    // Directly preserve colors with "none" or custom spaces like display-p3-linear without lightningcss degradation
    if lower.contains("none") || lower.contains("display-p3-linear") {
        if let Some(val) = parse_color_val(trimmed) {
            let canonical = format_color_val(&val);
            let id = intern_color_string(&canonical);
            return Some(srgb_color_from_val(&val).with_wide(true).with_custom_id(id));
        }
    }

    // Check if lightningcss parses this color directly
    let parsed_color = CssColor::parse_string(trimmed).ok();

    let color = match parsed_color {
        Some(c) => c,
        None => {
            if let Some(val) = parse_color_val(trimmed) {
                let mut canonical = format_color_val(&val);
                if !lower.contains("none") {
                    canonical = canonical.replace("none", "0");
                }
                let id = intern_color_string(&canonical);
                let srgb = convert_color(&val, ColorSpace::Srgb);
                let a = if srgb.alpha.is_nan() { 1.0 } else { srgb.alpha };
                return Some(
                    Color::rgba(
                        (srgb.c1.clamp(0.0, 1.0) * 255.0).round() as u8,
                        (srgb.c2.clamp(0.0, 1.0) * 255.0).round() as u8,
                        (srgb.c3.clamp(0.0, 1.0) * 255.0).round() as u8,
                        (a.clamp(0.0, 1.0) * 255.0).round() as u8,
                    )
                    .with_wide(true)
                    .with_custom_id(id),
                );
            }
            return None;
        }
    };
    let mut canonical = serialize_computed_css_color(&color, trimmed);
    // `calc(NaN)` produces a NaN channel but is *not* an explicit `none`; CSS
    // resolves it to zero (`none` itself is preserved by the serializer).
    if !lower.contains("none") {
        canonical = canonical.replace("none", "0");
    }

    let is_rcs = lower.contains("from ");
    if is_rcs && !trimmed.contains('/') {
        if let Some(after_from) = lower.split("from ").nth(1) {
            let origin_word = if after_from.starts_with('(') || after_from.contains('(') {
                let mut d = 0;
                let mut end = 0;
                for (i, ch) in after_from.char_indices() {
                    if ch == '(' {
                        d += 1;
                    } else if ch == ')' {
                        d -= 1;
                        if d == 0 {
                            end = i;
                            break;
                        }
                    }
                }
                if end > 0 {
                    &after_from[..=end]
                } else {
                    after_from.split_whitespace().next().unwrap_or("")
                }
            } else {
                after_from.split_whitespace().next().unwrap_or("")
            };
            if let Ok(orig_col) = CssColor::parse_string(origin_word) {
                if let Ok(orig_rgba) = RGBA::try_from(&orig_col) {
                    let orig_a = orig_rgba.alpha as f32 / 255.0;
                    if (orig_a - 1.0).abs() > 1e-4 && !canonical.contains(" / ") {
                        let base = canonical.trim_end_matches(')');
                        canonical = format!("{base} / {})", format_num(orig_a));
                    }
                }
            }
        }
    }

    let is_wide = is_color_mix || is_rcs || lower.starts_with("color(");

    let needs_custom = is_wide
        || canonical.contains("none")
        || canonical.starts_with("rgba(")
        || canonical.contains('/')
        || lower.starts_with("lab(")
        || lower.starts_with("lch(")
        || lower.starts_with("oklab(")
        || lower.starts_with("oklch(");

    let id = if needs_custom {
        intern_color_string(&canonical)
    } else {
        0
    };

    // Compute sRGB fallback for rendering
    let fallback = fallback_color(&color, trimmed);

    Some(fallback.with_wide(is_wide).with_custom_id(id))
}

/// Returns the inner text when `s` is `<name>(...)` (case-insensitive).
fn strip_color_fn<'a>(s: &'a str, name: &str) -> Option<&'a str> {
    let s = s.trim();
    let open = s.find('(')?;
    if !s.ends_with(')') || !s[..open].trim().eq_ignore_ascii_case(name) {
        return None;
    }
    Some(&s[open + 1..s.len() - 1])
}

fn srgb_color_from_val(val: &ColorVal) -> Color {
    let srgb = convert_color(val, ColorSpace::Srgb);
    let a = if srgb.alpha.is_nan() { 1.0 } else { srgb.alpha };
    let ch = |v: f32| {
        if v.is_nan() {
            0
        } else {
            (v.clamp(0.0, 1.0) * 255.0).round() as u8
        }
    };
    Color::rgba(
        ch(srgb.c1),
        ch(srgb.c2),
        ch(srgb.c3),
        (a.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

/// Builds a renderable sRGB color for a canonical Color 4/5 string.
fn wide_color_with_canonical(canonical: &str) -> Color {
    let id = intern_color_string(canonical);
    let base = if let Ok(c) = CssColor::parse_string(canonical) {
        fallback_color(&c, canonical)
    } else if let Some(val) = parse_color_val(canonical) {
        srgb_color_from_val(&val)
    } else {
        Color::TRANSPARENT
    };
    base.with_wide(true).with_custom_id(id)
}

/// Resolves a parsed `CssColor` to an sRGB render fallback. Wide-gamut colors
/// are converted through the CSS Color 4 pipeline instead of collapsing to
/// transparent, so `lab()`, `oklch()` and `color(display-p3 ...)` actually paint.
fn fallback_color(color: &CssColor, raw: &str) -> Color {
    if let Ok(rgba) = RGBA::try_from(color) {
        return Color::rgba(rgba.red, rgba.green, rgba.blue, rgba.alpha);
    }
    if let Some(val) = parse_color_val(raw) {
        return srgb_color_from_val(&val);
    }
    match color {
        CssColor::Float(f) => match &**f {
            FloatColor::HSL(hsl) => {
                let srgb: SRGB = (*hsl).into();
                let rgba: RGBA = srgb.into();
                Color::rgba(rgba.red, rgba.green, rgba.blue, rgba.alpha)
            }
            FloatColor::HWB(hwb) => {
                let srgb: SRGB = (*hwb).into();
                let rgba: RGBA = srgb.into();
                Color::rgba(rgba.red, rgba.green, rgba.blue, rgba.alpha)
            }
            FloatColor::RGB(rgb) => {
                let rgba: RGBA = (*rgb).into();
                Color::rgba(rgba.red, rgba.green, rgba.blue, rgba.alpha)
            }
        },
        _ => Color::TRANSPARENT,
    }
}

/// Parses any valid CSS color string into a [`Color`].
#[inline]
pub fn parse_color(s: &str) -> Option<Color> {
    parse_color_lightning(s)
}
