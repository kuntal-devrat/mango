use super::*;

// ---------------------------------------------------------------------------
// Color Value Formatting & Interpolation
// ---------------------------------------------------------------------------

use crate::values::color::parse::{self, format_alpha_float, format_num, format_percent};

/// Formats a [`ColorVal`] into its exact CSS Color 4 & 5 computed value string.
pub fn format_color_val(color: &ColorVal) -> String {
    let alpha_str = if color.alpha.is_nan() {
        " / none".to_string()
    } else if (color.alpha - 1.0).abs() < 1e-4 {
        "".to_string()
    } else {
        format!(" / {}", format_num(color.alpha))
    };

    match color.space {
        ColorSpace::Lab => {
            let l_str = if color.c1.is_nan() {
                "none".to_string()
            } else {
                format_num(color.c1.clamp(0.0, 100.0))
            };
            let a_str = if color.c2.is_nan() {
                "none".to_string()
            } else {
                format_num(color.c2)
            };
            let b_str = if color.c3.is_nan() {
                "none".to_string()
            } else {
                format_num(color.c3)
            };
            format!("lab({l_str} {a_str} {b_str}{alpha_str})")
        }
        ColorSpace::Lch => {
            let l_str = if color.c1.is_nan() {
                "none".to_string()
            } else {
                format_num(color.c1.clamp(0.0, 100.0))
            };
            let c_str = if color.c2.is_nan() {
                "none".to_string()
            } else {
                format_num(color.c2.max(0.0))
            };
            let h_str = if color.c3.is_nan() {
                "none".to_string()
            } else {
                format_num((color.c3 % 360.0 + 360.0) % 360.0)
            };
            format!("lch({l_str} {c_str} {h_str}{alpha_str})")
        }
        ColorSpace::Oklab => {
            let l_str = if color.c1.is_nan() {
                "none".to_string()
            } else {
                format_num(color.c1.clamp(0.0, 1.0))
            };
            let a_str = if color.c2.is_nan() {
                "none".to_string()
            } else {
                format_num(color.c2)
            };
            let b_str = if color.c3.is_nan() {
                "none".to_string()
            } else {
                format_num(color.c3)
            };
            format!("oklab({l_str} {a_str} {b_str}{alpha_str})")
        }
        ColorSpace::Oklch => {
            let l_str = if color.c1.is_nan() {
                "none".to_string()
            } else {
                format_num(color.c1.clamp(0.0, 1.0))
            };
            let c_str = if color.c2.is_nan() {
                "none".to_string()
            } else {
                format_num(color.c2.max(0.0))
            };
            let h_str = if color.c3.is_nan() {
                "none".to_string()
            } else {
                format_num((color.c3 % 360.0 + 360.0) % 360.0)
            };
            format!("oklch({l_str} {c_str} {h_str}{alpha_str})")
        }
        ColorSpace::Hsl => {
            if color.has_none() {
                let h_str = if color.c1.is_nan() {
                    "none".to_string()
                } else {
                    format_num((color.c1 % 360.0 + 360.0) % 360.0)
                };
                let s_str = if color.c2.is_nan() {
                    "none".to_string()
                } else {
                    format_percent(color.c2)
                };
                let l_str = if color.c3.is_nan() {
                    "none".to_string()
                } else {
                    format_percent(color.c3)
                };
                format!("hsl({h_str} {s_str} {l_str}{alpha_str})")
            } else {
                let (r, g, b) = hsl_to_srgb(color.c1 as f64, color.c2 as f64, color.c3 as f64);
                let r_u8 = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
                let g_u8 = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
                let b_u8 = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
                if (color.alpha - 1.0).abs() < 1e-4 {
                    format!("rgb({r_u8}, {g_u8}, {b_u8})")
                } else {
                    format!(
                        "rgba({r_u8}, {g_u8}, {b_u8}, {})",
                        format_alpha_float(color.alpha)
                    )
                }
            }
        }
        ColorSpace::Hwb => {
            if color.has_none() {
                let h_str = if color.c1.is_nan() {
                    "none".to_string()
                } else {
                    format_num((color.c1 % 360.0 + 360.0) % 360.0)
                };
                let w_str = if color.c2.is_nan() {
                    "none".to_string()
                } else {
                    format_percent(color.c2)
                };
                let b_str = if color.c3.is_nan() {
                    "none".to_string()
                } else {
                    format_percent(color.c3)
                };
                format!("hwb({h_str} {w_str} {b_str}{alpha_str})")
            } else {
                let (r, g, b) = hwb_to_srgb(color.c1 as f64, color.c2 as f64, color.c3 as f64);
                let r_u8 = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
                let g_u8 = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
                let b_u8 = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
                if (color.alpha - 1.0).abs() < 1e-4 {
                    format!("rgb({r_u8}, {g_u8}, {b_u8})")
                } else {
                    format!(
                        "rgba({r_u8}, {g_u8}, {b_u8}, {})",
                        format_alpha_float(color.alpha)
                    )
                }
            }
        }
        ColorSpace::Srgb => {
            let r_str = if color.c1.is_nan() {
                "none".to_string()
            } else {
                format_num(color.c1)
            };
            let g_str = if color.c2.is_nan() {
                "none".to_string()
            } else {
                format_num(color.c2)
            };
            let b_str = if color.c3.is_nan() {
                "none".to_string()
            } else {
                format_num(color.c3)
            };
            format!("color(srgb {r_str} {g_str} {b_str}{alpha_str})")
        }
        _ => {
            let space_name = color.space.name();
            let c1_str = if color.c1.is_nan() {
                "none".to_string()
            } else {
                format_num(color.c1)
            };
            let c2_str = if color.c2.is_nan() {
                "none".to_string()
            } else {
                format_num(color.c2)
            };
            let c3_str = if color.c3.is_nan() {
                "none".to_string()
            } else {
                format_num(color.c3)
            };
            format!("color({space_name} {c1_str} {c2_str} {c3_str}{alpha_str})")
        }
    }
}

