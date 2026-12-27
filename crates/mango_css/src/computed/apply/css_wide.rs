//! CSS-wide keywords (`inherit`, `initial`, `unset`, `revert`, `revert-layer`) application.

use std::sync::Arc;

use crate::computed::style::ComputedStyle;
use crate::property_id::CssPropertyId;
use crate::values::Value;

/// Returns true if `val` represents one of the CSS-wide global keywords.
#[inline]
pub fn is_css_wide_keyword(val: &Value) -> Option<&'static str> {
    if let Value::Keyword(k) = val {
        if k.eq_ignore_ascii_case("inherit") {
            Some("inherit")
        } else if k.eq_ignore_ascii_case("initial") {
            Some("initial")
        } else if k.eq_ignore_ascii_case("unset") {
            Some("unset")
        } else if k.eq_ignore_ascii_case("revert") {
            Some("revert")
        } else if k.eq_ignore_ascii_case("revert-layer") {
            Some("revert-layer")
        } else if k.eq_ignore_ascii_case("revert-rule") {
            Some("revert-rule")
        } else {
            None
        }
    } else {
        None
    }
}

/// Applies a CSS-wide keyword declaration to `style`. Returns `true` if the declaration
/// was recognized and applied as a CSS-wide keyword.
pub fn apply_css_wide_keyword(
    style: &mut ComputedStyle,
    prop: &str,
    val: &Value,
    parent_style: Option<&ComputedStyle>,
) -> bool {
    let Some(kw) = is_css_wide_keyword(val) else {
        return false;
    };

    static INITIAL_STYLE: std::sync::LazyLock<ComputedStyle> =
        std::sync::LazyLock::new(ComputedStyle::default);
    let initial: &ComputedStyle = &INITIAL_STYLE;

    // Custom properties (`--*`) are case-sensitive in CSS Custom Properties Level 1.
    if prop.starts_with("--") {
        let cp = Arc::make_mut(&mut style.custom_properties);
        match kw {
            "inherit" | "unset" => {
                if let Some(parent) = parent_style {
                    if let Some(parent_val) = parent
                        .local_custom_properties
                        .get(prop)
                        .or_else(|| parent.custom_properties.get(prop))
                    {
                        cp.insert(prop.to_string(), parent_val.clone());
                    } else {
                        cp.remove(prop);
                    }
                } else {
                    cp.remove(prop);
                }
            }
            "initial" | "revert" | "revert-layer" | "revert-rule" => {
                cp.remove(prop);
                style.local_custom_properties.remove(prop);
            }
            _ => {}
        }
        return true;
    }

    let prop_lower: std::borrow::Cow<'_, str> = if prop.bytes().any(|b| b.is_ascii_uppercase()) {
        std::borrow::Cow::Owned(prop.to_ascii_lowercase())
    } else {
        std::borrow::Cow::Borrowed(prop)
    };

    // CSS Cascading 4 § 7.3: 'all' shorthand resets all properties except direction and unicode-bidi.
    if prop_lower == "all" {
        let dir = style.direction;
        let bidi = style.unicode_bidi;
        match kw {
            "initial" => {
                *style = initial.clone();
            }
            "inherit" => {
                let source = parent_style.unwrap_or(initial);
                *style = source.clone();
            }
            "unset" | "revert" | "revert-layer" | "revert-rule" => {
                let mut merged = initial.clone();
                if let Some(parent) = parent_style {
                    copy_all_inherited_properties(&mut merged, parent);
                }
                *style = merged;
            }
            _ => {}
        }
        style.direction = dir;
        style.unicode_bidi = bidi;
        return true;
    }

    let is_inherited = CssPropertyId::from_name(&prop_lower)
        .map(|id| id.is_inherited())
        .unwrap_or(false);

    let use_parent = match kw {
        "inherit" => true,
        "initial" => false,
        "unset" | "revert" | "revert-layer" | "revert-rule" => is_inherited,
        _ => false,
    };

    let source = if use_parent {
        parent_style.unwrap_or(initial)
    } else {
        initial
    };

    copy_single_property(style, source, &prop_lower)
}

