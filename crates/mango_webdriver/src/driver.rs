//! WebDriver session driver and browser interface trait.

use serde_json::{Value, json};

pub const SESSION_ID: &str = "mango-wpt-session";
pub const PAGE_WIDTH: u32 = 800;
pub const PAGE_HEIGHT: u32 = 600;

/// Interface representing the underlying browser engine driving the WebDriver session.
pub trait WebDriverBrowser {
    fn ensure(&mut self);
    fn reset(&mut self);
    fn navigate(&mut self, url: &str);
    fn wait_for_navigation(&mut self);
    fn current_url(&self) -> String;
    fn current_title(&self) -> String;
    fn current_html(&self) -> String;
    fn eval_js(&mut self, script: &str) -> Result<String, String>;
    fn window_handles(&self) -> Vec<String>;
    fn current_window_handle(&self) -> String;
    fn new_window(&mut self) -> Result<String, String>;
    fn switch_window(&mut self, handle: &str) -> Result<(), String>;
    fn close_current_window(&mut self) -> Result<Vec<String>, String>;
    fn screenshot(&mut self) -> Result<String, String>;
    fn tick(&mut self, turns: usize);
}

pub struct Driver<B: WebDriverBrowser> {
    pub browser: B,
    pub current_frame: Option<String>,
}

impl<B: WebDriverBrowser> Driver<B> {
    pub fn new(browser: B) -> Self {
        Self {
            browser,
            current_frame: None,
        }
    }

    pub fn reset(&mut self) {
        self.current_frame = None;
        self.browser.reset();
    }

    pub fn navigate(&mut self, url: &str) {
        self.browser.navigate(url);
        self.browser.wait_for_navigation();
        self.browser.tick(60);
    }

    pub fn evaluate(&mut self, script: &str, args: &Value) -> Result<Value, String> {
        self.browser.ensure();
        let args_str = serde_json::to_string(args).unwrap_or_else(|_| "[]".to_string());
        let wrapped = if let Some(ref frame) = self.current_frame {
            format!(
                "(function() {{\nlet __f = (function() {{ try {{ return (window.frames[{frame}] || document.querySelector({frame})?.contentWindow); }} catch(e) {{ return null; }} }})();\nlet __win = __f || window;\nreturn (function() {{\n{script}\n}}).apply(__win, {args_str});\n}})()"
            )
        } else {
            format!("(function() {{\n{script}\n}}).apply(null, {args_str})")
        };
        let raw = self.browser.eval_js(&wrapped)?;
        Ok(normalise_js_value(&raw))
    }

    pub fn find_element(&mut self, _using: &str, selector: &str) -> Result<Option<String>, String> {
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

    pub fn find_elements(&mut self, _using: &str, selector: &str) -> Result<Vec<String>, String> {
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

    pub fn click_element(&mut self, id: &str) -> Result<(), String> {
        let script = r#"
            let el = (window.__mango_elements || {})[arguments[0]];
            if (!el) throw new Error("no such element");
            if (typeof el.scrollIntoView === 'function') el.scrollIntoView();
            if (typeof el.click === 'function') {
                el.click();
            } else {
                el.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true, view: window }));
            }
        "#;
        self.evaluate(script, &json!([id]))?;
        self.browser.tick(10);
        Ok(())
    }

    pub fn send_keys_element(&mut self, id: &str, text: &str) -> Result<(), String> {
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
        self.browser.tick(10);
        Ok(())
    }

    pub fn element_text(&mut self, id: &str) -> Result<String, String> {
        let script = r#"
            let el = (window.__mango_elements || {})[arguments[0]];
            if (!el) throw new Error("no such element");
            return el.innerText || el.textContent || '';
        "#;
        let val = self.evaluate(script, &json!([id]))?;
        Ok(val.as_str().unwrap_or("").to_string())
    }

    pub fn perform_actions(&mut self, actions: &Value) -> Result<(), String> {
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
        self.browser.tick(10);
        Ok(())
    }
}

pub fn normalise_js_value(raw: &str) -> Value {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "undefined" {
        Value::Null
    } else if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
        value
    } else {
        Value::String(trimmed.to_string())
    }
}
