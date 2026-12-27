use crate::box_tree::LayoutBox;
use crate::dimensions::Dimensions;
use mango_core::EdgeSizes;
use mango_css::values::{BoxSizing, Direction, Float, JustifySelf, Length, Position, WritingMode};
use mango_paint::{FontFamily, FontWeight};

use super::bfc::establishes_bfc;
use super::intrinsic::calculate_shrink_to_fit_width;

pub(crate) fn calculate_block_width(box_node: &mut LayoutBox, containing_block: &Dimensions) {
    crate::containment::sync_auto_remembered_state(box_node);
    let style = box_node.style_arc();
    let container_width = containing_block.content.width();
    let container_height = containing_block.content.height().max(0.0);

    // 1. Padding and borders
    let font_size = style.font_size;
    let root_font_size = style.root_font_size;
    let pad_top = style.padding_top.to_px_with_viewport(
        font_size,
        root_font_size,
        container_width,
        container_height,
    );
    let pad_right = style.padding_right.to_px_with_viewport(
        font_size,
        root_font_size,
        container_width,
        container_height,
    );
    let pad_bottom = style.padding_bottom.to_px_with_viewport(
        font_size,
        root_font_size,
        container_width,
        container_height,
    );
    let pad_left = style.padding_left.to_px_with_viewport(
        font_size,
        root_font_size,
        container_width,
        container_height,
    );

    let border_top = style.border_top_width;
    let border_right = style.border_right_width;
    let border_bottom = style.border_bottom_width;
    let border_left = style.border_left_width;

    box_node.dimensions.padding = EdgeSizes::new(pad_top, pad_right, pad_bottom, pad_left);
    box_node.dimensions.border =
        EdgeSizes::new(border_top, border_right, border_bottom, border_left);
    box_node.dimensions.writing_mode = style.writing_mode;
    box_node.dimensions.direction = style.direction;

    // 2. Margins and Width
    let margin_top = if box_node.trimmed_margins.top {
        0.0
    } else {
        style.margin_top.to_px_with_viewport(
            font_size,
            root_font_size,
            container_width,
            container_height,
        )
    };
    let margin_bottom = if box_node.trimmed_margins.bottom {
        0.0
    } else {
        style.margin_bottom.to_px_with_viewport(
            font_size,
            root_font_size,
            container_width,
            container_height,
        )
    };

    let is_width_auto = style.width == Length::Auto;
    let is_margin_left_auto = !box_node.trimmed_margins.left && style.margin_left == Length::Auto;
    let is_margin_right_auto =
        !box_node.trimmed_margins.right && style.margin_right == Length::Auto;

    let mut margin_left = if box_node.trimmed_margins.left {
        0.0
    } else {
        style.margin_left.to_px_with_viewport(
            font_size,
            root_font_size,
            container_width,
            container_height,
        )
    };
    let mut margin_right = if box_node.trimmed_margins.right {
        0.0
    } else {
        style.margin_right.to_px_with_viewport(
            font_size,
            root_font_size,
            container_width,
            container_height,
        )
    };

    let total_non_content_h = pad_left + pad_right + border_left + border_right;

    let is_positioned = matches!(style.position, Position::Absolute | Position::Fixed);
    let is_floating = style.float != Float::None;
    let is_inline_level = box_node.box_type != crate::box_model::BoxType::BlockNode
        && (style.display.is_inline_level()
            || matches!(
                box_node.box_type,
                crate::box_model::BoxType::InlineBlock
                    | crate::box_model::BoxType::InlineNode
                    | crate::box_model::BoxType::ReplacedElement { .. }
                    | crate::box_model::BoxType::IFrame { .. }
                    | crate::box_model::BoxType::Video { .. }
                    | crate::box_model::BoxType::Audio { .. }
                    | crate::box_model::BoxType::Canvas { .. }
            ));

    let is_width_contained = crate::containment::is_width_contained(box_node);
    let tentative_width = if is_width_auto {
        if let crate::box_model::BoxType::ReplacedElement {
            intrinsic_width,
            intrinsic_height,
            ..
        }
        | crate::box_model::BoxType::IFrame {
            intrinsic_width,
            intrinsic_height,
            ..
        }
        | crate::box_model::BoxType::Video {
            intrinsic_width,
            intrinsic_height,
            ..
        }
        | crate::box_model::BoxType::Audio {
            intrinsic_width,
            intrinsic_height,
            ..
        }
        | crate::box_model::BoxType::Canvas {
            intrinsic_width,
            intrinsic_height,
            ..
        } = &box_node.box_type
        {
            if let Some(contained_iw) = crate::containment::resolve_contained_intrinsic_width(
                box_node,
                container_width,
                container_height,
            ) {
                contained_iw.unwrap_or(0.0)
            } else if style.height != Length::Auto
                && *intrinsic_height > 0.0
                && !is_width_contained
                && !crate::containment::is_height_contained(box_node)
            {
                let explicit_ar = style.aspect_ratio().filter(|&r| r > 0.0);
                let natural_ar = if !box_node.is_iframe() {
                    Some(*intrinsic_width / *intrinsic_height)
                } else {
                    None
                };
                if let Some(ratio) = explicit_ar.or(natural_ar) {
                    let raw_h = style.height.to_px_with_viewport(
                        font_size,
                        root_font_size,
                        container_height,
                        container_height,
                    );
                    (raw_h * ratio).max(1.0)
                } else {
                    *intrinsic_width
                }
            } else {
                *intrinsic_width
            }
        } else if is_inline_level
            || is_floating
            || is_positioned
            || (style.writing_mode != WritingMode::HorizontalTb
                && box_node.tag_name.as_deref() != Some("html")
                && box_node.tag_name.as_deref() != Some("body"))
        {
            if !is_width_contained
                && let Some(ratio) = style.aspect_ratio()
                && ratio > 0.0
                && style.height != Length::Auto
            {
                let raw_h = style.height.to_px_with_viewport(
                    font_size,
                    root_font_size,
                    container_height,
                    container_height,
                );
                (raw_h * ratio).max(1.0)
            } else {
                calculate_shrink_to_fit_width(
                    box_node,
                    (container_width - total_non_content_h).max(0.0),
                )
            }
        } else if let Some(ratio) = style.aspect_ratio()
            && ratio > 0.0
            && style.height != Length::Auto
        {
            let raw_h = style.height.to_px_with_viewport(
                font_size,
                root_font_size,
                container_height,
                container_height,
            );
            let effective_h = if raw_h > 0.0 {
                raw_h
            } else {
                let mut max_child_h = 0.0f32;
                for c in &box_node.children {
                    let ch = if let Some(_text) = c.text() {
                        let c_fs = c.style.as_ref().map(|s| s.font_size).unwrap_or(font_size);
                        c.style.as_ref().and_then(|s| s.line_height).unwrap_or(c_fs)
                    } else if let Some(cs) = c.style.as_ref() {
                        cs.height
                            .to_px_with_viewport(cs.font_size, cs.root_font_size, 0.0, 0.0)
                    } else {
                        0.0
                    };
                    max_child_h = max_child_h.max(ch);
                }
                if max_child_h > 0.0 {
                    max_child_h
                } else {
                    font_size
                }
            };
            (effective_h * ratio).max(1.0)
        } else if containing_block.writing_mode.is_vertical() {
            if !is_width_contained
                && style.overflow_y == mango_css::values::Overflow::Scroll
                && box_node.children.is_empty()
            {
                6.0
            } else {
                let mut memo = std::collections::HashMap::new();
                let (_, max_w) = crate::table_flow::measure_box_content_intrinsic_widths(
                    box_node,
                    font_size,
                    FontWeight::Regular,
                    FontFamily::SansSerif,
                    &mut memo,
                );
                (max_w - total_non_content_h).max(0.0)
            }
        } else if !matches!(
            style.justify_self(),
            JustifySelf::Auto | JustifySelf::Normal | JustifySelf::Stretch
        ) && box_node.tag_name.as_deref() != Some("html")
            && box_node.tag_name.as_deref() != Some("body")
        {
            calculate_shrink_to_fit_width(
                box_node,
                (container_width - total_non_content_h).max(0.0),
            )
        } else {
            (container_width - total_non_content_h - margin_left - margin_right).max(0.0)
        }
    } else {
        let is_width_content = matches!(
            style.width,
            Length::MinContent | Length::MaxContent | Length::FitContent | Length::Content
        );
        if is_width_content {
            let mut memo = std::collections::HashMap::new();
            let resolved_h = if style.height != Length::Auto {
                let rh = style.height.to_px_with_viewport(
                    font_size,
                    root_font_size,
                    container_height,
                    container_height,
                );
                if rh > 0.0 { Some(rh) } else { None }
            } else {
                None
            };
            let (intrinsic_min, intrinsic_max) =
                crate::table_flow::measure_box_content_intrinsic_widths_with_height(
                    box_node,
                    font_size,
                    FontWeight::Regular,
                    FontFamily::SansSerif,
                    &mut memo,
                    resolved_h,
                );
            match style.width {
                Length::MinContent => (intrinsic_min - total_non_content_h).max(0.0),
                Length::MaxContent | Length::Content => {
                    (intrinsic_max - total_non_content_h).max(0.0)
                }
                Length::FitContent => {
                    let avail =
                        (container_width - total_non_content_h - margin_left - margin_right)
                            .max(0.0);
                    let max_c = (intrinsic_max - total_non_content_h).max(0.0);
                    let min_c = (intrinsic_min - total_non_content_h).max(0.0);
                    avail.min(max_c).max(min_c)
                }
                _ => (container_width - total_non_content_h).max(0.0),
            }
        } else {
            let raw_w = style.width.to_px_with_viewport(
                font_size,
                root_font_size,
                container_width,
                container_height,
            );
            if style.box_sizing == BoxSizing::BorderBox {
                (raw_w - total_non_content_h).max(0.0)
            } else {
                raw_w.max(0.0)
            }
        }
    };

    // Apply min-width and max-width clamping (CSS 2.1 § 10.4)
    let mut clamped_w = tentative_width;
    if style.max_width != Length::Auto {
        let max_content_w = if matches!(
            style.max_width,
            Length::MinContent | Length::MaxContent | Length::FitContent | Length::Content
        ) {
            let mut memo = std::collections::HashMap::new();
            let (c_min, c_max) = crate::table_flow::measure_box_content_intrinsic_widths(
                box_node,
                font_size,
                FontWeight::Regular,
                FontFamily::SansSerif,
                &mut memo,
            );
            match style.max_width {
                Length::MinContent => (c_min - total_non_content_h).max(0.0),
                _ => (c_max - total_non_content_h).max(0.0),
            }
        } else {
            let raw_max = style.max_width.to_px_with_viewport(
                font_size,
                root_font_size,
                container_width,
                container_height,
            );
            if style.box_sizing == BoxSizing::BorderBox {
                (raw_max - total_non_content_h).max(0.0)
            } else {
                raw_max
            }
        };
        clamped_w = clamped_w.min(max_content_w);
    }
    if style.min_width != Length::Auto {
        let min_content_w = if matches!(
            style.min_width,
            Length::MinContent | Length::MaxContent | Length::FitContent | Length::Content
        ) {
            let mut memo = std::collections::HashMap::new();
            let (c_min, c_max) = crate::table_flow::measure_box_content_intrinsic_widths(
                box_node,
                font_size,
                FontWeight::Regular,
                FontFamily::SansSerif,
                &mut memo,
            );
            match style.min_width {
                Length::MaxContent | Length::Content => (c_max - total_non_content_h).max(0.0),
                _ => (c_min - total_non_content_h).max(0.0),
            }
        } else {
            let raw_min = style.min_width.to_px_with_viewport(
                font_size,
                root_font_size,
                container_width,
                container_height,
            );
            if style.box_sizing == BoxSizing::BorderBox {
                (raw_min - total_non_content_h).max(0.0)
            } else {
                raw_min
            }
        };
        clamped_w = clamped_w.max(min_content_w);
    }

    if is_inline_level || is_positioned || is_floating || style.writing_mode.is_vertical() {
        if is_margin_left_auto {
            margin_left = 0.0;
        }
        if is_margin_right_auto {
            margin_right = 0.0;
        }
    } else {
        let underflow =
            container_width - (clamped_w + total_non_content_h + margin_left + margin_right);

        if is_margin_left_auto && is_margin_right_auto {
            // Margin auto centering (e.g. margin: 0 auto; or max-width: 1200px; margin: 0 auto;)
            margin_left = (underflow / 2.0).max(0.0);
            margin_right = (underflow / 2.0).max(0.0);
        } else if is_margin_left_auto {
            margin_left = underflow.max(0.0);
        } else if is_margin_right_auto {
            margin_right = underflow.max(0.0);
        } else if (is_width_auto || style.width.is_content())
            && clamped_w == tentative_width
            && matches!(
                style.justify_self(),
                JustifySelf::Auto | JustifySelf::Normal | JustifySelf::Stretch
            )
        {
            // Normal in-flow block with auto/content width, margin-right absorbs 0
        } else {
            let cb_wm = containing_block.writing_mode;
            let cb_dir = containing_block.direction;
            let is_rtl = cb_dir == Direction::Rtl;
            let is_left_end = matches!(cb_wm, WritingMode::VerticalRl | WritingMode::SidewaysRl)
                || (cb_wm == WritingMode::HorizontalTb && is_rtl);

            enum BlockJustifyTarget {
                DefaultOverconstrained,
                Left,
                Right,
                Center,
            }
            let (justify_target, is_safe) = match style.justify_self() {
                JustifySelf::Auto | JustifySelf::Normal | JustifySelf::Stretch => {
                    (BlockJustifyTarget::DefaultOverconstrained, false)
                }
                JustifySelf::Left | JustifySelf::UnsafeLeft => (BlockJustifyTarget::Left, false),
                JustifySelf::SafeLeft => (BlockJustifyTarget::Left, true),
                JustifySelf::Right | JustifySelf::UnsafeRight => (BlockJustifyTarget::Right, false),
                JustifySelf::SafeRight => (BlockJustifyTarget::Right, true),
                JustifySelf::Center | JustifySelf::UnsafeCenter => {
                    (BlockJustifyTarget::Center, false)
                }
                JustifySelf::SafeCenter => (BlockJustifyTarget::Center, true),
                JustifySelf::Start
                | JustifySelf::FlexStart
                | JustifySelf::UnsafeStart
                | JustifySelf::UnsafeFlexStart => (
                    if is_rtl {
                        BlockJustifyTarget::Right
                    } else {
                        BlockJustifyTarget::Left
                    },
                    false,
                ),
                JustifySelf::SafeStart | JustifySelf::SafeFlexStart => (
                    if is_rtl {
                        BlockJustifyTarget::Right
                    } else {
                        BlockJustifyTarget::Left
                    },
                    true,
                ),
                JustifySelf::End
                | JustifySelf::FlexEnd
                | JustifySelf::UnsafeEnd
                | JustifySelf::UnsafeFlexEnd => (
                    if is_rtl {
                        BlockJustifyTarget::Left
                    } else {
                        BlockJustifyTarget::Right
                    },
                    false,
                ),
                JustifySelf::SafeEnd | JustifySelf::SafeFlexEnd => (
                    if is_rtl {
                        BlockJustifyTarget::Left
                    } else {
                        BlockJustifyTarget::Right
                    },
                    true,
                ),
                JustifySelf::SelfStart | JustifySelf::UnsafeSelfStart => (
                    if style.direction == Direction::Rtl {
                        BlockJustifyTarget::Right
                    } else {
                        BlockJustifyTarget::Left
                    },
                    false,
                ),
                JustifySelf::SafeSelfStart => (
                    if style.direction == Direction::Rtl {
                        BlockJustifyTarget::Right
                    } else {
                        BlockJustifyTarget::Left
                    },
                    true,
                ),
                JustifySelf::SelfEnd | JustifySelf::UnsafeSelfEnd => (
                    if style.direction == Direction::Rtl {
                        BlockJustifyTarget::Left
                    } else {
                        BlockJustifyTarget::Right
                    },
                    false,
                ),
                JustifySelf::SafeSelfEnd => (
                    if style.direction == Direction::Rtl {
                        BlockJustifyTarget::Left
                    } else {
                        BlockJustifyTarget::Right
                    },
                    true,
                ),
                JustifySelf::Baseline | JustifySelf::LastBaseline => {
                    (BlockJustifyTarget::DefaultOverconstrained, false)
                }
            };

            let eff_underflow = if is_safe {
                underflow.max(0.0)
            } else {
                underflow
            };
            match justify_target {
                BlockJustifyTarget::Center => {
                    margin_left += eff_underflow / 2.0;
                    margin_right += eff_underflow / 2.0;
                }
                BlockJustifyTarget::Left => {
                    margin_right += eff_underflow;
                }
                BlockJustifyTarget::Right => {
                    margin_left += eff_underflow;
                }
                BlockJustifyTarget::DefaultOverconstrained => {
                    if is_left_end {
                        margin_left = (margin_left + underflow).max(0.0);
                    } else {
                        margin_right = (margin_right + underflow).max(0.0);
                    }
                }
            }
        }
    }

    let final_top = if box_node.trimmed_margins.top {
        0.0
    } else {
        margin_top
    };
    let final_right = if box_node.trimmed_margins.right {
        0.0
    } else {
        margin_right
    };
    let final_bottom = if box_node.trimmed_margins.bottom {
        0.0
    } else {
        margin_bottom
    };
    let final_left = if box_node.trimmed_margins.left {
        0.0
    } else {
        margin_left
    };
    box_node.dimensions.margin = EdgeSizes::new(final_top, final_right, final_bottom, final_left);
    box_node.dimensions.content.size.width = clamped_w;
}

