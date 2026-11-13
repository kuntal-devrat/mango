use lightningcss::traits::Parse;
use lightningcss::values::color::{
    CssColor, FloatColor, LABColor, PredefinedColor, RGBA, SRGB,
};
use mango_core::Color;

use super::pool::intern_color_string;

/// Formats a float component with up to 6 decimal places and trailing zeros omitted.
pub(crate) fn format_num(f: f32) -> String {
    if f.is_nan() {
        return "none".to_string();
    }
    let rounded = (f * 1_000_000.0).round() / 1_000_000.0;
    if rounded.abs() < 1e-6 {
        return "0".to_string();
    }
    if (rounded - rounded.round()).abs() < 1e-6 {
        format!("{:.0}", rounded.round())
    } else {
        let mut s = format!("{:.6}", rounded);
        while s.contains('.') && s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
        s
    }
}

/// Formats a percentage component (e.g. `50%`, `37.5%`).
pub(crate) fn format_percent(f: f32) -> String {
    if f.is_nan() {
        return "none".to_string();
    }
    let num_str = format_num(f);
    format!("{num_str}%")
}

fn format_alpha_slash(alpha: f32) -> String {
    if alpha.is_nan() {
        " / none".to_string()
    } else if (alpha - 1.0).abs() < 1e-4 {
        "".to_string()
    } else {
        format!(" / {}", format_num(alpha))
    }
}

fn format_color_srgb(r: f32, g: f32, b: f32, alpha: f32) -> String {
    let r_str = format_num(r);
    let g_str = format_num(g);
    let b_str = format_num(b);
    if alpha.is_nan() {
        format!("color(srgb {r_str} {g_str} {b_str} / none)")
    } else if (alpha - 1.0).abs() < 1e-4 {
        format!("color(srgb {r_str} {g_str} {b_str})")
    } else {
        format!("color(srgb {r_str} {g_str} {b_str} / {})", format_num(alpha))
    }
}

pub(crate) fn format_alpha_float(alpha: f32) -> String {
    if alpha.is_nan() {
        return "none".to_string();
    }
    let a_u8 = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    for decimals in 1..=4 {
        let factor = 10f32.powi(decimals);
        let cand = (alpha * factor).round() / factor;
        if (cand * 255.0).round() as u8 == a_u8 && (cand - alpha).abs() < 0.005 {
            let mut s = format!("{cand:.decimals$}", decimals = decimals as usize);
            while s.contains('.') && s.ends_with('0') {
                s.pop();
            }
            if s.ends_with('.') {
                s.pop();
            }
            return s;
        }
    }
    format_num(alpha)
}

fn format_rgba(r: u8, g: u8, b: u8, alpha: f32) -> String {
    if (alpha - 1.0).abs() < 1e-4 {
        format!("rgb({r}, {g}, {b})")
    } else {
        format!("rgba({r}, {g}, {b}, {})", format_alpha_float(alpha))
    }
}

fn format_predefined(space: &str, c1: f32, c2: f32, c3: f32, alpha: f32) -> String {
    let c1_str = format_num(c1);
    let c2_str = format_num(c2);
    let c3_str = format_num(c3);
    if alpha.is_nan() {
        format!("color({space} {c1_str} {c2_str} {c3_str} / none)")
    } else if (alpha - 1.0).abs() < 1e-4 {
        format!("color({space} {c1_str} {c2_str} {c3_str})")
    } else {
        format!("color({space} {c1_str} {c2_str} {c3_str} / {})", format_num(alpha))
    }
}

