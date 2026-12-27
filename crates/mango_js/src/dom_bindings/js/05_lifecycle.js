    // Per-node wrapper cache. DOM element identity requires that wrapping the
    // same node twice yields the same object (`document.querySelector('#a') ===
    // document.querySelector('#a')`). A strong cache would keep every wrapper
    // (and therefore every detached DOM node) alive for the lifetime of the
    // document, so store weak references and use a FinalizationRegistry to tell
    // Rust when the last wrapper for a node has been collected. Detached nodes
    // can then be recycled safely.
    var _wrapperCache = {};
    var _pinnedWrappers = {};
    var _wrapperRegistry = (typeof FinalizationRegistry === 'function')
        ? new FinalizationRegistry(function(held) {
            var entry = _wrapperCache[held.id];
            if (entry && entry.token === held.token) {
                delete _wrapperCache[held.id];
            }
            if (typeof _releaseWrapper === 'function') {
                _releaseWrapper(held.id);
            }
        })
        : null;

    function _getCachedWrapper(nodeId) {
        var entry = _wrapperCache[nodeId];
        if (!entry) return null;
        if (entry.ref) {
            var obj = entry.ref.deref();
            if (obj) return obj;
            delete _wrapperCache[nodeId];
            return null;
        }
        return entry.value || null;
    }

    function _isAttachedToDocument(nodeId) {
        if (typeof _getParentNode !== 'function') return false;
        var cur = nodeId;
        var depth = 0;
        while (cur > 0 && depth < 4096) {
            var p = _getParentNode(cur);
            if (p === 0) return true;
            if (p < 0) {
                if (typeof _getShadowHost === 'function') {
                    var host = _getShadowHost(cur);
                    if (host && host > 0) {
                        cur = host;
                        depth++;
                        continue;
                    }
                }
                return false;
            }
            cur = p;
            depth++;
        }
        return cur === 0;
    }

    function _pinWrapper(nodeId, el) {
        if (nodeId == null) return;
        var target = el || _getCachedWrapper(nodeId);
        if (target) {
            _pinnedWrappers[nodeId] = target;
        }
    }

    function _unpinWrapper(nodeId) {
        if (nodeId != null) {
            delete _pinnedWrappers[nodeId];
        }
    }

    function _pruneDetachedPinnedWrappers() {
        for (var id in _pinnedWrappers) {
            if (!_isAttachedToDocument(Number(id))) {
                delete _pinnedWrappers[id];
            }
        }
    }
    globalThis._pinWrapper = _pinWrapper;
    globalThis._unpinWrapper = _unpinWrapper;
    globalThis._pruneDetachedPinnedWrappers = _pruneDetachedPinnedWrappers;

    // Hook low-level tree attach/detach ops so connected wrappers remain alive
    // in reference-counted QuickJS while detached nodes remain eligible for GC.
    if (typeof globalThis._removeChild === 'function') {
        var __rawRemoveChild = globalThis._removeChild;
        globalThis._removeChild = function(p, c) {
            _unpinWrapper(c);
            return __rawRemoveChild(p, c);
        };
    }
    if (typeof globalThis._replaceChild === 'function') {
        var __rawReplaceChild = globalThis._replaceChild;
        globalThis._replaceChild = function(p, n, o) {
            _unpinWrapper(o);
            var res = __rawReplaceChild(p, n, o);
            if (_isAttachedToDocument(n)) {
                _pinWrapper(n);
            }
            return res;
        };
    }
    if (typeof globalThis._appendChild === 'function') {
        var __rawAppendChild = globalThis._appendChild;
        globalThis._appendChild = function(p, c) {
            var res = __rawAppendChild(p, c);
            if (_isAttachedToDocument(c)) {
                _pinWrapper(c);
            }
            return res;
        };
    }
    if (typeof globalThis._insertBefore === 'function') {
        var __rawInsertBefore = globalThis._insertBefore;
        globalThis._insertBefore = function(p, n, r) {
            var res = __rawInsertBefore(p, n, r);
            if (_isAttachedToDocument(n)) {
                _pinWrapper(n);
            }
            return res;
        };
    }

    function _storeWrapper(nodeId, el) {
        if (typeof WeakRef === 'function' && _wrapperRegistry) {
            var token = {};
            _wrapperCache[nodeId] = { ref: new WeakRef(el), token: token };
            _wrapperRegistry.register(el, { id: nodeId, token: token }, token);
            if (typeof _retainWrapper === 'function') _retainWrapper(nodeId);
            if (_isAttachedToDocument(nodeId)) {
                _pinnedWrappers[nodeId] = el;
            }
        } else {
            _wrapperCache[nodeId] = { value: el };
        }
    }

    // Nodes with active DOM listeners must remain strongly reachable while they
    // stay attached so V8 cannot drop `el._listeners` when user code omits a
    // local reference (e.g. `document.getElementById('f').addEventListener(...)`).
    var _wrapperListenerRefs = Object.create(null);
    function _retainListenerWrapper(el) {
        if (el && el._nodeId !== undefined && el._nodeId !== null) {
            _wrapperListenerRefs[el._nodeId] = el;
        }
    }
    function _releaseListenerWrapper(el) {
        if (!el || el._nodeId === undefined || el._nodeId === null) return;
        var ls = el._listeners;
        if (ls) {
            for (var k in ls) {
                if (ls[k] && ls[k].length > 0) return;
            }
        }
        delete _wrapperListenerRefs[el._nodeId];
    }

    function _invokeConnectedCallback(node, visited) {
        if (!node || typeof node !== 'object' || node.nodeType !== 1) return;
        if (!visited) visited = new Set();
        if (visited.has(node)) return;
        visited.add(node);

        if (typeof node.connectedCallback === 'function' && !node._isCustomConnected) {
            node._isCustomConnected = true;
            try {
                node.connectedCallback();
            } catch(e) {
                if (typeof console !== 'undefined' && console.warn) {
                    console.warn("[_invokeConnectedCallback connectedCallback error on " + (node.tagName||"") + "]:", (e && e.stack) ? e.stack : e);
                }
            }
        }
        if (typeof node.attached === 'function' && !node._isAttachedCalled) {
            node._isAttachedCalled = true;
            try {
                node.attached();
            } catch(e) {
                if (typeof console !== 'undefined' && console.warn) {
                    console.warn("[_invokeConnectedCallback attached error on " + (node.tagName||"") + "]:", (e && e.stack) ? e.stack : e);
                }
            }
        }
        if (node.usePatchedLifecycles) {
            node.lifecycleIsConnected = true;
        }
        var ctrl = node.polymerController;
        if (ctrl && typeof ctrl === 'object') {
            if (typeof ctrl.connectedCallback === 'function' && !ctrl._isCustomConnected) {
                ctrl._isCustomConnected = true;
                try {
                    ctrl.connectedCallback();
                } catch(e) {
                    if (typeof console !== 'undefined' && console.warn) {
                        console.warn("[_invokeConnectedCallback polymerController.connectedCallback error]:", e);
                    }
                }
            }
            if (typeof ctrl.attached === 'function' && !ctrl._isAttachedCalled) {
                ctrl._isAttachedCalled = true;
                try { ctrl.attached(); } catch(e) {}
            }
        }
        if ((ctrl || node.usePatchedLifecycles || typeof globalThis.Polymer !== 'undefined') && typeof node.dispatchEvent === 'function') {
            try {
                node.dispatchEvent((typeof globalThis.CustomEvent === 'function')
                    ? new globalThis.CustomEvent('attached', { bubbles: true, composed: true })
                    : { type: 'attached', target: node, bubbles: true, composed: true });
            } catch(e) {}
        }
        var nodeTag = (node.tagName || '').toLowerCase();
        var isMainDoc = (typeof document !== 'undefined' && (node.ownerDocument === document || !node.ownerDocument));
        var handledScriptLoadAsync = false;
        var docBase = (typeof document !== 'undefined' && (document.baseURI || (typeof location !== 'undefined' && location.href))) || '';
        if (isMainDoc && nodeTag === 'script' && node.isConnected && !node._alreadyStarted && (node._dynamicallyInserted || !node._parserInserted)) {
            node._alreadyStarted = true;
            var hasNoModule = node.hasAttribute && node.hasAttribute('nomodule');
            var scriptType = (node.getAttribute && node.getAttribute('type')) ? String(node.getAttribute('type')).trim().toLowerCase() : '';
            var isJs = !hasNoModule && (!scriptType || scriptType === 'text/javascript' || scriptType === 'application/javascript' || scriptType === 'module' || scriptType === 'text/ecmascript' || scriptType === 'application/ecmascript');
            var scriptSrc = (node.getAttribute && node.getAttribute('src')) ? String(node.getAttribute('src')).trim() : '';
            var runScriptCode = function(jsCode) {
                if (!jsCode || !jsCode.trim()) return;
                var prevScript = (typeof document !== 'undefined') ? document.currentScript : null;
                if (typeof globalThis.__setCurrentScript === 'function') globalThis.__setCurrentScript(node);
                try {
                    (1, eval)(jsCode);
                } catch(err) {
                    if (typeof console !== 'undefined' && console.error) console.error('[Script error]:', err);
                } finally {
                    if (typeof globalThis.__setCurrentScript === 'function') globalThis.__setCurrentScript(prevScript);
                }
            };
            if (isJs && scriptSrc) {
                var fireScriptEvent = function(evName) {
                    node._hasDispatchedLoad = true;
                    try {
                        var h = node['on' + evName];
                        if (typeof h === 'function') h.call(node, typeof Event === 'function' ? new Event(evName) : { type: evName, target: node });
                        if (typeof node.dispatchEvent === 'function') node.dispatchEvent(typeof Event === 'function' ? new Event(evName) : { type: evName, target: node });
                    } catch(e) {}
                };
                if (scriptSrc.toLowerCase().indexOf('data:') === 0) {
                    var cIdx = scriptSrc.indexOf(',');
                    if (cIdx !== -1) {
                        var metaPart = scriptSrc.substring(0, cIdx).toLowerCase();
                        var rawPayload = scriptSrc.substring(cIdx + 1);
                        var decodedJs = '';
                        try {
                            decodedJs = metaPart.indexOf(';base64') !== -1 ? atob(rawPayload) : decodeURIComponent(rawPayload);
                        } catch(e) { decodedJs = rawPayload; }
                        handledScriptLoadAsync = true;
                        setTimeout(function() {
                            runScriptCode(decodedJs);
                            fireScriptEvent('load');
                        }, 0);
                    }
                } else {
                    var resolvedScriptUrl = scriptSrc;
                    try {
                        if (docBase) resolvedScriptUrl = new URL(scriptSrc, docBase).href;
                    } catch(e) {}
                    var cachedJs = (globalThis.__subresourceMap && (globalThis.__subresourceMap[resolvedScriptUrl] !== undefined
                        ? globalThis.__subresourceMap[resolvedScriptUrl]
                        : globalThis.__subresourceMap[scriptSrc]));
                    if (cachedJs !== undefined) {
                        handledScriptLoadAsync = true;
                        setTimeout(function() {
                            runScriptCode(String(cachedJs));
                            fireScriptEvent('load');
                        }, 0);
                    } else if (typeof fetch === 'function' && /^https?:\/\//i.test(resolvedScriptUrl)) {
                        handledScriptLoadAsync = true;
                        node._hasDispatchedLoad = true;
                        fetch(resolvedScriptUrl, { mode: 'no-cors' }).then(function(res) {
                            if (!res || (!res.ok && res.status !== 0)) {
                                fireScriptEvent('error');
                                return;
                            }
                            return res.text().then(function(jsText) {
                                runScriptCode(jsText);
                                fireScriptEvent('load');
                            });
                        }).catch(function() {
                            fireScriptEvent('error');
                        });
                    }
                }
            } else if (isJs) {
                var code = (node.text !== undefined && node.text !== null) ? node.text : (node.textContent || '');
                runScriptCode(code);
            }
        }
        if ((nodeTag === 'script' || nodeTag === 'link' || nodeTag === 'style') && !node._hasDispatchedLoad && !handledScriptLoadAsync) {
            node._hasDispatchedLoad = true;
            var fireLoad = function() {
                try {
                    if (typeof node.onload === 'function') node.onload({ type: 'load', target: node });
                    if (typeof node.dispatchEvent === 'function') node.dispatchEvent(new Event('load'));
                } catch(e) {}
            };
            var extractCssImportUrls = function(cssText, baseUrl) {
                var urls = [];
                var re = /@import\s+(?:url\(\s*)?(?:'([^']*)'|"([^"]*)"|([^)\s;]+))\s*\)?/gi;
                var m;
                while ((m = re.exec(cssText)) !== null) {
                    var raw = (m[1] || m[2] || m[3] || '').trim();
                    if (!raw || raw.startsWith('data:')) continue;
                    try {
                        var abs = new URL(raw, baseUrl).href;
                        urls.push(abs);
                    } catch(e) {}
                }
                return urls;
            };
            var fetchImportTree = function(seedUrls, baseUrl, depth, visited) {
                if (depth > 8 || !seedUrls || seedUrls.length === 0) return Promise.resolve();
                var tasks = [];
                for (var idx = 0; idx < seedUrls.length; idx++) {
                    (function(absUrl) {
                        if (visited[absUrl]) return;
                        visited[absUrl] = true;
                        tasks.push(
                            fetch(absUrl).then(function(res) {
                                return res.ok ? res.text() : '';
                            }).then(function(cssText) {
                                if (cssText && typeof globalThis._registerExternalStylesheet === 'function') {
                                    globalThis._registerExternalStylesheet(0, absUrl, cssText);
                                }
                                var nested = extractCssImportUrls(cssText || '', absUrl);
                                return fetchImportTree(nested, absUrl, depth + 1, visited);
                            }).catch(function() {})
                        );
                    })(seedUrls[idx]);
                }
                return Promise.all(tasks);
            };
            var relAttr = (nodeTag === 'link' && node.getAttribute) ? String(node.getAttribute('rel') || '').toLowerCase() : '';
            var hrefAttr = (nodeTag === 'link' && node.getAttribute) ? String(node.getAttribute('href') || '').trim() : '';
            if (nodeTag === 'link' && /\bstylesheet\b/.test(relAttr) && hrefAttr && !hrefAttr.startsWith('data:') && typeof fetch === 'function') {
                var resolvedHref = hrefAttr;
                try { resolvedHref = new URL(hrefAttr, docBase).href; } catch(e) {}
                fetch(resolvedHref).then(function(res) {
                    return res.ok ? res.text() : '';
                }).then(function(cssText) {
                    if (typeof globalThis._registerExternalStylesheet === 'function') {
                        globalThis._registerExternalStylesheet(node._nodeId || 0, resolvedHref, cssText || '');
                    }
                    var visited = {};
                    visited[resolvedHref] = true;
                    return fetchImportTree(extractCssImportUrls(cssText || '', resolvedHref), resolvedHref, 1, visited);
                }).catch(function() {}).then(fireLoad);
            } else if (nodeTag === 'style' && typeof fetch === 'function') {
                var styleCss = node.textContent || '';
                var importUrls = extractCssImportUrls(styleCss, docBase);
                if (importUrls.length > 0) {
                    fetchImportTree(importUrls, docBase, 0, {}).then(fireLoad);
                } else {
                    setTimeout(fireLoad, 0);
                }
            } else {
                setTimeout(fireLoad, 0);
            }
        }
        var kids = node.childNodes;
        if (kids) {
            for (var i = 0; i < kids.length; i++) {
                _invokeConnectedCallback(kids[i], visited);
            }
        }
        var shadow = node.shadowRoot || node._shadowRoot || node._shadowRootInstance;
        if (shadow) {
            _invokeConnectedCallback(shadow, visited);
        } else if (node.root && node.root !== node && node.root.host === node) {
            _invokeConnectedCallback(node.root, visited);
        }
    }
    globalThis._invokeConnectedCallback = _invokeConnectedCallback;

    function _invokeDisconnectedCallback(node, visited) {
        if (!node || typeof node !== 'object') return;
        if (!visited) visited = new Set();
        if (visited.has(node)) return;
        visited.add(node);

        if (node._nodeId !== undefined && node._nodeId !== null && !node.isConnected) {
            delete _wrapperListenerRefs[node._nodeId];
        }

        if (typeof node.disconnectedCallback === 'function' && node._isCustomConnected) { node._isCustomConnected = false; try { node.disconnectedCallback(); } catch(e) {} }
        if (typeof node.detached === 'function' && node._isAttachedCalled) { node._isAttachedCalled = false; try { node.detached(); } catch(e) {} }
        if (node.polymerController && typeof node.polymerController.detached === 'function' && node.polymerController._isAttachedCalled) { node.polymerController._isAttachedCalled = false; try { node.polymerController.detached(); } catch(e) {} }
        var kids = node.childNodes;
        if (kids) {
            for (var i = 0; i < kids.length; i++) {
                _invokeDisconnectedCallback(kids[i], visited);
            }
        }
        var disShadow = node.shadowRoot || node._shadowRoot || node._shadowRootInstance;
        if (disShadow) {
            _invokeDisconnectedCallback(disShadow, visited);
        } else if (node.root && node.root !== node && node.root.host === node) {
            _invokeDisconnectedCallback(node.root, visited);
        }
    }
    globalThis._invokeDisconnectedCallback = _invokeDisconnectedCallback;

    function _invokeMoveCallback(node, wasConnected, visited) {
        if (!node || typeof node !== 'object') return;
        if (!visited) visited = new Set();
        if (visited.has(node)) return;
        visited.add(node);

        if (node.isConnected) {
            if (typeof node.connectedMoveCallback === 'function') {
                node._isCustomConnected = true;
                try { node.connectedMoveCallback(); } catch(e) {}
            } else if (wasConnected) {
                if (typeof node.disconnectedCallback === 'function') {
                    try { node.disconnectedCallback(); } catch(e) {}
                }
                if (typeof node.connectedCallback === 'function') {
                    node._isCustomConnected = true;
                    try { node.connectedCallback(); } catch(e) {}
                }
            } else if (typeof node.connectedCallback === 'function') {
                node._isCustomConnected = true;
                try { node.connectedCallback(); } catch(e) {}
            }
        }
        var kids = node.childNodes;
        if (kids) {
            for (var i = 0; i < kids.length; i++) {
                _invokeMoveCallback(kids[i], wasConnected, visited);
            }
        }
        var mvShadow = node.shadowRoot || node._shadowRoot || node._shadowRootInstance;
        if (mvShadow) {
            _invokeMoveCallback(mvShadow, wasConnected, visited);
        } else if (node.root && node.root !== node && node.root.host === node) {
            _invokeMoveCallback(node.root, wasConnected, visited);
        }
    }
    globalThis._invokeMoveCallback = _invokeMoveCallback;

    function _invokeAttributeChangedCallback(el, name, oldVal, newVal) {
        if (!el || typeof el !== 'object') return;
        if (oldVal === newVal) return;
        var tag = el.tagName ? String(el.tagName).toLowerCase() : '';
        var ctor = (typeof globalThis !== 'undefined' && globalThis.customElements && globalThis.customElements.get && tag)
            ? globalThis.customElements.get(tag)
            : null;
        ctor = ctor || el.constructor;
        var obs = (ctor && ctor.observedAttributes) || el.observedAttributes;
        if (Array.isArray(obs)) {
            var matches = false;
            for (var i = 0; i < obs.length; i++) {
                if (String(obs[i]).toLowerCase() === String(name).toLowerCase()) {
                    matches = true;
                    break;
                }
            }
            if (matches && typeof el.attributeChangedCallback === 'function') {
                try {
                    el.attributeChangedCallback(name, oldVal, newVal, null);
                } catch(e) {}
            }
        }
    }
