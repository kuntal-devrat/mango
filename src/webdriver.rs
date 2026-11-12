//! Minimal W3C WebDriver server for the WPT harness.
//!
//! This is deliberately small: it exposes the commands `wptrunner` needs to
//! load a page, execute JavaScript, and take a viewport screenshot. It is
//! backed by the same `BrowserChrome` used by the headless renderer, so the
//! tests exercise the real engine rather than a separate test-only path.
//!
//! Start it with `headless --webdriver=<port>`.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

use serde_json::{Value, json};

use crate::browser::BrowserChrome;
use crate::chrome_ui::{HEADER_HEIGHT, STATUS_BAR_HEIGHT};

const PAGE_WIDTH: u32 = 800;
const PAGE_HEIGHT: u32 = 600;
const CONTENT_TOP: u32 = HEADER_HEIGHT as u32 + 1;
const SESSION_ID: &str = "mango-wpt-session";

fn window_height() -> u32 {
    PAGE_HEIGHT + CONTENT_TOP + STATUS_BAR_HEIGHT as u32
}

struct Driver {
    browser: Option<BrowserChrome>,
    current_frame: Option<String>,
}

impl Driver {
    fn new() -> Self {
        Self {
            browser: None,
            current_frame: None,
        }
    }

    fn ensure(&mut self) {
        if self.browser.is_none() {
            self.browser = Some(BrowserChrome::new(PAGE_WIDTH, window_height()));
            self.tick(10);
        }
    }

    fn reset(&mut self) {
        self.browser = None;
        self.current_frame = None;
        self.ensure();
    }

    fn tick(&mut self, turns: usize) {
        let Some(browser) = self.browser.as_mut() else {
            return;
        };
        for _ in 0..turns {
            let _ = browser.tick_js();
            let _ = browser.flush_pending_layout();
            let _ = browser.tick_animations(16.0);
            if browser.has_pending_image_fetches() {
                let _ = browser.drain_pending_images();
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn navigate(&mut self, url: &str) {
        self.ensure();
        let Some(browser) = self.browser.as_mut() else {
            return;
        };
        browser.navigate(url);
        browser.wait_for_navigation();
        // Give deferred scripts, stylesheets, fonts, and images a short chance
        // to settle. Tests that need longer are polled by the executor.
        self.tick(60);
    }

    fn evaluate(&mut self, script: &str, args: &Value) -> Result<Value, String> {
        self.ensure();
        let browser = self.browser.as_mut().ok_or("browser not initialised")?;
        let args = serde_json::to_string(args).unwrap_or_else(|_| "[]".to_string());
        let wrapped = if let Some(ref frame) = self.current_frame {
            format!(
                "(function() {{\nlet __f = (function() {{ try {{ return (window.frames[{frame}] || document.querySelector({frame})?.contentWindow); }} catch(e) {{ return null; }} }})();\nlet __win = __f || window;\nreturn (function() {{\n{script}\n}}).apply(__win, {args});\n}})()"
            )
        } else {
            format!("(function() {{\n{script}\n}}).apply(null, {args})")
        };
        let raw = browser.eval_js(&wrapped)?;
        Ok(normalise_js_value(&raw))
    }

    fn window_handles(&self) -> Vec<String> {
        let count = self.browser.as_ref().map(|b| b.tabs.len()).unwrap_or(1);
        (0..count).map(|i| format!("window-{i}")).collect()
    }

    fn current_window_handle(&self) -> String {
        let idx = self.browser.as_ref().map(|b| b.active_tab_idx).unwrap_or(0);
        format!("window-{idx}")
    }

    fn new_window(&mut self) -> Result<String, String> {
        self.ensure();
        let handle = {
            let browser = self.browser.as_mut().ok_or("browser not initialised")?;
            browser.new_tab();
            format!("window-{}", browser.active_tab_idx)
        };
        self.tick(10);
        Ok(handle)
    }

    fn switch_window(&mut self, handle: &str) -> Result<(), String> {
        self.ensure();
        {
            let browser = self.browser.as_mut().ok_or("browser not initialised")?;
            let idx: usize = handle
                .trim_start_matches("window-")
                .parse()
                .map_err(|_| format!("invalid window handle: {handle}"))?;
            if idx >= browser.tabs.len() {
                return Err(format!("no such window: {handle}"));
            }
            browser.switch_tab(idx);
        }
        self.tick(10);
        Ok(())
    }

    fn close_current_window(&mut self) -> Result<Vec<String>, String> {
        self.ensure();
        {
            let browser = self.browser.as_mut().ok_or("browser not initialised")?;
            browser.close_active_tab();
        }
        self.tick(10);
        Ok(self.window_handles())
    }

    fn find_element(&mut self, _using: &str, selector: &str) -> Result<Option<String>, String> {
        let script = r#"
            window.__mango_elements = window.__mango_elements || {};
            window.__mango_elem_seq = (window.__mango_elem_seq || 0) + 1;
            let el = document.querySelector(arguments[0]);
            if (!el) return null;
            let id = "elem-" + window.__mango_elem_seq;
            window.__mango_elements[id] = el;
            return id;
        "#;
        let res = self.evaluate(script, &json!([selector]))?;
        match res {
            Value::String(s) => Ok(Some(s)),
            _ => Ok(None),
        }
    }

    fn find_elements(&mut self, _using: &str, selector: &str) -> Result<Vec<String>, String> {
        let script = r#"
            window.__mango_elements = window.__mango_elements || {};
            window.__mango_elem_seq = window.__mango_elem_seq || 0;
            let nodes = document.querySelectorAll(arguments[0]);
            let ids = [];
            for (let i = 0; i < nodes.length; i++) {
                window.__mango_elem_seq++;
                let id = "elem-" + window.__mango_elem_seq;
                window.__mango_elements[id] = nodes[i];
                ids.push(id);
            }
            return ids;
        "#;
        let res = self.evaluate(script, &json!([selector]))?;
        if let Value::Array(arr) = res {
            Ok(arr
                .into_iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect())
        } else {
            Ok(Vec::new())
        }
    }

    fn click_element(&mut self, id: &str) -> Result<(), String> {
        let script = r#"
            let el = (window.__mango_elements || {})[arguments[0]];
            if (!el) throw new Error("no such element");
            if (typeof el.scrollIntoView === 'function') el.scrollIntoView();
            if (typeof el.click === 'function') el.click();
            el.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true, view: window }));
        "#;
        self.evaluate(script, &json!([id]))?;
        self.tick(10);
        Ok(())
    }

