//! Viewport layout, geometry calculation, and zoom controls.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, mpsc};

use mango_core::{Color, Size};
use mango_css::computed::ComputedStyle;
use mango_html::parse_html;
use mango_layout::{
    BoxType, LayoutBox, build_style_tree_with_cached_index, extract_style_elements,
    layout_document_with_style_index, layout_styled_document_ref,
};

use super::super::BrowserChrome;
use super::super::types::DocumentView;
use crate::chrome_ui::*;

struct LayoutRequest {
    generation: u64,
    document: mango_html::dom::Document,
    style_index: Arc<mango_layout::PageStyleIndex>,
    viewport: Size,
}

pub(crate) struct LayoutResult {
    pub generation: u64,
    pub root_box: mango_layout::box_tree::LayoutBox,
    pub page_display_list: mango_paint::DisplayList,
    pub canvas_bg: Color,
    pub scrollable_height: f32,
    pub background_images: Vec<String>,
    pub box_rects: HashMap<u32, [f32; 4]>,
    pub box_margins: HashMap<u32, [f32; 4]>,
    pub grid_tracks: HashMap<u32, (String, String)>,
    pub scroll_sizes: HashMap<u32, [f32; 2]>,
}

/// Low-cost page workload counters for live performance diagnostics.
#[derive(Debug, Clone, Copy, Default)]
pub struct PageDebugMetrics {
    pub dom_nodes: usize,
    pub dom_estimated_bytes: usize,
    pub html_bytes: usize,
    pub layout_boxes: usize,
    pub layout_box_inline_bytes: usize,
    pub display_list_commands: usize,
    pub stylesheet_count: usize,
    pub indexed_style_entries: usize,
    pub style_snapshot_entries: usize,
    pub pending_scripts: usize,
    pub pending_images: usize,
}

#[derive(Default)]
struct LayoutQueueState {
    pending: Option<LayoutRequest>,
    running: bool,
}

/// Coalesces layout requests per window and runs expensive style/layout work
/// away from the native event thread. A newer request replaces queued stale
/// input instead of building an unbounded backlog during resize or mutation.
pub(crate) struct AsyncLayoutCoordinator {
    state: Arc<Mutex<LayoutQueueState>>,
    tx: mpsc::Sender<LayoutResult>,
    rx: mpsc::Receiver<LayoutResult>,
    generation: u64,
}

static LAYOUT_POOL: OnceLock<rayon::ThreadPool> = OnceLock::new();

fn process_rss_kib() -> usize {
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

fn layout_pool() -> &'static rayon::ThreadPool {
    LAYOUT_POOL.get_or_init(|| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(2)
            .thread_name(|i| format!("mango-layout-{i}"))
            .stack_size(16 * 1024 * 1024)
            .build()
            .expect("failed to initialize layout worker pool")
    })
}

impl AsyncLayoutCoordinator {
    pub(crate) fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            state: Arc::new(Mutex::new(LayoutQueueState::default())),
            tx,
            rx,
            generation: 0,
        }
    }

    pub(crate) fn request(
        &mut self,
        document: mango_html::dom::Document,
        style_index: Arc<mango_layout::PageStyleIndex>,
        viewport: Size,
    ) {
        self.generation = self.generation.wrapping_add(1);
        let request = LayoutRequest {
            generation: self.generation,
            document,
            style_index,
            viewport,
        };
        let start_worker = if let Ok(mut state) = self.state.lock() {
            state.pending = Some(request);
            if state.running {
                false
            } else {
                state.running = true;
                true
            }
        } else {
            false
        };

        if start_worker {
            let state = self.state.clone();
            let tx = self.tx.clone();
            layout_pool().spawn(move || {
                loop {
                    let request = match state.lock() {
                        Ok(mut state) => match state.pending.take() {
                            Some(request) => request,
                            None => {
                                state.running = false;
                                return;
                            }
                        },
                        Err(_) => return,
                    };

                    let result = compute_layout(request);
                    if tx.send(result).is_err() {
                        if let Ok(mut state) = state.lock() {
                            state.running = false;
                            state.pending = None;
                        }
                        return;
                    }
                    mango_core::wake_event_loop();
                }
            });
        }
    }

    pub(crate) fn poll_latest(&mut self) -> Option<LayoutResult> {
        let mut latest = None;
        loop {
            match self.rx.try_recv() {
                Ok(result) if result.generation == self.generation => latest = Some(result),
                Ok(_) => {}
                Err(mpsc::TryRecvError::Empty | mpsc::TryRecvError::Disconnected) => break,
            }
        }
        latest
    }

    pub(crate) fn is_active(&self) -> bool {
        self.state
            .lock()
            .is_ok_and(|state| state.running || state.pending.is_some())
    }
}