/// Serializes a parsed `CssColor` AST into the exact W3C CSS Color 4 & 5 canonical computed string.
pub fn serialize_computed_css_color(color: &CssColor, raw: &str) -> String {
    let lower_raw = raw.trim().to_ascii_lowercase();
    let is_rcs = lower_raw.contains("from ");
    let is_color_mix = lower_raw.starts_with("color-mix(");

    match color {
        CssColor::Float(f) => match &**f {
            FloatColor::HSL(hsl) => {
                let any_nan = hsl.h.is_nan() || hsl.s.is_nan() || hsl.l.is_nan() || hsl.alpha.is_nan();
                if any_nan {
                    let h_str = if hsl.h.is_nan() { "none".to_string() } else { format_num(hsl.h) };
                    let s_str = if hsl.s.is_nan() { "none".to_string() } else { format_percent(hsl.s) };
                    let l_str = if hsl.l.is_nan() { "none".to_string() } else { format_percent(hsl.l) };
                    if hsl.alpha.is_nan() {
                        format!("hsl({h_str} {s_str} {l_str} / none)")
                    } else if (hsl.alpha - 1.0).abs() < 1e-4 {
                        format!("hsl({h_str} {s_str} {l_str})")
                    } else {
                        format!("hsl({h_str} {s_str} {l_str} / {})", format_num(hsl.alpha))
                    }
                } else if is_rcs || is_color_mix {
                    let srgb: SRGB = (*hsl).into();
                    format_color_srgb(srgb.r, srgb.g, srgb.b, hsl.alpha)
                } else {
                    let srgb: SRGB = (*hsl).into();
                    let rgba: RGBA = srgb.into();
                    format_rgba(rgba.red, rgba.green, rgba.blue, hsl.alpha)
                }
            }
            FloatColor::HWB(hwb) => {
                let any_nan = hwb.h.is_nan() || hwb.w.is_nan() || hwb.b.is_nan() || hwb.alpha.is_nan();
                if any_nan {
                    let h_str = if hwb.h.is_nan() { "none".to_string() } else { format_num(hwb.h) };
                    let w_str = if hwb.w.is_nan() { "none".to_string() } else { format_percent(hwb.w) };
                    let b_str = if hwb.b.is_nan() { "none".to_string() } else { format_percent(hwb.b) };
                    if hwb.alpha.is_nan() {
                        format!("hwb({h_str} {w_str} {b_str} / none)")
                    } else if (hwb.alpha - 1.0).abs() < 1e-4 {
                        format!("hwb({h_str} {w_str} {b_str})")
                    } else {
                        format!("hwb({h_str} {w_str} {b_str} / {})", format_num(hwb.alpha))
                    }
                } else if is_rcs || is_color_mix {
                    let srgb: SRGB = (*hwb).into();
                    format_color_srgb(srgb.r, srgb.g, srgb.b, hwb.alpha)
                } else {
                    let srgb: SRGB = (*hwb).into();
                    let rgba: RGBA = srgb.into();
                    format_rgba(rgba.red, rgba.green, rgba.blue, hwb.alpha)
                }
            }
            FloatColor::RGB(rgb) => {
                if is_rcs || is_color_mix {
                    let r = if rgb.r > 1.0 { rgb.r / 255.0 } else { rgb.r };
                    let g = if rgb.g > 1.0 { rgb.g / 255.0 } else { rgb.g };
                    let b = if rgb.b > 1.0 { rgb.b / 255.0 } else { rgb.b };
                    format_color_srgb(r, g, b, rgb.alpha)
                } else {
                    let any_nan = rgb.r.is_nan() || rgb.g.is_nan() || rgb.b.is_nan() || rgb.alpha.is_nan();
                    if any_nan {
                        let r_str = if rgb.r.is_nan() { "none".to_string() } else { format_num(rgb.r) };
                        let g_str = if rgb.g.is_nan() { "none".to_string() } else { format_num(rgb.g) };
                        let b_str = if rgb.b.is_nan() { "none".to_string() } else { format_num(rgb.b) };
                        if rgb.alpha.is_nan() {
                            format!("rgb({r_str} {g_str} {b_str} / none)")
                        } else if (rgb.alpha - 1.0).abs() < 1e-4 {
                            format!("rgb({r_str} {g_str} {b_str})")
                        } else {
                            format!("rgb({r_str} {g_str} {b_str} / {})", format_num(rgb.alpha))
                        }
                    } else {
                        let rgba: RGBA = (*rgb).into();
                        format_rgba(rgba.red, rgba.green, rgba.blue, rgb.alpha)
                    }
                }
            }
        },
        CssColor::LAB(lab) => match &**lab {
            LABColor::LAB(lab) => {
                let l_val = if lab.l.is_nan() { f32::NAN } else { lab.l.clamp(0.0, 100.0) };
                let l = if l_val.is_nan() { "none".to_string() } else { format_num(l_val) };
                let a = if lab.a.is_nan() { "none".to_string() } else { format_num(lab.a) };
                let b = if lab.b.is_nan() { "none".to_string() } else { format_num(lab.b) };
                let alpha_str = format_alpha_slash(lab.alpha);
                format!("lab({l} {a} {b}{alpha_str})")
            }
            LABColor::LCH(lch) => {
                let l_val = if lch.l.is_nan() { f32::NAN } else { lch.l.clamp(0.0, 100.0) };
                let l = if l_val.is_nan() { "none".to_string() } else { format_num(l_val) };
                let c = if lch.c.is_nan() { "none".to_string() } else { format_num(lch.c) };
                let h = if lch.h.is_nan() { "none".to_string() } else { format_num(lch.h) };
                let alpha_str = format_alpha_slash(lch.alpha);
                format!("lch({l} {c} {h}{alpha_str})")
            }
            LABColor::OKLAB(oklab) => {
                let l_val = if oklab.l.is_nan() { f32::NAN } else { oklab.l.clamp(0.0, 1.0) };
                let l = if l_val.is_nan() { "none".to_string() } else { format_num(l_val) };
                let a = if oklab.a.is_nan() { "none".to_string() } else { format_num(oklab.a) };
                let b = if oklab.b.is_nan() { "none".to_string() } else { format_num(oklab.b) };
                let alpha_str = format_alpha_slash(oklab.alpha);
                format!("oklab({l} {a} {b}{alpha_str})")
            }
            LABColor::OKLCH(oklch) => {
                let l_val = if oklch.l.is_nan() { f32::NAN } else { oklch.l.clamp(0.0, 1.0) };
                let l = if l_val.is_nan() { "none".to_string() } else { format_num(l_val) };
                let c = if oklch.c.is_nan() { "none".to_string() } else { format_num(oklch.c) };
                let h = if oklch.h.is_nan() { "none".to_string() } else { format_num(oklch.h) };
                let alpha_str = format_alpha_slash(oklch.alpha);
                format!("oklch({l} {c} {h}{alpha_str})")
            }
        },
        CssColor::Predefined(pred) => match &**pred {
            PredefinedColor::DisplayP3(p) => format_predefined("display-p3", p.r, p.g, p.b, p.alpha),
            PredefinedColor::A98(p) => format_predefined("a98-rgb", p.r, p.g, p.b, p.alpha),
            PredefinedColor::ProPhoto(p) => format_predefined("prophoto-rgb", p.r, p.g, p.b, p.alpha),
            PredefinedColor::Rec2020(p) => format_predefined("rec2020", p.r, p.g, p.b, p.alpha),
            PredefinedColor::SRGB(p) => format_predefined("srgb", p.r, p.g, p.b, p.alpha),
            PredefinedColor::SRGBLinear(p) => format_predefined("srgb-linear", p.r, p.g, p.b, p.alpha),
            PredefinedColor::XYZd50(p) => format_predefined("xyz-d50", p.x, p.y, p.z, p.alpha),
            PredefinedColor::XYZd65(p) => format_predefined("xyz-d65", p.x, p.y, p.z, p.alpha),
        },
        CssColor::RGBA(rgba) => {
            if is_rcs || is_color_mix || lower_raw.starts_with("color(srgb") {
                let r = rgba.red as f32 / 255.0;
                let g = rgba.green as f32 / 255.0;
                let b = rgba.blue as f32 / 255.0;
                let a = rgba.alpha as f32 / 255.0;
                format_color_srgb(r, g, b, a)
            } else {
                format_rgba(rgba.red, rgba.green, rgba.blue, rgba.alpha as f32 / 255.0)
            }
        }
        _ => "rgb(0, 0, 0)".to_string(),
    }
}

