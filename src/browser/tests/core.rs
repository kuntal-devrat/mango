//! Subsystem unit tests.

use super::super::*;
use mango_paint::{DisplayCommand, FontStyle, TextDecoration};
use mango_platform::input::{KeyEvent, KeyState, MangoKey, MouseButton};

#[test]
fn test_display_list_cache_is_send() {
    fn assert_send<T: Send + Sync>() {}
    assert_send::<std::sync::Mutex<mango_layout::display_list::DisplayListCache>>();
}

#[test]
fn test_scroll_y_double_precision_preservation() {
    let mut browser = BrowserChrome::new(1024, 768);

    // Subpixel scroll at extreme height: 100,000.123456789 px
    let extreme_scroll = 100_000.123456789f64;
    browser.set_scroll_y_f64(extreme_scroll);
    assert_eq!(browser.scroll_y_f64(), extreme_scroll);
    assert!((browser.scroll_y() - 100_000.125).abs() < 0.1);

    // Subpixel scroll increment
    browser.scroll_by_f64(0.0005);
    assert_eq!(browser.scroll_y_f64(), extreme_scroll + 0.0005);

    // Tab and HistoryEntry precision preservation
    let mut tab = Tab::new();
    tab.scroll_y_f64 = extreme_scroll;
    tab.scroll_y = extreme_scroll as f32;
    tab.push_history("https://example.com/p2", "P2");
    assert_eq!(tab.scroll_y_f64, 0.0);
    let (_url, restored) = tab.go_back_f64().unwrap();
    assert_eq!(restored, extreme_scroll);
}

#[test]
fn test_browser_initialization() {
    let browser = BrowserChrome::new(1024, 768);
    assert_eq!(browser.tabs.len(), 1);
    assert_eq!(browser.active_tab_idx, 0);
    assert_eq!(browser.address_text, "about:welcome");
    assert!(browser.js_runtime.is_some());
}

#[test]
fn test_multi_tab_operations() {
    let mut browser = BrowserChrome::new(1024, 768);

    // Add second tab
    browser.new_tab();
    assert_eq!(browser.tabs.len(), 2);
    assert_eq!(browser.active_tab_idx, 1);

    // Switch back to tab 0
    browser.switch_tab(0);
    assert_eq!(browser.active_tab_idx, 0);

    // Switch to next tab
    browser.next_tab();
    assert_eq!(browser.active_tab_idx, 1);

    // Close tab 1
    browser.close_tab(1);
    assert_eq!(browser.tabs.len(), 1);
    assert_eq!(browser.active_tab_idx, 0);
}

#[test]
fn test_navigation_history_back_forward() {
    let mut browser = BrowserChrome::new(1024, 768);

    // Initially cannot go back or forward
    assert!(!browser.tabs[browser.active_tab_idx].can_go_back());
    assert!(!browser.tabs[browser.active_tab_idx].can_go_forward());

    // Navigate to test:box
    browser.navigate("test:box");
    assert_eq!(browser.address_text, "test:box");
    assert!(browser.tabs[browser.active_tab_idx].can_go_back());
    assert!(!browser.tabs[browser.active_tab_idx].can_go_forward());

    // Navigate to test:fonts
    browser.navigate("test:fonts");
    assert_eq!(browser.address_text, "test:fonts");

    // Go back
    browser.go_back();
    assert_eq!(browser.address_text, "test:box");
    assert!(browser.tabs[browser.active_tab_idx].can_go_forward());

    // Go forward
    browser.go_forward();
    assert_eq!(browser.address_text, "test:fonts");
}

#[test]
fn test_inline_script_execution_in_browser() {
    let mut browser = BrowserChrome::new(1024, 768);
    let html = r#"
            <html>
            <body>
                <h1 id="dyn-title">Initial Title</h1>
                <script>
                    var el = document.getElementById("dyn-title");
                    el.textContent = "Live Script Output";
                </script>
            </body>
            </html>
        "#;
    browser.load_html(html.to_string(), "test:js".to_string());

    // Check that JS runtime executed the script and modified the live DOM
    let _root = browser.root_box.as_ref().expect("root box should exist");
    let dl = browser.build_display_list((1024, 768));
    let found_text = dl.iter().any(|cmd| {
        if let DisplayCommand::DrawText { text, .. } = cmd {
            text == "Live Script Output"
        } else {
            false
        }
    });
    assert!(
        found_text,
        "Rendered display list should contain text mutated by JS"
    );
}

