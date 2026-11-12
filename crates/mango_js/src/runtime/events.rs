use crate::runtime::{EventModifiers, JsRuntime};

impl JsRuntime {
    /// Dispatches a DOM event through the unified 3-phase capture/target/bubble event pipeline
    /// using direct V8 function handle invocation without script compilation overhead.
    /// `target_node_id`: Some(NodeId) for an element, None for document.
    /// Returns `true` if `defaultPrevented` was NOT set (i.e. default action may proceed),
    /// or `false` if `preventDefault()` was called.
    pub fn dispatch_event(
        &mut self,
        target_node_id: Option<mango_html::dom::NodeId>,
        event_type: &str,
        event_dict_json: &str,
    ) -> Result<bool, String> {
        let node_num = target_node_id.map(|id| mango_html::dom::node_id_to_js(id) as f64);
        self.dispatch_event_internal(node_num, event_type, event_dict_json)
    }

    /// Dispatches an event directly to `window` (-1 node identifier).
    pub fn dispatch_window_event(
        &mut self,
        event_type: &str,
        event_dict_json: &str,
    ) -> Result<bool, String> {
        self.dispatch_event_internal(Some(-1.0), event_type, event_dict_json)
    }

    pub(crate) fn dispatch_event_internal(
        &mut self,
        target_num: Option<f64>,
        event_type: &str,
        event_dict_json: &str,
    ) -> Result<bool, String> {
        let _guard = self.enter_isolate();
        let isolate_handle = self.runtime.v8_isolate().thread_safe_handle();
        let watchdog = crate::runtime::execution::ExecutionWatchdog::new(
            isolate_handle,
            std::time::Duration::from_secs(5),
            "mango-event-watchdog",
        );

        let prev_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let context_global = self.runtime.main_context();
            deno_core::v8::scope!(scope, self.runtime.v8_isolate());
            let context_local = deno_core::v8::Local::new(scope, context_global);
            let scope = &mut deno_core::v8::ContextScope::new(scope, context_local);

            let global = context_local.global(scope);
            let fn_name = match deno_core::v8::String::new(scope, "_dispatchInternalEvent") {
                Some(s) => s,
                None => return Ok(true),
            };

            let Some(fn_val) = global.get(scope, fn_name.into()) else {
                return Ok(true);
            };

            let Ok(func) = deno_core::v8::Local::<deno_core::v8::Function>::try_from(fn_val) else {
                return Ok(true);
            };

            let arg_node: deno_core::v8::Local<deno_core::v8::Value> = match target_num {
                Some(num) => deno_core::v8::Number::new(scope, num).into(),
                None => deno_core::v8::null(scope).into(),
            };

            let Some(arg_type) = deno_core::v8::String::new(scope, event_type) else {
                return Ok(true);
            };

            let arg_dict: deno_core::v8::Local<deno_core::v8::Value> =
                if !event_dict_json.trim().is_empty() {
                    if let Some(json_str) = deno_core::v8::String::new(scope, event_dict_json) {
                        deno_core::v8::json::parse(scope, json_str)
                            .unwrap_or_else(|| deno_core::v8::Object::new(scope).into())
                    } else {
                        deno_core::v8::Object::new(scope).into()
                    }
                } else {
                    deno_core::v8::Object::new(scope).into()
                };

            let call_res = func.call(scope, global.into(), &[arg_node, arg_type.into(), arg_dict]);

            scope.perform_microtask_checkpoint();

            match call_res {
                Some(val) => Ok(val.boolean_value(scope)),
                None => Ok(true),
            }
        }));
        std::panic::set_hook(prev_hook);

        if watchdog.finish() {
            return Err("JavaScript event handler timed out".to_string());
        }

        match res {
            Ok(result) => result,
            Err(_) => Err("Dispatch panic".to_string()),
        }
    }

    /// Dispatches a standard mouse `click` event to the target element or document.
    pub fn dispatch_click(
        &mut self,
        node_id: Option<mango_html::dom::NodeId>,
        client_x: f32,
        client_y: f32,
        button: i16,
        buttons: u16,
        modifiers: EventModifiers,
    ) -> Result<bool, String> {
        let dict = format!(
            r#"{{"eventType":"mouse","bubbles":true,"cancelable":true,"clientX":{},"clientY":{},"button":{},"buttons":{},"ctrlKey":{},"shiftKey":{},"altKey":{},"metaKey":{}}}"#,
            client_x,
            client_y,
            button,
            buttons,
            modifiers.ctrl,
            modifiers.shift,
            modifiers.alt,
            modifiers.meta
        );
        self.dispatch_event(node_id, "click", &dict)
    }

    /// Dispatches a `pointermove` event conforming to W3C Pointer Events Level 3.
    pub fn dispatch_pointer_move(
        &mut self,
        node_id: Option<mango_html::dom::NodeId>,
        client_x: f32,
        client_y: f32,
        buttons: u16,
        modifiers: EventModifiers,
    ) -> Result<bool, String> {
        let dict = format!(
            r#"{{"eventType":"pointer","bubbles":true,"cancelable":true,"composed":true,"pointerId":1,"pointerType":"mouse","isPrimary":true,"pressure":0.0,"clientX":{},"clientY":{},"button":0,"buttons":{},"ctrlKey":{},"shiftKey":{},"altKey":{},"metaKey":{}}}"#,
            client_x,
            client_y,
            buttons,
            modifiers.ctrl,
            modifiers.shift,
            modifiers.alt,
            modifiers.meta
        );
        self.dispatch_event(node_id, "pointermove", &dict)
    }

    /// Dispatches a mouse `mousemove` event to the target element or document.
    pub fn dispatch_mouse_move(
        &mut self,
        node_id: Option<mango_html::dom::NodeId>,
        client_x: f32,
        client_y: f32,
        buttons: u16,
        modifiers: EventModifiers,
    ) -> Result<bool, String> {
        let _ = self.dispatch_pointer_move(node_id, client_x, client_y, buttons, modifiers);
        let dict = format!(
            r#"{{"eventType":"mouse","bubbles":true,"cancelable":true,"clientX":{},"clientY":{},"button":0,"buttons":{},"ctrlKey":{},"shiftKey":{},"altKey":{},"metaKey":{}}}"#,
            client_x,
            client_y,
            buttons,
            modifiers.ctrl,
            modifiers.shift,
            modifiers.alt,
            modifiers.meta
        );
        self.dispatch_event(node_id, "mousemove", &dict)
    }

    /// Dispatches a `pointerdown` event conforming to W3C Pointer Events Level 3.
    pub fn dispatch_pointer_down(
        &mut self,
        node_id: Option<mango_html::dom::NodeId>,
        client_x: f32,
        client_y: f32,
        button: i16,
        buttons: u16,
        modifiers: EventModifiers,
    ) -> Result<bool, String> {
        let dict = format!(
            r#"{{"eventType":"pointer","bubbles":true,"cancelable":true,"composed":true,"pointerId":1,"pointerType":"mouse","isPrimary":true,"pressure":0.5,"clientX":{},"clientY":{},"button":{},"buttons":{},"ctrlKey":{},"shiftKey":{},"altKey":{},"metaKey":{}}}"#,
            client_x,
            client_y,
            button,
            buttons,
            modifiers.ctrl,
            modifiers.shift,
            modifiers.alt,
            modifiers.meta
        );
        self.dispatch_event(node_id, "pointerdown", &dict)
    }

    /// Dispatches a mouse `mousedown` event to the target element or document.
    pub fn dispatch_mouse_down(
        &mut self,
        node_id: Option<mango_html::dom::NodeId>,
        client_x: f32,
        client_y: f32,
        button: i16,
        buttons: u16,
        modifiers: EventModifiers,
    ) -> Result<bool, String> {
        let pointer_ok = self.dispatch_pointer_down(node_id, client_x, client_y, button, buttons, modifiers)?;
        if !pointer_ok {
            return Ok(false);
        }
        let dict = format!(
            r#"{{"eventType":"mouse","bubbles":true,"cancelable":true,"clientX":{},"clientY":{},"button":{},"buttons":{},"ctrlKey":{},"shiftKey":{},"altKey":{},"metaKey":{}}}"#,
            client_x,
            client_y,
            button,
            buttons,
            modifiers.ctrl,
            modifiers.shift,
            modifiers.alt,
            modifiers.meta
        );
        self.dispatch_event(node_id, "mousedown", &dict)
    }

    /// Dispatches a `pointerup` event conforming to W3C Pointer Events Level 3.
    pub fn dispatch_pointer_up(
        &mut self,
        node_id: Option<mango_html::dom::NodeId>,
        client_x: f32,
        client_y: f32,
        button: i16,
        buttons: u16,
        modifiers: EventModifiers,
    ) -> Result<bool, String> {
        let dict = format!(
            r#"{{"eventType":"pointer","bubbles":true,"cancelable":true,"composed":true,"pointerId":1,"pointerType":"mouse","isPrimary":true,"pressure":0.0,"clientX":{},"clientY":{},"button":{},"buttons":{},"ctrlKey":{},"shiftKey":{},"altKey":{},"metaKey":{}}}"#,
            client_x,
            client_y,
            button,
            buttons,
            modifiers.ctrl,
            modifiers.shift,
            modifiers.alt,
            modifiers.meta
        );
        self.dispatch_event(node_id, "pointerup", &dict)
    }

    /// Dispatches a mouse `mouseup` event to the target element or document.
    pub fn dispatch_mouse_up(
        &mut self,
        node_id: Option<mango_html::dom::NodeId>,
        client_x: f32,
        client_y: f32,
        button: i16,
        buttons: u16,
        modifiers: EventModifiers,
    ) -> Result<bool, String> {
        let _ = self.dispatch_pointer_up(node_id, client_x, client_y, button, buttons, modifiers);
        let dict = format!(
            r#"{{"eventType":"mouse","bubbles":true,"cancelable":true,"clientX":{},"clientY":{},"button":{},"buttons":{},"ctrlKey":{},"shiftKey":{},"altKey":{},"metaKey":{}}}"#,
            client_x,
            client_y,
            button,
            buttons,
            modifiers.ctrl,
            modifiers.shift,
            modifiers.alt,
            modifiers.meta
        );
        self.dispatch_event(node_id, "mouseup", &dict)
    }

    /// Dispatches a `focus` event to an element.
    pub fn dispatch_focus(&mut self, node_id: mango_html::dom::NodeId) -> Result<bool, String> {
        let dict = r#"{"eventType":"focus","bubbles":false,"cancelable":false,"composed":true}"#;
        self.dispatch_event(Some(node_id), "focus", dict)
    }

    /// Dispatches a `blur` event to an element.
    pub fn dispatch_blur(&mut self, node_id: mango_html::dom::NodeId) -> Result<bool, String> {
        let dict = r#"{"eventType":"focus","bubbles":false,"cancelable":false,"composed":true}"#;
        self.dispatch_event(Some(node_id), "blur", dict)
    }

    /// Dispatches a `keydown` event to the focused element (or document if None).
    pub fn dispatch_key_down(
        &mut self,
        key: &str,
        code: &str,
        key_code: u32,
        modifiers: EventModifiers,
    ) -> Result<bool, String> {
        let dict = format!(
            r#"{{"eventType":"keyboard","bubbles":true,"cancelable":true,"key":{:?},"code":{:?},"keyCode":{},"which":{},"ctrlKey":{},"shiftKey":{},"altKey":{},"metaKey":{}}}"#,
            key,
            code,
            key_code,
            key_code,
            modifiers.ctrl,
            modifiers.shift,
            modifiers.alt,
            modifiers.meta
        );
        self.dispatch_event(None, "keydown", &dict)
    }

    /// Dispatches a `keyup` event to the focused element (or document if None).
    pub fn dispatch_key_up(
        &mut self,
        key: &str,
        code: &str,
        key_code: u32,
        modifiers: EventModifiers,
    ) -> Result<bool, String> {
        let dict = format!(
            r#"{{"eventType":"keyboard","bubbles":true,"cancelable":true,"key":{:?},"code":{:?},"keyCode":{},"which":{},"ctrlKey":{},"shiftKey":{},"altKey":{},"metaKey":{}}}"#,
            key,
            code,
            key_code,
            key_code,
            modifiers.ctrl,
            modifiers.shift,
            modifiers.alt,
            modifiers.meta
        );
        self.dispatch_event(None, "keyup", &dict)
    }

    /// Dispatches an `input` event to an input/textarea element.
    pub fn dispatch_input(
        &mut self,
        node_id: mango_html::dom::NodeId,
        data: Option<&str>,
    ) -> Result<bool, String> {
        let data_val = match data {
            Some(d) => format!("{:?}", d),
            None => "null".to_string(),
        };
        let dict = format!(
            r#"{{"eventType":"input","bubbles":true,"cancelable":false,"data":{},"inputType":"insertText"}}"#,
            data_val
        );
        self.dispatch_event(Some(node_id), "input", &dict)
    }

    /// Dispatches a `change` event to an input, select, or textarea element.
    pub fn dispatch_change(&mut self, node_id: mango_html::dom::NodeId) -> Result<bool, String> {
        let dict = r#"{"bubbles":true,"cancelable":false}"#;
        self.dispatch_event(Some(node_id), "change", dict)
    }

    /// Dispatches a `submit` event to a form element.
    pub fn dispatch_submit(&mut self, node_id: mango_html::dom::NodeId) -> Result<bool, String> {
        let dict = r#"{"eventType":"submit","bubbles":true,"cancelable":true}"#;
        self.dispatch_event(Some(node_id), "submit", dict)
    }

    /// Dispatches a `reset` event to a form element.
    pub fn dispatch_reset(&mut self, node_id: mango_html::dom::NodeId) -> Result<bool, String> {
        let dict = r#"{"bubbles":true,"cancelable":true}"#;
        self.dispatch_event(Some(node_id), "reset", dict)
    }

    /// Dispatches a `toggle` event to a details element when its disclosure state changes.
    pub fn dispatch_toggle_event(
        &mut self,
        node_id: mango_html::dom::NodeId,
    ) -> Result<bool, String> {
        let dict = r#"{"bubbles":false,"cancelable":false}"#;
        self.dispatch_event(Some(node_id), "toggle", dict)
    }

    /// Dispatches the `DOMContentLoaded` event on `document`.
    pub fn dispatch_dom_content_loaded(&mut self) -> Result<bool, String> {
        let _ = self.execute_script(
            r#"(function() {
                if (typeof document !== 'undefined') {
                    document.readyState = "interactive";
                    if (typeof document.dispatchEvent === 'function') {
                        try { document.dispatchEvent(new Event("readystatechange")); } catch(e) {}
                    }
                }
            })()"#,
        );
        let dict = r#"{"bubbles":true,"cancelable":false}"#;
        self.dispatch_event(None, "DOMContentLoaded", dict)
    }

    /// Dispatches the `load` event on `window`.
    pub fn dispatch_load(&mut self) -> Result<bool, String> {
        let _ = self.execute_script(
            r#"(function() {
                if (typeof document !== 'undefined') {
                    document.readyState = "complete";
                    if (typeof document.dispatchEvent === 'function') {
                        try { document.dispatchEvent(new Event("readystatechange")); } catch(e) {}
                    }
                    var hasCustom = (typeof globalThis !== 'undefined' && globalThis.customElements &&
                        ((globalThis.customElements._registry && Object.keys(globalThis.customElements._registry).length > 0) ||
                         (globalThis.customElements._definitions && Object.keys(globalThis.customElements._definitions).length > 0)));
                    if ((hasCustom || (typeof globalThis !== 'undefined' && globalThis.Polymer)) && typeof globalThis._invokeConnectedCallback === 'function' && document.body) {
                        try { globalThis._invokeConnectedCallback(document.body); } catch(e) {}
                    }
                    if (document.body) {
                        if (typeof document.body.onload === 'function') {
                            try { document.body.onload.call(window, new Event("load")); } catch(e) {}
                        }
                        var bodyOnload = document.body.getAttribute('onload');
                        if (bodyOnload) {
                            try { (new Function(bodyOnload)).call(window); } catch(e) {}
                        }
                    }
                }
            })()"#,
        );
        self.dispatch_event_internal(
            Some(-1.0),
            "load",
            r#"{"bubbles":false,"cancelable":false}"#,
        )
    }

    /// Dispatches a `resize` event on `window` and updates inner dimensions.
    pub fn dispatch_window_resize(&mut self, width: f32, height: f32) -> Result<bool, String> {
        {
            let _guard = self.enter_isolate();
            let context_global = self.runtime.main_context();
            deno_core::v8::scope!(scope, self.runtime.v8_isolate());
            let context_local = deno_core::v8::Local::new(scope, context_global);
            let scope = &mut deno_core::v8::ContextScope::new(scope, context_local);
            let global = context_local.global(scope);

            if let Some(w_key) = deno_core::v8::String::new(scope, "innerWidth") {
                let w_val = deno_core::v8::Number::new(scope, width as f64);
                global.set(scope, w_key.into(), w_val.into());
            }
            if let Some(h_key) = deno_core::v8::String::new(scope, "innerHeight") {
                let h_val = deno_core::v8::Number::new(scope, height as f64);
                global.set(scope, h_key.into(), h_val.into());
            }
            if let Some(win_key) = deno_core::v8::String::new(scope, "window") {
                if let Some(win_val) = global.get(scope, win_key.into()) {
                    if let Ok(win_obj) =
                        deno_core::v8::Local::<deno_core::v8::Object>::try_from(win_val)
                    {
                        if let Some(w_key) = deno_core::v8::String::new(scope, "innerWidth") {
                            let w_val = deno_core::v8::Number::new(scope, width as f64);
                            win_obj.set(scope, w_key.into(), w_val.into());
                        }
                        if let Some(h_key) = deno_core::v8::String::new(scope, "innerHeight") {
                            let h_val = deno_core::v8::Number::new(scope, height as f64);
                            win_obj.set(scope, h_key.into(), h_val.into());
                        }
                    }
                }
            }
        }
        self.dispatch_event_internal(
            Some(-1.0),
            "resize",
            r#"{"bubbles":false,"cancelable":false,"eventType":"ui"}"#,
        )
    }

    /// Dispatches a `scroll` event on `window` and updates scroll offsets.
    pub fn dispatch_window_scroll(&mut self, scroll_x: f32, scroll_y: f32) -> Result<bool, String> {
        {
            let _guard = self.enter_isolate();
            let context_global = self.runtime.main_context();
            deno_core::v8::scope!(scope, self.runtime.v8_isolate());
            let context_local = deno_core::v8::Local::new(scope, context_global);
            let scope = &mut deno_core::v8::ContextScope::new(scope, context_local);
            let global = context_local.global(scope);

            if let Some(win_key) = deno_core::v8::String::new(scope, "window") {
                if let Some(win_val) = global.get(scope, win_key.into()) {
                    if let Ok(win_obj) =
                        deno_core::v8::Local::<deno_core::v8::Object>::try_from(win_val)
                    {
                        let sx_val = deno_core::v8::Number::new(scope, scroll_x as f64);
                        let sy_val = deno_core::v8::Number::new(scope, scroll_y as f64);
                        if let Some(k) = deno_core::v8::String::new(scope, "scrollX") {
                            win_obj.set(scope, k.into(), sx_val.into());
                        }
                        if let Some(k) = deno_core::v8::String::new(scope, "scrollY") {
                            win_obj.set(scope, k.into(), sy_val.into());
                        }
                        if let Some(k) = deno_core::v8::String::new(scope, "pageXOffset") {
                            win_obj.set(scope, k.into(), sx_val.into());
                        }
                        if let Some(k) = deno_core::v8::String::new(scope, "pageYOffset") {
                            win_obj.set(scope, k.into(), sy_val.into());
                        }
                    }
                }
            }
        }
        self.dispatch_event_internal(
            Some(-1.0),
            "scroll",
            r#"{"bubbles":false,"cancelable":false,"eventType":"ui"}"#,
        )
    }

    /// Sets the currently hovered DOM element by NodeId (or None if no element is hovered).
    /// Updates the element and its element ancestors without changing page attributes.
    /// Returns `true` if the hover state changed (and thus CSS `:hover` rules will re-evaluate).
    pub fn set_hover_state(&mut self, target_node_id: Option<mango_html::dom::NodeId>) -> bool {
        self.document.borrow_mut().set_hovered_node(target_node_id)
    }

    /// Sets the currently active (mouse pressed) DOM element by NodeId (or None if released).
    /// Updates `is_active = true` on the element and all of its ancestor elements,
    /// and clears `is_active` from elements that are no longer active.
    /// Returns `true` if the active state changed (and thus CSS `:active` rules will re-evaluate).
    pub fn set_active_state(&mut self, target_node_id: Option<mango_html::dom::NodeId>) -> bool {
        self.document.borrow_mut().set_active_node(target_node_id)
    }

    /// Returns the currently hovered node IDs.
    pub fn get_hovered_nodes(&self) -> std::collections::HashSet<mango_html::dom::NodeId> {
        self.document.borrow().hovered_elements().clone()
    }

    /// Returns the currently active node IDs.
    pub fn get_active_nodes(&self) -> std::collections::HashSet<mango_html::dom::NodeId> {
        self.document.borrow().active_elements().clone()
    }
}
