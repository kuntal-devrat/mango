//! Tab management, lifecycle, and WebContents state preservation.

use super::BrowserChrome;
use super::welcome::welcome_page_html;
use crate::tab::Tab;

impl BrowserChrome {
    pub fn active_tab(&self) -> Option<&Tab> {
        self.tabs.get(self.active_tab_idx)
    }

    pub fn active_tab_mut(&mut self) -> Option<&mut Tab> {
        self.tabs.get_mut(self.active_tab_idx)
    }

    pub fn tab_count(&self) -> usize {
        self.tabs.len()
    }

    pub fn active_tab_index(&self) -> usize {
        self.active_tab_idx
    }

    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    pub fn tabs_mut(&mut self) -> &mut [Tab] {
        &mut self.tabs
    }

    /// Saves the active tab's WebContents (DOM tree, JS runtime, scroll, form state) into `self.tabs`.
    pub fn save_active_tab_state(&mut self) {
        self.resource_scheduler.set_visible(false);
        // The self-referential stylesheet index is page-local and is rebuilt
        // when the tab is restored; never leave it pointing at moved fields.
        self.style_index_cache = None;
        self.style_index_version = u64::MAX;
        self.style_index_viewport = (0, 0);
        self.styled_tree_cache = None;
        self.styled_tree_dom_version = u64::MAX;
        self.styled_tree_structure_version = u64::MAX;
        self.styled_tree_style_version = u64::MAX;
        self.styled_tree_viewport = (0, 0);
        if let Some(ref renderer) = self.renderer_actor {
            renderer.set_visibility(false);
        }
        if let Some(tab) = self.tabs.get_mut(self.active_tab_idx) {
            tab.url = self.address_text.clone();
            tab.title = self.page_title.clone();
            tab.scroll_y = self.scroll_y;
            tab.scroll_y_f64 = self.scroll_y_f64;
            tab.contents = Some(crate::tab::TabWebContents {
                current_html: std::mem::take(&mut self.current_html),
                cached_document: self.cached_document.take(),
                base_url: self.base_url.take(),
                cached_stylesheets: std::mem::take(&mut self.cached_stylesheets),
                root_box: self.root_box.take(),
                styled_tree_cache: self.styled_tree_cache.take(),
                js_runtime: self.js_runtime.take(),
                style_snapshot: std::mem::take(&mut self.style_snapshot),
                focused_control: self.focused_control.take(),
                page_display_list: std::mem::take(&mut self.page_display_list),
                display_list_cache: std::mem::replace(
                    &mut *self
                        .display_list_cache
                        .lock()
                        .unwrap_or_else(|e| e.into_inner()),
                    mango_layout::display_list::DisplayListCache::new(),
                ),
                image_rx: self.image_rx.take(),
                resource_scheduler: std::mem::take(&mut self.resource_scheduler),
                has_active_animations: self.anim_state.is_animating(),
                canvas_bg: self.canvas_bg,
                engine: None,
                renderer_actor: self.renderer_actor.take(),
                renderer_generation: self.renderer_generation,
                preloaded_scripts: Vec::new(),
            });
        }
    }

