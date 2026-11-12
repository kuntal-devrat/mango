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

pub(crate) fn process_rss_kib() -> usize {
    #[cfg(target_os = "linux")]
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if let Some(value) = line.strip_prefix("VmRSS:")
                && let Some(kb) = value.split_whitespace().next()
                && let Ok(kb) = kb.parse()
            {
                return kb;
            }
        }
    }
    0
}

/// Opt-in per-call memory tracing for isolating layout allocations on large pages.
/// Disabled on the normal hot path unless `MANGO_LAYOUT_TRACE=1` is set.
pub(crate) struct LayoutMemTrace {
    memory_enabled: bool,
    time_enabled: bool,
    phase: &'static str,
    tag: Option<String>,
    child_count: usize,
    subtree_nodes: usize,
    text_bytes: usize,
    image_count: usize,
    image_pixel_bytes: usize,
    node_id: Option<u32>,
    rss_start_kib: usize,
    started: std::time::Instant,
}

impl LayoutMemTrace {
    pub(crate) fn new(phase: &'static str, node: &LayoutBox) -> Self {
        static MEMORY_ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        static TIME_ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let memory_enabled = *MEMORY_ENABLED
            .get_or_init(|| std::env::var_os("MANGO_LAYOUT_TRACE").is_some_and(|v| v == "1"));
        let time_enabled = *TIME_ENABLED
            .get_or_init(|| std::env::var_os("MANGO_LAYOUT_TIME_TRACE").is_some_and(|v| v == "1"));
        let enabled = memory_enabled || time_enabled;
        let (subtree_nodes, text_bytes, image_count, image_pixel_bytes) = if memory_enabled {
            fn count(node: &LayoutBox) -> (usize, usize, usize, usize) {
                let text = node.box_type.text_content().map_or(0, str::len);
                let (images, image_bytes) = match &node.box_type {
                    crate::box_model::BoxType::ReplacedElement { pixels, .. } => {
                        (1, pixels.len().saturating_mul(std::mem::size_of::<u32>()))
                    }
                    _ => (0, 0),
                };
                node.children.iter().fold(
                    (1, text, images, image_bytes),
                    |(nodes, bytes, imgs, img_bytes), child| {
                        let (child_nodes, child_bytes, child_images, child_image_bytes) =
                            count(child);
                        (
                            nodes + child_nodes,
                            bytes + child_bytes,
                            imgs + child_images,
                            img_bytes + child_image_bytes,
                        )
                    },
                )
            }
            count(node)
        } else {
            (0, 0, 0, 0)
        };
        Self {
            memory_enabled,
            time_enabled,
            phase,
            tag: enabled.then(|| {
                node.tag_name
                    .as_deref()
                    .map(str::to_owned)
                    .unwrap_or_else(|| format!("{:?}", node.box_type))
            }),
            child_count: node.children.len(),
            subtree_nodes,
            text_bytes,
            image_count,
            image_pixel_bytes,
            node_id: node.node_id.map(|id| id.raw()),
            rss_start_kib: if memory_enabled { process_rss_kib() } else { 0 },
            started: std::time::Instant::now(),
        }
    }

    pub(crate) fn checkpoint(&mut self, phase: &'static str) {
        if self.memory_enabled {
            let now = process_rss_kib();
            let delta_kib = now as isize - self.rss_start_kib as isize;
            if delta_kib >= 2048 {
                log::debug!(
                    "[LAYOUT TRACE] phase={} tag={} node={:?} children={} subtree_nodes={} text_bytes={} images={} image_pixel_bytes={} rss_delta={} KiB elapsed={:?}",
                    phase,
                    self.tag.as_deref().unwrap_or("?"),
                    self.node_id,
                    self.child_count,
                    self.subtree_nodes,
                    self.text_bytes,
                    self.image_count,
                    self.image_pixel_bytes,
                    delta_kib,
                    self.started.elapsed()
                );
            }
            self.rss_start_kib = now;
            self.started = std::time::Instant::now();
        } else if self.time_enabled {
            let elapsed = self.started.elapsed();
            if elapsed >= std::time::Duration::from_millis(100) {
                log::debug!(
                    "[LAYOUT TIME TRACE] phase={} tag={} node={:?} children={} elapsed={:?}",
                    phase,
                    self.tag.as_deref().unwrap_or("?"),
                    self.node_id,
                    self.child_count,
                    elapsed
                );
            }
            self.started = std::time::Instant::now();
        }
    }