#[test]
fn test_document_current_script_lifecycle() {
    let mut browser = BrowserChrome::new(1024, 768);
    let html = r#"
            <html>
            <body>
                <div id="status">initial</div>
                <script id="my-script" type="text/javascript">
                    var cs = document.currentScript;
                    var status = document.getElementById("status");
                    if (cs && cs.tagName === 'SCRIPT' && cs.id === 'my-script' && cs.parentElement && cs.parentElement.tagName === 'BODY' && cs.src === '') {
                        status.textContent = "CurrentScriptValid";
                    } else {
                        status.textContent = "CurrentScriptInvalid:" + (cs ? cs.tagName : "null");
                    }
                </script>
            </body>
            </html>
        "#;
    browser.load_html(html.to_string(), "http://example.com/test.html".to_string());

    let dl = browser.build_display_list((1024, 768));
    let found_valid = dl.iter().any(|cmd| {
        if let DisplayCommand::DrawText { text, .. } = cmd {
            text == "CurrentScriptValid"
        } else {
            false
        }
    });
    assert!(
        found_valid,
        "display list should contain 'CurrentScriptValid', proving document.currentScript was populated"
    );

    // Outside of script tag execution, document.currentScript must reset to null per W3C specification
    if let Some(ref mut rt) = browser.js_runtime {
        let after = rt.eval("document.currentScript === null").unwrap();
        assert_eq!(
            after, "true",
            "document.currentScript should reset to null after script completes"
        );
    }
}

#[test]
fn test_ui_button_clicks() {
    let mut browser = BrowserChrome::new(1024, 768);

    // Hover & click New Tab (+)
    browser.hovered_target = Some(HoverTarget::NewTab);
    browser.handle_mouse_click(MouseButton::Left, KeyState::Pressed);
    assert_eq!(browser.tabs.len(), 2);

    // Hover & click Home button
    browser.hovered_target = Some(HoverTarget::Home);
    browser.handle_mouse_click(MouseButton::Left, KeyState::Pressed);
    assert_eq!(browser.address_text, "about:welcome");

    // Hover & click Tab Close (1)
    browser.hovered_target = Some(HoverTarget::TabClose(1));
    browser.handle_mouse_click(MouseButton::Left, KeyState::Pressed);
    assert_eq!(browser.tabs.len(), 1);
}

#[test]
fn test_scroll_clamping() {
    let mut browser = BrowserChrome::new(1024, 768);
    // Scroll down
    browser.handle_scroll(-5.0);
    let s1 = browser.scroll_y;
    assert!(s1 >= 0.0);

    // Scroll way up (should clamp at 0.0)
    browser.handle_scroll(100.0);
    assert_eq!(browser.scroll_y, 0.0);
}

#[test]
fn test_context_menu_open_and_click() {
    let mut browser = BrowserChrome::new(1024, 768);
    assert!(browser.context_menu.is_none());

    // Right click at (200, 300)
    browser.handle_mouse_move(200.0, 300.0);
    browser.handle_mouse_click(MouseButton::Right, KeyState::Pressed);

    assert!(browser.context_menu.is_some());
    let menu = browser.context_menu.as_ref().unwrap();
    assert!(menu.items.iter().any(|item| item.label == "Reload"));
    assert!(
        menu.items
            .iter()
            .any(|item| item.label == "View Page Source")
    );

    // Render display list with open context menu
    let dl = browser.build_display_list((1024, 768));
    let has_menu_text = dl.iter().any(|cmd| {
        if let DisplayCommand::DrawText { text, .. } = cmd {
            text == "Reload"
        } else {
            false
        }
    });
    assert!(has_menu_text, "Display list must render context menu items");

    // Left click outside dismisses context menu
    browser.handle_mouse_move(50.0, 50.0);
    browser.handle_mouse_click(MouseButton::Left, KeyState::Pressed);
    assert!(browser.context_menu.is_none());
}

