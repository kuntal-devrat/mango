use lightningcss::traits::Parse;
use lightningcss::values::color::{CssColor, FloatColor, LABColor, PredefinedColor, RGBA, SRGB};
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

pub(super) fn format_alpha_slash(alpha: f32) -> String {
    if alpha.is_nan() {
        " / none".to_string()
    } else if (alpha - 1.0).abs() < 1e-4 {
        "".to_string()
    } else {
        format!(" / {}", format_num(alpha))
    }
}

pub(super) fn format_color_srgb(r: f32, g: f32, b: f32, alpha: f32) -> String {
    let r_str = format_num(r);
    let g_str = format_num(g);
    let b_str = format_num(b);
    if alpha.is_nan() {
        format!("color(srgb {r_str} {g_str} {b_str} / none)")
    } else if (alpha - 1.0).abs() < 1e-4 {
        format!("color(srgb {r_str} {g_str} {b_str})")
    } else {
        format!(
            "color(srgb {r_str} {g_str} {b_str} / {})",
            format_num(alpha)
        )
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

pub(super) fn format_rgba(r: u8, g: u8, b: u8, alpha: f32) -> String {
    if (alpha - 1.0).abs() < 1e-4 {
        format!("rgb({r}, {g}, {b})")
    } else {
        format!("rgba({r}, {g}, {b}, {})", format_alpha_float(alpha))
    }
}

pub(super) fn format_predefined(space: &str, c1: f32, c2: f32, c3: f32, alpha: f32) -> String {
    let c1_str = format_num(c1);
    let c2_str = format_num(c2);
    let c3_str = format_num(c3);
    if alpha.is_nan() {
        format!("color({space} {c1_str} {c2_str} {c3_str} / none)")
    } else if (alpha - 1.0).abs() < 1e-4 {
        format!("color({space} {c1_str} {c2_str} {c3_str})")
    } else {
        format!(
            "color({space} {c1_str} {c2_str} {c3_str} / {})",
            format_num(alpha)
        )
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
                let any_nan =
                    hsl.h.is_nan() || hsl.s.is_nan() || hsl.l.is_nan() || hsl.alpha.is_nan();
                if any_nan {
                    let h_str = if hsl.h.is_nan() {
                        "none".to_string()
                    } else {
                        format_num(hsl.h)
                    };
                    let s_str = if hsl.s.is_nan() {
                        "none".to_string()
                    } else {
                        format_percent(hsl.s)
                    };
                    let l_str = if hsl.l.is_nan() {
                        "none".to_string()
                    } else {
                        format_percent(hsl.l)
                    };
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
                let any_nan =
                    hwb.h.is_nan() || hwb.w.is_nan() || hwb.b.is_nan() || hwb.alpha.is_nan();
                if any_nan {
                    let h_str = if hwb.h.is_nan() {
                        "none".to_string()
                    } else {
                        format_num(hwb.h)
                    };
                    let w_str = if hwb.w.is_nan() {
                        "none".to_string()
                    } else {
                        format_percent(hwb.w)
                    };
                    let b_str = if hwb.b.is_nan() {
                        "none".to_string()
                    } else {
                        format_percent(hwb.b)
                    };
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
                    let any_nan =
                        rgb.r.is_nan() || rgb.g.is_nan() || rgb.b.is_nan() || rgb.alpha.is_nan();
                    if any_nan {
                        let r_str = if rgb.r.is_nan() {
                            "none".to_string()
                        } else {
                            format_num(rgb.r)
                        };
                        let g_str = if rgb.g.is_nan() {
                            "none".to_string()
                        } else {
                            format_num(rgb.g)
                        };
                        let b_str = if rgb.b.is_nan() {
                            "none".to_string()
                        } else {
                            format_num(rgb.b)
                        };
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
                let l_val = if lab.l.is_nan() {
                    f32::NAN
                } else {
                    lab.l.clamp(0.0, 100.0)
                };
                let l = if l_val.is_nan() {
                    "none".to_string()
                } else {
                    format_num(l_val)
                };
                let a = if lab.a.is_nan() {
                    "none".to_string()
                } else {
                    format_num(lab.a)
                };
                let b = if lab.b.is_nan() {
                    "none".to_string()
                } else {
                    format_num(lab.b)
                };
                let alpha_str = format_alpha_slash(lab.alpha);
                format!("lab({l} {a} {b}{alpha_str})")
            }
            LABColor::LCH(lch) => {
                let l_val = if lch.l.is_nan() {
                    f32::NAN
                } else {
                    lch.l.clamp(0.0, 100.0)
                };
                let l = if l_val.is_nan() {
                    "none".to_string()
                } else {
                    format_num(l_val)
                };
                let c = if lch.c.is_nan() {
                    "none".to_string()
                } else {
                    format_num(lch.c)
                };
                let h = if lch.h.is_nan() {
                    "none".to_string()
                } else {
                    format_num(lch.h)
                };
                let alpha_str = format_alpha_slash(lch.alpha);
                format!("lch({l} {c} {h}{alpha_str})")
            }
            LABColor::OKLAB(oklab) => {
                let l_val = if oklab.l.is_nan() {
                    f32::NAN
                } else {
                    oklab.l.clamp(0.0, 1.0)
                };
                let l = if l_val.is_nan() {
                    "none".to_string()
                } else {
                    format_num(l_val)
                };
                let a = if oklab.a.is_nan() {
                    "none".to_string()
                } else {
                    format_num(oklab.a)
                };
                let b = if oklab.b.is_nan() {
                    "none".to_string()
                } else {
                    format_num(oklab.b)
                };
                let alpha_str = format_alpha_slash(oklab.alpha);
                format!("oklab({l} {a} {b}{alpha_str})")
            }
            LABColor::OKLCH(oklch) => {
                let l_val = if oklch.l.is_nan() {
                    f32::NAN
                } else {
                    oklch.l.clamp(0.0, 1.0)
                };
                let l = if l_val.is_nan() {
                    "none".to_string()
                } else {
                    format_num(l_val)
                };
                let c = if oklch.c.is_nan() {
                    "none".to_string()
                } else {
                    format_num(oklch.c)
                };
                let h = if oklch.h.is_nan() {
                    "none".to_string()
                } else {
                    format_num(oklch.h)
                };
                let alpha_str = format_alpha_slash(oklch.alpha);
                format!("oklch({l} {c} {h}{alpha_str})")
            }
        },
        CssColor::Predefined(pred) => match &**pred {
            PredefinedColor::DisplayP3(p) => {
                format_predefined("display-p3", p.r, p.g, p.b, p.alpha)
            }
            PredefinedColor::A98(p) => format_predefined("a98-rgb", p.r, p.g, p.b, p.alpha),
            PredefinedColor::ProPhoto(p) => {
                format_predefined("prophoto-rgb", p.r, p.g, p.b, p.alpha)
            }
            PredefinedColor::Rec2020(p) => format_predefined("rec2020", p.r, p.g, p.b, p.alpha),
            PredefinedColor::SRGB(p) => format_predefined("srgb", p.r, p.g, p.b, p.alpha),
            PredefinedColor::SRGBLinear(p) => {
                format_predefined("srgb-linear", p.r, p.g, p.b, p.alpha)
            }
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
    ColorSpace, ColorVal, convert_color, format_color_val, interpolate_color_mix, parse_color_val,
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

mod expr;
mod modern;

pub(crate) use expr::MathParser;
pub use modern::{
    parse_color, parse_color_lightning, parse_color_mix_val, parse_relative_color_val,
};
