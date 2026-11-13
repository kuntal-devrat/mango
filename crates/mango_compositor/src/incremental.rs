use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::SyncSender;

use mango_core::{Color, Size};
use mango_css::Stylesheet;
use mango_css::computed::ComputedStyle;
use mango_html::dom::{Document, NodeData, NodeId};
use mango_ipc::{IpcEndpoint, IpcMessage};
use mango_js::JsRuntime;
use mango_layout::box_tree::LayoutBox;
use mango_layout::style_tree::{PageStyleIndex, StyleInvalidator, StyledNode};
use mango_net::Url;
use mango_paint::DisplayList;

use super::types::{RenderFramePayload, RendererResult};

/// Fallback background color when the page root and body define none.
pub const CONTENT_BG: Color = Color::WHITE;

/// Determines the canvas background color from root/body elements with fallback.
pub fn canvas_background_color(root: &LayoutBox) -> Color {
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

/// Collects `<script type="importmap">` definitions from document.
pub fn collect_import_maps(doc: &Document, node_id: NodeId, out: &mut Vec<String>) {
    if let Some(node) = doc.get(node_id) {
        if let NodeData::Element(elem) = &node.data
            && elem.tag_name.eq_ignore_ascii_case("script")
            && elem
                .get_attribute("type")
                .is_some_and(|t| t.trim().eq_ignore_ascii_case("importmap"))
        {
            let content = doc.text_content(node_id);
            if !content.trim().is_empty() {
                out.push(content);
            }
        }
        for child in doc.children(node_id) {
            collect_import_maps(doc, child.id, out);
        }
    }
}

/// Drains pending client-side navigations, window opens, and console logs from the JS runtime.
pub fn drain_renderer_js_effects(
    rt: &mut JsRuntime,
    current_base_url: Option<&Url>,
    result_tx: &SyncSender<RendererResult>,
    ipc_ep: &IpcEndpoint,
) {
    let resolve_url = |url: String| {
        current_base_url
            .and_then(|b| b.resolve(&url).ok())
            .map(|u| u.to_string())
            .unwrap_or(url)
    };
    if let Some(url) = rt.take_pending_navigation() {
        let nav_url = resolve_url(url);
        log::info!("Isolated renderer emitted navigation request: {}", nav_url);
        let _ = result_tx.send(RendererResult::NavigationRequested {
            url: nav_url.clone(),
        });
        let _ = ipc_ep.send(&IpcMessage::NavigationRequest { url: nav_url });
    }
    if let Some(open_req) = rt.take_pending_open_window() {
        let nav_url = resolve_url(open_req.url);
        let _ = result_tx.send(RendererResult::OpenWindow {
            url: nav_url.clone(),
            features: open_req.features.clone(),
        });
        let _ = ipc_ep.send(&IpcMessage::OpenWindow {
            url: nav_url,
            features: open_req.features,
        });
    }
    for msg in rt.take_console_messages() {
        use mango_devtools::ConsoleLevel as D;
        use mango_js::console::ConsoleLevel as J;
        let lvl = match msg.level {
            J::Log => D::Log,
            J::Info => D::Info,
            J::Warn => D::Warn,
            J::Error => D::Error,
        };
        let _ = result_tx.send(RendererResult::ConsoleMessage {
            level: lvl,
            text: msg.text.clone(),
        });
        let _ = ipc_ep.send(&IpcMessage::ConsoleMessage {
            level: format!("{lvl:?}"),
            text: msg.text,
        });
    }
}

/// Tracks incrementally updated styles, invalidations, and cached layout state for the renderer actor.
pub struct IncrementalRendererState {
    style_index: Option<PageStyleIndex>,
    styled_root: Option<StyledNode>,
    invalidator: StyleInvalidator,
    /// `Document::style_version` for the stylesheet set currently indexed.
    /// Only stylesheet-affecting mutations bump this, so frames that merely
    /// change layout/paint do not re-extract and re-index embedded CSS.
    style_version: u64,
    last_viewport: Size,
    doc_node_count: usize,
    /// Active CSS animations and transitions state.
    pub anim_state: mango_css::AnimationState,
    /// Snapshot of base computed styles for interpolating running animations and transitions.
    pub style_snapshot: HashMap<u32, Arc<ComputedStyle>>,
}

impl Default for IncrementalRendererState {
    fn default() -> Self {
        Self::new()
    }
}

impl IncrementalRendererState {
    pub fn new() -> Self {
        Self {
            style_index: None,
            styled_root: None,
            invalidator: StyleInvalidator::new(),
            style_version: u64::MAX,
            last_viewport: Size::new(0.0, 0.0),
            doc_node_count: 0,
            anim_state: mango_css::AnimationState::new(),
            style_snapshot: HashMap::new(),
        }
    }

    pub fn compute_layout(
        &mut self,
        doc: &Document,
        dirty_nodes: std::collections::HashSet<mango_html::dom::NodeId>,
        stylesheets: &[Stylesheet],
        viewport: Size,
    ) -> (LayoutBox, DisplayList, f32, Color) {
        let mut media = mango_css::current_media_environment();
        media.viewport_width = viewport.width;
        media.viewport_height = viewport.height;

        // Embedded `<style>` elements only need to be re-parsed when the
        // document's stylesheet version changes. Earlier code walked the DOM
        // and re-parsed every embedded sheet on every emitted frame, then
        // hashed only the rule count (which missed content-only edits).
        let sheets_changed = self.style_index.is_none()
            || self.style_version != doc.style_version
            || self.last_viewport != viewport;
        if sheets_changed {
            self.style_version = doc.style_version;
            self.last_viewport = viewport;
            let mut all_sheets = stylesheets.to_vec();
            all_sheets.extend(mango_layout::extract_style_elements(doc));
            self.anim_state.load_keyframes(&all_sheets);
            self.style_index = Some(PageStyleIndex::from_stylesheets(all_sheets, media.clone()));
            self.styled_root = None;
        }

        let cur_node_count = doc.live_node_count();
        if self.styled_root.is_some() && cur_node_count != self.doc_node_count {
            // Nodes were added/removed: a cached style index is still valid,
            // but the retained styled tree no longer covers the document.
            self.styled_root = None;
        }
        if self.styled_root.is_none() {
            self.doc_node_count = cur_node_count;
            let style_index = self.style_index.as_ref().unwrap();
            self.styled_root = Some(
                mango_layout::build_style_tree_with_cached_index(doc, style_index.index(), &media)
                    .unwrap_or_else(|| StyledNode::new(Some(doc.root()), ComputedStyle::default())),
            );
        }

        if !dirty_nodes.is_empty()
            && let Some(root) = self.styled_root.as_mut()
            && self.doc_node_count == cur_node_count
        {
            self.invalidator.mark_all_dirty(dirty_nodes);
            let style_index = self.style_index.as_ref().unwrap();
            self.invalidator
                .invalidate_and_update_with_index(root, doc, style_index.index());
        }

        let styled_root = self.styled_root.as_ref().unwrap();
        let (mut root_box, mut display_list) =
            mango_layout::layout_styled_document_ref(doc, styled_root, &media, 0.0, 0.0);

        Self::sync_animation_targets(&root_box, &mut self.anim_state, &mut self.style_snapshot);

        if self.anim_state.is_animating() {
            let anim_state = &self.anim_state;
            let snapshot = &self.style_snapshot;
            mango_layout::apply_box_style_overrides(&mut root_box, &mut |node, style| {
                let Some(node) = node else { return };
                let Some(base) = snapshot.get(&node.raw()) else {
                    return;
                };
                let mut blended = anim_state.transitions.current_style(node, base);
                anim_state.animations.apply(node, &mut blended);
                *style = blended;
            });
            display_list = mango_layout::relayout_box_tree(&mut root_box, viewport);
        }

        let canvas_bg = canvas_background_color(&root_box);
        let scrollable_height = crate::scroll::compute_scrollable_height(Some(&root_box));
        (root_box, display_list, scrollable_height, canvas_bg)
    }

    fn sync_animation_targets(
        root: &LayoutBox,
        anim_state: &mut mango_css::AnimationState,
        snapshot: &mut HashMap<u32, Arc<ComputedStyle>>,
    ) {
        let previous = std::mem::take(snapshot);
        let mut fresh = HashMap::new();

        fn sync_box(
            bx: &LayoutBox,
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
                sync_box(child, anim_state, previous, fresh);
            }
        }

        sync_box(root, anim_state, &previous, &mut fresh);
        *snapshot = fresh;
    }
}

