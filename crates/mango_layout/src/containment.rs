//! CSS Containment Level 2/3 & CSS Sizing Level 4 (`contain-intrinsic-*`, `content-visibility`).
//!
//! Tracks per-node `last remembered size` (for `contain-intrinsic-*: auto <length>`)
//! and `content-visibility: auto` relevance state across rendering frames.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use mango_css::computed::ComputedStyle;
use mango_css::values::ContentVisibility;
use mango_html::dom::NodeId;

use crate::box_tree::LayoutBox;

thread_local! {
    /// Per-node last remembered content-box size in **logical** coordinates
    /// `[inline_size, block_size]` indexed by `NodeId::raw()`.
    static LAST_REMEMBERED_SIZES: RefCell<HashMap<u32, [Option<f32>; 2]>> =
        RefCell::new(HashMap::new());
    /// DOM nodes with `content-visibility: auto` that were off-screen on the last frame
    /// and therefore skip their contents on subsequent layouts.
    static OFFSCREEN_AUTO_NODES: RefCell<HashSet<u32>> =
        RefCell::new(HashSet::new());
    /// Last rendered border boxes & viewport `(vp_w, vp_h, sx, sy)` so newly set
    /// `content-visibility: auto` on an already off-screen element immediately knows it is off-screen.
    static LAST_KNOWN_FRAMES: RefCell<(HashMap<u32, [f32; 4]>, [f32; 4])> =
        RefCell::new((HashMap::new(), [800.0, 600.0, 0.0, 0.0]));
}

/// Clears all containment state across full document navigations.
pub fn clear_containment_state() {
    LAST_REMEMBERED_SIZES.with(|map| map.borrow_mut().clear());
    OFFSCREEN_AUTO_NODES.with(|set| set.borrow_mut().clear());
    LAST_KNOWN_FRAMES.with(|st| {
        let mut guard = st.borrow_mut();
        guard.0.clear();
        guard.1 = [800.0, 600.0, 0.0, 0.0];
    });
}

/// Returns true if an element is a `<select>` control.
///
/// Per HTML rendering + CSS Sizing 4, `<select>` (both single drop-down and `multiple` list box)
/// preserves its UA intrinsic size when `contain: size` is active with `contain-intrinsic-*: none`,
/// while explicit `contain-intrinsic-*` lengths override it.
pub fn is_single_select(box_node: &LayoutBox) -> bool {
    box_node
        .tag_name
        .as_deref()
        .is_some_and(|t| t.eq_ignore_ascii_case("select"))
}

/// Returns true if `style` + optional `node_id` currently skips its contents
/// (`content-visibility: hidden` or offscreen `content-visibility: auto`).
pub fn is_skipping_contents_style(style: &ComputedStyle, node_id: Option<NodeId>) -> bool {
    match style.content_visibility() {
        ContentVisibility::Hidden => true,
        ContentVisibility::Auto => node_id
            .map(|id| {
                let raw = id.raw();
                OFFSCREEN_AUTO_NODES.with(|set| set.borrow().contains(&raw))
                    || LAST_KNOWN_FRAMES.with(|st| {
                        let guard = st.borrow();
                        if let Some(&[x, y, w, h]) = guard.0.get(&raw) {
                            let [vp_w, vp_h, sx, sy] = guard.1;
                            let intersects_h = (x + w) >= sx && x <= sx + vp_w;
                            let intersects_v = (y + h) >= sy && y <= sy + vp_h;
                            !(intersects_h && intersects_v)
                        } else {
                            false
                        }
                    })
            })
            .unwrap_or(false),
        ContentVisibility::Visible => false,
    }
}

/// Returns true if `box_node` currently skips laying out / painting its subtree.
#[inline]
pub fn is_skipping_contents(box_node: &LayoutBox) -> bool {
    let Some(style) = box_node.style.as_deref() else {
        return false;
    };
    is_skipping_contents_style(style, box_node.node_id)
}

/// Returns true if horizontal width is size-contained (`contain: size`, horizontal `inline-size`, or skipping contents).
#[inline]
pub fn is_width_contained_style(style: &ComputedStyle, node_id: Option<NodeId>) -> bool {
    if is_skipping_contents_style(style, node_id) || style.contain().contains_size() {
        return true;
    }
    style.contain().contains_inline_size() && !style.writing_mode.is_vertical()
}

/// Returns true if vertical height is size-contained (`contain: size`, vertical `inline-size`, or skipping contents).
#[inline]
pub fn is_height_contained_style(style: &ComputedStyle, node_id: Option<NodeId>) -> bool {
    if is_skipping_contents_style(style, node_id) || style.contain().contains_size() {
        return true;
    }
    style.contain().contains_inline_size() && style.writing_mode.is_vertical()
}

