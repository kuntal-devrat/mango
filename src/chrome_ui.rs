//! Chrome & Zen UI definitions, layouts, and rendering routines for Mango Browser.
//!
//! Owns Zen vertical sidebar metrics, capsule omnibox styling,
//! color palette constants, floating status pill, and UI element hover targets.

use mango_core::{Color, Rect};
use mango_render::display_list::DisplayCommand;
use mango_render::font::{FontFamily, FontWeight};

/// Width of the Zen Browser vertical sidebar in pixels when expanded.
pub const SIDEBAR_WIDTH: f32 = 210.0;
/// Width of the Zen Browser vertical sidebar in pixels when in compact mode.
pub const SIDEBAR_COMPACT_WIDTH: f32 = 52.0;

/// Height of the top navigation bar header strip in pixels.
pub const TAB_BAR_HEIGHT: f32 = 36.0;
/// Height of the browser toolbar (navigation + address bar) in pixels.
pub const TOOLBAR_HEIGHT: f32 = 40.0;
/// Total header height (controls strip + toolbar).
pub const HEADER_HEIGHT: f32 = TAB_BAR_HEIGHT + TOOLBAR_HEIGHT;
/// Height of the status region at the bottom.
pub const STATUS_BAR_HEIGHT: f32 = 24.0;

/// Number of page images fetched synchronously before the first paint.
pub const EAGER_IMAGE_PREFETCH: usize = 12;

/// Images fetched per frame from the background prefetch queue.
pub const IMAGE_PREFETCH_PER_FRAME: usize = 6;

// ── Zen Browser Dark Glassmorphic Palette ──
pub const ZEN_BG: Color = Color::rgb(14, 15, 19); // #0e0f13 Deep dark canvas backdrop
pub const ZEN_SIDEBAR_BG: Color = Color::rgba(20, 21, 28, 235); // Translucent frosted dark glass
pub const ZEN_SIDEBAR_BORDER: Color = Color::rgba(255, 255, 255, 22); // Crisp frosted glass right border
pub const ZEN_FRAME_BORDER: Color = Color::rgba(255, 255, 255, 25); // Subtle frosted rim for webview card

pub const TAB_BAR_BG: Color = Color::rgba(18, 19, 25, 230); // Frosted header strip
pub const TAB_ACTIVE_BG: Color = Color::rgba(45, 48, 62, 230); // Glass card for active tab
pub const TAB_INACTIVE_BG: Color = Color::rgba(25, 26, 34, 160); // Soft glass for inactive tab
pub const TAB_HOVER_BG: Color = Color::rgba(38, 40, 52, 210); // Elevated glass card on hover
pub const TAB_BORDER_ACTIVE: Color = Color::rgba(255, 255, 255, 45); // Subtle frosted top/rim highlight
pub const TAB_TEXT_ACTIVE: Color = Color::rgb(248, 248, 250); // Crisp pure white
pub const TAB_TEXT_INACTIVE: Color = Color::rgb(160, 165, 180); // Soft frosted slate
pub const TAB_CLOSE_HOVER: Color = Color::rgba(255, 255, 255, 35); // Glass chip hover

pub const TOOLBAR_BG: Color = Color::rgba(22, 23, 30, 240); // Translucent navigation bar
pub const TOOLBAR_TEXT: Color = Color::rgb(235, 236, 242);
pub const TOOLBAR_TEXT_DISABLED: Color = Color::rgb(95, 98, 115);
pub const TOOLBAR_BTN_HOVER: Color = Color::rgba(255, 255, 255, 30); // Frosted circular button hover

pub const ADDRESSBAR_BG: Color = Color::rgba(14, 15, 20, 225); // Floating dark glass capsule
pub const ADDRESSBAR_BORDER: Color = Color::rgba(255, 161, 54, 240); // Mango Orange glass glow on focus
pub const ADDRESSBAR_BORDER_MUTED: Color = Color::rgba(255, 255, 255, 32); // Sleek frosted glass rim
pub const ADDRESSBAR_TEXT: Color = Color::rgb(248, 248, 250);
pub const ADDRESSBAR_PLACEHOLDER: Color = Color::rgb(130, 135, 150);