fn in_flow_block_children_bottom(box_node: &LayoutBox) -> Option<f32> {
    let parent_has_bottom_strut = box_node.dimensions.border.bottom > 0.0
        || box_node.dimensions.padding.bottom > 0.0
        || establishes_bfc(box_node);

    let mut bottom: Option<f32> = None;
    for child in &box_node.children {
        if child.is_inline() {
            continue;
        }
        let position = child
            .style
            .as_ref()
            .map(|s| s.position)
            .unwrap_or(Position::Static);
        if matches!(position, Position::Absolute | Position::Fixed) {
            continue;
        }
        if child
            .style
            .as_ref()
            .map(|s| s.float != Float::None)
            .unwrap_or(false)
        {
            continue;
        }
        let child_bottom = if parent_has_bottom_strut {
            child.dimensions.margin_box().bottom()
        } else {
            child.dimensions.border_box().bottom()
        };
        bottom = Some(bottom.map_or(child_bottom, |current: f32| current.max(child_bottom)));
    }
    bottom
}

pub(crate) fn calculate_block_height(box_node: &mut LayoutBox, containing_block: &Dimensions) {
    let style = box_node.style_arc();
    let font_size = style.font_size;
    let root_font_size = style.root_font_size;
    let container_h = containing_block.content.height().max(0.0);
    let container_w = containing_block.content.width();
    let (_, vp_h) = mango_css::get_current_viewport();
    let non_content_v =
        box_node.dimensions.padding.vertical() + box_node.dimensions.border.vertical();
    let is_percent_indefinite = style.height.has_percent()
        && (containing_block.height_indefinite || containing_block.content.height() <= 0.0)
        && !matches!(style.position, Position::Absolute | Position::Fixed);

    // 1. Determine tentative content height
    let is_height_contained = crate::containment::is_height_contained(box_node);
    let is_intrinsic_or_auto_height = matches!(
        style.height,
        Length::Auto
            | Length::MinContent
            | Length::MaxContent
            | Length::FitContent
            | Length::Content
    );
    let handled_contained_height = if is_intrinsic_or_auto_height
        && let Some(contained_ih) = crate::containment::resolve_contained_intrinsic_height(
            box_node,
            containing_block.content.width().max(0.0),
            container_h,
        ) {
        if let Some(intrinsic_h) = contained_ih {
            box_node.dimensions.content.size.height = intrinsic_h;
            true
        } else if !crate::containment::is_single_select(box_node) {
            box_node.dimensions.content.size.height = 0.0;
            true
        } else {
            false
        }
    } else {
        false
    };

    if handled_contained_height {
        // Height fixed by size containment / contain-intrinsic-height / last remembered size.
    } else if let crate::box_model::BoxType::ReplacedElement {
        intrinsic_width,
        intrinsic_height,
        ..
    }
    | crate::box_model::BoxType::IFrame {
        intrinsic_width,
        intrinsic_height,
        ..
    }
    | crate::box_model::BoxType::Video {
        intrinsic_width,
        intrinsic_height,
        ..
    }
    | crate::box_model::BoxType::Audio {
        intrinsic_width,
        intrinsic_height,
        ..
    }
    | crate::box_model::BoxType::Canvas {
        intrinsic_width,
        intrinsic_height,
        ..
    } = &box_node.box_type
    {
        if box_node.dimensions.content.size.width <= 0.0
            && !crate::containment::is_width_contained(box_node)
        {
            box_node.dimensions.content.size.width = *intrinsic_width;
        }
        if style.height != Length::Auto {
            let is_percent_indefinite = style.height.has_percent()
                && (containing_block.height_indefinite || containing_block.content.height() <= 0.0);
            if !is_percent_indefinite {
                let h =
                    style
                        .height
                        .to_px_with_viewport(font_size, root_font_size, container_h, vp_h);
                box_node.dimensions.content.size.height = h;
            } else if style.width != Length::Auto
                && !is_height_contained
                && !crate::containment::is_width_contained(box_node)
                && *intrinsic_width > 0.0
                && box_node.dimensions.content.size.width > 0.0
            {
                let ratio = if let Some(r) = style.aspect_ratio()
                    && r > 0.0
                {
                    r
                } else {
                    *intrinsic_width / *intrinsic_height
                };
                box_node.dimensions.content.size.height =
                    (box_node.dimensions.content.size.width / ratio).max(1.0);
            } else {
                box_node.dimensions.content.size.height = *intrinsic_height;
            }
        } else if style.width != Length::Auto
            && !is_height_contained
            && !crate::containment::is_width_contained(box_node)
            && *intrinsic_width > 0.0
            && box_node.dimensions.content.size.width > 0.0
        {
            let explicit_ar = style.aspect_ratio().filter(|&r| r > 0.0);
            let natural_ar = if !box_node.is_iframe() {
                Some(*intrinsic_width / *intrinsic_height)
            } else {
                None
            };
            if let Some(ratio) = explicit_ar.or(natural_ar) {
                box_node.dimensions.content.size.height =
                    (box_node.dimensions.content.size.width / ratio).max(1.0);
            } else {
                box_node.dimensions.content.size.height = *intrinsic_height;
            }
        } else {
            box_node.dimensions.content.size.height = *intrinsic_height;
        }
    } else if is_percent_indefinite
        && containing_block.in_table_first_pass
        && matches!(
            style.overflow_y,
            mango_css::values::Overflow::Auto | mango_css::values::Overflow::Scroll
        )
    {
        // CSS Tables 3 §3.5: in the table cell first pass, scrollable containers
        // with unresolvable percentage height resolve to 0px (clamped by min-height).
        box_node.dimensions.content.size.height = 0.0;
    } else if !is_percent_indefinite
        && !matches!(
            style.height,
            Length::Auto
                | Length::MinContent
                | Length::MaxContent
                | Length::FitContent
                | Length::Content
        )
    {
        let is_pos = matches!(style.position, Position::Absolute | Position::Fixed);
        let eff_container_h = if containing_block.content.height() > 0.0 {
            containing_block.content.height()
        } else if is_pos {
            600.0
        } else {
            0.0
        };
        let h = style
            .height
            .to_px_with_viewport(font_size, root_font_size, eff_container_h, vp_h);
        if style.box_sizing == BoxSizing::BorderBox {
            box_node.dimensions.content.size.height = (h - non_content_v).max(0.0);
        } else {
            box_node.dimensions.content.size.height = h.max(0.0);
        }
    } else if let Some(tag) = box_node.tag_name.as_deref() {
        match tag {
            "input" => {
                let input_type = box_node.get_attribute("type").unwrap_or("text");
                if input_type == "checkbox" || input_type == "radio" {
                    box_node.dimensions.content.size.height = 16.0;
                } else {
                    box_node.dimensions.content.size.height = 24.0;
                }
            }
            "button" => {
                if box_node.dimensions.content.size.height < 26.0 {
                    box_node.dimensions.content.size.height = 26.0;
                }
            }
            "select" => {
                let is_multiple = box_node.get_attribute("_mango_is_multiple") == Some("true");
                let size_attr = box_node
                    .get_attribute("size")
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(if is_multiple { 4 } else { 1 });
                if is_multiple || size_attr > 1 {
                    box_node.dimensions.content.size.height = size_attr.max(3) as f32 * 18.0 + 8.0;
                } else {
                    box_node.dimensions.content.size.height = 24.0;
                }
            }
            "textarea" => {
                box_node.dimensions.content.size.height = 64.0;
            }
            _ => {
                if style.height == Length::Auto
                    && !style.display.is_inline_level()
                    && (containing_block.writing_mode.is_vertical()
                        || (box_node.tag_name.as_deref() == Some("html")
                            && style.writing_mode.is_vertical()))
                    && !matches!(style.position, Position::Absolute | Position::Fixed)
                    && style.float == Float::None
                    && containing_block.content.height() > 0.0
                {
                    box_node.dimensions.content.size.height =
                        (containing_block.content.height() - non_content_v).max(0.0);
                } else if let Some(bottom) = in_flow_block_children_bottom(box_node) {
                    box_node.dimensions.content.size.height =
                        (bottom - box_node.dimensions.content.y()).max(0.0);
                }
            }
        }
    } else if style.height == Length::Auto
        && !style.display.is_inline_level()
        && containing_block.writing_mode.is_vertical()
        && !matches!(style.position, Position::Absolute | Position::Fixed)
        && style.float == Float::None
        && containing_block.content.height() > 0.0
    {
        box_node.dimensions.content.size.height =
            (containing_block.content.height() - non_content_v).max(0.0);
    } else if let Some(bottom) = in_flow_block_children_bottom(box_node) {
        // Auto height from in-flow *block* children.
        box_node.dimensions.content.size.height =
            (bottom - box_node.dimensions.content.y()).max(0.0);
    }

    if style.overflow_x == mango_css::values::Overflow::Scroll
        && style.height == Length::Auto
        && !crate::containment::is_height_contained(box_node)
    {
        box_node.dimensions.content.size.height += 6.0;
    }

    // In CSS 2.1 §10.6.7: Auto heights for BFC roots must enclose all floating descendants
    if establishes_bfc(box_node) && style.height == Length::Auto && !is_height_contained {
        fn find_deep_floats_bottom(node: &LayoutBox, current_max: &mut f32) {
            for child in &node.children {
                if child.style.as_ref().is_some_and(|s| s.float != Float::None) {
                    *current_max = current_max.max(child.dimensions.margin_box().bottom());
                } else if !establishes_bfc(child) {
                    find_deep_floats_bottom(child, current_max);
                }
            }
        }
        let mut max_float_bottom = box_node.dimensions.content.y();
        find_deep_floats_bottom(box_node, &mut max_float_bottom);
        let needed_h = max_float_bottom - box_node.dimensions.content.y();
        if needed_h > box_node.dimensions.content.size.height {
            box_node.dimensions.content.size.height = needed_h;
        }
    }

    // 1b. Apply aspect-ratio if height is auto and aspect_ratio is defined
    if style.height == Length::Auto
        && !is_height_contained
        && let Some(ratio) = style.aspect_ratio()
        && ratio > 0.0
        && box_node.dimensions.content.size.width > 0.0
    {
        box_node.dimensions.content.size.height =
            (box_node.dimensions.content.size.width / ratio).max(1.0);
    }

    // 2. Apply max-height and min-height clamping (CSS 2.1 § 10.7)
    let is_max_h_pct_indefinite = style.max_height.has_percent() && container_h <= 0.0;
    if style.max_height != Length::Auto && !is_max_h_pct_indefinite {
        let raw_max =
            style
                .max_height
                .to_px_with_viewport(font_size, root_font_size, container_h, vp_h);
        let max_content_h = if style.box_sizing == BoxSizing::BorderBox {
            (raw_max - non_content_v).max(0.0)
        } else {
            raw_max
        };
        box_node.dimensions.content.size.height =
            box_node.dimensions.content.size.height.min(max_content_h);
    }

    if style.min_height != Length::Auto {
        let raw_min =
            style
                .min_height
                .to_px_with_viewport(font_size, root_font_size, container_h, vp_h);
        let min_content_h = if style.box_sizing == BoxSizing::BorderBox {
            (raw_min - non_content_v).max(0.0)
        } else {
            raw_min
        };
        box_node.dimensions.content.size.height =
            box_node.dimensions.content.size.height.max(min_content_h);
    }

    // 3. CSS 2.1 §10.4: Constraint resolution for replaced elements with an
    //    intrinsic ratio and 'width' computed as 'auto'.
    //    After max-height / min-height clamping may have changed the height,
    //    re-derive width from the final height to preserve the aspect ratio.
    if style.width == Length::Auto
        && !box_node.is_iframe()
        && !crate::containment::is_width_contained(box_node)
        && !crate::containment::is_height_contained(box_node)
        && let crate::box_model::BoxType::ReplacedElement {
            intrinsic_width,
            intrinsic_height,
            ..
        }
        | crate::box_model::BoxType::IFrame {
            intrinsic_width,
            intrinsic_height,
            ..
        }
        | crate::box_model::BoxType::Video {
            intrinsic_width,
            intrinsic_height,
            ..
        }
        | crate::box_model::BoxType::Audio {
            intrinsic_width,
            intrinsic_height,
            ..
        }
        | crate::box_model::BoxType::Canvas {
            intrinsic_width,
            intrinsic_height,
            ..
        } = &box_node.box_type
        && *intrinsic_width > 0.0
        && *intrinsic_height > 0.0
    {
        let ratio = if let Some(r) = style.aspect_ratio()
            && r > 0.0
        {
            r
        } else {
            *intrinsic_width / *intrinsic_height
        };
        let ratio_w = box_node.dimensions.content.size.height * ratio;
        let mut final_w = ratio_w;
        if style.max_width != Length::Auto {
            let raw_max = style.max_width.to_px_with_viewport(
                font_size,
                root_font_size,
                container_w,
                container_h,
            );
            final_w = final_w.min(raw_max);
        }
        if style.min_width != Length::Auto {
            let raw_min = style.min_width.to_px_with_viewport(
                font_size,
                root_font_size,
                container_w,
                container_h,
            );
            final_w = final_w.max(raw_min);
        }
        box_node.dimensions.content.size.width = final_w;
    }
    box_node.dimensions.content.size.height = box_node.dimensions.content.size.height.max(0.0);
}
