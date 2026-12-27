//! Box model, sizing, borders, margins, padding, and display properties.

use crate::computed::style::ComputedStyle;
use crate::values::{
    BorderCollapse, BorderStyle, BoxDecorationBreak, Clear, CornerShape, Display, Float, Length,
    Overflow, Value, Visibility,
};

/// Parses a border-style keyword or value.
pub(crate) fn parse_border_style_value(val: &Value) -> Option<BorderStyle> {
    match val {
        Value::BorderStyle(s) => Some(*s),
        Value::Keyword(k) => match k.to_ascii_lowercase().as_str() {
            "none" => Some(BorderStyle::None),
            "hidden" => Some(BorderStyle::Hidden),
            "solid" => Some(BorderStyle::Solid),
            "dashed" => Some(BorderStyle::Dashed),
            "dotted" => Some(BorderStyle::Dotted),
            "double" => Some(BorderStyle::Double),
            "groove" => Some(BorderStyle::Groove),
            "ridge" => Some(BorderStyle::Ridge),
            "inset" => Some(BorderStyle::Inset),
            "outset" => Some(BorderStyle::Outset),
            _ => None,
        },
        Value::Display(Display::None) => Some(BorderStyle::None),
        _ => None,
    }
}

fn parse_corner_shape_val(val: &Value) -> Option<CornerShape> {
    match val {
        Value::CornerShape(cs) => Some(*cs),
        Value::Keyword(k) | Value::String(k) => CornerShape::parse(k),
        _ => None,
    }
}

#[inline]
fn snap_line_width(w: f32) -> f32 {
    if w <= 0.0 {
        0.0
    } else if w < 1.0 {
        1.0
    } else {
        w.floor()
    }
}

#[inline]
fn snap_outline_offset(val: f32) -> f32 {
    let sign = if val < 0.0 { -1.0 } else { 1.0 };
    let mag = val.abs();
    if mag == 0.0 {
        0.0
    } else if mag < 1.0 {
        sign * 1.0
    } else {
        sign * mag.floor()
    }
}

