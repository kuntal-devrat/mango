use std::collections::HashMap;

use mango_core::Rect;
use mango_css::values::{
    BoxSizing, Clear, Display, Float, Length, Overflow, Position, WritingMode,
};
use mango_paint::{FontFamily, FontWeight};

use crate::box_model::BoxType;
use crate::box_tree::LayoutBox;
use crate::dimensions::Dimensions;
use crate::float::FloatContext;

use super::item::layout_flex_item;

pub(crate) fn form_control_intrinsic_height(child: &LayoutBox) -> Option<f32> {
    match child.tag_name.as_deref() {
        Some("select") => {
            let is_multiple = child.get_attribute("_mango_is_multiple") == Some("true")
                || child.get_attribute("multiple").is_some();
            let size_attr = child
                .get_attribute("size")
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(if is_multiple { 4 } else { 1 });
            if is_multiple || size_attr > 1 {
                Some(size_attr.max(3) as f32 * 18.0 + 8.0)
            } else {
                Some(24.0)
            }
        }
        Some("textarea") => Some(64.0),
        Some("input") => {
            let itype = child.get_attribute("type").unwrap_or("text");
            if itype == "checkbox" || itype == "radio" {
                Some(16.0)
            } else {
                Some(24.0)
            }
        }
        Some("button") => Some(24.0),
        _ => None,
    }
}

