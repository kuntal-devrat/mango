use mango_core::{EdgeSizes, Point, Size};
use mango_css::values::{
    AlignItems, AlignSelf, Display, FlexDirection, FlexWrap, Length, Position,
};
use taffy::tree::TaffyTree;

use crate::block_flow::{
    apply_relative_offset, layout_block_contents, layout_positioned_children_with_cb,
};
use crate::box_tree::LayoutBox;
use crate::dimensions::Dimensions;
use crate::flex_flow::layout_flex;
use crate::float::FloatContext;
use crate::grid_flow::layout_grid;
use crate::inline_flow::layout_inline_children;

use super::super::intrinsic::LeafContext;

pub(super) struct TaffyPropagateCtx<'a> {
    pub(super) style: &'a mango_css::ComputedStyle,
    pub(super) tree: &'a TaffyTree<LeafContext>,
    pub(super) root_node: taffy::NodeId,
    pub(super) in_flow_indices: &'a [usize],
    pub(super) child_nodes: &'a [taffy::NodeId],
    pub(super) is_grid: bool,
    pub(super) is_pos: bool,
    pub(super) is_ifc: bool,
    pub(super) has_v_scrollbar: bool,
    pub(super) cb_w: f32,
    pub(super) cb_h: f32,
    pub(super) vp_h: f32,
    pub(super) container_x: f32,
    pub(super) container_y: f32,
    pub(super) font_size: f32,
    pub(super) root_font_size: f32,
    pub(super) total_h_p_b: f32,
    pub(super) pad_left: f32,
    pub(super) pad_right: f32,
    pub(super) pad_top: f32,
    pub(super) pad_bottom: f32,
    pub(super) border_left: f32,
    pub(super) border_right: f32,
    pub(super) border_top: f32,
    pub(super) border_bottom: f32,
}

