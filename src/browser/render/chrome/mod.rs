//! Browser chrome display list construction: scrollbars, tab strip, toolbar, omnibox, status bar, devtools, and find-in-page.

use mango_core::{Color, Rect};
use mango_paint::{BorderWidths, DisplayCommand, DisplayList, FontFamily, FontWeight};

use super::super::BrowserChrome;
use crate::chrome_ui::*;

impl BrowserChrome {
    /// Builds the display list for the scrollbar overlay layer.
    ///
    /// Extracted from the main chrome layer so that scrolling only invalidates and
    /// re-rasterizes this tiny 12px strip, rather than repainting the entire window's
    /// tabs, toolbar, and devtools on CPU.
    pub fn build_scrollbar_display_list(
        &self,
        (width, height): (u32, u32),
    ) -> Option<(Rect, DisplayList)> {
        if let Some(root) = &self.root_box {
            let html_box = if root
                .tag_name
                .as_deref()
                .is_some_and(|t| t.eq_ignore_ascii_case("html"))
            {
                Some(root)
            } else {
                root.children.iter().find(|c| {
                    c.tag_name
                        .as_deref()
                        .is_some_and(|t| t.eq_ignore_ascii_case("html"))
                })
            };
            let body_box = html_box.and_then(|h| {
                h.children.iter().find(|c| {
                    c.tag_name
                        .as_deref()
                        .is_some_and(|t| t.eq_ignore_ascii_case("body"))
                })
            });
            let html_overflow = html_box
                .and_then(|h| h.style.as_ref())
                .map(|s| s.overflow_y)
                .unwrap_or(mango_css::values::Overflow::Visible);
            let viewport_overflow = if html_overflow != mango_css::values::Overflow::Visible {
                html_overflow
            } else {
                body_box
                    .and_then(|b| b.style.as_ref())
                    .map(|s| s.overflow_y)
                    .unwrap_or(mango_css::values::Overflow::Visible)
            };
            if viewport_overflow == mango_css::values::Overflow::Hidden {
                return None;
            }
        }

        let max_s = self.max_scroll();
        if max_s <= 0.0 {
            return None;
        }

        let w = width as f32;
        let h = height as f32;
        let content_y = HEADER_HEIGHT + 1.0;
        let content_h = (h - HEADER_HEIGHT - STATUS_BAR_HEIGHT - 1.0).max(10.0);
        let doc_h = self.scrollable_height();

        let (scrollbar_w, custom_track, custom_thumb) = if let Some(root) = &self.root_box {
            if let Some(s) = &root.style {
                let w = match s.scrollbar_width() {
                    mango_css::values::ScrollbarWidth::None => 0.0,
                    mango_css::values::ScrollbarWidth::Thin => 8.0,
                    mango_css::values::ScrollbarWidth::Auto => 12.0,
                };
                let (track, thumb) = if let Some((c_thumb, c_track)) = s.scrollbar_color() {
                    (Some(c_track), Some(c_thumb))
                } else {
                    (None, None)
                };
                (w, track, thumb)
            } else {
                (12.0, None, None)
            }
        } else {
            (12.0, None, None)
        };

        if scrollbar_w <= 0.0 {
            return None;
        }

        let scrollbar_x = w - scrollbar_w;
        let bounds = Rect::new(scrollbar_x, content_y, scrollbar_w, content_h);

        let mut dl = DisplayList::new();

        // Track background in layer-local coordinates (0..scrollbar_w, 0..content_h)
        let track_rect = Rect::new(0.0, 0.0, scrollbar_w, content_h);
        dl.push(DisplayCommand::FillRect {
            rect: track_rect,
            color: custom_track.unwrap_or_else(|| Color::rgba(240, 240, 240, 140)),
        });

        // Thumb dimensions and local position
        let thumb_h = ((content_h / doc_h) * content_h).clamp(32.0f32.min(content_h), content_h);
        let max_thumb_travel = (content_h - thumb_h).max(1.0);
        let thumb_y_local = (self.scroll_y / max_s) * max_thumb_travel;

        let thumb_padding = 2.0f32;
        let thumb_rect = Rect::new(
            thumb_padding,
            thumb_y_local,
            (scrollbar_w - thumb_padding * 2.0).max(1.0),
            thumb_h,
        );

        let thumb_color = if let Some(ct) = custom_thumb {
            ct
        } else if self.scrollbar_dragging {
            Color::rgb(100, 100, 100)
        } else if self.hovered_target == Some(HoverTarget::ScrollbarThumb) {
            Color::rgb(140, 140, 140)
        } else {
            Color::rgb(190, 190, 190)
        };

        dl.push(DisplayCommand::FillRoundedRect {
            rect: thumb_rect,
            color: thumb_color,
            radii: [4.0, 4.0, 4.0, 4.0],
        });

        Some((bounds, dl))
    }