fn compute_layout(request: LayoutRequest) -> LayoutResult {
    let (mut root_box, page_display_list) =
        layout_document_with_style_index(&request.document, &request.style_index, request.viewport);
    root_box.prune_raw_children();
    let canvas_bg = canvas_background_color(&root_box);
    let scrollable_height = crate::scroll::compute_scrollable_height(Some(&root_box));
    let mut background_images = Vec::new();
    crate::browser::navigation::resources::collect_box_background_images(
        &root_box,
        &mut background_images,
    );
    let mut box_rects = HashMap::new();
    let mut box_margins = HashMap::new();
    let mut grid_tracks = HashMap::new();
    let mut scroll_sizes = HashMap::new();
    mango_layout::collect_box_metrics(
        &root_box,
        &mut box_rects,
        &mut box_margins,
        &mut grid_tracks,
    );
    mango_layout::collect_box_rects_with_scroll(&root_box, 0.0, 0.0, &mut box_rects);
    mango_layout::collect_box_scroll_sizes(&root_box, &mut scroll_sizes);
    LayoutResult {
        generation: request.generation,
        root_box,
        page_display_list,
        canvas_bg,
        scrollable_height,
        background_images,
        box_rects,
        box_margins,
        grid_tracks,
        scroll_sizes,
    }
}

pub fn canvas_background_color(root: &mango_layout::box_tree::LayoutBox) -> Color {
    if let Some(style) = &root.style {
        if style.background_color != Color::TRANSPARENT {
            return style.background_color;
        }
        for child in &root.children {
            if let Some(child_style) = &child.style
                && child_style.background_color != Color::TRANSPARENT
            {
                return child_style.background_color;
            }
        }
    }
    CONTENT_BG
}

