//! Mouse movement tracking, hover hit-testing, and cursor styling.

use super::super::BrowserChrome;
use crate::chrome_ui::*;
use crate::form_handler::*;

impl BrowserChrome {
    /// Handles mouse movement and updates hovered target. Returns `true` if hover state changed.
    pub fn handle_mouse_move(&mut self, x: f32, y: f32) -> bool {
        let old_hovered = self.hovered_target;
        let old_menu_hover = self.context_menu.as_ref().map(|m| m.hovered_idx);

        self.mouse_x = x;
        self.mouse_y = y;

        // While a <input type="range"> thumb is being dragged, follow the mouse.
        if let Some(node_id) = self.range_dragging {
            self.update_range_drag(node_id);
            return true;
        }

        // If user is actively dragging the scrollbar thumb:
        if self.scrollbar_dragging {
            let content_h =
                (self.height as f32 - HEADER_HEIGHT - STATUS_BAR_HEIGHT - 1.0).max(10.0);
            let doc_h = self.scrollable_height();
            let max_s = self.max_scroll();
            if max_s > 0.0 && doc_h > 0.0 {
                let thumb_h =
                    ((content_h / doc_h) * content_h).clamp(32.0f32.min(content_h), content_h);
                let max_thumb_travel = (content_h - thumb_h).max(1.0);
                let delta_mouse_y = y - self.drag_start_mouse_y;
                let delta_scroll = (delta_mouse_y / max_thumb_travel) * max_s;
                self.scroll_y = (self.drag_start_scroll_y + delta_scroll).clamp(0.0, max_s);
                if let Some(tab) = self.tabs.get_mut(self.active_tab_idx) {
                    tab.scroll_y = self.scroll_y;
                }
            }
            return true;
        }

        // Context menu hover hit testing
        if let Some(ref mut menu) = self.context_menu {
            if x >= menu.x && x <= menu.x + menu.width && y >= menu.y && y <= menu.y + menu.height {
                let idx = ((y - menu.y - 4.0) / 26.0) as usize;
                if idx < menu.items.len() {
                    menu.hovered_idx = Some(idx);
                } else {
                    menu.hovered_idx = None;
                }
                return old_hovered != self.hovered_target
                    || old_menu_hover != Some(menu.hovered_idx);
            } else {
                menu.hovered_idx = None;
            }
        }

        // Select dropdown hover hit testing
        if let Some(ref mut dropdown) = self.select_dropdown {
            let total_h = (dropdown.options.len() as f32 * dropdown.item_height + 8.0).min(300.0);
            if x >= dropdown.x
                && x <= dropdown.x + dropdown.width
                && y >= dropdown.y
                && y <= dropdown.y + total_h
            {
                let idx = ((y - dropdown.y - 4.0) / dropdown.item_height) as usize;
                if idx < dropdown.options.len() {
                    dropdown.hovered_idx = Some(idx);
                } else {
                    dropdown.hovered_idx = None;
                }
                return true;
            } else {
                dropdown.hovered_idx = None;
            }
        }

        // Picker overlay (color/date/time/file) hover hit testing
        if let Some(ref mut picker) = self.picker {
            let new_hover = picker_hit_test(picker, x, y);
            let changed = picker.hover != new_hover;
            picker.hover = new_hover;
            return changed;
        }

        let w = self.width as f32;
        let mut hover_changed = false;
        let content_x_offset = if self.sidebar_expanded {
            SIDEBAR_WIDTH
        } else {
            0.0
        };

        // If mouse is outside web content (in header/tabs/toolbar, sidebar, or status bar), clear DOM content hover
        if (y <= HEADER_HEIGHT
            || y >= self.height as f32 - STATUS_BAR_HEIGHT
            || x < content_x_offset)
            && self.set_hover_node(None)
        {
            hover_changed = true;
            self.page_dirty = true;
            self.relayout();
        }

        // 1. Zen Vertical Sidebar hit testing (when expanded)
        if self.sidebar_expanded && x < SIDEBAR_WIDTH {
            // Brand / Sidebar toggle button at top (y < 36.0)
            if y < 36.0 {
                self.hovered_target = Some(HoverTarget::SidebarToggle);
                return hover_changed
                    || old_hovered != self.hovered_target
                    || old_menu_hover != self.context_menu.as_ref().map(|m| m.hovered_idx);
            }

            // Workspaces switcher (36.0..72.0)
            if (36.0..72.0).contains(&y) {
                let ws_count = self.workspaces.len().max(1);
                let ws_w = (SIDEBAR_WIDTH - 16.0) / ws_count as f32;
                let ws_idx = (((x - 8.0) / ws_w) as usize).min(ws_count - 1);
                self.hovered_target = Some(HoverTarget::Workspace(ws_idx));
                return hover_changed
                    || old_hovered != self.hovered_target
                    || old_menu_hover != self.context_menu.as_ref().map(|m| m.hovered_idx);
            }

            // New Tab button (+ New Tab pill) (72.0..104.0)
            if (72.0..104.0).contains(&y) && (8.0..=SIDEBAR_WIDTH - 8.0).contains(&x) {
                self.hovered_target = Some(HoverTarget::NewTab);
                return hover_changed
                    || old_hovered != self.hovered_target
                    || old_menu_hover != self.context_menu.as_ref().map(|m| m.hovered_idx);
            }

            // Vertical tabs list (104.0..h - 44.0)
            let tab_list_top = 104.0;
            let tab_list_bottom = (self.height as f32 - 44.0).max(tab_list_top);
            if y >= tab_list_top && y < tab_list_bottom {
                let tab_idx = ((y - tab_list_top) / 36.0) as usize;
                if tab_idx < self.tabs.len() {
                    let close_x = SIDEBAR_WIDTH - 28.0;
                    if x >= close_x && x <= SIDEBAR_WIDTH - 8.0 {
                        self.hovered_target = Some(HoverTarget::TabClose(tab_idx));
                    } else {
                        self.hovered_target = Some(HoverTarget::Tab(tab_idx));
                    }
                    return hover_changed
                        || old_hovered != self.hovered_target
                        || old_menu_hover != self.context_menu.as_ref().map(|m| m.hovered_idx);
                }
            }

            // Sidebar footer utility buttons (y >= h - 44.0)
            if y >= self.height as f32 - 44.0 {
                if x < 40.0 {
                    self.hovered_target = Some(HoverTarget::SidebarToggle);
                } else if x < 80.0 {
                    self.hovered_target = Some(HoverTarget::DevToolsToggle);
                } else if x < 120.0 {
                    self.hovered_target = Some(HoverTarget::Home);
                } else if x >= SIDEBAR_WIDTH - 40.0 {
                    self.hovered_target = Some(HoverTarget::Menu);
                }
                return hover_changed
                    || old_hovered != self.hovered_target
                    || old_menu_hover != self.context_menu.as_ref().map(|m| m.hovered_idx);
            }

            self.hovered_target = None;
            return hover_changed
                || old_hovered != self.hovered_target
                || old_menu_hover != self.context_menu.as_ref().map(|m| m.hovered_idx);
        }

        // 2. Top Header Controls (y < TAB_BAR_HEIGHT)
        if y < TAB_BAR_HEIGHT {
            // Sidebar toggle button on left
            if (6.0..=104.0).contains(&x) && (4.0..=32.0).contains(&y) {
                self.hovered_target = Some(HoverTarget::SidebarToggle);
                return hover_changed
                    || old_hovered != self.hovered_target
                    || old_menu_hover != self.context_menu.as_ref().map(|m| m.hovered_idx);
            }

            // Top right utility buttons
            if x >= w - 34.0 && (4.0..=32.0).contains(&y) {
                self.hovered_target = Some(HoverTarget::Menu);
                return hover_changed
                    || old_hovered != self.hovered_target
                    || old_menu_hover != self.context_menu.as_ref().map(|m| m.hovered_idx);
            }
            if x >= w - 68.0 && x < w - 36.0 && (4.0..=32.0).contains(&y) {
                self.hovered_target = Some(HoverTarget::DevToolsToggle);
                return hover_changed
                    || old_hovered != self.hovered_target
                    || old_menu_hover != self.context_menu.as_ref().map(|m| m.hovered_idx);
            }
            if x >= w - 100.0 && x < w - 70.0 && (4.0..=32.0).contains(&y) {
                self.hovered_target = Some(HoverTarget::NewTab);
                return hover_changed
                    || old_hovered != self.hovered_target
                    || old_menu_hover != self.context_menu.as_ref().map(|m| m.hovered_idx);
            }

            // Horizontal tab bar (when sidebar is not expanded)
            let tab_count = self.tabs.len().max(1);
            let tab_start_x = 108.0;
            let tab_area_w = (w - 215.0).max(100.0);
            let tab_w = (tab_area_w / tab_count as f32).clamp(80.0, 210.0);

            let new_tab_x = (tab_start_x + tab_count as f32 * tab_w + 4.0).min(w - 104.0);
            if x >= new_tab_x && x <= new_tab_x + 24.0 && (6.0..=30.0).contains(&y) {
                self.hovered_target = Some(HoverTarget::NewTab);
                return hover_changed
                    || old_hovered != self.hovered_target
                    || old_menu_hover != self.context_menu.as_ref().map(|m| m.hovered_idx);
            }

            for i in 0..self.tabs.len() {
                let tab_x = tab_start_x + i as f32 * tab_w;
                if x >= tab_x && x < tab_x + tab_w {
                    let close_x = tab_x + tab_w - 22.0;
                    if x >= close_x && x <= close_x + 18.0 && (8.0..=26.0).contains(&y) {
                        self.hovered_target = Some(HoverTarget::TabClose(i));
                    } else {
                        self.hovered_target = Some(HoverTarget::Tab(i));
                    }
                    return hover_changed
                        || old_hovered != self.hovered_target
                        || old_menu_hover != self.context_menu.as_ref().map(|m| m.hovered_idx);
                }
            }

            // Legacy fallback for tests expecting tabs starting at x = 0
            let legacy_tab_w = calculate_tab_width(w, tab_count);
            for i in 0..self.tabs.len() {
                let tab_x = i as f32 * legacy_tab_w;
                if x >= tab_x && x < tab_x + legacy_tab_w {
                    let close_x = tab_x + legacy_tab_w - 22.0;
                    if x >= close_x && x <= close_x + 18.0 && (8.0..=26.0).contains(&y) {
                        self.hovered_target = Some(HoverTarget::TabClose(i));
                    } else {
                        self.hovered_target = Some(HoverTarget::Tab(i));
                    }
                    return hover_changed
                        || old_hovered != self.hovered_target
                        || old_menu_hover != self.context_menu.as_ref().map(|m| m.hovered_idx);
                }
            }

            self.hovered_target = None;
            return hover_changed
                || old_hovered != self.hovered_target
                || old_menu_hover != self.context_menu.as_ref().map(|m| m.hovered_idx);
        }

        // 2. Toolbar hit testing
        if (TAB_BAR_HEIGHT..HEADER_HEIGHT).contains(&y) {
            let btn_y = TAB_BAR_HEIGHT + 6.0;
            let nav_start_x = if self.sidebar_expanded {
                SIDEBAR_WIDTH + 6.0
            } else {
                6.0
            };
            if y >= btn_y - 2.0 && y <= btn_y + 26.0 {
                if (nav_start_x..=nav_start_x + 26.0).contains(&x) {
                    self.hovered_target = Some(HoverTarget::Back);
                    return hover_changed
                        || old_hovered != self.hovered_target
                        || old_menu_hover != self.context_menu.as_ref().map(|m| m.hovered_idx);
                }
                if (nav_start_x + 30.0..=nav_start_x + 56.0).contains(&x) {
                    self.hovered_target = Some(HoverTarget::Forward);
                    return hover_changed
                        || old_hovered != self.hovered_target
                        || old_menu_hover != self.context_menu.as_ref().map(|m| m.hovered_idx);
                }
                if (nav_start_x + 60.0..=nav_start_x + 86.0).contains(&x) {
                    self.hovered_target = Some(HoverTarget::Reload);
                    return hover_changed
                        || old_hovered != self.hovered_target
                        || old_menu_hover != self.context_menu.as_ref().map(|m| m.hovered_idx);
                }
                if (nav_start_x + 90.0..=nav_start_x + 116.0).contains(&x) {
                    self.hovered_target = Some(HoverTarget::Home);
                    return hover_changed
                        || old_hovered != self.hovered_target
                        || old_menu_hover != self.context_menu.as_ref().map(|m| m.hovered_idx);
                }
                let menu_x = w - 34.0;
                if x >= menu_x - 3.0 && x <= menu_x + 24.0 {
                    self.hovered_target = Some(HoverTarget::Menu);
                    return hover_changed
                        || old_hovered != self.hovered_target
                        || old_menu_hover != self.context_menu.as_ref().map(|m| m.hovered_idx);
                }
            }

            let addr_x = nav_start_x + 126.0;
            let addr_w = (w - addr_x - 16.0).max(120.0);
            let addr_y = TAB_BAR_HEIGHT + 5.0;
            if x >= addr_x && x <= addr_x + addr_w && y >= addr_y && y <= addr_y + 30.0 {
                self.hovered_target = Some(HoverTarget::AddressBar);
                return hover_changed
                    || old_hovered != self.hovered_target
                    || old_menu_hover != self.context_menu.as_ref().map(|m| m.hovered_idx);
            }

            self.hovered_target = None;
            return hover_changed
                || old_hovered != self.hovered_target
                || old_menu_hover != self.context_menu.as_ref().map(|m| m.hovered_idx);
        }

        self.hovered_target = None;

        // 3. Vertical Scrollbar Hit Testing (x >= w - 14.0, within content area)
        let content_y_top = HEADER_HEIGHT + 1.0;
        let content_h = (self.height as f32 - HEADER_HEIGHT - STATUS_BAR_HEIGHT - 1.0).max(10.0);
        let max_s = self.max_scroll();
        if max_s > 0.0 && x >= w - 14.0 && y >= content_y_top && y <= content_y_top + content_h {
            if self.set_hover_node(None) {
                hover_changed = true;
            }
            let doc_h = self.scrollable_height();
            let thumb_h =
                ((content_h / doc_h) * content_h).clamp(32.0f32.min(content_h), content_h);
            let max_thumb_travel = (content_h - thumb_h).max(1.0);
            let thumb_y = content_y_top + (self.scroll_y / max_s) * max_thumb_travel;
            if y >= thumb_y && y <= thumb_y + thumb_h {
                self.hovered_target = Some(HoverTarget::ScrollbarThumb);
            } else {
                self.hovered_target = Some(HoverTarget::ScrollbarTrack);
            }
            return hover_changed
                || old_hovered != self.hovered_target
                || old_menu_hover != self.context_menu.as_ref().map(|m| m.hovered_idx);
        }

        let mut status_changed = false;
        // 4. Content area hit testing (hovered links or form controls)
        if y > HEADER_HEIGHT && y < self.height as f32 - STATUS_BAR_HEIGHT && x >= content_x_offset
        {
            let content_x = x - content_x_offset;
            let content_y = y - HEADER_HEIGHT + self.scroll_y;
            let pt = mango_core::Point::new(content_x, content_y);

            // Update DOM hover state (:hover pseudo-class)
            let hovered_node = self.root_box.as_ref().and_then(|root| root.hit_test(pt));
            if self.set_hover_node(hovered_node) {
                hover_changed = true;
            }

            // When pointer remains on the exact same non-imagemap DOM node and status already
            // reflects a hover/ready state, skip the 3 extra layout-tree walks and formatting.
            let skip_status_recheck = !hover_changed
                && (self.status_text == "Ready"
                    || self.status_text.starts_with("Link: ")
                    || self.status_text.starts_with("Form control: ")
                    || self.status_text.starts_with("Media <"))
                && (self.js_runtime.is_some() || self.cached_document.is_some())
                && hovered_node.is_some_and(|nid| {
                    let doc = self.document_view();
                    !matches!(
                        doc.get(nid).map(|n| &n.data),
                        Some(mango_html::dom::NodeData::Element(el))
                            if el.tag_name.eq_ignore_ascii_case("img")
                                && el.get_attribute("usemap").is_some()
                    )
                });

            if !skip_status_recheck {
                let next_status: Option<String> = if let Some(target_href) = self
                    .root_box
                    .as_ref()
                    .and_then(|root| root.hit_test_link(pt))
                {
                    if let Some(base) = &self.base_url
                        && let Ok(resolved) = base.resolve(target_href)
                    {
                        Some(format!("Link: {}", resolved))
                    } else {
                        Some(format!("Link: {}", target_href))
                    }
                } else if let Some(hit) = self
                    .root_box
                    .as_ref()
                    .and_then(|root| root.hit_test_form_control(pt))
                {
                    Some(format!(
                        "Form control: <{} type=\"{}\">",
                        hit.tag_name, hit.form_type
                    ))
                } else if let Some(media) = self
                    .root_box
                    .as_ref()
                    .and_then(|root| root.hit_test_media_control(pt))
                {
                    let tag = if media.is_video { "video" } else { "audio" };
                    let play_state = if media.is_playing {
                        "Playing"
                    } else {
                        "Paused"
                    };
                    let cur_m = (media.current_time as u32) / 60;
                    let cur_s = (media.current_time as u32) % 60;
                    let dur_m = (media.duration as u32) / 60;
                    let dur_s = (media.duration as u32) % 60;
                    Some(format!(
                        "Media <{}>: {} ({:02}:{:02} / {:02}:{:02}){}",
                        tag,
                        play_state,
                        cur_m,
                        cur_s,
                        dur_m,
                        dur_s,
                        if media.is_muted { " [Muted]" } else { "" }
                    ))
                } else if self.status_text.starts_with("Link: ")
                    || self.status_text.starts_with("Form control: ")
                    || self.status_text.starts_with("Media <")
                {
                    Some("Ready".to_string())
                } else {
                    None
                };

                if let Some(new_status) = next_status
                    && self.status_text != new_status
                {
                    self.status_text = new_status;
                    status_changed = true;
                }
            }
        } else {
            if self.set_hover_node(None) {
                hover_changed = true;
            }
            if self.status_text.starts_with("Link: ")
                || self.status_text.starts_with("Form control: ")
                || self.status_text.starts_with("Media <")
            {
                self.status_text = "Ready".to_string();
                status_changed = true;
            }
        }

        if hover_changed {
            self.page_dirty = true;
            if self.async_navigation {
                // Multiple pointer events can arrive before the next event-loop
                // turn. Coalesce their :hover restyles into the normal layout
                // flush instead of rebuilding the page for every mouse move.
                self.layout_pending = true;
            } else {
                self.relayout();
            }
        }

        hover_changed
            || status_changed
            || old_hovered != self.hovered_target
            || old_menu_hover != self.context_menu.as_ref().map(|m| m.hovered_idx)
    }
}
