//! Minimal W3C WebDriver server for automated browser testing and the WPT harness.

pub mod driver;
pub mod http;
pub mod router;

pub use driver::{Driver, WebDriverBrowser};
pub use http::{read_http, respond};
pub use router::route;

use std::net::TcpListener;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

/// Runs the WebDriver server on the given TCP port using the provided browser backend.
/// Blocks until the process is terminated.
pub fn run_server<B: WebDriverBrowser>(port: u16, browser_backend: B) {
    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("Mango WebDriver: failed to bind 127.0.0.1:{port}: {error}");
            return;
        }
    };
    eprintln!("Mango WebDriver listening on http://127.0.0.1:{port}");
    let mut driver = Driver::new(browser_backend);

    for stream in listener.incoming() {
        let Ok(mut stream) = stream else {
            continue;
        };
        let _ = stream.set_read_timeout(Some(Duration::from_secs(300)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(300)));

        let Some((header, body)) = read_http(&mut stream).ok().flatten() else {
            // A peer that connected and left without a complete request gets a
            // response instead of a silently dropped socket.
            respond(
                &mut stream,
                400,
                &serde_json::json!({"value": {"error": "invalid argument", "message": "malformed HTTP request", "stacktrace": ""}}),
            );
            continue;
        };
        let mut lines = header.lines();
        let request_line = lines.next().unwrap_or_default();
        let mut request_parts = request_line.split_whitespace();
        let method = request_parts.next().unwrap_or_default();
        let path = request_parts.next().unwrap_or_default();
        let body: serde_json::Value =
            serde_json::from_slice(&body).unwrap_or(serde_json::Value::Null);

        // A panic while driving the page (a bad DOM op, a stack overflow in a
        // deeply nested node tree) must fail this one command, not take down
        // the harness and every test that shares this session.
        let routed = catch_unwind(AssertUnwindSafe(|| route(method, path, &body, &mut driver)));
        let (status, payload) = match routed {
            Ok(result) => result,
            Err(panic) => {
                let detail = panic
                    .downcast_ref::<&str>()
                    .map(|s| (*s).to_string())
                    .or_else(|| panic.downcast_ref::<String>().cloned())
                    .unwrap_or_else(|| "panic in command handler".to_string());
                eprintln!("Mango WebDriver: {method} {path} panicked: {detail}");
                router::error(500, "unknown error", detail)
            }
        };
        respond(&mut stream, status, &payload);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct MockBrowser {
        url: String,
    }

    impl WebDriverBrowser for MockBrowser {
        fn ensure(&mut self) {}
        fn reset(&mut self) {
            self.url = "about:blank".to_string();
        }
        fn navigate(&mut self, url: &str) {
            self.url = url.to_string();
        }
        fn wait_for_navigation(&mut self) {}
        fn current_url(&self) -> String {
            self.url.clone()
        }
        fn current_title(&self) -> String {
            "Mock Page".to_string()
        }
        fn current_html(&self) -> String {
            "<html><body>Hello</body></html>".to_string()
        }
        fn eval_js(&mut self, _script: &str) -> Result<String, String> {
            Ok("42".to_string())
        }
        fn window_handles(&self) -> Vec<String> {
            vec!["window-0".to_string()]
        }
        fn current_window_handle(&self) -> String {
            "window-0".to_string()
        }
        fn new_window(&mut self) -> Result<String, String> {
            Ok("window-1".to_string())
        }
        fn switch_window(&mut self, _handle: &str) -> Result<(), String> {
            Ok(())
        }
        fn close_current_window(&mut self) -> Result<Vec<String>, String> {
            Ok(vec![])
        }
        fn screenshot(&mut self) -> Result<String, String> {
            Ok("base64png".to_string())
        }
        fn tick(&mut self, _turns: usize) {}
    }

    #[test]
    fn test_webdriver_status_and_session() {
        let mut driver = Driver::new(MockBrowser {
            url: "about:blank".to_string(),
        });
        let (status, resp) = route("GET", "/status", &json!(null), &mut driver);
        assert_eq!(status, 200);
        assert_eq!(resp["value"]["ready"], true);

        let (status, resp) = route("POST", "/session", &json!({}), &mut driver);
        assert_eq!(status, 200);
        assert_eq!(resp["value"]["capabilities"]["browserName"], "mango");

        let (status, _) = route(
            "POST",
            "/session/test/url",
            &json!({ "url": "https://example.com" }),
            &mut driver,
        );
        assert_eq!(status, 200);
        assert_eq!(driver.browser.current_url(), "https://example.com");

        let (status, resp) = route("GET", "/session/test/title", &json!(null), &mut driver);
        assert_eq!(status, 200);
        assert_eq!(resp["value"], "Mock Page");
    }
}
