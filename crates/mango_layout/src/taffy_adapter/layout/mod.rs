use mango_core::{EdgeSizes, Point, Rect};
use mango_css::values::{Display, Length, Position};
use mango_paint::{FontFamily, FontWeight};
use smallvec::SmallVec;
use taffy::MaybeResolve;
use taffy::prelude::AvailableSpace;
use taffy::tree::TaffyTree;

use crate::box_model::BoxType;
use crate::box_tree::LayoutBox;
use crate::dimensions::Dimensions;
use crate::float::FloatContext;

use super::convert::to_taffy_style;
use super::intrinsic::{LeafContext, compute_child_intrinsic_sizes};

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
        self.tree.as_ref().expect("PooledTaffyTree active")
    }
}

impl std::ops::DerefMut for PooledTaffyTree {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.tree.as_mut().expect("PooledTaffyTree active")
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
    let (_, vp_h) = mango_css::get_current_viewport();
    let px = |l: &mango_css::values::Length| l.to_px_with_viewport(fs, rfs, w, vp_h);
    let _ = h;
    let pad_h =
        px(&s.padding_left) + px(&s.padding_right) + s.border_left_width + s.border_right_width;
    let pad_v =
        px(&s.padding_top) + px(&s.padding_bottom) + s.border_top_width + s.border_bottom_width;
    (pad_h, pad_v)
}

fn uses_taffy_unsupported_alignment(container: &LayoutBox, is_grid: bool) -> bool {
    use mango_css::values::{
        AlignItems, AlignSelf, FlexDirection, FlexWrap, JustifyItems, JustifySelf,
    };
    let Some(style) = &container.style else {
        return false;
    };
    if is_grid {
        // Taffy 0.15 supports safe/unsafe, self-start/self-end, justify-items/justify-self,
        // and first-baseline grid alignment, but not last-baseline.
        if matches!(style.align_items(), AlignItems::LastBaseline)
            || matches!(style.justify_items(), JustifyItems::LastBaseline)
        {
            return true;
        }
        return container.children.iter().any(|c| {
            c.style.as_ref().is_some_and(|cs| {
                matches!(cs.align_self(), AlignSelf::LastBaseline)
                    || matches!(cs.justify_self(), JustifySelf::LastBaseline)
            })
        });
    }
    let has_last_baseline = matches!(style.align_items(), AlignItems::LastBaseline)
        || container.children.iter().any(|c| {
            c.style
                .as_ref()
                .is_some_and(|cs| matches!(cs.align_self(), AlignSelf::LastBaseline))
        });
    if has_last_baseline {
        return true;
    }
    let has_baseline = matches!(style.align_items(), AlignItems::Baseline)
        || container.children.iter().any(|c| {
            c.style
                .as_ref()
                .is_some_and(|cs| matches!(cs.align_self(), AlignSelf::Baseline))
        });
    if has_baseline
        && (matches!(
            style.flex_direction(),
            FlexDirection::Column | FlexDirection::ColumnReverse
        ) || container.children.iter().any(|c| {
            c.style
                .as_ref()
                .is_some_and(|cs| cs.writing_mode.is_vertical())
        }))
    {
        return true;
    }
    let is_wrap_reverse = matches!(
        style.flex_wrap(),
        FlexWrap::WrapReverse | FlexWrap::WrapReverseBalance
    );
    if is_wrap_reverse
        && matches!(
            style.align_items(),
            AlignItems::Start | AlignItems::End | AlignItems::SelfStart | AlignItems::SelfEnd
        )
    {
        return true;
    }
    container.children.iter().any(|c| {
        let Some(cs) = &c.style else {
            return false;
        };
        if is_wrap_reverse
            && matches!(
                cs.align_self(),
                AlignSelf::Start | AlignSelf::End | AlignSelf::SelfStart | AlignSelf::SelfEnd
            )
        {
            return true;
        }
        false
    })
}

fn fixed_length_px(len: &Length, fs: f32, rfs: f32, vp_h: f32) -> Option<f32> {
    match len {
        Length::Auto
        | Length::Percent(_)
        | Length::MinContent
        | Length::MaxContent
        | Length::FitContent
        | Length::Content => None,
        _ => Some(len.to_px_with_viewport(fs, rfs, 0.0, vp_h).max(0.0)),
    }
}