impl BrowserChrome {
    /// Borrows the currently active DOM without cloning it.
    pub fn document_view(&self) -> DocumentView<'_> {
        if let Some(ref rt) = self.js_runtime {
            DocumentView::Runtime(rt.document_ref())
        } else if let Some(ref cached) = self.cached_document {
            DocumentView::Cached(cached)
        } else {
            DocumentView::Parsed(Box::new(parse_html(&self.current_html)))
        }
    }

    /// Clears fine-grained dirty flags across the active document.
    pub(crate) fn clear_document_dirty(&mut self) {
        if let Some(ref mut rt) = self.js_runtime {
            rt.document_mut().clear_dirty();
        } else if let Some(ref mut doc) = self.cached_document {
            doc.clear_dirty();
        }
    }

    /// Samples page workload counters without cloning the DOM or layout tree.
    pub fn page_debug_metrics(&self) -> PageDebugMetrics {
        let document = self.document_view();
        let mut metrics = PageDebugMetrics {
            dom_nodes: document.live_node_count(),
            dom_estimated_bytes: document.estimated_memory_usage(),
            html_bytes: self.current_html.len(),
            display_list_commands: self.page_display_list.len(),
            stylesheet_count: self.cached_stylesheets.len(),
            indexed_style_entries: self
                .style_index_cache
                .as_ref()
                .map_or(0, |index| index.indexed_entry_count()),
            style_snapshot_entries: self.style_snapshot.len(),
            pending_scripts: self.pending_scripts.len(),
            pending_images: self.pending_image_fetches.len(),
            ..PageDebugMetrics::default()
        };

        if let Some(root) = &self.root_box {
            let mut stack = vec![root];
            while let Some(node) = stack.pop() {
                metrics.layout_boxes += 1;
                stack.extend(node.children.iter());
            }
        }
        metrics.layout_box_inline_bytes =
            metrics.layout_boxes * std::mem::size_of::<mango_layout::box_tree::LayoutBox>();
        metrics
    }

    /// Recomputes document layout using the active DOM (either from JS runtime or parsed HTML).
    ///
    /// Borrows the live DOM instead of cloning it (see [`DocumentView`]): layout runs
    /// on every resize, JS mutation and animation frame, so a deep copy here would
    /// dominate the frame cost on large documents.
    pub fn relayout(&mut self) {
        let t_relayout_start = std::time::Instant::now();
        self.layout_pending = false;
        let cw = self.content_width();
        let ch = self.content_height();
        mango_css::set_current_viewport(cw, ch);
        let viewport = Size::new(cw, ch);

        // Build or reuse the page stylesheet index. External rules are retained in
        // the cache across DOM mutations; embedded sheets are merged when styles change.
        let (doc_version, doc_structure_version, style_version) = {
            let doc = self.document_view();
            (doc.version, doc.structure_version, doc.style_version)
        };
        let viewport_key = (self.width, self.height);
        let mut style_index_rebuilt = false;
        if self.style_index_cache.is_none()
            || self.style_index_version != style_version
            || self.style_index_viewport != viewport_key
        {
            let rss_before_styles = process_rss_kib();
            let extraction_start = std::time::Instant::now();
            let embedded_sheets = {
                let doc = self.document_view();
                extract_style_elements(&doc)
            };
            let extraction_elapsed = extraction_start.elapsed();
            let clone_start = std::time::Instant::now();
            let mut sheets = self.cached_stylesheets.clone();
            sheets.extend(embedded_sheets);
            self.anim_state.load_keyframes(&sheets);
            let clone_elapsed = clone_start.elapsed();
            let rss_after_clone = process_rss_kib();
            let index_start = std::time::Instant::now();
            self.style_index_cache =
                Some(Arc::new(mango_layout::PageStyleIndex::from_stylesheets(
                    sheets,
                    mango_css::current_media_environment(),
                )));
            let index_elapsed = index_start.elapsed();
            let rss_after_index = process_rss_kib();
            log::debug!(
                "[LAYOUT RSS] styles start={} KiB after_clone={} KiB after_index={} KiB",
                rss_before_styles,
                rss_after_clone,
                rss_after_index
            );
            if let Some(index) = &self.style_index_cache {
                log::info!(
                    "Built page stylesheet index: {} sheets, {} indexed entries; extract/parse {:?}, clone {:?}, index {:?}, total {:?}",
                    index.stylesheet_count(),
                    index.indexed_entry_count(),
                    extraction_elapsed,
                    clone_elapsed,
                    index_elapsed,
                    extraction_elapsed + clone_elapsed + index_elapsed
                );
            }
            self.style_index_version = style_version;
            self.style_index_viewport = viewport_key;
            style_index_rebuilt = true;
        }

        let Some(style_index) = self.style_index_cache.as_ref().map(Arc::clone) else {
            return;
        };

        if self.async_navigation {
            let document = (*self.document_view()).clone();
            self.async_layout.request(document, style_index, viewport);
            return;
        }

        let mut env = mango_css::current_media_environment();
        env.viewport_width = viewport.width;
        env.viewport_height = viewport.height;

        let has_root_or_body_dirty = {
            let doc = self.document_view();
            doc.dirty_nodes().iter().any(|&nid| {
                if nid == doc.root() {
                    return true;
                }
                if let Some(dom_node) = doc.get(nid) {
                    if let mango_html::dom::NodeData::Element(elem) = &dom_node.data {
                        return elem.tag_name.eq_ignore_ascii_case("html")
                            || elem.tag_name.eq_ignore_ascii_case("body");
                    }
                }
                false
            })
        };

        let can_incremental_restyle = !style_index_rebuilt
            && !has_root_or_body_dirty
            && self.styled_tree_cache.is_some()
            && self.styled_tree_dom_version != doc_version
            && self.styled_tree_structure_version == doc_structure_version
            && self.styled_tree_style_version == style_version
            && self.styled_tree_viewport == viewport_key;

        let mut incremental_restyle_done = false;
        if can_incremental_restyle {
            let (has_dirty, dirty_count) = {
                let doc = self.document_view();
                (doc.has_dirty_nodes(), doc.dirty_nodes().len())
            };
            if has_dirty && dirty_count <= 256 {
                let t_inc_start = std::time::Instant::now();
                let mut invalidator = mango_layout::StyleInvalidator::new();
                {
                    let doc = self.document_view();
                    invalidator.mark_all_dirty(doc.dirty_nodes().iter().copied());
                }
                let mut styled_arc = self.styled_tree_cache.take().unwrap();
                let result = {
                    let doc = self.document_view();
                    let root_ref = Arc::make_mut(&mut styled_arc);
                    invalidator.try_invalidate_and_update_with_index(
                        root_ref,
                        &doc,
                        style_index.index(),
                    )
                };
                self.styled_tree_cache = Some(styled_arc);
                if let Some(recalc_count) = result {
                    self.styled_tree_dom_version = doc_version;
                    self.styled_tree_structure_version = doc_structure_version;
                    self.clear_document_dirty();
                    incremental_restyle_done = true;
                    log::debug!(
                        "[LAYOUT TIMING] incremental restyle updated {} nodes in {:?}",
                        recalc_count,
                        t_inc_start.elapsed()
                    );
                }
            }
        }

        let needs_restyle = style_index_rebuilt
            || self.styled_tree_cache.is_none()
            || self.styled_tree_dom_version != doc_version
            || self.styled_tree_style_version != style_version
            || self.styled_tree_viewport != viewport_key;

        if needs_restyle && !incremental_restyle_done {
            let t_style_start = std::time::Instant::now();
            let styled_root = {
                let doc = self.document_view();
                build_style_tree_with_cached_index(&doc, style_index.index(), &env)
            };
            log::debug!("[LAYOUT TIMING] restyle took {:?}", t_style_start.elapsed());
            self.styled_tree_cache = styled_root.map(Arc::new);
            self.styled_tree_dom_version = doc_version;
            self.styled_tree_structure_version = doc_structure_version;
            self.styled_tree_style_version = style_version;
            self.styled_tree_viewport = viewport_key;
            self.clear_document_dirty();
        }

        // Do not retain the previous full-page representation while building
        // the replacement. On large documents the old layout tree, old paint
        // list, and cache can otherwise coexist with the new ones and create
        // a multi-gigabyte peak even though only one page state is needed.
        self.root_box = None;
        self.page_display_list = mango_paint::DisplayList::new();
        self.display_list_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();

        let (root_box, page_dl, canvas_color) = {
            let rss_before_layout = process_rss_kib();
            let doc = self.document_view();
            let (root_box, page_dl) = if let Some(ref styled_root) = self.styled_tree_cache {
                layout_styled_document_ref(&doc, styled_root, &env, 0.0, 0.0)
            } else {
                (
                    LayoutBox::new(BoxType::BlockNode, None),
                    mango_paint::DisplayList::new(),
                )
            };
            log::debug!(
                "[LAYOUT RSS] tree start={} KiB complete={} KiB",
                rss_before_layout,
                process_rss_kib()
            );
            let canvas_color = canvas_background_color(&root_box);
            (root_box, page_dl, canvas_color)
        };

        self.canvas_bg = canvas_color;
        self.page_display_list = page_dl;
        let mut root_box = root_box;
        if !self.anim_state.is_animating() {
            root_box.prune_raw_children();
        }
        self.root_box = Some(root_box);
        let background_images = self.root_box.as_ref().map(|root| {
            let mut images = Vec::new();
            crate::browser::navigation::resources::collect_box_background_images(root, &mut images);
            images
        });
        if let (Some(base), Some(background_images)) = (self.base_url.clone(), background_images) {
            self.queue_additional_image_sources(background_images, base);
        }
        self.cached_scrollable_height =
            crate::scroll::compute_scrollable_height(self.root_box.as_ref());
        self.page_dirty = true;
        self.display_list_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .invalidate(None);

        self.refresh_animation_targets();
        let t_pub = std::time::Instant::now();
        self.publish_layout_bounds();
        log::info!(
            "[RELAYOUT FINISHED] Total: {:?}, publish_bounds: {:?}",
            t_relayout_start.elapsed(),
            t_pub.elapsed()
        );
    }

    /// Applies the newest completed worker layout on the UI thread.
    pub fn tick_async_layout(&mut self) -> bool {
        let Some(result) = self.async_layout.poll_latest() else {
            return false;
        };
        if self.layout_pending {
            self.relayout();
            return false;
        }
        self.root_box = Some(result.root_box);
        self.page_display_list = result.page_display_list;
        self.canvas_bg = result.canvas_bg;
        self.cached_scrollable_height = result.scrollable_height;
        self.page_dirty = true;
        self.display_list_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .invalidate(None);
        if let Some(base) = self.base_url.clone() {
            self.queue_additional_image_sources(result.background_images, base);
        }
        self.refresh_animation_targets();
        if let Some(rt) = &self.js_runtime {
            rt.set_layout_bounds(result.box_rects);
            rt.set_layout_margins(result.box_margins);
            rt.set_layout_grid_tracks(result.grid_tracks);
            rt.set_layout_scroll_sizes(result.scroll_sizes);
        }
        true
    }

    /// True while a background style/layout result is queued or being built.
    pub fn has_pending_layout(&self) -> bool {
        self.async_layout.is_active()
    }

    /// True while background web font downloads or decodes are in flight.
    pub fn has_pending_font_fetches(&self) -> bool {
        crate::browser::navigation::resources::has_pending_font_fetches()
    }

    /// Number of active background web font download tasks.
    pub fn pending_font_fetch_count(&self) -> usize {
        crate::browser::navigation::resources::pending_font_fetch_count()
    }

    /// Flushes a DOM/style invalidation once per event-loop turn, including
    /// relayout triggered by asynchronously completed `@font-face` downloads.
    pub fn flush_pending_layout(&mut self) -> bool {
        let current_font_epoch = mango_render::web_font_epoch();
        if self.last_font_epoch != current_font_epoch {
            self.last_font_epoch = current_font_epoch;
            self.display_list_cache
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clear();
            self.page_dirty = true;
            self.layout_pending = true;
        }

        // Defer full relayout while sequential scripts are actively queued.
        // Once the queue empties, a single consolidated layout flushes all mutations.
        if !self.pending_scripts.is_empty() {
            return false;
        }

        if self.layout_pending {
            self.relayout();
            true
        } else {
            false
        }
    }

    /// Publishes DOM node geometry to the JS runtime so measurement APIs
    /// (`getBoundingClientRect`, `offsetWidth`, `elementFromPoint`) return real values.
    fn publish_layout_bounds(&self) {
        let Some(rt) = &self.js_runtime else {
            return;
        };
        let Some(root) = &self.root_box else {
            return;
        };
        rt.update_layout_metrics(|rects, margins, grid_tracks, scroll_sizes| {
            mango_layout::collect_box_metrics(root, rects, margins, grid_tracks);
            mango_layout::collect_box_rects_with_scroll(root, 0.0, self.scroll_y, rects);
            mango_layout::collect_box_scroll_sizes(root, scroll_sizes);
        });
    }

    /// Re-syncs the animation/transition engines against the freshly laid-out tree.
    ///
    /// Called after every (re)layout: starts `animation-*` declarations that are not
    /// already running, and retargets `transition-*` declarations whose properties
    /// changed since the previous layout pass.
    ///
    /// Deliberately performs NO second layout here: the animated blend is applied
    /// on the next [`Self::tick_animations`] frame, so each frame lays out at
    /// most once instead of twice (P0 double-relayout fix).
    fn refresh_animation_targets(&mut self) {
        let Some(root) = self.root_box.as_ref() else {
            return;
        };

        let previous = std::mem::take(&mut self.style_snapshot);
        let mut fresh: HashMap<u32, Arc<ComputedStyle>> = HashMap::new();

        fn sync_targets(
            bx: &mango_layout::box_tree::LayoutBox,
            anim_state: &mut mango_css::AnimationState,
            previous: &HashMap<u32, Arc<ComputedStyle>>,
            fresh: &mut HashMap<u32, Arc<ComputedStyle>>,
        ) {
            if let (Some(node), Some(style)) = (bx.node_id, bx.style.as_ref()) {
                let has_anim = style
                    .animations()
                    .iter()
                    .any(|s| !s.name.is_empty() && !s.name.eq_ignore_ascii_case("none"));
                let has_trans = mango_css::animation::has_transitions(style);

                if has_anim || has_trans {
                    fresh.insert(node.raw(), Arc::clone(style));
                }

                if has_anim {
                    anim_state.sync_animations(node, style);
                }
                if has_trans
                    && let Some(old) = previous.get(&node.raw())
                    && old.as_ref() != style.as_ref()
                {
                    anim_state.transitions.retarget(node, old.as_ref(), style);
                }
            }
            for child in &bx.children {
                sync_targets(child, anim_state, previous, fresh);
            }
        }

        sync_targets(root, &mut self.anim_state, &previous, &mut fresh);
        self.style_snapshot = fresh;
        if !self.style_snapshot.is_empty()
            && let Some(mut root_owned) = self.root_box.take()
        {
            let anim_state = &self.anim_state;
            let snapshot = &self.style_snapshot;
            let mut applied_any = false;
            mango_layout::apply_box_style_overrides_filtered(
                &mut root_owned,
                &|node| node.is_some_and(|n| anim_state.has_applied_work(n)),
                &mut |node, style| {
                    let Some(node) = node else { return };
                    let Some(base) = snapshot.get(&node.raw()) else {
                        return;
                    };
                    let mut blended = anim_state.transitions.current_style(node, base);
                    anim_state.animations.apply(node, &mut blended);
                    *style = blended;
                    applied_any = true;
                },
            );
            if applied_any {
                mango_layout::display_list::build_display_list_with_scroll_into(
                    &root_owned,
                    0.0,
                    self.scroll_y,
                    &mut self.page_display_list,
                );
            }
            self.root_box = Some(root_owned);
        }
        if let Some(ref mut rt) = self.js_runtime {
            rt.set_css_keyframe_names(
                self.anim_state
                    .animations
                    .keyframes()
                    .keys()
                    .cloned()
                    .collect(),
            );
            rt.set_css_animations(&self.anim_state.snapshot_animations());
        }
        // No second `relayout_box_tree` here by design (see doc comment).
    }

    pub(crate) fn content_width(&self) -> f32 {
        let sw = if self.sidebar_expanded {
            SIDEBAR_WIDTH
        } else {
            0.0
        };
        (self.width as f32 - sw).max(10.0)
    }

    /// Height of the page content area in CSS pixels.
    pub(crate) fn content_height(&self) -> f32 {
        ((self.height as f32) - HEADER_HEIGHT - STATUS_BAR_HEIGHT - 1.0).max(10.0)
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.width = width;
        self.height = height;
        self.layer_tree.resize(width, height);
        self.relayout();
        let cw = self.content_width();
        let ch = self.content_height();
        if let Some(ref mut js_rt) = self.js_runtime {
            let _ = js_rt.dispatch_window_resize(cw, ch);
        }
    }

    /// Returns the active canvas background color.
    pub fn canvas_bg(&self) -> Color {
        self.canvas_bg
    }

    /// Returns the active document's layout root box, if layout has completed.
    pub fn root_box(&self) -> Option<&mango_layout::box_tree::LayoutBox> {
        self.root_box.as_ref()
    }

    /// Increases zoom level by 10% (Ctrl++).
    pub fn zoom_in(&mut self) {
        self.zoom_level = (self.zoom_level + 0.1).min(3.0);
        self.status_text = format!("Zoom: {}%", (self.zoom_level * 100.0).round() as u32);
        self.relayout();
    }

    /// Decreases zoom level by 10% (Ctrl+-).
    pub fn zoom_out(&mut self) {
        self.zoom_level = (self.zoom_level - 0.1).max(0.25);
        self.status_text = format!("Zoom: {}%", (self.zoom_level * 100.0).round() as u32);
        self.relayout();
    }

    /// Resets zoom level to 100% (Ctrl+0).
    pub fn zoom_reset(&mut self) {
        self.zoom_level = 1.0;
        self.status_text = "Zoom: 100%".to_string();
        self.relayout();
    }

    /// Toggles fullscreen mode (F11).
    pub fn toggle_fullscreen(&mut self) {
        self.is_fullscreen = !self.is_fullscreen;
        self.status_text = if self.is_fullscreen {
            "Fullscreen enabled (F11)".to_string()
        } else {
            "Fullscreen disabled (F11)".to_string()
        };
        self.page_dirty = true;
    }

    /// Returns the true scrollable document height scanning all layout boxes.
    pub fn scrollable_height(&self) -> f32 {
        if self.cached_scrollable_height > 0.0 {
            self.cached_scrollable_height
        } else {
            crate::scroll::compute_scrollable_height(self.root_box.as_ref())
        }
    }

    /// Computes maximum allowed scroll offset based on rendered content height.
    pub fn max_scroll(&self) -> f32 {
        let content_h = (self.height as f32 - HEADER_HEIGHT - STATUS_BAR_HEIGHT - 1.0).max(10.0);
        let doc_h = self.scrollable_height();
        (doc_h - content_h).max(0.0)
    }
}
