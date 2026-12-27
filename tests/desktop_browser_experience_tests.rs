//! Integration tests for Desktop Browser Experience (Path 3) and Multi-Process Isolation (Path 4).

use std::fs;

use mango_browser::browser::BrowserChrome;
use mango_browser::browser::bookmarks::BookmarkStore;
use mango_browser::browser::downloads::DownloadManager;
use mango_browser::browser::history::HistoryStore;
use mango_browser::browser::omnibox::{OmniboxCompleter, OmniboxKind, is_likely_url};
use mango_browser::devtools::elements::build_inspector_tree;
use mango_html::dom::Document;
use mango_ipc::{IpcEndpoint, IpcMessage, ProcessType};

#[test]
fn test_history_persistence_and_scoring() {
    let temp_dir = std::env::temp_dir().join(format!("mango_hist_test_{}", std::process::id()));
    let file = temp_dir.join("history.json");

    let mut store = HistoryStore::new();
    store.record_visit("https://crates.io", "Rust Package Registry");
    store.record_visit("https://crates.io", "Rust Package Registry");
    store.record_typed_visit("https://crates.io", "Rust Package Registry");
    store.record_visit("https://docs.rs", "Rust Documentation");

    assert_eq!(store.len(), 2);
    let crates_entry = store.get("https://crates.io").expect("found crates.io");
    assert_eq!(crates_entry.visit_count, 3);
    assert_eq!(crates_entry.typed_count, 1);

    store.save_to_file(&file).expect("save succeeds");
    let loaded = HistoryStore::load_from_file(&file).expect("load succeeds");
    assert_eq!(loaded.len(), 2);

    let search_results = loaded.search("rust", 5);
    assert_eq!(search_results.len(), 2);
    assert_eq!(search_results[0].url, "https://crates.io");

    let _ = fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_bookmarks_netscape_format_roundtrip() {
    let mut store = BookmarkStore::new();
    let dev_folder = store.add_folder(Some(1), "Development");
    store.add_bookmark(Some(dev_folder), "GitHub", "https://github.com");
    store.add_bookmark(Some(dev_folder), "Rust", "https://www.rust-lang.org");
    store.add_bookmark(Some(1), "DuckDuckGo", "https://duckduckgo.com");

    let html = store.export_netscape_html();
    assert!(html.contains("<!DOCTYPE NETSCAPE-Bookmark-file-1>"));
    assert!(html.contains("<H3 ADD_DATE=\""));
    assert!(html.contains("Development</H3>"));
    assert!(html.contains("HREF=\"https://github.com\""));

    let mut restored = BookmarkStore::new();
    let count = restored.import_netscape_html(&html);
    assert_eq!(count, 3);
    assert!(restored.find_by_url("https://github.com").is_some());
    assert!(restored.find_by_url("https://www.rust-lang.org").is_some());
    assert!(restored.find_by_url("https://duckduckgo.com").is_some());
}

#[test]
fn test_omnibox_unified_classification() {
    let mut history = HistoryStore::new();
    history.record_visit("https://news.ycombinator.com", "Hacker News");

    let mut bookmarks = BookmarkStore::new();
    bookmarks.add_bookmark(Some(1), "Google", "https://google.com");

    // 1. Direct URL check
    assert!(is_likely_url("google.com"));
    assert!(is_likely_url("localhost:3000"));
    assert!(!is_likely_url("search for rust"));

    // 2. Query classification
    let direct_matches = OmniboxCompleter::complete("google.com", &history, &bookmarks, None, 5);
    assert_eq!(direct_matches[0].kind, OmniboxKind::DirectUrl);
    assert_eq!(direct_matches[0].url, "https://google.com");

    // 3. Search query fallback
    let search_matches =
        OmniboxCompleter::complete("mango browser rust", &history, &bookmarks, None, 5);
    assert_eq!(search_matches[0].kind, OmniboxKind::Search);
    assert!(search_matches[0].url.contains("duckduckgo.com/?q="));
}

#[test]
fn test_download_manager_pipeline() {
    let mut mgr = DownloadManager::new();
    let temp_dir = std::env::temp_dir();

    let id = mgr.start_download(
        "https://example.com/installer.tar.gz",
        "installer.tar.gz",
        &temp_dir,
        Some(2048),
    );

    mgr.on_data_received(id, 1024);
    assert_eq!(mgr.get(id).unwrap().progress_percentage(), Some(50.0));

    assert!(mgr.pause(id));
    assert_eq!(
        mgr.get(id).unwrap().state,
        mango_browser::browser::downloads::DownloadState::Paused
    );

    assert!(mgr.resume(id));
    mgr.on_data_received(id, 1024);
    assert_eq!(
        mgr.get(id).unwrap().state,
        mango_browser::browser::downloads::DownloadState::Completed
    );
}

#[test]
fn test_devtools_inspector_and_console() {
    let mut doc = Document::new();
    let html = doc.create_element("html", Vec::new());
    let body = doc.create_element("body", Vec::new());
    let btn = doc.create_element("button", vec![("id".into(), "submit-btn".to_string())]);
    let txt = doc.create_text("Submit Form");

    doc.append_child(btn, txt);
    doc.append_child(body, btn);
    doc.append_child(html, body);

    let tree = build_inspector_tree(&doc, html).expect("inspector tree built");
    assert_eq!(tree.tag_name, "html");
    assert_eq!(
        tree.children[0].children[0].format_tag(),
        "<button id=\"submit-btn\">"
    );

    let mut browser = BrowserChrome::new(800, 600);
    let (entry, res) = browser.eval_devtools_console("40 + 2");
    assert!(res.is_ok());
    assert_eq!(res.unwrap(), "42");
    assert_eq!(entry.level, mango_browser::devtools::ConsoleLevel::Log);
}

#[test]
fn test_multi_process_ipc_message_exchange() {
    let (ep_browser, ep_renderer) = IpcEndpoint::create_pair();

    let init_msg = IpcMessage::Init {
        process_id: 42,
        process_type: ProcessType::Renderer,
        site: "https://example.com".to_string(),
    };

    ep_browser.send(&init_msg).expect("browser sends init");
    let received = ep_renderer
        .try_recv()
        .expect("try_recv succeeds")
        .expect("renderer receives init");

    match received {
        IpcMessage::Init {
            process_id,
            process_type,
            site,
        } => {
            assert_eq!(process_id, 42);
            assert_eq!(process_type, ProcessType::Renderer);
            assert_eq!(site, "https://example.com");
        }
        other => panic!("Unexpected IPC message: {:?}", other),
    }

    let ack_msg = IpcMessage::InitAck { process_id: 42 };
    ep_renderer.send(&ack_msg).expect("renderer sends ack");
    let ack_received = ep_browser
        .try_recv()
        .expect("try_recv succeeds")
        .expect("browser receives ack");
    assert_eq!(ack_received, IpcMessage::InitAck { process_id: 42 });
}

#[test]
fn test_label_activation_and_checked_pseudo_selector() {
    let mut browser = BrowserChrome::new(1024, 768);
    let html = r#"
        <!DOCTYPE html>
        <html>
        <head>
        <style>
            label { display: block; width: 100px; height: 30px; }
            #content { display: none; }
            #toggle:checked ~ #content { display: block; }
        </style>
        </head>
        <body>
            <input type="checkbox" id="toggle">
            <label id="toggle-label" for="toggle">Menu</label>
            <div id="content">Dropdown Items</div>
        </body>
        </html>
    "#;
    browser.load_html(html.to_string(), "https://example.com/".to_string());

    let root = browser.root_box().expect("root box");
    fn find_box<'a>(
        b: &'a mango_layout::box_tree::LayoutBox,
        id: &str,
    ) -> Option<&'a mango_layout::box_tree::LayoutBox> {
        if b.get_attribute("id") == Some(id) {
            return Some(b);
        }
        for child in &b.children {
            if let Some(found) = find_box(child, id) {
                return Some(found);
            }
        }
        None
    }
    let label_box = find_box(root, "toggle-label").expect("found label box");
    let bb = label_box.dimensions.border_box();
    let lx = bb.x() + 10.0;
    let ly = bb.y() + 81.0 + 10.0;

    browser.handle_mouse_move(lx, ly);
    browser.handle_mouse_click(
        mango_platform::input::MouseButton::Left,
        mango_platform::input::KeyState::Pressed,
    );
    browser.handle_mouse_click(
        mango_platform::input::MouseButton::Left,
        mango_platform::input::KeyState::Released,
    );

    let doc = browser.active_document();
    let is_checked = doc
        .find_element_by_id(doc.root(), "toggle")
        .and_then(|node_id| {
            doc.get(node_id).and_then(|node| match &node.data {
                mango_html::dom::NodeData::Element(el) => Some(
                    el.get_attribute("data-mango-checked") == Some("true")
                        || el.get_attribute("checked").is_some(),
                ),
                _ => None,
            })
        })
        .unwrap_or(false);

    assert!(is_checked, "Checkbox must be checked after clicking label");

    let root = browser.root_box().expect("root box after click");
    let content_box = find_box(root, "content");
    assert!(
        content_box.is_some(),
        "Dropdown content must be displayed when checkbox is checked via label click"
    );
}