pub const STATUS_BAR_BG: Color = Color::rgba(18, 19, 25, 240);
pub const STATUS_BAR_TEXT: Color = Color::rgb(170, 175, 190);
pub const STATUS_PILL_BG: Color = Color::rgba(24, 25, 34, 225); // Floating frosted status capsule
pub const STATUS_PILL_BORDER: Color = Color::rgba(255, 255, 255, 35); // Glass rim highlight
pub const CONTENT_BG: Color = Color::WHITE;

/// Interactive UI elements that can be hovered or clicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoverTarget {
    Back,
    Forward,
    Reload,
    Home,
    NewTab,
    Tab(usize),
    TabClose(usize),
    AddressBar,
    Menu,
    ScrollbarThumb,
    ScrollbarTrack,
    SidebarToggle,
    Workspace(usize),
    DevToolsToggle,
}

/// Computes the width of individual tabs on the tab strip.
pub fn calculate_tab_width(window_width: f32, tab_count: usize) -> f32 {
    let count = tab_count.max(1);
    let max_strip_w = (window_width - 42.0).max(100.0);
    (max_strip_w / count as f32).clamp(80.0, 210.0)
}

/// Returns the boundary rectangle of the omnibox address bar, accounting for sidebar expansion.
pub fn omnibox_rect_with_sidebar(window_width: f32, sidebar_expanded: bool) -> Rect {
    let content_x = if sidebar_expanded { SIDEBAR_WIDTH } else { 0.0 };
    let nav_start_x = content_x + 6.0;
    let addr_x = nav_start_x + 126.0;
    let addr_y = TAB_BAR_HEIGHT + 5.0;
    let addr_w = (window_width - addr_x - 16.0).max(120.0);
    let addr_h = 30.0;
    Rect::new(addr_x, addr_y, addr_w, addr_h)
}

/// Returns the boundary rectangle of the omnibox address bar.
pub fn omnibox_rect(window_width: f32) -> Rect {
    omnibox_rect_with_sidebar(window_width, false)
}

/// Renders the Zen status pill at the bottom of the window.
pub fn render_status_bar(
    window_width: f32,
    window_height: f32,
    status_text: &str,
) -> Vec<DisplayCommand> {
    let mut cmds = Vec::with_capacity(3);
    let status_y = window_height - STATUS_BAR_HEIGHT;

    // Status bar background
    cmds.push(DisplayCommand::FillRect {
        rect: Rect::new(0.0, status_y, window_width, STATUS_BAR_HEIGHT),
        color: STATUS_BAR_BG,
    });

    // Top border line
    cmds.push(DisplayCommand::DrawLine {
        x1: 0.0,
        y1: status_y,
        x2: window_width,
        y2: status_y,
        color: Color::rgb(38, 39, 48),
        thickness: 1.0,
    });

    // Status text
    cmds.push(DisplayCommand::draw_text(
        status_text.to_string(),
        10.0,
        status_y + 4.0,
        STATUS_BAR_TEXT,
        11.0,
        FontWeight::Regular,
        FontFamily::SansSerif,
    ));

    cmds
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tab_strip_metrics() {
        let tab_w = calculate_tab_width(800.0, 4);
        assert!((80.0..=210.0).contains(&tab_w));

        let many_tabs_w = calculate_tab_width(800.0, 20);
        assert_eq!(many_tabs_w, 80.0);
    }

    #[test]
    fn test_omnibox_rect_bounds() {
        let rect = omnibox_rect(1024.0);
        assert_eq!(rect.x(), 132.0);
        assert_eq!(rect.y(), TAB_BAR_HEIGHT + 5.0);
        assert_eq!(rect.height(), 30.0);
        assert!(rect.width() > 500.0);
    }

    #[test]
    fn test_status_bar_rendering() {
        let cmds = render_status_bar(800.0, 600.0, "Ready");
        assert_eq!(cmds.len(), 3);
    }
}
