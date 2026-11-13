//! Color utilities and named color lookup.

use mango_core::Color;

/// Looks up a named CSS color and returns its RGBA value.
///
/// Supports all 148 CSS Color Level 4 named colors (case-insensitive),
/// including `transparent` and `rebeccapurple`.
#[inline]
pub fn named_color(name: &str) -> Option<Color> {
    mango_core::color::named_color(name)
}

/// Converts HSL components to RGB.
///
/// `h` in degrees (any value, wrapped to 0..360), `s` and `l` in 0..1.
fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (u8, u8, u8) {
    let s = s.clamp(0.0, 1.0);
    let l = l.clamp(0.0, 1.0);
    if s <= 0.0 {
        let v = (l * 255.0).round() as u8;
        return (v, v, v);
    }
    let mut hue = h % 360.0;
    if hue < 0.0 {
        hue += 360.0;
    }
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((hue / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (rp, gp, bp) = match hue {
        h if h < 60.0 => (c, x, 0.0),
        h if h < 120.0 => (x, c, 0.0),
        h if h < 180.0 => (0.0, c, x),
        h if h < 240.0 => (0.0, x, c),
        h if h < 300.0 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    (
        ((rp + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((gp + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((bp + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

fn parse_hue(s: &str) -> Option<f32> {
    let t = s.trim().to_ascii_lowercase();
    if let Some(v) = t.strip_suffix("turn") {
        return v.trim().parse::<f32>().ok().map(|x| x * 360.0);
    }
    if let Some(v) = t.strip_suffix("grad") {
        return v.trim().parse::<f32>().ok().map(|x| x * 0.9);
    }
    if let Some(v) = t.strip_suffix("rad") {
        return v
            .trim()
            .parse::<f32>()
            .ok()
            .map(|x| x * 180.0 / std::f32::consts::PI);
    }
    if let Some(v) = t.strip_suffix("deg") {
        return v.trim().parse::<f32>().ok();
    }
    t.parse::<f32>().ok()
}

fn parse_sl_fraction(s: &str) -> Option<f32> {
    let t = s.trim();
    if let Some(p) = t.strip_suffix('%') {
        let f = p.trim().parse::<f32>().ok()?;
        Some((f / 100.0).clamp(0.0, 1.0))
    } else {
        // Bare number treated as fraction 0..1 per CSS (clamped).
        let f = t.parse::<f32>().ok()?;
        Some(f.clamp(0.0, 1.0))
    }
}

fn parse_alpha_component(s: &str) -> Option<u8> {
    let t = s.trim();
    if let Some(p) = t.strip_suffix('%') {
        let f = p.trim().parse::<f32>().ok()?;
        Some((f.clamp(0.0, 100.0) / 100.0 * 255.0).round() as u8)
    } else {
        let f = t.parse::<f32>().ok()?;
        Some((f.clamp(0.0, 1.0) * 255.0).round() as u8)
    }
}

/// Parses `hsl(...)` / `hsla(...)` into a [`Color`].
fn parse_hsl(s: &str) -> Option<Color> {
    let lower = s.trim().to_ascii_lowercase();
    let inner = if lower.starts_with("hsla(") || lower.starts_with("hsl(") {
        let open = lower.find('(')?;
        let close = lower.rfind(')')?;
        if close <= open {
            return None;
        }
        // Use original string slice for numbers (ascii anyway).
        s.trim()[open + 1..close].to_string()
    } else {
        return None;
    };
    // Split off `/ alpha` if present (CSS Color 4 space syntax).
    let (hsl_part, slash_alpha) = if let Some((a, b)) = inner.split_once('/') {
        (a.trim().to_string(), Some(b.trim().to_string()))
    } else {
        (inner, None)
    };
    let parts: Vec<String> = if hsl_part.contains(',') {
        hsl_part.split(',').map(|p| p.trim().to_string()).collect()
    } else {
        hsl_part.split_whitespace().map(|p| p.to_string()).collect()
    };
    if parts.len() < 3 {
        return None;
    }
    let h = parse_hue(&parts[0])?;
    let sat = parse_sl_fraction(&parts[1])?;
    let light = parse_sl_fraction(&parts[2])?;
    let (r, g, b) = hsl_to_rgb(h, sat, light);
    let a = if let Some(a_str) = slash_alpha {
        parse_alpha_component(&a_str)?
    } else if parts.len() >= 4 {
        parse_alpha_component(&parts[3])?
    } else {
        255
    };
    Some(Color::rgba(r, g, b, a))
}

/// Parses a color string (named, hex, rgb/rgba, or hsl/hsla) into a [`Color`].
pub fn parse_color(s: &str) -> Option<Color> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }

    if let Some(c) = named_color(trimmed) {
        return Some(c);
    }

    // Hex color: #rgb, #rgba, #rrggbb, #rrggbbaa
    if let Some(hex) = trimmed.strip_prefix('#') {
        return match hex.len() {
            3 => {
                let r = u8::from_str_radix(&hex[0..1].repeat(2), 16).ok()?;
                let g = u8::from_str_radix(&hex[1..2].repeat(2), 16).ok()?;
                let b = u8::from_str_radix(&hex[2..3].repeat(2), 16).ok()?;
                Some(Color::rgb(r, g, b))
            }
            4 => {
                let r = u8::from_str_radix(&hex[0..1].repeat(2), 16).ok()?;
                let g = u8::from_str_radix(&hex[1..2].repeat(2), 16).ok()?;
                let b = u8::from_str_radix(&hex[2..3].repeat(2), 16).ok()?;
                let a = u8::from_str_radix(&hex[3..4].repeat(2), 16).ok()?;
                Some(Color::rgba(r, g, b, a))
            }
            6 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                Some(Color::rgb(r, g, b))
            }
            8 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
                Some(Color::rgba(r, g, b, a))
            }
            _ => None,
        };
    }

    // hsl(...) or hsla(...)
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("hsl(") || lower.starts_with("hsla(") {
        return parse_hsl(trimmed);
    }

    // rgb(...) or rgba(...)
    if let Some(inner) = trimmed
        .strip_prefix("rgb(")
        .or_else(|| trimmed.strip_prefix("rgba("))
        .and_then(|s| s.strip_suffix(')'))
    {
        let (rgb_part, alpha_part) = if let Some((rgb_s, a_s)) = inner.split_once('/') {
            (rgb_s.trim(), Some(a_s.trim()))
        } else {
            (inner.trim(), None)
        };

        let parts: Vec<&str> = if rgb_part.contains(',') {
            rgb_part.split(',').map(|p| p.trim()).collect()
        } else {
            rgb_part.split_whitespace().collect()
        };

        if parts.len() < 3 {
            return None;
        }

        let parse_comp = |comp: &str| -> Option<u8> {
            let comp = comp.trim();
            if let Some(pct) = comp.strip_suffix('%') {
                let f = pct.parse::<f32>().ok()?;
                Some(((f.clamp(0.0, 100.0) / 100.0) * 255.0).round() as u8)
            } else {
                let f = comp.parse::<f32>().ok()?;
                Some(f.clamp(0.0, 255.0).round() as u8)
            }
        };

        let r = parse_comp(parts[0])?;
        let g = parse_comp(parts[1])?;
        let b = parse_comp(parts[2])?;

        let a = if let Some(a_str) = alpha_part {
            let a_str = a_str.trim().trim_start_matches('/').trim();
            let alpha_f = if let Some(pct) = a_str.strip_suffix('%') {
                pct.parse::<f32>().ok()? / 100.0
            } else {
                a_str.parse::<f32>().ok()?
            };
            (alpha_f.clamp(0.0, 1.0) * 255.0).round() as u8
        } else if parts.len() >= 4 {
            let a_str = parts[3].trim();
            let alpha_f = if let Some(pct) = a_str.strip_suffix('%') {
                pct.parse::<f32>().ok()? / 100.0
            } else {
                a_str.parse::<f32>().ok()?
            };
            (alpha_f.clamp(0.0, 1.0) * 255.0).round() as u8
        } else {
            255
        };

        return Some(Color::rgba(r, g, b, a));
    }

    None
}