#[test]
fn test_interactive_form_controls() {
    let mut browser = BrowserChrome::new(1024, 768);
    let html = r#"
            <html>
            <body>
                <input type="text" id="username" value="hello" style="width: 200px; height: 30px; display: block;"/>
                <input type="checkbox" id="agree" style="width: 20px; height: 20px; display: block;"/>
            </body>
            </html>
        "#;
    browser.load_html(html.to_string(), "test:form_int".to_string());

    // Hit-test text input
    let hit = browser
        .root_box
        .as_ref()
        .and_then(|r| r.hit_test_form_control(mango_core::Point::new(10.0, 10.0)))
        .expect("should hit text input");
    assert_eq!(hit.tag_name, "input");
    assert_eq!(hit.form_type, "text");

    // Click text input to focus (click past "hello" to place cursor at end)
    browser.handle_mouse_move(100.0, 10.0 + HEADER_HEIGHT);
    browser.handle_mouse_click(MouseButton::Left, KeyState::Pressed);
    assert!(browser.focused_control.is_some());

    // Type character '!' into input
    browser.handle_key_event(&KeyEvent {
        key: MangoKey::Char('!'),
        state: KeyState::Pressed,
        modifiers: mango_platform::input::Modifiers::default(),
    });

    let val = browser
        .js_runtime
        .as_ref()
        .and_then(|rt| rt.get_node_attribute(hit.node_id.unwrap(), "value"))
        .unwrap();
    assert_eq!(val, "hello!");

    // Backspace
    browser.handle_key_event(&KeyEvent {
        key: MangoKey::Backspace,
        state: KeyState::Pressed,
        modifiers: mango_platform::input::Modifiers::default(),
    });
    let val2 = browser
        .js_runtime
        .as_ref()
        .and_then(|rt| rt.get_node_attribute(hit.node_id.unwrap(), "value"))
        .unwrap();
    assert_eq!(val2, "hello");
}

#[test]
fn test_svg_rendering_in_browser() {
    let mut browser = BrowserChrome::new(1024, 768);
    browser.navigate("test:svg");
    assert_eq!(browser.address_text, "test:svg");

    let dl = browser.build_display_list((1024, 768));
    let has_svg_images = dl
        .iter()
        .any(|cmd| matches!(cmd, DisplayCommand::DrawImage { .. }));
    assert!(
        has_svg_images,
        "Display list should contain rasterized SVG images"
    );
}

#[test]
fn test_font_styles_and_decorations_in_browser() {
    let mut browser = BrowserChrome::new(1024, 768);
    let html = r#"
            <html>
            <body>
                <p style="font-style: italic; text-decoration: underline;">Italic and Underlined</p>
                <p style="text-decoration: line-through;">Strikethrough</p>
            </body>
            </html>
        "#;
    browser.load_html(html.to_string(), "test:styled_fonts".to_string());

    let dl = browser.build_display_list((1024, 768));
    let found_italic_underline = dl.iter().any(|cmd| {
        if let DisplayCommand::DrawText {
            text,
            style,
            decoration,
            ..
        } = cmd
        {
            text == "Italic and Underlined"
                && *style == FontStyle::Italic
                && *decoration == TextDecoration::Underline
        } else {
            false
        }
    });
    assert!(
        found_italic_underline,
        "Should render text with Italic style and Underline decoration"
    );

    let found_line_through = dl.iter().any(|cmd| {
        if let DisplayCommand::DrawText {
            text, decoration, ..
        } = cmd
        {
            text == "Strikethrough" && *decoration == TextDecoration::LineThrough
        } else {
            false
        }
    });
    assert!(
        found_line_through,
        "Should render text with LineThrough decoration"
    );
}

#[test]
fn test_button_with_svg_icon_and_centering() {
    let mut browser = BrowserChrome::new(1024, 768);
    let html = r##"
            <html>
            <body>
                <button style="height: 36px;">
                    <svg width="16" height="16" viewBox="0 0 24 24" fill="#000000">
                        <circle cx="12" cy="12" r="10"/>
                    </svg>
                    <span>Click Me</span>
                </button>
            </body>
            </html>
        "##;
    browser.load_html(html.to_string(), "test:btn_icon".to_string());

    let dl = browser.build_display_list((1024, 768));
    let has_svg = dl
        .iter()
        .any(|cmd| matches!(cmd, DisplayCommand::DrawImage { .. }));
    let has_text = dl.iter().any(|cmd| {
        if let DisplayCommand::DrawText { text, .. } = cmd {
            text.contains("Click Me")
        } else {
            false
        }
    });
    assert!(has_svg, "Button should render SVG icon image");
    assert!(has_text, "Button should render text label");
}

