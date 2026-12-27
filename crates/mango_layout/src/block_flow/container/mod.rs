use mango_core::Point;
use mango_css::values::{
    BoxSizing, Clear, Direction, Display, Float, Length, Position, TextAlign, WritingMode,
};

use crate::box_tree::LayoutBox;
use crate::dimensions::Dimensions;
use crate::float::FloatContext;
use crate::inline_flow::layout_inline_children;

use super::bfc::establishes_bfc;
use super::floats::layout_single_float;
use super::margins::{
    calculate_block_position, collapse_margins, collapsed_margin_top_for_box,
    is_empty_block_collapsing_through,
};
use super::multicol::layout_multicol_children;
use super::positioned::{
    apply_relative_offset, center_button_children, layout_positioned_children_with_cb,
    shift_descendants,
};
use super::relative::translate_box;
use super::sizing::{calculate_block_height, calculate_block_width};

/// Recursively lays out a block container box in a block formatting context.
pub fn layout_block(
    box_node: &mut LayoutBox,
    containing_block: &Dimensions,
    float_ctx: &mut FloatContext,
) {
    let display = box_node.style.as_ref().map(|s| s.display);
    if matches!(display, Some(Display::Flex) | Some(Display::InlineFlex)) {
        crate::flex_flow::layout_flex(box_node, containing_block, float_ctx);
        return;
    }
    if matches!(
        display,
        Some(Display::Grid | Display::InlineGrid | Display::GridLanes | Display::InlineGridLanes)
    ) {
        crate::grid_flow::layout_grid(box_node, containing_block, float_ctx);
        return;
    }

    // Table formatting contexts: route any table-internal display to the table
    // path so table-row / cell / row-group roots don't fall through to plain
    // block layout silently (CSS 2.1 §17).
    if matches!(
        display,
        Some(
            Display::Table
                | Display::InlineTable
                | Display::TableRow
                | Display::TableCell
                | Display::TableRowGroup
                | Display::TableHeaderGroup
                | Display::TableFooterGroup
                | Display::TableColumn
                | Display::TableColumnGroup
                | Display::TableCaption
        )
    ) || matches!(
        box_node.tag_name.as_deref(),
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
        )
    ) {
        crate::table_flow::layout_table(box_node, containing_block, float_ctx);
        return;
    }

    if matches!(
        box_node.style.as_ref().map(|s| s.display),
        Some(Display::Table | Display::InlineTable)
    ) || box_node.tag_name.as_deref() == Some("table")
    {
        crate::table_flow::layout_table(box_node, containing_block, float_ctx);
        return;
    }

    // 1. Calculate horizontal dimensions (width, padding, borders, margins)
    calculate_block_width(box_node, containing_block);

    // 2. Calculate vertical position (respecting clearance)
    let start_y = containing_block.content.y();
    calculate_block_position(box_node, containing_block, start_y, float_ctx);

    // If this box is an iframe containing a live subframe document, offset the subframe
    // by the resolved iframe content origin so children render inside the iframe bounds.
    if box_node.is_iframe() {
        let ox = box_node.dimensions.content.origin.x;
        let oy = box_node.dimensions.content.origin.y;
        if ox != 0.0 || oy != 0.0 {
            for child in &mut box_node.children {
                translate_box(child, ox, oy);
            }
        }
    }

    // If box_node has a specified height or min-height (e.g. 100vh), resolve it tentatively
    // so children (like percent-height or max-height inlines, or flex containers) have a containing block height.
    if let Some(style) = &box_node.style {
        let font_size = style.font_size;
        let root_font_size = style.root_font_size;
        let cb_h = containing_block.content.height();
        let (_, vp_h) = mango_css::get_current_viewport();
        let tentative_h = if style.height != Length::Auto {
            style
                .height
                .to_px_with_viewport(font_size, root_font_size, cb_h, vp_h)
        } else if style.min_height != Length::Auto {
            style
                .min_height
                .to_px_with_viewport(font_size, root_font_size, cb_h, vp_h)
        } else if box_node.tag_name.as_deref() == Some("html")
            && style.writing_mode != WritingMode::HorizontalTb
            && cb_h > 0.0
        {
            cb_h
        } else {
            0.0
        };
        if tentative_h > 0.0 {
            let content_h = if style.box_sizing == BoxSizing::BorderBox {
                let non_content_v =
                    box_node.dimensions.padding.vertical() + box_node.dimensions.border.vertical();
                (tentative_h - non_content_v).max(0.0)
            } else {
                tentative_h
            };
            box_node.dimensions.content.size.height = content_h;
        }
    }

    // 3. Lay out child boxes (iframes already laid out their nested document in its own ICB)
    let skip_children = box_node.is_iframe() || crate::containment::is_skipping_contents(box_node);

    if !skip_children {
        if establishes_bfc(box_node) {
            let mut bfc_float_ctx = FloatContext::new();
            layout_block_children(box_node, containing_block, &mut bfc_float_ctx);
        } else {
            layout_block_children(box_node, containing_block, float_ctx);
        }
    }

    // 4. Calculate final height
    calculate_block_height(box_node, containing_block);
    center_button_children(box_node);

    // 5. Position out-of-flow positioned children against resolved container dimensions
    if !box_node.is_iframe() {
        layout_positioned_children_with_cb(box_node, containing_block, float_ctx);
    }

    // 6. If this box itself is a float, register its margin box in FloatContext
    if let Some(style) = &box_node.style {
        match style.float {
            Float::Left | Float::InlineStart => {
                float_ctx.add_left_float(box_node.dimensions.margin_box());
            }
            Float::Right | Float::InlineEnd => {
                // Adjust position to the right edge of container
                let margin_box_w = box_node.dimensions.margin_box().width();
                let new_x = containing_block.content.right() - margin_box_w;
                let dx = new_x - box_node.dimensions.margin_box().x();
                box_node.dimensions.content.origin.x += dx;
                // Shift the whole subtree so descendants follow the float
                // (mirrors layout_single_float's final-position adjustment).
                if dx.abs() > 0.001 {
                    shift_descendants(box_node, dx, 0.0);
                }
                float_ctx.add_right_float(box_node.dimensions.margin_box());
            }
            Float::None => {}
        }
    }
}