pub fn interpolate_angle(h1: f32, h2: f32, w2: f32, method: &str) -> f32 {
    if h1.is_nan() || h2.is_nan() {
        return f32::NAN;
    }
    let mut diff = h2 - h1;
    if method.contains("longer") {
        if diff.abs() < 1e-4 {
            diff = 360.0;
        } else if diff > 0.0 && diff < 180.0 {
            diff -= 360.0;
        } else if diff < 0.0 && diff > -180.0 {
            diff += 360.0;
        }
    } else if method.contains("increasing") {
        if diff < 0.0 {
            diff += 360.0;
        }
    } else if method.contains("decreasing") {
        if diff > 0.0 {
            diff -= 360.0;
        }
    } else {
        // shorter arc (default)
        if diff > 180.0 {
            diff -= 360.0;
        } else if diff < -180.0 {
            diff += 360.0;
        }
    }
    let res = (h1 + diff * w2) % 360.0;
    if res < 0.0 { res + 360.0 } else { res }
}

/// Interpolates two colors in `space` according to CSS Color 4 & 5 § 12.
pub fn interpolate_color_mix(
    space: ColorSpace,
    hue_method: &str,
    c1: &ColorVal,
    w1: f32,
    c2: &ColorVal,
    w2: f32,
    alpha_mult: f32,
) -> ColorVal {
    let mut v1 = convert_color(c1, space);
    let mut v2 = convert_color(c2, space);

    // Missing channel carry-over per CSS Color 4 § 12.2
    if v1.c1.is_nan() && !v2.c1.is_nan() {
        v1.c1 = v2.c1;
    } else if v2.c1.is_nan() && !v1.c1.is_nan() {
        v2.c1 = v1.c1;
    }

    if v1.c2.is_nan() && !v2.c2.is_nan() {
        v1.c2 = v2.c2;
    } else if v2.c2.is_nan() && !v1.c2.is_nan() {
        v2.c2 = v1.c2;
    }

    if v1.c3.is_nan() && !v2.c3.is_nan() {
        v1.c3 = v2.c3;
    } else if v2.c3.is_nan() && !v1.c3.is_nan() {
        v2.c3 = v1.c3;
    }

    if v1.alpha.is_nan() && !v2.alpha.is_nan() {
        v1.alpha = v2.alpha;
    } else if v2.alpha.is_nan() && !v1.alpha.is_nan() {
        v2.alpha = v1.alpha;
    }

    // Alpha interpolation
    let a1 = if v1.alpha.is_nan() { 1.0 } else { v1.alpha };
    let a2 = if v2.alpha.is_nan() { 1.0 } else { v2.alpha };
    let alpha_mix = a1 * w1 + a2 * w2;
    let out_alpha = if v1.alpha.is_nan() && v2.alpha.is_nan() {
        f32::NAN
    } else {
        alpha_mix * alpha_mult
    };

    if alpha_mix <= 1e-6 {
        let (c1, c2, c3) = match space {
            ColorSpace::Hsl | ColorSpace::Hwb => {
                (interpolate_angle(v1.c1, v2.c1, w2, hue_method), 0.0, 0.0)
            }
            ColorSpace::Lch | ColorSpace::Oklch => {
                (0.0, 0.0, interpolate_angle(v1.c3, v2.c3, w2, hue_method))
            }
            _ => (0.0, 0.0, 0.0),
        };
        return ColorVal::new(space, c1, c2, c3, out_alpha);
    }

    let (eff_w1, eff_w2) = ((a1 * w1) / alpha_mix, (a2 * w2) / alpha_mix);

    let (out_c1, out_c2, out_c3) = match space {
        ColorSpace::Hsl | ColorSpace::Hwb => {
            // c1 is hue (angle channel: NOT alpha-weighted, uses w2 directly)
            let out_h = interpolate_angle(v1.c1, v2.c1, w2, hue_method);
            let out_2 = if v1.c2.is_nan() && v2.c2.is_nan() {
                f32::NAN
            } else {
                v1.c2 * eff_w1 + v2.c2 * eff_w2
            };
            let out_3 = if v1.c3.is_nan() && v2.c3.is_nan() {
                f32::NAN
            } else {
                v1.c3 * eff_w1 + v2.c3 * eff_w2
            };
            (out_h, out_2, out_3)
        }
        ColorSpace::Lch | ColorSpace::Oklch => {
            // c3 is hue (angle channel: NOT alpha-weighted, uses w2 directly)
            let out_1 = if v1.c1.is_nan() && v2.c1.is_nan() {
                f32::NAN
            } else {
                v1.c1 * eff_w1 + v2.c1 * eff_w2
            };
            let out_2 = if v1.c2.is_nan() && v2.c2.is_nan() {
                f32::NAN
            } else {
                v1.c2 * eff_w1 + v2.c2 * eff_w2
            };
            let out_h = interpolate_angle(v1.c3, v2.c3, w2, hue_method);
            (out_1, out_2, out_h)
        }
        _ => {
            let out_1 = if v1.c1.is_nan() && v2.c1.is_nan() {
                f32::NAN
            } else {
                v1.c1 * eff_w1 + v2.c1 * eff_w2
            };
            let out_2 = if v1.c2.is_nan() && v2.c2.is_nan() {
                f32::NAN
            } else {
                v1.c2 * eff_w1 + v2.c2 * eff_w2
            };
            let out_3 = if v1.c3.is_nan() && v2.c3.is_nan() {
                f32::NAN
            } else {
                v1.c3 * eff_w1 + v2.c3 * eff_w2
            };
            (out_1, out_2, out_3)
        }
    };

    ColorVal::new(space, out_c1, out_c2, out_c3, out_alpha)
}

