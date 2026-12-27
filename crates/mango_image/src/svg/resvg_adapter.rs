//! Adapter for rendering SVGs using `resvg` and `usvg`.
//!
//! Provides full SVG 1.1 and SVG 2 vector rendering (complex paths, gradients,
//! clip paths, patterns, masks, markers, text, and SVG icons/graphs).

use std::sync::{Arc, OnceLock};

use mango_core::Color;
use tiny_skia::{Color as SkiaColor, Pixmap, Transform};
use usvg::{Options, Tree};

use crate::image_decode::DecodedImage;
use mango_text::font_manager;

static RESVG_FONTDB: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();

fn get_resvg_fontdb() -> Arc<usvg::fontdb::Database> {
    RESVG_FONTDB
        .get_or_init(|| {
            let mut db = usvg::fontdb::Database::new();
            let fm = font_manager();
            db.load_font_data(fm.sans_regular_data.to_vec());
            db.load_font_data(fm.sans_bold_data.to_vec());
            db.load_font_data(fm.serif_regular_data.to_vec());
            db.load_font_data(fm.serif_bold_data.to_vec());
            db.load_font_data(fm.mono_data.to_vec());
            db.set_sans_serif_family("Liberation Sans");
            db.set_serif_family("Liberation Serif");
            db.set_monospace_family("Liberation Mono");
            Arc::new(db)
        })
        .clone()
}

fn resolve_css_vars_in_svg(val: &str, current_color: Color) -> String {
    if !val.contains("var(") {
        return val.to_string();
    }
    let cur_hex = format!(
        "#{:02x}{:02x}{:02x}",
        current_color.r, current_color.g, current_color.b
    );
    let mut result = String::with_capacity(val.len());
    let mut chars = val.char_indices().peekable();
    while let Some((i, ch)) = chars.next() {
        if ch == 'v' && val[i..].starts_with("var(") {
            let start = i + 4;
            let mut depth = 1;
            let mut end = start;
            for (ci, c) in val[start..].char_indices() {
                if c == '(' {
                    depth += 1;
                } else if c == ')' {
                    depth -= 1;
                    if depth == 0 {
                        end = start + ci;
                        break;
                    }
                }
            }
            if depth == 0 {
                let inside = &val[start..end];
                let mut comma_pos = None;
                let mut inner_depth = 0;
                for (ci, c) in inside.char_indices() {
                    if c == '(' {
                        inner_depth += 1;
                    } else if c == ')' {
                        inner_depth -= 1;
                    } else if c == ',' && inner_depth == 0 {
                        comma_pos = Some(ci);
                        break;
                    }
                }
                let (var_name, fallback) = if let Some(cp) = comma_pos {
                    (inside[..cp].trim(), Some(inside[cp + 1..].trim()))
                } else {
                    (inside.trim(), None)
                };

                if let Some(mapped) = match var_name {
                    "--contribution-default-bgColor-0" => Some("#ebedf0"),
                    "--contribution-default-bgColor-1" => Some("#9be9a8"),
                    "--contribution-default-bgColor-2" => Some("#40c463"),
                    "--contribution-default-bgColor-3" => Some("#30a14e"),
                    "--contribution-default-bgColor-4" => Some("#216e39"),
                    "--color-calendar-graph-day-bg" => Some("#ebedf0"),
                    "--color-calendar-graph-day-L1-bg" => Some("#9be9a8"),
                    "--color-calendar-graph-day-L2-bg" => Some("#40c463"),
                    "--color-calendar-graph-day-L3-bg" => Some("#30a14e"),
                    "--color-calendar-graph-day-L4-bg" => Some("#216e39"),
                    _ => None,
                } {
                    result.push_str(mapped);
                } else if let Some(fb) = fallback {
                    result.push_str(&resolve_css_vars_in_svg(fb, current_color));
                } else {
                    result.push_str(&cur_hex);
                }

                while let Some(&(ci, _)) = chars.peek() {
                    if ci <= end {
                        chars.next();
                    } else {
                        break;
                    }
                }
                continue;
            }
        }
        result.push(ch);
    }
    result
}

/// Normalizes CSS angle units (`deg`, `rad`, `grad`, `turn`) in SVG transforms (`rotate`, `skewX`, `skewY`)
/// into unitless degree values as required by SVG 1.1 / usvg parser.
pub(crate) fn normalize_svg_transforms(val: &str) -> std::borrow::Cow<'_, str> {
    if !val.contains("deg")
        && !val.contains("rad")
        && !val.contains("turn")
        && !val.contains("grad")
    {
        return std::borrow::Cow::Borrowed(val);
    }
    if !val.contains("rotate(") && !val.contains("skewX(") && !val.contains("skewY(") {
        return std::borrow::Cow::Borrowed(val);
    }

    let mut result = String::with_capacity(val.len());
    let mut rest = val;
    let targets = ["rotate(", "skewX(", "skewY("];

    while !rest.is_empty() {
        let mut earliest: Option<(usize, &str)> = None;
        for target in &targets {
            if let Some(pos) = rest.find(target) {
                match earliest {
                    None => earliest = Some((pos, target)),
                    Some((min_pos, _)) if pos < min_pos => earliest = Some((pos, target)),
                    _ => {}
                }
            }
        }

        let (pos, target) = match earliest {
            Some(e) => e,
            None => {
                result.push_str(rest);
                break;
            }
        };

        result.push_str(&rest[..pos + target.len()]);
        let after_target = &rest[pos + target.len()..];

        if let Some(close_paren) = after_target.find(')') {
            let inner = &after_target[..close_paren];
            let normalized_inner = normalize_transform_args(inner);
            result.push_str(&normalized_inner);
            result.push(')');
            rest = &after_target[close_paren + 1..];
        } else {
            result.push_str(after_target);
            break;
        }
    }

    std::borrow::Cow::Owned(result)
}