/// Applies box-model, dimension, margin, padding, border geometry, and display properties.
pub(crate) fn apply_box_model_property(style: &mut ComputedStyle, prop: &str, val: &Value) -> bool {
    match prop {
        "display" => match val {
            Value::Display(d) => style.display = *d,
            Value::Keyword(k) => match k.as_str() {
                "block" => style.display = Display::Block,
                "inline" => style.display = Display::Inline,
                "inline-block" => style.display = Display::InlineBlock,
                "flex" => style.display = Display::Flex,
                "inline-flex" => style.display = Display::InlineFlex,
                "grid" => style.display = Display::Grid,
                "inline-grid" | "inline grid" | "grid inline" => {
                    style.display = Display::InlineGrid
                }
                "grid-lanes" => style.display = Display::GridLanes,
                "inline grid-lanes" | "grid-lanes inline" => {
                    style.display = Display::InlineGridLanes
                }
                "flow-root" => style.display = Display::FlowRoot,
                "contents" => style.display = Display::Contents,
                "table" => style.display = Display::Table,
                "inline-table" => style.display = Display::InlineTable,
                "table-row" => style.display = Display::TableRow,
                "table-cell" => style.display = Display::TableCell,
                "table-caption" => style.display = Display::TableCaption,
                "list-item" => style.display = Display::ListItem,
                "ruby" => style.display = Display::Ruby,
                "ruby-base" => style.display = Display::RubyBase,
                "ruby-text" => style.display = Display::RubyText,
                "none" => style.display = Display::None,
                _ => {}
            },
            _ => {}
        },
        "position" => {
            if let Value::Position(p) = val {
                style.position = *p;
            }
        }
        "float" => {
            if let Value::Float(f) = val {
                style.float = *f;
            }
        }
        "clear" => match val {
            Value::Clear(c) => style.clear = *c,
            Value::Float(Float::Left) => style.clear = Clear::Left,
            Value::Float(Float::Right) => style.clear = Clear::Right,
            Value::Keyword(k) => match k.to_ascii_lowercase().as_str() {
                "left" => style.clear = Clear::Left,
                "right" => style.clear = Clear::Right,
                "both" => style.clear = Clear::Both,
                "none" => style.clear = Clear::None,
                _ => {}
            },
            _ => {}
        },

        // Dimensions
        "width" => match val {
            Value::Length(l) => style.width = *l,
            Value::AlignItems(crate::values::AlignItems::Stretch) => style.width = Length::Stretch,
            Value::Keyword(k) => match k.to_ascii_lowercase().as_str() {
                "auto" => style.width = Length::Auto,
                "content" => style.width = Length::Content,
                "min-content" => style.width = Length::MinContent,
                "max-content" => style.width = Length::MaxContent,
                "fit-content" => style.width = Length::FitContent,
                "stretch" | "-webkit-fill-available" => style.width = Length::Stretch,
                _ => {}
            },
            _ => {}
        },
        "height" => match val {
            Value::Length(l) => style.height = *l,
            Value::AlignItems(crate::values::AlignItems::Stretch) => style.height = Length::Stretch,
            Value::Keyword(k) => match k.to_ascii_lowercase().as_str() {
                "auto" => style.height = Length::Auto,
                "content" => style.height = Length::Content,
                "min-content" => style.height = Length::MinContent,
                "max-content" => style.height = Length::MaxContent,
                "fit-content" => style.height = Length::FitContent,
                "stretch" | "-webkit-fill-available" => style.height = Length::Stretch,
                _ => {}
            },
            _ => {}
        },
        "min-width" => match val {
            Value::Length(l) => style.min_width = *l,
            Value::AlignItems(crate::values::AlignItems::Stretch) => {
                style.min_width = Length::Stretch
            }
            Value::Keyword(k) => match k.to_ascii_lowercase().as_str() {
                "auto" => style.min_width = Length::Auto,
                "content" => style.min_width = Length::Content,
                "min-content" => style.min_width = Length::MinContent,
                "max-content" => style.min_width = Length::MaxContent,
                "fit-content" => style.min_width = Length::FitContent,
                "stretch" | "-webkit-fill-available" => style.min_width = Length::Stretch,
                _ => {}
            },
            _ => {}
        },
        "max-width" => match val {
            Value::Length(l) => style.max_width = *l,
            Value::AlignItems(crate::values::AlignItems::Stretch) => {
                style.max_width = Length::Stretch
            }
            Value::Keyword(k) => match k.to_ascii_lowercase().as_str() {
                "auto" => style.max_width = Length::Auto,
                "content" => style.max_width = Length::Content,
                "min-content" => style.max_width = Length::MinContent,
                "max-content" => style.max_width = Length::MaxContent,
                "fit-content" => style.max_width = Length::FitContent,
                "stretch" | "-webkit-fill-available" => style.max_width = Length::Stretch,
                _ => {}
            },
            _ => {}
        },
        "min-height" => match val {
            Value::Length(l) => style.min_height = *l,
            Value::AlignItems(crate::values::AlignItems::Stretch) => {
                style.min_height = Length::Stretch
            }
            Value::Keyword(k) => match k.to_ascii_lowercase().as_str() {
                "auto" => style.min_height = Length::Auto,
                "content" => style.min_height = Length::Content,
                "min-content" => style.min_height = Length::MinContent,
                "max-content" => style.min_height = Length::MaxContent,
                "fit-content" => style.min_height = Length::FitContent,
                "stretch" | "-webkit-fill-available" => style.min_height = Length::Stretch,
                _ => {}
            },
            _ => {}
        },
        "max-height" => match val {
            Value::Length(l) => style.max_height = *l,
            Value::AlignItems(crate::values::AlignItems::Stretch) => {
                style.max_height = Length::Stretch
            }
            Value::Keyword(k) => match k.to_ascii_lowercase().as_str() {
                "auto" => style.max_height = Length::Auto,
                "content" => style.max_height = Length::Content,
                "min-content" => style.max_height = Length::MinContent,
                "max-content" => style.max_height = Length::MaxContent,
                "fit-content" => style.max_height = Length::FitContent,
                "stretch" | "-webkit-fill-available" => style.max_height = Length::Stretch,
                _ => {}
            },
            _ => {}
        },
        "inline-size" => {
            let parsed_len = match val {
                Value::Length(l) => Some(*l),
                Value::Keyword(k) => match k.to_ascii_lowercase().as_str() {
                    "auto" => Some(Length::Auto),
                    "content" => Some(Length::Content),
                    "min-content" => Some(Length::MinContent),
                    "max-content" => Some(Length::MaxContent),
                    "fit-content" => Some(Length::FitContent),
                    _ => None,
                },
                _ => None,
            };
            if let Some(l) = parsed_len {
                if style.writing_mode.is_vertical() {
                    style.height = l;
                } else {
                    style.width = l;
                }
            }
        }
        "block-size" => {
            let parsed_len = match val {
                Value::Length(l) => Some(*l),
                Value::Keyword(k) => match k.to_ascii_lowercase().as_str() {
                    "auto" => Some(Length::Auto),
                    "content" => Some(Length::Content),
                    "min-content" => Some(Length::MinContent),
                    "max-content" => Some(Length::MaxContent),
                    "fit-content" => Some(Length::FitContent),
                    _ => None,
                },
                _ => None,
            };
            if let Some(l) = parsed_len {
                if style.writing_mode.is_vertical() {
                    style.width = l;
                } else {
                    style.height = l;
                }
            }
        }
        "min-inline-size" => {
            let parsed_len = match val {
                Value::Length(l) => Some(*l),
                Value::Keyword(k) => match k.to_ascii_lowercase().as_str() {
                    "auto" => Some(Length::Auto),
                    "content" => Some(Length::Content),
                    "min-content" => Some(Length::MinContent),
                    "max-content" => Some(Length::MaxContent),
                    "fit-content" => Some(Length::FitContent),
                    _ => None,
                },
                _ => None,
            };
            if let Some(l) = parsed_len {
                if style.writing_mode.is_vertical() {
                    style.min_height = l;
                } else {
                    style.min_width = l;
                }
            }
        }
        "max-inline-size" => {
            let parsed_len = match val {
                Value::Length(l) => Some(*l),
                Value::Keyword(k) => match k.to_ascii_lowercase().as_str() {
                    "auto" => Some(Length::Auto),
                    "content" => Some(Length::Content),
                    "min-content" => Some(Length::MinContent),
                    "max-content" => Some(Length::MaxContent),
                    "fit-content" => Some(Length::FitContent),
                    _ => None,
                },
                _ => None,
            };
            if let Some(l) = parsed_len {
                if style.writing_mode.is_vertical() {
                    style.max_height = l;
                } else {
                    style.max_width = l;
                }
            }
        }
        "min-block-size" => {
            let parsed_len = match val {
                Value::Length(l) => Some(*l),
                Value::Keyword(k) => match k.to_ascii_lowercase().as_str() {
                    "auto" => Some(Length::Auto),
                    "content" => Some(Length::Content),
                    "min-content" => Some(Length::MinContent),
                    "max-content" => Some(Length::MaxContent),
                    "fit-content" => Some(Length::FitContent),
                    _ => None,
                },
                _ => None,
            };
            if let Some(l) = parsed_len {
                if style.writing_mode.is_vertical() {
                    style.min_width = l;
                } else {
                    style.min_height = l;
                }
            }
        }
        "max-block-size" => {
            let parsed_len = match val {
                Value::Length(l) => Some(*l),
                Value::Keyword(k) => match k.to_ascii_lowercase().as_str() {
                    "auto" => Some(Length::Auto),
                    "content" => Some(Length::Content),
                    "min-content" => Some(Length::MinContent),
                    "max-content" => Some(Length::MaxContent),
                    "fit-content" => Some(Length::FitContent),
                    _ => None,
                },
                _ => None,
            };
            if let Some(l) = parsed_len {
                if style.writing_mode.is_vertical() {
                    style.max_width = l;
                } else {
                    style.max_height = l;
                }
            }
        }
        "aspect-ratio" => match val {
            Value::Number(n) if *n > 0.0 => style.rare_box_mut().aspect_ratio = Some(*n),
            Value::Keyword(k) if k.eq_ignore_ascii_case("auto") => {
                style.rare_box_mut().aspect_ratio = None
            }
            _ => {}
        },

        // Margins
        "margin-top" => {
            if let Value::Length(l) = val {
                style.margin_top = *l;
            }
        }
        "margin-right" => {
            if let Value::Length(l) = val {
                style.margin_right = *l;
            }
        }
        "margin-bottom" => {
            if let Value::Length(l) = val {
                style.margin_bottom = *l;
            }
        }
        "margin-left" => {
            if let Value::Length(l) = val {
                style.margin_left = *l;
            }
        }
        "margin-block-start" => {
            if let Value::Length(l) = val {
                match style.writing_mode {
                    crate::values::WritingMode::HorizontalTb => style.margin_top = *l,
                    crate::values::WritingMode::VerticalRl
                    | crate::values::WritingMode::SidewaysRl => style.margin_right = *l,
                    crate::values::WritingMode::VerticalLr
                    | crate::values::WritingMode::SidewaysLr => style.margin_left = *l,
                }
            }
        }
        "margin-block-end" => {
            if let Value::Length(l) = val {
                match style.writing_mode {
                    crate::values::WritingMode::HorizontalTb => style.margin_bottom = *l,
                    crate::values::WritingMode::VerticalRl
                    | crate::values::WritingMode::SidewaysRl => style.margin_left = *l,
                    crate::values::WritingMode::VerticalLr
                    | crate::values::WritingMode::SidewaysLr => style.margin_right = *l,
                }
            }
        }
        "margin-inline-start" => {
            if let Value::Length(l) = val {
                if style.writing_mode.is_vertical() {
                    if style.direction == crate::values::Direction::Rtl {
                        style.margin_bottom = *l;
                    } else {
                        style.margin_top = *l;
                    }
                } else {
                    if style.direction == crate::values::Direction::Rtl {
                        style.margin_right = *l;
                    } else {
                        style.margin_left = *l;
                    }
                }
            }
        }
        "margin-inline-end" => {
            if let Value::Length(l) = val {
                if style.writing_mode.is_vertical() {
                    if style.direction == crate::values::Direction::Rtl {
                        style.margin_top = *l;
                    } else {
                        style.margin_bottom = *l;
                    }
                } else {
                    if style.direction == crate::values::Direction::Rtl {
                        style.margin_left = *l;
                    } else {
                        style.margin_right = *l;
                    }
                }
            }
        }

        // Padding
        "padding-top" => {
            if let Value::Length(l) = val {
                style.padding_top = *l;
            }
        }
        "padding-right" => {
            if let Value::Length(l) = val {
                style.padding_right = *l;
            }
        }
        "padding-bottom" => {
            if let Value::Length(l) = val {
                style.padding_bottom = *l;
            }
        }
        "padding-left" => {
            if let Value::Length(l) = val {
                style.padding_left = *l;
            }
        }
        "padding-block-start" => {
            if let Value::Length(l) = val {
                match style.writing_mode {
                    crate::values::WritingMode::HorizontalTb => style.padding_top = *l,
                    crate::values::WritingMode::VerticalRl
                    | crate::values::WritingMode::SidewaysRl => style.padding_right = *l,
                    crate::values::WritingMode::VerticalLr
                    | crate::values::WritingMode::SidewaysLr => style.padding_left = *l,
                }
            }
        }
        "padding-block-end" => {
            if let Value::Length(l) = val {
                match style.writing_mode {
                    crate::values::WritingMode::HorizontalTb => style.padding_bottom = *l,
                    crate::values::WritingMode::VerticalRl
                    | crate::values::WritingMode::SidewaysRl => style.padding_left = *l,
                    crate::values::WritingMode::VerticalLr
                    | crate::values::WritingMode::SidewaysLr => style.padding_right = *l,
                }
            }
        }
        "padding-inline-start" => {
            if let Value::Length(l) = val {
                if style.writing_mode.is_vertical() {
                    if style.direction == crate::values::Direction::Rtl {
                        style.padding_bottom = *l;
                    } else {
                        style.padding_top = *l;
                    }
                } else {
                    if style.direction == crate::values::Direction::Rtl {
                        style.padding_right = *l;
                    } else {
                        style.padding_left = *l;
                    }
                }
            }
        }
        "padding-inline-end" => {
            if let Value::Length(l) = val {
                if style.writing_mode.is_vertical() {
                    if style.direction == crate::values::Direction::Rtl {
                        style.padding_top = *l;
                    } else {
                        style.padding_bottom = *l;
                    }
                } else {
                    if style.direction == crate::values::Direction::Rtl {
                        style.padding_left = *l;
                    } else {
                        style.padding_right = *l;
                    }
                }
            }
        }

        // Border widths
        "border-top-width" => {
            if let Value::Length(l) = val {
                let px = l.to_px(style.font_size, 16.0, 100.0);
                style.border_top_width = snap_line_width(px);
            } else if let Value::Number(n) = val {
                style.border_top_width = snap_line_width(*n);
            }
        }
        "border-right-width" => {
            if let Value::Length(l) = val {
                let px = l.to_px(style.font_size, 16.0, 100.0);
                style.border_right_width = snap_line_width(px);
            } else if let Value::Number(n) = val {
                style.border_right_width = snap_line_width(*n);
            }
        }
        "border-bottom-width" => {
            if let Value::Length(l) = val {
                let px = l.to_px(style.font_size, 16.0, 100.0);
                style.border_bottom_width = snap_line_width(px);
            } else if let Value::Number(n) = val {
                style.border_bottom_width = snap_line_width(*n);
            }
        }
        "border-left-width" => {
            if let Value::Length(l) = val {
                let px = l.to_px(style.font_size, 16.0, 100.0);
                style.border_left_width = snap_line_width(px);
            } else if let Value::Number(n) = val {
                style.border_left_width = snap_line_width(*n);
            }
        }

        // Border styles
        "border-top-style" => {
            if let Some(s) = parse_border_style_value(val) {
                style.border_top_style = s;
            }
        }
        "border-right-style" => {
            if let Some(s) = parse_border_style_value(val) {
                style.border_right_style = s;
            }
        }
        "border-bottom-style" => {
            if let Some(s) = parse_border_style_value(val) {
                style.border_bottom_style = s;
            }
        }
        "border-left-style" => {
            if let Some(s) = parse_border_style_value(val) {
                style.border_left_style = s;
            }
        }

        // Border radius
        "border-top-left-radius" => match val {
            Value::Length(len) => {
                let (_, vp_h) = crate::values::get_current_viewport();
                style.border_top_left_radius_len = *len;
                style.border_top_left_radius = len
                    .to_px_with_viewport(style.font_size, style.root_font_size, 0.0, vp_h)
                    .max(0.0);
            }
            Value::Percentage(pct) => {
                style.border_top_left_radius_len = Length::Percent((*pct).max(0.0));
                style.border_top_left_radius = 0.0;
            }
            Value::Number(n) => {
                style.border_top_left_radius_len = Length::Px((*n).max(0.0));
                style.border_top_left_radius = (*n).max(0.0);
            }
            _ => {}
        },
        "border-top-right-radius" => match val {
            Value::Length(len) => {
                let (_, vp_h) = crate::values::get_current_viewport();
                style.border_top_right_radius_len = *len;
                style.border_top_right_radius = len
                    .to_px_with_viewport(style.font_size, style.root_font_size, 0.0, vp_h)
                    .max(0.0);
            }
            Value::Percentage(pct) => {
                style.border_top_right_radius_len = Length::Percent((*pct).max(0.0));
                style.border_top_right_radius = 0.0;
            }
            Value::Number(n) => {
                style.border_top_right_radius_len = Length::Px((*n).max(0.0));
                style.border_top_right_radius = (*n).max(0.0);
            }
            _ => {}
        },
        "border-bottom-right-radius" => match val {
            Value::Length(len) => {
                let (_, vp_h) = crate::values::get_current_viewport();
                style.border_bottom_right_radius_len = *len;
                style.border_bottom_right_radius = len
                    .to_px_with_viewport(style.font_size, style.root_font_size, 0.0, vp_h)
                    .max(0.0);
            }
            Value::Percentage(pct) => {
                style.border_bottom_right_radius_len = Length::Percent((*pct).max(0.0));
                style.border_bottom_right_radius = 0.0;
            }
            Value::Number(n) => {
                style.border_bottom_right_radius_len = Length::Px((*n).max(0.0));
                style.border_bottom_right_radius = (*n).max(0.0);
            }
            _ => {}
        },
        "border-bottom-left-radius" => match val {
            Value::Length(len) => {
                let (_, vp_h) = crate::values::get_current_viewport();
                style.border_bottom_left_radius_len = *len;
                style.border_bottom_left_radius = len
                    .to_px_with_viewport(style.font_size, style.root_font_size, 0.0, vp_h)
                    .max(0.0);
            }
            Value::Percentage(pct) => {
                style.border_bottom_left_radius_len = Length::Percent((*pct).max(0.0));
                style.border_bottom_left_radius = 0.0;
            }
            Value::Number(n) => {
                style.border_bottom_left_radius_len = Length::Px((*n).max(0.0));
                style.border_bottom_left_radius = (*n).max(0.0);
            }
            _ => {}
        },
        "corner-top-left-shape" => {
            if let Some(cs) = parse_corner_shape_val(val) {
                style.rare_box_mut().corner_shape[0] = cs;
            }
        }
        "corner-top-right-shape" => {
            if let Some(cs) = parse_corner_shape_val(val) {
                style.rare_box_mut().corner_shape[1] = cs;
            }
        }
        "corner-bottom-right-shape" => {
            if let Some(cs) = parse_corner_shape_val(val) {
                style.rare_box_mut().corner_shape[2] = cs;
            }
        }
        "corner-bottom-left-shape" => {
            if let Some(cs) = parse_corner_shape_val(val) {
                style.rare_box_mut().corner_shape[3] = cs;
            }
        }
        "border-shape" => match val {
            Value::BorderShape(bs) => {
                style.rare_box_mut().border_shape = Some((**bs).clone());
            }
            Value::Keyword(k) if k.eq_ignore_ascii_case("none") => {
                if let Some(rare) = &mut style.rare_box {
                    std::sync::Arc::make_mut(rare).border_shape = None;
                }
            }
            _ => {}
        },
        "box-decoration-break" => match val {
            Value::BoxDecorationBreak(bdb) => {
                style.rare_box_mut().box_decoration_break = *bdb;
            }
            Value::Keyword(k) | Value::String(k) => {
                if let Some(bdb) = BoxDecorationBreak::parse(k) {
                    style.rare_box_mut().box_decoration_break = bdb;
                }
            }
            _ => {}
        },

        // Positioning offsets
        "top" => {
            if let Value::Length(l) = val {
                style.top = *l;
            }
        }
        "right" => {
            if let Value::Length(l) = val {
                style.right = *l;
            }
        }
        "bottom" => {
            if let Value::Length(l) = val {
                style.bottom = *l;
            }
        }
        "left" => {
            if let Value::Length(l) = val {
                style.left = *l;
            }
        }
        "inset-block-start" => {
            if let Value::Length(l) = val {
                style.rare_layout_mut().inset_block_start = Some(*l);
            }
        }
        "inset-block-end" => {
            if let Value::Length(l) = val {
                style.rare_layout_mut().inset_block_end = Some(*l);
            }
        }
        "inset-inline-start" => {
            if let Value::Length(l) = val {
                style.rare_layout_mut().inset_inline_start = Some(*l);
            }
        }
        "inset-inline-end" => {
            if let Value::Length(l) = val {
                style.rare_layout_mut().inset_inline_end = Some(*l);
            }
        }

        "box-sizing" => {
            if let Value::BoxSizing(bs) = val {
                style.box_sizing = *bs;
            }
        }

        // Visual formatting properties
        "overflow" => match val {
            Value::Overflow(o) => {
                style.overflow_x = *o;
                style.overflow_y = *o;
            }
            Value::Keyword(k) => match k.as_str() {
                "visible" => {
                    style.overflow_x = Overflow::Visible;
                    style.overflow_y = Overflow::Visible;
                }
                "hidden" => {
                    style.overflow_x = Overflow::Hidden;
                    style.overflow_y = Overflow::Hidden;
                }
                "scroll" => {
                    style.overflow_x = Overflow::Scroll;
                    style.overflow_y = Overflow::Scroll;
                }
                "auto" => {
                    style.overflow_x = Overflow::Auto;
                    style.overflow_y = Overflow::Auto;
                }
                "clip" => {
                    style.overflow_x = Overflow::Clip;
                    style.overflow_y = Overflow::Clip;
                }
                _ => {}
            },
            _ => {}
        },
        "overflow-x" => match val {
            Value::Overflow(o) => style.overflow_x = *o,
            Value::Length(Length::Auto) => style.overflow_x = Overflow::Auto,
            Value::Visibility(Visibility::Hidden) => style.overflow_x = Overflow::Hidden,
            Value::Visibility(Visibility::Visible) => style.overflow_x = Overflow::Visible,
            Value::Keyword(k) => match k.as_str() {
                "visible" => style.overflow_x = Overflow::Visible,
                "hidden" => style.overflow_x = Overflow::Hidden,
                "scroll" => style.overflow_x = Overflow::Scroll,
                "auto" => style.overflow_x = Overflow::Auto,
                "clip" => style.overflow_x = Overflow::Clip,
                _ => {}
            },
            _ => {}
        },
        "overflow-y" => match val {
            Value::Overflow(o) => style.overflow_y = *o,
            Value::Length(Length::Auto) => style.overflow_y = Overflow::Auto,
            Value::Visibility(Visibility::Hidden) => style.overflow_y = Overflow::Hidden,
            Value::Visibility(Visibility::Visible) => style.overflow_y = Overflow::Visible,
            Value::Keyword(k) => match k.as_str() {
                "visible" => style.overflow_y = Overflow::Visible,
                "hidden" => style.overflow_y = Overflow::Hidden,
                "scroll" => style.overflow_y = Overflow::Scroll,
                "auto" => style.overflow_y = Overflow::Auto,
                "clip" => style.overflow_y = Overflow::Clip,
                _ => {}
            },
            _ => {}
        },
        "visibility" => match val {
            Value::Visibility(v) => style.visibility = *v,
            Value::BorderCollapse(BorderCollapse::Collapse) => {
                style.visibility = Visibility::Collapse
            }
            Value::Overflow(Overflow::Hidden) => style.visibility = Visibility::Hidden,
            Value::Overflow(Overflow::Visible) => style.visibility = Visibility::Visible,
            Value::Keyword(k) => match k.as_str() {
                "visible" => style.visibility = Visibility::Visible,
                "hidden" => style.visibility = Visibility::Hidden,
                "collapse" => style.visibility = Visibility::Collapse,
                _ => {}
            },
            _ => {}
        },
        "margin-trim" => match val {
            Value::Keyword(k) | Value::String(k) => {
                let parts: Vec<&str> = k.split_whitespace().collect();
                style.rare_layout_mut().margin_trim = normalize_margin_trim_tokens(&parts);
            }
            Value::Display(Display::Block) => {
                style.rare_layout_mut().margin_trim = "block".to_string();
            }
            Value::Display(Display::Inline) => {
                style.rare_layout_mut().margin_trim = "inline".to_string();
            }
            Value::List(list) => {
                let parts: Vec<String> = list
                    .iter()
                    .filter_map(|v| match v {
                        Value::Keyword(k) | Value::String(k) => Some(k.clone()),
                        Value::Display(Display::Block) => Some("block".to_string()),
                        Value::Display(Display::Inline) => Some("inline".to_string()),
                        _ => None,
                    })
                    .collect();
                let str_parts: Vec<&str> = parts.iter().map(|s| s.as_str()).collect();
                style.rare_layout_mut().margin_trim = normalize_margin_trim_tokens(&str_parts);
            }
            _ => {}
        },
        "opacity" => match val {
            Value::Number(n) => style.opacity = (*n).clamp(0.0, 1.0),
            Value::Percentage(pct) => style.opacity = (*pct / 100.0).clamp(0.0, 1.0),
            Value::Length(Length::Px(px)) => style.opacity = (*px).clamp(0.0, 1.0),
            Value::Length(Length::Percent(pct)) => style.opacity = (*pct / 100.0).clamp(0.0, 1.0),
            _ => {}
        },

        "outline-width" => {
            let px = match val {
                Value::Length(len) => len.to_px(style.font_size, 16.0, 0.0),
                Value::Number(n) => *n,
                Value::Keyword(k) => match k.as_str() {
                    "thin" => 1.0,
                    "medium" => 3.0,
                    "thick" => 5.0,
                    _ => 0.0,
                },
                _ => 0.0,
            };
            style.rare_layout_mut().outline_width = snap_line_width(px);
        }
        "outline-style" => {
            if matches!(
                val,
                Value::Length(Length::Auto) | Value::BorderStyle(BorderStyle::Auto)
            ) || matches!(val, Value::Keyword(k) if k.eq_ignore_ascii_case("auto"))
            {
                style.rare_layout_mut().outline_style = BorderStyle::Auto;
                return true;
            }
            if let Some(bs) = parse_border_style_value(val) {
                style.rare_layout_mut().outline_style = bs;
            }
        }
        "outline-offset" => {
            let px = if let Value::Length(len) = val {
                len.to_px(style.font_size, 16.0, 0.0)
            } else if let Value::Number(n) = val {
                *n
            } else {
                0.0
            };
            style.rare_layout_mut().outline_offset = snap_outline_offset(px);
        }
        _ => return false,
    }
    true
}