// ---------------------------------------------------------------------------
// Color Value Parsing
// ---------------------------------------------------------------------------

fn split_slash_depth0(s: &str) -> (&str, Option<&str>) {
    let mut depth = 0;
    for (i, ch) in s.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            '/' if depth == 0 => {
                return (s[..i].trim(), Some(s[i + 1..].trim()));
            }
            _ => {}
        }
    }
    (s.trim(), None)
}

fn split_whitespace_depth0(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0;
    let mut start = None;
    for (i, ch) in s.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            c if c.is_whitespace() && depth == 0 => {
                if let Some(st) = start {
                    parts.push(&s[st..i]);
                    start = None;
                }
            }
            _ => {
                if start.is_none() {
                    start = Some(i);
                }
            }
        }
    }
    if let Some(st) = start {
        parts.push(&s[st..]);
    }
    parts
}

fn parse_angle_or_none(s: &str) -> Option<f32> {
    let t = s.trim();
    if t.eq_ignore_ascii_case("none") {
        return Some(f32::NAN);
    }
    if t.starts_with("calc(") || t.starts_with("calc ") || t.starts_with('(') {
        let mut p = parse::MathParser::new(t, &[], 360.0);
        return p.parse_expr().map(|v| v.val);
    }
    if let Some(deg) = t.strip_suffix("deg") {
        deg.trim().parse::<f32>().ok()
    } else if let Some(rad) = t.strip_suffix("rad") {
        rad.trim().parse::<f32>().map(|r| r.to_degrees()).ok()
    } else if let Some(grad) = t.strip_suffix("grad") {
        grad.trim().parse::<f32>().map(|g| g * 0.9).ok()
    } else if let Some(turn) = t.strip_suffix("turn") {
        turn.trim().parse::<f32>().map(|t| t * 360.0).ok()
    } else {
        t.parse::<f32>().ok()
    }
}