fn normalize_transform_args(inner: &str) -> String {
    let trimmed = inner.trim_start();
    let leading_spaces = &inner[..inner.len() - trimmed.len()];

    let token_end = trimmed
        .find(|c: char| c.is_whitespace() || c == ',')
        .unwrap_or(trimmed.len());
    let token = &trimmed[..token_end];
    let after_token = &trimmed[token_end..];

    let normalized_angle = if let Some(deg_val) = token.strip_suffix("deg") {
        if deg_val.trim().parse::<f32>().is_ok() {
            deg_val.trim().to_string()
        } else {
            token.to_string()
        }
    } else if let Some(rad_val) = token.strip_suffix("rad") {
        if let Ok(rad) = rad_val.trim().parse::<f32>() {
            let deg = rad * 180.0 / std::f32::consts::PI;
            format!("{:.4}", deg)
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_string()
        } else {
            token.to_string()
        }
    } else if let Some(turn_val) = token.strip_suffix("turn") {
        if let Ok(turn) = turn_val.trim().parse::<f32>() {
            let deg = turn * 360.0;
            format!("{:.4}", deg)
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_string()
        } else {
            token.to_string()
        }
    } else if let Some(grad_val) = token.strip_suffix("grad") {
        if let Ok(grad) = grad_val.trim().parse::<f32>() {
            let deg = grad * 0.9;
            format!("{:.4}", deg)
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_string()
        } else {
            token.to_string()
        }
    } else {
        token.to_string()
    };

    format!("{}{}{}", leading_spaces, normalized_angle, after_token)
}

/// Extracts intrinsic dimensions (width, height) using `usvg`.
pub fn get_svg_intrinsic_dimensions_resvg(svg_xml: &str) -> Option<(f32, f32)> {
    if svg_xml.trim().is_empty() {
        return None;
    }
    let normalized = normalize_svg_transforms(svg_xml);
    let resolved_svg;
    let input_xml: &str = if normalized.contains("var(") {
        resolved_svg = resolve_css_vars_in_svg(&normalized, Color::BLACK);
        &resolved_svg
    } else {
        normalized.as_ref()
    };
    let opt = Options::default();
    let tree = Tree::from_str(input_xml, &opt).ok()?;
    let size = tree.size();
    if size.width() > 0.0 && size.height() > 0.0 {
        Some((size.width(), size.height()))
    } else {
        None
    }
}