pub(super) fn propagate_taffy_results(
    container: &mut LayoutBox,
    containing_block: &Dimensions,
    _float_ctx: &mut FloatContext,
    ctx: TaffyPropagateCtx<'_>,
) -> bool {
    let TaffyPropagateCtx {
        style,
        tree,
        root_node,
        in_flow_indices,
        child_nodes,
        is_grid,
        is_pos,
        is_ifc,
        has_v_scrollbar,
        cb_w,
        cb_h,
        vp_h,
        container_x,
        container_y,
        font_size,
        root_font_size,
        total_h_p_b,
        pad_left,
        pad_right,
        pad_top,
        pad_bottom,
        border_left,
        border_right,
        border_top,
        border_bottom,
    } = ctx;
    // 4. Propagate layout results back to container and children
    let root_layout = match tree.layout(root_node) {
        Ok(l) => l,
        Err(_) => return false,
    };

    let mut content_w =
        (root_layout.size.width - border_left - border_right - pad_left - pad_right).max(0.0);
    let content_h =
        (root_layout.size.height - border_top - border_bottom - pad_top - pad_bottom).max(0.0);

    let is_flex_row = matches!(
        style.flex_direction(),
        mango_css::values::FlexDirection::Row | mango_css::values::FlexDirection::RowReverse
    );
    // If auto-width flex row container without wrap, correct for Taffy clamping negative margins
    if !is_grid
        && is_flex_row
        && style.width == mango_css::values::Length::Auto
        && style.flex_wrap() == mango_css::values::FlexWrap::NoWrap
        && !child_nodes.is_empty()
    {
        let mut max_right = 0.0f32;
        for &node in child_nodes {
            if let Ok(l) = tree.layout(node) {
                max_right = max_right.max(l.location.x + l.size.width);
            }
        }
        if has_v_scrollbar {
            max_right += 6.0;
        }
        if max_right > 0.0 && max_right < content_w {
            content_w = max_right;
        }
    }

    container.dimensions.content.size.width = content_w;
    container.dimensions.content.size.height = content_h;

    if is_grid {
        if let taffy::DetailedLayoutInfo::Grid(grid_info) = tree.detailed_layout_info(root_node) {
            container.resolved_grid_tracks = Some((
                grid_info.grid_template_columns(1.0),
                grid_info.grid_template_rows(1.0),
            ));
        }
    }

    // Parent border box origin
    let container_border_x = container_x - pad_left - border_left;
    let container_border_y = container_y - pad_top - border_top;
    let box_traps_fixed = !style.transform().is_identity()
        || !style.filter().is_empty()
        || !style.backdrop_filter().is_empty()
        || matches!(
            style.contain(),
            mango_css::values::Contain::Paint
                | mango_css::values::Contain::Strict
                | mango_css::values::Contain::Layout
                | mango_css::values::Contain::Content
        )
        || style.will_change();

    for (&child_idx, &node) in in_flow_indices.iter().zip(child_nodes.iter()) {
        let child_layout = match tree.layout(node) {
            Ok(l) => l,
            Err(_) => continue,
        };

        let child = &mut container.children[child_idx];
        let to_edge = |r: taffy::Rect<f32>| EdgeSizes::new(r.top, r.right, r.bottom, r.left);
        child.dimensions.padding = to_edge(child_layout.padding);
        child.dimensions.border = to_edge(child_layout.border);
        let mut m = to_edge(child_layout.margin);
        if child.trimmed_margins.top {
            m.top = 0.0;
        }
        if child.trimmed_margins.bottom {
            m.bottom = 0.0;
        }
        if child.trimmed_margins.left {
            m.left = 0.0;
        }
        if child.trimmed_margins.right {
            m.right = 0.0;
        }
        child.dimensions.margin = m;

        let local_x = child_layout.content_box_x();
        let local_y = child_layout.content_box_y();
        child.dimensions.content.origin =
            Point::new(container_border_x + local_x, container_border_y + local_y);

        let mut w = child_layout.content_box_width().max(0.0);
        let mut h = child_layout.content_box_height().max(0.0);

        if !is_grid {
            let is_row = matches!(
                style.flex_direction(),
                FlexDirection::Row | FlexDirection::RowReverse
            );
            let is_single_line = style.flex_wrap() == FlexWrap::NoWrap;
            if is_row && is_single_line && content_h > 0.0 {
                let child_align_self = child
                    .style
                    .as_ref()
                    .map(|s| s.align_self())
                    .unwrap_or(AlignSelf::Auto);
                let has_auto_height = child.style.as_ref().is_none_or(|s| {
                    s.height == Length::Auto
                        && s.margin_top != Length::Auto
                        && s.margin_bottom != Length::Auto
                });
                let should_stretch = has_auto_height
                    && match child_align_self {
                        AlignSelf::Auto => matches!(
                            style.align_items(),
                            AlignItems::Normal | AlignItems::Stretch
                        ),
                        AlignSelf::Normal | AlignSelf::Stretch => true,
                        _ => false,
                    };
                let has_pct_height = child.style.as_ref().and_then(|s| match s.height {
                    Length::Percent(p) => Some(p),
                    _ => None,
                });

                if should_stretch || has_pct_height.is_some() {
                    let pb_h = child.dimensions.padding.top
                        + child.dimensions.padding.bottom
                        + child.dimensions.border.top
                        + child.dimensions.border.bottom;
                    let target_h = if let Some(p) = has_pct_height {
                        let px = (p / 100.0) * content_h;
                        if child.style.as_ref().map(|s| s.box_sizing)
                            == Some(mango_css::values::BoxSizing::BorderBox)
                        {
                            (px - pb_h).max(0.0)
                        } else {
                            px
                        }
                    } else {
                        (content_h
                            - child.dimensions.margin.top
                            - child.dimensions.margin.bottom
                            - pb_h)
                            .max(0.0)
                    };
                    h = h.max(target_h);
                }
            } else if !is_row && is_single_line && content_w > 0.0 {
                let child_align_self = child
                    .style
                    .as_ref()
                    .map(|s| s.align_self())
                    .unwrap_or(AlignSelf::Auto);
                let has_auto_height = child.style.as_ref().is_none_or(|s| {
                    s.height == Length::Auto
                        && s.margin_top != Length::Auto
                        && s.margin_bottom != Length::Auto
                });
                let should_stretch = has_auto_height
                    && match child_align_self {
                        AlignSelf::Auto => matches!(
                            style.align_items(),
                            AlignItems::Normal | AlignItems::Stretch
                        ),
                        AlignSelf::Normal | AlignSelf::Stretch => true,
                        _ => false,
                    };
                if should_stretch {
                    let pb_w = child.dimensions.padding.left
                        + child.dimensions.padding.right
                        + child.dimensions.border.left
                        + child.dimensions.border.right;
                    let target_w = (content_w
                        - child.dimensions.margin.left
                        - child.dimensions.margin.right
                        - pb_w)
                        .max(0.0);
                    w = w.max(target_w);
                }
            }

            // Chromium issue 40804774 parity: Prevent 32-bit floating-point accumulation from
            // overflowing the flex container by subpixel epsilons (<0.01px).
            if is_single_line {
                if is_row && content_w > 0.0 {
                    let child_border_x = child.dimensions.content.origin.x
                        - child.dimensions.padding.left
                        - child.dimensions.border.left;
                    let child_pb_w = child.dimensions.padding.left
                        + child.dimensions.padding.right
                        + child.dimensions.border.left
                        + child.dimensions.border.right;
                    let child_border_right = child_border_x + w + child_pb_w;
                    let container_inner_right =
                        container_border_x + pad_left + border_left + content_w;
                    if child_border_right > container_inner_right
                        && (child_border_right - container_inner_right) < 0.01
                    {
                        w = (w - (child_border_right - container_inner_right)).max(0.0);
                    }
                } else if !is_row && content_h > 0.0 {
                    let child_border_y = child.dimensions.content.origin.y
                        - child.dimensions.padding.top
                        - child.dimensions.border.top;
                    let child_pb_h = child.dimensions.padding.top
                        + child.dimensions.padding.bottom
                        + child.dimensions.border.top
                        + child.dimensions.border.bottom;
                    let child_border_bottom = child_border_y + h + child_pb_h;
                    let container_inner_bottom =
                        container_border_y + pad_top + border_top + content_h;
                    if child_border_bottom > container_inner_bottom
                        && (child_border_bottom - container_inner_bottom) < 0.01
                    {
                        h = (h - (child_border_bottom - container_inner_bottom)).max(0.0);
                    }
                }
            }
        }

        child.dimensions.content.size = Size::new(w, h);
        if let Some(cs) = child.style.as_ref() {
            child.dimensions.direction = cs.direction;
            child.dimensions.writing_mode = cs.writing_mode;
        }
        if box_traps_fixed {
            child.fixed_containing_block = Some(container.dimensions);
        } else if child.fixed_containing_block.is_none() {
            child.fixed_containing_block = container.fixed_containing_block;
        }

        // Lay out descendant subtree of child
        let mut child_dims = child.dimensions;
        if !is_grid {
            let is_column = matches!(
                style.flex_direction(),
                FlexDirection::Column | FlexDirection::ColumnReverse
            );
            let min_h_px =
                style
                    .min_height
                    .to_px_with_viewport(font_size, root_font_size, cb_h, vp_h);
            let container_has_explicit_h = min_h_px > 0.0
                || match style.height {
                    Length::Auto => false,
                    Length::Percent(_) => !containing_block.height_indefinite && cb_h > 0.0,
                    ref len => len.to_px_with_viewport(font_size, root_font_size, cb_h, vp_h) > 0.0,
                };
            let container_has_definite_cb = !containing_block.height_indefinite && cb_h > 0.0;
            let container_h_definite = container_has_explicit_h || container_has_definite_cb;

            let child_has_definite_height_prop = child
                .style
                .as_ref()
                .map(|s| match s.height {
                    Length::Auto => false,
                    Length::Percent(_) => content_h > 0.0,
                    ref len => len.to_px_with_viewport(font_size, root_font_size, cb_h, vp_h) > 0.0,
                })
                .unwrap_or(false);

            if is_column {
                let child_has_definite_basis = child
                    .style
                    .as_ref()
                    .map(|s| match s.flex_basis() {
                        Length::Auto => false,
                        Length::Percent(_) => container_h_definite,
                        ref len => {
                            len.to_px_with_viewport(font_size, root_font_size, cb_h, vp_h) > 0.0
                        }
                    })
                    .unwrap_or(false);
                let child_is_flex_grown = container_h_definite
                    && child
                        .style
                        .as_ref()
                        .map(|s| s.flex_grow() > 0.0)
                        .unwrap_or(false);

                if !child_has_definite_height_prop
                    && !child_has_definite_basis
                    && !child_is_flex_grown
                {
                    child_dims.height_indefinite = true;
                    child.dimensions.height_indefinite = true;
                }
            } else {
                // Row flexbox: vertical axis is cross axis (CSS Flexbox §9.8).
                let is_single_line = style.flex_wrap() == FlexWrap::NoWrap;
                let child_align_self = child
                    .style
                    .as_ref()
                    .map(|s| s.align_self())
                    .unwrap_or(AlignSelf::Auto);
                let effective_align_self = match child_align_self {
                    AlignSelf::Auto => match style.align_items() {
                        AlignItems::Normal | AlignItems::Stretch => AlignSelf::Stretch,
                        AlignItems::FlexStart
                        | AlignItems::Start
                        | AlignItems::SelfStart
                        | AlignItems::SafeFlexStart
                        | AlignItems::SafeStart
                        | AlignItems::SafeSelfStart
                        | AlignItems::UnsafeFlexStart
                        | AlignItems::UnsafeStart
                        | AlignItems::UnsafeSelfStart => AlignSelf::FlexStart,
                        AlignItems::FlexEnd
                        | AlignItems::End
                        | AlignItems::SelfEnd
                        | AlignItems::SafeFlexEnd
                        | AlignItems::SafeEnd
                        | AlignItems::SafeSelfEnd
                        | AlignItems::UnsafeFlexEnd
                        | AlignItems::UnsafeEnd
                        | AlignItems::UnsafeSelfEnd => AlignSelf::FlexEnd,
                        AlignItems::Center | AlignItems::SafeCenter | AlignItems::UnsafeCenter => {
                            AlignSelf::Center
                        }
                        AlignItems::Baseline => AlignSelf::Baseline,
                        AlignItems::LastBaseline => AlignSelf::LastBaseline,
                    },
                    other => other,
                };
                let child_is_stretched = is_single_line
                    && container_h_definite
                    && matches!(effective_align_self, AlignSelf::Normal | AlignSelf::Stretch);

                if !child_has_definite_height_prop && !child_is_stretched {
                    child_dims.height_indefinite = true;
                    child.dimensions.height_indefinite = true;
                }
            }
        }
        let c_display = child
            .style
            .as_ref()
            .map(|s| s.display)
            .unwrap_or(Display::Inline);

        let is_child_table =
            child.tag_name.as_deref() == Some("table") || matches!(c_display, Display::Table);
        let mut item_float_ctx = FloatContext::new();
        if is_child_table {
            child.is_independent_formatting_context = true;
            child.dimensions.content.size = Size::new(w, h);
            crate::table_flow::layout_table_contents(child, &child_dims, &mut item_float_ctx);
            let tbl_w = child.dimensions.content.width().max(w);
            let tbl_h = child.dimensions.content.height().max(h);
            child.dimensions.content.size = Size::new(tbl_w, tbl_h);
            let child_table_dims = child.dimensions;
            layout_positioned_children_with_cb(child, &child_table_dims, &mut item_float_ctx);
        } else {
            child.is_independent_formatting_context = true;
            match c_display {
                Display::Flex | Display::InlineFlex => {
                    layout_flex(child, &child_dims, &mut item_float_ctx);
                }
                Display::Grid
                | Display::InlineGrid
                | Display::GridLanes
                | Display::InlineGridLanes => {
                    layout_grid(child, &child_dims, &mut item_float_ctx);
                }
                Display::Block | Display::FlowRoot => {
                    layout_block_contents(child, &child_dims, &mut item_float_ctx);
                }
                _ => {
                    if !child.children.is_empty() {
                        let _ = layout_inline_children(child, &mut item_float_ctx);
                    }
                }
            }

            // Restore child's used dimensions as computed by flex/grid container
            child.dimensions.content.size = Size::new(w, h);
            let child_actual_dims = child.dimensions;
            layout_positioned_children_with_cb(child, &child_actual_dims, &mut item_float_ctx);
        }
    }

    // 6. Auto-margin centering (e.g. `margin: 0 auto`) on container
    let is_margin_left_auto = !container.trimmed_margins.left && style.margin_left == Length::Auto;
    let is_margin_right_auto =
        !container.trimmed_margins.right && style.margin_right == Length::Auto;
    if !is_pos && !is_ifc && (is_margin_left_auto || is_margin_right_auto) && cb_w > 0.0 {
        let underflow = (cb_w - content_w - total_h_p_b).max(0.0);
        let half_or_full = |is_auto, other_auto| {
            if is_auto && other_auto {
                underflow / 2.0
            } else if is_auto {
                underflow
            } else {
                0.0
            }
        };
        let new_margin_left = half_or_full(is_margin_left_auto, is_margin_right_auto);
        let new_margin_right = half_or_full(is_margin_right_auto, is_margin_left_auto);

        let shift_x = new_margin_left - container.dimensions.margin.left;
        if shift_x.abs() > 0.001 {
            container.dimensions.content.origin.x += shift_x;
            container.dimensions.margin.left = new_margin_left;
            container.dimensions.margin.right = new_margin_right;
            for child in &mut container.children {
                let is_child_oof = child
                    .style
                    .as_ref()
                    .map(|s| matches!(s.position, Position::Absolute | Position::Fixed))
                    .unwrap_or(false);
                if !is_child_oof {
                    child.dimensions.content.origin.x += shift_x;
                }
            }
        }
    }

    // 7. Apply relative positioning offsets
    let container_dims = container.dimensions;
    for child in &mut container.children {
        if child.style.as_ref().map(|s| s.position) == Some(Position::Relative) {
            apply_relative_offset(child, &container_dims);
        }
    }

    // 8. Lay out out-of-flow positioned children
    if !is_grid {
        let is_flex_dir_row = matches!(
            style.flex_direction(),
            FlexDirection::Row | FlexDirection::RowReverse
        );
        let is_vertical_wm = matches!(
            style.writing_mode,
            mango_css::values::WritingMode::VerticalRl | mango_css::values::WritingMode::VerticalLr
        );
        let is_row = if is_vertical_wm {
            !is_flex_dir_row
        } else {
            is_flex_dir_row
        };
        let is_reverse = matches!(
            style.flex_direction(),
            FlexDirection::RowReverse | FlexDirection::ColumnReverse
        );
        crate::flex_flow::abspos::calculate_abspos_static_positions(
            container,
            style,
            is_row,
            is_reverse,
            container.dimensions.content.origin.x,
            container.dimensions.content.origin.y,
            content_w,
            content_h,
        );

        if container.is_scroll_container() {
            let is_row_reverse = style.flex_direction() == FlexDirection::RowReverse;
            let is_col_reverse = style.flex_direction() == FlexDirection::ColumnReverse;
            let cont_origin = container.dimensions.content.origin;

            if is_row_reverse {
                let min_x = container
                    .children
                    .iter()
                    .map(|c| c.dimensions.margin_box().x())
                    .fold(cont_origin.x, f32::min);
                if min_x < cont_origin.x {
                    let shift_x = cont_origin.x - min_x;
                    for child in &mut container.children {
                        child.dimensions.content.origin.x += shift_x;
                        crate::block_flow::shift_descendants(child, shift_x, 0.0);
                    }
                    container.scroll_offset_x = shift_x;
                }
            }
            if is_col_reverse {
                let min_y = container
                    .children
                    .iter()
                    .map(|c| c.dimensions.margin_box().y())
                    .fold(cont_origin.y, f32::min);
                if min_y < cont_origin.y {
                    let shift_y = cont_origin.y - min_y;
                    for child in &mut container.children {
                        child.dimensions.content.origin.y += shift_y;
                        crate::block_flow::shift_descendants(child, 0.0, shift_y);
                    }
                    container.scroll_offset_y = shift_y;
                }
            }
        }
    }
    let mut pos_float_ctx = FloatContext::new();
    layout_positioned_children_with_cb(container, containing_block, &mut pos_float_ctx);

    true
}