/// Helper to split comma-separated parts at paren depth 0.
pub(crate) fn split_commas_depth0(s: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    for ch in s.chars() {
        match ch {
            '(' => {
                depth += 1;
                cur.push(ch);
            }
            ')' => {
                depth -= 1;
                cur.push(ch);
            }
            ',' if depth == 0 => {
                parts.push(cur.trim().to_string());
                cur = String::new();
            }
            _ => cur.push(ch),
        }
    }
    if !cur.trim().is_empty() {
        parts.push(cur.trim().to_string());
    }
    parts
}

use super::convert::{
    convert_color, format_color_val, interpolate_color_mix, parse_color_val, ColorSpace, ColorVal,
};

thread_local! {
    static CONTEXT_CONTAINER_SIZE: std::cell::Cell<f32> = const { std::cell::Cell::new(100.0) };
}

pub fn set_context_container_size(size: f32) {
    CONTEXT_CONTAINER_SIZE.with(|c| c.set(size));
}

pub fn get_context_container_size() -> f32 {
    CONTEXT_CONTAINER_SIZE.with(|c| c.get())
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ValueWithUnit {
    pub(crate) val: f32,
    pub(crate) is_angle: bool,
}

impl ValueWithUnit {
    pub(crate) fn new_num(val: f32) -> Self {
        Self { val, is_angle: false }
    }
    pub(crate) fn new_angle(val: f32) -> Self {
        Self { val, is_angle: true }
    }
}

pub(crate) struct MathParser<'a> {
    chars: std::iter::Peekable<std::str::CharIndices<'a>>,
    src: &'a str,
    vars: &'a [(&'static str, f32)],
    pct_scale: f32,
}