    /// Restores the active tab's WebContents from `self.tabs[self.active_tab_idx]`.
    pub fn restore_active_tab_state(&mut self) {
        self.resource_scheduler.set_visible(true);
        let vp_width = self.content_width();
        let vp_height = self.content_height();
        if let Some(tab) = self.tabs.get_mut(self.active_tab_idx) {
            self.is_loading = tab.loading;
            self.address_text = tab.url.clone();
            self.cursor_pos = self.address_text.len();
            self.page_title = tab.title.clone();
            self.scroll_y = tab.scroll_y;
            self.scroll_y_f64 = tab.scroll_y_f64;
            if let Some(contents) = tab.contents.take() {
                self.current_html = contents.current_html;
                self.cached_document = contents.cached_document;
                self.base_url = contents.base_url;
                self.cached_stylesheets = contents.cached_stylesheets;
                self.style_index_cache = None;
                self.style_index_version = u64::MAX;
                self.style_index_viewport = (0, 0);
                self.styled_tree_cache = contents.styled_tree_cache;
                self.styled_tree_dom_version = u64::MAX;
                self.styled_tree_structure_version = u64::MAX;
                self.styled_tree_style_version = u64::MAX;
                self.styled_tree_viewport = (0, 0);
                self.root_box = contents.root_box;
                self.js_runtime = contents.js_runtime;
                self.style_snapshot = contents.style_snapshot;
                self.focused_control = contents.focused_control;
                self.page_display_list = contents.page_display_list;
                self.display_list_cache = std::sync::Mutex::new(contents.display_list_cache);
                self.image_rx = contents.image_rx;
                self.resource_scheduler = contents.resource_scheduler;
                self.resource_scheduler.set_visible(true);
                self.canvas_bg = contents.canvas_bg;
                self.renderer_generation = contents.renderer_generation;
                if let Some(ref actor) = contents.renderer_actor {
                    actor.set_visibility(true);
                }
                self.renderer_actor = contents.renderer_actor;
                if self.async_navigation
                    && self.renderer_actor.is_none()
                    && let Some(ref doc) = self.cached_document
                {
                    let next_gen = self.renderer_generation.wrapping_add(1);
                    self.renderer_generation = next_gen;
                    let session_storage = tab.session_storage.clone();
                    let payload = crate::renderer_actor::LoadDocumentPayload {
                        url: self.address_text.clone(),
                        doc: doc.clone(),
                        html: self.current_html.clone(),
                        stylesheets: self.cached_stylesheets.clone(),
                        preloaded_scripts: contents.preloaded_scripts,
                        viewport_width: vp_width,
                        viewport_height: vp_height,
                        base_url: self.base_url.clone(),
                        generation: next_gen,
                        local_storage: self.local_storage.clone(),
                        session_storage,
                        cookie_jar: self.cookie_jar.clone(),
                        cache: Some(self.loader.cache_arc()),
                    };
                    let renderer = crate::renderer_actor::RendererActorHandle::spawn(
                        100 + self.active_tab_idx as u32,
                    );
                    renderer.load_document(payload);
                    self.renderer_actor = Some(renderer);
                } else if self.root_box.is_none()
                    && (self.cached_document.is_some() || !self.current_html.is_empty())
                {
                    self.relayout();
                } else {
                    self.cached_scrollable_height =
                        crate::scroll::compute_scrollable_height(self.root_box.as_ref());
                }
                self.page_dirty = true;
                self.layer_tree.page_layer.invalidate_all();
                self.status_text = format!("Tab: {}", self.page_title);
                return;
            }
        }
        if let Some(tab) = self.tabs.get(self.active_tab_idx) {
            if tab.url == "about:welcome" || tab.url.is_empty() {
                self.load_html_internal(welcome_page_html(), "about:welcome".to_string(), false);
                return;
            }
        }
        self.navigate_to_address(false);
    }

    /// Reloads the current page.
    pub fn reload(&mut self) {
        self.navigate_to_address(false);
    }

    /// Creates a new tab navigating to about:welcome.
    pub fn new_tab(&mut self) {
        self.save_active_tab_state();
        let new_tab = Tab::with_url_and_title("about:welcome", "New Tab");
        self.tabs.push(new_tab);
        self.active_tab_idx = self.tabs.len() - 1;
        self.is_loading = false;
        self.address_text = "about:welcome".to_string();
        self.cursor_pos = self.address_text.len();
        self.scroll_y = 0.0;
        self.scroll_y_f64 = 0.0;
        self.load_html_internal(welcome_page_html(), "about:welcome".to_string(), false);
    }

    /// Creates a new active tab and navigates to the specified URL (e.g. for target="_blank" links).
    pub fn new_tab_and_navigate(&mut self, url: &str) {
        self.save_active_tab_state();
        let new_tab = Tab::with_url_and_title(url, "Loading...");
        self.tabs.push(new_tab);
        self.active_tab_idx = self.tabs.len() - 1;
        self.is_loading = false;
        self.address_text = url.to_string();
        self.cursor_pos = self.address_text.len();
        self.scroll_y = 0.0;
        self.scroll_y_f64 = 0.0;
        self.navigate(url);
    }

