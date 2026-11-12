//! Zen Browser UI/UX redesign test suite.
//!
//! Validates vertical tabs sidebar, workspaces switcher, capsule omnibox,
//! floating canvas frame, and floating status pill.

use crate::browser::BrowserChrome;
use crate::chrome_ui::*;
use mango_platform::input::{KeyState, MouseButton};

#[test]
fn test_zen_sidebar_toggle_and_content_width() {
    let mut browser = BrowserChrome::new(1024, 768);
    assert!(
        !browser.sidebar_expanded,
        "Default should be compact for test compatibility"
    );
    assert_eq!(browser.content_width(), 1024.0);

    // Toggle Zen sidebar open
    browser.toggle_sidebar();
    assert!(browser.sidebar_expanded);
    assert_eq!(browser.content_width(), 1024.0 - SIDEBAR_WIDTH);

    // Toggle Zen sidebar closed
    browser.toggle_sidebar();
    assert!(!browser.sidebar_expanded);
    assert_eq!(browser.content_width(), 1024.0);
}

#[test]
fn test_zen_workspaces_switching() {
    let mut browser = BrowserChrome::new(1024, 768);
    assert_eq!(browser.active_workspace, 0);
    assert_eq!(browser.workspaces.len(), 3);
    assert_eq!(browser.workspaces[0], "✦ Main");
    assert_eq!(browser.workspaces[1], "💼 Work");
    assert_eq!(browser.workspaces[2], "⚡ Dev");

    // Switch to Work workspace
    browser.set_workspace(1);
    assert_eq!(browser.active_workspace, 1);
    assert!(browser.status_text.contains("Work"));

    // Switch to Dev workspace
    browser.set_workspace(2);
    assert_eq!(browser.active_workspace, 2);
    assert!(browser.status_text.contains("Dev"));
}

#[test]
fn test_zen_sidebar_hover_and_click_targets() {
    let mut browser = BrowserChrome::new(1024, 768);
    browser.sidebar_expanded = true;

    // 1. Hover brand / sidebar toggle at top left
    let changed = browser.handle_mouse_move(20.0, 15.0);
    assert!(changed);
    assert_eq!(browser.hovered_target, Some(HoverTarget::SidebarToggle));

    // 2. Hover workspace pill 1 ("💼 Work")
    let ws_w = (SIDEBAR_WIDTH - 16.0) / 3.0;
    browser.handle_mouse_move(8.0 + ws_w * 1.5, 45.0);
    assert_eq!(browser.hovered_target, Some(HoverTarget::Workspace(1)));
    browser.handle_mouse_click(MouseButton::Left, KeyState::Pressed);
    assert_eq!(browser.active_workspace, 1);

    // 3. Hover New Tab button in sidebar
    browser.handle_mouse_move(SIDEBAR_WIDTH / 2.0, 85.0);
    assert_eq!(browser.hovered_target, Some(HoverTarget::NewTab));
    browser.handle_mouse_click(MouseButton::Left, KeyState::Pressed);
    assert_eq!(browser.tab_count(), 2);

    // 4. Hover active tab 0 in vertical tabs list
    browser.handle_mouse_move(50.0, 120.0);
    assert_eq!(browser.hovered_target, Some(HoverTarget::Tab(0)));

    // 5. Hover close button of tab 1
    let tab1_y = 104.0 + 36.0;
    browser.handle_mouse_move(SIDEBAR_WIDTH - 16.0, tab1_y + 16.0);
    assert_eq!(browser.hovered_target, Some(HoverTarget::TabClose(1)));
    browser.handle_mouse_click(MouseButton::Left, KeyState::Pressed);
    assert_eq!(browser.tab_count(), 1);
}

#[test]
fn test_zen_capsule_omnibox_and_security_indicator() {
    let mut browser = BrowserChrome::new(1024, 768);
    browser.address_text = "https://example.com/secure".to_string();

    let dl = browser.build_chrome_display_list((1024, 768));
    // Verify chrome display list contains capsule omnibox commands
    let has_capsule = dl.as_slice().iter().any(|cmd| match cmd {
        mango_render::display_list::DisplayCommand::FillRoundedRect { rect, radii, color } => {
            radii == &[15.0, 15.0, 15.0, 15.0]
                && rect.y() == TAB_BAR_HEIGHT + 5.0
                && *color == ADDRESSBAR_BG
        }
        _ => false,
    });
    assert!(
        has_capsule,
        "Must emit FillRoundedRect with 15px radii for Zen capsule omnibox"
    );

    // Click on omnibox to focus
    browser.hovered_target = Some(HoverTarget::AddressBar);
    browser.handle_mouse_click(MouseButton::Left, KeyState::Pressed);
    assert!(browser.address_focused);
    assert!(browser.is_all_selected);
}

#[test]
fn test_zen_floating_status_pill_rendering() {
    let mut browser = BrowserChrome::new(1024, 768);
    browser.status_text = "Zen Minimalist Engine Ready".to_string();

    let dl = browser.build_chrome_display_list((1024, 768));
    let has_status_text = dl.as_slice().iter().any(|cmd| match cmd {
        mango_render::display_list::DisplayCommand::DrawText { text, .. } => {
            text.contains("Zen Minimalist Engine Ready")
        }
        _ => false,
    });
    assert!(
        has_status_text,
        "Status text must be rendered in the Zen status pill"
    );
}