#[inline]
pub fn is_width_contained(box_node: &LayoutBox) -> bool {
    box_node
        .style
        .as_deref()
        .is_some_and(|s| is_width_contained_style(s, box_node.node_id))
}

#[inline]
pub fn is_height_contained(box_node: &LayoutBox) -> bool {
    box_node
        .style
        .as_deref()
        .is_some_and(|s| is_height_contained_style(s, box_node.node_id))
}

fn forget_axis(node_id: Option<NodeId>, axis: usize) {
    let Some(id) = node_id else {
        return;
    };
    LAST_REMEMBERED_SIZES.with(|map| {
        let mut m = map.borrow_mut();
        if let Some(entry) = m.get_mut(&id.raw()) {
            entry[axis] = None;
            if entry[0].is_none() && entry[1].is_none() {
                m.remove(&id.raw());
            }
        }
    });
}

fn get_remembered_axis(node_id: Option<NodeId>, axis: usize) -> Option<f32> {
    let id = node_id?;
    LAST_REMEMBERED_SIZES.with(|map| map.borrow().get(&id.raw()).and_then(|e| e[axis]))
}

fn contained_multicol_inline_size(style: &ComputedStyle, cb_w: f32, cb_h: f32) -> Option<f32> {
    let count_opt = style.column_count();
    let width_opt = style.column_width();
    if count_opt.is_none() && width_opt.is_none() {
        return None;
    }
    let count = count_opt.unwrap_or(1).max(1) as f32;
    let (_, vp_h) = mango_css::get_current_viewport();
    let _ = cb_h;
    let col_w = width_opt
        .map(|l| {
            l.to_px_with_viewport(style.font_size, style.root_font_size, cb_w, vp_h)
                .max(0.0)
        })
        .unwrap_or(0.0);
    let gap = style
        .column_gap()
        .to_px_with_viewport(style.font_size, style.root_font_size, cb_w, vp_h)
        .max(0.0);
    Some((count * col_w + (count - 1.0) * gap).max(0.0))
}

#[inline]
fn logical_axis(style: &ComputedStyle, physical_horizontal: bool) -> usize {
    if style.writing_mode.is_vertical() {
        usize::from(physical_horizontal)
    } else {
        usize::from(!physical_horizontal)
    }
}

/// Synchronizes synchronous forgetting of last remembered sizes when an element
/// generates a non-inline principal box without `contain-intrinsic-*: auto`.
pub fn sync_auto_remembered_state(box_node: &LayoutBox) {
    if box_node.tag_name.is_none() {
        return;
    }
    let Some(style) = box_node.style.as_deref() else {
        return;
    };
    if style.display == mango_css::values::Display::Inline {
        return;
    }
    let uses_auto_cv = style.content_visibility() == ContentVisibility::Auto;
    let uses_w_auto = style.contain_intrinsic_width_auto() || uses_auto_cv;
    let uses_h_auto = style.contain_intrinsic_height_auto() || uses_auto_cv;
    if !uses_w_auto {
        forget_axis(box_node.node_id, logical_axis(style, true));
    }
    if !uses_h_auto {
        forget_axis(box_node.node_id, logical_axis(style, false));
    }
}

/// Resolves contained intrinsic width behavior for a box.
///
/// - Returns `None` if the box is NOT size-contained horizontally.
/// - Returns `Some(Some(px))` if an explicit `contain-intrinsic-width`, last remembered width
///   (when skipping contents with `auto`), or multicol intrinsic width provides the inner size.
/// - Returns `Some(None)` if size-contained with no override (`none`), meaning fallback is `0.0`
///   (or UA default for single-select `<select>`).
pub fn resolve_contained_intrinsic_width(
    box_node: &LayoutBox,
    cb_w: f32,
    cb_h: f32,
) -> Option<Option<f32>> {
    if box_node.box_type.is_anonymous() {
        return None;
    }
    let style = box_node.style.as_deref()?;
    let axis = logical_axis(style, true);
    let is_inline_non_atomic = style.display == mango_css::values::Display::Inline;
    let uses_w_auto = style.contain_intrinsic_width_auto()
        || style.content_visibility() == ContentVisibility::Auto;
    if !is_width_contained_style(style, box_node.node_id) {
        if !uses_w_auto && !is_inline_non_atomic {
            forget_axis(box_node.node_id, axis);
        }
        return None;
    }

    if uses_w_auto {
        if is_skipping_contents_style(style, box_node.node_id)
            && let Some(remembered) = get_remembered_axis(box_node.node_id, axis)
        {
            return Some(Some(remembered));
        }
    } else if !is_inline_non_atomic {
        forget_axis(box_node.node_id, axis);
    }

    if let Some(len) = style.contain_intrinsic_width() {
        let (_, vp_h) = mango_css::get_current_viewport();
        let px = len
            .to_px_with_viewport(style.font_size, style.root_font_size, cb_w, vp_h)
            .max(0.0);
        return Some(Some(px));
    }

    if !style.writing_mode.is_vertical()
        && let Some(multicol_w) = contained_multicol_inline_size(style, cb_w, cb_h)
    {
        return Some(Some(multicol_w));
    }

    Some(None)
}