/// Renders an SVG into a [`DecodedImage`] using `resvg`.
pub fn render_svg_resvg(
    svg_xml: &str,
    target_w: u32,
    target_h: u32,
    current_color: Color,
) -> Option<DecodedImage> {
    if target_w == 0 || target_h == 0 || svg_xml.trim().is_empty() {
        return None;
    }

    let mut opt = Options {
        dpi: 96.0,
        ..Default::default()
    };
    if svg_xml.contains("<text") || svg_xml.contains("<tspan") {
        opt.fontdb = get_resvg_fontdb();
        opt.font_family = "Liberation Sans".to_string();
    }

    let normalized = normalize_svg_transforms(svg_xml);
    let processed_svg = if normalized.contains("currentColor") || normalized.contains("var(") {
        let mut s = if normalized.contains("currentColor") {
            let hex = format!(
                "#{:02x}{:02x}{:02x}",
                current_color.r, current_color.g, current_color.b
            );
            normalized.replace("currentColor", &hex)
        } else {
            normalized.to_string()
        };
        if s.contains("var(") {
            s = resolve_css_vars_in_svg(&s, current_color);
        }
        s
    } else {
        normalized.to_string()
    };
    let input_xml = &processed_svg;

    let tree = Tree::from_str(input_xml, &opt).ok()?;

    let mut pixmap = Pixmap::new(target_w, target_h)?;
    pixmap.fill(SkiaColor::TRANSPARENT);

    let svg_size = tree.size();
    if svg_size.width() <= 0.0 || svg_size.height() <= 0.0 {
        return None;
    }

    let scale_x = target_w as f32 / svg_size.width();
    let scale_y = target_h as f32 / svg_size.height();
    let preserve_none = input_xml.contains("preserveAspectRatio=\"none\"")
        || input_xml.contains("preserveAspectRatio='none'");
    let transform = if preserve_none {
        Transform::from_scale(scale_x, scale_y)
    } else {
        let scale = scale_x.min(scale_y);
        let offset_x = (target_w as f32 - svg_size.width() * scale) * 0.5;
        let offset_y = (target_h as f32 - svg_size.height() * scale) * 0.5;
        Transform::from_scale(scale, scale).post_translate(offset_x, offset_y)
    };

    resvg::render(&tree, transform, &mut pixmap.as_mut());

    Some(super::cache::pixmap_to_decoded_image(&pixmap))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resvg_render_simple_rect() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
            <rect width="100" height="100" fill="#ff0000" />
        </svg>"##;

        let img = render_svg_resvg(svg, 100, 100, Color::BLACK).expect("resvg should render rect");
        assert_eq!(img.width, 100);
        assert_eq!(img.height, 100);
        // Center pixel should be red (0xffff0000)
        let center_pixel = img.pixels[50 * 100 + 50];
        assert_eq!(center_pixel, 0xffff0000);
    }

    #[test]
    fn test_resvg_transform_angle_units() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
            <g transform="rotate(360deg)">
                <rect width="100" height="100" fill="#00ff00" />
            </g>
        </svg>"##;
        let img =
            render_svg_resvg(svg, 100, 100, Color::BLACK).expect("resvg should render with 360deg");
        let center = img.pixels[50 * 100 + 50];
        assert_eq!(center, 0xff00ff00);

        let dims = get_svg_intrinsic_dimensions_resvg(svg).expect("dimensions");
        assert_eq!(dims, (100.0, 100.0));
    }

    #[test]
    fn test_resvg_current_color_substitution() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="50" height="50">
            <circle cx="25" cy="25" r="20" fill="currentColor" />
        </svg>"#;

        let blue = Color::rgb(0, 0, 255);
        let img = render_svg_resvg(svg, 50, 50, blue).expect("resvg should render circle");
        let center = img.pixels[25 * 50 + 25];
        assert_eq!(center, 0xff0000ff);
    }

    #[test]
    fn test_resvg_symbol_in_defs() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40">
            <defs>
                <symbol id="global-star" viewBox="0 0 20 20">
                    <rect x="0" y="0" width="20" height="20" fill="#0000FF"/>
                </symbol>
            </defs>
            <use href="#global-star" x="0" y="0" width="40" height="40"/>
        </svg>"##;
        let img = render_svg_resvg(svg, 40, 40, Color::BLACK)
            .expect("resvg should render symbol in defs");
        let center = img.pixels[20 * 40 + 20];
        let blue = center & 0xFF;
        assert_eq!(blue, 255);
    }

    #[test]
    fn test_resvg_intrinsic_dimensions() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 100"></svg>"#;
        let dims = get_svg_intrinsic_dimensions_resvg(svg);
        assert_eq!(dims, Some((200.0, 100.0)));

        let svg_sym = r##"<svg xmlns="http://www.w3.org/2000/svg">
            <defs>
                <symbol id="dim-icon" viewBox="0 0 64 32">
                    <rect x="0" y="0" width="64" height="32"/>
                </symbol>
            </defs>
            <use href="#dim-icon"/>
        </svg>"##;
        let dims_sym = get_svg_intrinsic_dimensions_resvg(svg_sym);
        println!("Dims sym: {:?}", dims_sym);
    }

    #[test]
    fn test_resvg_text_rendering() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 50">
            <text x="10" y="35" font-size="18" fill="#ff0000">Hi <tspan fill="#0000ff">Mango</tspan></text>
        </svg>"##;
        let img = render_svg_resvg(svg, 120, 50, Color::BLACK).expect("resvg should render text");
        assert_eq!(img.width, 120);
        assert_eq!(img.height, 50);

        let mut has_red = false;
        let mut has_blue = false;
        for &p in img.pixels.iter() {
            let a = (p >> 24) & 0xFF;
            let r = (p >> 16) & 0xFF;
            let b = p & 0xFF;
            if a > 0 && r > 100 {
                has_red = true;
            }
            if a > 0 && b > 100 {
                has_blue = true;
            }
        }
        assert!(has_red, "Should render red main text glyphs in resvg");
        assert!(has_blue, "Should render blue tspan glyphs in resvg");
    }

    #[test]
    fn test_resvg_css_var_substitution() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="50" height="50">
            <defs>
                <linearGradient id="contrib-grad">
                    <stop offset="0%" stop-color="var(--contribution-default-bgColor-2)"/>
                    <stop offset="100%" stop-color="var(--nonexistent, #123456)"/>
                </linearGradient>
            </defs>
            <rect width="50" height="50" fill="url(#contrib-grad)"/>
        </svg>"##;
        let img = render_svg_resvg(svg, 50, 50, Color::BLACK)
            .expect("resvg should render svg with var(...) stop colors without error");
        assert_eq!(img.width, 50);
        assert_eq!(img.height, 50);
    }
}
