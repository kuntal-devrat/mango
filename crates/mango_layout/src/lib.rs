//! # mango_layout
//!
//! Layout engine for the Mango browser.
//!
//! Converts a styled DOM tree into positioned boxes adhering to the CSS 2.1
//! visual formatting model:
//! - **Dimensions & Box Model**: content box, padding box, border box, margin box.
//! - **Style Tree**: Computed styles attached to DOM nodes with `display: none` pruning.
//! - **Box Tree**: Structural box generation with anonymous block box grouping.
//! - **Block Formatting Context**: Width resolution, `margin: auto` centering, vertical margin collapsing, auto height.
//! - **Inline Formatting Context**: Word-wrapped line boxes with font-scaled text measurement and `text-align`.
//! - **Float Layout**: Float positioning and clearance context.
//! - **Display List**: Flattens positioned layout boxes into render commands.

#![allow(
    clippy::field_reassign_with_default,
    clippy::needless_range_loop,
    clippy::too_many_arguments,
    clippy::large_enum_variant,
    clippy::if_same_then_else,
    clippy::manual_memcpy,
    clippy::type_complexity,
    clippy::collapsible_if
)]

pub mod a11y;
pub mod bidi;
pub mod block_flow;
pub mod box_model;
pub mod box_tree;
pub mod containment;
pub mod dimensions;
pub mod display_list;
pub mod flex_flow;
pub mod float;
pub mod grid_flow;
pub mod inline_flow;
pub mod scratchpad;
pub mod shaping;
pub mod snapshot;
pub mod style_tree;
pub mod table_flow;
pub mod taffy_adapter;

use std::sync::Arc;

/// Snapshot of thread-local CSS and layout context propagated into Rayon workers.
#[derive(Clone)]
pub(crate) struct ParallelLayoutContext {
    viewport: (f32, f32),
    container_size: f32,
    doc_base_dir: Option<std::path::PathBuf>,
    doc_url: Option<String>,
    subframes: Vec<(String, String)>,
    subframe_policies: Vec<(String, Option<String>)>,
}

impl ParallelLayoutContext {
    /// Captures the active thread-local layout context on the parent thread.
    pub(crate) fn capture(capture_subframes: bool) -> Self {
        Self {
            viewport: mango_css::get_current_viewport(),
            container_size: mango_css::get_context_container_size(),
            doc_base_dir: crate::style_tree::current_document_base_dir(),
            doc_url: crate::box_tree::iframe_sizing::current_document_url(),
            subframes: if capture_subframes {
                crate::box_tree::media::snapshot_subframe_cache()
            } else {
                Vec::new()
            },
            subframe_policies: if capture_subframes {
                crate::box_tree::iframe_sizing::snapshot_subframe_policies()
            } else {
                Vec::new()
            },
        }
    }

    /// Runs `f` with this context installed on the current Rayon thread, returning any anchors registered.
    pub(crate) fn run<R>(&self, f: impl FnOnce() -> R) -> (R, Vec<(String, mango_core::Rect)>) {
        let saved_vp = mango_css::get_current_viewport();
        let saved_cs = mango_css::get_context_container_size();
        let saved_dir = crate::style_tree::current_document_base_dir();
        let saved_url = crate::box_tree::iframe_sizing::current_document_url();
        let saved_anchors = crate::block_flow::anchor::take_thread_anchors();

        mango_css::set_current_viewport(self.viewport.0, self.viewport.1);
        mango_css::set_context_container_size(self.container_size);
        crate::style_tree::set_current_document_base_dir(self.doc_base_dir.clone());
        crate::box_tree::iframe_sizing::set_current_document_url(self.doc_url.clone());
        crate::box_tree::media::apply_subframe_cache_snapshot(&self.subframes);
        crate::box_tree::iframe_sizing::apply_subframe_policies_snapshot(&self.subframe_policies);

        let result = f();

        let produced_anchors = crate::block_flow::anchor::take_thread_anchors();
        crate::block_flow::anchor::extend_anchors(saved_anchors);
        crate::box_tree::iframe_sizing::set_current_document_url(saved_url);
        crate::style_tree::set_current_document_base_dir(saved_dir);
        mango_css::set_context_container_size(saved_cs);
        mango_css::set_current_viewport(saved_vp.0, saved_vp.1);

        (result, produced_anchors)
    }
}

