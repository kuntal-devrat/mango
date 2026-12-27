use mango_css::computed::ComputedStyle;
use mango_css::values::{ContainerType, GridTrackSize, Length, Position};

use crate::box_tree::LayoutBox;
use crate::dimensions::Dimensions;
use crate::float::FloatContext;

use super::item::{format_grid_item_with_gaps, position_grid_items_in_cells};
use super::placement::resolve_placement;
use super::tracks::{expand_column_templates, resolve_column_widths_and_offsets};
use super::types::PlacedItem;

/// Returns `true` when CSS Containment or Container Queries establish an independent formatting context,
/// inhibiting subgridding on a child grid container.
pub(crate) fn inhibits_subgrid(style: &ComputedStyle) -> bool {
    style.contain().contains_layout()
        || style.contain().contains_paint()
        || style.container_type() != ContainerType::Normal
}

/// Resolves whether a grid item has an auto-placed column span (`min_cols`, `span`).
fn resolve_column_lane_placement(
    child_style: &ComputedStyle,
    parent_style: &ComputedStyle,
    num_cols: usize,
) -> (Option<(usize, usize)>, usize) {
    resolve_placement(
        child_style.grid_column_start(),
        child_style.grid_column_end(),
        num_cols,
        parent_style.grid_column_lines(),
        parent_style.grid_template_areas(),
        true,
    )
}

/// Measures preliminary column track widths before final `grid-lanes` vertical packing.
fn resolve_preliminary_lane_columns(
    template_cols: &[GridTrackSize],
    in_flow_indices: &[usize],
    container: &LayoutBox,
    style: &ComputedStyle,
    num_cols: usize,
    content_width: f32,
    container_height: f32,
    font_size: f32,
    col_gap: f32,
) -> (Vec<f32>, Vec<f32>) {
    let mut prelim_placed = Vec::with_capacity(in_flow_indices.len());
    let mut next_col = 0usize;
    for &child_idx in in_flow_indices {
        let child_style = container.children[child_idx]
            .style
            .clone()
            .unwrap_or_default();
        let (col_explicit, col_auto_span) =
            resolve_column_lane_placement(&child_style, style, num_cols);
        let (col_start, col_span) = if let Some((cs, cspan)) = col_explicit {
            let cs = cs.min(num_cols.saturating_sub(1));
            let cspan = cspan.min(num_cols - cs).max(1);
            (cs, cspan)
        } else {
            let cspan = col_auto_span.min(num_cols).max(1);
            let max_s = num_cols - cspan;
            let cs = next_col.min(max_s);
            next_col = (cs + cspan) % num_cols;
            (cs, cspan)
        };
        prelim_placed.push(PlacedItem {
            child_idx,
            col_start,
            col_span,
            row_start: 0,
            row_span: 1,
        });
    }
    resolve_column_widths_and_offsets(
        template_cols,
        &prelim_placed,
        container,
        num_cols,
        content_width,
        container_height,
        font_size,
        col_gap,
        style.justify_content(),
    )
}

