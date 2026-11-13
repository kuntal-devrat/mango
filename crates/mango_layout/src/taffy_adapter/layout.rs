use mango_core::{EdgeSizes, Point, Size};
use mango_paint::{FontFamily, FontWeight};
use mango_css::values::{
    AlignItems, AlignSelf, Display, FlexDirection, FlexWrap, Length, Position,
};
use smallvec::SmallVec;
use taffy::prelude::AvailableSpace;
use taffy::tree::TaffyTree;

use crate::block_flow::{
    apply_relative_offset, layout_block_contents, layout_positioned_children_with_cb,
};
use crate::box_model::BoxType;
use crate::box_tree::LayoutBox;
use crate::dimensions::Dimensions;
use crate::flex_flow::item::find_first_baseline_ascent;
use crate::flex_flow::layout_flex;
use crate::float::FloatContext;
use crate::grid_flow::layout_grid;
use crate::inline_flow::layout_inline_children;

use super::convert::to_taffy_style;
use super::intrinsic::{LeafContext, compute_child_intrinsic_size};

thread_local! {
    static TAFFY_TREE_POOL: std::cell::RefCell<Vec<TaffyTree<LeafContext>>> =
        std::cell::RefCell::new(Vec::with_capacity(4));
}

pub(crate) struct PooledTaffyTree {
    tree: Option<TaffyTree<LeafContext>>,
}

impl std::ops::Deref for PooledTaffyTree {
    type Target = TaffyTree<LeafContext>;
    fn deref(&self) -> &Self::Target {
        self.tree.as_ref().unwrap()
    }
}

impl std::ops::DerefMut for PooledTaffyTree {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.tree.as_mut().unwrap()
    }
}

impl Drop for PooledTaffyTree {
    fn drop(&mut self) {
        if let Some(mut tree) = self.tree.take() {
            tree.clear();
            TAFFY_TREE_POOL.with(|pool| {
                if let Ok(mut p) = pool.try_borrow_mut() {
                    if p.len() < 8 {
                        p.push(tree);
                    }
                }
            });
        }
    }
}

fn acquire_taffy_tree() -> PooledTaffyTree {
    let tree = TAFFY_TREE_POOL.with(|pool| {
        if let Ok(mut p) = pool.try_borrow_mut() {
            p.pop().unwrap_or_else(|| {
                let mut t = TaffyTree::new();
                t.disable_rounding();
                t
            })
        } else {
            let mut t = TaffyTree::new();
            t.disable_rounding();
            t
        }
    });
    PooledTaffyTree { tree: Some(tree) }
}

/// Executes Taffy-powered CSS Flexbox or CSS Grid layout on a container box.
/// Returns `true` if layout succeeded, or `false` if fallback is required.
fn child_padding_and_border(
    s: Option<&mango_css::ComputedStyle>,
    fs: f32,
    rfs: f32,
    w: f32,
    h: f32,
) -> (f32, f32) {
    let Some(s) = s else {
        return (0.0, 0.0);
    };
    let px = |l: &mango_css::values::Length| l.to_px_with_viewport(fs, rfs, w, h);
    let pad_h =
        px(&s.padding_left) + px(&s.padding_right) + s.border_left_width + s.border_right_width;
    let pad_v =
        px(&s.padding_top) + px(&s.padding_bottom) + s.border_top_width + s.border_bottom_width;
    (pad_h, pad_v)
}