pub(super) fn format_independent_child(
    child: &mut LayoutBox,
    container_dims: &Dimensions,
    child_cb: &Dimensions,
    box_traps_fixed: bool,
    fixed_cb: Option<Dimensions>,
) {
    if box_traps_fixed {
        child.fixed_containing_block = Some(*container_dims);
    } else if fixed_cb.is_some() {
        child.fixed_containing_block = fixed_cb;
    }

    // 1. Calculate child horizontal dimensions
    calculate_block_width(child, container_dims);

    // 2. Pre-calculate definite/tentative height for child
    if let Some(child_style) = &child.style
        && child_style.height != Length::Auto
    {
        let font_size = child_style.font_size;
        let root_font_size = child_style.root_font_size;
        let cb_h = container_dims.content.height();
        let is_pct_indefinite = child_style.height.has_percent()
            && (container_dims.height_indefinite
                || (cb_h <= 0.0
                    && !matches!(child_style.position, Position::Absolute | Position::Fixed)));
        if !is_pct_indefinite {
            let (_, vp_h) = mango_css::get_current_viewport();
            let eff_cb_h = if cb_h > 0.0 {
                cb_h
            } else if matches!(child_style.position, Position::Absolute | Position::Fixed) {
                vp_h
            } else {
                0.0
            };
            let tentative_h =
                child_style
                    .height
                    .to_px_with_viewport(font_size, root_font_size, eff_cb_h, vp_h);
            let non_content_v =
                child.dimensions.padding.vertical() + child.dimensions.border.vertical();
            let content_h = if child_style.box_sizing == BoxSizing::BorderBox {
                (tentative_h - non_content_v).max(0.0)
            } else {
                tentative_h.max(0.0)
            };
            child.dimensions.content.size.height = content_h;
        }
    }

    // 3. Sizing and initial origin at relative y = 0.0
    let is_right_aligned = container_dims.writing_mode == WritingMode::HorizontalTb
        && container_dims.direction == Direction::Rtl;
    let cx = if is_right_aligned {
        let max_x = container_dims.content.right();
        max_x - child.dimensions.border_box().width() - child.dimensions.margin.right
            + child.dimensions.border.left
            + child.dimensions.padding.left
    } else {
        let min_x = container_dims.content.x();
        min_x
            + child.dimensions.margin.left
            + child.dimensions.border.left
            + child.dimensions.padding.left
    };
    let cy = child.dimensions.border.top + child.dimensions.padding.top;
    child.dimensions.content.origin = Point::new(cx, cy);

    let child_origin_x = cx
        - child.dimensions.margin.left
        - child.dimensions.border.left
        - child.dimensions.padding.left;
    let mut item_cb = *container_dims;
    item_cb.content.origin.x = child_origin_x;
    item_cb.content.origin.y = -child.dimensions.margin.top;

    let child_disp = child.style.as_ref().map(|s| s.display);
    if matches!(child_disp, Some(Display::Flex) | Some(Display::InlineFlex)) {
        let mut flex_float_ctx = FloatContext::new();
        child.fixed_containing_block = Some(*child_cb);
        crate::flex_flow::layout_flex(child, &item_cb, &mut flex_float_ctx);
        layout_positioned_children_with_cb(child, child_cb, &mut flex_float_ctx);
    } else if matches!(
        child_disp,
        Some(Display::Grid | Display::InlineGrid | Display::GridLanes | Display::InlineGridLanes)
    ) {
        let mut grid_float_ctx = FloatContext::new();
        crate::grid_flow::layout_grid(child, &item_cb, &mut grid_float_ctx);
    }
}

mod children;
pub(crate) use children::layout_block_children;

pub fn layout_block_contents(
    box_node: &mut LayoutBox,
    containing_block: &Dimensions,
    float_ctx: &mut FloatContext,
) {
    layout_block_children(box_node, containing_block, float_ctx);
    calculate_block_height(box_node, containing_block);
    center_button_children(box_node);
    layout_positioned_children_with_cb(box_node, containing_block, float_ctx);
}
