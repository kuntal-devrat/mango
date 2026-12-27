use mango_core::Rect;
use mango_css::computed::ComputedStyle;
use mango_paint::{DisplayCommand, DisplayList};
use smallvec::SmallVec;

use crate::box_model::BoxType;
use crate::box_tree::LayoutBox;

use std::sync::Arc;

use super::builder::render_layout_box;
use super::paint_layer::{creates_stacking_context, paint_layer_of};
use super::scrollbars::paint_container_scrollbars;
use super::text::{ClipTextPaint, extract_clip_text_paint};

#[derive(Debug, Clone, Copy)]
pub(crate) struct StickyContainingBlock {
    pub rect: Rect,
    pub scroll_right: Option<f32>,
    pub scroll_bottom: Option<f32>,
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct StickyScrollViewports {
    pub x: Option<Rect>,
    pub y: Option<Rect>,
}

pub(crate) fn update_sticky_scroll_viewports(
    node: &LayoutBox,
    offset_x: f32,
    offset_y: f32,
    current: StickyScrollViewports,
) -> StickyScrollViewports {
    if matches!(node.tag_name.as_deref(), Some("html") | Some("body")) {
        return current;
    }
    let Some(s) = &node.style else {
        return current;
    };
    let is_scroll = |ov: mango_css::values::Overflow| {
        matches!(
            ov,
            mango_css::values::Overflow::Hidden
                | mango_css::values::Overflow::Scroll
                | mango_css::values::Overflow::Auto
        )
    };
    let sx = is_scroll(s.overflow_x);
    let sy = is_scroll(s.overflow_y);
    if !sx && !sy {
        return current;
    }
    let content_rect = Rect::new(
        node.dimensions.content.x() + offset_x,
        node.dimensions.content.y() + offset_y,
        node.dimensions.content.width(),
        node.dimensions.content.height(),
    );
    StickyScrollViewports {
        x: if sx { Some(content_rect) } else { current.x },
        y: if sy { Some(content_rect) } else { current.y },
    }
}

fn sticky_axis_target(
    in_flow: f32,
    size: f32,
    viewport_start: f32,
    viewport_size: f32,
    min_inset: mango_css::values::Length,
    max_inset: mango_css::values::Length,
    font_size: f32,
    containing_start: f32,
    containing_end: f32,
    containing_scroll_end: Option<f32>,
    inline_offset: f32,
    margin_start: f32,
    margin_end: f32,
    is_rtl: bool,
) -> f32 {
    let has_min = min_inset != mango_css::values::Length::Auto;
    let has_max = max_inset != mango_css::values::Length::Auto;
    if !has_min && !has_max {
        return in_flow;
    }

    let mut min_px = if has_min {
        min_inset.to_px(font_size, 16.0, viewport_size)
    } else {
        0.0
    };
    let mut max_px = if has_max {
        max_inset.to_px(font_size, 16.0, viewport_size)
    } else {
        0.0
    };

    // CSS Position 3 § 6.2:
    // If the sticky view rectangle size in this axis is less than the size
    // of the border box of the sticky box, the effective end-edge inset
    // is reduced (possibly becoming negative) to bring the sticky view
    // rectangle's size up to the size of the border box.
    // In LTR/vertical, start is min (top/left) and end is max (bottom/right).
    // In RTL, start is max (right) and end is min (left).
    let oversized_view = viewport_size - min_px - max_px < size;
    if oversized_view {
        if is_rtl {
            if has_max {
                min_px = viewport_size - max_px - size;
            }
        } else if has_min {
            max_px = viewport_size - min_px - size;
        }
    }

    let min_edge = viewport_start + min_px + inline_offset;
    let max_edge = viewport_start + viewport_size - max_px - size - margin_end;
    let mut target = in_flow;

    if is_rtl {
        if has_max && in_flow > max_edge {
            target = max_edge;
        }
        if has_min && target < min_edge {
            target = min_edge;
        }
    } else {
        if has_min && in_flow < min_edge {
            target = min_edge;
        }
        if has_max && target > max_edge {
            target = max_edge;
        }
    }

    let eff_containing_end = containing_scroll_end
        .unwrap_or(containing_end)
        .max(containing_end);

    // A sticky translation cannot move the margin box outside its containing
    // block. If the requested movement would require an inverted range (for
    // example, an item larger than the containing block), leave it in-flow.
    if target > in_flow {
        let max_target = eff_containing_end - size - margin_end;
        if max_target >= in_flow {
            target = target.min(max_target);
        } else {
            target = in_flow;
        }
    } else if target < in_flow {
        let min_target = containing_start + margin_start;
        if min_target <= in_flow {
            target = target.max(min_target);
        } else {
            target = in_flow;
        }
    }

    target
}

/// Computes the sticky-positioning displacement for `child` within `parent`.
///
/// Shared by the painter and by layout-geometry publication so that
/// `getBoundingClientRect()` observes exactly the offset that is painted.
///
/// `escaped_scroll_x/y` carries the scroll-container scroll offset that was
/// canceled by a fixed or absolutely-positioned ancestor.  When non-zero the
/// in-flow position has had the scroll added back (so the element does not
/// visually scroll), but sticky math must still see the scrolled position.
/// We subtract the escaped amount to recover the effective scrollport
/// coordinate (CSS Position 3 §6.2 — the scroll container is determined by
/// the nearest scroll-container ancestor, regardless of intervening
/// fixed/absolute elements).
#[allow(clippy::too_many_arguments)]
pub(crate) fn sticky_shift(
    parent: &LayoutBox,
    child: &LayoutBox,
    cs: &ComputedStyle,
    pad_box: Rect,
    active_viewport: StickyScrollViewports,
    active_table: Option<Rect>,
    child_offset_x: f32,
    child_offset_y: f32,
    scroll_x: f32,
    scroll_y: f32,
    escaped_scroll_x: f32,
    escaped_scroll_y: f32,
    sticky_cb: Option<StickyContainingBlock>,
) -> (f32, f32) {
    let (vw_fallback, vh_fallback) = mango_css::values::get_current_viewport();
    let (viewport_x, viewport_w) = match active_viewport.x {
        Some(vp) => (vp.x(), vp.width()),
        None => (scroll_x, vw_fallback),
    };
    let (viewport_y, viewport_h) = match active_viewport.y {
        Some(vp) => (vp.y(), vp.height()),
        None => (scroll_y, vh_fallback),
    };

    // Recover the effective scrollport coordinate: subtract the scroll
    // offset that a fixed/absolute ancestor canceled.
    let in_flow_x = child.dimensions.border_box().x() + child_offset_x - escaped_scroll_x;
    let in_flow_y = child.dimensions.border_box().y() + child_offset_y - escaped_scroll_y;
    let w = child.dimensions.border_box().width();
    let h = child.dimensions.border_box().height();

    // Containing block is the table for table parts, otherwise the parent's content box.
    let is_table_part = matches!(
        parent.tag_name.as_deref(),
        Some("tr" | "tbody" | "thead" | "tfoot" | "table")
    ) || parent.style.as_ref().is_some_and(|s| {
        matches!(
            s.display,
            mango_css::values::Display::Table
                | mango_css::values::Display::InlineTable
                | mango_css::values::Display::TableRow
                | mango_css::values::Display::TableRowGroup
                | mango_css::values::Display::TableHeaderGroup
                | mango_css::values::Display::TableFooterGroup
        )
    });
    let parent_is_inline = matches!(parent.box_type, BoxType::InlineNode | BoxType::TextNode(_))
        || parent
            .style
            .as_ref()
            .is_some_and(|s| s.display == mango_css::values::Display::Inline);
    let (cb_top, cb_bottom, cb_left, cb_right, containing_scroll_right, containing_scroll_bottom) =
        if is_table_part && let Some(tb) = active_table {
            (tb.y(), tb.bottom(), tb.x(), tb.right(), None, None)
        } else if (parent_is_inline || parent.is_anonymous())
            && let Some(scb) = sticky_cb
        {
            (
                scb.rect.y() + parent.dimensions.padding.top,
                scb.rect.bottom() - parent.dimensions.padding.bottom,
                scb.rect.x() + parent.dimensions.padding.left,
                scb.rect.right() - parent.dimensions.padding.right,
                scb.scroll_right,
                scb.scroll_bottom,
            )
        } else {
            let (sr, sb) = if parent.is_scroll_container() {
                let (sw, sh) = parent.scrollable_extent();
                (
                    Some(
                        pad_box.x() + sw - parent.dimensions.padding.right - parent.scroll_offset_x,
                    ),
                    Some(
                        pad_box.y() + sh
                            - parent.dimensions.padding.bottom
                            - parent.scroll_offset_y,
                    ),
                )
            } else {
                (None, None)
            };
            let (cb_t, cb_b, cb_l, cb_r) = if parent.is_scroll_container() {
                let (sw, sh) = parent.scrollable_extent();
                (
                    pad_box.y() + parent.dimensions.padding.top - parent.scroll_offset_y,
                    pad_box.y() + sh - parent.dimensions.padding.bottom - parent.scroll_offset_y,
                    pad_box.x() + parent.dimensions.padding.left - parent.scroll_offset_x,
                    pad_box.x() + sw - parent.dimensions.padding.right - parent.scroll_offset_x,
                )
            } else {
                (
                    pad_box.y() + parent.dimensions.padding.top,
                    pad_box.bottom() - parent.dimensions.padding.bottom,
                    pad_box.x() + parent.dimensions.padding.left,
                    pad_box.right() - parent.dimensions.padding.right,
                )
            };
            (cb_t, cb_b, cb_l, cb_r, sr, sb)
        };

    let is_inline_text = matches!(child.box_type, BoxType::TextNode(_));
    let inline_offset_y = if is_inline_text {
        child.dimensions.margin.top
    } else {
        0.0
    };
    let inline_offset_x = if is_inline_text {
        child.dimensions.margin.left
    } else {
        0.0
    };

    let margin_top = if cs.margin_top == mango_css::values::Length::Auto {
        0.0
    } else {
        cs.margin_top.to_px(cs.font_size, 16.0, viewport_h)
    };
    let margin_bottom = if cs.margin_bottom == mango_css::values::Length::Auto {
        0.0
    } else {
        cs.margin_bottom.to_px(cs.font_size, 16.0, viewport_h)
    };
    let margin_left = if cs.margin_left == mango_css::values::Length::Auto {
        0.0
    } else {
        cs.margin_left.to_px(cs.font_size, 16.0, viewport_w)
    };
    let margin_right = if cs.margin_right == mango_css::values::Length::Auto {
        0.0
    } else {
        cs.margin_right.to_px(cs.font_size, 16.0, viewport_w)
    };

    let target_y = sticky_axis_target(
        in_flow_y,
        h,
        viewport_y,
        viewport_h,
        cs.top,
        cs.bottom,
        cs.font_size,
        cb_top,
        cb_bottom,
        containing_scroll_bottom,
        inline_offset_y,
        margin_top,
        margin_bottom,
        false,
    );
    let is_rtl_x = parent
        .style
        .as_ref()
        .map(|s| s.direction == mango_css::values::Direction::Rtl)
        .unwrap_or(false);
    let target_x = sticky_axis_target(
        in_flow_x,
        w,
        viewport_x,
        viewport_w,
        cs.left,
        cs.right,
        cs.font_size,
        cb_left,
        cb_right,
        containing_scroll_right,
        inline_offset_x,
        margin_left,
        margin_right,
        is_rtl_x,
    );

    (target_x - in_flow_x, target_y - in_flow_y)
}

struct PaintItem<'a> {
    child: &'a LayoutBox,
    is_flex_or_grid_item: bool,
    is_sc: bool,
    orig_idx: usize,
    offset_x: f32,
    offset_y: f32,
    clip_text: Option<Arc<ClipTextPaint>>,
}