pub fn execute_taffy_layout(
    container: &mut LayoutBox,
    containing_block: &Dimensions,
    float_ctx: &mut FloatContext,
    is_grid: bool,
) -> bool {
    let style = match &container.style {
        Some(s) => s.clone(),
        None => return false,
    };

    // Only handle horizontal-tb writing mode in Taffy; fall back to Mango for vertical modes
    if style.writing_mode != mango_css::values::WritingMode::HorizontalTb {
        return false;
    }

    // Column-reverse multi-line wrap uses Mango's internal flex engine
    if !is_grid
        && style.flex_direction() == mango_css::values::FlexDirection::ColumnReverse
        && style.flex_wrap() != mango_css::values::FlexWrap::NoWrap
    {
        return false;
    }

    // Subgrid and named grid template areas require Mango's internal grid engine
    if is_grid {
        if !style.grid_template_areas().is_empty()
            || !style.grid_column_lines().is_empty()
            || !style.grid_row_lines().is_empty()
        {
            return false;
        }
        if style
            .grid_template_columns()
            .iter()
            .chain(style.grid_template_rows().iter())
            .any(|t| matches!(t, mango_css::values::GridTrackSize::Subgrid))
        {
            return false;
        }
        if container.children.iter().any(|c| {
            c.style
                .as_ref()
                .map(|s| {
                    s.grid_template_columns()
                        .iter()
                        .chain(s.grid_template_rows().iter())
                        .any(|t| matches!(t, mango_css::values::GridTrackSize::Subgrid))
                })
                .unwrap_or(false)
        }) {
            return false;
        }
    }

    let cb_w = containing_block.content.width();
    let cb_h = containing_block.content.height();
    let font_size = style.font_size;
    let root_font_size = style.root_font_size;

    // In-place sort children by CSS order property for flex containers
    let has_non_zero_order = container
        .children
        .iter()
        .any(|c| c.style.as_ref().map(|s| s.order() != 0).unwrap_or(false));
    if !is_grid && has_non_zero_order {
        container
            .children
            .sort_by_key(|c| c.style.as_ref().map(|s| s.order()).unwrap_or(0));
    }

    // 1. Resolve container box model properties
    let p_px = |p: &mango_css::values::Length| {
        p.to_px_with_viewport(font_size, root_font_size, cb_w, cb_h)
    };
    let pad_top = p_px(&style.padding_top);
    let pad_right = p_px(&style.padding_right);
    let pad_bottom = p_px(&style.padding_bottom);
    let pad_left = p_px(&style.padding_left);

    let border_top = style.border_top_width;
    let border_right = style.border_right_width;
    let border_bottom = style.border_bottom_width;
    let border_left = style.border_left_width;

    container.dimensions.padding = EdgeSizes::new(pad_top, pad_right, pad_bottom, pad_left);
    container.dimensions.border =
        EdgeSizes::new(border_top, border_right, border_bottom, border_left);
    container.dimensions.writing_mode = style.writing_mode;

    let is_ifc = container.is_independent_formatting_context;
    let margin_top = if container.trimmed_margins.top {
        0.0
    } else if is_ifc && container.dimensions.margin.top > 0.0 {
        container.dimensions.margin.top
    } else {
        p_px(&style.margin_top)
    };
    let margin_bottom = if container.trimmed_margins.bottom {
        0.0
    } else if is_ifc && container.dimensions.margin.bottom > 0.0 {
        container.dimensions.margin.bottom
    } else {
        p_px(&style.margin_bottom)
    };
    let margin_left = if container.trimmed_margins.left {
        0.0
    } else if (style.margin_left == Length::Auto || is_ifc)
        && container.dimensions.margin.left > 0.0
    {
        container.dimensions.margin.left
    } else {
        style
            .margin_left
            .to_px_with_viewport(font_size, root_font_size, cb_w, cb_h)
    };
    let margin_right = if container.trimmed_margins.right {
        0.0
    } else if (style.margin_right == Length::Auto || is_ifc)
        && container.dimensions.margin.right > 0.0
    {
        container.dimensions.margin.right
    } else {
        style
            .margin_right
            .to_px_with_viewport(font_size, root_font_size, cb_w, cb_h)
    };

    container.dimensions.margin =
        EdgeSizes::new(margin_top, margin_right, margin_bottom, margin_left);

    // Compute initial container position in document coordinates
    let is_pos = matches!(style.position, Position::Absolute | Position::Fixed);
    let (container_x, container_y) =
        if is_pos || is_ifc || container.dimensions.content.origin != Point::ZERO {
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

    // 2. Build Taffy Tree with LeafContext
    let mut tree = acquire_taffy_tree();

    let total_h_p_b = pad_left + pad_right + border_left + border_right;
    let total_v_p_b = pad_top + pad_bottom + border_top + border_bottom;

    let has_v_scrollbar = style.overflow_y == mango_css::values::Overflow::Scroll;
    let has_h_scrollbar = style.overflow_x == mango_css::values::Overflow::Scroll;

    let mut container_taffy_style = to_taffy_style(&style, cb_w, cb_h);
    if has_h_scrollbar {
        let (_, vp_h) = mango_css::get_current_viewport();
        let max_h = style
            .max_height
            .to_px_with_viewport(font_size, root_font_size, 0.0, vp_h);
        if max_h > 0.0 && style.max_height != Length::Auto {
            let adj_max_h = (max_h - 6.0).max(0.0);
            container_taffy_style.max_size.height = taffy::style_helpers::length(adj_max_h);
        }
    }
    if has_v_scrollbar {
        let (vp_w, _) = mango_css::get_current_viewport();
        let max_w = style
            .max_width
            .to_px_with_viewport(font_size, root_font_size, 0.0, vp_w);
        if max_w > 0.0 && style.max_width != Length::Auto {
            let adj_max_w = (max_w - 6.0).max(0.0);
            container_taffy_style.max_size.width = taffy::style_helpers::length(adj_max_w);
        }
    }
    let is_block_level = matches!(style.display, Display::Flex | Display::Grid);
    if is_block_level
        && style.width == Length::Auto
        && !is_pos
        && !is_ifc
        && style.float == mango_css::values::Float::None
        && cb_w > 0.0
    {
        let net_w = if style.box_sizing == mango_css::values::BoxSizing::BorderBox {
            cb_w
        } else {
            (cb_w - total_h_p_b).max(0.0)
        };
        container_taffy_style.size.width = taffy::style_helpers::length(net_w);
    }
    let is_definite_container = is_pos || (is_ifc && container.dimensions.content.size.width > 0.0);
    if is_definite_container {
        if container.dimensions.content.size.width > 0.0 {
            let target_w = if style.box_sizing == mango_css::values::BoxSizing::BorderBox {
                container.dimensions.content.size.width + total_h_p_b
            } else {
                container.dimensions.content.size.width
            };
            container_taffy_style.size.width = taffy::style_helpers::length(target_w);
        }
        if container.dimensions.content.size.height > 0.0 {
            let target_h = if style.box_sizing == mango_css::values::BoxSizing::BorderBox {
                container.dimensions.content.size.height + total_v_p_b
            } else {
                container.dimensions.content.size.height
            };
            container_taffy_style.size.height = taffy::style_helpers::length(target_h);
        }
    }

    let root_node = match tree.new_leaf_with_context(container_taffy_style, LeafContext::default())
    {
        Ok(node) => node,
        Err(_) => return false,
    };

    let (_, vp_h) = mango_css::get_current_viewport();
    let container_content_w =
        if is_definite_container && container.dimensions.content.size.width > 0.0 {
            container.dimensions.content.size.width
        } else {
            match style.width {
                Length::Auto => {
                    if is_block_level
                        && !is_pos
                        && style.float == mango_css::values::Float::None
                        && cb_w > 0.0
                    {
                        (cb_w
                            - margin_left
                            - margin_right
                            - pad_left
                            - pad_right
                            - border_left
                            - border_right)
                            .max(0.0)
                    } else {
                        0.0
                    }
                }
                Length::Percent(p) => {
                    if cb_w > 0.0 {
                        let px = (p / 100.0) * cb_w;
                        if style.box_sizing == mango_css::values::BoxSizing::BorderBox {
                            (px - total_h_p_b).max(0.0)
                        } else {
                            px
                        }
                    } else {
                        0.0
                    }
                }
                ref len => {
                    let px = len.to_px_with_viewport(font_size, root_font_size, cb_w, vp_h);
                    if px > 0.0 {
                        if style.box_sizing == mango_css::values::BoxSizing::BorderBox {
                            (px - total_h_p_b).max(0.0)
                        } else {
                            px
                        }
                    } else {
                        0.0
                    }
                }
            }
        };
    let container_content_h =
        if is_definite_container && container.dimensions.content.size.height > 0.0 {
            container.dimensions.content.size.height
        } else {
            let min_h_px = style
                .min_height
                .to_px_with_viewport(font_size, root_font_size, cb_h, vp_h);
            let explicit_h = match style.height {
                Length::Auto => 0.0,
                Length::Percent(p) => {
                    if cb_h > 0.0 {
                        let px = (p / 100.0) * cb_h;
                        if style.box_sizing == mango_css::values::BoxSizing::BorderBox {
                            (px - pad_top - pad_bottom - border_top - border_bottom).max(0.0)
                        } else {
                            px
                        }
                    } else {
                        0.0
                    }
                }
                ref len => {
                    let px = len.to_px_with_viewport(font_size, root_font_size, cb_h, vp_h);
                    if px > 0.0 {
                        if style.box_sizing == mango_css::values::BoxSizing::BorderBox {
                            (px - pad_top - pad_bottom - border_top - border_bottom).max(0.0)
                        } else {
                            px
                        }
                    } else {
                        0.0
                    }
                }
            };
            if explicit_h > 0.0 {
                explicit_h
            } else if min_h_px > 0.0 {
                if style.box_sizing == mango_css::values::BoxSizing::BorderBox {
                    (min_h_px - pad_top - pad_bottom - border_top - border_bottom).max(0.0)
                } else {
                    min_h_px
                }
            } else {
                0.0
            }
        };
    let child_cb_w = if container_content_w > 0.0 {
        container_content_w
    } else {
        cb_w
    };
    let child_cb_h = if container_content_h > 0.0 {
        container_content_h
    } else {
        cb_h
    };

    let mut in_flow_indices: SmallVec<[usize; 8]> = SmallVec::new();
    let mut child_nodes: SmallVec<[taffy::NodeId; 8]> = SmallVec::new();

    for (idx, child) in container.children.iter_mut().enumerate() {
        let child_style_arc = child.style.clone();
        let child_style = child_style_arc.as_deref();
        let display = child_style.map(|s| s.display).unwrap_or(Display::Inline);
        let pos = child_style.map(|s| s.position).unwrap_or(Position::Static);

        if display == Display::None || matches!(pos, Position::Absolute | Position::Fixed) {
            continue;
        }

        let mut taffy_style = if let Some(cs) = child_style {
            let mut ts = to_taffy_style(cs, child_cb_w, child_cb_h);
            if child.trimmed_margins.top {
                ts.margin.top = taffy::style::LengthPercentageAuto::length(0.0);
            }
            if child.trimmed_margins.bottom {
                ts.margin.bottom = taffy::style::LengthPercentageAuto::length(0.0);
            }
            if child.trimmed_margins.left {
                ts.margin.left = taffy::style::LengthPercentageAuto::length(0.0);
            }
            if child.trimmed_margins.right {
                ts.margin.right = taffy::style::LengthPercentageAuto::length(0.0);
            }
            if cs.visibility == mango_css::values::Visibility::Collapse {
                ts.display = taffy::style::Display::None;
            }
            ts
        } else {
            taffy::style::Style::default()
        };

        let is_row = !is_grid
            && matches!(
                style.flex_direction(),
                mango_css::values::FlexDirection::Row
                    | mango_css::values::FlexDirection::RowReverse
            );
        let s_opt = child_style;
        let overflow_hidden = !is_grid
            && s_opt.is_some_and(|s| {
                s.overflow_x != mango_css::values::Overflow::Visible
                    || s.overflow_y != mango_css::values::Overflow::Visible
            });
        let (int_w, int_h) = compute_child_intrinsic_size(child, child_cb_w, child_cb_h, font_size);

        if let Some(cs) = child_style {
            if cs.overflow_y == mango_css::values::Overflow::Auto {
                if int_h > 0.0 && child_cb_h > 0.0 && int_h > child_cb_h {
                    taffy_style.overflow.y = taffy::style::Overflow::Scroll;
                }
            }
        }

        // If replaced element with intrinsic sizing, ensure initial size is populated (unless aspect_ratio is defined)
        if taffy_style.aspect_ratio.is_none() {
            match &child.box_type {
                BoxType::ReplacedElement {
                    intrinsic_width,
                    intrinsic_height,
                    ..
                }
                | BoxType::Canvas {
                    intrinsic_width,
                    intrinsic_height,
                    ..
                } if *intrinsic_width > 0.0 && *intrinsic_height > 0.0 => {
                    if taffy_style.size.width.is_auto() {
                        taffy_style.size.width = taffy::style_helpers::length(*intrinsic_width);
                    }
                    if taffy_style.size.height.is_auto() {
                        taffy_style.size.height = taffy::style_helpers::length(*intrinsic_height);
                    }
                }
                _ => {}
            }
        }

        // Automatic minimum size for flex items (CSS Flexbox spec Section 4.5):
        // In a row flex container, min-width: auto resolves to min-content width.
        // In a column flex container, min-height: auto resolves to min-content height.
        // If the item has non-visible overflow along that axis (e.g. overflow: hidden),
        // the automatic minimum size is 0.
        if !is_grid {
            let is_bb = taffy_style.box_sizing == taffy::style::BoxSizing::BorderBox;
            let (pad_h, pad_v) = if is_bb {
                child_padding_and_border(
                    child_style,
                    font_size,
                    root_font_size,
                    child_cb_w,
                    child_cb_h,
                )
            } else {
                (0.0, 0.0)
            };
            let eff_min_w = int_w + pad_h;
            let eff_min_h = int_h + pad_v;
            let is_form_control = matches!(
                child.tag_name.as_deref(),
                Some("select") | Some("input") | Some("button") | Some("textarea")
            );
            let has_content = !child.children.is_empty()
                || child.text().is_some()
                || is_form_control
                || matches!(
                    &child.box_type,
                    BoxType::ReplacedElement { .. }
                        | BoxType::Canvas { .. }
                        | BoxType::IFrame { .. }
                        | BoxType::Video { .. }
                        | BoxType::Audio { .. }
                );
            if !overflow_hidden {
                if is_row && s_opt.map(|s| s.min_width.is_auto()).unwrap_or(true) && int_w > 0.0 {
                    if has_content {
                        taffy_style.min_size.width = taffy::style_helpers::length(eff_min_w);
                    } else {
                        taffy_style.min_size.width = taffy::style_helpers::zero();
                    }
                } else if !is_row
                    && s_opt.map(|s| s.min_height.is_auto()).unwrap_or(true)
                    && int_h > 0.0
                {
                    if has_content {
                        taffy_style.min_size.height = taffy::style_helpers::length(eff_min_h);
                    } else {
                        taffy_style.min_size.height = taffy::style_helpers::zero();
                    }
                }
            } else if is_row && s_opt.map(|s| s.min_width.is_auto()).unwrap_or(true) {
                taffy_style.min_size.width = taffy::style_helpers::zero();
            } else if !is_row && s_opt.map(|s| s.min_height.is_auto()).unwrap_or(true) {
                taffy_style.min_size.height = taffy::style_helpers::zero();
            }

            let is_child_table = child.tag_name.as_deref() == Some("table")
                || matches!(
                    s_opt.map(|s| s.display),
                    Some(mango_css::values::Display::Table)
                );
            if is_child_table {
                let (tbl_min_w, _) = crate::scratchpad::with_intrinsic_width_cache(|memo| {
                    crate::table_flow::measure_box_content_intrinsic_widths(
                        child,
                        font_size,
                        FontWeight::Regular,
                        FontFamily::SansSerif,
                        memo,
                    )
                });
                let is_bb = taffy_style.box_sizing == taffy::style::BoxSizing::BorderBox;
                let (pad_h, pad_v) = if is_bb {
                    child_padding_and_border(
                        child_style,
                        font_size,
                        root_font_size,
                        child_cb_w,
                        child_cb_h,
                    )
                } else {
                    (0.0, 0.0)
                };
                let table_min_w = tbl_min_w + pad_h;
                if table_min_w > 0.0 {
                    let cur_min_w = taffy_style
                        .min_size
                        .width
                        .resolve_to_option(child_cb_w, |_, _| 0.0)
                        .unwrap_or(0.0);
                    let final_min_w = cur_min_w.max(table_min_w);
                    taffy_style.min_size.width = taffy::style_helpers::length(final_min_w);
                    if let Some(max_l) = taffy_style.max_size.width.resolve_to_option(child_cb_w, |_, _| 0.0) {
                        if max_l < final_min_w {
                            taffy_style.max_size.width = taffy::style_helpers::length(final_min_w);
                        }
                    }
                }

                let maybe_overridden;
                let child_to_measure: &LayoutBox = if !is_row
                    && let Some(cs) = &child_style_arc
                    && cs.height == Length::Auto
                    && let Length::Px(px) = cs.flex_basis()
                    && px > 0.0
                {
                    let mut s = (**cs).clone();
                    s.height = Length::Px(px);
                    let mut b = (*child).clone();
                    b.style = Some(std::sync::Arc::new(s));
                    maybe_overridden = Some(b);
                    maybe_overridden.as_ref().unwrap()
                } else {
                    &*child
                };
                let measured_tbl_h = crate::flex_flow::sizing::measure_flex_child_intrinsic_height(
                    child_to_measure,
                    if child_cb_w > 0.0 { child_cb_w } else { 100.0 },
                    font_size,
                    root_font_size,
                    child_cb_h,
                ) + pad_v;

                if is_row {
                    if measured_tbl_h > 0.0 {
                        let cur_min_h = taffy_style
                            .min_size
                            .height
                            .resolve_to_option(child_cb_h, |_, _| 0.0)
                            .unwrap_or(0.0);
                        let final_min_h = cur_min_h.max(measured_tbl_h);
                        taffy_style.min_size.height = taffy::style_helpers::length(final_min_h);
                    }
                } else {
                    let has_explicit_zero_basis = match child_style.map(|s| s.flex_basis()) {
                        Some(Length::Px(0.0)) => true,
                        Some(Length::Percent(0.0)) => true,
                        _ => false,
                    };
                    if !has_explicit_zero_basis && measured_tbl_h > 0.0 {
                        let cur_min_h = taffy_style
                            .min_size
                            .height
                            .resolve_to_option(child_cb_h, |_, _| 0.0)
                            .unwrap_or(0.0);
                        let final_min_h = cur_min_h.max(measured_tbl_h);
                        taffy_style.min_size.height = taffy::style_helpers::length(final_min_h);
                    }
                }

                if let Some(cs) = child_style {
                    let captions_h: f32 = child
                        .children
                        .iter()
                        .filter(|c| crate::table_flow::types::is_table_caption(c))
                        .map(|c| c.dimensions.margin_box().height())
                        .sum();
                    if captions_h > 0.0 {
                        if let Length::Px(px) = cs.height {
                            taffy_style.size.height = taffy::style_helpers::length(px + captions_h);
                        }
                        if !is_row {
                            if let Length::Px(px) = cs.flex_basis() {
                                taffy_style.flex_basis = taffy::style_helpers::length(px + captions_h);
                            }
                        }
                    }
                }
            }
        }

        let eff_int_w = int_w;
        let eff_int_h = int_h;

        let child_node = match tree.new_leaf_with_context(
            taffy_style,
            LeafContext {
                intrinsic_width: eff_int_w,
                intrinsic_height: eff_int_h,
            },
        ) {
            Ok(n) => n,
            Err(_) => return false,
        };

        in_flow_indices.push(idx);
        child_nodes.push(child_node);
    }

    let ordered_storage;
    let taffy_children: &[taffy::NodeId] = if is_grid && has_non_zero_order {
        let mut ordered_pairs: SmallVec<[(i32, taffy::NodeId); 8]> = in_flow_indices
            .iter()
            .zip(child_nodes.iter())
            .map(|(&idx, &node)| {
                let order = container.children[idx]
                    .style
                    .as_ref()
                    .map(|s| s.order())
                    .unwrap_or(0);
                (order, node)
            })
            .collect();
        ordered_pairs.sort_by_key(|(order, _)| *order);
        ordered_storage = ordered_pairs
            .into_iter()
            .map(|(_, node)| node)
            .collect::<SmallVec<[taffy::NodeId; 8]>>();
        &ordered_storage
    } else {
        child_nodes.as_slice()
    };

    if tree.set_children(root_node, taffy_children).is_err() {
        return false;
    }

    // 3. Compute layout with measure callback
    let avail_w = if is_definite_container && container.dimensions.content.size.width > 0.0 {
        AvailableSpace::Definite(container.dimensions.content.size.width)
    } else if cb_w > 0.0 {
        AvailableSpace::Definite(cb_w)
    } else {
        AvailableSpace::MinContent
    };
    let avail_h = if is_definite_container && container.dimensions.content.size.height > 0.0 {
        AvailableSpace::Definite(container.dimensions.content.size.height)
    } else {
        let (_, vp_h) = mango_css::get_current_viewport();
        let min_h = style
            .min_height
            .to_px_with_viewport(font_size, root_font_size, cb_h, vp_h);
        let h = style
            .height
            .to_px_with_viewport(font_size, root_font_size, cb_h, vp_h);
        let max_h = style
            .max_height
            .to_px_with_viewport(font_size, root_font_size, cb_h, vp_h);
        let eff_h = if h > 0.0 {
            h
        } else if min_h > 0.0 {
            min_h
        } else if max_h > 0.0 && style.max_height != Length::Auto {
            if has_h_scrollbar {
                (max_h - 6.0).max(0.0)
            } else {
                max_h
            }
        } else if cb_h > 0.0 {
            cb_h
        } else {
            0.0
        };
        if eff_h > 0.0 {
            AvailableSpace::Definite(eff_h)
        } else {
            AvailableSpace::MaxContent
        }
    };

    let available_space = taffy::geometry::Size {
        width: avail_w,
        height: avail_h,
    };

    let compute_failed = tree
        .compute_layout_with_measure(
            root_node,
            available_space,
            |inputs, _node_id, context, style| {
                let (int_w, int_h) = context
                    .map(|c| (c.intrinsic_width, c.intrinsic_height))
                    .unwrap_or((0.0, 0.0));
                taffy::compute_leaf_layout(
                    inputs,
                    style,
                    |_, _| 0.0,
                    |known_dims, _avail| {
                        let eff_w = known_dims.width.unwrap_or(int_w);
                        let h = match (known_dims.height, style.aspect_ratio) {
                            (Some(h), _) => h,
                            (None, Some(r)) if r > 0.0 && known_dims.width.is_some() => eff_w / r,
                            (None, _) => int_h,
                        };
                        let w = match (known_dims.width, style.aspect_ratio) {
                            (Some(w), _) => w,
                            (None, Some(r)) if r > 0.0 && known_dims.height.is_some() => h * r,
                            _ => eff_w,
                        };
                        taffy::geometry::Size {
                            width: w,
                            height: h,
                        }
                    },
                )
            },
        )
        .is_err();
    if compute_failed {
        return false;
    }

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
        for &node in &child_nodes {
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
                let should_stretch = match child_align_self {
                    AlignSelf::Auto => matches!(
                        style.align_items(),
                        AlignItems::Normal | AlignItems::Stretch
                    ),
                    AlignSelf::Stretch => true,
                    _ => false,
                };
                let has_pct_height = child
                    .style
                    .as_ref()
                    .and_then(|s| match s.height {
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
                        if child.style.as_ref().map(|s| s.box_sizing) == Some(mango_css::values::BoxSizing::BorderBox) {
                            (px - pb_h).max(0.0)
                        } else {
                            px
                        }
                    } else {
                        (content_h - child.dimensions.margin.top - child.dimensions.margin.bottom - pb_h).max(0.0)
                    };
                    h = h.max(target_h);
                }
            } else if !is_row && is_single_line && content_w > 0.0 {
                let child_align_self = child
                    .style
                    .as_ref()
                    .map(|s| s.align_self())
                    .unwrap_or(AlignSelf::Auto);
                let should_stretch = match child_align_self {
                    AlignSelf::Auto => matches!(
                        style.align_items(),
                        AlignItems::Normal | AlignItems::Stretch
                    ),
                    AlignSelf::Stretch => true,
                    _ => false,
                };
                if should_stretch {
                    let pb_w = child.dimensions.padding.left
                        + child.dimensions.padding.right
                        + child.dimensions.border.left
                        + child.dimensions.border.right;
                    let target_w = (content_w - child.dimensions.margin.left - child.dimensions.margin.right - pb_w).max(0.0);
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
                    let container_inner_right = container_border_x + pad_left + border_left + content_w;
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
                    let container_inner_bottom = container_border_y + pad_top + border_top + content_h;
                    if child_border_bottom > container_inner_bottom
                        && (child_border_bottom - container_inner_bottom) < 0.01
                    {
                        h = (h - (child_border_bottom - container_inner_bottom)).max(0.0);
                    }
                }
            }
        }

        child.dimensions.content.size = Size::new(w, h);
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
            let min_h_px = style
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
                        AlignItems::Center
                        | AlignItems::SafeCenter
                        | AlignItems::UnsafeCenter => AlignSelf::Center,
                        AlignItems::Baseline => AlignSelf::Baseline,
                        AlignItems::LastBaseline => AlignSelf::LastBaseline,
                    },
                    other => other,
                };
                let child_is_stretched = is_single_line
                    && container_h_definite
                    && effective_align_self == AlignSelf::Stretch;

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

        let is_child_table = child.tag_name.as_deref() == Some("table")
            || matches!(
                c_display,
                Display::Table
            );
        if is_child_table {
            child.is_independent_formatting_context = true;
            child.dimensions.content.size = Size::new(w, h);
            crate::table_flow::layout_table_contents(child, &child_dims, float_ctx);
            let tbl_w = child.dimensions.content.width().max(w);
            let tbl_h = child.dimensions.content.height().max(h);
            child.dimensions.content.size = Size::new(tbl_w, tbl_h);
            let child_table_dims = child.dimensions;
            layout_positioned_children_with_cb(child, &child_table_dims, float_ctx);
        } else {
            match c_display {
                Display::Flex | Display::InlineFlex => {
                    layout_flex(child, &child_dims, float_ctx);
                }
                Display::Grid | Display::InlineGrid => {
                    layout_grid(child, &child_dims, float_ctx);
                }
                Display::Block => {
                    layout_block_contents(child, &child_dims, float_ctx);
                }
                _ => {
                    if !child.children.is_empty() {
                        let _ = layout_inline_children(child, float_ctx);
                    }
                }
            }

            // Restore child's used dimensions as computed by flex/grid container
            child.dimensions.content.size = Size::new(w, h);
            let child_actual_dims = child.dimensions;
            layout_positioned_children_with_cb(child, &child_actual_dims, float_ctx);
        }
    }

    // 5. Baseline alignment adjustment for flex rows
    if !is_grid {
        let is_row = matches!(
            style.flex_direction(),
            FlexDirection::Row | FlexDirection::RowReverse
        );
        let has_baseline = matches!(
            style.align_items(),
            AlignItems::Baseline | AlignItems::LastBaseline
        ) || container.children.iter().any(|c| {
            c.style
                .as_ref()
                .map(|s| {
                    matches!(
                        s.align_self(),
                        AlignSelf::Baseline | AlignSelf::LastBaseline
                    )
                })
                .unwrap_or(false)
        });

        if is_row && has_baseline {
            let mut max_ascent = 0.0f32;
            let mut item_ascents = Vec::new();

            for child in &container.children {
                let c_style = child.style.as_deref();
                let is_oof = c_style
                    .map(|s| matches!(s.position, Position::Absolute | Position::Fixed))
                    .unwrap_or(false);
                if is_oof {
                    item_ascents.push(None);
                    continue;
                }

                let align = c_style
                    .and_then(|s| match s.align_self() {
                        AlignSelf::Auto => None,
                        other => Some(other),
                    })
                    .unwrap_or_else(|| match style.align_items() {
                        AlignItems::Baseline => AlignSelf::Baseline,
                        AlignItems::LastBaseline => AlignSelf::LastBaseline,
                        _ => AlignSelf::Auto,
                    });

                if matches!(align, AlignSelf::Baseline | AlignSelf::LastBaseline) {
                    let fs = c_style.map(|s| s.font_size).unwrap_or(font_size);
                    let ascent = find_first_baseline_ascent(child, fs)
                        .unwrap_or(child.dimensions.content.size.height);
                    if ascent > max_ascent {
                        max_ascent = ascent;
                    }
                    item_ascents.push(Some(ascent));
                } else {
                    item_ascents.push(None);
                }
            }

            for (child, ascent_opt) in container.children.iter_mut().zip(item_ascents) {
                if let Some(ascent) = ascent_opt {
                    let diff = (max_ascent - ascent).max(0.0);
                    child.dimensions.content.origin.y += diff;
                }
            }
        }
    }

    // 6. Auto-margin centering (e.g. `margin: 0 auto`) on container
    let is_margin_left_auto = !container.trimmed_margins.left && style.margin_left == Length::Auto;
    let is_margin_right_auto = !container.trimmed_margins.right && style.margin_right == Length::Auto;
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
            &style,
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
    layout_positioned_children_with_cb(container, containing_block, float_ctx);

    true
}