/// Executes column-axis CSS `grid-lanes` packing and subgrid formatting after container box setup.
#[allow(clippy::too_many_arguments)]
pub(crate) fn layout_column_grid_lanes(
    container: &mut LayoutBox,
    containing_block: &Dimensions,
    style: &ComputedStyle,
    in_flow_indices: &[usize],
    area_cols: usize,
    content_width: f32,
    container_height: f32,
    container_x: f32,
    container_y: f32,
    font_size: f32,
    root_font_size: f32,
    col_gap: f32,
    row_gap: f32,
    definite_h: Option<f32>,
    min_h: f32,
    max_h: f32,
    is_pos_stretched_h: bool,
) {
    let mut template_cols = expand_column_templates(
        style.grid_template_columns(),
        None,
        content_width,
        container_height,
        font_size,
        root_font_size,
        col_gap,
        in_flow_indices.len(),
        area_cols,
    );
    let num_cols = template_cols.len().max(area_cols).max(1);
    while template_cols.len() < num_cols {
        template_cols.push(GridTrackSize::Auto);
    }

    let (col_widths, col_x_offsets) = resolve_preliminary_lane_columns(
        &template_cols,
        in_flow_indices,
        container,
        style,
        num_cols,
        content_width,
        container_height,
        font_size,
        col_gap,
    );

    let tolerance = style
        .fit_tolerance()
        .to_px_with_viewport(font_size, root_font_size, content_width, container_height)
        .max(0.0);

    let mut lane_bottom = vec![0.0f32; num_cols];
    let mut has_item = vec![false; num_cols];
    let mut auto_cursor = 0usize;

    for &child_idx in in_flow_indices {
        let child_style = container.children[child_idx]
            .style
            .clone()
            .unwrap_or_default();
        let (col_explicit, col_auto_span) =
            resolve_column_lane_placement(&child_style, style, num_cols);

        let (col_start, col_span) = if let Some((cs, cspan)) = col_explicit {
            let cs = cs.min(num_cols.saturating_sub(1));
            let cspan = cspan.min(num_cols - cs).max(1);
            (cs, cspan)
        } else {
            let cspan = col_auto_span.min(num_cols).max(1);
            let max_start = num_cols - cspan;
            let span_top = |s: usize| -> f32 {
                (s..s + cspan)
                    .map(|k| {
                        if has_item[k] {
                            lane_bottom[k] + row_gap
                        } else {
                            0.0
                        }
                    })
                    .fold(0.0f32, f32::max)
            };
            let min_y = (0..=max_start).map(span_top).fold(f32::INFINITY, f32::min);
            let start_hint = auto_cursor.min(max_start);
            let chosen = (start_hint..=max_start)
                .chain(0..start_hint)
                .find(|&c| span_top(c) <= min_y + tolerance)
                .unwrap_or(0);
            auto_cursor = (chosen + cspan) % num_cols;
            (chosen, cspan)
        };

        let y_start = (col_start..col_start + col_span)
            .map(|k| {
                if has_item[k] {
                    lane_bottom[k] + row_gap
                } else {
                    0.0
                }
            })
            .fold(0.0f32, f32::max);

        let tracks: Vec<f32> = (col_start..col_start + col_span)
            .map(|c| col_widths.get(c).copied().unwrap_or(0.0))
            .collect();
        let span_w = tracks.iter().sum::<f32>() + (col_span.saturating_sub(1) as f32) * col_gap;

        let allow_subgrid = !inhibits_subgrid(&child_style);
        let outer_h = if let Some(child) = container.children.get_mut(child_idx) {
            format_grid_item_with_gaps(
                child,
                span_w,
                container_height,
                if allow_subgrid { Some(&tracks) } else { None },
                None,
                if allow_subgrid { Some(col_gap) } else { None },
                None,
            )
        } else {
            0.0
        };

        let single_placed = [PlacedItem {
            child_idx,
            col_start,
            col_span,
            row_start: 0,
            row_span: 1,
        }];
        let cell_h = outer_h.max(0.0);
        position_grid_items_in_cells(
            container,
            &single_placed,
            &col_widths,
            &[cell_h],
            &col_x_offsets,
            &[y_start],
            col_gap,
            row_gap,
            container_x,
            container_y,
            container_height,
            style,
        );

        for k in col_start..col_start + col_span {
            has_item[k] = true;
            lane_bottom[k] = y_start + outer_h;
        }
    }

    if let Some(h) = definite_h {
        container.dimensions.content.size.height = h;
    } else if !is_pos_stretched_h {
        let total_h = lane_bottom.iter().copied().fold(0.0f32, f32::max).max(0.0);
        container.dimensions.content.size.height = total_h;
    }

    let pad_v = container.dimensions.padding.top + container.dimensions.padding.bottom;
    let border_v = container.dimensions.border.top + container.dimensions.border.bottom;
    let _ = (pad_v, border_v, Length::Auto);
    container.dimensions.content.size.height = container
        .dimensions
        .content
        .size
        .height
        .max(min_h)
        .min(max_h);

    let container_dims = container.dimensions;
    let grid_bottom_y = container_y + container_dims.content.size.height;
    let grid_left_x = container_x;
    let grid_right_x = container_x + container_dims.content.size.width;
    let is_grid_rtl = style.direction == mango_css::values::Direction::Rtl;
    for child in &mut container.children {
        let pos = child
            .style
            .as_ref()
            .map(|s| s.position)
            .unwrap_or(Position::Static);
        if pos == Position::Relative {
            crate::block_flow::apply_relative_offset(child, &container_dims);
        } else if pos == Position::Absolute {
            let static_x = if is_grid_rtl {
                grid_right_x
            } else {
                grid_left_x
            };
            child.dimensions.content.origin = mango_core::Point::new(static_x, grid_bottom_y);
            child.static_position = Some(mango_core::Point::new(static_x, grid_bottom_y));
            child.is_static_bottom_anchored = is_grid_rtl;
        }
    }

    let mut grid_float_ctx = FloatContext::new();
    let cb_for_pos = if style.position != Position::Static
        || !style.transform().is_identity()
        || !style.filter().is_empty()
        || !style.backdrop_filter().is_empty()
        || matches!(
            style.contain(),
            mango_css::values::Contain::Paint
                | mango_css::values::Contain::Strict
                | mango_css::values::Contain::Layout
                | mango_css::values::Contain::Content
        )
        || style.will_change()
    {
        container_dims
    } else {
        *containing_block
    };
    crate::block_flow::positioned::layout_positioned_children_with_cb(
        container,
        &cb_for_pos,
        &mut grid_float_ctx,
    );
}