#[test]
fn test_clip_text_animated_text_finishes_and_renders() {
    let mut browser = BrowserChrome::new(800, 600);
    let html = r#"<!doctype html>
<html class="reftest-wait">
<style>
  .text {
    background-color: DeepPink;
    background-clip: text;
    font-size: 50px;
    font-family: sans-serif;
    font-weight: 600;
    color: transparent;
  }
  .text p {
    animation: fade-in 0.1s both;
  }
  @keyframes fade-in {
    from { opacity: 0; }
  }
</style>
<div class="text"><p>Text</p></div>
<script>
  const [animation] = document.querySelector(".text p").getAnimations();
  animation.finished.then(() => {
    document.documentElement.classList.remove("reftest-wait");
  });
</script>
</html>"#;
    browser.load_html(html.to_string(), "https://example.com/".to_string());
    for _ in 0..15 {
        let _ = browser.tick_animations(16.0);
        let _ = browser.tick_js();
        let _ = browser.flush_pending_layout();
    }
    let dl = browser.build_display_list((800, 600));
    let has_text = dl.iter().any(|cmd| {
        matches!(
            cmd,
            mango_render::display_list::DisplayCommand::DrawText { text, font_size, .. }
                if text.as_str() == "Text" && (*font_size - 50.0).abs() < 1.0
        )
    });
    assert!(
        has_text,
        "Display list must draw 'Text' after animation finishes"
    );
}