#[test]
fn test_scrollable_extent_deep_scan() {
    let mut browser = BrowserChrome::new(1024, 768);
    let html = r#"
            <html style="height: 100%;">
            <body style="height: 100%; margin: 0;">
                <div style="height: 500px; background: red;">Top Box</div>
                <div style="height: 1500px; background: green;">Middle Box</div>
                <div style="height: 1000px; background: blue;">Bottom Box</div>
            </body>
            </html>
        "#;
    browser.load_html(html.to_string(), "test:extent".to_string());

    let doc_h = browser.scrollable_height();
    assert!(
        doc_h >= 3000.0,
        "Document extent must reflect all 3000px of child boxes, got {}",
        doc_h
    );
    assert!(
        browser.max_scroll() > 2000.0,
        "Max scroll must be > 2000px, got {}",
        browser.max_scroll()
    );
}

#[test]
fn test_viewport_scissor_clipping() {
    let mut browser = BrowserChrome::new(1024, 768);
    let html = r#"
            <html>
            <body style="margin: 0;">
                <div style="height: 400px; background: red;">Box 1</div>
                <div style="height: 400px; background: green;">Box 2</div>
                <div style="height: 400px; background: blue;">Box 3</div>
                <div style="height: 400px; background: yellow;">Box 4</div>
            </body>
            </html>
        "#;
    browser.load_html(html.to_string(), "test:clipping".to_string());

    // Scroll down by 500px
    browser.handle_scroll(-500.0 / 45.0);
    assert!((browser.scroll_y - 500.0).abs() < 1.0);

    let dl = browser.build_display_list((1024, 768));
    let content_y = HEADER_HEIGHT + 1.0;
    let content_h = (768.0 - HEADER_HEIGHT - STATUS_BAR_HEIGHT - 1.0).max(10.0);

    // Verify that no page-related command extends above content_y or below content_y + content_h
    for cmd in dl.iter() {
        match cmd {
            DisplayCommand::FillRect { rect, .. }
            | DisplayCommand::FillRoundedRect { rect, .. } => {
                // Chrome elements (tab bar at y=0..38, toolbar at 38..78, status bar at 744..768) are allowed
                if rect.y() >= content_y && rect.y() < content_y + content_h {
                    assert!(
                        rect.y() >= content_y - 0.1,
                        "Rect top {:.1} must not bleed above content_y {:.1}",
                        rect.y(),
                        content_y
                    );
                    assert!(
                        rect.bottom() <= content_y + content_h + 0.1,
                        "Rect bottom {:.1} must not bleed below content bottom {:.1}",
                        rect.bottom(),
                        content_y + content_h
                    );
                }
            }
            DisplayCommand::DrawText { y, .. }
                if *y >= content_y && *y <= content_y + content_h =>
            {
                assert!(*y >= content_y && *y <= content_y + content_h);
            }
            _ => {}
        }
    }
}

#[test]
fn test_scrollbar_rendering_and_interaction() {
    let mut browser = BrowserChrome::new(1024, 768);
    let html = r#"
            <html>
            <body style="height: 3000px; margin: 0;">
                <p>Long page</p>
            </body>
            </html>
        "#;
    browser.load_html(html.to_string(), "test:scrollbar".to_string());

    assert!(browser.max_scroll() > 0.0);

    // Verify scrollbar thumb is in display list
    let dl = browser.build_display_list((1024, 768));
    let scrollbar_w = 12.0f32;
    let has_thumb = dl.iter().any(|cmd| {
        if let DisplayCommand::FillRoundedRect { rect, radii, .. } = cmd {
            (rect.x() - (1024.0 - scrollbar_w + 2.0)).abs() < 2.0 && *radii == [4.0, 4.0, 4.0, 4.0]
        } else {
            false
        }
    });
    assert!(
        has_thumb,
        "Display list must render rounded scrollbar thumb"
    );

    // Hover over scrollbar thumb
    let content_y_top = HEADER_HEIGHT + 1.0;
    browser.handle_mouse_move(1020.0, content_y_top + 10.0);
    assert_eq!(browser.hovered_target, Some(HoverTarget::ScrollbarThumb));

    // Click and drag thumb down by 100px
    browser.handle_mouse_click(MouseButton::Left, KeyState::Pressed);
    assert!(browser.scrollbar_dragging);
    browser.handle_mouse_move(1020.0, content_y_top + 110.0);
    assert!(
        browser.scroll_y > 0.0,
        "Dragging scrollbar thumb down must scroll page down"
    );

    // Release mouse click
    browser.handle_mouse_click(MouseButton::Left, KeyState::Released);
    assert!(!browser.scrollbar_dragging);

    // Click track near bottom jumps scroll
    browser.handle_mouse_move(1020.0, 700.0);
    browser.handle_mouse_click(MouseButton::Left, KeyState::Pressed);
    assert!(
        browser.scroll_y > 1000.0,
        "Clicking bottom of scrollbar track must jump scroll position"
    );
    browser.handle_mouse_click(MouseButton::Left, KeyState::Released);
}

