use super::*;

pub(crate) fn layout_positioned_element(
    box_node: &mut LayoutBox,
    containing_block: &Dimensions,
    float_ctx: &mut FloatContext,
) {
    if box_node.static_position.is_none() {
        box_node.static_position = Some(box_node.dimensions.content.origin);
    }
    let static_pt = box_node
        .static_position
        .unwrap_or(box_node.dimensions.content.origin);
    let static_x = static_pt.x;
    let static_y = static_pt.y;

    let style = box_node
        .style
        .clone()
        .unwrap_or_else(|| std::sync::Arc::new(mango_css::ComputedStyle::default()));
    let font_size = style.font_size;
    let root_font_size = style.root_font_size;
    let (vp_w, vp_h) = mango_css::values::get_current_viewport();

    let is_top_layer = (box_node.tag_name.as_deref() == Some("dialog")
        && box_node.get_attribute("open").is_some())
        || box_node.get_attribute("data-mango-popover-open") == Some("true")
        || box_node.get_attribute(":popover-open") == Some("true")
        || box_node.get_attribute("data-mango-popover-open") == Some("pending")
        || box_node.get_attribute(":popover-open") == Some("pending");

    let fixed_cb_storage;
    let custom_cb_copy = if box_node.containing_inline_id.is_some() {
        box_node.custom_containing_block
    } else {
        None
    };
    let fixed_cb_copy = box_node.fixed_containing_block;
    let cb = if let Some(ref custom_cb) = custom_cb_copy {
        custom_cb
    } else if style.position == Position::Fixed {
        if let Some(ref fcb) = fixed_cb_copy {
            fcb
        } else {
            fixed_cb_storage = Dimensions::new(mango_core::Rect::new(0.0, 0.0, vp_w, vp_h));
            &fixed_cb_storage
        }
    } else if is_top_layer {
        fixed_cb_storage = Dimensions::new(mango_core::Rect::new(0.0, 0.0, vp_w, vp_h));
        &fixed_cb_storage
    } else {
        containing_block
    };

    let pad_box = if let Some(ref custom_cb) = custom_cb_copy {
        custom_cb.padding_box()
    } else if (style.position == Position::Fixed && fixed_cb_copy.is_none()) || is_top_layer {
        mango_core::Rect::new(0.0, 0.0, vp_w, vp_h)
    } else {
        cb.padding_box()
    };

    let cb_wm = if style.position == Position::Fixed && custom_cb_copy.is_none() && !is_top_layer {
        WritingMode::HorizontalTb
    } else {
        box_node
            .containing_block_writing_mode
            .unwrap_or(WritingMode::HorizontalTb)
    };
    let cb_dir = box_node
        .containing_block_direction
        .unwrap_or(style.direction);

    let mut style_mut = (*style).clone();
    let elem_wm = style_mut.writing_mode;
    let elem_dir = style_mut.direction;
    resolve_logical_insets(&mut style_mut, cb_wm, elem_dir);
    let style = std::sync::Arc::new(style_mut);
    box_node.style = Some(style.clone());

    let is_x_block_axis = cb_wm.is_vertical();
    let start_is_min_x = if is_x_block_axis {
        !matches!(cb_wm, WritingMode::VerticalRl | WritingMode::SidewaysRl)
    } else {
        cb_dir != Direction::Rtl
    };

    let is_y_block_axis = !cb_wm.is_vertical();
    let start_is_min_y = if is_y_block_axis {
        true
    } else {
        cb_dir != Direction::Rtl
    };

    let mut abspos_cb = Dimensions::new(pad_box);
    abspos_cb.writing_mode = cb_wm;
    abspos_cb.direction = cb_dir;
    let sizing_cb = if style.position == Position::Absolute {
        &abspos_cb
    } else {
        cb
    };

    calculate_block_width(box_node, sizing_cb);
    if style.height != Length::Auto {
        calculate_block_height(box_node, sizing_cb);
    }

    let pad_w = pad_box.width();
    let pad_h = pad_box.height();

    let implicit_anchor = box_node.get_attribute("anchor").map(str::to_string);
    let default_anchor = style
        .position_anchor()
        .filter(|a| *a != "auto")
        .or(implicit_anchor.as_deref());

    let calc_left_px = |l: &Length| -> f32 {
        if let Some(target_x) = resolve_anchor_coord(l, true, default_anchor) {
            target_x - pad_box.x()
        } else {
            l.to_px_with_viewport(font_size, root_font_size, pad_w, pad_h)
        }
    };
    let calc_right_px = |l: &Length| -> f32 {
        if let Some(target_x) = resolve_anchor_coord(l, true, default_anchor) {
            pad_box.right() - target_x
        } else {
            l.to_px_with_viewport(font_size, root_font_size, pad_w, pad_h)
        }
    };
    let calc_top_px = |l: &Length| -> f32 {
        if let Some(target_y) = resolve_anchor_coord(l, false, default_anchor) {
            target_y - pad_box.y()
        } else {
            l.to_px_with_viewport(font_size, root_font_size, pad_h, pad_h)
        }
    };
    let calc_bottom_px = |l: &Length| -> f32 {
        if let Some(target_y) = resolve_anchor_coord(l, false, default_anchor) {
            pad_box.bottom() - target_y
        } else {
            l.to_px_with_viewport(font_size, root_font_size, pad_h, pad_h)
        }
    };
    let is_table = matches!(style.display, Display::Table | Display::InlineTable)
        || box_node.tag_name.as_deref() == Some("table");
    let (allows_stretch_w, allows_stretch_h) = if cb_wm.is_vertical() {
        (
            !is_table && matches!(style.align_self(), AlignSelf::Auto | AlignSelf::Stretch),
            !is_table
                && matches!(
                    style.justify_self(),
                    JustifySelf::Auto | JustifySelf::Stretch
                ),
        )
    } else {
        (
            !is_table
                && matches!(
                    style.justify_self(),
                    JustifySelf::Auto | JustifySelf::Stretch
                ),
            !is_table && matches!(style.align_self(), AlignSelf::Auto | AlignSelf::Stretch),
        )
    };

    // 1. Horizontal positioning (CSS 2.1 § 10.3.7)
    let is_left_auto = style.left == Length::Auto;
    let is_right_auto = style.right == Length::Auto;
    let is_margin_l_auto = style.margin_left == Length::Auto;
    let is_margin_r_auto = style.margin_right == Length::Auto;

    let margin_l = if is_margin_l_auto {
        0.0
    } else {
        style
            .margin_left
            .to_px_with_viewport(font_size, root_font_size, pad_w, pad_h)
    };
    let margin_r = if is_margin_r_auto {
        0.0
    } else {
        style
            .margin_right
            .to_px_with_viewport(font_size, root_font_size, pad_w, pad_h)
    };

    // If both left and right are specified and width is auto, width expands to fill the span
    let has_left_right_auto_width =
        !is_left_auto && !is_right_auto && style.width == Length::Auto && allows_stretch_w;
    let mut stretched_w = None;
    if has_left_right_auto_width {
        let non_content_h = box_node.dimensions.padding.left
            + box_node.dimensions.padding.right
            + box_node.dimensions.border.left
            + box_node.dimensions.border.right;
        let left_px = calc_left_px(&style.left);
        let right_px = calc_right_px(&style.right);
        let tentative_w =
            (pad_w - left_px - right_px - margin_l - margin_r - non_content_h).max(0.0);
        let mut clamped_w = tentative_w;
        if style.max_width != Length::Auto {
            let max_w =
                style
                    .max_width
                    .to_px_with_viewport(font_size, root_font_size, pad_w, pad_h);
            let max_content_w = if style.box_sizing == BoxSizing::BorderBox {
                (max_w - non_content_h).max(0.0)
            } else {
                max_w
            };
            clamped_w = clamped_w.min(max_content_w);
        }
        if style.min_width != Length::Auto {
            let min_w =
                style
                    .min_width
                    .to_px_with_viewport(font_size, root_font_size, pad_w, pad_h);
            let min_content_w = if style.box_sizing == BoxSizing::BorderBox {
                (min_w - non_content_h).max(0.0)
            } else {
                min_w
            };
            clamped_w = clamped_w.max(min_content_w);
        }
        box_node.dimensions.content.size.width = clamped_w;
        stretched_w = Some(clamped_w);
    }

    // 2. Vertical positioning (CSS 2.1 § 10.6.4)
    let is_top_auto = style.top == Length::Auto;
    let is_bottom_auto = style.bottom == Length::Auto;
    let is_margin_t_auto = style.margin_top == Length::Auto;
    let is_margin_b_auto = style.margin_bottom == Length::Auto;

    // In CSS 2.1 §8.3, percentage margins are relative to containing block WIDTH (pad_w)
    let margin_t = if is_margin_t_auto {
        0.0
    } else {
        style
            .margin_top
            .to_px_with_viewport(font_size, root_font_size, pad_w, pad_h)
    };
    let margin_b = if is_margin_b_auto {
        0.0
    } else {
        style
            .margin_bottom
            .to_px_with_viewport(font_size, root_font_size, pad_w, pad_h)
    };

    // If both top and bottom are specified and height is auto, height expands to fill the span
    let has_top_bottom_auto_height =
        !is_top_auto && !is_bottom_auto && style.height == Length::Auto && allows_stretch_h;
    let mut stretched_h = None;
    if has_top_bottom_auto_height {
        let non_content_v = box_node.dimensions.padding.top
            + box_node.dimensions.padding.bottom
            + box_node.dimensions.border.top
            + box_node.dimensions.border.bottom;
        let top_px = calc_top_px(&style.top);
        let bottom_px = calc_bottom_px(&style.bottom);
        let tentative_h =
            (pad_h - top_px - bottom_px - margin_t - margin_b - non_content_v).max(0.0);
        let mut clamped_h = tentative_h;
        if style.max_height != Length::Auto {
            let max_h =
                style
                    .max_height
                    .to_px_with_viewport(font_size, root_font_size, pad_h, pad_h);
            let max_content_h = if style.box_sizing == BoxSizing::BorderBox {
                (max_h - non_content_v).max(0.0)
            } else {
                max_h
            };
            clamped_h = clamped_h.min(max_content_h);
        }
        if style.min_height != Length::Auto {
            let min_h =
                style
                    .min_height
                    .to_px_with_viewport(font_size, root_font_size, pad_h, pad_h);
            let min_content_h = if style.box_sizing == BoxSizing::BorderBox {
                (min_h - non_content_v).max(0.0)
            } else {
                min_h
            };
            clamped_h = clamped_h.max(min_content_h);
        }
        box_node.dimensions.content.size.height = clamped_h;
        stretched_h = Some(clamped_h);
    }

    let border_box_w = box_node.dimensions.border_box().width();
    let border_box_h = box_node.dimensions.border_box().height();

    let is_bottom_anchored_static_y = box_node.is_static_bottom_anchored;

    let border_box_x = if !is_left_auto && !is_right_auto {
        let left_px = calc_left_px(&style.left);
        let right_px = calc_right_px(&style.right);
        if is_margin_l_auto && is_margin_r_auto {
            let free_space = pad_w - left_px - right_px - border_box_w;
            let m = (free_space / 2.0).max(0.0);
            box_node.dimensions.margin.left = m;
            box_node.dimensions.margin.right = m;
            pad_box.x() + left_px + m
        } else if is_margin_l_auto {
            let m = (pad_w - left_px - right_px - border_box_w - margin_r).max(0.0);
            box_node.dimensions.margin.left = m;
            box_node.dimensions.margin.right = margin_r;
            pad_box.x() + left_px + m
        } else if is_margin_r_auto {
            box_node.dimensions.margin.left = margin_l;
            box_node.dimensions.margin.right =
                (pad_w - left_px - right_px - border_box_w - margin_l).max(0.0);
            pad_box.x() + left_px + margin_l
        } else {
            box_node.dimensions.margin.left = margin_l;
            box_node.dimensions.margin.right = margin_r;
            let (align_x, overflow_x) =
                resolve_alignment_axis(is_x_block_axis, &style, cb_wm, cb_dir, elem_wm, elem_dir);
            compute_aligned_offset(
                pad_box.x() + left_px,
                pad_box.right() - right_px,
                pad_box.x(),
                pad_box.right(),
                border_box_w,
                if start_is_min_x { margin_l } else { margin_r },
                if start_is_min_x { margin_r } else { margin_l },
                align_x,
                overflow_x,
                start_is_min_x,
            )
        }
    } else if !is_left_auto {
        let left_px = calc_left_px(&style.left);
        box_node.dimensions.margin.left = margin_l;
        box_node.dimensions.margin.right = margin_r;
        pad_box.x() + left_px + margin_l
    } else if !is_right_auto {
        let right_px = calc_right_px(&style.right);
        box_node.dimensions.margin.left = margin_l;
        box_node.dimensions.margin.right = margin_r;
        pad_box.right() - right_px - margin_r - border_box_w
    } else {
        box_node.dimensions.margin.left = margin_l;
        box_node.dimensions.margin.right = margin_r;
        let base_x = if is_top_layer {
            match style.writing_mode {
                WritingMode::HorizontalTb => {
                    if style.direction == Direction::Rtl {
                        pad_box.right() - border_box_w
                    } else {
                        pad_box.left()
                    }
                }
                WritingMode::VerticalRl | WritingMode::SidewaysRl => pad_box.right() - border_box_w,
                WritingMode::VerticalLr | WritingMode::SidewaysLr => pad_box.left(),
            }
        } else if box_node.containing_inline_id.is_some()
            || static_x != 0.0
            || containing_block.content.x() == 0.0
        {
            if !style.writing_mode.is_vertical() && is_bottom_anchored_static_y {
                static_x - border_box_w
            } else {
                static_x
            }
        } else {
            containing_block.content.x()
        };
        base_x + margin_l
    };

    let is_bottom_anchored_auto_height =
        is_top_auto && !is_bottom_auto && style.height == Length::Auto;

    let border_box_y = if !is_top_auto && !is_bottom_auto {
        let top_px = calc_top_px(&style.top);
        let bottom_px = calc_bottom_px(&style.bottom);
        if is_margin_t_auto && is_margin_b_auto {
            let free_space = pad_h - top_px - bottom_px - border_box_h;
            let m = (free_space / 2.0).max(0.0);
            box_node.dimensions.margin.top = m;
            box_node.dimensions.margin.bottom = m;
            pad_box.y() + top_px + m
        } else if is_margin_t_auto {
            let m = (pad_h - top_px - bottom_px - border_box_h - margin_b).max(0.0);
            box_node.dimensions.margin.top = m;
            box_node.dimensions.margin.bottom = margin_b;
            pad_box.y() + top_px + m
        } else if is_margin_b_auto {
            box_node.dimensions.margin.top = margin_t;
            box_node.dimensions.margin.bottom =
                (pad_h - top_px - bottom_px - border_box_h - margin_t).max(0.0);
            pad_box.y() + top_px + margin_t
        } else {
            box_node.dimensions.margin.top = margin_t;
            box_node.dimensions.margin.bottom = margin_b;
            let (align_y, overflow_y) =
                resolve_alignment_axis(is_y_block_axis, &style, cb_wm, cb_dir, elem_wm, elem_dir);
            compute_aligned_offset(
                pad_box.y() + top_px,
                pad_box.bottom() - bottom_px,
                pad_box.y(),
                pad_box.bottom(),
                border_box_h,
                if start_is_min_y { margin_t } else { margin_b },
                if start_is_min_y { margin_b } else { margin_t },
                align_y,
                overflow_y,
                start_is_min_y,
            )
        }
    } else if !is_top_auto {
        let top_px = calc_top_px(&style.top);
        box_node.dimensions.margin.top = margin_t;
        box_node.dimensions.margin.bottom = margin_b;
        pad_box.y() + top_px + margin_t
    } else if !is_bottom_auto {
        let bottom_px = calc_bottom_px(&style.bottom);
        box_node.dimensions.margin.top = margin_t;
        box_node.dimensions.margin.bottom = margin_b;
        if is_bottom_anchored_auto_height {
            let base_y = if static_y >= containing_block.content.y() {
                static_y
            } else {
                containing_block.content.y()
            };
            base_y + margin_t
        } else {
            pad_box.bottom() - bottom_px - margin_b - border_box_h
        }
    } else {
        box_node.dimensions.margin.top = margin_t;
        box_node.dimensions.margin.bottom = margin_b;
        let base_y = if is_top_layer {
            match style.writing_mode {
                WritingMode::HorizontalTb => pad_box.top(),
                WritingMode::VerticalLr | WritingMode::VerticalRl => {
                    if style.direction == Direction::Rtl {
                        pad_box.bottom() - border_box_h
                    } else {
                        pad_box.top()
                    }
                }
                WritingMode::SidewaysLr => {
                    if style.direction == Direction::Ltr {
                        pad_box.bottom() - border_box_h
                    } else {
                        pad_box.top()
                    }
                }
                WritingMode::SidewaysRl => {
                    if style.direction == Direction::Rtl {
                        pad_box.bottom() - border_box_h
                    } else {
                        pad_box.top()
                    }
                }
            }
        } else if box_node.containing_inline_id.is_some()
            || static_y != 0.0
            || containing_block.content.y() == 0.0
        {
            if style.writing_mode.is_vertical() && is_bottom_anchored_static_y {
                static_y - border_box_h
            } else {
                static_y
            }
        } else {
            containing_block.content.y()
        };
        base_y + margin_t
    };

    let mut final_box_x = border_box_x;
    let mut final_box_y = border_box_y;

    // CSS Anchor Positioning & @position-try fallbacks
    let overflows = final_box_y + border_box_h > pad_box.bottom()
        || final_box_y < pad_box.top()
        || final_box_x + border_box_w > pad_box.right()
        || final_box_x < pad_box.x();

    if overflows && !style.position_try_fallbacks().is_empty() {
        for fallback in style.position_try_fallbacks() {
            let fb_clean = fallback.trim();
            if fb_clean.eq_ignore_ascii_case("flip-block") {
                if let Length::Anchor {
                    name_id,
                    side,
                    offset,
                } = style.top
                {
                    let flipped_side = match side {
                        mango_css::values::AnchorSide::Bottom => mango_css::values::AnchorSide::Top,
                        mango_css::values::AnchorSide::Top => mango_css::values::AnchorSide::Bottom,
                        s => s,
                    };
                    if let Some(target_y) = resolve_anchor_coord(
                        &Length::Anchor {
                            name_id,
                            side: flipped_side,
                            offset,
                        },
                        false,
                        default_anchor,
                    ) {
                        let test_y = if side == mango_css::values::AnchorSide::Bottom {
                            target_y - margin_b - border_box_h
                        } else {
                            target_y + margin_t
                        };
                        if test_y >= pad_box.top() && test_y + border_box_h <= pad_box.bottom() {
                            final_box_y = test_y;
                            break;
                        }
                    }
                }
            } else if fb_clean.eq_ignore_ascii_case("flip-inline") {
                if let Length::Anchor {
                    name_id,
                    side,
                    offset,
                } = style.left
                {
                    let flipped_side = match side {
                        mango_css::values::AnchorSide::Right => mango_css::values::AnchorSide::Left,
                        mango_css::values::AnchorSide::Left => mango_css::values::AnchorSide::Right,
                        s => s,
                    };
                    if let Some(target_x) = resolve_anchor_coord(
                        &Length::Anchor {
                            name_id,
                            side: flipped_side,
                            offset,
                        },
                        true,
                        default_anchor,
                    ) {
                        let test_x = if side == mango_css::values::AnchorSide::Right {
                            target_x - margin_r - border_box_w
                        } else {
                            target_x + margin_l
                        };
                        if test_x >= pad_box.x() && test_x + border_box_w <= pad_box.right() {
                            final_box_x = test_x;
                            break;
                        }
                    }
                }
            }
        }
    }

    // Set content box origin from border box origin before laying out children
    let content_x =
        final_box_x + box_node.dimensions.border.left + box_node.dimensions.padding.left;
    let content_y = final_box_y + box_node.dimensions.border.top + box_node.dimensions.padding.top;
    box_node.dimensions.content.origin = Point::new(content_x, content_y);

    let is_flex_or_grid = matches!(
        style.display,
        Display::Flex
            | Display::InlineFlex
            | Display::Grid
            | Display::InlineGrid
            | Display::GridLanes
            | Display::InlineGridLanes
    );

    if let Some(sh) = stretched_h {
        box_node.dimensions.content.size.height = sh;
    }
    if let Some(sw) = stretched_w {
        box_node.dimensions.content.size.width = sw;
    }

    if matches!(style.display, Display::Table | Display::InlineTable)
        || box_node.tag_name.as_deref() == Some("table")
    {
        crate::table_flow::layout_table(box_node, cb, float_ctx);
    } else if matches!(style.display, Display::Flex | Display::InlineFlex) {
        crate::flex_flow::layout_flex(box_node, cb, float_ctx);
        if let Some(sh) = stretched_h {
            box_node.dimensions.content.size.height = sh;
        }
        if let Some(sw) = stretched_w {
            box_node.dimensions.content.size.width = sw;
        }
    } else if matches!(
        style.display,
        Display::Grid | Display::InlineGrid | Display::GridLanes | Display::InlineGridLanes
    ) {
        crate::grid_flow::layout_grid(box_node, cb, float_ctx);
    } else {
        layout_block_children(box_node, cb, float_ctx);
        if let Some(sh) = stretched_h {
            box_node.dimensions.content.size.height = sh;
        } else if !has_top_bottom_auto_height {
            calculate_block_height(box_node, cb);
        }
        if let Some(sw) = stretched_w {
            box_node.dimensions.content.size.width = sw;
        }
        center_button_children(box_node);
    }

    if is_bottom_anchored_auto_height {
        let bottom_px = calc_bottom_px(&style.bottom);
        let actual_border_box_h = box_node.dimensions.border_box().height();
        let actual_box_y = pad_box.bottom() - bottom_px - margin_b - actual_border_box_h;
        let actual_content_y =
            actual_box_y + box_node.dimensions.border.top + box_node.dimensions.padding.top;
        let dy = actual_content_y - box_node.dimensions.content.y();
        box_node.dimensions.content.origin.y = actual_content_y;
        shift_descendants(box_node, 0.0, dy);
    }

    if !is_top_auto && !is_bottom_auto && !has_top_bottom_auto_height {
        let top_px = calc_top_px(&style.top);
        let bottom_px = calc_bottom_px(&style.bottom);
        let actual_border_box_h = box_node.dimensions.border_box().height();
        let actual_box_y = if is_margin_t_auto && is_margin_b_auto {
            let free_space = (pad_h - top_px - bottom_px - actual_border_box_h).max(0.0);
            let m = free_space / 2.0;
            box_node.dimensions.margin.top = m;
            box_node.dimensions.margin.bottom = m;
            pad_box.y() + top_px + m
        } else if is_margin_t_auto {
            let m = (pad_h - top_px - bottom_px - actual_border_box_h - margin_b).max(0.0);
            box_node.dimensions.margin.top = m;
            box_node.dimensions.margin.bottom = margin_b;
            pad_box.y() + top_px + m
        } else if is_margin_b_auto {
            let m = (pad_h - top_px - bottom_px - actual_border_box_h - margin_t).max(0.0);
            box_node.dimensions.margin.top = margin_t;
            box_node.dimensions.margin.bottom = m;
            pad_box.y() + top_px + margin_t
        } else {
            box_node.dimensions.margin.top = margin_t;
            box_node.dimensions.margin.bottom = margin_b;
            let (align_y, overflow_y) =
                resolve_alignment_axis(is_y_block_axis, &style, cb_wm, cb_dir, elem_wm, elem_dir);
            compute_aligned_offset(
                pad_box.y() + top_px,
                pad_box.bottom() - bottom_px,
                pad_box.y(),
                pad_box.bottom(),
                actual_border_box_h,
                if start_is_min_y { margin_t } else { margin_b },
                if start_is_min_y { margin_b } else { margin_t },
                align_y,
                overflow_y,
                start_is_min_y,
            )
        };
        let actual_content_y =
            actual_box_y + box_node.dimensions.border.top + box_node.dimensions.padding.top;
        let dy = actual_content_y - box_node.dimensions.content.y();
        if dy.abs() > 0.001 {
            box_node.dimensions.content.origin.y = actual_content_y;
            shift_descendants(box_node, 0.0, dy);
        }
    }

    if !is_left_auto && !is_right_auto && !has_left_right_auto_width {
        let left_px = calc_left_px(&style.left);
        let right_px = calc_right_px(&style.right);
        let actual_border_box_w = box_node.dimensions.border_box().width();
        let actual_box_x = if is_margin_l_auto && is_margin_r_auto {
            let free_space = (pad_w - left_px - right_px - actual_border_box_w).max(0.0);
            let m = free_space / 2.0;
            box_node.dimensions.margin.left = m;
            box_node.dimensions.margin.right = m;
            pad_box.x() + left_px + m
        } else if is_margin_l_auto {
            let m = (pad_w - left_px - right_px - actual_border_box_w - margin_r).max(0.0);
            box_node.dimensions.margin.left = m;
            box_node.dimensions.margin.right = margin_r;
            pad_box.x() + left_px + m
        } else if is_margin_r_auto {
            let m = (pad_w - left_px - right_px - actual_border_box_w - margin_l).max(0.0);
            box_node.dimensions.margin.left = margin_l;
            box_node.dimensions.margin.right = m;
            pad_box.x() + left_px + margin_l
        } else {
            box_node.dimensions.margin.left = margin_l;
            box_node.dimensions.margin.right = margin_r;
            let (align_x, overflow_x) =
                resolve_alignment_axis(is_x_block_axis, &style, cb_wm, cb_dir, elem_wm, elem_dir);
            compute_aligned_offset(
                pad_box.x() + left_px,
                pad_box.right() - right_px,
                pad_box.x(),
                pad_box.right(),
                actual_border_box_w,
                if start_is_min_x { margin_l } else { margin_r },
                if start_is_min_x { margin_r } else { margin_l },
                align_x,
                overflow_x,
                start_is_min_x,
            )
        };
        let actual_content_x =
            actual_box_x + box_node.dimensions.border.left + box_node.dimensions.padding.left;
        let dx = actual_content_x - box_node.dimensions.content.x();
        if dx.abs() > 0.001 {
            box_node.dimensions.content.origin.x = actual_content_x;
            shift_descendants(box_node, dx, 0.0);
        }
    }

    let is_static_y = is_top_auto && is_bottom_auto;
    if is_static_y && !is_top_layer {
        if let Some(sp_rect) = box_node.static_position_rect {
            let (align_y, _) =
                resolve_alignment_axis(is_y_block_axis, &style, cb_wm, cb_dir, elem_wm, elem_dir);
            let actual_border_box_h = box_node.dimensions.border_box().height();
            let actual_base_y = if is_y_block_axis {
                match align_y {
                    ResolvedAlignment::Start => sp_rect.y(),
                    ResolvedAlignment::End => sp_rect.y() - actual_border_box_h,
                    ResolvedAlignment::Center => sp_rect.y() - actual_border_box_h / 2.0,
                }
            } else {
                let span_h = sp_rect.height();
                if start_is_min_y {
                    match align_y {
                        ResolvedAlignment::Start => sp_rect.y(),
                        ResolvedAlignment::End => sp_rect.y() + span_h - actual_border_box_h,
                        ResolvedAlignment::Center => {
                            sp_rect.y() + (span_h - actual_border_box_h) / 2.0
                        }
                    }
                } else {
                    match align_y {
                        ResolvedAlignment::Start => sp_rect.y() + span_h - actual_border_box_h,
                        ResolvedAlignment::End => sp_rect.y(),
                        ResolvedAlignment::Center => {
                            sp_rect.y() + (span_h - actual_border_box_h) / 2.0
                        }
                    }
                }
            };
            let actual_box_y = actual_base_y + margin_t;
            let actual_content_y =
                actual_box_y + box_node.dimensions.border.top + box_node.dimensions.padding.top;
            let dy = actual_content_y - box_node.dimensions.content.y();
            if dy.abs() > 0.001 {
                box_node.dimensions.content.origin.y = actual_content_y;
                shift_descendants(box_node, 0.0, dy);
            }
        } else if style.writing_mode.is_vertical() && is_bottom_anchored_static_y {
            let actual_border_box_h = box_node.dimensions.border_box().height();
            let actual_box_y = static_y - actual_border_box_h + margin_t;
            let actual_content_y =
                actual_box_y + box_node.dimensions.border.top + box_node.dimensions.padding.top;
            let dy = actual_content_y - box_node.dimensions.content.y();
            if dy.abs() > 0.001 {
                box_node.dimensions.content.origin.y = actual_content_y;
                shift_descendants(box_node, 0.0, dy);
            }
        }
    }

    if let Some(name) = style.anchor_name() {
        register_anchor(name, box_node.dimensions.border_box());
    }
    collect_anchors(box_node);

    // Flex and Grid already lay out their out-of-flow positioned children at the end of their pass
    if !is_flex_or_grid {
        layout_positioned_children(box_node, float_ctx);
    }
}