pub use a11y::{A11yNode, A11yRole, A11yState, A11yTree, CheckedState, PressedState};
pub use bidi::{BidiRun, bidi_visual_runs};
pub use block_flow::layout_block;
pub use box_model::{
    BoxArea, BoxType, Direction, IFrameSandbox, LogicalEdgeSizes, LogicalRect, MarginStrut,
    OverflowModel, WritingMode, adjust_for_box_sizing, resolve_object_fit_rect,
    resolve_replaced_size,
};
pub use box_tree::{
    CompactAttributes, FormControlHit, LayoutBox, MediaClickAction, MediaControlHit,
    build_box_tree, build_box_tree_with_maps, clear_subframe_cache, get_subframe_html,
    register_subframe_html,
};
pub use dimensions::Dimensions;
pub use display_list::{
    COLOR_SWATCHES, DisplayListCache, build_display_list, build_display_list_with_scroll,
    build_display_list_with_scroll_xy,
};
pub use flex_flow::layout_flex;
pub use float::FloatContext;
pub use grid_flow::{layout_grid, measure_grid_intrinsic_widths};
pub use inline_flow::{layout_inline_children, measure_text_width};
pub use mango_paint::{DiffOp, DisplayListDiff};
pub use scratchpad::with_layout_scratchpad;
pub use shaping::{
    is_arabic_char, is_complex_char, is_devanagari_char, is_thai_char, segment_thai_syllables,
    shape_arabic, shape_complex_script, shape_devanagari, shape_thai,
};
pub use snapshot::LayoutSnapshot;
pub use style_tree::{
    PageStyleIndex, StyleInvalidator, StyledNode, build_style_tree,
    build_style_tree_with_cached_index, build_style_tree_with_env, build_style_tree_with_size,
    collect_image_maps, current_document_base_dir, extract_style_elements, resolve_sheet_imports,
    set_current_document_base_dir,
};
pub use table_flow::layout_table;
pub use taffy_adapter::{compute_taffy_flex, compute_taffy_flex_or_grid, compute_taffy_grid};

use mango_core::{Rect, Size};
use mango_css::parser::Stylesheet;
use mango_html::dom::Document;
use mango_paint::DisplayList;

/// Visits every box in the layout tree that carries a computed style, allowing
/// callers to override styles in place (used by the animation/transition runtime).
pub fn apply_box_style_overrides<F>(root: &mut LayoutBox, f: &mut F)
where
    F: FnMut(Option<mango_html::dom::NodeId>, &mut mango_css::computed::ComputedStyle),
{
    apply_box_style_overrides_filtered(root, &|_| true, f);
}

/// Visits boxes whose `node_id` matches `predicate`, only calling `Arc::make_mut`
/// on matching boxes so unaffected nodes keep shared styles with zero copies.
pub fn apply_box_style_overrides_filtered<P, F>(root: &mut LayoutBox, predicate: &P, f: &mut F)
where
    P: Fn(Option<mango_html::dom::NodeId>) -> bool,
    F: FnMut(Option<mango_html::dom::NodeId>, &mut mango_css::computed::ComputedStyle),
{
    if predicate(root.node_id)
        && let Some(style_arc) = root.style.as_mut()
    {
        let style = std::sync::Arc::make_mut(style_arc);
        f(root.node_id, style);
    }
    for child in &mut root.children {
        apply_box_style_overrides_filtered(child, predicate, f);
    }
}

/// Re-runs layout for an already-built box tree and regenerates its display list.
///
/// This is the fast path used for animation frames and nested-scroll updates: it
/// skips style recomputation and box-tree construction entirely.
pub fn relayout_box_tree(root: &mut LayoutBox, viewport: Size) -> DisplayList {
    relayout_box_tree_with_scroll_xy(root, viewport, 0.0, 0.0)
}

/// Re-runs layout for an already-built box tree and regenerates its display list with
/// custom horizontal and vertical scroll offsets.
pub fn relayout_box_tree_with_scroll_xy(
    root: &mut LayoutBox,
    viewport: Size,
    scroll_x: f32,
    scroll_y: f32,
) -> DisplayList {
    let mut list = DisplayList::with_capacity(64);
    relayout_box_tree_into(root, viewport, scroll_x, scroll_y, &mut list);
    list
}

