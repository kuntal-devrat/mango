use super::*;

pub(crate) fn layout_block_children(
    box_node: &mut LayoutBox,
    containing_block: &Dimensions,
    float_ctx: &mut FloatContext,
) {
    if box_node.children.is_empty() {
        return;
    }

    let is_positioned_ancestor = box_node
        .style
        .as_ref()
        .map(|s| {
            !matches!(s.position, Position::Static)
                || !s.transform().is_identity()
                || !s.filter().is_empty()
                || !s.backdrop_filter().is_empty()
                || matches!(
                    s.contain(),
                    mango_css::values::Contain::Paint
                        | mango_css::values::Contain::Strict
                        | mango_css::values::Contain::Layout
                        | mango_css::values::Contain::Content
                )
                || s.will_change()
        })
        .unwrap_or(false);
    let mut child_cb = if is_positioned_ancestor {
        box_node.dimensions
    } else {
        *containing_block
    };

    let has_inlines = box_node.children.iter().any(|c| c.is_inline());

    if has_inlines {
        // Container establishes an inline formatting context
        let inline_height = layout_inline_children(box_node, float_ctx);
        box_node.dimensions.content.size.height = inline_height;
    } else {
        // Check for CSS Multi-column layout (column-count / column-width)
        let col_count_opt = box_node.style.as_ref().and_then(|s| s.column_count());
        let col_width_opt = box_node.style.as_ref().and_then(|s| s.column_width());
        if col_count_opt.is_some() || col_width_opt.is_some() {
            let is_vert = box_node
                .style
                .as_ref()
                .map(|s| s.writing_mode.is_vertical())
                .unwrap_or(false);
            let available_inline = if is_vert {
                box_node.dimensions.content.height()
            } else {
                box_node.dimensions.content.width()
            };
            let font_size = box_node.style.as_ref().map(|s| s.font_size).unwrap_or(16.0);
            let gap = box_node
                .style
                .as_ref()
                .map(|s| s.column_gap().to_px(font_size, 16.0, available_inline))
                .unwrap_or(16.0);

            let resolved_cols = match (col_count_opt, col_width_opt) {
                (Some(c), Some(w_len)) => {
                    let w_px = w_len.to_px(font_size, 16.0, available_inline);
                    if w_px > 0.0 {
                        let max_cols =
                            ((available_inline + gap) / (w_px + gap)).floor().max(1.0) as usize;
                        c.min(max_cols).max(1)
                    } else {
                        c.max(1)
                    }
                }
                (Some(c), None) => c.max(1),
                (None, Some(w_len)) => {
                    let w_px = w_len.to_px(font_size, 16.0, available_inline);
                    if w_px > 0.0 {
                        ((available_inline + gap) / (w_px + gap)).floor().max(1.0) as usize
                    } else {
                        1
                    }
                }
                (None, None) => 1,
            };

            if resolved_cols > 1 {
                layout_multicol_children(box_node, resolved_cols, gap, float_ctx);
                return;
            }
        }

        // Block formatting context: layout children vertically with margin collapsing
        let is_ol = box_node.tag_name.as_deref() == Some("ol");
        let mut ol_idx = 1;
        if is_ol {
            for child in &mut box_node.children {
                if child.tag_name.as_deref() == Some("li") {
                    child
                        .attributes
                        .push(("_mango_list_index".into(), ol_idx.to_string()));
                    ol_idx += 1;
                }
            }
        }

        let is_vert_wm = box_node
            .style
            .as_ref()
            .map(|s| s.writing_mode.is_vertical())
            .unwrap_or(false);
        let is_vert_rl = box_node
            .style
            .as_ref()
            .map(|s| {
                matches!(
                    s.writing_mode,
                    WritingMode::VerticalRl | WritingMode::SidewaysRl
                )
            })
            .unwrap_or(false);
        let mut cursor_x = if is_vert_rl {
            box_node.dimensions.content.right()
        } else {
            box_node.dimensions.content.x()
        };
        let mut cursor_y = box_node.dimensions.content.y();
        let mut prev_margin_bottom = 0.0f32;
        let mut prev_margin_block_end_vert = 0.0f32;
        let mut in_flow_count = 0;
        let mut seen_non_empty_in_flow = false;
        let container_wm = box_node
            .style
            .as_ref()
            .map(|s| s.writing_mode)
            .unwrap_or(containing_block.writing_mode);

        let mut container_dims = box_node.dimensions;
        container_dims.in_table_first_pass = containing_block.in_table_first_pass;
        if containing_block.height_indefinite
            || (box_node
                .style
                .as_ref()
                .map(|s| {
                    s.height == Length::Auto
                        && !matches!(s.position, Position::Absolute | Position::Fixed)
                })
                .unwrap_or(true)
                && box_node.dimensions.content.height() <= 0.0)
        {
            container_dims.height_indefinite = true;
        }
        if let Some(s) = &box_node.style {
            let has_definite_h = !matches!(s.height, Length::Auto);
            let has_overflowing_h = has_definite_h
                && box_node.children.iter().any(|c| {
                    c.style.as_ref().is_some_and(|cs| match cs.height {
                        Length::Px(px) => px > container_dims.content.size.height,
                        _ => false,
                    })
                });
            if s.overflow_y == mango_css::values::Overflow::Scroll
                || (s.overflow_y == mango_css::values::Overflow::Auto && has_overflowing_h)
            {
                container_dims.content.size.width =
                    (container_dims.content.size.width - 6.0).max(0.0);
            }
            if s.overflow_x == mango_css::values::Overflow::Scroll {
                container_dims.content.size.height =
                    (container_dims.content.size.height - 6.0).max(0.0);
            }
        }
        if container_dims.content.size.height == 0.0
            && let Some(style) = &box_node.style
        {
            let fs = style.font_size;
            let rfs = style.root_font_size;
            let non_v =
                box_node.dimensions.padding.vertical() + box_node.dimensions.border.vertical();
            match style.height {
                Length::Px(px) if px >= 0.0 => {
                    container_dims.content.size.height = if style.box_sizing == BoxSizing::BorderBox
                    {
                        (px - non_v).max(0.0)
                    } else {
                        px
                    };
                }
                Length::Rem(rem) if rem >= 0.0 => {
                    let h = rem * rfs;
                    container_dims.content.size.height = if style.box_sizing == BoxSizing::BorderBox
                    {
                        (h - non_v).max(0.0)
                    } else {
                        h
                    };
                }
                Length::Em(em) if em >= 0.0 => {
                    let h = em * fs;
                    container_dims.content.size.height = if style.box_sizing == BoxSizing::BorderBox
                    {
                        (h - non_v).max(0.0)
                    } else {
                        h
                    };
                }
                _ => {
                    if let Some(ratio) = style.aspect_ratio()
                        && ratio > 0.0
                        && container_dims.content.size.width > 0.0
                    {
                        container_dims.content.size.height =
                            (container_dims.content.size.width / ratio).max(0.0);
                    } else if style.writing_mode != WritingMode::HorizontalTb
                        && !matches!(style.position, Position::Absolute | Position::Fixed)
                        && style.float == Float::None
                        && containing_block.content.height() > 0.0
                    {
                        // In vertical writing modes, the inline axis is vertical (height)
                        // An in-flow block box with height: auto expands to fill definite containing block height
                        container_dims.content.size.height =
                            (containing_block.content.height() - non_v).max(0.0);
                    }
                }
            }
        }
        let box_establishes_bfc = establishes_bfc(box_node);
        let box_traps_fixed = box_node
            .style
            .as_ref()
            .map(|s| {
                !s.transform().is_identity()
                    || !s.filter().is_empty()
                    || !s.backdrop_filter().is_empty()
                    || matches!(
                        s.contain(),
                        mango_css::values::Contain::Paint
                            | mango_css::values::Contain::Strict
                            | mango_css::values::Contain::Layout
                            | mango_css::values::Contain::Content
                    )
                    || s.will_change()
            })
            .unwrap_or(false);

        let can_parallel = !float_ctx.has_floats()
            && !is_vert_wm
            && box_node.children.len() >= 4
            && box_node.children.iter().all(|c| {
                let s = c.style.as_ref();
                let disp = s.map(|s| s.display);
                matches!(
                    disp,
                    Some(Display::Flex)
                        | Some(Display::InlineFlex)
                        | Some(Display::Grid)
                        | Some(Display::InlineGrid)
                        | Some(Display::GridLanes)
                        | Some(Display::InlineGridLanes)
                ) && !c.is_out_of_flow()
                    && s.map(|s| s.float == Float::None && s.clear == Clear::None)
                        .unwrap_or(true)
            });

        if can_parallel {
            use rayon::prelude::*;
            let ctx = crate::ParallelLayoutContext::capture(false);
            let fixed_cb = box_node.fixed_containing_block;
            let anchors: Vec<Vec<(String, mango_core::Rect)>> = box_node
                .children
                .par_iter_mut()
                .map(|child| {
                    ctx.run(|| {
                        format_independent_child(
                            child,
                            &container_dims,
                            &child_cb,
                            box_traps_fixed,
                            fixed_cb,
                        );
                    })
                    .1
                })
                .collect();
            for batch in anchors {
                crate::block_flow::anchor::extend_anchors(batch);
            }

            for child in box_node.children.iter_mut() {
                // Margin collapsing with previous sibling (CSS 2.1 §8.3.1)
                let parent_has_top_strut = container_dims.border.top > 0.0
                    || container_dims.padding.top > 0.0
                    || box_establishes_bfc;
                let curr_margin_top = if child.trimmed_margins.top {
                    child.dimensions.margin.top = 0.0;
                    0.0
                } else if !seen_non_empty_in_flow && !parent_has_top_strut {
                    let collapsed = collapsed_margin_top_for_box(child, &container_dims);
                    child.dimensions.margin.top = collapsed;
                    collapsed
                } else {
                    child.dimensions.margin.top
                };

                let is_empty_collapsing = is_empty_block_collapsing_through(child);

                if seen_non_empty_in_flow || (in_flow_count > 0 && parent_has_top_strut) {
                    let collapsed_margin = collapse_margins(prev_margin_bottom, curr_margin_top);
                    if !is_empty_collapsing {
                        cursor_y += collapsed_margin;
                    }
                } else if parent_has_top_strut {
                    if !is_empty_collapsing {
                        cursor_y += curr_margin_top;
                    }
                } else {
                    let parent_has_top_trim = box_node
                        .style
                        .as_ref()
                        .map(|s| {
                            let mt = s.margin_trim();
                            mt.split_whitespace()
                                .any(|t| t == "block" || t == "block-start")
                        })
                        .unwrap_or(false);
                    if !parent_has_top_trim {
                        let collapsed =
                            collapse_margins(box_node.dimensions.margin.top, curr_margin_top);
                        let diff = collapsed - box_node.dimensions.margin.top;
                        if diff > 0.0 {
                            box_node.dimensions.margin.top = collapsed;
                            box_node.dimensions.content.origin.y += diff;
                            container_dims.content.origin.y = box_node.dimensions.content.origin.y;
                        }
                    }
                    cursor_y = box_node.dimensions.content.origin.y;
                }
                in_flow_count += 1;

                let child_offset_y = if is_empty_collapsing {
                    if seen_non_empty_in_flow || (in_flow_count > 1 && parent_has_top_strut) {
                        collapse_margins(prev_margin_bottom, curr_margin_top)
                    } else if parent_has_top_strut {
                        curr_margin_top
                    } else {
                        0.0
                    }
                } else {
                    seen_non_empty_in_flow = true;
                    0.0
                };
                let target_child_y = cursor_y
                    + child_offset_y
                    + child.dimensions.border.top
                    + child.dimensions.padding.top;
                let dy = target_child_y - child.dimensions.content.origin.y;
                if dy != 0.0 {
                    translate_box(child, 0.0, dy);
                }

                let in_flow_bottom = child.dimensions.border_box().bottom();

                let child_pos = child
                    .style
                    .as_ref()
                    .map(|s| s.position)
                    .unwrap_or(Position::Static);
                if child_pos == Position::Relative {
                    apply_relative_offset(child, &container_dims);
                }

                cursor_y = in_flow_bottom;
                if child.trimmed_margins.bottom {
                    child.dimensions.margin.bottom = 0.0;
                }
                prev_margin_bottom = child.dimensions.margin.bottom;
            }
        } else {
            for child in box_node.children.iter_mut() {
                if box_traps_fixed {
                    child.fixed_containing_block = Some(box_node.dimensions);
                } else if box_node.fixed_containing_block.is_some() {
                    child.fixed_containing_block = box_node.fixed_containing_block;
                }
                let child_pos = child
                    .style
                    .as_ref()
                    .map(|s| s.position)
                    .unwrap_or(Position::Static);
                if matches!(child_pos, Position::Absolute | Position::Fixed) {
                    // Absolutely/fixed positioned elements are out-of-flow; record static position before skipping (CSS 2.1 § 10.6.4)
                    let is_inline_level = child.box_type.is_inline()
                        || child
                            .style
                            .as_ref()
                            .map(|s| s.original_display.is_inline_level())
                            .unwrap_or(false);

                    let wm = box_node
                        .style
                        .as_ref()
                        .map(|s| s.writing_mode)
                        .unwrap_or(containing_block.writing_mode);
                    let is_vert = wm.is_vertical();
                    let cont_x = container_dims.content.x();
                    let cont_y = container_dims.content.y();
                    let cont_w = container_dims.content.width();
                    let cont_h = container_dims.content.height();
                    let is_container_rtl = box_node
                        .style
                        .as_ref()
                        .map(|s| s.direction == Direction::Rtl)
                        .unwrap_or(false);

                    if is_inline_level {
                        if is_vert {
                            let cur_x = cursor_x;
                            let (min_y, max_y) =
                                float_ctx.available_span(cur_x, 1.0, cont_y, cont_h);
                            let text_align = box_node
                                .style
                                .as_ref()
                                .map(|s| s.text_align)
                                .unwrap_or(TextAlign::Start);
                            let static_y = match text_align {
                                TextAlign::Center => (min_y + max_y) / 2.0,
                                TextAlign::Right => max_y,
                                TextAlign::Left => min_y,
                                TextAlign::Start => {
                                    if is_container_rtl {
                                        max_y
                                    } else {
                                        min_y
                                    }
                                }
                                TextAlign::End => {
                                    if is_container_rtl {
                                        min_y
                                    } else {
                                        max_y
                                    }
                                }
                                _ => {
                                    if is_container_rtl {
                                        max_y
                                    } else {
                                        min_y
                                    }
                                }
                            };
                            child.dimensions.content.origin.x = cur_x;
                            child.dimensions.content.origin.y = static_y;
                            if is_container_rtl {
                                child.is_static_bottom_anchored = true;
                            }
                        } else {
                            let cur_y = cursor_y + prev_margin_bottom;
                            let (min_x, max_x) =
                                float_ctx.available_span(cur_y, 1.0, cont_x, cont_w);
                            let text_align = box_node
                                .style
                                .as_ref()
                                .map(|s| s.text_align)
                                .unwrap_or(TextAlign::Start);
                            let static_x = match text_align {
                                TextAlign::Center => (min_x + max_x) / 2.0,
                                TextAlign::Right => max_x,
                                TextAlign::Left => min_x,
                                TextAlign::Start => {
                                    if is_container_rtl {
                                        max_x
                                    } else {
                                        min_x
                                    }
                                }
                                TextAlign::End => {
                                    if is_container_rtl {
                                        min_x
                                    } else {
                                        max_x
                                    }
                                }
                                _ => {
                                    if is_container_rtl {
                                        max_x
                                    } else {
                                        min_x
                                    }
                                }
                            };
                            child.dimensions.content.origin.x = static_x;
                            child.dimensions.content.origin.y = cur_y;
                            if is_container_rtl {
                                child.is_static_bottom_anchored = true;
                            }
                        }
                    } else {
                        if is_vert {
                            child.dimensions.content.origin.x = cursor_x;
                            child.dimensions.content.origin.y = cont_y;
                            child.static_position_rect = Some(mango_core::Rect::new(
                                cursor_x,
                                cont_y,
                                0.0,
                                container_dims.content.height(),
                            ));
                        } else {
                            let is_rtl = container_dims.direction == Direction::Rtl;
                            let static_x = if is_rtl {
                                cont_x + container_dims.content.width()
                            } else {
                                cont_x
                            };
                            child.dimensions.content.origin.x = static_x;
                            child.dimensions.content.origin.y = cursor_y + prev_margin_bottom;
                            if is_rtl {
                                child.is_static_bottom_anchored = true;
                            }
                            child.static_position_rect = Some(mango_core::Rect::new(
                                cont_x,
                                cursor_y + prev_margin_bottom,
                                container_dims.content.width(),
                                0.0,
                            ));
                        }
                    }
                    child.static_position = Some(child.dimensions.content.origin);
                    continue;
                }

                let child_float = child.style.as_ref().map(|s| s.float).unwrap_or(Float::None);
                if child_float != Float::None {
                    let float_start_y = cursor_y + prev_margin_bottom;
                    layout_single_float(child, &container_dims, float_start_y, float_ctx);
                    continue;
                }

                // Normal in-flow child: apply clearance from active floats
                let clear = child.style.as_ref().map(|s| s.clear).unwrap_or(Clear::None);
                let cleared_y = float_ctx.apply_clearance(cursor_y, clear);
                let has_clearance =
                    clear != Clear::None && (cleared_y > cursor_y || float_ctx.has_floats());
                cursor_y = cleared_y;
                if clear != Clear::None {
                    prev_margin_bottom = 0.0;
                }

                // Calculate child horizontal dimensions
                calculate_block_width(child, &container_dims);

                // Margin collapsing with previous sibling (CSS 2.1 §8.3.1)
                let parent_has_top_strut = container_dims.border.top > 0.0
                    || container_dims.padding.top > 0.0
                    || box_establishes_bfc
                    || has_clearance;
                let curr_margin_top = if child.trimmed_margins.top {
                    child.dimensions.margin.top = 0.0;
                    0.0
                } else if !seen_non_empty_in_flow && !parent_has_top_strut {
                    let collapsed = collapsed_margin_top_for_box(child, &container_dims);
                    child.dimensions.margin.top = collapsed;
                    collapsed
                } else {
                    child.dimensions.margin.top
                };

                let is_empty_collapsing = if is_vert_wm {
                    crate::box_tree::margin_trim::is_self_collapsing(child, container_wm)
                } else {
                    is_empty_block_collapsing_through(child)
                };

                if is_vert_wm {
                    if !is_vert_rl {
                        let parent_has_left_strut = container_dims.border.left > 0.0
                            || container_dims.padding.left > 0.0
                            || box_establishes_bfc;
                        let curr_m_left = if child.trimmed_margins.left {
                            child.dimensions.margin.left = 0.0;
                            0.0
                        } else {
                            child.dimensions.margin.left
                        };
                        if seen_non_empty_in_flow || (in_flow_count > 0 && parent_has_left_strut) {
                            let collapsed =
                                collapse_margins(prev_margin_block_end_vert, curr_m_left);
                            if !is_empty_collapsing {
                                cursor_x += collapsed;
                            }
                        } else if parent_has_left_strut && !is_empty_collapsing {
                            cursor_x += curr_m_left;
                        }
                    }
                } else if seen_non_empty_in_flow || (in_flow_count > 0 && parent_has_top_strut) {
                    let collapsed_margin = collapse_margins(prev_margin_bottom, curr_margin_top);
                    if !is_empty_collapsing {
                        cursor_y += collapsed_margin;
                    }
                } else if parent_has_top_strut {
                    if !is_empty_collapsing {
                        cursor_y += curr_margin_top;
                    }
                } else {
                    let parent_has_top_trim = box_node
                        .style
                        .as_ref()
                        .map(|s| {
                            let mt = s.margin_trim();
                            mt.split_whitespace()
                                .any(|t| t == "block" || t == "block-start")
                        })
                        .unwrap_or(false);
                    if !parent_has_top_trim {
                        let collapsed =
                            collapse_margins(box_node.dimensions.margin.top, curr_margin_top);
                        let diff = collapsed - box_node.dimensions.margin.top;
                        if diff > 0.0 {
                            box_node.dimensions.margin.top = collapsed;
                            box_node.dimensions.content.origin.y += diff;
                            container_dims.content.origin.y = box_node.dimensions.content.origin.y;
                            if is_positioned_ancestor {
                                child_cb = box_node.dimensions;
                            }
                        }
                    }
                    cursor_y = box_node.dimensions.content.origin.y;
                }
                in_flow_count += 1;

                // Pre-calculate definite/tentative height for child before positioning so
                // descendants resolving percentage heights AND bottom-aligned vertical
                // writing-mode children (`sideways-lr`, `rtl` in vertical modes) use the true height.
                if let Some(child_style) = &child.style {
                    if child_style.height != Length::Auto {
                        let font_size = child_style.font_size;
                        let root_font_size = child_style.root_font_size;
                        let cb_h = container_dims.content.height();
                        let is_pct_indefinite = child_style.height.has_percent()
                            && (container_dims.height_indefinite
                                || (cb_h <= 0.0
                                    && !matches!(
                                        child_style.position,
                                        Position::Absolute | Position::Fixed
                                    )));
                        if !is_pct_indefinite {
                            let (_, vp_h) = mango_css::get_current_viewport();
                            let eff_cb_h = if cb_h > 0.0 {
                                cb_h
                            } else if matches!(
                                child_style.position,
                                Position::Absolute | Position::Fixed
                            ) {
                                vp_h
                            } else {
                                0.0
                            };
                            let tentative_h = child_style.height.to_px_with_viewport(
                                font_size,
                                root_font_size,
                                eff_cb_h,
                                vp_h,
                            );
                            let non_content_v = child.dimensions.padding.vertical()
                                + child.dimensions.border.vertical();
                            let content_h = if child_style.box_sizing == BoxSizing::BorderBox {
                                (tentative_h - non_content_v).max(0.0)
                            } else {
                                tentative_h.max(0.0)
                            };
                            child.dimensions.content.size.height = content_h;
                        }
                    } else if is_vert_wm && container_dims.content.height() > 0.0 {
                        let non_content_v = child.dimensions.padding.vertical()
                            + child.dimensions.border.vertical();
                        child.dimensions.content.size.height =
                            (container_dims.content.height() - non_content_v).max(0.0);
                    }
                }

                // Position child
                let is_right_aligned = matches!(
                    box_node.style.as_ref().map(|s| s.writing_mode),
                    Some(WritingMode::VerticalRl | WritingMode::SidewaysRl)
                ) || (box_node.style.as_ref().map(|s| s.writing_mode)
                    == Some(WritingMode::HorizontalTb)
                    && box_node.style.as_ref().map(|s| s.direction) == Some(Direction::Rtl));

                let child_establishes_bfc = establishes_bfc(child);
                if child_establishes_bfc && float_ctx.has_floats() && !is_vert_wm {
                    let mut current_y = cursor_y;
                    let child_w = child.dimensions.border_box().width()
                        + if is_right_aligned {
                            child.dimensions.margin.right.max(0.0)
                        } else {
                            child.dimensions.margin.left.max(0.0)
                        };
                    let is_auto_w = child
                        .style
                        .as_ref()
                        .map(|s| s.width == Length::Auto)
                        .unwrap_or(false);

                    loop {
                        let (min_x, max_x) = float_ctx.available_span(
                            current_y,
                            0.0,
                            container_dims.content.x(),
                            container_dims.content.width(),
                        );
                        let avail_w = (max_x - min_x).max(0.0);
                        if !is_auto_w && child_w > avail_w + 0.001 {
                            if let Some(next_y) = float_ctx.next_vertical_opportunity(current_y) {
                                current_y = next_y;
                                continue;
                            }
                        }
                        cursor_y = current_y;
                        break;
                    }

                    if is_auto_w {
                        let (min_x, max_x) = float_ctx.available_span(
                            cursor_y,
                            0.0,
                            container_dims.content.x(),
                            container_dims.content.width(),
                        );
                        let non_content_h = child.dimensions.padding.horizontal()
                            + child.dimensions.border.horizontal()
                            + child.dimensions.margin.horizontal();
                        let avail_w = (max_x - min_x).max(0.0);
                        child.dimensions.content.size.width = (avail_w - non_content_h).max(0.0);
                    }
                }

                let (child_x, child_y) = if is_vert_wm {
                    let cx = if is_vert_rl {
                        cursor_x
                            - child.dimensions.margin.right
                            - child.dimensions.border_box().width()
                            + child.dimensions.border.left
                            + child.dimensions.padding.left
                    } else if is_empty_collapsing {
                        cursor_x + child.dimensions.border.left + child.dimensions.padding.left
                    } else {
                        cursor_x + child.dimensions.border.left + child.dimensions.padding.left
                    };
                    let wm = box_node
                        .style
                        .as_ref()
                        .map(|s| s.writing_mode)
                        .unwrap_or(containing_block.writing_mode);
                    let dir = box_node
                        .style
                        .as_ref()
                        .map(|s| s.direction)
                        .unwrap_or(containing_block.direction);
                    let is_bottom_aligned = match wm {
                        WritingMode::VerticalLr | WritingMode::VerticalRl => dir == Direction::Rtl,
                        WritingMode::SidewaysLr => dir == Direction::Ltr,
                        WritingMode::SidewaysRl => dir == Direction::Rtl,
                        _ => false,
                    };
                    let eff_bottom = if container_dims.content.height() > 0.0 {
                        container_dims.content.bottom()
                    } else {
                        0.0
                    };
                    let cy = if is_bottom_aligned && eff_bottom > 0.0 {
                        eff_bottom
                            - child.dimensions.border_box().height()
                            - child.dimensions.margin.bottom
                            + child.dimensions.border.top
                            + child.dimensions.padding.top
                    } else {
                        container_dims.content.y()
                            + child.dimensions.margin.top
                            + child.dimensions.border.top
                            + child.dimensions.padding.top
                    };
                    (cx, cy)
                } else {
                    let cx = if is_right_aligned {
                        let (_min_x, max_x) = if child_establishes_bfc && float_ctx.has_floats() {
                            float_ctx.available_span(
                                cursor_y,
                                0.0,
                                container_dims.content.x(),
                                container_dims.content.width(),
                            )
                        } else {
                            (container_dims.content.x(), container_dims.content.right())
                        };
                        max_x
                            - child.dimensions.border_box().width()
                            - child.dimensions.margin.right
                            + child.dimensions.border.left
                            + child.dimensions.padding.left
                    } else {
                        let (min_x, _max_x) = if child_establishes_bfc && float_ctx.has_floats() {
                            float_ctx.available_span(
                                cursor_y,
                                0.0,
                                container_dims.content.x(),
                                container_dims.content.width(),
                            )
                        } else {
                            (container_dims.content.x(), container_dims.content.right())
                        };
                        min_x
                            + child.dimensions.margin.left
                            + child.dimensions.border.left
                            + child.dimensions.padding.left
                    };
                    let child_offset_y = if is_empty_collapsing {
                        if seen_non_empty_in_flow || (in_flow_count > 1 && parent_has_top_strut) {
                            collapse_margins(prev_margin_bottom, curr_margin_top)
                        } else if parent_has_top_strut {
                            curr_margin_top
                        } else {
                            0.0
                        }
                    } else {
                        0.0
                    };
                    let cy = cursor_y
                        + child_offset_y
                        + child.dimensions.border.top
                        + child.dimensions.padding.top;
                    (cx, cy)
                };
                child.dimensions.content.origin = Point::new(child_x, child_y);

                // Lay out child recursively
                let child_disp = child.style.as_ref().map(|s| s.display);
                let child_origin_x = child_x
                    - child.dimensions.margin.left
                    - child.dimensions.border.left
                    - child.dimensions.padding.left;
                if matches!(child_disp, Some(Display::Table | Display::InlineTable))
                    || child.tag_name.as_deref() == Some("table")
                {
                    let mut table_cb = container_dims;
                    table_cb.content.origin.x = child_origin_x;
                    table_cb.content.origin.y = cursor_y - child.dimensions.margin.top;
                    let mut table_float_ctx = FloatContext::new();
                    crate::table_flow::layout_table(child, &table_cb, &mut table_float_ctx);
                    layout_positioned_children_with_cb(child, &child_cb, &mut table_float_ctx);
                } else if matches!(child_disp, Some(Display::Flex) | Some(Display::InlineFlex)) {
                    let mut flex_cb = container_dims;
                    flex_cb.content.origin.x = child_origin_x;
                    flex_cb.content.origin.y = cursor_y - child.dimensions.margin.top;
                    let mut flex_float_ctx = FloatContext::new();
                    child.fixed_containing_block = Some(child_cb);
                    crate::flex_flow::layout_flex(child, &flex_cb, &mut flex_float_ctx);
                    layout_positioned_children_with_cb(child, &child_cb, &mut flex_float_ctx);
                } else if matches!(
                    child_disp,
                    Some(
                        Display::Grid
                            | Display::InlineGrid
                            | Display::GridLanes
                            | Display::InlineGridLanes
                    )
                ) {
                    let mut grid_cb = container_dims;
                    grid_cb.content.origin.x = child_origin_x;
                    grid_cb.content.origin.y = cursor_y - child.dimensions.margin.top;
                    let mut grid_float_ctx = FloatContext::new();
                    crate::grid_flow::layout_grid(child, &grid_cb, &mut grid_float_ctx);
                } else if child_establishes_bfc {
                    let mut inner_float_ctx = FloatContext::new();
                    layout_block_children(child, &child_cb, &mut inner_float_ctx);
                    calculate_block_height(child, &container_dims);
                    center_button_children(child);
                    layout_positioned_children_with_cb(child, &child_cb, &mut inner_float_ctx);
                } else {
                    layout_block_children(child, &child_cb, float_ctx);
                    calculate_block_height(child, &container_dims);
                    center_button_children(child);
                    layout_positioned_children_with_cb(child, &child_cb, float_ctx);
                }

                // In-flow border box bottom before relative offset (CSS 2.1 §9.4.3: relative offset does not affect following boxes)
                let in_flow_bottom = child.dimensions.border_box().bottom();

                // Relative positioning offset (CSS 2.1 §9.4.3)
                if child_pos == Position::Relative {
                    apply_relative_offset(child, &container_dims);
                }

                // Advance cursor
                if is_vert_wm {
                    if is_vert_rl {
                        let child_w = child.dimensions.margin_box().width();
                        cursor_x -= child_w;
                    } else if is_empty_collapsing {
                        if child.trimmed_margins.left {
                            child.dimensions.margin.left = 0.0;
                        }
                        if child.trimmed_margins.right {
                            child.dimensions.margin.right = 0.0;
                        }
                        let collapsed = collapse_margins(
                            child.dimensions.margin.left,
                            child.dimensions.margin.right,
                        );
                        child.dimensions.margin.left = collapsed;
                        child.dimensions.margin.right = 0.0;
                        prev_margin_block_end_vert =
                            collapse_margins(prev_margin_block_end_vert, collapsed);
                    } else {
                        seen_non_empty_in_flow = true;
                        cursor_x += child.dimensions.border_box().width();
                        if child.trimmed_margins.right {
                            child.dimensions.margin.right = 0.0;
                        }
                        prev_margin_block_end_vert = child.dimensions.margin.right;
                    }
                } else if is_empty_block_collapsing_through(child) {
                    if child.trimmed_margins.top {
                        child.dimensions.margin.top = 0.0;
                    }
                    if child.trimmed_margins.bottom {
                        child.dimensions.margin.bottom = 0.0;
                    }
                    let collapsed = collapse_margins(
                        child.dimensions.margin.top,
                        child.dimensions.margin.bottom,
                    );
                    child.dimensions.margin.top = collapsed;
                    child.dimensions.margin.bottom = 0.0;
                    prev_margin_bottom = collapse_margins(prev_margin_bottom, collapsed);
                } else {
                    seen_non_empty_in_flow = true;
                    cursor_y = in_flow_bottom;
                    if child.trimmed_margins.bottom {
                        child.dimensions.margin.bottom = 0.0;
                    }
                    prev_margin_bottom = child.dimensions.margin.bottom;
                }
            }
        }

        if is_vert_wm
            && box_node.tag_name.as_deref() != Some("html")
            && !crate::containment::is_width_contained(box_node)
            && !box_node.is_replaced()
            && !matches!(
                box_node.box_type,
                crate::box_model::BoxType::IFrame { .. }
                    | crate::box_model::BoxType::Video { .. }
                    | crate::box_model::BoxType::Audio { .. }
                    | crate::box_model::BoxType::Canvas { .. }
            )
            && box_node
                .style
                .as_ref()
                .map(|s| s.width == Length::Auto)
                .unwrap_or(true)
        {
            let w = if is_vert_rl {
                box_node.dimensions.content.right() - cursor_x
            } else {
                cursor_x - box_node.dimensions.content.x()
            };
            box_node.dimensions.content.size.width = w.max(0.0);
        }

        let parent_height_is_auto = box_node
            .style
            .as_ref()
            .map(|s| {
                s.height == Length::Auto
                    && (s.min_height == Length::Auto || s.min_height == Length::Px(0.0))
            })
            .unwrap_or(true);
        let parent_has_bottom_strut = container_dims.border.bottom > 0.0
            || container_dims.padding.bottom > 0.0
            || box_establishes_bfc
            || !parent_height_is_auto;
        let parent_has_bottom_trim = box_node
            .style
            .as_ref()
            .map(|s| {
                let mt = s.margin_trim();
                mt.split_whitespace()
                    .any(|t| t == "block" || t == "block-end")
            })
            .unwrap_or(false);
        if !parent_has_bottom_strut && in_flow_count > 0 && !parent_has_bottom_trim {
            let own_b = box_node.dimensions.margin.bottom;
            box_node.own_margin_bottom = Some(own_b);
            box_node.dimensions.margin.bottom = collapse_margins(own_b, prev_margin_bottom);
        }
        if box_node.trimmed_margins.bottom {
            box_node.dimensions.margin.bottom = 0.0;
            box_node.own_margin_bottom = Some(0.0);
        }
    }
}