fn normalize_margin_trim_tokens(tokens: &[&str]) -> String {
    let has_b = tokens.contains(&"block");
    let has_i = tokens.contains(&"inline");
    let has_bs = tokens.contains(&"block-start");
    let has_be = tokens.contains(&"block-end");
    let has_is = tokens.contains(&"inline-start");
    let has_ie = tokens.contains(&"inline-end");

    let eff_block = has_b || (has_bs && has_be);
    let eff_inline = has_i || (has_is && has_ie);

    if eff_block && eff_inline {
        "block inline".to_string()
    } else if eff_block {
        let mut parts = vec!["block"];
        if has_is && !eff_inline {
            parts.push("inline-start");
        }
        if has_ie && !eff_inline {
            parts.push("inline-end");
        }
        parts.join(" ")
    } else if eff_inline {
        let mut parts = Vec::new();
        if has_bs && !eff_block {
            parts.push("block-start");
        }
        if has_be && !eff_block {
            parts.push("block-end");
        }
        parts.push("inline");
        parts.join(" ")
    } else {
        let mut parts = Vec::new();
        if has_bs {
            parts.push("block-start");
        }
        if has_is {
            parts.push("inline-start");
        }
        if has_be {
            parts.push("block-end");
        }
        if has_ie {
            parts.push("inline-end");
        }
        if parts.is_empty() {
            if tokens.len() == 1 && tokens[0] == "none" {
                "none".to_string()
            } else {
                tokens.join(" ")
            }
        } else {
            parts.join(" ")
        }
    }
}