/// Re-runs layout for an already-built box tree and refills `list` in place.
pub fn relayout_box_tree_into(
    root: &mut LayoutBox,
    viewport: Size,
    scroll_x: f32,
    scroll_y: f32,
    list: &mut DisplayList,
) {
    mango_css::set_current_viewport(viewport.width, viewport.height);
    let containing_block = Dimensions::new(Rect::new(0.0, 0.0, viewport.width, viewport.height));
    let mut float_ctx = FloatContext::new();
    layout_block(root, &containing_block, &mut float_ctx);

    // Explicitly reset children before the traversal so that a re-layout of an
    // already laid-out tree does not accumulate stale offsets.
    display_list::build_display_list_with_scroll_into(root, scroll_x, scroll_y, list);
}

/// Collects `(DOM node id, computed style)` pairs for every styled box in the tree.
pub fn collect_box_styles(
    root: &LayoutBox,
    out: &mut std::collections::HashMap<u32, Arc<mango_css::computed::ComputedStyle>>,
) {
    if let (Some(node_id), Some(style)) = (root.node_id, root.style.as_ref()) {
        out.insert(node_id.raw(), Arc::clone(style));
    }
    for child in &root.children {
        collect_box_styles(child, out);
    }
}

pub use display_list::collect_box_rects_with_scroll;

/// Collects the border-box geometry of every box backed by a DOM node.
///
/// Keyed by raw DOM node id so the JS runtime can answer `getBoundingClientRect()`,
/// `offsetWidth`, and `elementFromPoint()` without depending on this crate.
pub fn collect_box_rects(root: &LayoutBox, out: &mut std::collections::HashMap<u32, [f32; 4]>) {
    if let Some(node_id) = root.node_id {
        let border = root.dimensions.border_box();
        out.entry(node_id.raw()).or_insert([
            border.x(),
            border.y(),
            border.width(),
            border.height(),
        ]);
    }
    for child in &root.children {
        collect_box_rects(child, out);
    }
}

/// Collects the used margins [top, right, bottom, left] of every box backed by a DOM node.
pub fn collect_box_margins(root: &LayoutBox, out: &mut std::collections::HashMap<u32, [f32; 4]>) {
    if let Some(node_id) = root.node_id {
        let m = &root.dimensions.margin;
        out.entry(node_id.raw())
            .or_insert([m.top, m.right, m.bottom, m.left]);
    }
    for child in &root.children {
        collect_box_margins(child, out);
    }
}

/// Collects both border-box geometry and used margins in a single tree traversal.
pub fn collect_box_rects_and_margins(
    root: &LayoutBox,
    rects: &mut std::collections::HashMap<u32, [f32; 4]>,
    margins: &mut std::collections::HashMap<u32, [f32; 4]>,
) {
    if let Some(node_id) = root.node_id {
        let border = root.dimensions.border_box();
        rects.entry(node_id.raw()).or_insert([
            border.x(),
            border.y(),
            border.width(),
            border.height(),
        ]);
        let m = &root.dimensions.margin;
        margins.entry(node_id.raw()).or_insert([
            m.top,
            m.right,
            root.own_margin_bottom.unwrap_or(m.bottom),
            m.left,
        ]);
    }
    for child in &root.children {
        collect_box_rects_and_margins(child, rects, margins);
    }
}

/// Collects border-box geometry, used margins, and resolved grid track lists in one traversal.
pub fn collect_box_metrics(
    root: &LayoutBox,
    rects: &mut std::collections::HashMap<u32, [f32; 4]>,
    margins: &mut std::collections::HashMap<u32, [f32; 4]>,
    grid_tracks: &mut std::collections::HashMap<u32, (String, String)>,
) {
    if let Some(node_id) = root.node_id {
        let border = root.dimensions.border_box();
        rects.entry(node_id.raw()).or_insert([
            border.x(),
            border.y(),
            border.width(),
            border.height(),
        ]);
        let m = &root.dimensions.margin;
        margins.entry(node_id.raw()).or_insert([
            m.top,
            m.right,
            root.own_margin_bottom.unwrap_or(m.bottom),
            m.left,
        ]);
        if let Some(ref tracks) = root.resolved_grid_tracks {
            grid_tracks
                .entry(node_id.raw())
                .or_insert_with(|| tracks.clone());
        }
    }
    for child in &root.children {
        collect_box_metrics(child, rects, margins, grid_tracks);
    }
}

