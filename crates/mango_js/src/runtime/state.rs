use mango_html::dom::Document;

use crate::console::ConsoleMessage;
use crate::dom_bindings;
use crate::runtime::JsRuntime;
use crate::web_apis;

impl JsRuntime {
    /// Persists the runtime's localStorage to the specified file path.
    pub fn persist_local_storage(&self, path: &std::path::Path) -> std::io::Result<()> {
        web_apis::save_local_storage_to_file(path, &self.local_storage)
    }

    /// Restores localStorage from the specified file path into the runtime's store.
    pub fn load_local_storage(&self, path: &std::path::Path) -> std::io::Result<usize> {
        web_apis::load_local_storage_from_file(path, &self.local_storage)
    }

    /// Returns the shared cookie jar handle owned by the browser.
    pub fn cookie_jar(&self) -> dom_bindings::CookieStore {
        self.cookie_jar.clone()
    }

    /// Publishes layout geometry (DOM node id → `[x, y, width, height]`) so that
    /// `getBoundingClientRect()`, `offsetWidth`, and `elementFromPoint()` return
    /// values from the real layout tree instead of placeholders.
    pub fn set_layout_bounds(&self, bounds: std::collections::HashMap<u32, [f32; 4]>) {
        *self.layout_bounds.borrow_mut() = bounds;
    }

    /// Publishes layout margins (DOM node id → `[top, right, bottom, left]`) so that
    /// `getComputedStyle()` returns the used margin lengths in px.
    pub fn set_layout_margins(&self, margins: std::collections::HashMap<u32, [f32; 4]>) {
        *self.layout_margins.borrow_mut() = margins;
    }

    /// Clears and mutates existing layout bounds, margins, and resolved grid tracks in place.
    pub fn update_layout_bounds_and_margins<F>(&self, f: F)
    where
        F: FnOnce(
            &mut std::collections::HashMap<u32, [f32; 4]>,
            &mut std::collections::HashMap<u32, [f32; 4]>,
        ),
    {
        let mut bounds = self.layout_bounds.borrow_mut();
        let mut margins = self.layout_margins.borrow_mut();
        bounds.clear();
        margins.clear();
        f(&mut bounds, &mut margins);
    }

    /// Clears and mutates existing layout bounds, margins, grid tracks, and scroll sizes in place.
    pub fn update_layout_metrics<F>(&self, f: F)
    where
        F: FnOnce(
            &mut std::collections::HashMap<u32, [f32; 4]>,
            &mut std::collections::HashMap<u32, [f32; 4]>,
            &mut std::collections::HashMap<u32, (String, String)>,
            &mut std::collections::HashMap<u32, [f32; 2]>,
        ),
    {
        let mut bounds = self.layout_bounds.borrow_mut();
        let mut margins = self.layout_margins.borrow_mut();
        let mut grid_tracks = self.layout_grid_tracks.borrow_mut();
        let mut scroll_sizes = self.layout_scroll_sizes.borrow_mut();
        bounds.clear();
        margins.clear();
        grid_tracks.clear();
        scroll_sizes.clear();
        f(
            &mut bounds,
            &mut margins,
            &mut grid_tracks,
            &mut scroll_sizes,
        );
    }

    /// Publishes resolved grid track lists for CSSOM `getComputedStyle`.
    pub fn set_layout_grid_tracks(&self, tracks: std::collections::HashMap<u32, (String, String)>) {
        *self.layout_grid_tracks.borrow_mut() = tracks;
    }

    /// Publishes scrollable extents for CSSOM `scrollWidth` / `scrollHeight`.
    pub fn set_layout_scroll_sizes(&self, sizes: std::collections::HashMap<u32, [f32; 2]>) {
        *self.layout_scroll_sizes.borrow_mut() = sizes;
    }

    /// Returns the current viewport scroll offset `(scroll_x, scroll_y)`.
    pub fn viewport_scroll(&self) -> (f32, f32) {
        *self.viewport_scroll.borrow()
    }

    /// Updates external `<link rel="stylesheet">` stylesheets exposed to `getComputedStyle`.
    pub fn set_external_stylesheets(&self, sheets: Vec<mango_css::parser::Stylesheet>) {
        *self.external_stylesheets.borrow_mut() = sheets;
        *self.cached_stylesheets.borrow_mut() = None;
    }

    /// Publishes live CSS `@keyframes` animation snapshots from `BrowserChrome::anim_state`.
    pub fn set_css_animations(&self, snaps: &[mango_css::CssAnimationSnapshot]) {
        let mut guard = self.css_animations.0.borrow_mut();
        guard.snapshots.clear();
        for s in snaps {
            guard
                .snapshots
                .entry(s.node_id)
                .or_default()
                .push(s.clone());
        }
    }