pub fn resolve_item_main_size(
    child: &mut LayoutBox,
    is_row: bool,
    content_width: f32,
    container_height: f32,
    c_fs: f32,
    c_root_fs: f32,
    pad_main: f32,
    border_main: f32,
    margin_main: f32,
    pad_cross: f32,
    border_cross: f32,
    margin_cross: f32,
) -> (f32, bool) {
    let child_style = child.style_arc();
    let basis = &child_style.flex_basis();
    let is_basis_auto = basis.is_auto();
    let is_basis_content = matches!(basis, Length::Content)
        || basis.is_content()
        || (is_basis_auto
            && (if is_row {
                child_style.width == Length::Auto
            } else {
                child_style.height == Length::Auto
            }));
    let is_basis_min_content = matches!(basis, Length::MinContent);
    let is_basis_max_content = matches!(basis, Length::MaxContent);
    let is_basis_fit_content = matches!(basis, Length::FitContent);

    let mut is_main_explicit = false;
    let aspect_ratio = if child.get_attribute("_mango_no_aspect_ratio").is_some() {
        None
    } else {
        child_style
            .aspect_ratio()
            .filter(|&r| r > 0.0)
            .or_else(|| match &child.box_type {
                BoxType::ReplacedElement {
                    intrinsic_width,
                    intrinsic_height,
                    ..
                }
                | BoxType::IFrame {
                    intrinsic_width,
                    intrinsic_height,
                    ..
                }
                | BoxType::Video {
                    intrinsic_width,
                    intrinsic_height,
                    ..
                }
                | BoxType::Audio {
                    intrinsic_width,
                    intrinsic_height,
                    ..
                }
                | BoxType::Canvas {
                    intrinsic_width,
                    intrinsic_height,
                    ..
                } if *intrinsic_height > 0.0 => Some(*intrinsic_width / *intrinsic_height),
                _ => None,
            })
    };

    let explicit_main = if is_row {
        let aspect_w = if let Some(ratio) = aspect_ratio {
            if child_style.width == Length::Auto || is_basis_content {
                if child_style.height != Length::Auto
                    && !matches!(child_style.height, Length::Percent(_))
                    || (matches!(child_style.height, Length::Percent(_)) && container_height > 0.0)
                {
                    let h = child_style.height.to_px_with_viewport(
                        c_fs,
                        c_root_fs,
                        container_height,
                        container_height,
                    );
                    Some((h * ratio).max(0.0))
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };

        if let Some(w) = aspect_w {
            w
        } else if is_basis_min_content {
            let mut memo = HashMap::new();
            let (c_min, _) = crate::table_flow::measure_box_intrinsic_widths(
                child,
                c_fs,
                FontWeight::Regular,
                FontFamily::SansSerif,
                &mut memo,
            );
            (c_min - pad_main - border_main - margin_main.max(0.0)).max(0.0)
        } else if is_basis_max_content || is_basis_content {
            let mut memo = HashMap::new();
            let (_, c_max) = if is_basis_content {
                crate::table_flow::measure_box_content_intrinsic_widths(
                    child,
                    c_fs,
                    FontWeight::Regular,
                    FontFamily::SansSerif,
                    &mut memo,
                )
            } else {
                crate::table_flow::measure_box_intrinsic_widths(
                    child,
                    c_fs,
                    FontWeight::Regular,
                    FontFamily::SansSerif,
                    &mut memo,
                )
            };
            (c_max - pad_main - border_main - margin_main.max(0.0)).max(0.0)
        } else if is_basis_fit_content {
            let mut memo = HashMap::new();
            let (c_min, c_max) = crate::table_flow::measure_box_intrinsic_widths(
                child,
                c_fs,
                FontWeight::Regular,
                FontFamily::SansSerif,
                &mut memo,
            );
            let fit = content_width.min(c_max).max(c_min);
            (fit - pad_main - border_main - margin_main.max(0.0)).max(0.0)
        } else if !is_basis_auto {
            is_main_explicit = true;
            basis.to_px_with_viewport(c_fs, c_root_fs, content_width, container_height)
        } else if matches!(child_style.width, Length::MinContent) {
            let mut memo = HashMap::new();
            let (c_min, _) = crate::table_flow::measure_box_intrinsic_widths(
                child,
                c_fs,
                FontWeight::Regular,
                FontFamily::SansSerif,
                &mut memo,
            );
            (c_min - pad_main - border_main - margin_main.max(0.0)).max(0.0)
        } else if matches!(child_style.width, Length::MaxContent | Length::Content) {
            let mut memo = HashMap::new();
            let (_, c_max) = crate::table_flow::measure_box_intrinsic_widths(
                child,
                c_fs,
                FontWeight::Regular,
                FontFamily::SansSerif,
                &mut memo,
            );
            (c_max - pad_main - border_main - margin_main.max(0.0)).max(0.0)
        } else if matches!(child_style.width, Length::FitContent) {
            let mut memo = HashMap::new();
            let (c_min, c_max) = crate::table_flow::measure_box_intrinsic_widths(
                child,
                c_fs,
                FontWeight::Regular,
                FontFamily::SansSerif,
                &mut memo,
            );
            let fit = content_width.min(c_max).max(c_min);
            (fit - pad_main - border_main - margin_main.max(0.0)).max(0.0)
        } else if child_style.width != Length::Auto {
            is_main_explicit = true;
            child_style
                .width
                .to_px_with_viewport(c_fs, c_root_fs, content_width, container_height)
        } else if let Some(ratio) = child_style.aspect_ratio()
            && ratio > 0.0
            && child_style.height != Length::Auto
        {
            let h = child_style.height.to_px_with_viewport(
                c_fs,
                c_root_fs,
                container_height,
                container_height,
            );
            (h * ratio).max(0.0)
        } else {
            match &child.box_type {
                BoxType::ReplacedElement {
                    intrinsic_width,
                    intrinsic_height,
                    ..
                }
                | BoxType::IFrame {
                    intrinsic_width,
                    intrinsic_height,
                    ..
                }
                | BoxType::Video {
                    intrinsic_width,
                    intrinsic_height,
                    ..
                }
                | BoxType::Audio {
                    intrinsic_width,
                    intrinsic_height,
                    ..
                }
                | BoxType::Canvas {
                    intrinsic_width,
                    intrinsic_height,
                    ..
                } => {
                    if !is_basis_content
                        && child_style.height != Length::Auto
                        && *intrinsic_height > 0.0
                    {
                        let ratio = if let Some(r) = child_style.aspect_ratio()
                            && r > 0.0
                        {
                            r
                        } else {
                            *intrinsic_width / *intrinsic_height
                        };
                        let h = child_style.height.to_px_with_viewport(
                            c_fs,
                            c_root_fs,
                            container_height,
                            container_height,
                        );
                        (h * ratio).max(0.0)
                    } else {
                        *intrinsic_width
                    }
                }
                _ => {
                    let is_table = child.tag_name.as_deref() == Some("table")
                        || matches!(child_style.display, mango_css::values::Display::Table);
                    if is_table {
                        let mut memo = HashMap::new();
                        let (_, c_max) = crate::table_flow::measure_box_content_intrinsic_widths(
                            child,
                            c_fs,
                            FontWeight::Regular,
                            FontFamily::SansSerif,
                            &mut memo,
                        );
                        (c_max - pad_main - border_main - margin_main.max(0.0)).max(0.0)
                    } else {
                        crate::block_flow::calculate_shrink_to_fit_width(child, content_width)
                    }
                }
            }
        }
    } else if let Some(h) = if let Some(ratio) = aspect_ratio {
        if child_style.height == Length::Auto || is_basis_content {
            if child_style.width != Length::Auto && !matches!(child_style.width, Length::Percent(_))
                || (matches!(child_style.width, Length::Percent(_)) && content_width > 0.0)
            {
                let w = child_style.width.to_px_with_viewport(
                    c_fs,
                    c_root_fs,
                    content_width,
                    container_height,
                );
                Some((w / ratio).max(0.0))
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    } {
        h
    } else if is_basis_min_content || is_basis_max_content || is_basis_fit_content {
        0.0
    } else if !is_basis_auto && !is_basis_content {
        is_main_explicit = true;
        basis.to_px_with_viewport(c_fs, c_root_fs, container_height, container_height)
    } else if !is_basis_content
        && child_style.height != Length::Auto
        && !matches!(
            child_style.height,
            Length::MinContent | Length::MaxContent | Length::FitContent | Length::Content
        )
    {
        is_main_explicit = true;
        child_style
            .height
            .to_px_with_viewport(c_fs, c_root_fs, container_height, container_height)
    } else if let Some(ratio) = child_style.aspect_ratio()
        && ratio > 0.0
        && child_style.width != Length::Auto
    {
        let w =
            child_style
                .width
                .to_px_with_viewport(c_fs, c_root_fs, content_width, container_height);
        (w / ratio).max(0.0)
    } else {
        match &child.box_type {
            BoxType::ReplacedElement {
                intrinsic_width,
                intrinsic_height,
                ..
            }
            | BoxType::IFrame {
                intrinsic_width,
                intrinsic_height,
                ..
            }
            | BoxType::Video {
                intrinsic_width,
                intrinsic_height,
                ..
            }
            | BoxType::Audio {
                intrinsic_width,
                intrinsic_height,
                ..
            }
            | BoxType::Canvas {
                intrinsic_width,
                intrinsic_height,
                ..
            } => {
                if child_style.width != Length::Auto && *intrinsic_width > 0.0 {
                    let ratio = if let Some(r) = child_style.aspect_ratio()
                        && r > 0.0
                    {
                        r
                    } else {
                        *intrinsic_width / *intrinsic_height
                    };
                    let w = child_style.width.to_px_with_viewport(
                        c_fs,
                        c_root_fs,
                        content_width,
                        container_height,
                    );
                    (w / ratio).max(0.0)
                } else {
                    *intrinsic_height
                }
            }
            _ => {
                if let Some(fc_h) = form_control_intrinsic_height(child) {
                    fc_h
                } else {
                    let item_w = if child_style.width != Length::Auto {
                        child_style.width.to_px_with_viewport(
                            c_fs,
                            c_root_fs,
                            content_width,
                            container_height,
                        )
                    } else {
                        (content_width - pad_cross - border_cross - margin_cross.max(0.0)).max(0.0)
                    };
                    let orig_style = if is_basis_content {
                        let orig = child.style.clone();
                        if let Some(s) = child.style.as_ref() {
                            let mut new_style = (**s).clone();
                            new_style.height = Length::Auto;
                            child.style = Some(std::sync::Arc::new(new_style));
                        }
                        orig
                    } else {
                        None
                    };
                    child.dimensions.content.size.width = item_w;
                    let item_cb = Dimensions::new(Rect::new(
                        0.0,
                        0.0,
                        item_w + pad_cross + border_cross,
                        0.0,
                    ));
                    let mut item_float_ctx = FloatContext::new();
                    layout_flex_item(child, &item_cb, &mut item_float_ctx, c_fs);
                    let measured_h = child.dimensions.content.size.height;
                    if let Some(orig) = orig_style {
                        child.style = Some(orig);
                    }
                    if child.is_inline() || child.box_type.is_text() {
                        measured_h.max(c_fs * 1.3)
                    } else {
                        measured_h
                    }
                }
            }
        }
    };

    (explicit_main, is_main_explicit)
}

pub(crate) fn measure_flex_child_intrinsic_height_mut(
    child: &mut LayoutBox,
    cross_size: f32,
    c_fs: f32,
    c_root_fs: f32,
    container_height: f32,
) -> f32 {
    let orig_style = if let Some(s) = &child.style {
        if s.min_height != Length::Auto || s.max_height != Length::Auto {
            let mut new_style = (**s).clone();
            new_style.min_height = Length::Auto;
            new_style.max_height = Length::Auto;
            let orig = child.style.clone();
            child.style = Some(std::sync::Arc::new(new_style));
            Some(orig)
        } else {
            None
        }
    } else {
        None
    };

    let item_w = if let Some(s) = child.style.as_ref()
        && s.width != Length::Auto
    {
        s.width
            .to_px_with_viewport(c_fs, c_root_fs, cross_size, container_height)
    } else {
        cross_size
    };
    child.dimensions.content.size.width = item_w;
    let item_cb = Dimensions::new(Rect::new(0.0, 0.0, item_w, 0.0));
    let mut item_float_ctx = FloatContext::new();
    layout_flex_item(child, &item_cb, &mut item_float_ctx, c_fs);
    let h = child.dimensions.content.size.height;

    if let Some(orig) = orig_style {
        child.style = orig;
    }
    h
}

fn resolve_non_pct_block_length(len: &Length, fs: f32, rfs: f32, pct_base: f32) -> Option<f32> {
    if matches!(
        len,
        Length::Auto
            | Length::MinContent
            | Length::MaxContent
            | Length::FitContent
            | Length::Content
    ) || (pct_base == 0.0 && len.has_percent())
    {
        return None;
    }
    let (_, vp_h) = mango_css::get_current_viewport();
    Some(len.to_px_with_viewport(fs, rfs, pct_base, vp_h))
}

fn try_measure_block_auto_height_readonly(
    box_node: &LayoutBox,
    content_w: f32,
    is_bfc_or_strut: bool,
    depth: u8,
) -> Option<f32> {
    if depth > 8 {
        return None;
    }
    if box_node.children.is_empty() {
        return Some(0.0);
    }
    if crate::containment::is_skipping_contents(box_node)
        || crate::containment::is_height_contained(box_node)
    {
        return None;
    }

    if box_node.children.iter().any(|c| c.is_inline()) {
        return crate::inline_flow::measure_inline_children_height_readonly(
            box_node, content_w, 0.0,
        );
    }

    if let Some(s) = box_node.style.as_deref() {
        if s.column_count().is_some()
            || s.column_width().is_some()
            || s.overflow_y == Overflow::Scroll
            || s.overflow_x == Overflow::Scroll
        {
            return None;
        }
    }

    let (_, vp_h) = mango_css::get_current_viewport();
    let mut cursor_y = 0.0f32;
    let mut prev_margin_bottom = 0.0f32;
    let mut seen_in_flow = false;

    for gc in &box_node.children {
        let gs = gc.style.as_deref()?;
        if gs.display == Display::None
            || matches!(gs.position, Position::Absolute | Position::Fixed)
        {
            continue;
        }
        if gs.float != Float::None
            || gs.clear != Clear::None
            || gs.position == Position::Relative
            || !matches!(
                gs.display,
                Display::Block | Display::FlowRoot | Display::ListItem
            )
            || gc.box_type.is_replaced()
            || gc.is_iframe()
            || gc.box_type.is_text()
            || gc.is_inline()
            || matches!(
                gc.tag_name.as_deref(),
                Some(
                    "table"
                        | "tr"
                        | "td"
                        | "th"
                        | "tbody"
                        | "thead"
                        | "tfoot"
                        | "caption"
                        | "colgroup"
                        | "col"
                        | "input"
                        | "button"
                        | "select"
                        | "textarea"
                )
            )
            || gs.writing_mode != WritingMode::HorizontalTb
            || gs.aspect_ratio().is_some()
            || gs.column_count().is_some()
            || gs.column_width().is_some()
            || matches!(gs.overflow_x, Overflow::Scroll | Overflow::Auto)
            || matches!(gs.overflow_y, Overflow::Scroll | Overflow::Auto)
            || gc.trimmed_margins != Default::default()
            || gs.margin_trim() != "none"
            || crate::containment::is_width_contained(gc)
            || crate::containment::is_height_contained(gc)
            || crate::containment::is_skipping_contents(gc)
        {
            return None;
        }

        let fs = gs.font_size;
        let rfs = gs.root_font_size;
        let pad_top = gs.padding_top.to_px_with_viewport(fs, rfs, content_w, 0.0);
        let pad_right = gs
            .padding_right
            .to_px_with_viewport(fs, rfs, content_w, 0.0);
        let pad_bottom = gs
            .padding_bottom
            .to_px_with_viewport(fs, rfs, content_w, 0.0);
        let pad_left = gs.padding_left.to_px_with_viewport(fs, rfs, content_w, 0.0);
        let border_top = gs.border_top_width;
        let border_right = gs.border_right_width;
        let border_bottom = gs.border_bottom_width;
        let border_left = gs.border_left_width;
        let non_content_h = pad_left + pad_right + border_left + border_right;
        let non_content_v = pad_top + pad_bottom + border_top + border_bottom;

        let margin_top = gs.margin_top.to_px_with_viewport(fs, rfs, content_w, 0.0);
        let margin_bottom = gs
            .margin_bottom
            .to_px_with_viewport(fs, rfs, content_w, 0.0);
        let margin_left = if gs.margin_left == Length::Auto {
            0.0
        } else {
            gs.margin_left.to_px_with_viewport(fs, rfs, content_w, 0.0)
        };
        let margin_right = if gs.margin_right == Length::Auto {
            0.0
        } else {
            gs.margin_right.to_px_with_viewport(fs, rfs, content_w, 0.0)
        };

        let mut gc_w = if gs.width == Length::Auto {
            (content_w - margin_left - margin_right - non_content_h).max(0.0)
        } else {
            let raw_w = resolve_non_pct_block_length(&gs.width, fs, rfs, content_w)?;
            if gs.box_sizing == BoxSizing::BorderBox {
                (raw_w - non_content_h).max(0.0)
            } else {
                raw_w.max(0.0)
            }
        };
        if gs.max_width != Length::Auto {
            let raw_max = resolve_non_pct_block_length(&gs.max_width, fs, rfs, content_w)?;
            let max_w = if gs.box_sizing == BoxSizing::BorderBox {
                (raw_max - non_content_h).max(0.0)
            } else {
                raw_max
            };
            gc_w = gc_w.min(max_w);
        }
        if gs.min_width != Length::Auto {
            let raw_min = resolve_non_pct_block_length(&gs.min_width, fs, rfs, content_w)?;
            let min_w = if gs.box_sizing == BoxSizing::BorderBox {
                (raw_min - non_content_h).max(0.0)
            } else {
                raw_min
            };
            gc_w = gc_w.max(min_w);
        }

        let gc_bfc = crate::block_flow::establishes_bfc(gc);
        let mut gc_content_h = if gs.height != Length::Auto {
            if gs.height.has_percent() {
                return None;
            }
            let raw_h = resolve_non_pct_block_length(&gs.height, fs, rfs, 0.0)?;
            if gs.box_sizing == BoxSizing::BorderBox {
                (raw_h - non_content_v).max(0.0)
            } else {
                raw_h.max(0.0)
            }
        } else {
            let child_has_top_strut = gc_bfc || pad_top > 0.0 || border_top > 0.0;
            let child_has_bottom_strut = gc_bfc || pad_bottom > 0.0 || border_bottom > 0.0;
            if !child_has_top_strut || !child_has_bottom_strut {
                // Non-BFC nested block without top/bottom strut can collapse margins with grandchildren.
                if gc.children.iter().any(|ggc| {
                    ggc.style.as_deref().is_some_and(|ggs| {
                        !matches!(ggs.margin_top, Length::Px(v) if v == 0.0)
                            || !matches!(ggs.margin_bottom, Length::Px(v) if v == 0.0)
                    })
                }) {
                    return None;
                }
            }
            try_measure_block_auto_height_readonly(
                gc,
                gc_w,
                gc_bfc || pad_top > 0.0 || border_top > 0.0,
                depth + 1,
            )?
        };

        if gs.max_height != Length::Auto {
            if gs.max_height.has_percent() {
                return None;
            }
            let raw_max = gs.max_height.to_px_with_viewport(fs, rfs, 0.0, vp_h);
            let max_h = if gs.box_sizing == BoxSizing::BorderBox {
                (raw_max - non_content_v).max(0.0)
            } else {
                raw_max
            };
            gc_content_h = gc_content_h.min(max_h);
        }
        if gs.min_height != Length::Auto {
            if gs.min_height.has_percent() {
                return None;
            }
            let raw_min = gs.min_height.to_px_with_viewport(fs, rfs, 0.0, vp_h);
            let min_h = if gs.box_sizing == BoxSizing::BorderBox {
                (raw_min - non_content_v).max(0.0)
            } else {
                raw_min
            };
            gc_content_h = gc_content_h.max(min_h);
        }

        // Empty self-collapsing block requires full collapse-through rules.
        if gc_content_h == 0.0 && non_content_v == 0.0 && gc.children.is_empty() {
            return None;
        }

        if seen_in_flow {
            cursor_y +=
                crate::block_flow::margins::collapse_margins(prev_margin_bottom, margin_top);
        } else if is_bfc_or_strut {
            cursor_y += margin_top;
        } else if margin_top != 0.0 {
            return None;
        }

        cursor_y += non_content_v + gc_content_h;
        prev_margin_bottom = margin_bottom;
        seen_in_flow = true;
    }

    if seen_in_flow && is_bfc_or_strut {
        cursor_y += prev_margin_bottom;
    }

    Some(cursor_y.max(0.0))
}

fn try_measure_flex_child_height_readonly(
    child: &LayoutBox,
    cross_size: f32,
    c_fs: f32,
    c_root_fs: f32,
    container_height: f32,
) -> Option<f32> {
    if child.children.is_empty()
        || child.box_type.is_replaced()
        || child.is_iframe()
        || child.is_inline()
    {
        return None;
    }
    let s = child.style.as_deref()?;
    if !matches!(
        s.display,
        Display::Block | Display::InlineBlock | Display::FlowRoot | Display::ListItem
    ) || matches!(
        child.tag_name.as_deref(),
        Some(
            "table"
                | "tr"
                | "td"
                | "th"
                | "tbody"
                | "thead"
                | "tfoot"
                | "caption"
                | "colgroup"
                | "col"
                | "input"
                | "button"
                | "select"
                | "textarea"
        )
    ) || s.height != Length::Auto
        || s.writing_mode != WritingMode::HorizontalTb
        || s.aspect_ratio().is_some()
        || s.column_count().is_some()
        || s.column_width().is_some()
        || s.overflow_x == Overflow::Scroll
        || s.overflow_y == Overflow::Scroll
        || crate::containment::is_height_contained(child)
        || crate::containment::is_skipping_contents(child)
    {
        return None;
    }

    let item_w = if s.width != Length::Auto {
        s.width
            .to_px_with_viewport(c_fs, c_root_fs, cross_size, container_height)
    } else {
        cross_size
    };

    try_measure_block_auto_height_readonly(child, item_w, true, 0)
}

pub(crate) fn measure_flex_child_intrinsic_height(
    child: &LayoutBox,
    cross_size: f32,
    c_fs: f32,
    c_root_fs: f32,
    container_height: f32,
) -> f32 {
    if let Some(h) =
        try_measure_flex_child_height_readonly(child, cross_size, c_fs, c_root_fs, container_height)
    {
        return h;
    }
    let mut temp_child = child.clone();
    measure_flex_child_intrinsic_height_mut(
        &mut temp_child,
        cross_size,
        c_fs,
        c_root_fs,
        container_height,
    )
}

pub use super::limits::resolve_item_base_and_limits;