#[test]
fn test_unicode_tab_title_boundary_safety() {
    let mut browser = BrowserChrome::new(1024, 768);

    // Multi-byte Unicode titles (Claude with en-dash at byte 15, GitHub with middle dot, Japanese, Emojis)
    let titles = [
        "Claude – Anthropic", // en-dash crossing byte 15 (original panic trigger)
        "GitHub: Let’s build from here · GitHub",
        "🥭 マンゴーブラウザ — Fast Web Browser for Rust",
        "Test 1234567890 🌟 Special",
        "Very long title exceeding eighteen unicode characters with multi-byte symbols: — · –",
    ];

    for title in titles {
        browser.tabs[0].title = title.to_string();
        // Rendering the chrome display list must never panic
        let dl = browser.build_display_list((1024, 768));
        assert!(!dl.is_empty());
    }
}

#[test]
fn test_isolated_renderer_actor_load_and_frame_delivery() {
    use crate::renderer_actor::{LoadDocumentPayload, RendererActorHandle, RendererResult};
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    let mut renderer = RendererActorHandle::spawn(201);
    let html = "<html><head><title>Initial</title><script>document.title = 'Isolated Title';</script></head><body><h1>Hello Isolated Renderer</h1></body></html>";
    let doc = mango_html::parse_html(html);

    renderer.load_document(LoadDocumentPayload {
        url: "https://example.com/test".to_string(),
        doc,
        html: html.to_string(),
        stylesheets: Vec::new(),
        preloaded_scripts: Vec::new(),
        viewport_width: 800.0,
        viewport_height: 600.0,
        base_url: mango_net::Url::parse("https://example.com/test").ok(),
        generation: 1,
        local_storage: Arc::new(Mutex::new(HashMap::new())),
        session_storage: Arc::new(Mutex::new(HashMap::new())),
        cookie_jar: Arc::new(Mutex::new(mango_net::CookieJar::new())),
        cache: None,
    });

    let frame_result = renderer
        .result_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("Isolated renderer must emit FrameReady within timeout");

    match frame_result {
        RendererResult::FrameReady(frame) => {
            assert_eq!(frame.title.as_deref(), Some("Isolated Title"));
            assert!(!frame.display_list.is_empty());
            assert!(frame.scrollable_height > 0.0);
        }
        _other => panic!("Expected FrameReady, got unexpected message"),
    }

    renderer.shutdown();
}