/// Resolves contained intrinsic height behavior for a box.
///
/// - Returns `None` if the box is NOT size-contained vertically.
/// - Returns `Some(Some(px))` if an explicit `contain-intrinsic-height`, last remembered height
///   (when skipping contents with `auto`), or vertical multicol intrinsic height provides the inner size.
/// - Returns `Some(None)` if size-contained with no override (`none`), meaning fallback is `0.0`
///   (or UA default for single-select `<select>`).
pub fn resolve_contained_intrinsic_height(
    box_node: &LayoutBox,
    cb_w: f32,
    cb_h: f32,
) -> Option<Option<f32>> {
    if box_node.box_type.is_anonymous() {
        return None;
    }
    let style = box_node.style.as_deref()?;
    let axis = logical_axis(style, false);
    let is_inline_non_atomic = style.display == mango_css::values::Display::Inline;
    let uses_h_auto = style.contain_intrinsic_height_auto()
        || style.content_visibility() == ContentVisibility::Auto;
    if !is_height_contained_style(style, box_node.node_id) {
        if !uses_h_auto && !is_inline_non_atomic {
            forget_axis(box_node.node_id, axis);
        }
        return None;
    }

    if uses_h_auto {
        if is_skipping_contents_style(style, box_node.node_id)
            && let Some(remembered) = get_remembered_axis(box_node.node_id, axis)
        {
            return Some(Some(remembered));
        }
    } else if !is_inline_non_atomic {
        forget_axis(box_node.node_id, axis);
    }

    if let Some(len) = style.contain_intrinsic_height() {
        let (_, vp_h) = mango_css::get_current_viewport();
        let px = len
            .to_px_with_viewport(style.font_size, style.root_font_size, cb_h, vp_h)
            .max(0.0);
        return Some(Some(px));
    }

    if style.writing_mode.is_vertical()
        && let Some(multicol_h) = contained_multicol_inline_size(style, cb_h, cb_w)
    {
        return Some(Some(multicol_h));
    }

    Some(None)
}

/// Updates `last remembered size` and `content-visibility: auto` off-screen skipping state
/// for the "update the rendering" step (after layout + rAF, before ResizeObserver delivery).
///
/// Prunes remembered sizes only for elements that are disconnected from the document
/// (or that lost `auto` while generating a non-inline principal box). Returns true if the
/// set of skipping `auto` elements changed and another layout pass is needed.
pub fn update_containment_frame_state(
    root: &LayoutBox,
    viewport_w: f32,
    viewport_h: f32,
    scroll_x: f32,
    scroll_y: f32,
    is_connected: impl Fn(u32) -> bool,
) -> bool {
    let mut new_offscreen = HashSet::new();
    let mut visited_nodes = HashSet::new();
    let mut known_boxes = HashMap::new();
    let mut updates: Vec<(u32, Option<f32>, Option<f32>)> = Vec::new();

    collect_frame_state(
        root,
        viewport_w,
        viewport_h,
        scroll_x,
        scroll_y,
        &mut visited_nodes,
        &mut new_offscreen,
        &mut known_boxes,
        &mut updates,
    );

    LAST_KNOWN_FRAMES.with(|st| {
        let mut guard = st.borrow_mut();
        guard.0 = known_boxes;
        guard.1 = [viewport_w, viewport_h, scroll_x, scroll_y];
    });

    LAST_REMEMBERED_SIZES.with(|map| {
        let mut m = map.borrow_mut();
        m.retain(|id, _| is_connected(*id));
        for (id, inline_opt, block_opt) in updates {
            let entry = m.entry(id).or_insert([None, None]);
            if inline_opt.is_none() && block_opt.is_none() {
                m.remove(&id);
                continue;
            }
            if let Some(i_sz) = inline_opt {
                entry[0] = Some(i_sz);
            } else {
                entry[0] = None;
            }
            if let Some(b_sz) = block_opt {
                entry[1] = Some(b_sz);
            } else {
                entry[1] = None;
            }
        }
    });

    OFFSCREEN_AUTO_NODES.with(|set| {
        let mut s = set.borrow_mut();
        let changed = *s != new_offscreen;
        *s = new_offscreen;
        changed
    })
}