    /// Publishes known CSS `@keyframes` rule names for DOM `getAnimations()` discovery.
    pub fn set_css_keyframe_names(&self, names: std::collections::HashSet<String>) {
        self.css_animations.0.borrow_mut().keyframe_names = names;
    }

    /// Returns `true` if script has queried CSS animations (e.g. `element.getAnimations()`),
    /// meaning JS-side animation objects need per-frame sync.
    pub fn has_css_animation_watchers(&self) -> bool {
        self.css_animations.0.borrow().has_js_observers
    }

    /// Sets an on-demand layout provider callback that is invoked automatically
    /// when measurement APIs query geometry while the DOM/style tree is dirty.
    pub fn set_layout_callback<F>(&self, cb: F)
    where
        F: Fn(&Document, f32, f32) -> std::collections::HashMap<u32, [f32; 4]> + 'static,
    {
        *self.layout_callback.borrow_mut() = Some(Box::new(cb));
    }

    /// Sets an on-demand layout provider updating both box bounds and used margins.
    pub fn set_layout_with_margins_callback<F>(&self, cb: F)
    where
        F: Fn(
                &Document,
                f32,
                f32,
            ) -> (
                std::collections::HashMap<u32, [f32; 4]>,
                std::collections::HashMap<u32, [f32; 4]>,
            ) + 'static,
    {
        *self.layout_margins_callback.borrow_mut() = Some(Box::new(cb));
    }

    /// Sets an on-demand layout provider updating bounds, margins, grid tracks, and scroll sizes.
    pub fn set_layout_full_callback<F>(&self, cb: F)
    where
        F: Fn(
                &Document,
                f32,
                f32,
            ) -> (
                std::collections::HashMap<u32, [f32; 4]>,
                std::collections::HashMap<u32, [f32; 4]>,
                std::collections::HashMap<u32, (String, String)>,
                std::collections::HashMap<u32, [f32; 2]>,
            ) + 'static,
    {
        *self.layout_full_callback.borrow_mut() = Some(Box::new(cb));
    }

    /// Sets an on-demand hit-test provider callback invoked when `document.elementFromPoint`
    /// queries the layout tree.
    pub fn set_hit_test_callback<F>(&self, cb: F)
    where
        F: Fn(&Document, f32, f32) -> Option<u32> + 'static,
    {
        *self.hit_test_callback.borrow_mut() = Some(Box::new(cb));
    }

    /// Sets cross-origin isolation status directly on the runtime.
    pub fn set_cross_origin_isolated(&mut self, isolated: bool) {
        let mut state = self.op_state.borrow_mut();
        if let Some(coi) = state.try_borrow_mut::<crate::ops::web::CrossOriginIsolationState>() {
            coi.0 = isolated;
        } else {
            state.put(crate::ops::web::CrossOriginIsolationState(isolated));
        }
    }

    /// Configures Cross-Origin-Opener-Policy (COOP) and Cross-Origin-Embedder-Policy (COEP)
    /// headers, updating `crossOriginIsolated` per the HTML specification.
    pub fn set_cross_origin_isolation_headers(&mut self, coop: &str, coep: &str) {
        let coop_ok = coop.trim() == "same-origin";
        let coep_trimmed = coep.trim();
        let coep_ok = coep_trimmed == "require-corp" || coep_trimmed == "credentialless";
        self.set_cross_origin_isolated(coop_ok && coep_ok);
    }

    /// Returns whether the JavaScript environment is currently cross-origin isolated.
    pub fn is_cross_origin_isolated(&mut self) -> bool {
        let state = self.op_state.borrow();
        state
            .try_borrow::<crate::ops::web::CrossOriginIsolationState>()
            .is_some_and(|coi| coi.0)
    }

    /// Returns true if the DOM has been mutated since the last check.
    pub fn is_dom_dirty(&self) -> bool {
        *self.dom_dirty.borrow()
    }

    /// Returns and clears the host relayout flag (set whenever DOM mutations occur,
    /// even if temporary measurement queries already consumed `dom_dirty`).
    pub fn take_host_relayout_needed(&self) -> bool {
        let dirty = *self.dom_dirty.borrow();
        let flag = std::mem::replace(&mut *self.host_relayout_needed.borrow_mut(), false);
        dirty || flag
    }