    pub(crate) fn is_enabled(&self) -> bool {
        self.memory_enabled
    }
}

impl Drop for LayoutMemTrace {
    fn drop(&mut self) {
        if self.memory_enabled {
            let rss_end_kib = process_rss_kib();
            let delta_kib = rss_end_kib as isize - self.rss_start_kib as isize;
            if delta_kib >= 2048 {
                log::debug!(
                    "[LAYOUT TRACE] phase={} tag={} node={:?} children={} subtree_nodes={} text_bytes={} images={} image_pixel_bytes={} rss_delta={} KiB elapsed={:?}",
                    self.phase,
                    self.tag.as_deref().unwrap_or("?"),
                    self.node_id,
                    self.child_count,
                    self.subtree_nodes,
                    self.text_bytes,
                    self.image_count,
                    self.image_pixel_bytes,
                    delta_kib,
                    self.started.elapsed()
                );
            }
        }
        let elapsed = self.started.elapsed();
        if self.time_enabled && elapsed >= std::time::Duration::from_millis(100) {
            log::debug!(
                "[LAYOUT TIME TRACE] phase={} tag={} node={:?} children={} elapsed={:?}",
                self.phase,
                self.tag.as_deref().unwrap_or("?"),
                self.node_id,
                self.child_count,
                elapsed
            );
        }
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
    build_box_tree, build_box_tree_with_maps,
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
pub use mango_render::{DiffOp, DisplayListDiff};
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
use mango_render::display_list::DisplayList;

/// Visits every box in the layout tree that carries a computed style, allowing
/// callers to override styles in place (used by the animation/transition runtime).
pub fn apply_box_style_overrides<F>(root: &mut LayoutBox, f: &mut F)
where
    F: FnMut(Option<mango_html::dom::NodeId>, &mut mango_css::computed::ComputedStyle),
{
    if let Some(style_arc) = root.style.as_mut() {
        let style = std::sync::Arc::make_mut(style_arc);
        f(root.node_id, style);
    }
    for child in &mut root.children {
        apply_box_style_overrides(child, f);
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
    mango_css::set_current_viewport(viewport.width, viewport.height);
    let containing_block = Dimensions::new(Rect::new(0.0, 0.0, viewport.width, viewport.height));
    let mut float_ctx = FloatContext::new();
    layout_block(root, &containing_block, &mut float_ctx);

    // Explicitly reset children before the traversal so that a re-layout of an
    // already laid-out tree does not accumulate stale offsets.
    build_display_list_with_scroll_xy(root, scroll_x, scroll_y)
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
        margins
            .entry(node_id.raw())
            .or_insert([m.top, m.right, m.bottom, m.left]);
    }
    for child in &root.children {
        collect_box_rects_and_margins(child, rects, margins);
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
    log::debug!("[LAYOUT RSS] styled_tree={} KiB", process_rss_kib());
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
    let t_box_start = std::time::Instant::now();
    with_layout_scratchpad(|_scratch| {
        let maps = collect_image_maps(doc);
        let mut root_box = build_box_tree_with_maps(styled_root, Some(&maps));
        let t_box = t_box_start.elapsed();
        log::debug!("[LAYOUT RSS] box_tree={} KiB", process_rss_kib());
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
        log::debug!("[LAYOUT RSS] flow_layout={} KiB", process_rss_kib());
        log::debug!("[LAYOUT_BENCH] layout_block took {:?}", t_layout);

        clamp_scroll_offsets(&mut root_box);
        root_box.prune_raw_children();

        let t_dl_start = std::time::Instant::now();
        let display_list = build_display_list_with_scroll_xy(&root_box, scroll_x, scroll_y);
        let t_dl = t_dl_start.elapsed();
        log::debug!("[LAYOUT RSS] display_list={} KiB", process_rss_kib());
        log::debug!(
            "[LAYOUT STYLED BREAKDOWN] BoxTree: {:?}, BlockFlow: {:?}, DisplayList: {:?}",
            t_box,
            t_layout,
            t_dl
        );

        (root_box, display_list)
    })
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
}
