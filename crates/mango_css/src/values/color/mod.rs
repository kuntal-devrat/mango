pub mod canonical;
pub mod convert;
pub mod parse;
pub mod pool;
pub mod system;

pub use canonical::{
    canonical_color_component, canonical_specified_color, is_color_property, is_valid_color_string,
    split_color_list,
};
pub use parse::{
    get_context_container_size, parse_color, parse_color_lightning, set_context_container_size,
};
pub use pool::{get_color_string, intern_color_string};
pub use system::{is_system_color_keyword, resolve_system_color_light};

fn format_alpha_str(a: u8) -> String {
    parse::format_alpha_float(a as f32 / 255.0)
}

/// Serializes a computed color. Colors produced by `color-mix()` / relative
/// color syntax / modern color spaces use their exact CSS Color 4 / 5 canonical forms;
/// legacy colors keep the standard `rgb()` / `rgba()` form.
pub fn format_color_css(c: &mango_core::Color) -> String {
    if c.custom_id != 0 {
        if let Some(canonical) = get_color_string(c.custom_id) {
            return canonical;
        }
    }
    if c.wide {
        let channel = |v: u8| {
            let f = v as f32 / 255.0;
            let rounded = (f * 10000.0).round() / 10000.0;
            format!("{rounded}")
        };
        let mut out = format!(
            "color(srgb {} {} {}",
            channel(c.r),
            channel(c.g),
            channel(c.b)
        );
        if c.a != 255 {
            let alpha = (c.a as f32 / 255.0 * 10000.0).round() / 10000.0;
            out.push_str(&format!(" / {alpha}"));
        }
        out.push(')');
        return out;
    }
    if c.a == 255 {
        format!("rgb({}, {}, {})", c.r, c.g, c.b)
    } else {
        format!("rgba({}, {}, {}, {})", c.r, c.g, c.b, format_alpha_str(c.a))
    }
}

/// Helper for named color parsing (delegates to canonical parser).
#[inline]
pub fn parse_named_color(s: &str) -> Option<mango_core::Color> {
    parse_color(s)
}