    fn send_keys_element(&mut self, id: &str, text: &str) -> Result<(), String> {
        let script = r#"
            let el = (window.__mango_elements || {})[arguments[0]];
            if (!el) throw new Error("no such element");
            if (typeof el.focus === 'function') el.focus();
            let val = arguments[1] || '';
            el.value = (el.value || '') + val;
            el.dispatchEvent(new Event('input', { bubbles: true }));
            el.dispatchEvent(new Event('change', { bubbles: true }));
        "#;
        self.evaluate(script, &json!([id, text]))?;
        self.tick(10);
        Ok(())
    }

    fn element_text(&mut self, id: &str) -> Result<String, String> {
        let script = r#"
            let el = (window.__mango_elements || {})[arguments[0]];
            if (!el) throw new Error("no such element");
            return el.innerText || el.textContent || '';
        "#;
        let val = self.evaluate(script, &json!([id]))?;
        Ok(val.as_str().unwrap_or("").to_string())
    }

    fn perform_actions(&mut self, actions: &Value) -> Result<(), String> {
        let script = r#"
            let actionList = arguments[0] || [];
            for (let source of actionList) {
                let type = source.type;
                let subActions = source.actions || [];
                if (type === 'wheel') {
                    for (let act of subActions) {
                        if (act.type === 'scroll') {
                            let target = document.elementFromPoint(act.x || 0, act.y || 0) || document;
                            let evt = new WheelEvent('wheel', {
                                bubbles: true,
                                cancelable: true,
                                view: window,
                                clientX: act.x || 0,
                                clientY: act.y || 0,
                                deltaX: act.deltaX || 0,
                                deltaY: act.deltaY || 0
                            });
                            target.dispatchEvent(evt);
                        }
                    }
                } else if (type === 'pointer') {
                    for (let act of subActions) {
                        if (act.type === 'pointerDown' || act.type === 'pointerUp') {
                            let target = document.elementFromPoint(act.x || 0, act.y || 0) || document.body;
                            let evtName = act.type === 'pointerDown' ? 'mousedown' : 'mouseup';
                            target.dispatchEvent(new MouseEvent(evtName, { bubbles: true, cancelable: true, clientX: act.x || 0, clientY: act.y || 0 }));
                            if (act.type === 'pointerUp') {
                                target.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true, clientX: act.x || 0, clientY: act.y || 0 }));
                            }
                        }
                    }
                } else if (type === 'key') {
                    for (let act of subActions) {
                        let target = document.activeElement || document.body;
                        let key = act.value || '';
                        let evtName = act.type === 'keyDown' ? 'keydown' : 'keyup';
                        target.dispatchEvent(new KeyboardEvent(evtName, { bubbles: true, cancelable: true, key: key }));
                    }
                }
            }
        "#;
        let acts = actions.get("actions").unwrap_or(actions);
        self.evaluate(script, &json!([acts]))?;
        self.tick(10);
        Ok(())
    }

    fn current_url(&self) -> String {
        self.browser
            .as_ref()
            .and_then(|b| b.active_tab().map(|t| t.url.clone()))
            .unwrap_or_else(|| "about:blank".to_string())
    }

    fn current_title(&self) -> String {
        self.browser
            .as_ref()
            .map(|b| b.page_title().to_string())
            .unwrap_or_default()
    }

    fn screenshot(&mut self) -> Result<String, String> {
        self.ensure();
        let browser = self.browser.as_mut().ok_or("browser not initialised")?;
        let height = window_height();
        let display_list = browser.build_display_list((PAGE_WIDTH, height));
        let mut pixels = vec![0u32; (PAGE_WIDTH * height) as usize];
        pixels.fill(mango_core::Color::rgb(255, 255, 255).to_argb_u32());
        mango_render::painter::paint(&display_list, &mut pixels, PAGE_WIDTH, height);

        let mut image = image::RgbImage::new(PAGE_WIDTH, PAGE_HEIGHT);
        for y in 0..PAGE_HEIGHT {
            for x in 0..PAGE_WIDTH {
                let pixel = pixels[((y + CONTENT_TOP) * PAGE_WIDTH + x) as usize];
                image.put_pixel(
                    x,
                    y,
                    image::Rgb([
                        ((pixel >> 16) & 0xff) as u8,
                        ((pixel >> 8) & 0xff) as u8,
                        (pixel & 0xff) as u8,
                    ]),
                );
            }
        }

        let mut png = Vec::new();
        let encoder = image::codecs::png::PngEncoder::new(&mut png);
        image::ImageEncoder::write_image(
            encoder,
            image.as_raw(),
            PAGE_WIDTH,
            PAGE_HEIGHT,
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|error| format!("PNG encode failed: {error}"))?;
        Ok(mango_net::websocket::base64_encode(&png))
    }
}