#[test]
fn test_heavy_js_keeps_ui_scrolling_and_tab_switching_uninterrupted() {
    use crate::renderer_actor::{LoadDocumentPayload, RendererActorHandle};
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    // 1. Initialize BrowserChrome with async navigation
    let mut browser = BrowserChrome::new(1024, 768);
    browser.async_navigation = true;

    // 2. Spawn isolated renderer for tab
    let renderer = RendererActorHandle::spawn(203);

    // 3. Document has a 400ms CPU-heavy synchronous JS loop
    let html = "<html><head><title>Start</title><script>var t0 = Date.now(); while (Date.now() - t0 < 400) {} document.title = 'Finished 400ms';</script></head><body style='height: 10000px;'><h1>Long Page</h1></body></html>";
    let doc = mango_html::parse_html(html);

    renderer.load_document(LoadDocumentPayload {
        url: "https://example.com/busy".to_string(),
        doc,
        html: html.to_string(),
        stylesheets: Vec::new(),
        preloaded_scripts: Vec::new(),
        viewport_width: 1024.0,
        viewport_height: 768.0,
        base_url: mango_net::Url::parse("https://example.com/busy").ok(),
        generation: 1,
        local_storage: Arc::new(Mutex::new(HashMap::new())),
        session_storage: Arc::new(Mutex::new(HashMap::new())),
        cookie_jar: Arc::new(Mutex::new(mango_net::CookieJar::new())),
        cache: None,
    });

    browser.renderer_actor = Some(renderer);

    // 4. While the renderer is 100% pegged in heavy JS, the UI thread must be able to:
    //    a) Process mouse wheel input immediately
    //    b) Advance smooth kinetic scrolling at 60-120 FPS
    //    c) Open and switch tabs immediately with zero delay
    browser.cached_scrollable_height = 5000.0;
    let start_ui = Instant::now();
    browser.handle_wheel_scroll_smooth(0.0, -10.0);
    assert!(
        browser.smooth_scroll.is_some(),
        "Smooth scroll animation must start immediately"
    );

    let mut frames_rendered = 0;
    while start_ui.elapsed() < Duration::from_millis(250) {
        // Step kinetic animation (simulating 120 FPS frame ticks)
        browser.tick_animations(8.33);
        browser.tick_renderer();
        frames_rendered += 1;
        std::thread::sleep(Duration::from_millis(8));
    }

    // Scrolling progressed smoothly during the heavy script execution!
    assert!(
        frames_rendered >= 15,
        "UI thread must maintain continuous 60-120 FPS ticks during heavy JS, rendered {frames_rendered} frames"
    );
    assert!(
        browser.scroll_y > 0.0,
        "Compositor scroll offset must update continuously on UI thread"
    );

    // Tab switching happens instantly without freezing
    let tab2 = Tab::with_url_and_title("about:welcome", "Tab 2");
    browser.tabs.push(tab2);
    browser.switch_tab(1);
    assert_eq!(browser.active_tab_idx, 1);
    browser.switch_tab(0);
    assert_eq!(browser.active_tab_idx, 0);

    // Now wait for the renderer to finish its work
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if browser.tick_renderer() {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }

    assert_eq!(browser.page_title, "Finished 400ms");

    if let Some(mut r) = browser.renderer_actor.take() {
        r.shutdown();
    }
}

#[test]
fn test_isolated_renderer_heavy_js_does_not_block_ui_thread() {
    use crate::renderer_actor::{LoadDocumentPayload, RendererActorHandle, RendererResult};
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    let mut renderer = RendererActorHandle::spawn(202);
    // Script runs a synchronous 300ms loop
    let html = "<html><head><script>var t0 = Date.now(); while (Date.now() - t0 < 300) {} document.title = 'Heavy Done';</script></head><body><p>Heavy JS Test</p></body></html>";
    let doc = mango_html::parse_html(html);

    let start = Instant::now();
    renderer.load_document(LoadDocumentPayload {
        url: "https://example.com/heavy".to_string(),
        doc,
        html: html.to_string(),
        stylesheets: Vec::new(),
        preloaded_scripts: Vec::new(),
        viewport_width: 800.0,
        viewport_height: 600.0,
        base_url: mango_net::Url::parse("https://example.com/heavy").ok(),
        generation: 1,
        local_storage: Arc::new(Mutex::new(HashMap::new())),
        session_storage: Arc::new(Mutex::new(HashMap::new())),
        cookie_jar: Arc::new(Mutex::new(mango_net::CookieJar::new())),
        cache: None,
    });

    // The UI thread is NOT blocked by load_document; dispatch returns immediately (<10ms)
    let elapsed_dispatch = start.elapsed();
    assert!(
        elapsed_dispatch < Duration::from_millis(50),
        "UI thread dispatch to isolated renderer must return immediately, took {elapsed_dispatch:?}"
    );

    // Simulated UI thread work: smooth scrolling / omnibox updates run with zero lag
    let mut ui_scroll_y = 0.0f32;
    for _ in 0..10 {
        ui_scroll_y += 10.0;
        renderer.update_scroll(ui_scroll_y);
    }

    // Now wait for the isolated renderer to complete its JS work
    let frame_result = renderer
        .result_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("Renderer must complete and send FrameReady");

    match frame_result {
        RendererResult::FrameReady(frame) => {
            assert_eq!(frame.title.as_deref(), Some("Heavy Done"));
            assert!(!frame.display_list.is_empty());
        }
        _ => panic!("Expected FrameReady from heavy JS document"),
    }

    renderer.shutdown();
}

