use mango_core::{Color, Rect};
use mango_paint::{BorderWidths, DisplayCommand, DisplayList, FontFamily, FontWeight};

use crate::browser::BrowserChrome;
use crate::chrome_ui::*;

impl BrowserChrome {
    pub(super) fn build_sidebar_and_overlays(
        &self,
        dl: &mut DisplayList,
        w: f32,
        h: f32,
        content_x: f32,
        content_y: f32,
    ) {
        // ══════════════════════════════════════════════════════════════════════
        // ── ZEN REDESIGN: PART 3 — ZEN VERTICAL TABS SIDEBAR (LEFT) ──
        // ══════════════════════════════════════════════════════════════════════

        if self.sidebar_expanded {
            // Sidebar background
            dl.push(DisplayCommand::FillRect {
                rect: Rect::new(0.0, 0.0, SIDEBAR_WIDTH, h),
                color: ZEN_SIDEBAR_BG,
            });

            // Sidebar right border
            dl.push(DisplayCommand::DrawLine {
                x1: SIDEBAR_WIDTH - 1.0,
                y1: 0.0,
                x2: SIDEBAR_WIDTH - 1.0,
                y2: h,
                color: ZEN_SIDEBAR_BORDER,
                thickness: 1.0,
            });

            // Sidebar brand header (y = 0..36)
            dl.push(DisplayCommand::FillRoundedRect {
                rect: Rect::new(10.0, 6.0, 8.0, 8.0),
                color: Color::MANGO_ORANGE,
                radii: [4.0; 4],
            });
            dl.push(DisplayCommand::draw_text(
                "MANGO ZEN".to_string(),
                24.0,
                11.0,
                Color::WHITE,
                12.0,
                FontWeight::Bold,
                FontFamily::SansSerif,
            ));
            let collapse_hovered = self.hovered_target == Some(HoverTarget::SidebarToggle);
            if collapse_hovered {
                dl.push(DisplayCommand::FillRoundedRect {
                    rect: Rect::new(SIDEBAR_WIDTH - 30.0, 5.0, 22.0, 22.0),
                    color: TOOLBAR_BTN_HOVER,
                    radii: [11.0; 4],
                });
            }
            dl.push(DisplayCommand::draw_text(
                "<".to_string(),
                SIDEBAR_WIDTH - 24.0,
                11.0,
                if collapse_hovered {
                    Color::WHITE
                } else {
                    TAB_TEXT_INACTIVE
                },
                12.0,
                FontWeight::Bold,
                FontFamily::SansSerif,
            ));

            // Workspaces switcher pills (y = 36..70)
            let ws_count = self.workspaces.len().max(1);
            let ws_pill_w = (SIDEBAR_WIDTH - 16.0) / ws_count as f32;
            for (idx, ws) in self.workspaces.iter().enumerate() {
                let pill_x = 8.0 + idx as f32 * ws_pill_w;
                let is_ws_active = idx == self.active_workspace;
                let is_ws_hovered = self.hovered_target == Some(HoverTarget::Workspace(idx));

                let ws_bg = if is_ws_active {
                    Color::rgba(255, 255, 255, 24)
                } else if is_ws_hovered {
                    Color::rgba(255, 255, 255, 16)
                } else {
                    Color::rgba(255, 255, 255, 8)
                };

                if is_ws_active {
                    dl.push(DisplayCommand::FillRoundedRect {
                        rect: Rect::new(pill_x, 37.0, ws_pill_w, 26.0),
                        color: Color::rgba(255, 255, 255, 38),
                        radii: [7.0; 4],
                    });
                }
                dl.push(DisplayCommand::FillRoundedRect {
                    rect: Rect::new(pill_x + 1.0, 38.0, ws_pill_w - 2.0, 24.0),
                    color: ws_bg,
                    radii: [6.0; 4],
                });

                dl.push(DisplayCommand::draw_text(
                    ws.clone(),
                    pill_x + 4.0,
                    43.0,
                    if is_ws_active {
                        Color::WHITE
                    } else {
                        TAB_TEXT_INACTIVE
                    },
                    10.0,
                    if is_ws_active {
                        FontWeight::Bold
                    } else {
                        FontWeight::Regular
                    },
                    FontFamily::SansSerif,
                ));
            }

            // "+ New Tab" action pill (y = 72..102)
            let new_tab_btn_hovered = self.hovered_target == Some(HoverTarget::NewTab);
            dl.push(DisplayCommand::FillRoundedRect {
                rect: Rect::new(7.0, 71.0, SIDEBAR_WIDTH - 14.0, 30.0),
                color: Color::rgba(255, 255, 255, 25),
                radii: [7.0; 4],
            });
            dl.push(DisplayCommand::FillRoundedRect {
                rect: Rect::new(8.0, 72.0, SIDEBAR_WIDTH - 16.0, 28.0),
                color: if new_tab_btn_hovered {
                    Color::rgba(255, 255, 255, 24)
                } else {
                    Color::rgba(255, 255, 255, 10)
                },
                radii: [6.0; 4],
            });
            dl.push(DisplayCommand::draw_text(
                "+  New Tab".to_string(),
                SIDEBAR_WIDTH / 2.0 - 32.0,
                78.0,
                if new_tab_btn_hovered {
                    Color::WHITE
                } else {
                    Color::rgb(220, 225, 235)
                },
                12.0,
                FontWeight::Bold,
                FontFamily::SansSerif,
            ));

            // Vertical tabs list (y = 106..h - 44)
            let tab_list_top = 106.0f32;
            let tab_list_h = (h - 150.0).max(10.0);
            dl.push(DisplayCommand::PushClip {
                rect: Rect::new(0.0, tab_list_top, SIDEBAR_WIDTH, tab_list_h),
            });

            for (i, tab) in self.tabs.iter().enumerate() {
                let tab_y = tab_list_top + i as f32 * 36.0;
                if tab_y + 36.0 > h - 44.0 {
                    break;
                }

                let is_active = i == self.active_tab_idx;
                let is_hovered = self.hovered_target == Some(HoverTarget::Tab(i));

                let tab_bg = if is_active {
                    TAB_ACTIVE_BG
                } else if is_hovered {
                    TAB_HOVER_BG
                } else {
                    Color::rgba(255, 255, 255, 6)
                };

                if is_active {
                    // Active card border
                    dl.push(DisplayCommand::FillRoundedRect {
                        rect: Rect::new(7.0, tab_y + 1.0, SIDEBAR_WIDTH - 14.0, 34.0),
                        color: TAB_BORDER_ACTIVE,
                        radii: [9.0; 4],
                    });
                }

                // Tab card
                dl.push(DisplayCommand::FillRoundedRect {
                    rect: Rect::new(8.0, tab_y + 2.0, SIDEBAR_WIDTH - 16.0, 32.0),
                    color: tab_bg,
                    radii: [8.0; 4],
                });

                if is_active {
                    // Left accent bar
                    dl.push(DisplayCommand::FillRoundedRect {
                        rect: Rect::new(10.0, tab_y + 8.0, 3.0, 20.0),
                        color: Color::MANGO_ORANGE,
                        radii: [1.5; 4],
                    });
                }

                // Favicon dot
                let dot_color = if is_active {
                    Color::MANGO_ORANGE
                } else {
                    Color::rgb(110, 115, 128)
                };
                dl.push(DisplayCommand::FillRoundedRect {
                    rect: Rect::new(18.0, tab_y + 15.0, 6.0, 6.0),
                    color: dot_color,
                    radii: [3.0; 4],
                });

                // Tab title
                let char_count = tab.title.chars().count();
                let title_text = if char_count > 18 {
                    let truncated: String = tab.title.chars().take(15).collect();
                    format!("{truncated}...")
                } else {
                    tab.title.clone()
                };

                dl.push(DisplayCommand::draw_text(
                    title_text,
                    30.0,
                    tab_y + 10.0,
                    if is_active {
                        TAB_TEXT_ACTIVE
                    } else {
                        TAB_TEXT_INACTIVE
                    },
                    12.0,
                    if is_active {
                        FontWeight::Bold
                    } else {
                        FontWeight::Regular
                    },
                    FontFamily::SansSerif,
                ));

                // Close button (x)
                let close_x = SIDEBAR_WIDTH - 24.0;
                let close_hovered = self.hovered_target == Some(HoverTarget::TabClose(i));
                if close_hovered {
                    dl.push(DisplayCommand::FillRoundedRect {
                        rect: Rect::new(close_x - 3.0, tab_y + 8.0, 18.0, 18.0),
                        color: TAB_CLOSE_HOVER,
                        radii: [9.0; 4],
                    });
                }

                if is_active || is_hovered || close_hovered {
                    dl.push(DisplayCommand::draw_text(
                        "x".to_string(),
                        close_x + 1.0,
                        tab_y + 10.0,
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

            dl.push(DisplayCommand::PopClip);

            // Sidebar footer tools (y = h - 44..h)
            let footer_y = h - 44.0;
            dl.push(DisplayCommand::DrawLine {
                x1: 0.0,
                y1: footer_y,
                x2: SIDEBAR_WIDTH,
                y2: footer_y,
                color: ZEN_SIDEBAR_BORDER,
                thickness: 1.0,
            });
            dl.push(DisplayCommand::draw_text(
                "[Zen]".to_string(),
                12.0,
                footer_y + 12.0,
                Color::MANGO_ORANGE,
                11.0,
                FontWeight::Bold,
                FontFamily::SansSerif,
            ));
            dl.push(DisplayCommand::draw_text(
                "DevTools".to_string(),
                60.0,
                footer_y + 12.0,
                TAB_TEXT_INACTIVE,
                11.0,
                FontWeight::Regular,
                FontFamily::SansSerif,
            ));
            dl.push(DisplayCommand::draw_text(
                ":".to_string(),
                SIDEBAR_WIDTH - 20.0,
                footer_y + 10.0,
                TAB_TEXT_INACTIVE,
                16.0,
                FontWeight::Bold,
                FontFamily::SansSerif,
            ));
        }

        // ══════════════════════════════════════════════════════════════════════
        // ── ZEN REDESIGN: PART 4 — ZEN FLOATING STATUS PILL ──
        // ══════════════════════════════════════════════════════════════════════

        let status_y = h - STATUS_BAR_HEIGHT;
        dl.push(DisplayCommand::FillRect {
            rect: Rect::new(content_x, status_y, w - content_x, STATUS_BAR_HEIGHT),
            color: STATUS_BAR_BG,
        });

        dl.push(DisplayCommand::DrawLine {
            x1: content_x,
            y1: status_y,
            x2: w,
            y2: status_y,
            color: Color::rgba(255, 255, 255, 18),
            thickness: 1.0,
        });

        // Floating status capsule pill (bottom left)
        let pill_w = (self.status_text.len() as f32 * 6.5 + 26.0)
            .clamp(90.0, (w - content_x - 140.0).max(90.0));
        let pill_x = content_x + 8.0;
        let pill_y = status_y + 2.0;
        dl.push(DisplayCommand::FillRoundedRect {
            rect: Rect::new(pill_x - 1.0, pill_y - 1.0, pill_w + 2.0, 22.0),
            color: STATUS_PILL_BORDER,
            radii: [11.0; 4],
        });
        dl.push(DisplayCommand::FillRoundedRect {
            rect: Rect::new(pill_x, pill_y, pill_w, 20.0),
            color: STATUS_PILL_BG,
            radii: [10.0; 4],
        });
        dl.push(DisplayCommand::FillRoundedRect {
            rect: Rect::new(pill_x + 6.0, pill_y + 7.0, 6.0, 6.0),
            color: if self.is_loading {
                Color::MANGO_ORANGE
            } else {
                Color::rgb(34, 197, 94)
            },
            radii: [3.0; 4],
        });
        dl.push(DisplayCommand::draw_text(
            self.status_text.clone(),
            pill_x + 16.0,
            pill_y + 4.0,
            STATUS_BAR_TEXT,
            11.0,
            FontWeight::Regular,
            FontFamily::SansSerif,
        ));

        // Floating Zen title capsule pill (bottom right)
        let title_str = format!("Zen | {}", self.page_title);
        let title_pill_w = (title_str.len() as f32 * 6.5 + 20.0).clamp(80.0, 240.0);
        let title_pill_x = w - title_pill_w - 12.0;
        dl.push(DisplayCommand::FillRoundedRect {
            rect: Rect::new(title_pill_x - 1.0, pill_y - 1.0, title_pill_w + 2.0, 22.0),
            color: STATUS_PILL_BORDER,
            radii: [11.0; 4],
        });
        dl.push(DisplayCommand::FillRoundedRect {
            rect: Rect::new(title_pill_x, pill_y, title_pill_w, 20.0),
            color: STATUS_PILL_BG,
            radii: [10.0; 4],
        });
        dl.push(DisplayCommand::draw_text(
            title_str,
            title_pill_x + 10.0,
            pill_y + 4.0,
            STATUS_BAR_TEXT,
            11.0,
            FontWeight::Regular,
            FontFamily::SansSerif,
        ));

        // ── OVERLAYS: CONTEXT MENU, DROPDOWNS, PICKERS, VALIDATION BUBBLE ──
        self.render_chrome_overlays(dl);

        // ── DEVTOOLS & INSPECTOR PANEL ──
        if self.devtools.is_open {
            let doc = self.document_view();
            let highlight_cmds =
                self.devtools
                    .render_highlight(self.root_box.as_ref(), self.scroll_y, content_y);
            for cmd in highlight_cmds {
                dl.push(cmd);
            }
            let panel_cmds = self
                .devtools
                .render_panel(w, h, &doc, self.root_box.as_ref());
            for cmd in panel_cmds {
                dl.push(cmd);
            }
        }

        // ── FIND-IN-PAGE FLOATING OVERLAY (Ctrl+F) ──
        if self.find_in_page.active {
            let bar_w = 320.0f32;
            let bar_h = 38.0f32;
            let bar_x = (w - bar_w - 24.0).max(10.0);
            let bar_y = content_y + 10.0;

            // Background card with shadow & border
            dl.push(DisplayCommand::FillRoundedRect {
                rect: Rect::new(bar_x - 1.0, bar_y - 1.0, bar_w + 2.0, bar_h + 2.0),
                color: Color::rgba(0, 0, 0, 40),
                radii: [8.0; 4],
            });
            dl.push(DisplayCommand::FillRoundedRect {
                rect: Rect::new(bar_x, bar_y, bar_w, bar_h),
                color: Color::rgb(255, 255, 255),
                radii: [7.0; 4],
            });
            dl.push(DisplayCommand::DrawBorder {
                rect: Rect::new(bar_x, bar_y, bar_w, bar_h),
                widths: BorderWidths::all(1.0),
                color: Color::rgb(218, 220, 224),
                radii: [7.0; 4],
            });

            // Search query text or placeholder
            let query_display = if self.find_in_page.query.is_empty() {
                "Find in page..."
            } else {
                &self.find_in_page.query
            };
            let text_color = if self.find_in_page.query.is_empty() {
                Color::rgb(140, 145, 155)
            } else {
                Color::rgb(32, 33, 36)
            };
            dl.push(DisplayCommand::draw_text(
                query_display,
                bar_x + 12.0,
                bar_y + 11.0,
                text_color,
                14.0,
                FontWeight::Regular,
                FontFamily::SansSerif,
            ));

            // Match count badge e.g. "1/5" or "0/0"
            let badge_str = if self.find_in_page.query.is_empty() {
                String::new()
            } else if self.find_in_page.matches.is_empty() {
                "0/0".to_string()
            } else {
                format!(
                    "{}/{}",
                    self.find_in_page.current_match + 1,
                    self.find_in_page.matches.len()
                )
            };
            if !badge_str.is_empty() {
                let badge_w = mango_layout::measure_text_width(&badge_str, 12.0);
                let badge_x = bar_x + bar_w - 95.0 - badge_w;
                dl.push(DisplayCommand::draw_text(
                    &badge_str,
                    badge_x,
                    bar_y + 12.0,
                    if self.find_in_page.matches.is_empty() {
                        Color::rgb(217, 48, 37)
                    } else {
                        Color::rgb(95, 99, 104)
                    },
                    12.0,
                    FontWeight::Bold,
                    FontFamily::SansSerif,
                ));
            }

            // Prev button (▲)
            dl.push(DisplayCommand::draw_text(
                "▲",
                bar_x + bar_w - 80.0,
                bar_y + 12.0,
                Color::rgb(95, 99, 104),
                12.0,
                FontWeight::Bold,
                FontFamily::SansSerif,
            ));

            // Next button (▼)
            dl.push(DisplayCommand::draw_text(
                "▼",
                bar_x + bar_w - 55.0,
                bar_y + 12.0,
                Color::rgb(95, 99, 104),
                12.0,
                FontWeight::Bold,
                FontFamily::SansSerif,
            ));

            // Close button (✕)
            dl.push(DisplayCommand::draw_text(
                "✕",
                bar_x + bar_w - 28.0,
                bar_y + 11.0,
                Color::rgb(95, 99, 104),
                14.0,
                FontWeight::Bold,
                FontFamily::SansSerif,
            ));
        }
    }
}
