use mango_core::{EdgeSizes, Point};
use mango_css::values::{BoxSizing, Display, GridTrackSize, Length, Position};

use crate::box_tree::LayoutBox;
use crate::dimensions::Dimensions;
use crate::float::FloatContext;

use super::item::{format_grid_item_with_gaps, position_grid_items_in_cells};
use super::lanes::{inhibits_subgrid, layout_column_grid_lanes};
use super::placement::place_grid_items;
use super::sizing::measure_grid_intrinsic_widths;
use super::tracks::{
    expand_column_templates, expand_row_templates, resolve_column_widths_and_offsets,
    resolve_row_heights_and_offsets,
};

/// Executes CSS Grid or Grid-Lanes layout on a container box.
pub fn layout_grid(
    container: &mut LayoutBox,
    containing_block: &Dimensions,
    float_ctx: &mut FloatContext,
) {
    if crate::taffy_adapter::compute_taffy_grid(container, containing_block, float_ctx) {
        return;
    }
    layout_grid_internal(container, containing_block, float_ctx, None, None);
}

/// Internal CSS Grid layout implementation with subgrid parent track inheritance.
pub fn layout_grid_internal(
    container: &mut LayoutBox,
    containing_block: &Dimensions,
    float_ctx: &mut FloatContext,
    parent_subgrid_cols: Option<&[f32]>,
    parent_subgrid_rows: Option<&[f32]>,
) {
    layout_grid_with_subgrid(
        container,
        containing_block,
        float_ctx,
        parent_subgrid_cols,
        parent_subgrid_rows,
        None,
        None,
    );
}