/// Computes the CSS Flexbox §9.9.1 intrinsic main size (min-content or max-content
/// border-box width) of a horizontal row flex container when items differ between their
/// `flex-basis` and `width` or content sizes.
#[allow(clippy::too_many_arguments)]
fn compute_flex_row_intrinsic_width(
    container: &LayoutBox,
    style: &mango_css::ComputedStyle,
    tree: &PooledTaffyTree,
    root_node: taffy::NodeId,
    in_flow_indices: &[usize],
    child_nodes: &[taffy::NodeId],
    is_min: bool,
    cb_h: f32,
    vp_h: f32,
    total_h_p_b: f32,
) -> Option<f32> {
    use mango_css::values::{BoxSizing, FlexDirection, FlexWrap};
    if style.writing_mode.is_vertical()
        || !matches!(
            style.flex_direction(),
            FlexDirection::Row | FlexDirection::RowReverse
        )
        || style.aspect_ratio().is_some()
        || in_flow_indices.is_empty()
    {
        return None;
    }

    struct ItemContrib {
        flex_base: f32,
        clamped_base: f32,
        raw_contrib: f32,
        used_min: f32,
        used_max: f32,
        grow: f32,
        shrink: f32,
        diff: f32,
    }

    let is_wrap = style.flex_wrap() != FlexWrap::NoWrap;
    let main_gap = fixed_length_px(
        &style.column_gap(),
        style.font_size,
        style.root_font_size,
        vp_h,
    )
    .unwrap_or(0.0);

    let mut items: SmallVec<[ItemContrib; 8]> = SmallVec::with_capacity(in_flow_indices.len());
    for (&idx, &c_node) in in_flow_indices.iter().zip(child_nodes.iter()) {
        let child = &container.children[idx];
        let cs = child.style.as_deref()?;
        let t_st = tree.style(c_node).ok()?;
        let ctx = tree.get_node_context(c_node).copied().unwrap_or_default();

        let (pb_h, _) =
            child_padding_and_border(Some(cs), cs.font_size, cs.root_font_size, 0.0, cb_h);
        let ml =
            fixed_length_px(&cs.margin_left, cs.font_size, cs.root_font_size, vp_h).unwrap_or(0.0);
        let mr =
            fixed_length_px(&cs.margin_right, cs.font_size, cs.root_font_size, vp_h).unwrap_or(0.0);
        let margin_h = ml + mr;

        let is_bb = t_st.box_sizing == taffy::style::BoxSizing::BorderBox
            || cs.box_sizing == BoxSizing::BorderBox;
        let to_outer = |v: f32| -> f32 { (if is_bb { v.max(pb_h) } else { v + pb_h }) + margin_h };

        let fixed_w_outer = t_st
            .size
            .width
            .maybe_resolve(None::<f32>, |_, _| 0.0)
            .map(to_outer);
        let fixed_max_outer = t_st
            .max_size
            .width
            .maybe_resolve(None::<f32>, |_, _| 0.0)
            .map(to_outer);
        let explicit_min_outer = if t_st.min_size.width.is_auto() {
            None
        } else {
            t_st.min_size
                .width
                .maybe_resolve(None::<f32>, |_, _| 0.0)
                .map(to_outer)
        };
        let fixed_basis_outer = t_st
            .flex_basis
            .maybe_resolve(None::<f32>, |_, _| 0.0)
            .map(to_outer);

        let content_min_outer = pb_h + margin_h + ctx.min_width;
        let content_max_outer = pb_h + margin_h + ctx.intrinsic_width;

        let raw_min_outer = match explicit_min_outer {
            Some(m) => m,
            None => {
                if let Some(spec) = fixed_w_outer {
                    spec.min(content_min_outer)
                } else {
                    content_min_outer
                }
            }
        };
        let used_max = fixed_max_outer.unwrap_or(f32::INFINITY).max(raw_min_outer);
        let used_min = raw_min_outer.min(used_max);

        let intrinsic_outer = if is_min {
            content_min_outer
        } else {
            content_max_outer
        };
        let flex_base = fixed_basis_outer
            .or(fixed_w_outer)
            .unwrap_or(content_max_outer);
        let clamped_base = flex_base.clamp(used_min, used_max);
        let raw_contrib = fixed_w_outer
            .unwrap_or(0.0)
            .max(intrinsic_outer)
            .clamp(used_min, used_max);

        items.push(ItemContrib {
            flex_base,
            clamped_base,
            raw_contrib,
            used_min,
            used_max,
            grow: t_st.flex_grow,
            shrink: t_st.flex_shrink,
            diff: raw_contrib - flex_base,
        });
    }

    let inner_w = if is_wrap && is_min {
        items
            .iter()
            .map(|it| {
                let mut c = it.raw_contrib;
                if it.grow == 0.0 {
                    c = c.min(it.flex_base);
                }
                if it.shrink == 0.0 {
                    c = c.max(it.flex_base);
                }
                c.clamp(it.used_min, it.used_max)
            })
            .fold(0.0f32, f32::max)
    } else {
        let mut chosen_fraction = f32::NEG_INFINITY;
        let mut sum_grow = 0.0f32;
        for it in &items {
            sum_grow += it.grow;
            let desired = if it.diff > 0.0 {
                if it.grow <= 0.0 {
                    0.0
                } else if it.grow < 1.0 {
                    it.diff * it.grow
                } else {
                    it.diff / it.grow
                }
            } else if it.diff < 0.0 {
                if it.shrink <= 0.0 {
                    f32::NEG_INFINITY
                } else {
                    it.diff / (it.shrink * it.flex_base.max(1.0))
                }
            } else {
                0.0
            };
            chosen_fraction = chosen_fraction.max(desired);
        }
        if !chosen_fraction.is_finite() {
            chosen_fraction = 0.0;
        }
        let gaps = if items.len() > 1 {
            (items.len() - 1) as f32 * main_gap
        } else {
            0.0
        };
        if chosen_fraction > 0.0 {
            let base_sum: f32 = items
                .iter()
                .map(|it| {
                    if it.grow > 0.0 {
                        it.flex_base
                    } else {
                        it.clamped_base
                    }
                })
                .sum();
            base_sum + gaps + chosen_fraction * sum_grow.max(1.0)
        } else {
            let sum: f32 = items
                .iter()
                .map(|it| {
                    if it.diff < 0.0 && it.shrink > 0.0 {
                        it.raw_contrib
                    } else {
                        it.clamped_base
                    }
                })
                .sum();
            sum + gaps
        }
    };

    let mut border_w = inner_w + total_h_p_b;
    if let Ok(root_st) = tree.style(root_node) {
        let root_is_bb = root_st.box_sizing == taffy::style::BoxSizing::BorderBox;
        let min_w = root_st
            .min_size
            .width
            .maybe_resolve(None::<f32>, |_, _| 0.0)
            .map(|v| if root_is_bb { v } else { v + total_h_p_b });
        let max_w = root_st
            .max_size
            .width
            .maybe_resolve(None::<f32>, |_, _| 0.0)
            .map(|v| if root_is_bb { v } else { v + total_h_p_b });
        if let Some(mx) = max_w {
            border_w = border_w.min(mx.max(total_h_p_b));
        }
        if let Some(mn) = min_w {
            border_w = border_w.max(mn.max(total_h_p_b));
        }
    }
    Some(border_w)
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
    if style.writing_mode != mango_css::values::WritingMode::HorizontalTb
        || matches!(style.display, Display::GridLanes | Display::InlineGridLanes)
    {
        return false;
    }

    if uses_taffy_unsupported_alignment(container, is_grid) {
        return false;
    }

    // Column-reverse multi-line wrap uses Mango's internal flex engine
    if !is_grid
        && style.flex_direction() == mango_css::values::FlexDirection::ColumnReverse
        && style.flex_wrap() != mango_css::values::FlexWrap::NoWrap
    {
        return false;
    }

    // Subgrid requires Mango's internal grid engine
    if is_grid {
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
    let (_, vp_h) = mango_css::get_current_viewport();
    let p_px = |p: &mango_css::values::Length| {
        p.to_px_with_viewport(font_size, root_font_size, cb_w, vp_h)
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
            .to_px_with_viewport(font_size, root_font_size, cb_w, vp_h)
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
            .to_px_with_viewport(font_size, root_font_size, cb_w, vp_h)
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
            let mut adj_max_h = (max_h - 6.0).max(0.0);
            if container_taffy_style.min_size.height.into_raw().tag()
                == taffy::style::CompactLength::LENGTH_TAG
            {
                adj_max_h = adj_max_h.max(container_taffy_style.min_size.height.into_raw().value());
            }
            container_taffy_style.max_size.height = taffy::style_helpers::length(adj_max_h);
        }
    }
    if has_v_scrollbar {
        let max_w = style
            .max_width
            .to_px_with_viewport(font_size, root_font_size, 0.0, vp_h);
        if max_w > 0.0 && style.max_width != Length::Auto {
            let mut adj_max_w = (max_w - 6.0).max(0.0);
            if container_taffy_style.min_size.width.into_raw().tag()
                == taffy::style::CompactLength::LENGTH_TAG
            {
                adj_max_w = adj_max_w.max(container_taffy_style.min_size.width.into_raw().value());
            }
            container_taffy_style.max_size.width = taffy::style_helpers::length(adj_max_w);
        }
    }
    let is_block_level = matches!(style.display, Display::Flex | Display::Grid);
    let is_shrink_wrap_width = matches!(style.width, Length::FitContent)
        || (style.width == Length::Auto
            && !is_pos
            && !is_ifc
            && (matches!(style.display, Display::InlineGrid | Display::InlineFlex)
                || style.float != mango_css::values::Float::None));
    let is_min_content_w = style.width == Length::MinContent;
    let is_max_content_w = style.width == Length::MaxContent;
    if is_block_level
        && style.width == Length::Auto
        && !is_pos
        && !is_ifc
        && style.float == mango_css::values::Float::None
        && cb_w > 0.0
    {
        let m_h = if style.margin_left != Length::Auto {
            margin_left
        } else {
            0.0
        } + if style.margin_right != Length::Auto {
            margin_right
        } else {
            0.0
        };
        let avail_cb = (cb_w - m_h).max(0.0);
        let net_w = if style.box_sizing == mango_css::values::BoxSizing::BorderBox {
            avail_cb
        } else {
            (avail_cb - total_h_p_b).max(0.0)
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
    } else if is_min_content_w || is_max_content_w || is_shrink_wrap_width {
        container_taffy_style.size.width = taffy::style_helpers::auto();
    }

    crate::containment::sync_auto_remembered_state(container);
    let is_w_intrinsic = matches!(
        style.width,
        Length::Auto
            | Length::MinContent
            | Length::MaxContent
            | Length::FitContent
            | Length::Content
    );
    let is_h_intrinsic = matches!(
        style.height,
        Length::Auto
            | Length::MinContent
            | Length::MaxContent
            | Length::FitContent
            | Length::Content
    );
    let skip_children = crate::containment::is_skipping_contents(container);
    let is_bb = style.box_sizing == mango_css::values::BoxSizing::BorderBox;
    if is_w_intrinsic
        && let Some(contained_iw) =
            crate::containment::resolve_contained_intrinsic_width(container, cb_w, cb_h)
    {
        let w = contained_iw.unwrap_or(0.0);
        container_taffy_style.size.width =
            taffy::style_helpers::length(if is_bb { w + total_h_p_b } else { w });
    }
    if is_h_intrinsic
        && let Some(contained_ih) =
            crate::containment::resolve_contained_intrinsic_height(container, cb_w, cb_h)
    {
        let h = contained_ih.unwrap_or(0.0);
        container_taffy_style.size.height =
            taffy::style_helpers::length(if is_bb { h + total_v_p_b } else { h });
    }

    let root_node = match tree.new_leaf(container_taffy_style) {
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
    let container_content_h = if is_definite_container
        && container.dimensions.content.size.height > 0.0
    {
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
    if is_grid && (container_content_w != cb_w || container_content_h != cb_h) {
        if let Ok(mut st) = tree.style(root_node).cloned() {
            st.grid_template_columns = super::convert::to_taffy_grid_template(
                style.grid_template_columns(),
                font_size,
                root_font_size,
                container_content_w,
            );
            st.grid_template_rows = super::convert::to_taffy_grid_template(
                style.grid_template_rows(),
                font_size,
                root_font_size,
                container_content_h,
            );
            st.grid_auto_columns = super::convert::to_taffy_grid_auto_tracks(
                style.grid_auto_columns(),
                font_size,
                root_font_size,
                container_content_w,
            );
            st.grid_auto_rows = super::convert::to_taffy_grid_auto_tracks(
                style.grid_auto_rows(),
                font_size,
                root_font_size,
                container_content_h,
            );
            let _ = tree.set_style(root_node, st);
        }
    }

    let mut in_flow_indices: SmallVec<[usize; 8]> = SmallVec::new();
    let mut child_nodes: SmallVec<[taffy::NodeId; 8]> = SmallVec::new();

    if !skip_children {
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
            let intrinsic_cb_h = if matches!(s_opt.map(|s| s.height), Some(Length::Percent(_))) {
                0.0
            } else {
                child_cb_h
            };
            let (min_int_w, int_w, int_h, can_skip_wider_measure) =
                compute_child_intrinsic_sizes(child, child_cb_w, intrinsic_cb_h, font_size);
            let is_child_table = child.tag_name.as_deref() == Some("table")
                || matches!(
                    s_opt.map(|s| s.display),
                    Some(
                        mango_css::values::Display::Table | mango_css::values::Display::InlineTable
                    )
                );
            taffy_style.item_is_replaced = child.box_type.is_replaced();
            taffy_style.item_is_table = is_child_table;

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
                            taffy_style.size.height =
                                taffy::style_helpers::length(*intrinsic_height);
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
                if overflow_hidden && s_opt.map(|s| s.min_width.is_auto()).unwrap_or(true) {
                    if is_row {
                        taffy_style.min_size.width = taffy::style_helpers::zero();
                    } else {
                        taffy_style.min_size.height = taffy::style_helpers::zero();
                    }
                }
                if let Some(cs) = child_style {
                    let (pad_h, _) = if cs.box_sizing == mango_css::values::BoxSizing::BorderBox {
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
                    match cs.min_width {
                        Length::MinContent => {
                            taffy_style.min_size.width =
                                taffy::style_helpers::length(min_int_w + pad_h);
                        }
                        Length::MaxContent | Length::FitContent => {
                            taffy_style.min_size.width =
                                taffy::style_helpers::length(int_w + pad_h);
                        }
                        _ => {}
                    }
                    match cs.max_width {
                        Length::MinContent => {
                            taffy_style.max_size.width =
                                taffy::style_helpers::length(min_int_w + pad_h);
                        }
                        Length::MaxContent | Length::FitContent => {
                            taffy_style.max_size.width =
                                taffy::style_helpers::length(int_w + pad_h);
                        }
                        _ => {}
                    }
                }

                let is_child_table_unused = false;
                if is_child_table && !is_child_table_unused {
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
                        if let Some(max_l) = taffy_style
                            .max_size
                            .width
                            .resolve_to_option(child_cb_w, |_, _| 0.0)
                        {
                            if max_l < final_min_w {
                                taffy_style.max_size.width =
                                    taffy::style_helpers::length(final_min_w);
                            }
                        }
                    }

                    let maybe_overridden: LayoutBox;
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
                        maybe_overridden = b;
                        &maybe_overridden
                    } else {
                        &*child
                    };
                    let measured_tbl_h =
                        crate::flex_flow::sizing::measure_flex_child_intrinsic_height(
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
                        let has_explicit_zero_basis = matches!(
                            child_style.map(|s| s.flex_basis()),
                            Some(Length::Px(0.0) | Length::Percent(0.0))
                        );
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
                                taffy_style.size.height =
                                    taffy::style_helpers::length(px + captions_h);
                            }
                            if !is_row {
                                if let Length::Px(px) = cs.flex_basis() {
                                    taffy_style.flex_basis =
                                        taffy::style_helpers::length(px + captions_h);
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
                    child_idx: idx,
                    min_width: min_int_w,
                    intrinsic_width: eff_int_w,
                    intrinsic_height: eff_int_h,
                    can_skip_wider_measure,
                },
            ) {
                Ok(n) => n,
                Err(_) => return false,
            };

            in_flow_indices.push(idx);
            child_nodes.push(child_node);
        }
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
    } else if is_min_content_w {
        AvailableSpace::MinContent
    } else if is_max_content_w || is_shrink_wrap_width {
        AvailableSpace::MaxContent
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

    let children_ref: &[LayoutBox] = &container.children;
    let uses_baseline = matches!(
        style.align_items(),
        mango_css::values::AlignItems::Baseline | mango_css::values::AlignItems::LastBaseline
    ) || children_ref.iter().any(|c| {
        c.style.as_ref().is_some_and(|cs| {
            matches!(
                cs.align_self(),
                mango_css::values::AlignSelf::Baseline | mango_css::values::AlignSelf::LastBaseline
            )
        })
    });

    let mut measure_height_memo: SmallVec<[(usize, u32, f32); 16]> = SmallVec::new();
    let mut run_taffy_compute =
        |tree: &mut PooledTaffyTree, avail: taffy::geometry::Size<AvailableSpace>| {
            tree.compute_layout_with_measure(
            root_node,
            avail,
            |inputs, _node_id, context, t_style| {
                let ctx = context.copied().unwrap_or_default();
                let child = children_ref.get(ctx.child_idx);
                let mut out = taffy::compute_leaf_layout(
                    inputs,
                    t_style,
                    |_, _| 0.0,
                    |known_dims, avail_space| {
                        let resolved_h = known_dims.height.or_else(|| {
                            child.and_then(|c| {
                                let cs = c.style.as_deref()?;
                                if let Length::Percent(p) = cs.height
                                    && let AvailableSpace::Definite(ah) = avail_space.height
                                {
                                    Some((p / 100.0) * ah)
                                } else {
                                    None
                                }
                            })
                        });

                        let (dyn_min_w, dyn_max_w) = if known_dims.width.is_none()
                            && let Some(h_px) = resolved_h
                            && h_px > 0.0
                            && let Some(c) = child
                            && let Some(cs) = c.style.as_deref()
                            && matches!(cs.height, Length::Percent(_))
                        {
                            let (m_min, m_max) = crate::scratchpad::with_intrinsic_width_cache(|memo| {
                                crate::table_flow::measure_box_content_intrinsic_widths_with_height(
                                    c,
                                    cs.font_size,
                                    FontWeight::Regular,
                                    FontFamily::SansSerif,
                                    memo,
                                    Some(h_px),
                                )
                            });
                            let (pad_h, _) = child_padding_and_border(
                                Some(cs),
                                font_size,
                                root_font_size,
                                child_cb_w,
                                child_cb_h,
                            );
                            let ml = match cs.margin_left {
                                Length::Px(px) => px,
                                Length::Rem(rem) => rem * cs.root_font_size,
                                Length::Em(em) => em * cs.font_size,
                                _ => 0.0,
                            };
                            let mr = match cs.margin_right {
                                Length::Px(px) => px,
                                Length::Rem(rem) => rem * cs.root_font_size,
                                Length::Em(em) => em * cs.font_size,
                                _ => 0.0,
                            };
                            let net_min = (m_min - pad_h - ml - mr).max(0.0);
                            let net_max = (m_max - pad_h - ml - mr).max(net_min);
                            (net_min, net_max)
                        } else {
                            (ctx.min_width, ctx.intrinsic_width)
                        };

                        let eff_w = known_dims.width.unwrap_or_else(|| match avail_space.width {
                            AvailableSpace::MinContent => dyn_min_w,
                            AvailableSpace::MaxContent => dyn_max_w,
                            AvailableSpace::Definite(aw) => dyn_max_w.min(aw).max(dyn_min_w),
                        });
                        let h = match (known_dims.height, t_style.aspect_ratio) {
                            (Some(h), _) => h,
                            (None, Some(r)) if r > 0.0 => eff_w / r,
                            (None, _) => {
                                let skip_wider = ctx.can_skip_wider_measure
                                    && eff_w >= ctx.intrinsic_width - 0.5;
                                if !skip_wider
                                    && eff_w >= 0.0
                                    && (eff_w - ctx.intrinsic_width).abs() > 0.5
                                    && let Some(c) = child
                                    && !c.children.is_empty()
                                {
                                    let w_bits = eff_w.to_bits();
                                    if let Some(&(_, _, cached_h)) = measure_height_memo
                                        .iter()
                                        .find(|&&(idx, wb, _)| idx == ctx.child_idx && wb == w_bits)
                                    {
                                        cached_h
                                    } else {
                                        let cs = c.style.as_deref();
                                        let c_fs = cs.map(|s| s.font_size).unwrap_or(font_size);
                                        let c_rfs =
                                            cs.map(|s| s.root_font_size).unwrap_or(root_font_size);
                                        let h = crate::flex_flow::sizing::measure_flex_child_intrinsic_height(
                                            c, eff_w, c_fs, c_rfs, child_cb_h,
                                        );
                                        if measure_height_memo.len() < 64 {
                                            measure_height_memo.push((ctx.child_idx, w_bits, h));
                                        }
                                        h
                                    }
                                } else {
                                    ctx.intrinsic_height
                                }
                            }
                        };
                        let w = match (known_dims.width, t_style.aspect_ratio) {
                            (Some(w), _) => w,
                            (None, Some(r)) if r > 0.0 && known_dims.height.is_some() => h * r,
                            _ => eff_w,
                        };
                        taffy::geometry::Size {
                            width: w,
                            height: h,
                        }
                    },
                );
                if uses_baseline
                    && out.baselines.first.is_none()
                    && let Some(c) = child
                {
                    let c_fs = c.style.as_deref().map(|s| s.font_size).unwrap_or(font_size);
                    let ascent_opt = if let Some(ascent) =
                        crate::flex_flow::item::find_first_baseline_ascent(c, c_fs)
                    {
                        Some(ascent)
                    } else if !c.children.is_empty()
                        && c.style.as_deref().is_some_and(|cs| {
                            matches!(
                                cs.display,
                                Display::Flex | Display::InlineFlex | Display::Grid | Display::InlineGrid
                            )
                        })
                    {
                        let mut temp = c.clone();
                        let pb = c
                            .style
                            .as_deref()
                            .map(|cs| {
                                child_padding_and_border(
                                    Some(cs),
                                    c_fs,
                                    cs.root_font_size,
                                    child_cb_w,
                                    child_cb_h,
                                )
                            })
                            .unwrap_or((0.0, 0.0));
                        let inner_cb = Dimensions::new(Rect::new(
                            0.0,
                            0.0,
                            (out.size.width - pb.0).max(0.0),
                            (out.size.height - pb.1).max(0.0),
                        ));
                        let mut fc = FloatContext::new();
                        if matches!(
                            c.style.as_deref().map(|s| s.display),
                            Some(Display::Grid | Display::InlineGrid)
                        ) {
                            crate::grid_flow::layout_grid(&mut temp, &inner_cb, &mut fc);
                        } else {
                            crate::flex_flow::layout_flex(&mut temp, &inner_cb, &mut fc);
                        }
                        crate::flex_flow::item::find_first_baseline_ascent(&temp, c_fs)
                    } else {
                        None
                    };
                    if let Some(ascent) = ascent_opt {
                        let pb_top = out.size.height.min(
                            c.style
                                .as_deref()
                                .map(|cs| {
                                    cs.padding_top.to_px_with_viewport(
                                        c_fs,
                                        cs.root_font_size,
                                        child_cb_w,
                                        child_cb_h,
                                    ) + cs.border_top_width
                                })
                                .unwrap_or(0.0),
                        );
                        out.baselines.first = Some(pb_top + ascent);
                    }
                }
                out
            },
        )
        };

    let is_row_container = !style.writing_mode.is_vertical()
        && matches!(
            style.flex_direction(),
            mango_css::values::FlexDirection::Row | mango_css::values::FlexDirection::RowReverse
        );
    let (_, vp_h_now) = mango_css::get_current_viewport();
    let handled_row_intrinsic = if !is_grid && is_row_container && !is_definite_container {
        if is_min_content_w {
            if let Some(min_w) = compute_flex_row_intrinsic_width(
                container,
                &style,
                &tree,
                root_node,
                &in_flow_indices,
                &child_nodes,
                true,
                cb_h,
                vp_h_now,
                total_h_p_b,
            ) && let Ok(mut st) = tree.style(root_node).cloned()
            {
                st.box_sizing = taffy::style::BoxSizing::BorderBox;
                st.size.width = taffy::style_helpers::length(min_w);
                let _ = tree.set_style(root_node, st);
                let _ = run_taffy_compute(
                    &mut tree,
                    taffy::geometry::Size {
                        width: AvailableSpace::Definite(min_w),
                        height: avail_h,
                    },
                );
                true
            } else {
                false
            }
        } else if is_max_content_w {
            if let Some(max_w) = compute_flex_row_intrinsic_width(
                container,
                &style,
                &tree,
                root_node,
                &in_flow_indices,
                &child_nodes,
                false,
                cb_h,
                vp_h_now,
                total_h_p_b,
            ) && let Ok(mut st) = tree.style(root_node).cloned()
            {
                st.box_sizing = taffy::style::BoxSizing::BorderBox;
                st.size.width = taffy::style_helpers::length(max_w);
                let _ = tree.set_style(root_node, st);
                let _ = run_taffy_compute(
                    &mut tree,
                    taffy::geometry::Size {
                        width: AvailableSpace::Definite(max_w),
                        height: avail_h,
                    },
                );
                true
            } else {
                false
            }
        } else if is_shrink_wrap_width && cb_w >= 0.0 {
            if let (Some(min_w), Some(max_w)) = (
                compute_flex_row_intrinsic_width(
                    container,
                    &style,
                    &tree,
                    root_node,
                    &in_flow_indices,
                    &child_nodes,
                    true,
                    cb_h,
                    vp_h_now,
                    total_h_p_b,
                ),
                compute_flex_row_intrinsic_width(
                    container,
                    &style,
                    &tree,
                    root_node,
                    &in_flow_indices,
                    &child_nodes,
                    false,
                    cb_h,
                    vp_h_now,
                    total_h_p_b,
                ),
            ) && let Ok(mut st) = tree.style(root_node).cloned()
            {
                let avail_shrink = (cb_w - margin_left - margin_right).max(0.0);
                let fit_w = avail_shrink.min(max_w).max(min_w);
                st.box_sizing = taffy::style::BoxSizing::BorderBox;
                st.size.width = taffy::style_helpers::length(fit_w);
                let _ = tree.set_style(root_node, st);
                let _ = run_taffy_compute(
                    &mut tree,
                    taffy::geometry::Size {
                        width: AvailableSpace::Definite(fit_w),
                        height: avail_h,
                    },
                );
                true
            } else {
                false
            }
        } else {
            false
        }
    } else {
        false
    };

    if !handled_row_intrinsic {
        if run_taffy_compute(&mut tree, available_space).is_err() {
            return false;
        }
        if !is_grid
            && !is_row_container
            && (is_min_content_w || is_max_content_w)
            && !is_definite_container
            && in_flow_indices.iter().any(|&idx| {
                container.children[idx].style.as_deref().is_some_and(|cs| {
                    matches!(
                        (&cs.width, &cs.min_width, &cs.max_width),
                        (Length::Percent(_), _, _)
                            | (_, Length::Percent(_), _)
                            | (_, _, Length::Percent(_))
                    )
                })
            })
            && let Ok(solved_layout) = tree.layout(root_node)
            && let Ok(mut st) = tree.style(root_node).cloned()
        {
            let solved_w = solved_layout.size.width;
            st.box_sizing = taffy::style::BoxSizing::BorderBox;
            st.size.width = taffy::style_helpers::length(solved_w);
            let _ = tree.set_style(root_node, st);
            let _ = run_taffy_compute(
                &mut tree,
                taffy::geometry::Size {
                    width: AvailableSpace::Definite(solved_w),
                    height: avail_h,
                },
            );
        } else if is_shrink_wrap_width && !is_definite_container && cb_w >= 0.0 {
            let avail_shrink = (cb_w - margin_left - margin_right).max(0.0);
            if let Ok(max_layout) = tree.layout(root_node)
                && max_layout.size.width > avail_shrink + 0.5
            {
                if run_taffy_compute(
                    &mut tree,
                    taffy::geometry::Size {
                        width: AvailableSpace::MinContent,
                        height: avail_h,
                    },
                )
                .is_ok()
                    && let Ok(min_layout) = tree.layout(root_node)
                {
                    let fit_w = avail_shrink.max(min_layout.size.width);
                    if let Ok(mut st) = tree.style(root_node).cloned() {
                        st.size.width = taffy::style_helpers::length(fit_w);
                        let _ = tree.set_style(root_node, st);
                        let _ = run_taffy_compute(
                            &mut tree,
                            taffy::geometry::Size {
                                width: AvailableSpace::Definite(fit_w),
                                height: avail_h,
                            },
                        );
                    }
                }
            }
        }
    }

    let prop_ctx = propagate::TaffyPropagateCtx {
        style: &style,
        tree: &tree,
        root_node,
        in_flow_indices: &in_flow_indices,
        child_nodes: &child_nodes,
        is_grid,
        is_pos,
        is_ifc,
        has_v_scrollbar,
        cb_w,
        cb_h,
        vp_h: mango_css::get_current_viewport().1,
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
    };
    propagate::propagate_taffy_results(container, containing_block, float_ctx, prop_ctx)
}

mod propagate;
