//! W3C WebDriver HTTP command router.

use super::driver::{Driver, PAGE_HEIGHT, PAGE_WIDTH, SESSION_ID, WebDriverBrowser};
use serde_json::{Value, json};

pub fn error(status: u16, code: &str, message: impl Into<String>) -> (u16, Value) {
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

pub fn ok(value: Value) -> (u16, Value) {
    (200, json!({ "value": value }))
}

pub fn route<B: WebDriverBrowser>(
    method: &str,
    path: &str,
    body: &Value,
    driver: &mut Driver<B>,
) -> (u16, Value) {
    let parts: Vec<&str> = path
        .trim_matches('/')
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();

    match (method, parts.as_slice()) {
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
            driver.reset();
            ok(Value::Null)
        }
        ("POST", ["session", _, "url"]) => match body.get("url").and_then(Value::as_str) {
            Some(url) => {
                driver.navigate(url);
                ok(Value::Null)
            }
            None => error(400, "invalid argument", "missing url"),
        },
        ("GET", ["session", _, "url"]) => ok(Value::String(driver.browser.current_url())),
        ("GET", ["session", _, "title"]) => ok(Value::String(driver.browser.current_title())),
        ("GET", ["session", _, "source"]) => ok(Value::String(driver.browser.current_html())),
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
        ("GET", ["session", _, "screenshot"]) => match driver.browser.screenshot() {
            Ok(data) => ok(Value::String(data)),
            Err(message) => error(500, "unable to capture screen", message),
        },
        ("GET", ["session", _, "window", "rect"]) => ok(json!({
            "x": 0, "y": 0, "width": PAGE_WIDTH, "height": PAGE_HEIGHT
        })),
        ("POST", ["session", _, "window", "rect"]) => ok(Value::Null),
        ("GET", ["session", _, "window", "handles"]) => ok(json!(driver.browser.window_handles())),
        ("GET", ["session", _, "window"]) => ok(Value::String(driver.browser.current_window_handle())),
        ("POST", ["session", _, "window", "new"]) => match driver.browser.new_window() {
            Ok(handle) => {
                driver.browser.tick(10);
                ok(json!({ "handle": handle, "type": "tab" }))
            }
            Err(e) => error(500, "unable to create window", e),
        },
        ("POST", ["session", _, "window"]) => {
            let handle = body
                .get("handle")
                .or_else(|| body.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("");
            match driver.browser.switch_window(handle) {
                Ok(()) => {
                    driver.browser.tick(10);
                    ok(Value::Null)
                }
                Err(e) => error(404, "no such window", e),
            }
        }
        ("DELETE", ["session", _, "window"]) => match driver.browser.close_current_window() {
            Ok(handles) => {
                driver.browser.tick(10);
                ok(json!(handles))
            }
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
            let url = driver.browser.current_url();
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
                let lit = serde_json::to_string(s).unwrap_or_else(|_| "\"\"".to_string());
                driver.current_frame = Some(lit);
            } else if let Some(elem) = frame_id.and_then(|v| {
                v.get("element-6066-11e4-a52e-4f735466cecf")
                    .and_then(Value::as_str)
            }) {
                let lit = serde_json::to_string(elem).unwrap_or_else(|_| "\"\"".to_string());
                driver.current_frame = Some(format!("window.__mango_elements[{lit}]"));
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
    }
}