/// Copies all inherited properties from `source` to `target`.
pub fn copy_all_inherited_properties(target: &mut ComputedStyle, source: &ComputedStyle) {
    target.root_font_size = source.root_font_size;
    target.custom_properties = Arc::clone(&source.custom_properties);
    target.color = source.color;
    target.font_size = source.font_size;
    target.font_weight = source.font_weight;
    target.font_style = source.font_style;
    target.font_family = source.font_family.clone();
    target.line_height = source.line_height;
    target.text_align = source.text_align;
    target.text_transform = source.text_transform;
    target.direction = source.direction;
    target.visibility = source.visibility;
    target.white_space = source.white_space;
    target.list_style_type = source.list_style_type;
    target.list_style_position = source.list_style_position;
    target.cursor = source.cursor;
    target.writing_mode = source.writing_mode;

    if let Some(src_text) = &source.rare_text {
        let rare = target.rare_text_mut();
        rare.letter_spacing = src_text.letter_spacing;
        rare.word_spacing = src_text.word_spacing;
        rare.text_indent = src_text.text_indent;
        rare.word_break = src_text.word_break;
        rare.overflow_wrap = src_text.overflow_wrap;
        rare.hyphens = src_text.hyphens;
        rare.text_emphasis_style = src_text.text_emphasis_style.clone();
        rare.text_emphasis_color = src_text.text_emphasis_color;
        rare.font_feature_settings = src_text.font_feature_settings.clone();
        rare.font_variation_settings = src_text.font_variation_settings.clone();
        rare.quotes = src_text.quotes.clone();
        rare.text_wrap = src_text.text_wrap;
    }

    if let Some(src_layout) = &source.rare_layout {
        let rare = target.rare_layout_mut();
        rare.border_collapse = src_layout.border_collapse;
        rare.border_spacing = src_layout.border_spacing;
        rare.caption_side = src_layout.caption_side;
        rare.scrollbar_width = src_layout.scrollbar_width;
        rare.scrollbar_color = src_layout.scrollbar_color;
    }

    if let Some(src_box) = &source.rare_box {
        if src_box.accent_color.is_some() {
            target.rare_box_mut().accent_color = src_box.accent_color;
        }
    }
}