    /// Creates a new background tab without switching focus (e.g. for middle-click on links).
    pub fn new_background_tab(&mut self, url: &str) {
        let new_tab = Tab::with_url_and_title(url, url);
        self.tabs.push(new_tab);
        self.page_dirty = true;
        self.status_text = format!("Opened tab in background: {}", url);
    }

    /// Closes the specified tab.
    pub fn close_tab(&mut self, idx: usize) {
        if self.tabs.len() <= 1 {
            // If only one tab remains, reset it to welcome page
            self.navigate("about:welcome");
            return;
        }

        let closing_active = self.active_tab_idx == idx;
        if let Some(contents) = self.tabs.get(idx).and_then(|t| t.contents.as_ref())
            && let Some(doc) = &contents.cached_document
        {
            mango_render::remove_canvases_for_document(doc.id());
        }
        if closing_active {
            if let Some(mut actor) = self.renderer_actor.take() {
                actor.shutdown();
            }
            if let Some(mut doc) = self.cached_document.take() {
                mango_render::remove_canvases_for_document(doc.id());
                doc.purge();
            }
            if let Some(rt) = &self.js_runtime {
                mango_render::remove_canvases_for_document(rt.document_ref().id());
            }
            self.root_box = None;
            if let Some(mut rt) = self.js_runtime.take() {
                rt.gc();
            }
            self.page_display_list = mango_paint::DisplayList::new();
            self.layer_tree.clear_page_tiles();
            self.display_list_cache
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clear();
            self.cached_stylesheets.clear();
            self.style_snapshot.clear();
            self.image_rx = None;
        }
        // Navigation results carry tab indices. Removing a tab shifts every
        // later index, so abandon in-flight navigations for shifted tabs and
        // clear their spinners rather than leaving them permanently loading.
        for shifted in idx..self.tabs.len() {
            self.nav_actor.cancel_tab(shifted);
            if let Some(tab) = self.tabs.get_mut(shifted) {
                tab.loading = false;
            }
        }
        let mut closed_tab = self.tabs.remove(idx);
        if let Some(mut contents) = closed_tab.contents.take() {
            contents.purge();
        }
        closed_tab.clear_history();
        if self.active_tab_idx >= self.tabs.len() || closing_active {
            self.active_tab_idx = self.active_tab_idx.min(self.tabs.len() - 1);
            self.restore_active_tab_state();
        } else if self.active_tab_idx > idx {
            self.active_tab_idx -= 1;
        }
        self.is_loading = self
            .tabs
            .get(self.active_tab_idx)
            .map(|tab| tab.loading)
            .unwrap_or(false);

        if self.tabs.is_empty() {
            mango_render::prune_web_fonts();
            mango_render::prune_image_caches();
        } else {
            mango_render::trim_transient_caches_after_navigation();
        }
        crate::trim_memory();
    }

    /// Closes the currently active tab.
    pub fn close_active_tab(&mut self) {
        self.close_tab(self.active_tab_idx);
    }

    /// Switches active tab to the given index.
    pub fn switch_tab(&mut self, idx: usize) {
        if idx < self.tabs.len() && idx != self.active_tab_idx {
            self.save_active_tab_state();
            self.active_tab_idx = idx;
            self.restore_active_tab_state();
        }
    }

    /// Switches to the next tab (Ctrl+Tab).
    pub fn next_tab(&mut self) {
        if self.tabs.len() > 1 {
            let next_idx = (self.active_tab_idx + 1) % self.tabs.len();
            self.switch_tab(next_idx);
        }
    }
}

impl BrowserChrome {
    /// Sets loading state for a specific tab and keeps the active-tab mirror
    /// (`self.is_loading`) in sync.
    pub(crate) fn set_tab_loading(&mut self, tab_id: usize, loading: bool) {
        if let Some(tab) = self.tabs.get_mut(tab_id) {
            tab.loading = loading;
        }
        if tab_id == self.active_tab_idx {
            self.is_loading = loading;
        }
    }
}