fn normalise_js_value(raw: &str) -> Value {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "undefined" {
        Value::Null
    } else if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
        value
    } else {
        Value::String(trimmed.to_string())
    }
}

fn error(status: u16, code: &str, message: impl Into<String>) -> (u16, Value) {
    (
        status,
        json!({
            "value": {
                "error": code,
                "message": message.into(),
                "stacktrace": ""
            }
        }),
    )
}

fn ok(value: Value) -> (u16, Value) {
    (200, json!({ "value": value }))
}

fn route(method: &str, path: &str, body: &Value, driver: &mut Driver) -> (u16, Value) {
    let parts: Vec<&str> = path
        .trim_matches('/')
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();

    let result = match (method, parts.as_slice()) {
        ("GET", ["status"]) => ok(json!({
            "ready": true,
            "message": "Mango WebDriver ready"
        })),
        ("POST", ["session"]) => {
            driver.reset();
            ok(json!({
                "sessionId": SESSION_ID,
                "capabilities": {
                    "browserName": "mango",
                    "browserVersion": env!("CARGO_PKG_VERSION"),
                    "platformName": std::env::consts::OS,
                    "acceptInsecureCerts": true,
                    "setWindowRect": true,
                    "pageLoadStrategy": "normal"
                }
            }))
        }
        ("DELETE", ["session", _]) => {
            driver.browser = None;
            ok(Value::Null)
        }
        ("POST", ["session", _, "url"]) => match body.get("url").and_then(Value::as_str) {
            Some(url) => {
                driver.navigate(url);
                ok(Value::Null)
            }
            None => error(400, "invalid argument", "missing url"),
        },
        ("GET", ["session", _, "url"]) => ok(Value::String(driver.current_url())),
        ("GET", ["session", _, "title"]) => ok(Value::String(driver.current_title())),
        ("GET", ["session", _, "source"]) => ok(Value::String(
            driver
                .browser
                .as_ref()
                .map(|browser| browser.current_html().to_string())
                .unwrap_or_default(),
        )),
        ("POST", ["session", _, "execute", "sync"]) => {
            let script = body.get("script").and_then(Value::as_str).unwrap_or("");
            let args = body
                .get("args")
                .cloned()
                .unwrap_or_else(|| Value::Array(Vec::new()));
            match driver.evaluate(script, &args) {
                Ok(value) => ok(value),
                Err(message) => error(500, "javascript error", message),
            }
        }
        ("GET", ["session", _, "screenshot"]) => match driver.screenshot() {
            Ok(data) => ok(Value::String(data)),
            Err(message) => error(500, "unable to capture screen", message),
        },
        ("GET", ["session", _, "window", "rect"]) => ok(json!({
            "x": 0, "y": 0, "width": PAGE_WIDTH, "height": PAGE_HEIGHT
        })),
        ("POST", ["session", _, "window", "rect"]) => ok(Value::Null),
        ("GET", ["session", _, "window", "handles"]) => ok(json!(driver.window_handles())),
        ("GET", ["session", _, "window"]) => ok(Value::String(driver.current_window_handle())),
        ("POST", ["session", _, "window", "new"]) => match driver.new_window() {
            Ok(handle) => ok(json!({ "handle": handle, "type": "tab" })),
            Err(e) => error(500, "unable to create window", e),
        },
        ("POST", ["session", _, "window"]) => {
            let handle = body
                .get("handle")
                .or_else(|| body.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("");
            match driver.switch_window(handle) {
                Ok(()) => ok(Value::Null),
                Err(e) => error(404, "no such window", e),
            }
        }
        ("DELETE", ["session", _, "window"]) => match driver.close_current_window() {
            Ok(handles) => ok(json!(handles)),
            Err(e) => error(500, "unable to close window", e),
        },
        ("POST", ["session", _, "timeouts"]) => ok(Value::Null),
        ("GET", ["session", _, "cookie"]) => ok(json!([])),
        ("POST", ["session", _, "cookie"]) | ("DELETE", ["session", _, "cookie"]) => {
            ok(Value::Null)
        }
        ("POST", ["session", _, "actions"]) => match driver.perform_actions(body) {
            Ok(()) => ok(Value::Null),
            Err(e) => error(500, "action error", e),
        },
        ("DELETE", ["session", _, "actions"]) => ok(Value::Null),
        ("POST", ["session", _, "refresh"]) => {
            let url = driver.current_url();
            driver.navigate(&url);
            ok(Value::Null)
        }
        ("POST", ["session", _, "frame"]) => {
            let frame_id = body.get("id");
            if frame_id.is_none() || frame_id == Some(&Value::Null) {
                driver.current_frame = None;
            } else if let Some(n) = frame_id.and_then(Value::as_i64) {
                driver.current_frame = Some(n.to_string());
            } else if let Some(s) = frame_id.and_then(Value::as_str) {
                driver.current_frame = Some(format!("'{s}'"));
            } else if let Some(elem) = frame_id.and_then(|v| {
                v.get("element-6066-11e4-a52e-4f735466cecf")
                    .and_then(Value::as_str)
            }) {
                driver.current_frame = Some(format!("window.__mango_elements['{elem}']"));
            }
            ok(Value::Null)
        }
        ("POST", ["session", _, "frame", "parent"]) => {
            driver.current_frame = None;
            ok(Value::Null)
        }
        ("POST", ["session", _, "alert", _]) | ("DELETE", ["session", _, "alert", _]) => {
            ok(Value::Null)
        }
        ("GET", ["session", _, "alert", "text"]) => ok(Value::String(String::new())),
        ("POST", ["session", _, "element"]) => {
            let using = body
                .get("using")
                .and_then(Value::as_str)
                .unwrap_or("css selector");
            let value = body.get("value").and_then(Value::as_str).unwrap_or("");
            match driver.find_element(using, value) {
                Ok(Some(id)) => ok(json!({ "element-6066-11e4-a52e-4f735466cecf": id })),
                Ok(None) => error(
                    404,
                    "no such element",
                    format!("Unable to locate element: {value}"),
                ),
                Err(e) => error(500, "javascript error", e),
            }
        }
        ("POST", ["session", _, "elements"]) => {
            let using = body
                .get("using")
                .and_then(Value::as_str)
                .unwrap_or("css selector");
            let value = body.get("value").and_then(Value::as_str).unwrap_or("");
            match driver.find_elements(using, value) {
                Ok(ids) => {
                    let elems: Vec<Value> = ids
                        .into_iter()
                        .map(|id| json!({ "element-6066-11e4-a52e-4f735466cecf": id }))
                        .collect();
                    ok(json!(elems))
                }
                Err(e) => error(500, "javascript error", e),
            }
        }
        ("POST", ["session", _, "element", elem_id, "click"]) => {
            match driver.click_element(elem_id) {
                Ok(()) => ok(Value::Null),
                Err(e) => error(404, "no such element", e),
            }
        }
        ("POST", ["session", _, "element", elem_id, "value"]) => {
            let default_str = String::new();
            let text = body.get("text").and_then(Value::as_str).unwrap_or_else(|| {
                body.get("value")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&default_str)
            });
            match driver.send_keys_element(elem_id, text) {
                Ok(()) => ok(Value::Null),
                Err(e) => error(404, "no such element", e),
            }
        }
        ("GET", ["session", _, "element", elem_id, "text"]) => {
            match driver.element_text(elem_id) {
                Ok(text) => ok(Value::String(text)),
                Err(e) => error(404, "no such element", e),
            }
        }
        ("GET", ["session", _, "element", "active"]) => {
            match driver.evaluate(
                "return document.activeElement ? (document.activeElement.id || document.activeElement.tagName) : null",
                &json!([]),
            ) {
                Ok(v) => ok(v),
                Err(e) => error(500, "javascript error", e),
            }
        }
        _ => error(404, "unknown command", format!("{method} {path}")),
    };
    result
}

