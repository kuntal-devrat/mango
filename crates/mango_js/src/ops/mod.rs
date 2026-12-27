pub mod console;
pub mod dom;
pub mod quickjs_bridge;
pub mod realm;
pub mod web;

pub const PRELUDE_JS: &str = r##"
(function() {
    if (!globalThis.global) {
        globalThis.global = globalThis;
    }
    if (!globalThis.process) {
        globalThis.process = {
            env: { NODE_ENV: 'production' },
            browser: true,
            version: 'v18.0.0',
            versions: { node: '18.0.0', v8: '10.0.0' },
            nextTick: (typeof queueMicrotask === 'function') ? queueMicrotask : function(cb) { setTimeout(cb, 0); }
        };
    }
    if (typeof globalThis.DOMException === 'undefined') {
        var _DOM_EXCEPTION_CODES = {
            IndexSizeError: 1, DOMStringSizeError: 2, HierarchyRequestError: 3,
            WrongDocumentError: 4, InvalidCharacterError: 5, NoDataAllowedError: 6,
            NoModificationAllowedError: 7, NotFoundError: 8, NotSupportedError: 9,
            InUseAttributeError: 10, InvalidStateError: 11, SyntaxError: 12,
            InvalidModificationError: 13, NamespaceError: 14, InvalidAccessError: 15,
            ValidationError: 16, TypeMismatchError: 17, SecurityError: 18,
            NetworkError: 19, AbortError: 20, URLMismatchError: 21,
            QuotaExceededError: 22, TimeoutError: 23, InvalidNodeTypeError: 24,
            DataCloneError: 25
        };
        function DOMException(message, name) {
            if (!(this instanceof DOMException)) {
                return new DOMException(message, name);
            }
            var err = new Error(message !== undefined ? String(message) : '');
            this.message = message !== undefined ? String(message) : '';
            this.name = name !== undefined ? String(name) : 'Error';
            this.code = _DOM_EXCEPTION_CODES[this.name] || 0;
            this.stack = err.stack;
        }
        DOMException.prototype = Object.create(Error.prototype);
        DOMException.prototype.constructor = DOMException;
        DOMException.prototype.name = 'DOMException';
        var _CONSTANTS = {
            INDEX_SIZE_ERR: 1, DOMSTRING_SIZE_ERR: 2, HIERARCHY_REQUEST_ERR: 3,
            WRONG_DOCUMENT_ERR: 4, INVALID_CHARACTER_ERR: 5, NO_DATA_ALLOWED_ERR: 6,
            NO_MODIFICATION_ALLOWED_ERR: 7, NOT_FOUND_ERR: 8, NOT_SUPPORTED_ERR: 9,
            INUSE_ATTRIBUTE_ERR: 10, INVALID_STATE_ERR: 11, SYNTAX_ERR: 12,
            INVALID_MODIFICATION_ERR: 13, NAMESPACE_ERR: 14, INVALID_ACCESS_ERR: 15,
            VALIDATION_ERR: 16, TYPE_MISMATCH_ERR: 17, SECURITY_ERR: 18,
            NETWORK_ERR: 19, ABORT_ERR: 20, URL_MISMATCH_ERR: 21,
            QUOTA_EXCEEDED_ERR: 22, TIMEOUT_ERR: 23, INVALID_NODE_TYPE_ERR: 24,
            DATA_CLONE_ERR: 25
        };
        for (var k in _CONSTANTS) {
            DOMException[k] = _CONSTANTS[k];
            DOMException.prototype[k] = _CONSTANTS[k];
        }
        globalThis.DOMException = DOMException;
        if (globalThis.window) globalThis.window.DOMException = DOMException;
    }
    const ops = Deno.core.ops;
    globalThis._origCE = (tag) => ops.op_mango_create_element(String(tag));
    globalThis._origCENS = (ns, tag) => ops.op_mango_create_element_ns(ns === null || ns === undefined ? null : String(ns), String(tag));
    globalThis._origCTN = (text) => ops.op_mango_create_text_node(String(text));
    globalThis._origCC = (comment) => ops.op_mango_create_comment(String(comment));
    globalThis._createFragment = () => ops.op_mango_create_fragment();
    globalThis._attachShadow = (id, mode) => { const r = ops.op_mango_attach_shadow(Number(id), String(mode)); return r > 0 ? r : null; };
    globalThis._getShadowRoot = (id) => { const r = ops.op_mango_get_shadow_root(Number(id)); return r > 0 ? r : null; };
    globalThis._getShadowRootMode = (id) => ops.op_mango_get_shadow_root_mode(Number(id));
    globalThis._getShadowHost = (id) => { const r = ops.op_mango_get_shadow_host(Number(id)); return r > 0 ? r : null; };
    globalThis._insertBefore = (p, n, r) => ops.op_mango_insert_before(Number(p), Number(n), r != null ? Number(r) : 0);
    globalThis._moveBeforeOp = (p, n, r) => {
        globalThis._domMutationVersion = (globalThis._domMutationVersion || 0) + 1;
        return ops.op_mango_move_before(Number(p), Number(n), r != null ? Number(r) : 0);
    };
    globalThis._replaceChild = (p, n, o) => ops.op_mango_replace_child(Number(p), Number(n), Number(o));
    globalThis._cloneNode = (id, deep) => { const r = ops.op_mango_clone_node(Number(id), !!deep); return r > 0 ? r : null; };
    globalThis._getTextContent = (id) => ops.op_mango_get_text_content(Number(id));
    globalThis._setTextContent = (id, text) => { globalThis._domMutationVersion = (globalThis._domMutationVersion || 0) + 1; return ops.op_mango_set_text_content(Number(id), String(text)); };
    globalThis._mangoSetAdoptedStylesheets = (id, sheets) => { globalThis._domMutationVersion = (globalThis._domMutationVersion || 0) + 1; return ops.op_mango_set_adopted_stylesheets(Number(id), sheets); };
    globalThis._registerExternalStylesheet = (id, url, css) => { globalThis._styleSheetVersion = (globalThis._styleSheetVersion || 0) + 1; globalThis._domMutationVersion = (globalThis._domMutationVersion || 0) + 1; return ops.op_mango_register_external_stylesheet(Number(id || 0), String(url || ""), String(css || "")); };
    globalThis._appendChild = (p, c) => { globalThis._domMutationVersion = (globalThis._domMutationVersion || 0) + 1; return ops.op_mango_append_child(Number(p), Number(c)); };
    globalThis._removeChild = (p, c) => { globalThis._domMutationVersion = (globalThis._domMutationVersion || 0) + 1; return ops.op_mango_remove_child(Number(p), Number(c)); };
    globalThis._retainWrapper = (id) => ops.op_mango_retain_js_wrapper(Number(id));
    globalThis._releaseWrapper = (id) => ops.op_mango_release_js_wrapper(Number(id));
    globalThis._setAttribute = (id, name, val) => { globalThis._domMutationVersion = (globalThis._domMutationVersion || 0) + 1; return ops.op_mango_set_attribute(Number(id), String(name), String(val)); };
    globalThis._removeAttribute = (id, name) => { globalThis._domMutationVersion = (globalThis._domMutationVersion || 0) + 1; return ops.op_mango_remove_attribute(Number(id), String(name)); };
    globalThis._getAttribute = (id, name) => ops.op_mango_get_attribute(Number(id), String(name));
    globalThis._hasAttribute = (id, name) => ops.op_mango_has_attribute(Number(id), String(name));
    globalThis._getTagName = (id) => ops.op_mango_get_tag_name(Number(id));
    globalThis._getLocalName = (id) => ops.op_mango_get_local_name(Number(id));
    globalThis._getParent = (id) => { const r = ops.op_mango_get_parent(Number(id)); return r > 0 ? r : null; };
    globalThis._getParentNode = (id) => ops.op_mango_get_parent_node(Number(id));
    globalThis._getChildren = (id) => ops.op_mango_get_children(Number(id));
    globalThis._getChildNodeIds = (id) => ops.op_mango_get_child_node_ids(Number(id));
    globalThis._getFirstElementChild = (id) => { const r = ops.op_mango_get_first_element_child(Number(id)); return r > 0 ? r : null; };
    globalThis._getLastElementChild = (id) => { const r = ops.op_mango_get_last_element_child(Number(id)); return r > 0 ? r : null; };
    globalThis._getNextElementSibling = (id) => { const r = ops.op_mango_get_next_element_sibling(Number(id)); return r > 0 ? r : null; };
    globalThis._getPreviousElementSibling = (id) => { const r = ops.op_mango_get_previous_element_sibling(Number(id)); return r > 0 ? r : null; };
    globalThis._getFirstChild = (id) => { const r = ops.op_mango_get_first_child(Number(id)); return r > 0 ? r : null; };
    globalThis._getLastChild = (id) => { const r = ops.op_mango_get_last_child(Number(id)); return r > 0 ? r : null; };
    globalThis._getNextSibling = (id) => { const r = ops.op_mango_get_next_sibling(Number(id)); return r > 0 ? r : null; };
    globalThis._getPreviousSibling = (id) => { const r = ops.op_mango_get_previous_sibling(Number(id)); return r > 0 ? r : null; };
    globalThis._getCompatMode = () => ops.op_mango_get_compat_mode();
    globalThis._getCharacterSet = () => ops.op_mango_get_character_set();
    globalThis._canonicalCharset = (label) => ops.op_mango_canonical_charset(String(label));
    globalThis._getContentType = () => ops.op_mango_get_content_type();
    globalThis._getInnerHTML = (id) => ops.op_mango_get_inner_html(Number(id));
    globalThis._setInnerHTML = (id, html) => ops.op_mango_set_inner_html(Number(id), String(html));
    globalThis._getOuterHTML = (id) => ops.op_mango_get_outer_html(Number(id));
    globalThis._setOuterHTML = (id, html) => ops.op_mango_set_outer_html(Number(id), String(html));
    globalThis._getTemplateContent = (id) => { const r = ops.op_mango_get_template_content(Number(id)); return r > 0 ? r : null; };
    globalThis._getNodeType = (id) => ops.op_mango_get_node_type(Number(id));
    globalThis._getNodeName = (id) => ops.op_mango_get_node_name(Number(id));
    globalThis._getDoctypePublicId = (id) => ops.op_mango_get_doctype_public_id(Number(id));
    globalThis._getDoctypeSystemId = (id) => ops.op_mango_get_doctype_system_id(Number(id));
    globalThis._getNodeValue = (id) => ops.op_mango_get_node_value(Number(id));
    globalThis._setNodeValue = (id, val) => ops.op_mango_set_node_value(Number(id), val != null ? String(val) : null);
    globalThis._getAttributeNames = (id) => ops.op_mango_get_attribute_names(Number(id));
    globalThis._getDatasetValue = (id, k) => ops.op_mango_get_dataset_value(Number(id), String(k));
    globalThis._setDatasetValue = (id, k, v) => ops.op_mango_set_dataset_value(Number(id), String(k), String(v));
    globalThis._removeDatasetValue = (id, k) => ops.op_mango_remove_dataset_value(Number(id), String(k));
    globalThis._getDatasetKeys = (id) => ops.op_mango_get_dataset_keys(Number(id));
    globalThis._getDocumentElements = (tag) => ops.op_mango_get_document_elements(String(tag));
    globalThis._setFocusState = (id, f) => { globalThis._domMutationVersion = (globalThis._domMutationVersion || 0) + 1; return ops.op_mango_set_focus_state(Number(id), !!f); };
    globalThis._setHoverState = (id, h) => { globalThis._domMutationVersion = (globalThis._domMutationVersion || 0) + 1; return ops.op_mango_set_hover_state(Number(id), !!h); };
    globalThis._getElementRect = (id) => ops.op_mango_get_element_rect(Number(id));
    globalThis._getElementScrollSize = (id) => ops.op_mango_get_element_scroll_size(Number(id));
    globalThis._scrollIntoView = (id, smooth) => ops.op_mango_scroll_into_view(Number(id), !!smooth);
    globalThis._scrollTo = (x, y, smooth) => ops.op_mango_scroll_to(Number(x), Number(y), !!smooth);
    globalThis._getComputedStyle = (id, vw, vh) => ops.op_mango_get_computed_style(Number(id), vw !== undefined && vw !== null ? Number(vw) : null, vh !== undefined && vh !== null ? Number(vh) : null);
    globalThis._parseCssDeclaration = (p, v) => ops.op_mango_css_parse_declaration(String(p), String(v));
    globalThis._cssSupports = (p, v) => ops.op_mango_css_supports(String(p), v != null ? String(v) : null);
    globalThis._getCssAnimations = (id) => ops.op_mango_get_css_animations(Number(id));
    globalThis._elementFromPoint = (x, y) => { const r = ops.op_mango_element_from_point(Number(x), Number(y)); return r > 0 ? r : null; };
    globalThis._elementsFromPoint = (x, y) => ops.op_mango_elements_from_point(Number(x), Number(y));
    globalThis._elementContains = (p, c) => ops.op_mango_element_contains(Number(p), Number(c));
    globalThis._compareDocumentPosition = (a, b) => ops.op_mango_compare_document_position(Number(a), Number(b));
    globalThis._elementMatches = (id, sel) => {
        if (sel === undefined && arguments.length < 2) {
            throw new TypeError("Failed to execute 'matches': 1 argument required, but only 0 present.");
        }
        const res = ops.op_mango_element_matches(Number(id), String(sel));
        if (res < 0) {
            throw new (globalThis.DOMException || Error)("Failed to execute 'matches': '" + sel + "' is not a valid selector.", "SyntaxError");
        }
        return res > 0;
    };
    globalThis._elementClosest = (id, sel) => {
        if (sel === undefined && arguments.length < 2) {
            throw new TypeError("Failed to execute 'closest': 1 argument required, but only 0 present.");
        }
        const res = ops.op_mango_element_closest(Number(id), String(sel));
        if (res < 0) {
            throw new (globalThis.DOMException || Error)("Failed to execute 'closest': '" + sel + "' is not a valid selector.", "SyntaxError");
        }
        return res > 0 ? res : null;
    };
    globalThis._cookieGet = () => ops.op_mango_cookie_get();
    globalThis._cookieSet = (s) => ops.op_mango_cookie_set(String(s));
    globalThis._getDocumentCookie = () => ops.op_mango_cookie_get();
    globalThis._setDocumentCookie = (s) => ops.op_mango_cookie_set(String(s));
    globalThis._getElementNamespace = (id) => ops.op_mango_get_element_namespace(Number(id));

    globalThis._querySelector = (scope, sel) => {
        if (sel === undefined && arguments.length < 2) {
            throw new TypeError("Failed to execute 'querySelector': 1 argument required, but only 0 present.");
        }
        const res = ops.op_mango_query_selector(Number(scope || 0), String(sel));
        if (res < 0) {
            throw new (globalThis.DOMException || Error)("Failed to execute 'querySelector': '" + sel + "' is not a valid selector.", "SyntaxError");
        }
        return res > 0 ? res : null;
    };
    globalThis._querySelectorAll = (scope, sel) => {
        if (sel === undefined && arguments.length < 2) {
            throw new TypeError("Failed to execute 'querySelectorAll': 1 argument required, but only 0 present.");
        }
        const res = ops.op_mango_query_selector_all(Number(scope || 0), String(sel));
        if (res === null) {
            throw new (globalThis.DOMException || Error)("Failed to execute 'querySelectorAll': '" + sel + "' is not a valid selector.", "SyntaxError");
        }
        return res;
    };

    globalThis.document = {
        _nodeId: 0,
        nodeType: 9,
        nodeName: "#document",
        getElementById: function(id) {
            const elId = ops.op_mango_get_element_by_id(String(id));
            return elId > 0 ? elId : null;
        },
        querySelector: function(sel) {
            if (arguments.length === 0 || sel === undefined) {
                throw new TypeError("Failed to execute 'querySelector': 1 argument required, but only 0 present.");
            }
            return globalThis._querySelector(0, sel);
        },
        querySelectorAll: function(sel) {
            if (arguments.length === 0 || sel === undefined) {
                throw new TypeError("Failed to execute 'querySelectorAll': 1 argument required, but only 0 present.");
            }
            return globalThis._querySelectorAll(0, sel);
        },
        createElement: function(tag) {
            return ops.op_mango_create_element(String(tag));
        },
        createTextNode: function(txt) {
            return ops.op_mango_create_text_node(String(txt));
        },
    };
    if (typeof globalThis.window !== 'undefined') {
        globalThis.window.document = globalThis.document;
    }

    // Canvas ops
    globalThis._canvasResize = (id, w, h) => ops.op_mango_canvas_resize(Number(id), Number(w), Number(h));
    globalThis._canvasSetFillStyle = (id, c) => ops.op_mango_canvas_set_fill_style(Number(id), String(c));
    globalThis._canvasSetStrokeStyle = (id, c) => ops.op_mango_canvas_set_stroke_style(Number(id), String(c));
    globalThis._canvasSetLineWidth = (id, w) => ops.op_mango_canvas_set_line_width(Number(id), Number(w));
    globalThis._canvasSetLineCap = (id, c) => ops.op_mango_canvas_set_line_cap(Number(id), String(c));
    globalThis._canvasSetLineJoin = (id, j) => ops.op_mango_canvas_set_line_join(Number(id), String(j));
    globalThis._canvasSetMiterLimit = (id, l) => ops.op_mango_canvas_set_miter_limit(Number(id), Number(l));
    globalThis._canvasSetGlobalAlpha = (id, a) => ops.op_mango_canvas_set_global_alpha(Number(id), Number(a));
    globalThis._canvasSetFont = (id, f) => ops.op_mango_canvas_set_font(Number(id), String(f));
    globalThis._canvasSetTextAlign = (id, a) => ops.op_mango_canvas_set_text_align(Number(id), String(a));
    globalThis._canvasSetTextBaseline = (id, b) => ops.op_mango_canvas_set_text_baseline(Number(id), String(b));
    globalThis._canvasFillRect = (id, x, y, w, h) => ops.op_mango_canvas_fill_rect(Number(id), Number(x), Number(y), Number(w), Number(h));
    globalThis._canvasStrokeRect = (id, x, y, w, h) => ops.op_mango_canvas_stroke_rect(Number(id), Number(x), Number(y), Number(w), Number(h));
    globalThis._canvasClearRect = (id, x, y, w, h) => ops.op_mango_canvas_clear_rect(Number(id), Number(x), Number(y), Number(w), Number(h));
    globalThis._canvasBeginPath = (id) => ops.op_mango_canvas_begin_path(Number(id));
    globalThis._canvasClosePath = (id) => ops.op_mango_canvas_close_path(Number(id));
    globalThis._canvasMoveTo = (id, x, y) => ops.op_mango_canvas_move_to(Number(id), Number(x), Number(y));
    globalThis._canvasLineTo = (id, x, y) => ops.op_mango_canvas_line_to(Number(id), Number(x), Number(y));
    globalThis._canvasArc = (id, x, y, r, sa, ea, ccw) => ops.op_mango_canvas_arc(Number(id), Number(x), Number(y), Number(r), Number(sa), Number(ea), !!ccw);
    globalThis._canvasFill = (id) => ops.op_mango_canvas_fill(Number(id));
    globalThis._canvasStroke = (id) => ops.op_mango_canvas_stroke(Number(id));
    globalThis._canvasFillText = (id, t, x, y) => ops.op_mango_canvas_fill_text(Number(id), String(t), Number(x), Number(y));
    globalThis._canvasStrokeText = (id, t, x, y) => ops.op_mango_canvas_stroke_text(Number(id), String(t), Number(x), Number(y));
    globalThis._canvasMeasureText = (id, t) => ops.op_mango_canvas_measure_text(Number(id), String(t));
    globalThis._canvasSave = (id) => ops.op_mango_canvas_save(Number(id));
    globalThis._canvasRestore = (id) => ops.op_mango_canvas_restore(Number(id));
    globalThis._canvasTranslate = (id, x, y) => ops.op_mango_canvas_translate(Number(id), Number(x), Number(y));
    globalThis._canvasRotate = (id, a) => ops.op_mango_canvas_rotate(Number(id), Number(a));
    globalThis._canvasScale = (id, sx, sy) => ops.op_mango_canvas_scale(Number(id), Number(sx), Number(sy));
    globalThis._canvasGetImageData = (id, x, y, w, h) => ops.op_mango_canvas_get_image_data(Number(id), Number(x), Number(y), Number(w), Number(h));
    globalThis._canvasPutImageData = (id, d, dx, dy, dX, dY, dW, dH, srcW) => ops.op_mango_canvas_put_image_data(Number(id), Array.from(d), Number(dx), Number(dy), Number(dX), Number(dY), Number(dW), Number(dH), Number(srcW));
    globalThis._canvasToDataUrl = (id) => ops.op_mango_canvas_to_data_url(Number(id));
    globalThis._canvasDrawCanvas = (targetId, srcId, sx, sy, sw, sh, dx, dy, dw, dh) => ops.op_mango_canvas_draw_canvas(Number(targetId), Number(srcId), Number(sx), Number(sy), Number(sw), Number(sh), Number(dx), Number(dy), Number(dw), Number(dh));
    globalThis._canvasRemove = (id) => ops.op_mango_canvas_remove(Number(id));

    // Web APIs
    globalThis._mangoScheduleTimer = (id, delay, repeats) => ops.op_mango_schedule_timer(Number(id), Number(delay), !!repeats, false);
    globalThis._mangoCancelTimer = (id) => ops.op_mango_cancel_timer(Number(id));
    globalThis._mangoNotifyRafQueued = () => ops.op_mango_notify_raf_queued();
    globalThis._mangoSetObserversActive = (a) => ops.op_mango_set_observers_active(!!a);
    globalThis._mangoRandomBytes = (len) => ops.op_mango_random_bytes(Number(len));
    globalThis._mangoStartFetch = (id, url, method, headers, body, origin, mode, creds) => ops.op_mango_start_fetch(Number(id), String(url), String(method), String(headers), String(body), String(origin), String(mode), !!creds);
    globalThis._mangoFetch = (url, method, headers, body, origin, mode, creds) => ops.op_mango_fetch(String(url), String(method), String(headers), body != null ? String(body) : null, String(origin), String(mode), !!creds);
    globalThis._mangoLsGet = (k) => ops.op_mango_ls_get(String(k));
    globalThis._mangoLsSet = (k, v) => ops.op_mango_ls_set(String(k), String(v));
    globalThis._mangoLsRemove = (k) => ops.op_mango_ls_remove(String(k));
    globalThis._mangoLsClear = () => ops.op_mango_ls_clear();
    globalThis._mangoLsKeys = () => ops.op_mango_ls_keys();
    globalThis._mangoSsGet = (k) => ops.op_mango_ss_get(String(k));
    globalThis._mangoSsSet = (k, v) => ops.op_mango_ss_set(String(k), String(v));
    globalThis._mangoSsRemove = (k) => ops.op_mango_ss_remove(String(k));
    globalThis._mangoSsClear = () => ops.op_mango_ss_clear();
    globalThis._mangoSsKeys = () => ops.op_mango_ss_keys();
    globalThis._mangoIdbLoad = (k) => ops.op_mango_idb_load(String(k));
    globalThis._mangoIdbSave = (k, v) => ops.op_mango_idb_save(String(k), String(v));
    globalThis._mangoIdbDelete = (k) => ops.op_mango_idb_delete(String(k));
    globalThis._mangoIdbList = () => ops.op_mango_idb_list();
    globalThis._mangoWorkerCreate = (id, url) => ops.op_mango_worker_create(Number(id), String(url));
    globalThis._mangoWorkerPostMessage = (id, msg) => ops.op_mango_worker_post_message(Number(id), String(msg));
    globalThis._mangoWorkerTerminate = (id) => ops.op_mango_worker_terminate(Number(id));
    globalThis._mangoBlobRegister = (id, data) => ops.op_mango_blob_register(String(id), String(data));
    globalThis._mangoBlobRegisterBytes = (id, data, ct) => ops.op_mango_blob_register_bytes(String(id), data, String(ct || 'application/octet-stream'));
    globalThis._mangoBlobRevoke = (id) => ops.op_mango_blob_revoke(String(id));
    globalThis._mangoWsConnect = (id, url, protocols) => ops.op_mango_ws_connect(Number(id), String(url), String(protocols || ''));
    globalThis._mangoWsSend = (id, data) => ops.op_mango_ws_send(Number(id), String(data));
    globalThis._mangoWsClose = (id, code, reason) => ops.op_mango_ws_close(Number(id), Number(code), String(reason));
    globalThis._mangoNavigate = (url) => ops.op_mango_navigate(String(url));
    globalThis._mangoOpenWindow = (url, target, features) => ops.op_mango_open_window(String(url || ''), String(target || ''), String(features || ''));
    globalThis._mangoRegisterSubframeHtml = (url, html) => ops.op_mango_register_subframe_html(String(url), String(html));
    globalThis._mangoRegisterSubframePolicy = (url, policy) => ops.op_mango_register_subframe_policy(String(url), policy === null || policy === undefined ? null : String(policy));
    globalThis._mangoMarkDomDirty = () => ops.op_mango_mark_dom_dirty();
    globalThis.alert = (msg) => ops.op_mango_alert(String(msg));

    // BroadcastChannel, SharedWorker & Web Locks
    globalThis._mangoBroadcastCreate = (id, name) => ops.op_mango_broadcast_create(Number(id), String(name));
    globalThis._mangoGetCrossOriginIsolated = () => ops.op_mango_get_cross_origin_isolated();
    globalThis._mangoCreateRealm = () => ops.op_mango_create_realm();
    globalThis._mangoGetValueRealmId = (val) => ops.op_mango_get_value_realm_id(val);
    globalThis._mangoEvalInRealm = (id, code, winProxy, selfVal, parentVal, topVal, docVal, locVal) =>
        ops.op_mango_eval_in_realm(Number(id), String(code), winProxy, selfVal, parentVal, topVal, docVal, locVal);
    globalThis._mangoCallInRealm = (id, fnVal, thisVal, argsArr) =>
        ops.op_mango_call_in_realm(Number(id), fnVal, thisVal, Array.isArray(argsArr) ? argsArr : []);
    globalThis._mangoBroadcastPost = (id, name, msg) => ops.op_mango_broadcast_post(Number(id), String(name), String(msg));
    globalThis._mangoBroadcastClose = (id, name) => ops.op_mango_broadcast_close(Number(id), String(name));
    globalThis._mangoSharedWorkerConnect = (portId, url, name) => ops.op_mango_shared_worker_connect(Number(portId), String(url), String(name));
    globalThis._mangoSharedWorkerPost = (portId, msg) => ops.op_mango_shared_worker_post(Number(portId), String(msg));
    globalThis._mangoSharedWorkerClosePort = (portId) => ops.op_mango_shared_worker_close_port(Number(portId));
    globalThis._mangoLocksRequest = (name, mode, ifAvail, steal, clientId) => ops.op_mango_locks_request(String(name), String(mode), !!ifAvail, !!steal, String(clientId));
    globalThis._mangoLocksRelease = (name, grantId) => ops.op_mango_locks_release(String(name), Number(grantId));
    globalThis._mangoLocksAbort = (name, reqId) => ops.op_mango_locks_abort(String(name), Number(reqId));
    globalThis._mangoLocksQuery = () => ops.op_mango_locks_query();

    // Console
    const cLog = (t) => ops.op_mango_console(0, t);
    const cInfo = (t) => ops.op_mango_console(1, t);
    const cWarn = (t) => ops.op_mango_console(2, t);
    const cError = (t) => ops.op_mango_console(3, t);
    const _consoleTimers = new Map();
    const _consoleCounters = new Map();
    globalThis.console = {
        log: (...args) => cLog(args.map(String).join(' ')),
        debug: (...args) => cLog(args.map(String).join(' ')),
        info: (...args) => cInfo(args.map(String).join(' ')),
        warn: (...args) => cWarn(args.map(String).join(' ')),
        error: (...args) => cError(args.map(a => (a && typeof a === 'object' && a.stack) ? String(a.stack) : String(a)).join(' ')),
        trace: (...args) => cError(args.map(String).join(' ') + '\n' + (new Error().stack || '')),
        assert: (condition, ...args) => {
            if (!condition) {
                cError("Assertion failed: " + (args.length ? args.map(String).join(' ') : "console.assert"));
            }
        },
        clear: () => {},
        dir: (...args) => cLog(args.map(String).join(' ')),
        dirxml: (...args) => cLog(args.map(String).join(' ')),
        table: (...args) => cLog(args.map(String).join(' ')),
        group: (...args) => cLog(args.map(String).join(' ')),
        groupCollapsed: (...args) => cLog(args.map(String).join(' ')),
        groupEnd: () => {},
        count: (label = 'default') => {
            const key = String(label);
            const count = (_consoleCounters.get(key) || 0) + 1;
            _consoleCounters.set(key, count);
            cInfo(`${key}: ${count}`);
        },
        countReset: (label = 'default') => {
            _consoleCounters.delete(String(label));
        },
        time: (label = 'default') => {
            _consoleTimers.set(String(label), (typeof performance !== 'undefined' && performance.now) ? performance.now() : Date.now());
        },
        timeLog: (label = 'default', ...args) => {
            const key = String(label);
            const start = _consoleTimers.get(key);
            if (start !== undefined) {
                const now = (typeof performance !== 'undefined' && performance.now) ? performance.now() : Date.now();
                cInfo(`${key}: ${now - start} ms ${args.map(String).join(' ')}`);
            } else {
                cWarn(`Timer '${key}' does not exist`);
            }
        },
        timeEnd: (label = 'default') => {
            const key = String(label);
            const start = _consoleTimers.get(key);
            if (start !== undefined) {
                const now = (typeof performance !== 'undefined' && performance.now) ? performance.now() : Date.now();
                _consoleTimers.delete(key);
                cInfo(`${key}: ${now - start} ms`);
            } else {
                cWarn(`Timer '${key}' does not exist`);
            }
        },
        timeStamp: () => {},
        profile: () => {},
        profileEnd: () => {}
    };
})();
"##;