    /// Builds the display list for the browser chrome UI (Zen vertical sidebar,
    /// smart top navigation header, capsule omnibox, floating status pills, popups, and devtools).
    ///
    /// Scrollbars are excluded from this layer to prevent scrolling from invalidating
    /// chrome textures.
    pub fn build_chrome_display_list(&self, (width, height): (u32, u32)) -> DisplayList {
        let mut dl = DisplayList::new();
        let w = width as f32;
        let h = height as f32;
        let content_y = HEADER_HEIGHT + 1.0;
        let content_x = if self.sidebar_expanded {
            SIDEBAR_WIDTH
        } else {
            0.0
        };

        // ══════════════════════════════════════════════════════════════════════
        // ── ZEN REDESIGN: PART 1 — FLOATING CANVAS FRAME ──
        // ══════════════════════════════════════════════════════════════════════

        // Floating webview card border when sidebar is expanded
        if self.sidebar_expanded {
            dl.push(DisplayCommand::DrawBorder {
                rect: Rect::new(
                    content_x,
                    HEADER_HEIGHT,
                    w - content_x,
                    (h - HEADER_HEIGHT - STATUS_BAR_HEIGHT).max(10.0),
                ),
                widths: BorderWidths {
                    top: 1.0,
                    right: 0.0,
                    bottom: 1.0,
                    left: 1.0,
                },
                color: ZEN_FRAME_BORDER,
                radii: [0.0; 4],
            });
        }

        // ══════════════════════════════════════════════════════════════════════
        // ── ZEN REDESIGN: PART 2 — ZEN SMART TOPBAR & CAPSULE OMNIBOX ──
        // ══════════════════════════════════════════════════════════════════════

        // Header glass background strip
        dl.push(DisplayCommand::FillRect {
            rect: Rect::new(content_x, 0.0, w - content_x, HEADER_HEIGHT),
            color: TOOLBAR_BG,
        });

        // Header bottom separator line
        dl.push(DisplayCommand::DrawLine {
            x1: content_x,
            y1: HEADER_HEIGHT,
            x2: w,
            y2: HEADER_HEIGHT,
            color: Color::rgba(255, 255, 255, 20),
            thickness: 1.0,
        });

        // ── Row 1 (y = 0..TAB_BAR_HEIGHT): Zen Sidebar Toggle & Workspaces/Tabs ──
        if !self.sidebar_expanded {
            let sidebar_toggle_hovered = self.hovered_target == Some(HoverTarget::SidebarToggle);
            let sidebar_btn_w = 92.0f32;
            dl.push(DisplayCommand::FillRoundedRect {
                rect: Rect::new(7.0, 4.0, sidebar_btn_w + 2.0, 28.0),
                color: Color::rgba(255, 255, 255, 30),
                radii: [7.0; 4],
            });
            dl.push(DisplayCommand::FillRoundedRect {
                rect: Rect::new(8.0, 5.0, sidebar_btn_w, 26.0),
                color: if sidebar_toggle_hovered {
                    Color::rgba(255, 255, 255, 35)
                } else {
                    Color::rgba(255, 255, 255, 10)
                },
                radii: [6.0; 4],
            });
            dl.push(DisplayCommand::draw_text(
                "[+] Sidebar".to_string(),
                16.0,
                11.0,
                TAB_TEXT_INACTIVE,
                11.0,
                FontWeight::Bold,
                FontFamily::SansSerif,
            ));
        }

        // Top right controls: Menu (⋮), DevTools (</>), New Tab (+)
        let menu_x = w - 34.0;
        let menu_hovered = self.hovered_target == Some(HoverTarget::Menu);
        if menu_hovered {
            dl.push(DisplayCommand::FillRoundedRect {
                rect: Rect::new(menu_x - 3.0, 5.0, 26.0, 26.0),
                color: TOOLBAR_BTN_HOVER,
                radii: [13.0; 4],
            });
        }
        dl.push(DisplayCommand::draw_text(
            ":".to_string(),
            menu_x + 5.0,
            8.0,
            TOOLBAR_TEXT,
            18.0,
            FontWeight::Bold,
            FontFamily::SansSerif,
        ));

        let devtools_x = w - 68.0;
        let devtools_hovered = self.hovered_target == Some(HoverTarget::DevToolsToggle);
        if devtools_hovered || self.devtools.is_open {
            dl.push(DisplayCommand::FillRoundedRect {
                rect: Rect::new(devtools_x - 3.0, 5.0, 28.0, 26.0),
                color: if self.devtools.is_open {
                    Color::rgba(255, 161, 54, 45)
                } else {
                    TOOLBAR_BTN_HOVER
                },
                radii: [6.0; 4],
            });
        }
        dl.push(DisplayCommand::draw_text(
            "</>".to_string(),
            devtools_x + 2.0,
            11.0,
            if self.devtools.is_open {
                Color::MANGO_ORANGE
            } else {
                TOOLBAR_TEXT
            },
            11.0,
            FontWeight::Bold,
            FontFamily::SansSerif,
        ));

        let top_newtab_x = w - 100.0;
        let newtab_hovered = self.hovered_target == Some(HoverTarget::NewTab);
        if newtab_hovered {
            dl.push(DisplayCommand::FillRoundedRect {
                rect: Rect::new(top_newtab_x - 3.0, 5.0, 26.0, 26.0),
                color: TOOLBAR_BTN_HOVER,
                radii: [13.0; 4],
            });
        }
        dl.push(DisplayCommand::draw_text(
            "+".to_string(),
            top_newtab_x + 5.0,
            7.0,
            TOOLBAR_TEXT,
            16.0,
            FontWeight::Regular,
            FontFamily::SansSerif,
        ));

        // When sidebar is expanded: show Active Workspace indicator in top row
        if self.sidebar_expanded {
            let ws_name = self
                .workspaces
                .get(self.active_workspace)
                .map(|s| s.as_str())
                .unwrap_or("✦ Main");
            let ws_badge_x = content_x + 12.0;
            dl.push(DisplayCommand::FillRoundedRect {
                rect: Rect::new(ws_badge_x - 1.0, 5.0, 92.0, 26.0),
                color: Color::rgba(255, 255, 255, 32),
                radii: [13.0; 4],
            });
            dl.push(DisplayCommand::FillRoundedRect {
                rect: Rect::new(ws_badge_x, 6.0, 90.0, 24.0),
                color: Color::rgba(255, 255, 255, 14),
                radii: [12.0; 4],
            });
            dl.push(DisplayCommand::draw_text(
                ws_name.to_string(),
                ws_badge_x + 10.0,
                11.0,
                Color::WHITE,
                11.0,
                FontWeight::Bold,
                FontFamily::SansSerif,
            ));
        } else {
            // Horizontal tabs strip across Row 1 when sidebar is collapsed
            let tab_count = self.tabs.len().max(1);
            let tab_start_x = 108.0f32;
            let tab_area_w = (w - 215.0).max(100.0);
            let tab_w = (tab_area_w / tab_count as f32).clamp(80.0, 210.0);

            for (i, tab) in self.tabs.iter().enumerate() {
                let tab_x = tab_start_x + i as f32 * tab_w;
                let is_active = i == self.active_tab_idx;
                let is_hovered = self.hovered_target == Some(HoverTarget::Tab(i));

                let tab_bg = if is_active {
                    TAB_ACTIVE_BG
                } else if is_hovered {
                    TAB_HOVER_BG
                } else {
                    TAB_INACTIVE_BG
                };

                let tab_h = TAB_BAR_HEIGHT - 6.0;
                if is_active {
                    dl.push(DisplayCommand::FillRoundedRect {
                        rect: Rect::new(tab_x + 1.0, 4.0, tab_w - 2.0, tab_h + 2.0),
                        color: TAB_BORDER_ACTIVE,
                        radii: [7.0; 4],
                    });
                }
                dl.push(DisplayCommand::FillRoundedRect {
                    rect: Rect::new(tab_x + 2.0, 5.0, tab_w - 4.0, tab_h),
                    color: tab_bg,
                    radii: [6.0; 4],
                });

                // Favicon dot
                let dot_color = if is_active {
                    Color::MANGO_ORANGE
                } else {
                    Color::rgb(110, 115, 128)
                };
                dl.push(DisplayCommand::FillRoundedRect {
                    rect: Rect::new(tab_x + 8.0, 15.0, 6.0, 6.0),
                    color: dot_color,
                    radii: [3.0; 4],
                });

                // Tab title
                let char_count = tab.title.chars().count();
                let title_text = if char_count > 16 {
                    let truncated: String = tab.title.chars().take(13).collect();
                    format!("{truncated}...")
                } else {
                    tab.title.clone()
                };

                dl.push(DisplayCommand::draw_text(
                    title_text,
                    tab_x + 18.0,
                    11.0,
                    if is_active {
                        TAB_TEXT_ACTIVE
                    } else {
                        TAB_TEXT_INACTIVE
                    },
                    11.0,
                    if is_active {
                        FontWeight::Bold
                    } else {
                        FontWeight::Regular
                    },
                    FontFamily::SansSerif,
                ));

                // Close button (x)
                let close_x = tab_x + tab_w - 20.0;
                let close_hovered = self.hovered_target == Some(HoverTarget::TabClose(i));
                if close_hovered {
                    dl.push(DisplayCommand::FillRoundedRect {
                        rect: Rect::new(close_x - 3.0, 9.0, 16.0, 16.0),
                        color: TAB_CLOSE_HOVER,
                        radii: [8.0; 4],
                    });
                }
                dl.push(DisplayCommand::draw_text(
                    "x".to_string(),
                    close_x,
                    11.0,
                    if close_hovered {
                        Color::WHITE
                    } else {
                        TAB_TEXT_INACTIVE
                    },
                    11.0,
                    FontWeight::Bold,
                    FontFamily::SansSerif,
                ));
            }
        }

        // ── Row 2 (y = TAB_BAR_HEIGHT..HEADER_HEIGHT): Navigation & Capsule Omnibox ──
        let btn_y = TAB_BAR_HEIGHT + 6.0;
        let nav_start_x = content_x + 6.0;
        let can_back = self
            .tabs
            .get(self.active_tab_idx)
            .is_some_and(|t| t.can_go_back());
        let can_forward = self
            .tabs
            .get(self.active_tab_idx)
            .is_some_and(|t| t.can_go_forward());

        // Back button (<)
        let back_hovered = self.hovered_target == Some(HoverTarget::Back) && can_back;
        if back_hovered {
            dl.push(DisplayCommand::FillRoundedRect {
                rect: Rect::new(nav_start_x, btn_y - 2.0, 26.0, 26.0),
                color: TOOLBAR_BTN_HOVER,
                radii: [13.0; 4],
            });
        }
        dl.push(DisplayCommand::draw_text(
            "<".to_string(),
            nav_start_x + 8.0,
            btn_y + 3.0,
            if can_back {
                TOOLBAR_TEXT
            } else {
                TOOLBAR_TEXT_DISABLED
            },
            15.0,
            FontWeight::Bold,
            FontFamily::SansSerif,
        ));

        // Forward button (>)
        let fwd_x = nav_start_x + 30.0;
        let forward_hovered = self.hovered_target == Some(HoverTarget::Forward) && can_forward;
        if forward_hovered {
            dl.push(DisplayCommand::FillRoundedRect {
                rect: Rect::new(fwd_x, btn_y - 2.0, 26.0, 26.0),
                color: TOOLBAR_BTN_HOVER,
                radii: [13.0; 4],
            });
        }
        dl.push(DisplayCommand::draw_text(
            ">".to_string(),
            fwd_x + 8.0,
            btn_y + 3.0,
            if can_forward {
                TOOLBAR_TEXT
            } else {
                TOOLBAR_TEXT_DISABLED
            },
            15.0,
            FontWeight::Bold,
            FontFamily::SansSerif,
        ));

        // Reload button (R)
        let rel_x = nav_start_x + 60.0;
        let reload_hovered = self.hovered_target == Some(HoverTarget::Reload);
        if reload_hovered {
            dl.push(DisplayCommand::FillRoundedRect {
                rect: Rect::new(rel_x, btn_y - 2.0, 26.0, 26.0),
                color: TOOLBAR_BTN_HOVER,
                radii: [13.0; 4],
            });
        }
        dl.push(DisplayCommand::draw_text(
            "R".to_string(),
            rel_x + 8.0,
            btn_y + 3.0,
            if reload_hovered {
                Color::WHITE
            } else {
                TOOLBAR_TEXT
            },
            14.0,
            FontWeight::Bold,
            FontFamily::SansSerif,
        ));

        // Home button (H)
        let home_x = nav_start_x + 90.0;
        let home_hovered = self.hovered_target == Some(HoverTarget::Home);
        if home_hovered {
            dl.push(DisplayCommand::FillRoundedRect {
                rect: Rect::new(home_x, btn_y - 2.0, 26.0, 26.0),
                color: TOOLBAR_BTN_HOVER,
                radii: [13.0; 4],
            });
        }
        dl.push(DisplayCommand::draw_text(
            "H".to_string(),
            home_x + 8.0,
            btn_y + 3.0,
            if home_hovered {
                Color::MANGO_ORANGE
            } else {
                TOOLBAR_TEXT
            },
            14.0,
            FontWeight::Bold,
            FontFamily::SansSerif,
        ));

        // ── Zen Capsule Omnibox (Address Bar) ──
        let addr_x = nav_start_x + 126.0;
        let addr_y = TAB_BAR_HEIGHT + 5.0;
        let addr_w = (w - addr_x - 16.0).max(120.0);
        let addr_h = 30.0;

        // Outer capsule frosted glass rim
        let border_color = if self.address_focused {
            ADDRESSBAR_BORDER
        } else {
            ADDRESSBAR_BORDER_MUTED
        };
        dl.push(DisplayCommand::FillRoundedRect {
            rect: Rect::new(addr_x - 1.0, addr_y - 1.0, addr_w + 2.0, addr_h + 2.0),
            color: border_color,
            radii: [16.0; 4],
        });

        // Capsule dark glass background with pill rounding (radius = 15.0)
        dl.push(DisplayCommand::FillRoundedRect {
            rect: Rect::new(addr_x, addr_y, addr_w, addr_h),
            color: ADDRESSBAR_BG,
            radii: [15.0; 4],
        });

        // Security / Mango badge on left of capsule
        let is_https = self.address_text.starts_with("https://");
        let badge_color = if is_https {
            Color::rgb(34, 197, 94) // Emerald green
        } else {
            Color::MANGO_ORANGE
        };
        dl.push(DisplayCommand::FillRoundedRect {
            rect: Rect::new(addr_x + 10.0, addr_y + 11.0, 8.0, 8.0),
            color: badge_color,
            radii: [4.0; 4],
        });

        let display_text = if self.address_text.is_empty() {
            "Search with Google or enter address..."
        } else {
            &self.address_text
        };

        // Text selection highlight and omnibox text with clip boundary
        let text_render_x = addr_x + 24.0;
        let text_clip_w = (addr_w - 32.0).max(0.0);
        dl.push(DisplayCommand::PushClip {
            rect: Rect::new(text_render_x, addr_y, text_clip_w, addr_h),
        });

        if self.address_focused && self.is_all_selected && !self.address_text.is_empty() {
            let (sel_w, _) = mango_render::font_manager().measure_text(
                &self.address_text,
                13.0,
                FontWeight::Regular,
                FontFamily::SansSerif,
            );
            dl.push(DisplayCommand::FillRoundedRect {
                rect: Rect::new(text_render_x - 2.0, addr_y + 4.0, sel_w + 4.0, addr_h - 8.0),
                color: Color::rgb(59, 130, 246),
                radii: [3.0; 4],
            });
        }

        let text_color = if self.address_text.is_empty() {
            ADDRESSBAR_PLACEHOLDER
        } else if self.address_focused && self.is_all_selected {
            Color::WHITE
        } else {
            ADDRESSBAR_TEXT
        };

        dl.push(DisplayCommand::draw_text(
            display_text.to_string(),
            text_render_x,
            addr_y + 6.0,
            text_color,
            13.0,
            FontWeight::Regular,
            FontFamily::SansSerif,
        ));

        // Text cursor
        if self.address_focused && !self.is_all_selected {
            let safe_pos = self.cursor_pos.min(self.address_text.len());
            let mut boundary = safe_pos;
            while boundary > 0 && !self.address_text.is_char_boundary(boundary) {
                boundary -= 1;
            }
            let cursor_offset = mango_render::font_manager()
                .measure_text(
                    &self.address_text[..boundary],
                    13.0,
                    FontWeight::Regular,
                    FontFamily::SansSerif,
                )
                .0;
            let cursor_x = text_render_x + cursor_offset;
            dl.push(DisplayCommand::FillRect {
                rect: Rect::new(cursor_x, addr_y + 6.0, 1.5, addr_h - 12.0),
                color: Color::MANGO_ORANGE,
            });
        }

        dl.push(DisplayCommand::PopClip);

        // Loading indicator glowing bar
        if self.is_loading {
            dl.push(DisplayCommand::FillRect {
                rect: Rect::new(0.0, HEADER_HEIGHT - 2.0, w * 0.7, 2.0),
                color: Color::MANGO_ORANGE,
            });
        }

        self.build_sidebar_and_overlays(&mut dl, w, h, content_x, content_y);

        dl
    }
}

mod overlays;