    /// Clears the DOM dirty flag.
    pub fn clear_dom_dirty(&self) {
        *self.dom_dirty.borrow_mut() = false;
        *self.cached_stylesheets.borrow_mut() = None;
    }

    /// Returns console messages captured since the last drain.
    pub fn drain_console_messages(&self) -> Vec<ConsoleMessage> {
        let mut buf = self.console_buffer.borrow_mut();
        let messages = buf.clone();
        buf.clear();
        messages
    }

    /// Drains and returns all captured console messages.
    pub fn take_console_messages(&self) -> Vec<crate::console::ConsoleMessage> {
        std::mem::take(&mut *self.console_buffer.borrow_mut())
    }

    /// Returns any status text set by `alert()` or similar.
    pub fn take_status_text(&self) -> Option<String> {
        let mut st = self.status_text.borrow_mut();
        if st.is_empty() {
            None
        } else {
            let text = st.clone();
            st.clear();
            Some(text)
        }
    }

    /// Returns a clone of the current DOM document.
    ///
    /// Prefer [`document_ref()`] when you only need read access to avoid an O(N) deep clone.
    #[deprecated(
        since = "0.2.0",
        note = "Prefer document_ref() for read-only access or document_ref().clone() if ownership is strictly required"
    )]
    pub fn document_snapshot(&self) -> Document {
        self.document.borrow().clone()
    }

    /// Returns a borrowed reference to the current DOM document.
    /// This avoids the O(n) clone of `document_snapshot()` and should be
    /// preferred for read-only access (e.g., querying attributes, text content).
    pub fn document_ref(&self) -> std::cell::Ref<'_, Document> {
        self.document.borrow()
    }

    /// Returns a mutable borrowed reference to the current DOM document.
    pub fn document_mut(&mut self) -> std::cell::RefMut<'_, Document> {
        self.document.borrow_mut()
    }

    /// Takes the set of dirty nodes tracked by the DOM document and clears the DOM dirty flag.
    pub fn take_dirty_nodes(&mut self) -> std::collections::HashSet<mango_html::dom::NodeId> {
        self.clear_dom_dirty();
        self.document.borrow_mut().take_dirty_nodes()
    }

    /// Sets or clears the active target fragment identifier for `:target` CSS selector matching.
    pub fn set_target_id(&mut self, target_id: Option<String>) {
        self.document.borrow_mut().set_target_id(target_id);
        *self.dom_dirty.borrow_mut() = true;
    }

    /// Takes any pending navigation URL requested by `location.href = ...`.
    pub fn take_pending_navigation(&mut self) -> Option<String> {
        self.pending_nav.borrow_mut().take()
    }

    /// Takes any pending window open request triggered by `window.open(url, target, features)`.
    pub fn take_pending_open_window(&mut self) -> Option<web_apis::PendingWindowOpen> {
        self.pending_open.borrow_mut().take()
    }

    /// Takes any pending scroll request triggered by `scrollIntoView()` or `window.scrollTo()`.
    pub fn take_pending_scroll(&mut self) -> Option<web_apis::PendingScroll> {
        self.pending_scroll.borrow_mut().take()
    }

    /// Updates the window scroll coordinates in the JavaScript runtime.
    pub fn set_window_scroll(&mut self, x: f32, y: f32) {
        let code = format!(
            "if (typeof _setWinScroll === 'function') _setWinScroll({}, {}, true);",
            x, y
        );
        let _ = self.execute_script(&code);
    }

    /// Sets an attribute on a node by NodeId and marks DOM as dirty.
    pub fn set_node_attribute(
        &mut self,
        node_id: mango_html::dom::NodeId,
        name: &str,
        value: &str,
    ) {
        let mut doc = self.document.borrow_mut();
        doc.set_attribute(node_id, name, value);
        *self.dom_dirty.borrow_mut() = true;
    }

    /// Removes an attribute from a node by NodeId and marks DOM as dirty.
    pub fn remove_node_attribute(&mut self, node_id: mango_html::dom::NodeId, name: &str) {
        let mut doc = self.document.borrow_mut();
        doc.remove_attribute(node_id, name);
        *self.dom_dirty.borrow_mut() = true;
    }

    /// Gets an attribute value from a node by NodeId.
    pub fn get_node_attribute(
        &self,
        node_id: mango_html::dom::NodeId,
        name: &str,
    ) -> Option<String> {
        let doc = self.document.borrow();
        doc.get(node_id).and_then(|node| {
            if let mango_html::dom::NodeData::Element(elem) = &node.data {
                elem.get_attribute(name).map(|s| s.to_string())
            } else {
                None
            }
        })
    }
}