/// Collects `[scroll_width, scroll_height]` extents for every box backed by a DOM node.
pub fn collect_box_scroll_sizes(
    root: &LayoutBox,
    out: &mut std::collections::HashMap<u32, [f32; 2]>,
) {
    if let Some(node_id) = root.node_id {
        let (ew, eh) = root.scrollable_extent();
        out.entry(node_id.raw()).or_insert([ew, eh]);
    }
    for child in &root.children {
        collect_box_scroll_sizes(child, out);
    }
}

/// Fully lays out an HTML DOM [`Document`], applying author stylesheets and inline styles,
/// constrained by the given viewport size, and produces both the final [`LayoutBox`] tree
/// and paint-ready [`DisplayList`].
pub fn layout_document(
    doc: &Document,
    author_styles: &[&Stylesheet],
    viewport: Size,
) -> (LayoutBox, DisplayList) {
    layout_document_with_scroll_xy(doc, author_styles, viewport, 0.0, 0.0)
}

/// Fully lays out an HTML DOM [`Document`] with an explicit [`MediaEnvironment`].
pub fn layout_document_with_env(
    doc: &Document,
    author_styles: &[&Stylesheet],
    env: &mango_css::MediaEnvironment,
    scroll_x: f32,
    scroll_y: f32,
) -> (LayoutBox, DisplayList) {
    mango_css::set_current_viewport(env.viewport_width, env.viewport_height);
    let Some(styled_root) = build_style_tree_with_env(doc, author_styles, env) else {
        return (LayoutBox::new(BoxType::BlockNode, None), DisplayList::new());
    };

    layout_styled_document(doc, styled_root, env, scroll_x, scroll_y)
}

/// Lays out a document using a caller-owned page stylesheet index. The index
/// is not rebuilt during this operation, which is the hot path for relayouts.
pub fn layout_document_with_style_index(
    doc: &Document,
    style_index: &PageStyleIndex,
    viewport: Size,
) -> (LayoutBox, DisplayList) {
    let t_start = std::time::Instant::now();
    mango_css::set_current_viewport(viewport.width, viewport.height);
    let mut env = mango_css::current_media_environment();
    env.viewport_width = viewport.width;
    env.viewport_height = viewport.height;
    let t0 = std::time::Instant::now();
    let Some(styled_root) = build_style_tree_with_cached_index(doc, style_index.index(), &env)
    else {
        return (LayoutBox::new(BoxType::BlockNode, None), DisplayList::new());
    };
    let t_style = t0.elapsed();
    let (root_box, dl) = layout_styled_document(doc, styled_root, &env, 0.0, 0.0);
    // Per-layout timing must stay off the hot path: this runs on every animation
    // frame, resize and JS-driven reflow. A synchronous stderr write here costs a
    // syscall (plus a lock) per frame and dominates short layouts.
    log::debug!(
        "[LAYOUT TIMING] Total: {:?}, StyleTree: {:?}, Box/Block/DL: {:?}",
        t_start.elapsed(),
        t_style,
        t_start.elapsed().saturating_sub(t_style)
    );
    (root_box, dl)
}

pub fn layout_styled_document(
    doc: &Document,
    styled_root: StyledNode,
    env: &mango_css::MediaEnvironment,
    scroll_x: f32,
    scroll_y: f32,
) -> (LayoutBox, DisplayList) {
    layout_styled_document_ref(doc, &styled_root, env, scroll_x, scroll_y)
}

