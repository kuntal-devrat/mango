//! Layer tree management, tile rasterization, and damage invalidation.

use mango_core::{Color, Rect};

use super::super::BrowserChrome;
use crate::chrome_ui::*;

impl BrowserChrome {
    /// Updates the layer tree with the latest chrome and page display lists,
    /// driving incremental tile rasterization and damage repair.
    pub fn update_layers(&mut self, (width, height): (u32, u32)) -> bool {
        if self.width != width || self.height != height {
            self.resize(width, height);
        }
        self.frame_counter = self.frame_counter.wrapping_add(1);
        let w = width as f32;
        let h = height as f32;
        let content_x = if self.sidebar_expanded {
            SIDEBAR_WIDTH
        } else {
            0.0
        };
        let content_y = HEADER_HEIGHT + 1.0;
        let content_w = (w - content_x).max(10.0);
        let content_h = (h - HEADER_HEIGHT - STATUS_BAR_HEIGHT - 1.0).max(10.0);
        let scroll_h = self.scrollable_height();
        let chrome_dl = self.build_chrome_display_list((width, height));

        // 1. Page Content Layer (unscrolled coordinates, tiled)
        self.layer_tree.page_layer.bounds = Rect::new(content_x, content_y, content_w, content_h);
        self.layer_tree.page_layer.scroll_offset = (0.0, self.scroll_y);

        if self.page_dirty || self.layer_tree.page_layer.display_list.is_empty() {
            if self.page_display_list.is_empty()
                && let Some(root) = &self.root_box
            {
                mango_layout::display_list::build_display_list_with_scroll_into(
                    root,
                    0.0,
                    0.0,
                    &mut self.page_display_list,
                );
            }

            let diff = self
                .layer_tree
                .page_layer
                .display_list
                .diff(&self.page_display_list);
            if diff.has_changes() || self.layer_tree.page_layer.display_list.is_empty() {
                self.layer_tree
                    .page_layer
                    .display_list
                    .clone_from(&self.page_display_list);
                if let Some(damage) = diff.damage_rect() {
                    self.layer_tree.page_layer.invalidate_rect(damage);
                } else {
                    self.layer_tree.page_layer.invalidate_all();
                }
            }
            self.page_dirty = false;
        }

        if let Some(grid) = &mut self.layer_tree.page_layer.tile_grid {
            grid.update_content_size(content_w.max(w), scroll_h.max(content_h));
        }

        // 2. Chrome UI Layer
        if self.layer_tree.chrome_layer.display_list != chrome_dl {
            self.layer_tree.chrome_layer.display_list = chrome_dl;
            self.layer_tree.chrome_layer.invalidate_all();
        }

        // 3. Scrollbar Overlay Layer (isolated from Chrome)
        if let Some((scrollbar_bounds, scrollbar_dl)) =
            self.build_scrollbar_display_list((width, height))
        {
            let needs_new_layer = match &self.layer_tree.overlay_layer {
                Some(overlay) => overlay.bounds != scrollbar_bounds,
                None => true,
            };
            if needs_new_layer {
                let mut layer = mango_render::layer::RenderLayer::new_overlay(scrollbar_bounds);
                layer.display_list = scrollbar_dl;
                layer.invalidate_all();
                self.layer_tree.overlay_layer = Some(layer);
            } else if let Some(overlay) = &mut self.layer_tree.overlay_layer {
                if overlay.display_list != scrollbar_dl {
                    overlay.display_list = scrollbar_dl;
                    overlay.invalidate_all();
                }
            }
        } else {
            self.layer_tree.overlay_layer = None;
        }

        // 4. Rasterize dirty regions
        self.layer_tree
            .chrome_layer
            .rasterize_if_dirty(Color::TRANSPARENT, self.frame_counter);
        if let Some(overlay) = &mut self.layer_tree.overlay_layer {
            overlay.rasterize_if_dirty(Color::TRANSPARENT, self.frame_counter);
        }
        for promoted in &mut self.layer_tree.promoted_layers {
            promoted.rasterize_if_dirty(Color::TRANSPARENT, self.frame_counter);
        }
        let raster_pending = self
            .layer_tree
            .page_layer
            .rasterize_if_dirty(self.canvas_bg, self.frame_counter);

        // 4. Stale tile eviction
        if let Some(grid) = &mut self.layer_tree.page_layer.tile_grid {
            grid.prune_unused_tiles(self.frame_counter, 300);
        }
        raster_pending
    }

    /// Marks a specific rectangle in the page content area as damaged.
    pub fn invalidate_page_rect(&mut self, rect: Rect) {
        self.layer_tree.page_layer.invalidate_rect(rect);
    }

    /// Marks a specific rectangle in the chrome area as damaged.
    pub fn invalidate_chrome_rect(&mut self, rect: Rect) {
        self.layer_tree.chrome_layer.invalidate_rect(rect);
    }
}