fn parse_num_or_pct_or_none(s: &str, is_pct_channel: bool) -> Option<f32> {
    let t = s.trim();
    if t.eq_ignore_ascii_case("none") {
        return Some(f32::NAN);
    }
    if t.starts_with("calc(") || t.starts_with("calc ") || t.starts_with('(') {
        let scale = if is_pct_channel { 100.0 } else { 1.0 };
        let mut p = parse::MathParser::new(t, &[], scale);
        return p.parse_expr().map(|v| v.val);
    }
    if let Some(pct) = t.strip_suffix('%') {
        let n = pct.trim().parse::<f32>().ok()?;
        if is_pct_channel {
            Some(n)
        } else {
            Some(n / 100.0)
        }
    } else {
        t.parse::<f32>().ok()
    }
}

fn parse_scaled_channel(s: &str, pct_scale: f32) -> Option<f32> {
    let t = s.trim();
    if t.eq_ignore_ascii_case("none") {
        return Some(f32::NAN);
    }
    if t.starts_with("calc(") || t.starts_with("calc ") || t.starts_with('(') {
        let mut p = parse::MathParser::new(t, &[], pct_scale);
        return p.parse_expr().map(|v| v.val);
    }
    if let Some(pct) = t.strip_suffix('%') {
        let n = pct.trim().parse::<f32>().ok()?;
        Some((n / 100.0) * pct_scale)
    } else {
        t.parse::<f32>().ok()
    }
}

fn parse_alpha_or_none(s: &str) -> Option<f32> {
    let t = s.trim();
    if t.eq_ignore_ascii_case("none") {
        return Some(f32::NAN);
    }
    if t.starts_with("calc(") || t.starts_with("calc ") || t.starts_with('(') {
        let mut p = parse::MathParser::new(t, &[], 1.0);
        return p.parse_expr().map(|v| v.val.clamp(0.0, 1.0));
    }
    if let Some(pct) = t.strip_suffix('%') {
        pct.trim()
            .parse::<f32>()
            .map(|n| (n / 100.0).clamp(0.0, 1.0))
            .ok()
    } else {
        t.parse::<f32>().map(|n| n.clamp(0.0, 1.0)).ok()
    }
}