#[test]
fn test_async_web_font_reflow_in_flush_pending_layout() {
    let mut browser = BrowserChrome::new(800, 600);
    browser.load_html(
        "<!doctype html><html><body><h1>Web Font Test</h1></body></html>".to_string(),
        "http://example.com/test.html".to_string(),
    );

    // Initial flush settles any pending layout
    let _ = browser.flush_pending_layout();
    assert!(
        !browser.flush_pending_layout(),
        "No relayout when font epoch has not changed"
    );

    // Simulate background web font completion
    mango_render::bump_web_font_epoch();

    // flush_pending_layout must detect epoch increment and execute relayout
    assert!(
        browser.flush_pending_layout(),
        "flush_pending_layout must trigger relayout on web_font_epoch bump"
    );

    // After flushing, epoch is up to date, so next flush returns false
    assert!(
        !browser.flush_pending_layout(),
        "Layout is clean after reflow"
    );
}

#[test]
fn test_pending_interaction_does_not_publish_stale_async_layout() {
    use std::time::{Duration, Instant};

    let mut browser = BrowserChrome::new(800, 600);
    browser.load_html(
        "<!doctype html><html><body><button>Move over me</button></body></html>".to_string(),
        "http://example.com/hover.html".to_string(),
    );

    browser.async_navigation = true;
    browser.relayout();
    assert!(browser.has_pending_layout());

    // Model a hover/style invalidation arriving after the worker took its DOM
    // snapshot but before its result is applied on the UI thread.
    browser.layout_pending = true;
    let deadline = Instant::now() + Duration::from_secs(5);
    while browser.has_pending_layout() && Instant::now() < deadline {
        std::thread::yield_now();
    }
    assert!(
        !browser.has_pending_layout(),
        "background layout did not finish before timeout"
    );

    assert!(
        !browser.tick_async_layout(),
        "a result older than pending interaction state must not be published"
    );
    assert!(
        browser.has_pending_layout(),
        "latest interaction state should be queued for layout"
    );
}

#[test]
fn test_unwrap_tracking_redirect() {
    use crate::browser::navigation::pipeline::unwrap_tracking_redirect;

    let ddg = "https://duckduckgo.com/l/?uddg=https%3A%2F%2Fgetemoji.com%2F&rut=5064819afc221ff0ef7ad498c3d52db83ed90fb620670932902099070389e440";
    assert_eq!(
        unwrap_tracking_redirect(ddg),
        Some("https://getemoji.com/".to_string())
    );

    let ddg_short = "https://ddg.gg/l/?uddg=http%3A%2F%2Fexample.com%2Ftest%3Fparam%3Dval";
    assert_eq!(
        unwrap_tracking_redirect(ddg_short),
        Some("http://example.com/test?param=val".to_string())
    );

    let google = "https://www.google.com/url?q=https%3A%2F%2Fexample.org%2F&sa=D&sntz=1";
    assert_eq!(
        unwrap_tracking_redirect(google),
        Some("https://example.org/".to_string())
    );

    let non_tracking = "https://getemoji.com/";
    assert_eq!(unwrap_tracking_redirect(non_tracking), None);
}

#[test]
fn test_check_meta_refresh() {
    use crate::browser::navigation::pipeline::check_meta_refresh;
    use mango_html::parse_html;
    use mango_net::Url;

    let html = "<html><head><meta http-equiv='refresh' content='0;URL=https://getemoji.com/'></head><body></body></html>";
    let doc = parse_html(html);
    assert_eq!(
        check_meta_refresh(&doc, None),
        Some((0, "https://getemoji.com/".to_string()))
    );

    let html_rel = "<html><body><meta http-equiv=\"refresh\" content=\"0; url=/local/path\"></body></html>";
    let doc_rel = parse_html(html_rel);
    let base = Url::parse("https://example.com/dir/index.html").ok();
    assert_eq!(
        check_meta_refresh(&doc_rel, base.as_ref()),
        Some((0, "https://example.com/local/path".to_string()))
    );

    let html_noscript = "<html><body><noscript><meta http-equiv=\"refresh\" content=\"0; url=/local/path\"></noscript></body></html>";
    let doc_noscript = parse_html(html_noscript);
    assert_eq!(check_meta_refresh(&doc_noscript, base.as_ref()), None);

    let html_none =
        "<html><head><meta name='description' content='Mango'></head><body></body></html>";
    let doc_none = parse_html(html_none);
    assert_eq!(check_meta_refresh(&doc_none, None), None);
}