/// Executes internal CSS Grid or column Grid-Lanes layout with inherited subgrid tracks and gaps.
pub(crate) fn layout_grid_with_subgrid(
    container: &mut LayoutBox,
    containing_block: &Dimensions,
    _float_ctx: &mut FloatContext,
    parent_subgrid_cols: Option<&[f32]>,
    parent_subgrid_rows: Option<&[f32]>,
    parent_subgrid_col_gap: Option<f32>,
    parent_subgrid_row_gap: Option<f32>,
) {
    let container_width = containing_block.content.width();
    let container_height = if containing_block.content.height() > 0.0 {
        containing_block.content.height()
    } else if let Some(style) = &container.style {
        match style.height {
            Length::Px(px) => px,
            _ => 0.0,
        }
    } else {
        0.0
    };

    let style = container.style.clone().unwrap_or_default();
    let font_size = style.font_size;
    let root_font_size = style.root_font_size;

    // 1. Resolve container padding, borders, and margins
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

    container.dimensions.padding = EdgeSizes::new(pad_top, pad_right, pad_bottom, pad_left);
    container.dimensions.border =
        EdgeSizes::new(border_top, border_right, border_bottom, border_left);

    let margin_top = style.margin_top.to_px_with_viewport(
        font_size,
        root_font_size,
        container_width,
        container_height,
    );
    let margin_bottom = style.margin_bottom.to_px_with_viewport(
        font_size,
        root_font_size,
        container_width,
        container_height,
    );

    let is_width_auto = style.width == Length::Auto;
    let is_margin_left_auto = style.margin_left == Length::Auto;
    let is_margin_right_auto = style.margin_right == Length::Auto;

    let mut margin_left = style.margin_left.to_px_with_viewport(
        font_size,
        root_font_size,
        container_width,
        container_height,
    );
    let mut margin_right = style.margin_right.to_px_with_viewport(
        font_size,
        root_font_size,
        container_width,
        container_height,
    );

    let total_non_content_h = pad_left + pad_right + border_left + border_right;

    let is_pos = matches!(style.position, Position::Absolute | Position::Fixed);
    let is_pos_stretched_w = is_pos
        && style.left != Length::Auto
        && style.right != Length::Auto
        && container.dimensions.content.size.width > 0.0;
    let is_pos_stretched_h = is_pos
        && style.top != Length::Auto
        && style.bottom != Length::Auto
        && container.dimensions.content.size.height > 0.0;
    let pre_resolved_h = if is_pos_stretched_h {
        Some(container.dimensions.content.size.height)
    } else {
        None
    };

    let content_width = if is_pos_stretched_w {
        container.dimensions.content.size.width
    } else if is_width_auto {
        if is_margin_left_auto {
            margin_left = 0.0;
        }
        if is_margin_right_auto {
            margin_right = 0.0;
        }
        let avail = (container_width - total_non_content_h - margin_left - margin_right).max(0.0);
        if matches!(
            style.display,
            Display::InlineGrid | Display::InlineGridLanes
        ) && parent_subgrid_cols.is_none()
        {
            let (min_w, max_w) = measure_grid_intrinsic_widths(container, font_size);
            max_w.min(avail).max(min_w)
        } else {
            avail
        }
    } else {
        let raw_w = style.width.to_px_with_viewport(
            font_size,
            root_font_size,
            container_width,
            container_height,
        );
        let resolved_w = if style.box_sizing == BoxSizing::BorderBox {
            (raw_w - total_non_content_h).max(0.0)
        } else {
            raw_w
        };

        let underflow =
            container_width - (resolved_w + total_non_content_h + margin_left + margin_right);

        if is_margin_left_auto && is_margin_right_auto {
            margin_left = (underflow / 2.0).max(0.0);
            margin_right = (underflow / 2.0).max(0.0);
        } else if is_margin_left_auto {
            margin_left = underflow.max(0.0);
        } else if is_margin_right_auto {
            margin_right = underflow.max(0.0);
        } else if !is_pos
            && style.float == mango_css::values::Float::None
            && !matches!(
                style.display,
                Display::InlineGrid | Display::InlineGridLanes
            )
        {
            margin_right += underflow;
        }

        resolved_w
    };

    let raw_min_w = style.min_width.to_px_with_viewport(
        font_size,
        root_font_size,
        container_width,
        container_height,
    );
    let min_w = if style.box_sizing == BoxSizing::BorderBox {
        (raw_min_w - total_non_content_h).max(0.0)
    } else {
        raw_min_w
    };
    let max_w = if style.max_width != Length::Auto {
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
    } else {
        f32::INFINITY
    };
    let content_width = content_width.max(min_w).min(max_w);

    container.dimensions.margin =
        EdgeSizes::new(margin_top, margin_right, margin_bottom, margin_left);
    container.dimensions.content.size.width = content_width;

    // Position container in parent if not already positioned
    let is_pos = container
        .style
        .as_ref()
        .map(|s| matches!(s.position, Position::Absolute | Position::Fixed))
        .unwrap_or(false);
    let (container_x, container_y) = if is_pos || container.dimensions.content.origin != Point::ZERO
    {
        (
            container.dimensions.content.origin.x,
            container.dimensions.content.origin.y,
        )
    } else {
        (
            containing_block.content.x() + margin_left + border_left + pad_left,
            containing_block.content.y() + margin_top + border_top + pad_top,
        )
    };
    container.dimensions.content.origin = Point::new(container_x, container_y);

    if container.children.is_empty() {
        let is_percent_indefinite =
            matches!(style.height, Length::Percent(_)) && containing_block.content.height() <= 0.0;
        let is_height_content = matches!(
            style.height,
            Length::Auto
                | Length::MinContent
                | Length::MaxContent
                | Length::FitContent
                | Length::Content
        );
        let h = if !is_height_content && !is_percent_indefinite {
            let raw_h = style.height.to_px_with_viewport(
                font_size,
                root_font_size,
                container_height,
                container_height,
            );
            if style.box_sizing == BoxSizing::BorderBox {
                (raw_h - pad_top - pad_bottom - border_top - border_bottom).max(0.0)
            } else {
                raw_h
            }
        } else {
            0.0
        };
        let raw_min_h = style.min_height.to_px_with_viewport(
            font_size,
            root_font_size,
            container_height,
            container_height,
        );
        let min_h = if style.box_sizing == BoxSizing::BorderBox {
            (raw_min_h - pad_top - pad_bottom - border_top - border_bottom).max(0.0)
        } else {
            raw_min_h
        };
        let max_h = if style.max_height != Length::Auto {
            let raw_max = style.max_height.to_px_with_viewport(
                font_size,
                root_font_size,
                container_height,
                container_height,
            );
            if style.box_sizing == BoxSizing::BorderBox {
                (raw_max - pad_top - pad_bottom - border_top - border_bottom).max(0.0)
            } else {
                raw_max
            }
        } else {
            f32::INFINITY
        };
        container.dimensions.content.size.height = h.max(min_h).min(max_h);
        return;
    }

    // 2. Resolve gaps (subgridded axis inherits parent gap)
    let is_subgrid_cols = parent_subgrid_cols.is_some()
        && style
            .grid_template_columns()
            .iter()
            .any(|t| matches!(t, GridTrackSize::Subgrid));
    let is_subgrid_rows = parent_subgrid_rows.is_some()
        && style
            .grid_template_rows()
            .iter()
            .any(|t| matches!(t, GridTrackSize::Subgrid));

    let own_col_gap = if is_subgrid_cols && !style.has_explicit_column_gap() {
        parent_subgrid_col_gap.unwrap_or(0.0)
    } else {
        style.column_gap().to_px_with_viewport(
            font_size,
            root_font_size,
            content_width,
            container_height,
        )
    };
    let own_row_gap = if is_subgrid_rows && !style.has_explicit_row_gap() {
        parent_subgrid_row_gap.unwrap_or(0.0)
    } else {
        style.row_gap().to_px_with_viewport(
            font_size,
            root_font_size,
            content_width,
            container_height,
        )
    };
    let adjust_subgrid_tracks =
        |tracks: &[f32], parent_gap: Option<f32>, sub_gap: f32| -> Vec<f32> {
            let Some(p_gap) = parent_gap else {
                return tracks.to_vec();
            };
            let n = tracks.len();
            if n < 2 || (sub_gap - p_gap).abs() < 1e-4 {
                return tracks.to_vec();
            }
            // CSS Grid Level 2 §2.4: gutter difference between subgrid and parent distributes
            // `(sub_gap - parent_gap) / 2` onto each track edge bordering a subgridded gutter.
            let half = (sub_gap - p_gap) * 0.5;
            tracks
                .iter()
                .enumerate()
                .map(|(i, &w)| {
                    let mut adj = w;
                    if i > 0 {
                        adj -= half;
                    }
                    if i + 1 < n {
                        adj -= half;
                    }
                    adj.max(0.0)
                })
                .collect()
        };
    let adjusted_subgrid_cols = parent_subgrid_cols
        .map(|tr| adjust_subgrid_tracks(tr, parent_subgrid_col_gap, own_col_gap));
    let adjusted_subgrid_rows = parent_subgrid_rows
        .map(|tr| adjust_subgrid_tracks(tr, parent_subgrid_row_gap, own_row_gap));
    let eff_subgrid_cols = adjusted_subgrid_cols.as_deref();
    let eff_subgrid_rows = adjusted_subgrid_rows.as_deref();

    let col_gap = own_col_gap;
    let row_gap = own_row_gap;

    // 3. Filter in-flow children and sort by order (CSS Grid §4.1)
    let mut in_flow_indices = Vec::new();
    for (idx, child) in container.children.iter().enumerate() {
        let disp = child
            .style
            .as_ref()
            .map(|s| s.display)
            .unwrap_or(Display::Block);
        let pos = child
            .style
            .as_ref()
            .map(|s| s.position)
            .unwrap_or(Position::Static);
        if disp != Display::None && !matches!(pos, Position::Absolute | Position::Fixed) {
            in_flow_indices.push(idx);
        }
    }
    in_flow_indices.sort_by_key(|&idx| {
        container.children[idx]
            .style
            .as_ref()
            .map(|s| s.order())
            .unwrap_or(0)
    });

    // 4. Dispatch column-axis grid-lanes if applicable
    let area_cols = style
        .grid_template_areas()
        .iter()
        .map(|row| row.len())
        .max()
        .unwrap_or(0);

    let is_percent_indefinite =
        matches!(style.height, Length::Percent(_)) && containing_block.content.height() <= 0.0;
    let is_height_content = matches!(
        style.height,
        Length::Auto
            | Length::MinContent
            | Length::MaxContent
            | Length::FitContent
            | Length::Content
    );
    let definite_h = if is_pos_stretched_h {
        pre_resolved_h
    } else if !is_height_content && !is_percent_indefinite {
        let raw_h = style.height.to_px_with_viewport(
            font_size,
            root_font_size,
            container_height,
            container_height,
        );
        let h = if style.box_sizing == BoxSizing::BorderBox {
            (raw_h - pad_top - pad_bottom - border_top - border_bottom).max(0.0)
        } else {
            raw_h
        };
        Some(h)
    } else {
        None
    };

    let raw_min_h = style.min_height.to_px_with_viewport(
        font_size,
        root_font_size,
        container_height,
        container_height,
    );
    let min_h = if style.box_sizing == BoxSizing::BorderBox {
        (raw_min_h - pad_top - pad_bottom - border_top - border_bottom).max(0.0)
    } else {
        raw_min_h
    };
    let max_h = if style.max_height != Length::Auto {
        let raw_max = style.max_height.to_px_with_viewport(
            font_size,
            root_font_size,
            container_height,
            container_height,
        );
        if style.box_sizing == BoxSizing::BorderBox {
            (raw_max - pad_top - pad_bottom - border_top - border_bottom).max(0.0)
        } else {
            raw_max
        }
    } else {
        f32::INFINITY
    };

    if matches!(style.display, Display::GridLanes | Display::InlineGridLanes)
        && (!style.grid_template_columns().is_empty() || style.grid_template_rows().is_empty())
    {
        layout_column_grid_lanes(
            container,
            containing_block,
            &style,
            &in_flow_indices,
            area_cols,
            content_width,
            container_height,
            container_x,
            container_y,
            font_size,
            root_font_size,
            col_gap,
            row_gap,
            definite_h,
            min_h,
            max_h,
            is_pos_stretched_h,
        );
        return;
    }

    let mut template_cols = expand_column_templates(
        style.grid_template_columns(),
        eff_subgrid_cols,
        content_width,
        container_height,
        font_size,
        root_font_size,
        col_gap,
        in_flow_indices.len(),
        area_cols,
    );

    let area_rows = style.grid_template_areas().len();

    let mut template_rows = expand_row_templates(
        style.grid_template_rows(),
        eff_subgrid_rows,
        content_width,
        container_height,
        font_size,
        root_font_size,
        row_gap,
        in_flow_indices.len(),
        area_rows,
    );

    let mut num_cols = template_cols.len().max(area_cols).max(1);
    let explicit_row_count = template_rows.len().max(area_rows).max(1);

    // 5. Place items into grid cells
    let (placed_items, resolved_num_cols) = place_grid_items(
        &in_flow_indices,
        container,
        &style,
        num_cols,
        explicit_row_count,
    );
    num_cols = resolved_num_cols;

    // Expand implicit column tracks if needed
    while template_cols.len() < num_cols {
        template_cols.push(GridTrackSize::Auto);
    }

    let num_rows = placed_items
        .iter()
        .map(|item| item.row_start + item.row_span)
        .max()
        .unwrap_or(1)
        .max(area_rows)
        .max(template_rows.len())
        .max(1);

    while template_rows.len() < num_rows {
        template_rows.push(GridTrackSize::Auto);
    }

    // 6. Track Sizing for Columns
    let (col_widths, col_x_offsets) = resolve_column_widths_and_offsets(
        &template_cols,
        &placed_items,
        container,
        num_cols,
        content_width,
        container_height,
        font_size,
        col_gap,
        style.justify_content(),
    );

    // Compute span widths and subgrid-inherited tracks for each placed item
    let item_spans: Vec<(usize, f32, Vec<f32>)> = placed_items
        .iter()
        .map(|item| {
            let tracks: Vec<f32> = (item.col_start..item.col_start + item.col_span)
                .map(|c| col_widths.get(c).copied().unwrap_or(0.0))
                .collect();
            let span_w =
                tracks.iter().sum::<f32>() + (item.col_span.saturating_sub(1) as f32) * col_gap;
            (item.child_idx, span_w, tracks)
        })
        .collect();

    let item_spans_map: std::collections::HashMap<usize, (f32, Vec<f32>)> = item_spans
        .into_iter()
        .map(|(idx, w, tr)| (idx, (w, tr)))
        .collect();

    // Parallel formatting pass for independent grid cells using Rayon
    if placed_items.len() >= 2 {
        use rayon::prelude::*;
        let ctx = crate::ParallelLayoutContext::capture(false);
        let anchors: Vec<Vec<(String, mango_core::Rect)>> = container
            .children
            .par_iter_mut()
            .enumerate()
            .map(|(idx, child)| {
                ctx.run(|| {
                    if let Some((span_w, tracks)) = item_spans_map.get(&idx) {
                        let allow = child.style.as_deref().is_none_or(|s| !inhibits_subgrid(s));
                        format_grid_item_with_gaps(
                            child,
                            *span_w,
                            container_height,
                            if allow { Some(tracks) } else { None },
                            None,
                            if allow { Some(col_gap) } else { None },
                            None,
                        );
                    }
                })
                .1
            })
            .collect();
        for batch in anchors {
            crate::block_flow::anchor::extend_anchors(batch);
        }
    } else {
        for (idx, (span_w, tracks)) in &item_spans_map {
            if let Some(child) = container.children.get_mut(*idx) {
                let allow = child.style.as_deref().is_none_or(|s| !inhibits_subgrid(s));
                format_grid_item_with_gaps(
                    child,
                    *span_w,
                    container_height,
                    if allow { Some(tracks) } else { None },
                    None,
                    if allow { Some(col_gap) } else { None },
                    None,
                );
            }
        }
    }

    // 7. Resolve row heights and offsets
    let (row_heights, row_y_offsets) = resolve_row_heights_and_offsets(
        &template_rows,
        &placed_items,
        container,
        num_rows,
        definite_h.unwrap_or(0.0),
        font_size,
        row_gap,
        style.align_content(),
        is_subgrid_rows,
    );

    // 7b. Re-format subgrid children with resolved parent row tracks
    for item in &placed_items {
        if let Some(child) = container.children.get_mut(item.child_idx) {
            let child_is_subgrid_rows = child
                .style
                .as_ref()
                .map(|s| {
                    matches!(
                        s.display,
                        Display::Grid
                            | Display::InlineGrid
                            | Display::GridLanes
                            | Display::InlineGridLanes
                    ) && !inhibits_subgrid(s)
                        && s.grid_template_rows()
                            .iter()
                            .any(|t| matches!(t, GridTrackSize::Subgrid))
                })
                .unwrap_or(false);

            if child_is_subgrid_rows {
                let sub_rows: Vec<f32> = (item.row_start..item.row_start + item.row_span)
                    .map(|r| row_heights.get(r).copied().unwrap_or(0.0))
                    .collect();
                let col_tracks_opt = item_spans_map
                    .get(&item.child_idx)
                    .map(|(_, tr)| tr.as_slice());
                let span_w = item_spans_map
                    .get(&item.child_idx)
                    .map(|(w, _)| *w)
                    .unwrap_or(0.0);
                format_grid_item_with_gaps(
                    child,
                    span_w,
                    container_height,
                    col_tracks_opt,
                    Some(&sub_rows),
                    Some(col_gap),
                    Some(row_gap),
                );
            }
        }
    }

    // 8. Position children at resolved cell origins
    position_grid_items_in_cells(
        container,
        &placed_items,
        &col_widths,
        &row_heights,
        &col_x_offsets,
        &row_y_offsets,
        col_gap,
        row_gap,
        container_x,
        container_y,
        container_height,
        &style,
    );

    // 9. Compute container final height
    if let Some(h) = definite_h {
        container.dimensions.content.size.height = h;
    } else {
        let total_grid_h =
            row_heights.iter().sum::<f32>() + (num_rows.saturating_sub(1) as f32) * row_gap;
        container.dimensions.content.size.height = total_grid_h.max(0.0);
    }
    container.dimensions.content.size.height = container
        .dimensions
        .content
        .size
        .height
        .max(min_h)
        .min(max_h);

    let format_tracks = |tracks: &[f32]| -> String {
        if tracks.is_empty() {
            "none".to_string()
        } else {
            tracks
                .iter()
                .map(|w| {
                    let rounded = (w * 1000.0).round() / 1000.0;
                    if (rounded - rounded.round()).abs() < 1e-4 {
                        format!("{:.0}px", rounded.round())
                    } else {
                        format!("{rounded}px")
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
        }
    };
    container.resolved_grid_tracks =
        Some((format_tracks(&col_widths), format_tracks(&row_heights)));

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
            child.dimensions.content.origin = Point::new(static_x, grid_bottom_y);
            child.static_position = Some(Point::new(static_x, grid_bottom_y));
            child.is_static_bottom_anchored = is_grid_rtl;
        }
    }

    // 10. Position out-of-flow children (grid container is a BFC, so float_ctx starts fresh)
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
