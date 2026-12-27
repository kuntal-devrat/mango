pub mod animations;
pub mod bg_pos;
pub mod box_model;
pub mod colors_bg;
pub mod css_wide;
pub mod grid_flex;
pub mod layout;
pub mod typography;

use crate::computed::style::ComputedStyle;
use crate::values::{BorderStyle, Display, Float, Position};

pub(crate) use animations::apply_animation_property;
pub(crate) use box_model::apply_box_model_property;
pub(crate) use colors_bg::apply_colors_bg_property;
pub use css_wide::apply_css_wide_keyword;
pub(crate) use layout::apply_layout_property;
pub(crate) use typography::apply_typography_property;

/// Applies parsed, variable-resolved declarations to a ComputedStyle.
pub fn apply_cascaded_properties(
    style: &mut ComputedStyle,
    resolved_cascaded: &impl crate::cascade::CascadePropertyMap,
    parent_style: Option<&ComputedStyle>,
) {
    // ── 1. Apply 'all' property if specified ──
    if let Some(all_val) = resolved_cascaded.get_property("all") {
        apply_css_wide_keyword(style, "all", all_val, parent_style);
    }

    // ── 2. Font Size (must be resolved first so em lengths can use it) ──
    typography::pre_apply_font_size(style, resolved_cascaded, parent_style);

    // ── 2b. Apply color early so currentColor resolves accurately for all other properties ──
    colors_bg::pre_apply_color(style, resolved_cascaded, parent_style);

    // ── 2c. Pre-apply background base defaults & background-image deterministically ──
    colors_bg::pre_apply_background_defaults(style, resolved_cascaded);

    // ── 2d. Pre-apply writing-mode & direction so logical properties resolve accurately ──
    if let Some(wm_val) = resolved_cascaded.get_property("writing-mode") {
        layout::apply_layout_property(style, "writing-mode", wm_val);
    }
    if let Some(dir_val) = resolved_cascaded.get_property("direction") {
        typography::apply_typography_property(style, "direction", dir_val);
    }

    // ── 3. Apply all remaining cascaded properties ──
    resolved_cascaded.for_each_property(&mut |prop, val| {
        if prop == "all" {
            return;
        }
        if apply_css_wide_keyword(style, prop, val, parent_style) {
            return;
        }
        if apply_box_model_property(style, prop, val) {
            return;
        }
        if apply_colors_bg_property(style, prop, val, parent_style) {
            return;
        }
        if apply_typography_property(style, prop, val) {
            return;
        }
        if apply_layout_property(style, prop, val) {
            return;
        }
        let _ = apply_animation_property(style, prop, val);
    });

    // CSS Transforms Level 2 § 2: standalone `translate` applies before `transform`.
    // Guard against double-application when `apply_cascaded_properties` is re-invoked
    // for `@keyframes` or animated custom properties.
    if let Some(val) = resolved_cascaded.get_property("translate") {
        let parse_len = |v: &crate::values::Value| -> Option<crate::values::Length> {
            match v {
                crate::values::Value::Length(l) => Some(*l),
                crate::values::Value::Number(n) if *n == 0.0 => Some(crate::values::Length::Px(0.0)),
                _ => None,
            }
        };
        let triple = match val {
            crate::values::Value::Keyword(k)
                if k.eq_ignore_ascii_case("none")
                    || k.eq_ignore_ascii_case("initial")
                    || k.eq_ignore_ascii_case("unset") =>
            {
                None
            }
            crate::values::Value::List(items) => {
                let mut iter = items.iter().filter_map(parse_len);
                let tx = iter.next();
                let ty = iter.next().unwrap_or(crate::values::Length::Px(0.0));
                let tz = iter.next().unwrap_or(crate::values::Length::Px(0.0));
                tx.map(|x| (x, ty, tz))
            }
            other => parse_len(other).map(|x| (x, crate::values::Length::Px(0.0), crate::values::Length::Px(0.0))),
        };
        if let Some((tx, ty, tz)) = triple {
            let is_zero = matches!(tx, crate::values::Length::Px(x) if x == 0.0)
                && matches!(ty, crate::values::Length::Px(y) if y == 0.0)
                && matches!(tz, crate::values::Length::Px(z) if z == 0.0);
            if !is_zero {
                let list = &mut style.rare_box_mut().transform.0;
                let entry = crate::values::TransformFunction::TranslateLen(tx, ty);
                if list.first() != Some(&entry) {
                    list.insert(0, entry);
                }
                if let crate::values::Length::Px(z) = tz
                    && z != 0.0
                {
                    let z_entry = crate::values::TransformFunction::TranslateZ(z);
                    if !list.contains(&z_entry) {
                        list.insert(1, z_entry);
                    }
                }
            }
        }
    }

    // CSS 2.1 § 9.7: If position is absolute/fixed, or float is not none, display is blockified.
    style.original_display = style.display;
    let is_out_of_flow = matches!(style.position, Position::Absolute | Position::Fixed);

    // CSS Flexbox §3 & CSS Grid §4.2:
    // If the parent is a flex or grid container, in-flow children are flex/grid items.
    // Their display is blockified, and float/clear compute to none.
    let is_flex_or_grid_child = parent_style
        .map(|p| {
            matches!(
                p.display,
                Display::Flex
                    | Display::InlineFlex
                    | Display::Grid
                    | Display::InlineGrid
                    | Display::GridLanes
                    | Display::InlineGridLanes
            )
        })
        .unwrap_or(false);

    // CSS 2.1 § 9.7 & CSS Display Level 3 § 2.7:
    // 1. If the element is the root element, its display value is blockified.
    // 2. Flex/grid in-flow items are blockified, and float/clear compute to none.
    // 3. Out-of-flow (absolute/fixed) and floating elements are blockified.
    let is_root = parent_style.is_none();
    if is_root || (is_flex_or_grid_child && !is_out_of_flow) {
        style.display = match style.display {
            Display::Inline | Display::InlineBlock | Display::Contents => Display::Block,
            Display::InlineFlex => Display::Flex,
            Display::InlineGrid => Display::Grid,
            Display::InlineGridLanes => Display::GridLanes,
            Display::InlineTable => Display::Table,
            other => other,
        };
        if is_flex_or_grid_child && !is_out_of_flow {
            style.float = Float::None;
            style.clear = crate::values::Clear::None;
        }
    } else {
        let is_floating = style.float != Float::None;
        if is_out_of_flow || is_floating {
            style.display = match style.display {
                Display::Inline | Display::InlineBlock => Display::Block,
                Display::InlineFlex => Display::Flex,
                Display::InlineGrid => Display::Grid,
                Display::InlineGridLanes => Display::GridLanes,
                Display::InlineTable => Display::Table,
                other => other,
            };
        }
    }

    // CSS 2.1 § 8.5.1: If the border style is 'none' or 'hidden', the computed border width is zero.
    if matches!(
        style.border_top_style,
        BorderStyle::None | BorderStyle::Hidden
    ) {
        style.border_top_width = 0.0;
    }
    if matches!(
        style.border_right_style,
        BorderStyle::None | BorderStyle::Hidden
    ) {
        style.border_right_width = 0.0;
    }
    if matches!(
        style.border_bottom_style,
        BorderStyle::None | BorderStyle::Hidden
    ) {
        style.border_bottom_width = 0.0;
    }
    if matches!(
        style.border_left_style,
        BorderStyle::None | BorderStyle::Hidden
    ) {
        style.border_left_width = 0.0;
    }
}