/// Borrowed variant of [`layout_styled_document`].
///
/// The incremental renderer retains its styled tree across frames; taking a
/// reference avoids deep-cloning the whole tree before every layout pass.
pub fn layout_styled_document_ref(
    doc: &Document,
    styled_root: &StyledNode,
    env: &mango_css::MediaEnvironment,
    scroll_x: f32,
    scroll_y: f32,
) -> (LayoutBox, DisplayList) {
    crate::block_flow::anchor::clear_anchors();
    crate::box_tree::set_current_document_url(doc.document_url.clone());
    for (url, html) in &doc.subframe_htmls {
        register_subframe_html(url.clone(), html.clone());
    }
    for (url, policy) in &doc.subframe_policies {
        crate::box_tree::register_subframe_policy(url.clone(), policy.clone());
    }
    let t_box_start = std::time::Instant::now();
    with_layout_scratchpad(|_scratch| {
        let maps = collect_image_maps(doc);
        let mut root_box = build_box_tree_with_maps(styled_root, Some(&maps));
        let t_box = t_box_start.elapsed();
        log::debug!("[LAYOUT_BENCH] build_box_tree took {:?}", t_box);

        let containing_block =
            Dimensions::new(Rect::new(0.0, 0.0, env.viewport_width, env.viewport_height));
        let mut float_ctx = FloatContext::new();

        let t_layout_start = std::time::Instant::now();
        let root_pos = root_box
            .style
            .as_ref()
            .map(|s| s.position)
            .unwrap_or(mango_css::values::Position::Static);
        if matches!(
            root_pos,
            mango_css::values::Position::Absolute | mango_css::values::Position::Fixed
        ) {
            crate::block_flow::positioned::layout_positioned_element(
                &mut root_box,
                &containing_block,
                &mut float_ctx,
            );
        } else {
            layout_block(&mut root_box, &containing_block, &mut float_ctx);
        }
        let t_layout = t_layout_start.elapsed();
        log::debug!("[LAYOUT_BENCH] layout_block took {:?}", t_layout);

        clamp_scroll_offsets(&mut root_box);
        root_box.prune_raw_children();

        let t_dl_start = std::time::Instant::now();
        let display_list = build_display_list_with_scroll_xy(&root_box, scroll_x, scroll_y);
        let t_dl = t_dl_start.elapsed();
        log::debug!(
            "[LAYOUT STYLED BREAKDOWN] BoxTree: {:?}, BlockFlow: {:?}, DisplayList: {:?}",
            t_box,
            t_layout,
            t_dl
        );

        (root_box, display_list)
    })
}

/// Re-lays out an isolated subtree rooted at `boundary_node_id` in-place within an existing `root_box`.
///
/// Under Blink LayoutNG and CSS Containment Level 2, layout boundaries (`contain: layout`,
/// fixed-size containers with `overflow != visible`) guarantee that internal geometry changes
/// do not affect the surrounding document tree. Rebuilding and reflowing only the dirty subtree
/// avoids full-document layout walks and box reconstruction passes.
pub fn relayout_subtree_in_place(
    root_box: &mut LayoutBox,
    boundary_node_id: mango_html::dom::NodeId,
    doc: &Document,
    styled_root: &StyledNode,
    _env: &mango_css::MediaEnvironment,
) -> bool {
    let Some(styled_boundary) = styled_root.find_node(boundary_node_id) else {
        return false;
    };
    let Some(box_boundary) = root_box.find_node_mut(boundary_node_id) else {
        return false;
    };

    let saved_origin = box_boundary.dimensions.content.origin;
    let saved_margin = box_boundary.dimensions.margin;
    let saved_padding = box_boundary.dimensions.padding;
    let saved_border = box_boundary.dimensions.border;
    let saved_w = box_boundary.dimensions.content.size.width;
    let saved_h = box_boundary.dimensions.content.size.height;

    // Update style and attributes on the boundary box
    box_boundary.style = Some(styled_boundary.style.clone());
    box_boundary.attributes = styled_boundary.attributes.clone();

    crate::box_tree::set_current_document_url(doc.document_url.clone());
    for (url, html) in &doc.subframe_htmls {
        register_subframe_html(url.clone(), html.clone());
    }
    for (url, policy) in &doc.subframe_policies {
        crate::box_tree::register_subframe_policy(url.clone(), policy.clone());
    }
    let maps = collect_image_maps(doc);
    let new_box = build_box_tree_with_maps(styled_boundary, Some(&maps));
    box_boundary.children = new_box.children;

    let cb = Dimensions::new(Rect::new(saved_origin.x, saved_origin.y, saved_w, saved_h));
    let mut float_ctx = FloatContext::new();
    layout_block(box_boundary, &cb, &mut float_ctx);

    // Restore boundary origin and fixed dimensions so ancestors and siblings remain intact
    box_boundary.dimensions.content.origin = saved_origin;
    box_boundary.dimensions.margin = saved_margin;
    box_boundary.dimensions.padding = saved_padding;
    box_boundary.dimensions.border = saved_border;
    if saved_w > 0.0 && !styled_boundary.style.width.is_auto() {
        box_boundary.dimensions.content.size.width = saved_w;
    }
    if saved_h > 0.0 && !styled_boundary.style.height.is_auto() {
        box_boundary.dimensions.content.size.height = saved_h;
    }

    clamp_scroll_offsets(box_boundary);
    box_boundary.prune_raw_children();
    box_boundary.is_dirty = true;
    root_box.is_dirty = true;

    true
}