#[allow(clippy::too_many_arguments)]
fn collect_hoisted_stacking_contexts<'a>(
    parent: &'a LayoutBox,
    offset_x: f32,
    offset_y: f32,
    parent_opacity: f32,
    skip_html_bg: bool,
    skip_body_bg: bool,
    inherited_clip_text: Option<&Arc<ClipTextPaint>>,
    out: &mut SmallVec<[PaintItem<'a>; 8]>,
    orig_idx_counter: &mut usize,
) {
    let parent_style = parent.style.as_deref();
    let parent_is_visible = parent_style.is_none_or(|s| s.is_visible());
    let is_html = parent
        .tag_name
        .as_deref()
        .is_some_and(|t| t.eq_ignore_ascii_case("html"));
    let is_body = parent
        .tag_name
        .as_deref()
        .is_some_and(|t| t.eq_ignore_ascii_case("body"));
    let skip_this_bg = (skip_html_bg && is_html) || (skip_body_bg && is_body);
    let orig_bb = parent.dimensions.border_box();
    let border_box = Rect::new(
        orig_bb.x() + offset_x,
        orig_bb.y() + offset_y,
        orig_bb.width(),
        orig_bb.height(),
    );
    let own_clip = if parent_is_visible && !skip_this_bg {
        parent_style
            .and_then(|s| extract_clip_text_paint(s, border_box, parent_opacity))
            .map(Arc::new)
    } else {
        None
    };
    let active_clip = own_clip.as_ref().or(inherited_clip_text);
    let parent_is_fg = parent.style.as_ref().is_some_and(|s| {
        matches!(
            s.display,
            mango_css::values::Display::Flex
                | mango_css::values::Display::InlineFlex
                | mango_css::values::Display::Grid
                | mango_css::values::Display::InlineGrid
                | mango_css::values::Display::GridLanes
                | mango_css::values::Display::InlineGridLanes
        )
    });
    let mut child_offset_x = offset_x;
    let mut child_offset_y = offset_y;
    if parent.is_scroll_container() {
        child_offset_x -= parent.scroll_offset_x;
        child_offset_y -= parent.scroll_offset_y;
    }
    for child in &parent.children {
        let is_item = parent_is_fg && !child.is_out_of_flow();
        let is_sc = creates_stacking_context(child, is_item);
        let child_clip = if child.is_out_of_flow() {
            None
        } else {
            active_clip.cloned()
        };
        if is_sc {
            *orig_idx_counter += 1;
            out.push(PaintItem {
                child,
                is_flex_or_grid_item: is_item,
                is_sc: true,
                orig_idx: *orig_idx_counter,
                offset_x: child_offset_x,
                offset_y: child_offset_y,
                clip_text: child_clip,
            });
        } else {
            collect_hoisted_stacking_contexts(
                child,
                child_offset_x,
                child_offset_y,
                parent_opacity,
                skip_html_bg,
                skip_body_bg,
                child_clip.as_ref(),
                out,
                orig_idx_counter,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_children_and_scrollbars(
    box_node: &LayoutBox,
    style: Option<&ComputedStyle>,
    pad_box: Rect,
    offset_x: f32,
    offset_y: f32,
    scroll_x: f32,
    scroll_y: f32,
    opacity: f32,
    list: &mut DisplayList,
    scroll_viewport: StickyScrollViewports,
    table_rect: Option<Rect>,
    escaped_scroll_x: f32,
    escaped_scroll_y: f32,
    sticky_cb: Option<StickyContainingBlock>,
    skip_html_bg: bool,
    skip_body_bg: bool,
    is_stacking_context: bool,
    active_clip_text: Option<&Arc<ClipTextPaint>>,
) {
    if box_node.children.is_empty() && !box_node.is_scroll_container() {
        let has_column_rules = style.is_some_and(|s| {
            s.column_rule_style() != mango_css::values::BorderStyle::None
                && s.column_rule_color().a > 0
                && s.column_count().unwrap_or(0) > 1
        });
        if !has_column_rules {
            return;
        }
    }

    let active_viewport =
        update_sticky_scroll_viewports(box_node, offset_x, offset_y, scroll_viewport);
    let active_table = if box_node.tag_name.as_deref() == Some("table") {
        Some(pad_box)
    } else {
        table_rect
    };
    let is_flex_or_grid = style.is_some_and(|s| {
        matches!(
            s.display,
            mango_css::values::Display::Flex
                | mango_css::values::Display::InlineFlex
                | mango_css::values::Display::Grid
                | mango_css::values::Display::InlineGrid
                | mango_css::values::Display::GridLanes
                | mango_css::values::Display::InlineGridLanes
        )
    });
    let mut items: SmallVec<[PaintItem; 8]> = SmallVec::new();
    let mut orig_idx_counter = box_node.children.len();

    if is_stacking_context {
        for (idx, child) in box_node.children.iter().enumerate() {
            let is_item = is_flex_or_grid && !child.is_out_of_flow();
            let is_sc = creates_stacking_context(child, is_item);
            let child_clip = if child.is_out_of_flow() {
                None
            } else {
                active_clip_text.cloned()
            };
            if is_sc {
                items.push(PaintItem {
                    child,
                    is_flex_or_grid_item: is_item,
                    is_sc: true,
                    orig_idx: idx,
                    offset_x,
                    offset_y,
                    clip_text: child_clip,
                });
            } else {
                items.push(PaintItem {
                    child,
                    is_flex_or_grid_item: is_item,
                    is_sc: false,
                    orig_idx: idx,
                    offset_x,
                    offset_y,
                    clip_text: child_clip.clone(),
                });
                let mut child_off_x = offset_x;
                let mut child_off_y = offset_y;
                if box_node.is_scroll_container() {
                    child_off_x -= box_node.scroll_offset_x;
                    child_off_y -= box_node.scroll_offset_y;
                }
                collect_hoisted_stacking_contexts(
                    child,
                    child_off_x,
                    child_off_y,
                    opacity,
                    skip_html_bg,
                    skip_body_bg,
                    child_clip.as_ref(),
                    &mut items,
                    &mut orig_idx_counter,
                );
            }
        }
    } else {
        for (idx, child) in box_node.children.iter().enumerate() {
            let is_item = is_flex_or_grid && !child.is_out_of_flow();
            let is_sc = creates_stacking_context(child, is_item);
            if is_sc {
                continue;
            }
            let child_clip = if child.is_out_of_flow() {
                None
            } else {
                active_clip_text.cloned()
            };
            items.push(PaintItem {
                child,
                is_flex_or_grid_item: is_item,
                is_sc: false,
                orig_idx: idx,
                offset_x,
                offset_y,
                clip_text: child_clip,
            });
        }
    }

    let needs_sort = items.iter().any(|item| {
        item.is_sc
            || item.child.is_out_of_flow()
            || item.child.style.as_ref().is_some_and(|s| {
                s.position != mango_css::values::Position::Static
                    || s.order() != 0
                    || s.z_index.is_some()
            })
    });

    if needs_sort {
        items.sort_by(|a, b| {
            let layer_a = paint_layer_of(a.child, a.is_flex_or_grid_item);
            let layer_b = paint_layer_of(b.child, b.is_flex_or_grid_item);
            if layer_a != layer_b {
                return layer_a.cmp(&layer_b);
            }
            if a.is_flex_or_grid_item && b.is_flex_or_grid_item {
                let order_a = a.child.style.as_ref().map(|s| s.order()).unwrap_or(0);
                let order_b = b.child.style.as_ref().map(|s| s.order()).unwrap_or(0);
                if order_a != order_b {
                    return order_a.cmp(&order_b);
                }
            }
            a.orig_idx.cmp(&b.orig_idx)
        });
    }

    // Root element (<html>) and <body> overflow belongs to the viewport (CSS 2.1 §11.1.1).
    // They must never clip their children in the document display list.
    let is_root_or_body = box_node
        .tag_name
        .as_deref()
        .is_some_and(|t| t.eq_ignore_ascii_case("html") || t.eq_ignore_ascii_case("body"));

    let clips_x = if let Some(s) = style {
        matches!(
            s.overflow_x,
            mango_css::values::Overflow::Hidden
                | mango_css::values::Overflow::Scroll
                | mango_css::values::Overflow::Auto
                | mango_css::values::Overflow::Clip
        )
    } else {
        false
    } || matches!(box_node.box_type, BoxType::IFrame { .. });

    let clips_y = if let Some(s) = style {
        matches!(
            s.overflow_y,
            mango_css::values::Overflow::Hidden
                | mango_css::values::Overflow::Scroll
                | mango_css::values::Overflow::Auto
                | mango_css::values::Overflow::Clip
        )
    } else {
        false
    } || matches!(box_node.box_type, BoxType::IFrame { .. });

    let contains_paint = if let Some(s) = style {
        matches!(
            s.contain(),
            mango_css::values::Contain::Paint | mango_css::values::Contain::Strict
        )
    } else {
        false
    };
    let clips_children = !is_root_or_body && (clips_x || clips_y || contains_paint);

    let clip_rect = if clips_children && pad_box.width() > 0.0 {
        let r = if (clips_x && clips_y) || contains_paint {
            pad_box
        } else if clips_y {
            // Only clips vertically; horizontal extent is unconstrained
            Rect::new(-100_000.0, pad_box.y(), 200_000.0, pad_box.height())
        } else {
            // Only clips horizontally; vertical extent is unconstrained
            Rect::new(pad_box.x(), -100_000.0, pad_box.width(), 200_000.0)
        };
        let radii = style.and_then(|s| {
            if s.has_border_radius() {
                Some(s.border_radius_with_size(r.width(), r.height()))
            } else {
                None
            }
        });
        if let Some(radii) = radii {
            list.push(DisplayCommand::PushClipRoundedRect { rect: r, radii });
        } else {
            list.push(DisplayCommand::PushClip { rect: r });
        }
        Some(r)
    } else {
        None
    };

    // Skip painting children if content-visibility: hidden
    let is_content_hidden = crate::containment::is_skipping_contents(box_node);
    if is_content_hidden {
        if clips_children && pad_box.width() > 0.0 {
            list.push(DisplayCommand::PopClip);
        }
        return;
    }

    // Render CSS multi-column rules if defined
    if let Some(s) = style
        && s.column_rule_style() != mango_css::values::BorderStyle::None
        && s.column_rule_color().a > 0
    {
        let cols = s.column_count().unwrap_or(0);
        if cols > 1 && pad_box.width() > 0.0 && pad_box.height() > 0.0 {
            let col_gap = s.column_gap().to_px(s.font_size, 16.0, pad_box.width());
            let col_w = ((pad_box.width() - (cols - 1) as f32 * col_gap) / cols as f32).max(1.0);
            let rule_w = s
                .column_rule_width()
                .to_px(s.font_size, 16.0, pad_box.width())
                .max(1.0);
            for c in 1..cols {
                let rule_center_x = pad_box.x() + c as f32 * col_w + (c as f32 - 0.5) * col_gap;
                let rule_x = rule_center_x - rule_w * 0.5;
                list.push(DisplayCommand::FillRect {
                    rect: Rect::new(
                        rule_x + offset_x,
                        pad_box.y() + offset_y,
                        rule_w,
                        pad_box.height(),
                    ),
                    color: s.column_rule_color(),
                });
            }
        }
    }

    let traps_fixed = style.is_some_and(|s| {
        !s.transform().is_identity()
            || !s.filter().is_empty()
            || !s.backdrop_filter().is_empty()
            || matches!(
                s.contain(),
                mango_css::values::Contain::Paint | mango_css::values::Contain::Strict
            )
            || s.will_change()
    });

    let traps_absolute = traps_fixed
        || is_root_or_body
        || style.is_some_and(|s| {
            s.position != mango_css::values::Position::Static
                || matches!(
                    s.contain(),
                    mango_css::values::Contain::Layout | mango_css::values::Contain::Content
                )
        });

    let has_sticky = box_node.children.iter().any(|child| {
        child
            .style
            .as_ref()
            .is_some_and(|s| s.position == mango_css::values::Position::Sticky)
    });

    let mut inline_shifts: Option<std::collections::HashMap<mango_html::dom::NodeId, (f32, f32)>> =
        None;

    if has_sticky {
        let base_child_offset_x = if box_node.is_scroll_container() {
            offset_x - box_node.scroll_offset_x
        } else {
            offset_x
        };
        let base_child_offset_y = if box_node.is_scroll_container() {
            offset_y - box_node.scroll_offset_y
        } else {
            offset_y
        };

        let mut map = std::collections::HashMap::new();
        for child in &box_node.children {
            if let Some(cs) = &child.style {
                if cs.position == mango_css::values::Position::Sticky {
                    if let Some(nid) = child.node_id {
                        map.entry(nid).or_insert_with(|| {
                            let (dx, dy) = sticky_shift(
                                box_node,
                                child,
                                cs,
                                pad_box,
                                active_viewport,
                                active_table,
                                base_child_offset_x,
                                base_child_offset_y,
                                scroll_x,
                                scroll_y,
                                escaped_scroll_x,
                                escaped_scroll_y,
                                sticky_cb,
                            );
                            (dx - escaped_scroll_x, dy - escaped_scroll_y)
                        });
                    }
                }
            }
        }
        inline_shifts = Some(map);
    }

    let should_escape = clips_children || box_node.is_scroll_container();
    let mut normal_children = SmallVec::<[PaintItem; 8]>::new();
    let mut escaped_children = SmallVec::<[PaintItem; 2]>::new();
    if should_escape {
        for item in items {
            let child = item.child;
            let child_pos = child.style.as_ref().map(|s| s.position);
            let is_fixed_escaped = should_escape
                && child_pos == Some(mango_css::values::Position::Fixed)
                && !traps_fixed;
            let is_absolute_escaped = should_escape
                && child_pos == Some(mango_css::values::Position::Absolute)
                && !traps_absolute
                && child.containing_inline_id.is_none();
            let is_top_layer = (child.tag_name.as_deref() == Some("dialog")
                && child.get_attribute("open").is_some())
                || child.get_attribute("data-mango-popover-open") == Some("true")
                || child.get_attribute(":popover-open") == Some("true")
                || (child.tag_name.as_deref() == Some("select")
                    && (child.get_attribute("open").is_some()
                        || child.get_attribute("data-mango-open") == Some("true")
                        || child.get_attribute(":open") == Some("true")));
            if is_top_layer || is_fixed_escaped || is_absolute_escaped {
                escaped_children.push(item);
            } else {
                normal_children.push(item);
            }
        }
    } else {
        normal_children = items;
    }

    let mut cached_max_scroll: Option<(f32, f32)> = None;
    for item in normal_children {
        let child = item.child;
        let mut child_offset_x = item.offset_x;
        let mut child_offset_y = item.offset_y;

        if box_node.is_scroll_container()
            && (box_node.scroll_offset_x != 0.0 || box_node.scroll_offset_y != 0.0)
            && (item.offset_x - offset_x).abs() < 1e-4
            && (item.offset_y - offset_y).abs() < 1e-4
        {
            let (max_x, max_y) = *cached_max_scroll.get_or_insert_with(|| box_node.max_scroll());
            let is_rtl_x = box_node.style.as_ref().is_some_and(|s| {
                s.writing_mode == mango_css::values::WritingMode::VerticalRl
                    || s.direction == mango_css::values::Direction::Rtl
            });
            let eff_sx = if is_rtl_x {
                box_node.scroll_offset_x.clamp(-max_x, 0.0)
            } else {
                box_node.scroll_offset_x.clamp(0.0, max_x)
            };
            let is_rtl_y = box_node.style.as_ref().is_some_and(|s| {
                (s.writing_mode == mango_css::values::WritingMode::VerticalRl
                    || s.writing_mode == mango_css::values::WritingMode::VerticalLr)
                    && s.direction == mango_css::values::Direction::Rtl
            });
            let eff_sy = if is_rtl_y {
                box_node.scroll_offset_y.clamp(-max_y, 0.0)
            } else {
                box_node.scroll_offset_y.clamp(0.0, max_y)
            };
            child_offset_x -= eff_sx;
            child_offset_y -= eff_sy;
        }

        let child_escaped_sx = escaped_scroll_x;
        let child_escaped_sy = escaped_scroll_y;

        if let Some(cs) = &child.style {
            if cs.position == mango_css::values::Position::Fixed && !traps_fixed {
                child_offset_x += scroll_x;
                child_offset_y += scroll_y;
            } else if cs.position == mango_css::values::Position::Sticky {
                let (dx, dy) = if let Some(nid) = child.node_id
                    && let Some(shifts) = &inline_shifts
                    && let Some(&(idx, idy)) = shifts.get(&nid)
                {
                    (idx + child_escaped_sx, idy + child_escaped_sy)
                } else {
                    sticky_shift(
                        box_node,
                        child,
                        cs,
                        pad_box,
                        active_viewport,
                        active_table,
                        child_offset_x,
                        child_offset_y,
                        scroll_x,
                        scroll_y,
                        child_escaped_sx,
                        child_escaped_sy,
                        sticky_cb,
                    )
                };
                child_offset_x += dx - child_escaped_sx;
                child_offset_y += dy - child_escaped_sy;
            }
        }

        if let Some(inline_id) = child.containing_inline_id {
            if let Some(shifts) = &inline_shifts
                && let Some(&(idx, idy)) = shifts.get(&inline_id)
            {
                let is_sticky_y = child.style.as_ref().is_some_and(|s| {
                    s.position == mango_css::values::Position::Sticky
                        && (s.top != mango_css::values::Length::Auto
                            || s.bottom != mango_css::values::Length::Auto)
                });
                let is_sticky_x = child.style.as_ref().is_some_and(|s| {
                    s.position == mango_css::values::Position::Sticky
                        && (s.left != mango_css::values::Length::Auto
                            || s.right != mango_css::values::Length::Auto)
                });
                if !is_sticky_x {
                    child_offset_x += idx;
                }
                if !is_sticky_y {
                    child_offset_y += idy;
                }
            }
        }

        render_layout_box(
            child,
            list,
            opacity,
            child_offset_x,
            child_offset_y,
            scroll_x,
            scroll_y,
            active_viewport,
            active_table,
            child_escaped_sx,
            child_escaped_sy,
            sticky_cb,
            skip_html_bg,
            skip_body_bg,
            item.is_sc,
            item.clip_text.as_ref(),
        );
    }

    if clip_rect.is_some() {
        list.push(DisplayCommand::PopClip);
    }

    // Paint container scrollbars if overflow is scroll or auto with overflowing content
    if !is_root_or_body && box_node.is_scroll_container() {
        paint_container_scrollbars(box_node, style, pad_box, opacity, list);
    }

    for item in escaped_children {
        let child = item.child;
        let mut child_offset_x = item.offset_x;
        let mut child_offset_y = item.offset_y;

        let child_pos = child.style.as_ref().map(|s| s.position);
        let is_fixed_escaped =
            child_pos == Some(mango_css::values::Position::Fixed) && !traps_fixed;

        if is_fixed_escaped {
            child_offset_x += scroll_x;
            child_offset_y += scroll_y;
        }

        if let Some(inline_id) = child.containing_inline_id {
            if let Some(shifts) = &inline_shifts
                && let Some(&(idx, idy)) = shifts.get(&inline_id)
            {
                let is_sticky_y = child.style.as_ref().is_some_and(|s| {
                    s.position == mango_css::values::Position::Sticky
                        && (s.top != mango_css::values::Length::Auto
                            || s.bottom != mango_css::values::Length::Auto)
                });
                let is_sticky_x = child.style.as_ref().is_some_and(|s| {
                    s.position == mango_css::values::Position::Sticky
                        && (s.left != mango_css::values::Length::Auto
                            || s.right != mango_css::values::Length::Auto)
                });
                if !is_sticky_x {
                    child_offset_x += idx;
                }
                if !is_sticky_y {
                    child_offset_y += idy;
                }
            }
        }

        let child_escaped_sx = escaped_scroll_x;
        let child_escaped_sy = escaped_scroll_y;
        render_layout_box(
            child,
            list,
            opacity,
            child_offset_x,
            child_offset_y,
            scroll_x,
            scroll_y,
            scroll_viewport,
            active_table,
            child_escaped_sx,
            child_escaped_sy,
            sticky_cb,
            skip_html_bg,
            skip_body_bg,
            item.is_sc,
            item.clip_text.as_ref(),
        );
    }
}

pub use super::box_rects::collect_box_rects_with_scroll;