impl<'a> MathParser<'a> {
    pub(crate) fn new(src: &'a str, vars: &'a [(&'static str, f32)], pct_scale: f32) -> Self {
        Self {
            chars: src.char_indices().peekable(),
            src,
            vars,
            pct_scale,
        }
    }

    fn skip_whitespace(&mut self) {
        while let Some(&(_, c)) = self.chars.peek() {
            if c.is_whitespace() {
                self.chars.next();
            } else {
                break;
            }
        }
    }

    pub(crate) fn parse_expr(&mut self) -> Option<ValueWithUnit> {
        let mut left = self.parse_term()?;
        loop {
            self.skip_whitespace();
            if let Some(&(_, '+')) = self.chars.peek() {
                self.chars.next();
                let right = self.parse_term()?;
                left = ValueWithUnit {
                    val: left.val + right.val,
                    is_angle: left.is_angle || right.is_angle,
                };
            } else if let Some(&(_, '-')) = self.chars.peek() {
                self.chars.next();
                let right = self.parse_term()?;
                left = ValueWithUnit {
                    val: left.val - right.val,
                    is_angle: left.is_angle || right.is_angle,
                };
            } else {
                break;
            }
        }
        Some(left)
    }

    fn parse_term(&mut self) -> Option<ValueWithUnit> {
        let mut left = self.parse_factor()?;
        loop {
            self.skip_whitespace();
            if let Some(&(_, '*')) = self.chars.peek() {
                self.chars.next();
                let right = self.parse_factor()?;
                left = ValueWithUnit {
                    val: left.val * right.val,
                    is_angle: left.is_angle != right.is_angle,
                };
            } else if let Some(&(_, '/')) = self.chars.peek() {
                self.chars.next();
                let right = self.parse_factor()?;
                if right.val.abs() < 1e-9 {
                    return None;
                }
                left = ValueWithUnit {
                    val: left.val / right.val,
                    is_angle: left.is_angle && !right.is_angle,
                };
            } else {
                break;
            }
        }
        Some(left)
    }

    fn parse_comma_args(&mut self) -> Option<Vec<ValueWithUnit>> {
        let mut args = Vec::new();
        self.skip_whitespace();
        if let Some(&(_, ')')) = self.chars.peek() {
            return Some(args);
        }
        let first = self.parse_expr()?;
        args.push(first);
        loop {
            self.skip_whitespace();
            if let Some(&(_, ',')) = self.chars.peek() {
                self.chars.next();
                let next = self.parse_expr()?;
                args.push(next);
            } else {
                break;
            }
        }
        Some(args)
    }

    fn parse_factor(&mut self) -> Option<ValueWithUnit> {
        self.skip_whitespace();
        if let Some(&(_, '+')) = self.chars.peek() {
            self.chars.next();
            self.parse_factor()
        } else if let Some(&(_, '-')) = self.chars.peek() {
            self.chars.next();
            let mut v = self.parse_factor()?;
            v.val = -v.val;
            Some(v)
        } else if let Some(&(_, '(')) = self.chars.peek() {
            self.chars.next();
            let val = self.parse_expr()?;
            self.skip_whitespace();
            if let Some(&(_, ')')) = self.chars.peek() {
                self.chars.next();
                Some(val)
            } else {
                None
            }
        } else {
            self.parse_atom()
        }
    }

    fn parse_atom(&mut self) -> Option<ValueWithUnit> {
        self.skip_whitespace();
        let start = match self.chars.peek() {
            Some(&(i, _)) => i,
            None => return None,
        };

        let mut end = start;
        while let Some(&(i, c)) = self.chars.peek() {
            if c.is_alphanumeric() || c == '.' || c == '-' || c == '_' || c == '%' {
                self.chars.next();
                end = i + c.len_utf8();
            } else {
                break;
            }
        }

        if start == end {
            return None;
        }

        let token = &self.src[start..end];
        let lower = token.to_ascii_lowercase();

        self.skip_whitespace();
        if let Some(&(_, '(')) = self.chars.peek() {
            self.chars.next();
            let args = self.parse_comma_args()?;
            self.skip_whitespace();
            if let Some(&(_, ')')) = self.chars.peek() {
                self.chars.next();
                return match lower.as_str() {
                    "calc" => args.first().copied(),
                    "sign" => {
                        let a = args.first()?;
                        let s = if a.val > 0.0 {
                            1.0
                        } else if a.val < 0.0 {
                            -1.0
                        } else {
                            0.0
                        };
                        Some(ValueWithUnit::new_num(s))
                    }
                    "sin" => {
                        let a = args.first()?;
                        let rad = if a.is_angle { a.val.to_radians() } else { a.val };
                        Some(ValueWithUnit::new_num(rad.sin()))
                    }
                    "cos" => {
                        let a = args.first()?;
                        let rad = if a.is_angle { a.val.to_radians() } else { a.val };
                        Some(ValueWithUnit::new_num(rad.cos()))
                    }
                    "tan" => {
                        let a = args.first()?;
                        let rad = if a.is_angle { a.val.to_radians() } else { a.val };
                        Some(ValueWithUnit::new_num(rad.tan()))
                    }
                    "asin" => {
                        let a = args.first()?;
                        Some(ValueWithUnit::new_angle(a.val.asin().to_degrees()))
                    }
                    "acos" => {
                        let a = args.first()?;
                        Some(ValueWithUnit::new_angle(a.val.acos().to_degrees()))
                    }
                    "atan" => {
                        let a = args.first()?;
                        Some(ValueWithUnit::new_angle(a.val.atan().to_degrees()))
                    }
                    "atan2" => {
                        if args.len() < 2 { return None; }
                        Some(ValueWithUnit::new_angle(args[0].val.atan2(args[1].val).to_degrees()))
                    }
                    "sqrt" => {
                        let a = args.first()?;
                        Some(ValueWithUnit::new_num(a.val.sqrt()))
                    }
                    "abs" => {
                        let a = args.first()?;
                        Some(ValueWithUnit { val: a.val.abs(), is_angle: a.is_angle })
                    }
                    "pow" => {
                        if args.len() < 2 { return None; }
                        Some(ValueWithUnit::new_num(args[0].val.powf(args[1].val)))
                    }
                    "clamp" => {
                        if args.len() < 3 { return None; }
                        let min = args[0].val;
                        let val = args[1].val;
                        let max = args[2].val;
                        Some(ValueWithUnit { val: val.clamp(min, max), is_angle: args[1].is_angle })
                    }
                    "min" => {
                        let mut m = args.first()?.val;
                        let is_angle = args.first()?.is_angle;
                        for a in &args[1..] {
                            if a.val < m { m = a.val; }
                        }
                        Some(ValueWithUnit { val: m, is_angle })
                    }
                    "max" => {
                        let mut m = args.first()?.val;
                        let is_angle = args.first()?.is_angle;
                        for a in &args[1..] {
                            if a.val > m { m = a.val; }
                        }
                        Some(ValueWithUnit { val: m, is_angle })
                    }
                    "sibling-index" => Some(ValueWithUnit::new_num(1.0)),
                    _ => args.first().copied(),
                };
            }
            return None;
        }

        if lower == "pi" {
            return Some(ValueWithUnit::new_num(std::f32::consts::PI));
        }
        if lower == "e" {
            return Some(ValueWithUnit::new_num(std::f32::consts::E));
        }
        if lower == "sibling-index" {
            return Some(ValueWithUnit::new_num(1.0));
        }

        for &(var_name, var_val) in self.vars {
            if lower == var_name {
                return Some(ValueWithUnit::new_num(var_val));
            }
        }

        if let Some(pct) = lower.strip_suffix('%') {
            let n = pct.trim().parse::<f32>().ok()?;
            return Some(ValueWithUnit::new_num((n / 100.0) * self.pct_scale));
        }

        if let Some(deg) = lower.strip_suffix("deg") {
            let n = deg.trim().parse::<f32>().ok()?;
            return Some(ValueWithUnit::new_angle(n));
        }
        if let Some(grad) = lower.strip_suffix("grad") {
            let n = grad.trim().parse::<f32>().ok()?;
            return Some(ValueWithUnit::new_angle(n * 360.0 / 400.0));
        }
        if let Some(rad) = lower.strip_suffix("rad") {
            let n = rad.trim().parse::<f32>().ok()?;
            return Some(ValueWithUnit::new_angle(n * (180.0 / std::f32::consts::PI)));
        }
        if let Some(turn) = lower.strip_suffix("turn") {
            let n = turn.trim().parse::<f32>().ok()?;
            return Some(ValueWithUnit::new_angle(n * 360.0));
        }
        if let Some(px) = lower.strip_suffix("px") {
            let n = px.trim().parse::<f32>().ok()?;
            return Some(ValueWithUnit::new_num(n));
        }
        if let Some(em) = lower.strip_suffix("em") {
            let n = em.trim().parse::<f32>().ok()?;
            return Some(ValueWithUnit::new_num(n * 16.0));
        }
        if let Some(rem) = lower.strip_suffix("rem") {
            let n = rem.trim().parse::<f32>().ok()?;
            return Some(ValueWithUnit::new_num(n * 16.0));
        }
        if let Some(cqw) = lower.strip_suffix("cqw") {
            let n = cqw.trim().parse::<f32>().ok()?;
            let container_size = get_context_container_size();
            return Some(ValueWithUnit::new_num((n / 100.0) * container_size));
        }
        if let Some(cqh) = lower.strip_suffix("cqh") {
            let n = cqh.trim().parse::<f32>().ok()?;
            let container_size = get_context_container_size();
            return Some(ValueWithUnit::new_num((n / 100.0) * container_size));
        }
        if let Some(cqi) = lower.strip_suffix("cqi") {
            let n = cqi.trim().parse::<f32>().ok()?;
            let container_size = get_context_container_size();
            return Some(ValueWithUnit::new_num((n / 100.0) * container_size));
        }
        if let Some(cqb) = lower.strip_suffix("cqb") {
            let n = cqb.trim().parse::<f32>().ok()?;
            let container_size = get_context_container_size();
            return Some(ValueWithUnit::new_num((n / 100.0) * container_size));
        }

        lower.parse::<f32>().ok().map(ValueWithUnit::new_num)
    }
}

/// Evaluates multi-color or extended `color-mix(...)` expressions into a [`ColorVal`].
pub fn parse_color_mix_val(raw: &str) -> Option<ColorVal> {
    let trimmed = raw.trim();
    let inner = trimmed.strip_prefix("color-mix(")?.strip_suffix(')')?.trim();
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
                acc = interpolate_color_mix(space, &hue_method, &acc, 0.5, &entries[i].val, 0.5, 1.0);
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
    if !r.has_none() && (r.space == ColorSpace::Hsl || r.space == ColorSpace::Hwb || r.space == ColorSpace::Srgb) {
        let srgb = convert_color(r, ColorSpace::Srgb);
        let r_str = format_num(srgb.c1);
        let g_str = format_num(srgb.c2);
        let b_str = format_num(srgb.c3);
        if srgb.alpha.is_nan() {
            format!("color(srgb {r_str} {g_str} {b_str} / none)")
        } else if (srgb.alpha - 1.0).abs() < 1e-4 {
            format!("color(srgb {r_str} {g_str} {b_str})")
        } else {
            format!("color(srgb {r_str} {g_str} {b_str} / {})", format_alpha_float(srgb.alpha))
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
                ')' => if depth > 0 { depth -= 1 },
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
                ')' => if depth > 0 { depth -= 1 },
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
                    ("r", if orig_in_space.c1.is_nan() { f32::NAN } else { orig_in_space.c1 * 255.0 }),
                    ("g", if orig_in_space.c2.is_nan() { f32::NAN } else { orig_in_space.c2 * 255.0 }),
                    ("b", if orig_in_space.c3.is_nan() { f32::NAN } else { orig_in_space.c3 * 255.0 }),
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
        ColorSpace::DisplayP3 | ColorSpace::DisplayP3Linear | ColorSpace::A98Rgb | ColorSpace::ProphotoRgb | ColorSpace::Rec2020 => {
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

    let lower: std::borrow::Cow<'_, str> = if trimmed.bytes().any(|b| b.is_ascii_uppercase()) {
        std::borrow::Cow::Owned(trimmed.to_ascii_lowercase())
    } else {
        std::borrow::Cow::Borrowed(trimmed)
    };
    let is_rcs = lower.contains("from ");

    // Check relative color syntax
    if is_rcs {
        if let Some(canonical) = evaluate_relative_color(trimmed) {
            let id = intern_color_string(&canonical);
            if let Ok(c) = CssColor::parse_string(&canonical) {
                if let Ok(rgba) = RGBA::try_from(&c) {
                    return Some(Color::rgba(rgba.red, rgba.green, rgba.blue, rgba.alpha).with_wide(true).with_custom_id(id));
                }
            }
            return Some(Color::rgb(0, 0, 0).with_wide(true).with_custom_id(id));
        }
    }

    // For color-mix, evaluate via canonical evaluator.
    let is_color_mix = lower.starts_with("color-mix(");
    if is_color_mix {
        if let Some(canonical) = evaluate_color_mix_canonical(trimmed) {
            let id = intern_color_string(&canonical);
            if let Ok(c) = CssColor::parse_string(&canonical) {
                if let Ok(rgba) = RGBA::try_from(&c) {
                    return Some(Color::rgba(rgba.red, rgba.green, rgba.blue, rgba.alpha).with_wide(true).with_custom_id(id));
                }
            }
            return Some(Color::rgb(0, 0, 0).with_wide(true).with_custom_id(id));
        }
    }

    // Directly preserve colors with "none" or custom spaces like display-p3-linear without lightningcss degradation
    if lower.contains("none") || lower.contains("display-p3-linear") {
        if let Some(val) = parse_color_val(trimmed) {
            let canonical = format_color_val(&val);
            let id = intern_color_string(&canonical);
            return Some(Color::rgb(0, 0, 0).with_wide(true).with_custom_id(id));
        }
    }

    // Check if lightningcss parses this color directly
    let parsed_color = CssColor::parse_string(trimmed).ok();

    let color = match parsed_color {
        Some(c) => c,
        None => {
            if let Some(val) = parse_color_val(trimmed) {
                let canonical = format_color_val(&val);
                let id = intern_color_string(&canonical);
                let srgb = convert_color(&val, ColorSpace::Srgb);
                let a = if srgb.alpha.is_nan() { 1.0 } else { srgb.alpha };
                return Some(Color::rgba(
                    (srgb.c1.clamp(0.0, 1.0) * 255.0).round() as u8,
                    (srgb.c2.clamp(0.0, 1.0) * 255.0).round() as u8,
                    (srgb.c3.clamp(0.0, 1.0) * 255.0).round() as u8,
                    (a.clamp(0.0, 1.0) * 255.0).round() as u8,
                ).with_wide(true).with_custom_id(id));
            }
            return None;
        }
    };
    let mut canonical = serialize_computed_css_color(&color, trimmed);

    let is_rcs = lower.contains("from ");
    if is_rcs && !trimmed.contains('/') {
        if let Some(after_from) = lower.split("from ").nth(1) {
            let origin_word = if after_from.starts_with('(') || after_from.contains('(') {
                let mut d = 0;
                let mut end = 0;
                for (i, ch) in after_from.char_indices() {
                    if ch == '(' { d += 1; }
                    else if ch == ')' {
                        d -= 1;
                        if d == 0 { end = i; break; }
                    }
                }
                if end > 0 { &after_from[..=end] } else { after_from.split_whitespace().next().unwrap_or("") }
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
    let fallback = if let Ok(rgba) = RGBA::try_from(&color) {
        Color::rgba(rgba.red, rgba.green, rgba.blue, rgba.alpha)
    } else {
        match &color {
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
    };

    Some(fallback.with_wide(is_wide).with_custom_id(id))
}

/// Parses any valid CSS color string into a [`Color`].
#[inline]
pub fn parse_color(s: &str) -> Option<Color> {
    parse_color_lightning(s)
}