fn read_http(stream: &mut TcpStream) -> std::io::Result<Option<(String, Vec<u8>)>> {
    let mut data = Vec::new();
    let mut buffer = [0u8; 8192];
    loop {
        let read = stream.read(&mut buffer)?;
        if read == 0 {
            return Ok(None);
        }
        data.extend_from_slice(&buffer[..read]);
        let Some(header_end) = data.windows(4).position(|window| window == b"\r\n\r\n") else {
            if data.len() > 1024 * 1024 {
                return Ok(None);
            }
            continue;
        };
        let header = String::from_utf8_lossy(&data[..header_end]).to_string();
        let content_length = header
            .lines()
            .find_map(|line| {
                let (name, value) = line.split_once(':')?;
                name.eq_ignore_ascii_case("content-length")
                    .then(|| value.trim().parse::<usize>().ok())
                    .flatten()
            })
            .unwrap_or(0);
        let total = header_end + 4 + content_length;
        while data.len() < total {
            let read = stream.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            data.extend_from_slice(&buffer[..read]);
        }
        let body = data[header_end + 4..total.min(data.len())].to_vec();
        return Ok(Some((header, body)));
    }
}

fn respond(stream: &mut TcpStream, status: u16, payload: &Value) {
    let body = payload.to_string();
    let reason = if status == 200 { "OK" } else { "Not Found" };
    let _ = write!(
        stream,
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    let _ = stream.flush();
}

/// Runs the WebDriver server. Blocks until the process is terminated.
pub fn run(port: u16) {
    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("Mango WebDriver: failed to bind 127.0.0.1:{port}: {error}");
            return;
        }
    };
    eprintln!("Mango WebDriver listening on http://127.0.0.1:{port}");
    let mut driver = Driver::new();

    for stream in listener.incoming() {
        let Ok(mut stream) = stream else {
            continue;
        };
        let _ = stream.set_read_timeout(Some(Duration::from_secs(300)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(300)));

        let Some((header, body)) = read_http(&mut stream).ok().flatten() else {
            continue;
        };
        let mut lines = header.lines();
        let request_line = lines.next().unwrap_or_default();
        let mut request_parts = request_line.split_whitespace();
        let method = request_parts.next().unwrap_or_default();
        let path = request_parts.next().unwrap_or_default();
        let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);

        let (status, payload) = route(method, path, &body, &mut driver);
        respond(&mut stream, status, &payload);
    }
}