fn clamp_scroll_offsets(box_node: &mut LayoutBox) {
    if box_node.is_scroll_container() {
        let (max_x, max_y) = box_node.max_scroll();
        let is_rtl_x = box_node.style.as_ref().is_some_and(|s| {
            s.writing_mode == mango_css::values::WritingMode::VerticalRl
                || s.direction == mango_css::values::Direction::Rtl
        });
        if is_rtl_x {
            box_node.scroll_offset_x = box_node.scroll_offset_x.clamp(-max_x, 0.0);
        } else {
            box_node.scroll_offset_x = box_node.scroll_offset_x.clamp(0.0, max_x);
        }
        if let Some(id) = box_node.get_attribute("id") {
            if id.starts_with("scroller") {}
        }
        box_node.scroll_offset_y = box_node.scroll_offset_y.clamp(0.0, max_y);
    }
    for child in &mut box_node.children {
        clamp_scroll_offsets(child);
    }
}

/// Fully lays out an HTML DOM [`Document`], applying author stylesheets and inline styles,
/// with explicit 2D horizontal and vertical scroll offsets applied to the resulting display list.
pub fn layout_document_with_scroll_xy(
    doc: &Document,
    author_styles: &[&Stylesheet],
    viewport: Size,
    scroll_x: f32,
    scroll_y: f32,
) -> (LayoutBox, DisplayList) {
    let mut env = mango_css::current_media_environment();
    env.viewport_width = viewport.width;
    env.viewport_height = viewport.height;
    layout_document_with_env(doc, author_styles, &env, scroll_x, scroll_y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mango_html::parse_html;

    #[test]
    fn test_layout_document_end_to_end() {
        let html = r#"
            <!DOCTYPE html>
            <html>
                <head>
                    <title>Mango Layout Test</title>
                    <style>
                        body { margin: 10px; background-color: #ffffff; }
                        h1 { color: #ffa136; margin: 15px 0px; font-size: 32px; }
                        p { color: #333333; margin: 10px 0px; font-size: 16px; }
                        .card { background-color: #f0f0f0; padding: 12px; border-top-width: 2px; }
                    </style>
                </head>
                <body>
                    <h1>Welcome to Mango</h1>
                    <div class="card">
                        <p>Mango is ultra-lightweight and written in pure Rust.</p>
                    </div>
                </body>
            </html>
        "#;
        let doc = parse_html(html);
        let viewport = Size::new(800.0, 600.0);

        let (root_box, display_list) = layout_document(&doc, &[], viewport);

        // Root box should be laid out with positive dimensions
        assert!(root_box.dimensions.content.width() > 0.0);
        assert!(root_box.dimensions.content.height() > 0.0);

        // Display list should contain multiple drawing commands:
        // background fills, borders, texts
        assert!(!display_list.is_empty());
        assert!(display_list.len() >= 4);
    }

    #[test]
    fn test_layout_document_with_scroll_xy() {
        let html = r#"
            <!DOCTYPE html>
            <html>
                <body style="margin: 0;">
                    <div style="width: 200px; height: 100px; background-color: #ff0000;">Box</div>
                </body>
            </html>
        "#;
        let doc = parse_html(html);
        let viewport = Size::new(800.0, 600.0);

        let (mut root, dl_scroll) = layout_document_with_scroll_xy(&doc, &[], viewport, 20.0, 40.0);
        assert!(!dl_scroll.is_empty());

        let dl_relayout = relayout_box_tree_with_scroll_xy(&mut root, viewport, 20.0, 40.0);
        assert!(!dl_relayout.is_empty());
    }

    #[test]
    fn test_cached_style_index_handles_variable_heavy_page() {
        let started = std::time::Instant::now();
        let variables = (0..1200)
            .map(|i| format!("--github-token-{i}: {i}px;"))
            .collect::<String>();
        let css = mango_css::parse_stylesheet(&format!(
            ":root {{ {variables} }} .item {{ color: #333; padding: 2px; }}"
        ));
        let body = (0..1200)
            .map(|i| format!("<div class=\"item\">item {i}</div>"))
            .collect::<String>();
        let doc = parse_html(&format!("<html><body>{body}</body></html>"));
        let index =
            PageStyleIndex::from_stylesheets(vec![css], mango_css::current_media_environment());

        // Repeated layout is the stress case: the stylesheet/index must be
        // reusable and the test must complete without rebuilding the rule
        // index or cloning the inherited variable map per node.
        for _ in 0..4 {
            let (root, display_list) =
                layout_document_with_style_index(&doc, &index, Size::new(800.0, 600.0));
            assert!(root.descendant_count() >= 1200);
            assert!(!display_list.is_empty());
        }

        // Keep this generous enough for debug CI, while catching accidental
        // O(stylesheets × DOM nodes) regressions and pathological CPU churn.
        assert!(started.elapsed() < std::time::Duration::from_secs(10));
        #[cfg(target_os = "linux")]
        if let Ok(status) = std::fs::read_to_string("/proc/self/status")
            && let Some(rss_kib) = status.lines().find_map(|line| {
                line.strip_prefix("VmRSS:")
                    .and_then(|v| v.split_whitespace().next())
                    .and_then(|v| v.parse::<u64>().ok())
            })
        {
            assert!(rss_kib < 768 * 1024, "stress layout RSS was {rss_kib} KiB");
        }
    }

    #[test]
    fn test_flexbox_stf_table_singleline_shrink_to_fit() {
        let html = r#"<!DOCTYPE html>
<style>
#test { background: red; display: table; }
div div { background: red; width: 0; display: flex; }
p { font-family: Ahem; margin: 1em 0; width: 200px; }
</style>
<div id="test">
    <div>
        <p>filler</p>
        <p>filler</p>
        <p>filler</p>
        <p>filler</p>
        <p>filler</p>
    </div>
</div>"#;
        let doc = mango_html::parse_html(html);
        let (root_box, _dl) = layout_document(&doc, &[], Size::new(800.0, 600.0));
        fn find_test(b: &LayoutBox) -> Option<&LayoutBox> {
            if b.get_attribute("id") == Some("test") {
                return Some(b);
            }
            for c in &b.children {
                if let Some(found) = find_test(c) {
                    return Some(found);
                }
            }
            None
        }
        let test_box = find_test(&root_box).expect("found #test");
        assert_eq!(
            test_box.children[0].style.as_ref().map(|s| s.display),
            Some(mango_css::values::Display::TableRow)
        );
        assert_eq!(
            test_box.children[0].children[0]
                .style
                .as_ref()
                .map(|s| s.display),
            Some(mango_css::values::Display::TableCell)
        );
        assert_eq!(test_box.dimensions.content.size.width, 0.0);
    }

    #[test]
    fn test_parallel_grid_layout_propagates_viewport_units() {
        // With 6 grid items, format_grid_item runs across Rayon worker threads;
        // `width: 25vw` inside items must see the active 1200px viewport, not 800px.
        let items: String = (0..6)
            .map(|i| {
                format!(
                    r#"<div class="cell" id="cell-{i}" style="width: 25vw; height: 20px;">x</div>"#
                )
            })
            .collect();
        let html = format!(
            r#"<!DOCTYPE html><body><div style="display: grid; grid-template-columns: repeat(3, 400px); width: 1200px;">{items}</div></body>"#
        );
        let doc = mango_html::parse_html(&html);
        let (root_box, _dl) = layout_document(&doc, &[], Size::new(1200.0, 700.0));

        fn collect_cells<'a>(b: &'a LayoutBox, out: &mut Vec<&'a LayoutBox>) {
            if b.get_attribute("id")
                .is_some_and(|id| id.starts_with("cell-"))
            {
                out.push(b);
            }
            for c in &b.children {
                collect_cells(c, out);
            }
        }
        let mut cells = Vec::new();
        collect_cells(&root_box, &mut cells);
        assert_eq!(cells.len(), 6);
        for cell in cells {
            assert!(
                (cell.dimensions.content.width() - 300.0).abs() < 1.0,
                "expected 25vw of 1200px = 300px, got {}",
                cell.dimensions.content.width()
            );
        }
    }
}