fn copy_single_property(style: &mut ComputedStyle, source: &ComputedStyle, prop: &str) -> bool {
    match prop {
        "color" => style.color = source.color,
        "font-size" => style.font_size = source.font_size,
        "font-weight" => style.font_weight = source.font_weight,
        "font-style" => style.font_style = source.font_style,
        "font-family" => style.font_family = source.font_family.clone(),
        "line-height" => style.line_height = source.line_height,
        "text-align" => style.text_align = source.text_align,
        "text-decoration" | "text-decoration-line" => {
            style.text_decoration = source.text_decoration
        }
        "text-decoration-style" => {
            style.rare_text_mut().text_decoration_style = source.text_decoration_style();
        }
        "text-decoration-color" => {
            style.rare_text_mut().text_decoration_color = source.text_decoration_color();
        }
        "text-decoration-thickness" => {
            style.rare_text_mut().text_decoration_thickness =
                source.text_decoration_thickness().clone()
        }
        "text-underline-offset" => {
            style.rare_text_mut().text_underline_offset = source.text_underline_offset();
        }
        "text-transform" => style.text_transform = source.text_transform,
        "letter-spacing" => style.rare_text_mut().letter_spacing = source.letter_spacing(),
        "word-spacing" => style.rare_text_mut().word_spacing = source.word_spacing(),
        "text-indent" => style.rare_text_mut().text_indent = source.text_indent(),
        "text-overflow" => style.text_overflow = source.text_overflow,
        "text-shadow" => {
            let rare = style.rare_text_mut();
            rare.text_shadow = source.text_shadow().copied();
            rare.text_shadows = source.text_shadows().to_vec();
        }
        "text-wrap" => style.rare_text_mut().text_wrap = source.text_wrap(),
        "white-space" => style.white_space = source.white_space,
        "word-break" => style.rare_text_mut().word_break = source.word_break(),
        "overflow-wrap" | "word-wrap" => {
            style.rare_text_mut().overflow_wrap = source.overflow_wrap()
        }
        "hyphens" => style.rare_text_mut().hyphens = source.hyphens(),
        "direction" => style.direction = source.direction,
        "unicode-bidi" => style.unicode_bidi = source.unicode_bidi,
        "writing-mode" => style.writing_mode = source.writing_mode,
        "cursor" => style.cursor = source.cursor,
        "list-style-type" => style.list_style_type = source.list_style_type,
        "list-style-position" => style.list_style_position = source.list_style_position,
        "visibility" => style.visibility = source.visibility,
        "opacity" => style.opacity = source.opacity,
        "display" => style.display = source.display,
        "position" => style.position = source.position,
        "float" => style.float = source.float,
        "clear" => style.clear = source.clear,
        "z-index" => style.z_index = source.z_index,
        "vertical-align" => style.vertical_align = source.vertical_align,
        "box-sizing" => style.box_sizing = source.box_sizing,
        "width" | "inline-size" => style.width = source.width,
        "height" | "block-size" => style.height = source.height,
        "min-width" | "min-inline-size" => style.min_width = source.min_width,
        "max-width" | "max-inline-size" => style.max_width = source.max_width,
        "min-height" | "min-block-size" => style.min_height = source.min_height,
        "max-height" | "max-block-size" => style.max_height = source.max_height,
        "contain-intrinsic-width" => {
            let r = style.rare_layout_mut();
            r.contain_intrinsic_width = source.contain_intrinsic_width();
            r.contain_intrinsic_width_auto = source.contain_intrinsic_width_auto();
        }
        "contain-intrinsic-height" => {
            let r = style.rare_layout_mut();
            r.contain_intrinsic_height = source.contain_intrinsic_height();
            r.contain_intrinsic_height_auto = source.contain_intrinsic_height_auto();
        }
        "contain-intrinsic-inline-size" => {
            let is_vertical = style.writing_mode.is_vertical();
            let r = style.rare_layout_mut();
            if is_vertical {
                r.contain_intrinsic_height = source.contain_intrinsic_height();
                r.contain_intrinsic_height_auto = source.contain_intrinsic_height_auto();
            } else {
                r.contain_intrinsic_width = source.contain_intrinsic_width();
                r.contain_intrinsic_width_auto = source.contain_intrinsic_width_auto();
            }
        }
        "contain-intrinsic-block-size" => {
            let is_vertical = style.writing_mode.is_vertical();
            let r = style.rare_layout_mut();
            if is_vertical {
                r.contain_intrinsic_width = source.contain_intrinsic_width();
                r.contain_intrinsic_width_auto = source.contain_intrinsic_width_auto();
            } else {
                r.contain_intrinsic_height = source.contain_intrinsic_height();
                r.contain_intrinsic_height_auto = source.contain_intrinsic_height_auto();
            }
        }
        "top" => style.top = source.top,
        "right" => style.right = source.right,
        "bottom" => style.bottom = source.bottom,
        "left" => style.left = source.left,
        "margin-top" | "margin-block-start" => style.margin_top = source.margin_top,
        "margin-right" | "margin-inline-end" => style.margin_right = source.margin_right,
        "margin-bottom" | "margin-block-end" => style.margin_bottom = source.margin_bottom,
        "margin-left" | "margin-inline-start" => style.margin_left = source.margin_left,
        "margin-trim" => style.rare_layout_mut().margin_trim = source.margin_trim().to_string(),
        "padding-top" | "padding-block-start" => style.padding_top = source.padding_top,
        "padding-right" | "padding-inline-end" => style.padding_right = source.padding_right,
        "padding-bottom" | "padding-block-end" => style.padding_bottom = source.padding_bottom,
        "padding-left" | "padding-inline-start" => style.padding_left = source.padding_left,
        "border-top-width" | "border-block-start-width" => {
            style.border_top_width = source.border_top_width
        }
        "border-right-width" | "border-inline-end-width" => {
            style.border_right_width = source.border_right_width
        }
        "border-bottom-width" | "border-block-end-width" => {
            style.border_bottom_width = source.border_bottom_width
        }
        "border-left-width" | "border-inline-start-width" => {
            style.border_left_width = source.border_left_width
        }
        "border-top-style" => style.border_top_style = source.border_top_style,
        "border-right-style" => style.border_right_style = source.border_right_style,
        "border-bottom-style" => style.border_bottom_style = source.border_bottom_style,
        "border-left-style" => style.border_left_style = source.border_left_style,
        "border-top-color" => style.border_top_color = source.border_top_color,
        "border-right-color" => style.border_right_color = source.border_right_color,
        "border-bottom-color" => style.border_bottom_color = source.border_bottom_color,
        "border-left-color" => style.border_left_color = source.border_left_color,
        "border-top-left-radius" => {
            style.border_top_left_radius = source.border_top_left_radius;
            style.border_top_left_radius_len = source.border_top_left_radius_len;
        }
        "border-top-right-radius" => {
            style.border_top_right_radius = source.border_top_right_radius;
            style.border_top_right_radius_len = source.border_top_right_radius_len;
        }
        "border-bottom-right-radius" => {
            style.border_bottom_right_radius = source.border_bottom_right_radius;
            style.border_bottom_right_radius_len = source.border_bottom_right_radius_len;
        }
        "border-bottom-left-radius" => {
            style.border_bottom_left_radius = source.border_bottom_left_radius;
            style.border_bottom_left_radius_len = source.border_bottom_left_radius_len;
        }
        "corner-top-left-shape" => {
            style.rare_box_mut().corner_shape[0] = source.corner_shape()[0];
        }
        "corner-top-right-shape" => {
            style.rare_box_mut().corner_shape[1] = source.corner_shape()[1];
        }
        "corner-bottom-right-shape" => {
            style.rare_box_mut().corner_shape[2] = source.corner_shape()[2];
        }
        "corner-bottom-left-shape" => {
            style.rare_box_mut().corner_shape[3] = source.corner_shape()[3];
        }
        "border-shape" => {
            style.rare_box_mut().border_shape = source.border_shape().cloned();
        }
        "box-decoration-break" => {
            style.rare_box_mut().box_decoration_break = source.box_decoration_break();
        }
        "overflow" => {
            style.overflow_x = source.overflow_x;
            style.overflow_y = source.overflow_y;
        }
        "overflow-x" => style.overflow_x = source.overflow_x,
        "overflow-y" => style.overflow_y = source.overflow_y,
        "background-color" => style.background_color = source.background_color,
        "background-image" => {
            style.background_image = source.background_image.clone();
            style.background_layers = source.background_layers.clone();
            style.rare_box_mut().background_gradient = source.background_gradient().cloned();
        }
        "background-repeat" => style.background_repeat = source.background_repeat,
        "background-size" => style.background_size = source.background_size,
        "background-position" => style.background_position = source.background_position,
        "background-position-x" => style.background_position.0 = source.background_position.0,
        "background-position-y" => style.background_position.1 = source.background_position.1,
        "background-attachment" => style.background_attachment = source.background_attachment,
        "background-clip" | "-webkit-background-clip" => {
            style.background_clip = source.background_clip
        }
        "background-origin" | "-webkit-background-origin" => {
            style.background_origin = source.background_origin
        }
        "box-shadow" => {
            let rare = style.rare_box_mut();
            rare.box_shadow = source.box_shadow().copied();
            rare.box_shadows = source.box_shadows().to_vec();
        }
        "outline-width" => style.rare_layout_mut().outline_width = source.outline_width(),
        "outline-style" => style.rare_layout_mut().outline_style = source.outline_style(),
        "outline-color" => style.rare_layout_mut().outline_color = source.outline_color(),
        "outline-offset" => style.rare_layout_mut().outline_offset = source.outline_offset(),
        "frame-sizing" => style.rare_layout_mut().frame_sizing = source.frame_sizing(),
        "flex-direction" => style.rare_flex_mut().flex_direction = source.flex_direction(),
        "flex-wrap" => style.rare_flex_mut().flex_wrap = source.flex_wrap(),
        "flex-line-count" => style.rare_flex_mut().flex_line_count = source.flex_line_count(),
        "flex-grow" => style.rare_flex_mut().flex_grow = source.flex_grow(),
        "flex-shrink" => style.rare_flex_mut().flex_shrink = source.flex_shrink(),
        "flex-basis" => style.rare_flex_mut().flex_basis = source.flex_basis(),
        "order" => style.rare_flex_mut().order = source.order(),
        "align-items" => style.rare_flex_mut().align_items = source.align_items(),
        "align-self" => style.rare_flex_mut().align_self = source.align_self(),
        "align-content" => style.rare_flex_mut().align_content = source.align_content(),
        "justify-content" => style.rare_flex_mut().justify_content = source.justify_content(),
        "justify-items" => style.rare_flex_mut().justify_items = source.justify_items(),
        "justify-self" => style.rare_flex_mut().justify_self = source.justify_self(),
        "gap" | "grid-gap" => {
            let rare = style.rare_flex_mut();
            rare.row_gap = source.row_gap();
            rare.column_gap = source.column_gap();
            rare.has_explicit_row_gap = source.has_explicit_row_gap();
            rare.has_explicit_column_gap = source.has_explicit_column_gap();
        }
        "row-gap" | "grid-row-gap" => {
            let rare = style.rare_flex_mut();
            rare.row_gap = source.row_gap();
            rare.has_explicit_row_gap = source.has_explicit_row_gap();
        }
        "column-gap" | "grid-column-gap" => {
            let rare = style.rare_flex_mut();
            rare.column_gap = source.column_gap();
            rare.has_explicit_column_gap = source.has_explicit_column_gap();
        }
        "fit-tolerance" => style.rare_grid_mut().fit_tolerance = source.fit_tolerance(),
        "grid-template-columns" => {
            style.rare_grid_mut().grid_template_columns = source.grid_template_columns().to_vec()
        }
        "grid-template-rows" => {
            style.rare_grid_mut().grid_template_rows = source.grid_template_rows().to_vec()
        }
        "grid-auto-columns" => {
            style.rare_grid_mut().grid_auto_columns = source.grid_auto_columns().to_vec()
        }
        "grid-auto-rows" => style.rare_grid_mut().grid_auto_rows = source.grid_auto_rows().to_vec(),
        "grid-auto-flow" => style.rare_grid_mut().grid_auto_flow = source.grid_auto_flow(),
        "grid-column-start" => {
            style.rare_grid_mut().grid_column_start = source.grid_column_start().clone()
        }
        "grid-column-end" => {
            style.rare_grid_mut().grid_column_end = source.grid_column_end().clone()
        }
        "grid-row-start" => style.rare_grid_mut().grid_row_start = source.grid_row_start().clone(),
        "grid-row-end" => style.rare_grid_mut().grid_row_end = source.grid_row_end().clone(),
        "aspect-ratio" => style.rare_box_mut().aspect_ratio = source.aspect_ratio(),
        "object-fit" => style.rare_box_mut().object_fit = source.object_fit(),
        "object-position" => style.rare_box_mut().object_position = source.object_position(),
        "will-change" => {
            let rare = style.rare_animation_mut();
            rare.will_change = source.will_change();
            rare.will_change_properties = source.will_change_properties().to_vec();
        }
        "scrollbar-width" => style.rare_layout_mut().scrollbar_width = source.scrollbar_width(),
        "scrollbar-color" => style.rare_layout_mut().scrollbar_color = source.scrollbar_color(),
        "transform" => style.rare_box_mut().transform = source.transform().clone(),
        "filter" => style.rare_box_mut().filter = source.filter().to_vec(),
        "backdrop-filter" => {
            style.rare_box_mut().backdrop_filter = source.backdrop_filter().to_vec()
        }
        "content" => {
            let rare = style.rare_text_mut();
            rare.content = source.content().map(str::to_string);
            rare.content_items = source.content_items().map(|c| c.to_vec());
        }
        "quotes" => style.rare_text_mut().quotes = source.quotes().map(|q| q.to_vec()),
        "accent-color" => style.rare_box_mut().accent_color = source.accent_color(),
        "appearance" => style.appearance = source.appearance,
        "border-collapse" => style.rare_layout_mut().border_collapse = source.border_collapse(),
        "border-spacing" => style.rare_layout_mut().border_spacing = source.border_spacing(),
        "table-layout" => style.rare_layout_mut().table_layout = source.table_layout(),
        "caption-side" => style.rare_layout_mut().caption_side = source.caption_side(),
        "resize" => style.rare_layout_mut().resize = source.resize(),
        _ => return false,
    }
    true
}