/// Parses any color expression (including explicit "none" components) into a [`ColorVal`].
pub fn parse_color_val(s: &str) -> Option<ColorVal> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }

    if trimmed.starts_with("color-mix(") && trimmed.ends_with(')') {
        if let Some(val) = parse::parse_color_mix_val(trimmed) {
            return Some(val);
        }
    }

    // Check functional notation with parentheses
    if let Some(paren_idx) = trimmed.find('(') {
        if trimmed.ends_with(')') {
            let inner = trimmed[paren_idx + 1..trimmed.len() - 1].trim();
            if inner.starts_with("from ") {
                if let Some(val) = parse::parse_relative_color_val(trimmed) {
                    return Some(val);
                }
            }
            let fn_name = trimmed[..paren_idx].trim().to_ascii_lowercase();
            let inner = &trimmed[paren_idx + 1..trimmed.len() - 1].trim();

            let (channels_part, alpha_part) = split_slash_depth0(inner);

            let parts: Vec<String> = if channels_part.contains(',') {
                parse::split_commas_depth0(channels_part)
            } else {
                split_whitespace_depth0(channels_part)
                    .into_iter()
                    .map(String::from)
                    .collect()
            };

            let parse_alpha = |def: f32| -> f32 {
                if let Some(a_str) = alpha_part {
                    parse_alpha_or_none(a_str).unwrap_or(def)
                } else if parts.len() >= 4 {
                    parse_alpha_or_none(&parts[3]).unwrap_or(def)
                } else {
                    def
                }
            };

            match fn_name.as_str() {
                "rgb" | "rgba" => {
                    if parts.len() >= 3 {
                        let r = parse_num_or_pct_or_none(&parts[0], false)?;
                        let g = parse_num_or_pct_or_none(&parts[1], false)?;
                        let b = parse_num_or_pct_or_none(&parts[2], false)?;
                        let r_norm = if r > 1.0 { r / 255.0 } else { r };
                        let g_norm = if g > 1.0 { g / 255.0 } else { g };
                        let b_norm = if b > 1.0 { b / 255.0 } else { b };
                        return Some(ColorVal::new(
                            ColorSpace::Srgb,
                            r_norm,
                            g_norm,
                            b_norm,
                            parse_alpha(1.0),
                        ));
                    }
                }
                "hsl" | "hsla" => {
                    if parts.len() >= 3 {
                        let h = parse_angle_or_none(&parts[0])?;
                        let s = parse_num_or_pct_or_none(&parts[1], true)?;
                        let l = parse_num_or_pct_or_none(&parts[2], true)?;
                        return Some(ColorVal::new(ColorSpace::Hsl, h, s, l, parse_alpha(1.0)));
                    }
                }
                "hwb" => {
                    if parts.len() >= 3 {
                        let h = parse_angle_or_none(&parts[0])?;
                        let w = parse_num_or_pct_or_none(&parts[1], true)?;
                        let b = parse_num_or_pct_or_none(&parts[2], true)?;
                        return Some(ColorVal::new(ColorSpace::Hwb, h, w, b, parse_alpha(1.0)));
                    }
                }
                "lab" => {
                    if parts.len() >= 3 {
                        let l = parse_scaled_channel(&parts[0], 100.0)?;
                        let a = parse_scaled_channel(&parts[1], 125.0)?;
                        let b = parse_scaled_channel(&parts[2], 125.0)?;
                        return Some(ColorVal::new(ColorSpace::Lab, l, a, b, parse_alpha(1.0)));
                    }
                }
                "lch" => {
                    if parts.len() >= 3 {
                        let l = parse_scaled_channel(&parts[0], 100.0)?;
                        let c = parse_scaled_channel(&parts[1], 150.0)?;
                        let h = parse_angle_or_none(&parts[2])?;
                        return Some(ColorVal::new(ColorSpace::Lch, l, c, h, parse_alpha(1.0)));
                    }
                }
                "oklab" => {
                    if parts.len() >= 3 {
                        let l = parse_scaled_channel(&parts[0], 1.0)?;
                        let a = parse_scaled_channel(&parts[1], 0.4)?;
                        let b = parse_scaled_channel(&parts[2], 0.4)?;
                        return Some(ColorVal::new(ColorSpace::Oklab, l, a, b, parse_alpha(1.0)));
                    }
                }
                "oklch" => {
                    if parts.len() >= 3 {
                        let l = parse_scaled_channel(&parts[0], 1.0)?;
                        let c = parse_scaled_channel(&parts[1], 0.4)?;
                        let h = parse_angle_or_none(&parts[2])?;
                        return Some(ColorVal::new(ColorSpace::Oklch, l, c, h, parse_alpha(1.0)));
                    }
                }
                "color" if parts.len() >= 4 => {
                    let space = ColorSpace::parse(&parts[0])?;
                    let c1 = parse_scaled_channel(&parts[1], 1.0)?;
                    let c2 = parse_scaled_channel(&parts[2], 1.0)?;
                    let c3 = parse_scaled_channel(&parts[3], 1.0)?;
                    let a = if let Some(a_str) = alpha_part {
                        parse_alpha_or_none(a_str).unwrap_or(1.0)
                    } else if parts.len() >= 5 {
                        parse_alpha_or_none(&parts[4]).unwrap_or(1.0)
                    } else {
                        1.0
                    };
                    return Some(ColorVal::new(space, c1, c2, c3, a));
                }
                _ => {}
            }
        }
    }

    // Fallback: parse via lightningcss (for named colors, hex, etc.)
    use lightningcss::traits::Parse;
    use lightningcss::values::color::{CssColor, FloatColor, LABColor, PredefinedColor};

    let parsed = CssColor::parse_string(trimmed).ok()?;
    match parsed {
        CssColor::RGBA(rgba) => Some(ColorVal::new(
            ColorSpace::Srgb,
            rgba.red as f32 / 255.0,
            rgba.green as f32 / 255.0,
            rgba.blue as f32 / 255.0,
            rgba.alpha as f32 / 255.0,
        )),
        CssColor::Float(f) => match *f {
            FloatColor::RGB(rgb) => {
                let r = if rgb.r > 1.0 { rgb.r / 255.0 } else { rgb.r };
                let g = if rgb.g > 1.0 { rgb.g / 255.0 } else { rgb.g };
                let b = if rgb.b > 1.0 { rgb.b / 255.0 } else { rgb.b };
                Some(ColorVal::new(ColorSpace::Srgb, r, g, b, rgb.alpha))
            }
            FloatColor::HSL(hsl) => Some(ColorVal::new(
                ColorSpace::Hsl,
                hsl.h,
                hsl.s,
                hsl.l,
                hsl.alpha,
            )),
            FloatColor::HWB(hwb) => Some(ColorVal::new(
                ColorSpace::Hwb,
                hwb.h,
                hwb.w,
                hwb.b,
                hwb.alpha,
            )),
        },
        CssColor::LAB(lab) => match *lab {
            LABColor::LAB(l) => Some(ColorVal::new(ColorSpace::Lab, l.l, l.a, l.b, l.alpha)),
            LABColor::LCH(l) => Some(ColorVal::new(ColorSpace::Lch, l.l, l.c, l.h, l.alpha)),
            LABColor::OKLAB(l) => Some(ColorVal::new(ColorSpace::Oklab, l.l, l.a, l.b, l.alpha)),
            LABColor::OKLCH(l) => Some(ColorVal::new(ColorSpace::Oklch, l.l, l.c, l.h, l.alpha)),
        },
        CssColor::Predefined(pred) => match *pred {
            PredefinedColor::DisplayP3(p) => {
                Some(ColorVal::new(ColorSpace::DisplayP3, p.r, p.g, p.b, p.alpha))
            }
            PredefinedColor::SRGB(p) => {
                Some(ColorVal::new(ColorSpace::Srgb, p.r, p.g, p.b, p.alpha))
            }
            PredefinedColor::SRGBLinear(p) => Some(ColorVal::new(
                ColorSpace::SrgbLinear,
                p.r,
                p.g,
                p.b,
                p.alpha,
            )),
            PredefinedColor::XYZd65(p) => {
                Some(ColorVal::new(ColorSpace::XyzD65, p.x, p.y, p.z, p.alpha))
            }
            PredefinedColor::XYZd50(p) => {
                Some(ColorVal::new(ColorSpace::XyzD50, p.x, p.y, p.z, p.alpha))
            }
            PredefinedColor::A98(p) => {
                Some(ColorVal::new(ColorSpace::A98Rgb, p.r, p.g, p.b, p.alpha))
            }
            PredefinedColor::ProPhoto(p) => Some(ColorVal::new(
                ColorSpace::ProphotoRgb,
                p.r,
                p.g,
                p.b,
                p.alpha,
            )),
            PredefinedColor::Rec2020(p) => {
                Some(ColorVal::new(ColorSpace::Rec2020, p.r, p.g, p.b, p.alpha))
            }
        },
        _ => None,
    }
}