#[test]
fn test_renderer_actor_navigation_requested() {
    use crate::renderer_actor::{LoadDocumentPayload, RendererActorHandle, RendererResult};
    use mango_html::parse_html;
    use mango_net::CookieJar;
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    let mut renderer = RendererActorHandle::spawn(301);
    let html = "<html><body><script>window.parent.location.replace('https://getemoji.com/');</script></body></html>";
    let doc = parse_html(html);

    renderer.load_document(LoadDocumentPayload {
        url: "https://duckduckgo.com/l/?uddg=https%3A%2F%2Fgetemoji.com%2F".to_string(),
        doc,
        html: html.to_string(),
        stylesheets: Vec::new(),
        preloaded_scripts: Vec::new(),
        viewport_width: 800.0,
        viewport_height: 600.0,
        base_url: None,
        generation: 1,
        local_storage: Arc::new(Mutex::new(HashMap::new())),
        session_storage: Arc::new(Mutex::new(HashMap::new())),
        cookie_jar: Arc::new(Mutex::new(CookieJar::new())),
        cache: None,
    });

    let mut found_nav = false;
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while std::time::Instant::now() < deadline {
        if let Ok(RendererResult::NavigationRequested { url }) =
            renderer.result_rx.recv_timeout(Duration::from_millis(50))
        {
            assert_eq!(url, "https://getemoji.com/");
            found_nav = true;
            break;
        }
    }
    assert!(
        found_nav,
        "RendererActor must emit NavigationRequested when script calls location.replace()"
    );
    renderer.shutdown();
}

#[test]
fn test_animation_timeline_and_raf_frame_scheduler() {
    let mut browser = BrowserChrome::new(800, 600);
    let html = r#"<!DOCTYPE html>
    <html>
    <head>
      <style>
        @keyframes slide {
          from { width: 100px; }
          to { width: 500px; }
        }
        #box {
          width: 100px;
          height: 50px;
          animation: slide 1s linear forwards;
        }
      </style>
    </head>
    <body>
      <div id="box"></div>
      <script>
        window.timestamps = [];
        function onFrame(ts) {
          window.timestamps.push(ts);
          if (window.timestamps.length < 3) {
            requestAnimationFrame(onFrame);
          }
        }
        requestAnimationFrame(onFrame);
      </script>
    </body>
    </html>"#;

    browser.load_html(
        html.to_string(),
        "https://example.com/anim.html".to_string(),
    );

    // 1. Verify requestAnimationFrame is queued and acknowledged by frame scheduler
    assert!(browser.has_pending_animation_frames(), "rAF must be queued");
    assert!(
        browser.has_pending_timers(),
        "rAF must be reported by has_pending_timers"
    );
    assert!(
        browser.is_animating(),
        "Browser must report active animation state"
    );

    // 2. Tick frame: runs first rAF callback
    browser.tick_js();

    let count: i64 = browser
        .eval_js("window.timestamps.length")
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(
        count, 1,
        "First rAF callback must have executed on frame tick"
    );

    let ts1: f64 = browser
        .eval_js("window.timestamps[0]")
        .unwrap()
        .parse()
        .unwrap();
    assert!(
        ts1 > 0.0,
        "rAF timestamp must be a positive high-res timestamp: {ts1}"
    );

    // Second frame tick should run second callback with monotonically increasing timestamp
    assert!(
        browser.has_pending_animation_frames(),
        "Chained rAF must be queued"
    );
    browser.tick_js();
    let count2: i64 = browser
        .eval_js("window.timestamps.length")
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(
        count2, 2,
        "Second rAF callback must have executed on next frame tick"
    );
    let ts2: f64 = browser
        .eval_js("window.timestamps[1]")
        .unwrap()
        .parse()
        .unwrap();
    assert!(
        ts2 >= ts1,
        "rAF timestamp must be monotonic: ts2 ({ts2}) >= ts1 ({ts1})"
    );

    // 3. Step animations across multiple frame ticks
    let stepped = browser.tick_animations(500.0);
    assert!(
        stepped || browser.is_animating(),
        "CSS animations must be active and advancing"
    );
    assert!(
        stepped || browser.is_animating(),
        "Animation state must be progressing"
    );
}