fn collect_frame_state(
    node: &LayoutBox,
    viewport_w: f32,
    viewport_h: f32,
    scroll_x: f32,
    scroll_y: f32,
    visited_nodes: &mut HashSet<u32>,
    new_offscreen: &mut HashSet<u32>,
    known_boxes: &mut HashMap<u32, [f32; 4]>,
    updates: &mut Vec<(u32, Option<f32>, Option<f32>)>,
) {
    if node.tag_name.is_some()
        && let (Some(node_id), Some(style)) = (node.node_id, node.style.as_deref())
    {
        let raw_id = node_id.raw();
        if style.display != mango_css::values::Display::Inline && visited_nodes.insert(raw_id) {
            let border = node.dimensions.border_box();
            known_boxes.insert(
                raw_id,
                [border.x(), border.y(), border.width(), border.height()],
            );
            let is_auto_cv = style.content_visibility() == ContentVisibility::Auto;
            if is_auto_cv {
                let intersects_h =
                    border.right() >= scroll_x && border.x() <= scroll_x + viewport_w;
                let intersects_v =
                    border.bottom() >= scroll_y && border.y() <= scroll_y + viewport_h;
                if !(intersects_h && intersects_v) {
                    new_offscreen.insert(raw_id);
                }
            }

            let skipping = style.content_visibility() == ContentVisibility::Hidden
                || (is_auto_cv && new_offscreen.contains(&raw_id));
            let w_auto = style.contain_intrinsic_width_auto() || is_auto_cv;
            let h_auto = style.contain_intrinsic_height_auto() || is_auto_cv;
            let is_vertical = style.writing_mode.is_vertical();
            let (inline_auto, block_auto) = if is_vertical {
                (h_auto, w_auto)
            } else {
                (w_auto, h_auto)
            };
            let w_px = node.dimensions.content.width().max(0.0);
            let h_px = node.dimensions.content.height().max(0.0);
            let (inline_px, block_px) = if is_vertical {
                (h_px, w_px)
            } else {
                (w_px, h_px)
            };

            if inline_auto || block_auto {
                if !skipping {
                    updates.push((
                        raw_id,
                        inline_auto.then_some(inline_px),
                        block_auto.then_some(block_px),
                    ));
                }
            } else {
                updates.push((raw_id, None, None));
            }
        }
    }

    for child in &node.children {
        collect_frame_state(
            child,
            viewport_w,
            viewport_h,
            scroll_x,
            scroll_y,
            visited_nodes,
            new_offscreen,
            known_boxes,
            updates,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mango_html::parse_html;

    #[test]
    fn logical_and_auto_containment_layout() {
        clear_containment_state();
        let html = r#"<!doctype html><style>
.test { contain: size; display: inline-block; }
.test::before { content: ''; display: block; width: 40px; height: 20px; }
.cis-none { contain-intrinsic-inline-size: none; contain-intrinsic-block-size: none; }
.cis-block { contain-intrinsic-inline-size: none; contain-intrinsic-block-size: 50px; }
.vertical { writing-mode: vertical-lr; }
.auto-cv { width: max-content; height: max-content; content-visibility: hidden; contain-intrinsic-size: auto 1px auto 2px; }
.auto-none { width: max-content; height: max-content; }
.cis-auto-none { contain-intrinsic-size: auto none; }
.skip-cv { content-visibility: hidden; }
</style>
<div id="a" class="test cis-none"></div>
<div id="b" class="test cis-block vertical"></div>
<video id="v" class="test cis-block vertical"></video>
<div id="c" class="auto-cv"><div style="width:100px;height:50px"></div></div>
<div id="d" class="auto-none cis-auto-none skip-cv"><div style="width:100px;height:50px"></div></div>"#;
        let doc = parse_html(html);
        let styles = crate::extract_style_elements(&doc);
        let sheet_refs: Vec<_> = styles.iter().collect();
        let env = mango_css::MediaEnvironment::default();
        let (root, _) = crate::layout_document_with_env(&doc, &sheet_refs, &env, 0.0, 0.0);
        fn find_size(b: &LayoutBox, id_target: &str) -> Option<(f32, f32)> {
            if b.get_attribute("id") == Some(id_target) {
                return Some((b.dimensions.content.width(), b.dimensions.content.height()));
            }
            b.children.iter().find_map(|ch| find_size(ch, id_target))
        }
        assert_eq!(find_size(&root, "a"), Some((0.0, 0.0)));
        assert_eq!(find_size(&root, "b"), Some((50.0, 0.0)));
        assert_eq!(find_size(&root, "v"), Some((50.0, 0.0)));
        assert_eq!(find_size(&root, "c"), Some((1.0, 2.0)));
        assert_eq!(find_size(&root, "d"), Some((0.0, 0.0)));
    }
}