#[test]
fn test_zen_expanded_sidebar_display_list() {
    let mut browser = BrowserChrome::new(1024, 768);
    browser.sidebar_expanded = true;

    let dl = browser.build_chrome_display_list((1024, 768));

    // Must NOT push full-screen opaque fill rect (which would occlude the webpage)
    let has_fullscreen_fill = dl.as_slice().iter().any(|cmd| match cmd {
        mango_render::display_list::DisplayCommand::FillRect { rect, .. } => {
            rect.x() == 0.0 && rect.y() == 0.0 && rect.width() >= 1024.0 && rect.height() >= 768.0
        }
        _ => false,
    });
    assert!(
        !has_fullscreen_fill,
        "Chrome must not push full-screen opaque rect over webview"
    );

    // Must emit vertical sidebar background
    let has_sidebar_bg = dl.as_slice().iter().any(|cmd| match cmd {
        mango_render::display_list::DisplayCommand::FillRect { rect, color } => {
            rect.x() == 0.0
                && rect.y() == 0.0
                && rect.width() == SIDEBAR_WIDTH
                && *color == ZEN_SIDEBAR_BG
        }
        _ => false,
    });
    assert!(
        has_sidebar_bg,
        "Chrome must emit vertical sidebar background"
    );

    // Must emit MANGO ZEN brand text
    let has_brand = dl.as_slice().iter().any(|cmd| match cmd {
        mango_render::display_list::DisplayCommand::DrawText { text, .. } => text == "MANGO ZEN",
        _ => false,
    });
    assert!(has_brand, "Sidebar must render MANGO ZEN brand logo text");

    // Must emit +  New Tab button text
    let has_new_tab = dl.as_slice().iter().any(|cmd| match cmd {
        mango_render::display_list::DisplayCommand::DrawText { text, .. } => {
            text.contains("New Tab")
        }
        _ => false,
    });
    assert!(has_new_tab, "Sidebar must render New Tab action text");

    // Omnibox must be shifted past SIDEBAR_WIDTH to prevent overlapping
    let omnibox_past_sidebar = dl.as_slice().iter().any(|cmd| match cmd {
        mango_render::display_list::DisplayCommand::FillRoundedRect { rect, color, .. } => {
            *color == ADDRESSBAR_BG && rect.x() >= SIDEBAR_WIDTH
        }
        _ => false,
    });
    assert!(
        omnibox_past_sidebar,
        "Omnibox address bar must render past SIDEBAR_WIDTH to prevent overlap"
    );
}

#[test]
fn test_zen_multi_tab_state_preservation_no_refetch() {
    let mut browser = BrowserChrome::new(1024, 768);
    browser.load_html_internal(
        "<html><body><h1>Tab 0 Content</h1></body></html>".to_string(),
        "https://example.com/tab0".to_string(),
        false,
    );
    assert_eq!(browser.active_tab_idx, 0);
    assert!(browser.current_html.contains("Tab 0 Content"));

    // Open Tab 1 and load content
    browser.new_tab();
    assert_eq!(browser.active_tab_idx, 1);
    browser.load_html_internal(
        "<html><body><h1>Tab 1 Content</h1></body></html>".to_string(),
        "https://example.com/tab1".to_string(),
        false,
    );
    assert!(browser.current_html.contains("Tab 1 Content"));

    // Switch back to Tab 0: must restore memory state instantly without clearing to empty
    browser.switch_tab(0);
    assert_eq!(browser.active_tab_idx, 0);
    assert!(
        browser.current_html.contains("Tab 0 Content"),
        "Tab 0 content must be preserved across switches"
    );
    assert!(
        !browser.is_loading,
        "Tab 0 must not be refetched over network on switch"
    );

    // Switch back to Tab 1
    browser.switch_tab(1);
    assert_eq!(browser.active_tab_idx, 1);
    assert!(
        browser.current_html.contains("Tab 1 Content"),
        "Tab 1 content must be preserved across switches"
    );
    assert!(
        !browser.is_loading,
        "Tab 1 must not be refetched over network on switch"
    );
}

#[test]
fn test_zen_select_dropdown_anchored_with_sidebar() {
    let mut browser = BrowserChrome::new(1024, 768);
    browser.sidebar_expanded = true;
    browser.load_html(
        r#"<html><body style="margin: 0; padding: 20px;"><select id="fruit"><option selected="true">Apple</option><option>Orange</option></select></body></html>"#.to_string(),
        "https://example.com/select".to_string(),
    );

    // Simulate clicking on the select element in content area (offset by SIDEBAR_WIDTH)
    browser.handle_mouse_move(SIDEBAR_WIDTH + 30.0, HEADER_HEIGHT + 30.0);
    browser.handle_mouse_click(MouseButton::Left, KeyState::Pressed);

    assert!(
        browser.select_dropdown.is_some(),
        "Select dropdown must be opened"
    );
    let dropdown = browser.select_dropdown.as_ref().unwrap();
    assert!(
        dropdown.x >= SIDEBAR_WIDTH,
        "Dropdown x ({}) must be anchored within content area (>= SIDEBAR_WIDTH {})",
        dropdown.x,
        SIDEBAR_WIDTH
    );
}