/// Computes layout incrementally and emits a `RenderFramePayload` to the browser process.
pub fn emit_frame(
    rt: &mut JsRuntime,
    incremental_state: &mut IncrementalRendererState,
    stylesheets: &[Stylesheet],
    viewport_size: Size,
    current_generation: u64,
    frame_seq: &mut u64,
    result_tx: &SyncSender<RendererResult>,
) -> Option<String> {
    let dirty_nodes = rt.take_dirty_nodes();
    let eval_title = rt.eval("document.title").ok().filter(|s| !s.is_empty());
    let doc_ref = rt.document_ref();
    let title =
        eval_title.or_else(|| mango_navigation::extract_title(&doc_ref));
    let (mut root, display_list, scrollable_height, canvas_bg) =
        incremental_state.compute_layout(&doc_ref, dirty_nodes, stylesheets, viewport_size);
    root.prune_raw_children();

    let doc_mirror = if *frame_seq == 0 {
        Some(doc_ref.clone())
    } else {
        None
    };
    drop(doc_ref);

    *frame_seq = frame_seq.wrapping_add(1);
    let _ = result_tx.try_send(RendererResult::FrameReady(Box::new(RenderFramePayload {
        frame_id: *frame_seq,
        generation: current_generation,
        display_list,
        scrollable_height,
        title: title.clone(),
        canvas_bg,
        root_box: Some(root),
        style_snapshot: HashMap::new(),
        focused_control: None,
        doc_mirror,
    })));
    title
}
