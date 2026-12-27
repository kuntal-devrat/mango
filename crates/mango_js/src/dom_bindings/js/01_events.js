    // V8 stack frames look like `at fn (http://host/file.html:12:5)` or
    // `at http://host/file.html:12:5`. Uncaught-error event handlers observe
    // the throw site, so the topmost frame is the best source for it.
    function _isInternalShimLine(line) {
        return line.indexOf('<dom_shim>') !== -1 ||
            line.indexOf('<web_apis>') !== -1 ||
            line.indexOf('<prelude>') !== -1 ||
            line.indexOf('<init>') !== -1 ||
            line.indexOf('<worker_platform>') !== -1 ||
            line.indexOf('<worker_init>') !== -1;
    }

    function _errorLocation(e) {
        var source = (!e || typeof e !== 'object') ? new Error() : e;
        if (source.lineno > 0) {
            return { filename: source.filename || '', lineno: source.lineno, colno: source.colno || 0 };
        }
        var stack = '';
        try { stack = String(source.stack || ''); } catch (err) { return { filename: '', lineno: 0, colno: 0 }; }
        var lines = stack.split('\n');
        for (var i = 0; i < lines.length; i++) {
            var line = lines[i];
            if (line.indexOf('at ') === -1) continue;
            if (_isInternalShimLine(line)) continue;
            var m = /(?:.*\(|^\s*at\s+)(.+?):(\d+):(\d+)\)?$/.exec(line.trim());
            if (m) {
                return { filename: m[1], lineno: parseInt(m[2], 10), colno: parseInt(m[3], 10) };
            }
        }
        return { filename: '', lineno: 0, colno: 0 };
    }

    function _reportException(e, targetWin) {
        if (typeof console !== 'undefined' && console.error) console.error(e);
        var win = targetWin || ((typeof window !== 'undefined') ? window : (typeof globalThis !== 'undefined' ? globalThis : null));
        if (!win) return;
        var msg = (e && e.message !== undefined) ? String(e.message) : String(e);
        var loc = _errorLocation(e);
        var notHandled = true;
        if (typeof win.onerror === 'function') {
            try {
                var res = win.onerror.call(win, msg, loc.filename, loc.lineno, loc.colno, e);
                if (res === true) notHandled = false;
            } catch(err) {}
        }
        if (typeof win.dispatchEvent === 'function' && typeof globalThis.ErrorEvent === 'function') {
            try {
                var evt = new globalThis.ErrorEvent('error', { message: msg, error: e, filename: loc.filename, lineno: loc.lineno, colno: loc.colno, cancelable: true, bubbles: false });
                evt._skipOnError = true;
                win.dispatchEvent(evt);
            } catch(err) {}
        }
    }
    globalThis._reportException = _reportException;

    function _normalizeEventOptions(options, target, type) {
        var capture = false;
        var once = false;
        var passiveExplicit = undefined;
        var signal = null;
        if (options && typeof options === 'object') {
            capture = !!options.capture;
            once = !!options.once;
            if (options.passive !== undefined) passiveExplicit = !!options.passive;
            signal = options.signal || null;
        } else if (options !== undefined && options !== null) {
            // The third argument is `(EventListenerOptions or boolean)`. Every
            // non-object value is coerced to a boolean, so `2.3` means capture
            // (the WPT `EventListenerOptions-capture` contract), while `0`,
            // `-0`, `NaN` and `""` mean bubble.
            capture = Boolean(options);
        }
        var passive = passiveExplicit !== undefined ? passiveExplicit : false;
        if (passiveExplicit === undefined && target && (type === 'touchstart' || type === 'touchmove' || type === 'wheel' || type === 'mousewheel')) {
            var docObj = (typeof document !== 'undefined') ? document : null;
            if (target === globalThis || (typeof window !== 'undefined' && target === window) ||
                (docObj && (target === docObj || target === docObj.documentElement || target === docObj.body))) {
                passive = true;
            }
        }
        return { capture: capture, once: once, passive: passive, signal: signal };
    }

    function _addDOMEventListener(target, type, listener, options) {
        if (!target) return;
        type = String(type);
        var opts = _normalizeEventOptions(options, target, type);
        if (!listener) return;
        if (!target._listeners) target._listeners = {};
        if (!target._listeners[type]) target._listeners[type] = [];

        if (opts.signal && opts.signal.aborted) return;

        for (var i = 0; i < target._listeners[type].length; i++) {
            var item = target._listeners[type][i];
            if (item.fn === listener && item.capture === opts.capture) {
                return;
            }
        }

        var entry = {
            fn: listener,
            capture: opts.capture,
            once: opts.once,
            passive: opts.passive,
            signal: opts.signal
        };
        target._listeners[type].push(entry);
        if (typeof _retainListenerWrapper === 'function') {
            _retainListenerWrapper(target);
        }

        if (opts.signal && typeof opts.signal.addEventListener === 'function') {
            var onAbort = function() {
                _removeDOMEventListener(target, type, listener, { capture: opts.capture });
                if (typeof opts.signal.removeEventListener === 'function') {
                    opts.signal.removeEventListener('abort', onAbort);
                }
            };
            opts.signal.addEventListener('abort', onAbort);
        }
    }

    function _removeDOMEventListener(target, type, listener, options) {
        // WebIDL converts the options argument before the algorithm runs, so
        // the `capture` getter must fire even when no listener matches.
        var capture = false;
        if (options && typeof options === 'object') {
            capture = !!options.capture;
        } else if (options !== undefined && options !== null) {
            capture = Boolean(options);
        }
        if (!target || !target._listeners) return;
        type = String(type);
        if (!target._listeners[type]) return;
        for (var i = 0; i < target._listeners[type].length; i++) {
            var item = target._listeners[type][i];
            if (item.fn === listener && item.capture === capture) {
                item.removed = true;
                target._listeners[type].splice(i, 1);
                if (typeof _releaseListenerWrapper === 'function') {
                    _releaseListenerWrapper(target);
                }
                break;
            }
        }
    }

    if (typeof globalThis.ToggleEvent === 'undefined') {
        function ToggleEvent(type, dict) {
            dict = dict || {};
            var evt = (typeof globalThis.Event === 'function') ? new globalThis.Event(type, dict) : { type: type };
            evt.oldState = (dict && dict.oldState !== undefined) ? String(dict.oldState) : 'closed';
            evt.newState = (dict && dict.newState !== undefined) ? String(dict.newState) : 'closed';
            return evt;
        }
        if (typeof globalThis.Event === 'function') {
            ToggleEvent.prototype = Object.create(globalThis.Event.prototype);
            ToggleEvent.prototype.constructor = ToggleEvent;
        }
        globalThis.ToggleEvent = ToggleEvent;
    }

    if (typeof globalThis.ValidityState === 'undefined') {
        function ValidityState(flags) {
            if (flags) {
                this.badInput = !!flags.badInput;
                this.customError = !!flags.customError;
                this.patternMismatch = !!flags.patternMismatch;
                this.rangeOverflow = !!flags.rangeOverflow;
                this.rangeUnderflow = !!flags.rangeUnderflow;
                this.stepMismatch = !!flags.stepMismatch;
                this.tooLong = !!flags.tooLong;
                this.tooShort = !!flags.tooShort;
                this.typeMismatch = !!flags.typeMismatch;
                this.valueMissing = !!flags.valueMissing;
                this.valid = !this.badInput && !this.customError && !this.patternMismatch &&
                             !this.rangeOverflow && !this.rangeUnderflow && !this.stepMismatch &&
                             !this.tooLong && !this.tooShort && !this.typeMismatch && !this.valueMissing;
            } else {
                this.badInput = false;
                this.customError = false;
                this.patternMismatch = false;
                this.rangeOverflow = false;
                this.rangeUnderflow = false;
                this.stepMismatch = false;
                this.tooLong = false;
                this.tooShort = false;
                this.typeMismatch = false;
                this.valueMissing = false;
                this.valid = true;
            }
        }
        ValidityState.prototype = {
            constructor: ValidityState,
            badInput: false,
            customError: false,
            patternMismatch: false,
            rangeOverflow: false,
            rangeUnderflow: false,
            stepMismatch: false,
            tooLong: false,
            tooShort: false,
            typeMismatch: false,
            valueMissing: false,
            valid: true
        };
        Object.defineProperty(ValidityState.prototype, Symbol.toStringTag, {
            value: 'ValidityState',
            configurable: true
        });
        globalThis.ValidityState = ValidityState;
    }

    if (typeof globalThis.EventTarget !== 'undefined' && globalThis.EventTarget.prototype) {
        if (!globalThis.EventTarget.prototype.closest) {
            globalThis.EventTarget.prototype.closest = function(sel) {
                if (arguments.length === 0 || sel === undefined) {
                    throw new TypeError("Failed to execute 'closest': 1 argument required, but only 0 present.");
                }
                return null;
            };
        }
    }

    function _getRootNode(node) {
        var cur = node;
        while (cur) {
            if (cur.nodeType === 9 /* Document */ || cur.nodeType === 11 /* DocumentFragment / ShadowRoot */) {
                return cur;
            }
            var next = cur.parentNode || cur.parentElement;
            if (!next && cur._nodeId !== undefined && cur._nodeId !== null && typeof _getParentNode === 'function') {
                var pid = _getParentNode(cur._nodeId);
                if (pid === 0) next = document;
                else if (pid > 0) next = _wrapElement(pid);
            }
            if (!next) return cur;
            cur = next;
        }
        return cur;
    }

    function _isShadowInclusiveAncestor(root, node) {
        var cur = node;
        var guard = 0;
        while (cur && guard++ < 128) {
            if (cur === root) return true;
            if (cur.host) {
                cur = cur.host;
            } else {
                var next = cur.parentNode || cur.parentElement;
                if (!next && cur._nodeId !== undefined && cur._nodeId !== null && typeof _getParentNode === 'function') {
                    var pid = _getParentNode(cur._nodeId);
                    if (pid === 0) next = document;
                    else if (pid > 0) next = _wrapElement(pid);
                }
                cur = next;
            }
        }
        return false;
    }

    function _retarget(origin, recipient) {
        if (!origin || !recipient) return origin;
        var cur = origin;
        var guard = 0;
        while (cur && guard++ < 64) {
            var root = _getRootNode(cur);
            if (!root || root.nodeType !== 11 || !root.host) {
                return cur;
            }
            if (_isShadowInclusiveAncestor(root, recipient)) {
                return cur;
            }
            cur = root.host;
        }
        return cur;
    }

    function _dispatchDOMEvent(target, event) {
        if (!event || typeof event !== 'object') {
            if (typeof globalThis.Event === 'function') {
                event = new globalThis.Event(String(event));
            } else {
                event = { type: String(event), bubbles: false, cancelable: false };
            }
        }
        if (event._dispatchFlag || event._initialized === false) {
            var DOMEx = (typeof globalThis !== 'undefined' && globalThis.DOMException) || Error;
            throw new DOMEx("The event is already being dispatched or is uninitialized.", "InvalidStateError");
        }
        event._dispatchFlag = true;
        var type = String(event.type);
        if (event.composed === undefined) {
            var isComp = (type === 'click' || type.startsWith('pointer') || type.startsWith('mouse') || type.startsWith('key') || type.startsWith('touch') || type === 'focus' || type === 'blur' || type === 'focusin' || type === 'focusout');
            if (isComp) event.composed = true;
        }
        event.target = target;
        // `isTrusted` is a getter-only accessor, so platform-dispatched
        // events carry their trust flag in `_trusted` for the dispatcher.
        if (event._trusted === true) {
            event._isTrusted = true;
        } else if (typeof event._isTrusted === 'undefined' && typeof event.isTrusted === 'boolean') {
            event._isTrusted = event.isTrusted;
        }
        event.defaultPrevented = !!event.defaultPrevented;
        event._stopped = !!event._stopped;
        event._stopImmediate = !!event._stopImmediate;
        if (typeof event.preventDefault !== 'function') {
            event.preventDefault = function() {
                if (this.cancelable !== false) {
                    this.defaultPrevented = true;
                }
            };
        }
        if (typeof event.stopPropagation !== 'function') {
            event.stopPropagation = function() {
                this._stopped = true;
            };
        }
        if (typeof event.stopImmediatePropagation !== 'function') {
            event.stopImmediatePropagation = function() {
                this._stopImmediate = true;
                this._stopped = true;
            };
        }

        // HTML5 Popover auto light-dismiss
        if ((type === 'click' || type === 'pointerdown') && globalThis._popoverStack && globalThis._popoverStack.length > 0) {
            var toClose = [];
            for (var pi = globalThis._popoverStack.length - 1; pi >= 0; pi--) {
                var p = globalThis._popoverStack[pi];
                if (p && p.popover === 'auto') {
                    var isInside = (p === target) || (typeof p.contains === 'function' && p.contains(target));
                    var isInvoker = (target && target.popoverTargetElement === p);
                    if (!isInside && !isInvoker) {
                        toClose.push(p);
                    }
                }
            }
            for (var ci = 0; ci < toClose.length; ci++) {
                try { toClose[ci].hidePopover(); } catch(e) {}
            }
        } else if (type === 'keydown' && (event.key === 'Escape' || event.keyCode === 27) && globalThis._popoverStack && globalThis._popoverStack.length > 0) {
            for (var pi = globalThis._popoverStack.length - 1; pi >= 0; pi--) {
                var p = globalThis._popoverStack[pi];
                if (p && p.popover === 'auto') {
                    try { p.hidePopover(); } catch(e) {}
                    if (typeof event.preventDefault === 'function') event.preventDefault();
                    break;
                }
            }
        }

        var path = [];
        var cur = target;
        var guard = 0;
        while (cur && guard++ < 256) {
            path.push(cur);
            if (typeof globalThis !== 'undefined' && (cur === globalThis.window || cur._isSubframeWindow)) {
                break;
            } else if (cur === document || cur.nodeType === 9) {
                var docWin = cur.defaultView || (cur === document && typeof globalThis !== 'undefined' ? globalThis.window : null);
                if (docWin && docWin !== cur && type !== 'load') {
                    path.push(docWin);
                }
                break;
            } else {
                var p = cur.parentNode || cur.parentElement;
                if (!p && cur._nodeId !== undefined && cur._nodeId !== null) {
                    var pid = (typeof _getParentNode === 'function') ? _getParentNode(cur._nodeId) : -1;
                    if (pid === 0) p = document;
                    else if (pid > 0) p = _wrapElement(pid);
                }
                if (p) {
                    cur = p;
                } else if (cur.host) {
                    if (event.composed !== false) {
                        cur = cur.host;
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            }
        }

        var cleanPath = [];
        for (var p = 0; p < path.length; p++) {
            if (cleanPath.indexOf(path[p]) === -1) {
                cleanPath.push(path[p]);
            }
        }
        path = cleanPath;

        event.composedPath = function() {
            if (!event._dispatchFlag) return [];
            var res = [];
            var callerNode = event.currentTarget || target;
            var callerRoot = callerNode ? _getRootNode(callerNode) : null;
            for (var i = 0; i < path.length; i++) {
                var pNode = path[i];
                var pRoot = _getRootNode(pNode);
                if (pRoot && pRoot.mode === 'closed' && callerRoot !== pRoot && !_isShadowInclusiveAncestor(pRoot, callerNode)) {
                    continue;
                }
                res.push(pNode);
            }
            return res;
        };

        var onProp = 'on' + type;

        function _isTargetFullyActive(node) {
            if (!node) return false;
            if (node.nodeType !== undefined) {
                var doc = (node.nodeType === 9) ? node : (node.ownerDocument || node._ownerDocument);
                if (!doc) return true;
                return (typeof globalThis._isDocumentFullyActive === 'function') ? globalThis._isDocumentFullyActive(doc) : true;
            }
            if (node._creationDoc && typeof globalThis._isDocumentFullyActive === 'function') {
                if (!globalThis._isDocumentFullyActive(node._creationDoc)) return false;
            }
            var win = (typeof globalThis._getRealmWindow === 'function') ? globalThis._getRealmWindow(node) : (node._creationRealm || null);
            if (win && typeof globalThis._isWindowFullyActive === 'function') {
                return globalThis._isWindowFullyActive(win);
            }
            return true;
        }

        function invokeListenersOnNode(node, phaseStr) {
            if (!node || event._stopped) return;
            if (!_isTargetFullyActive(node)) return;
            var isTarget = (node === target);
            event.target = _retarget(target, node);
            event.currentTarget = node;
            if (isTarget) {
                event.eventPhase = 2; /* AT_TARGET */
            } else if (phaseStr === 'capturing') {
                event.eventPhase = 1; /* CAPTURING_PHASE */
            } else {
                event.eventPhase = 3; /* BUBBLING_PHASE */
            }

            if (node._listeners && node._listeners[type]) {
                var listeners = node._listeners[type].slice();
                for (var i = 0; i < listeners.length; i++) {
                    if (event._stopImmediate) break;
                    if (!_isTargetFullyActive(node)) break;
                    var entry = listeners[i];
                    if (entry.removed) continue;
                    if (phaseStr === 'capturing' && !entry.capture) continue;
                    if (phaseStr === 'bubbling' && entry.capture) continue;

                    var cbWin = (typeof globalThis._getRealmWindow === 'function') ? globalThis._getRealmWindow(entry.fn) : null;
                    if (cbWin && typeof globalThis._isWindowFullyActive === 'function' && !globalThis._isWindowFullyActive(cbWin)) {
                        continue;
                    }

                    if (entry.once) {
                        _removeDOMEventListener(node, type, entry.fn, { capture: entry.capture });
                    }
                    event._currentPassive = !!entry.passive;
                    var prevWinEvent = (typeof window !== 'undefined') ? window.event : undefined;
                    if (typeof window !== 'undefined') {
                        window.event = event;
                    }
                    try {
                        var fn = entry.fn;
                        if (typeof fn === 'function') {
                            if (cbWin && cbWin._realmId > 0 && typeof globalThis._mangoCallInRealm === 'function') {
                                var rFn = globalThis._mangoCallInRealm(cbWin._realmId, fn, node, [event]);
                                if (!rFn[0]) throw rFn[1];
                            } else {
                                fn.call(node, event);
                            }
                        } else if (fn && typeof fn === 'object') {
                            if (cbWin && cbWin._realmId > 0 && typeof globalThis._mangoCallInRealm === 'function') {
                                if (!cbWin._invokeEventListener) {
                                    cbWin._invokeEventListener = cbWin.Function('l', 'e', 'var h = l.handleEvent; if (typeof h !== "function") throw new TypeError("handleEvent is not callable"); return h.call(l, e);');
                                }
                                var rObj = globalThis._mangoCallInRealm(cbWin._realmId, cbWin._invokeEventListener, cbWin, [fn, event]);
                                if (!rObj[0]) throw rObj[1];
                            } else {
                                var handle = fn.handleEvent;
                                if (typeof handle !== 'function') {
                                    throw new TypeError("handleEvent is not callable");
                                }
                                handle.call(fn, event);
                            }
                        }
                    } catch (e) {
                        _reportException(e, cbWin);
                    } finally {
                        event._currentPassive = false;
                        if (typeof window !== 'undefined') {
                            window.event = prevWinEvent;
                        }
                    }
                }
            }

            if (phaseStr === 'bubbling' && !event._stopImmediate && _isTargetFullyActive(node)) {
                if (event._skipOnError && onProp === 'onerror') return;
                if (typeof node[onProp] !== 'function' && typeof node.getAttribute === 'function') {
                    var attrCode = node.getAttribute(onProp);
                    if (attrCode) {
                        try {
                            var nodeWin = (node.ownerDocument && (node.ownerDocument.defaultView || node.ownerDocument._creationRealm)) || null;
                            var FnCtor = (nodeWin && nodeWin.Function) ? nodeWin.Function : Function;
                            node[onProp] = new FnCtor("event", "with (this) { " + attrCode + "\n}");
                        } catch (e) {}
                    }
                }
                if (typeof node[onProp] === 'function') {
                    var onCbWin = (typeof globalThis._getRealmWindow === 'function') ? globalThis._getRealmWindow(node[onProp]) : null;
                    if (onCbWin && typeof globalThis._isWindowFullyActive === 'function' && !globalThis._isWindowFullyActive(onCbWin)) {
                        return;
                    }
                    var prevWinEvent = (typeof window !== 'undefined') ? window.event : undefined;
                    if (typeof window !== 'undefined') {
                        window.event = event;
                    }
                    try {
                        if (onProp === 'onerror' && (node === globalThis || (typeof window !== 'undefined' && node === window) || node._isSubframeWindow)) {
                            var errMsg = (event && event.message !== undefined) ? String(event.message) : String(event);
                            var errFile = (event && event.filename) || '';
                            var errLine = (event && event.lineno) || 0;
                            var errCol = (event && event.colno) || 0;
                            var errObj = (event && event.error !== undefined) ? event.error : event;
                            node[onProp].call(node, errMsg, errFile, errLine, errCol, errObj);
                        } else {
                            if (onCbWin && onCbWin._realmId > 0 && typeof globalThis._mangoCallInRealm === 'function') {
                                var rOn = globalThis._mangoCallInRealm(onCbWin._realmId, node[onProp], node, [event]);
                                if (!rOn[0]) throw rOn[1];
                            } else {
                                node[onProp].call(node, event);
                            }
                        }
                    } catch (e) {
                        _reportException(e, onCbWin);
                    } finally {
                        if (typeof window !== 'undefined') {
                            window.event = prevWinEvent;
                        }
                    }
                }
            }
        }

        var activationTarget = null;
        var preActState = null;
        var _getInputTypeLower = function(el) {
            if (!el) return '';
            var t = (el.getAttribute && el.getAttribute('type')) || el.type || '';
            return String(t).toLowerCase();
        };
        var _findLabelControl = function(labelEl) {
            if (!labelEl) return null;
            var forId = labelEl.getAttribute && labelEl.getAttribute('for');
            if (forId) {
                var r = labelEl.getRootNode ? labelEl.getRootNode() : (labelEl.ownerDocument || globalThis.document);
                if (r && r.getElementById) return r.getElementById(forId);
                if (typeof document !== 'undefined' && document.getElementById) return document.getElementById(forId);
            }
            var walk = function(n) {
                var kids = n && (n.children || n.childNodes || []);
                for (var i = 0; i < kids.length; i++) {
                    var c = kids[i];
                    if (!c || c.nodeType !== 1) continue;
                    var t = (c.tagName || '').toLowerCase();
                    if (t === 'button' || t === 'select' || t === 'textarea' || t === 'meter' || t === 'output' || t === 'progress') return c;
                    if (t === 'input' && _getInputTypeLower(c) !== 'hidden') return c;
                    var f = walk(c);
                    if (f) return f;
                }
                return null;
            };
            return walk(labelEl);
        };
        var _isInteractiveActivationNode = function(n) {
            if (!n || n.nodeType !== 1) return false;
            var t = (n.tagName || '').toLowerCase();
            if (t === 'button' || t === 'select' || t === 'textarea') return true;
            if (t === 'input') return _getInputTypeLower(n) !== 'hidden';
            if ((t === 'a' || t === 'area') && n.hasAttribute && n.hasAttribute('href')) return true;
            if (t === 'summary') {
                var sp = n.parentNode || n._parentNode;
                return Boolean(sp && sp.nodeType === 1 && (sp.tagName || '').toLowerCase() === 'details');
            }
            return false;
        };
        var _hasActivationBehavior = function(cand, pathIndex) {
            if (!cand || cand.nodeType !== 1) return false;
            var cTag = (cand.tagName || '').toLowerCase();
            if (cTag === 'input') {
                var it = _getInputTypeLower(cand);
                return (it === 'checkbox' || it === 'radio' || it === 'submit' || it === 'image' || it === 'reset' || it === 'button');
            }
            if (cTag === 'button') {
                return true;
            }
            if ((cTag === 'a' || cTag === 'area') && cand.hasAttribute && cand.hasAttribute('href')) {
                return true;
            }
            if (cTag === 'summary') {
                var sp = cand.parentNode || cand._parentNode;
                return Boolean(sp && sp.nodeType === 1 && (sp.tagName || '').toLowerCase() === 'details');
            }
            if (cTag === 'label') {
                for (var pi = 0; pi < pathIndex; pi++) {
                    if (_isInteractiveActivationNode(path[pi])) return false;
                }
                return _findLabelControl(cand) !== null;
            }
            return false;
        };
        var _findRadioPrev = function(el) {
            var rname = el.name || (el.getAttribute && el.getAttribute('name'));
            if (!rname) return null;
            var formOwner = el.form || (el.closest && el.closest('form')) || null;
            var root = el.getRootNode ? el.getRootNode() : (el.ownerDocument || globalThis.document);
            if (!root || !root.querySelectorAll) return null;
            var candidates = root.querySelectorAll('input[type="radio"], input[type="RADIO"]');
            for (var i = 0; i < candidates.length; i++) {
                var c = candidates[i];
                if (c !== el && (c.name || (c.getAttribute && c.getAttribute('name'))) === rname) {
                    var cOwner = c.form || (c.closest && c.closest('form')) || null;
                    if (cOwner === formOwner && Boolean(c.checked)) {
                        return c;
                    }
                }
            }
            return null;
        };
        var _applyCheckedState = function(el, checkedVal, clearGroup) {
            if (!el) return;
            if (!el.hasAttribute('data-mango-default-checked')) {
                el.setAttribute('data-mango-default-checked', el.hasAttribute('checked') ? 'true' : 'false');
            }
            el.setAttribute('data-mango-checked', checkedVal ? 'true' : 'false');
            if (checkedVal) el.setAttribute('checked', '');
            else el.removeAttribute('checked');
            if (checkedVal && clearGroup) {
                var rname = el.name || (el.getAttribute && el.getAttribute('name'));
                if (rname) {
                    var formOwner = el.form || (el.closest && el.closest('form')) || null;
                    var root = el.getRootNode ? el.getRootNode() : (el.ownerDocument || globalThis.document);
                    if (root && root.querySelectorAll) {
                        var candidates = root.querySelectorAll('input[type="radio"], input[type="RADIO"]');
                        for (var i = 0; i < candidates.length; i++) {
                            var c = candidates[i];
                            if (c !== el && (c.name || (c.getAttribute && c.getAttribute('name'))) === rname) {
                                var cOwner = c.form || (c.closest && c.closest('form')) || null;
                                if (cOwner === formOwner) {
                                    c.setAttribute('data-mango-checked', 'false');
                                    c.removeAttribute('checked');
                                }
                            }
                        }
                    }
                }
            }
        };

        var isMouseClick = (type === 'click' && (
            (typeof globalThis.MouseEvent === 'function' && (event instanceof globalThis.MouseEvent)) ||
            event._isSyntheticClick === true
        ));
        if (isMouseClick) {
            for (var ai = 0; ai < path.length; ai++) {
                if (ai > 0 && !event.bubbles) break;
                if (_hasActivationBehavior(path[ai], ai)) {
                    activationTarget = path[ai];
                    break;
                }
            }
            if (activationTarget && (activationTarget.tagName || '').toLowerCase() === 'input') {
                var preType = _getInputTypeLower(activationTarget);
                if (preType === 'checkbox') {
                    var prevDyn = activationTarget.getAttribute('data-mango-checked');
                    var oldVal = prevDyn !== null ? (prevDyn === 'true') : activationTarget.hasAttribute('checked');
                    preActState = { kind: 'checkbox', prevChecked: oldVal };
                    _applyCheckedState(activationTarget, !oldVal, false);
                } else if (preType === 'radio') {
                    var prevDynR = activationTarget.getAttribute('data-mango-checked');
                    var oldValR = prevDynR !== null ? (prevDynR === 'true') : activationTarget.hasAttribute('checked');
                    var prevRadioEl = !oldValR ? _findRadioPrev(activationTarget) : null;
                    preActState = { kind: 'radio', prevChecked: oldValR, prevRadioEl: prevRadioEl };
                    if (!oldValR) {
                        _applyCheckedState(activationTarget, true, true);
                    }
                }
            }
        }

        try {
            // Loop 1: Capturing phase in reverse order (window down to target)
            for (var j = path.length - 1; j >= 0; j--) {
                if (event._stopped || event._stopImmediate) break;
                invokeListenersOnNode(path[j], 'capturing');
            }

            // Loop 2: Bubbling phase in forward order (target up to window)
            for (var k = 0; k < path.length; k++) {
                if (event._stopped || event._stopImmediate) break;
                if (path[k] !== target && !event.bubbles) break;
                invokeListenersOnNode(path[k], 'bubbling');
            }

            // Default keyboard activation behaviors (HTML § 4.10)
            if (!event.defaultPrevented && (type === 'keydown' || type === 'keyup')) {
                var active = (typeof document !== 'undefined') ? document.activeElement : null;
                var actTarget = (active && active !== document && active !== document.body) ? active : target;
                if (actTarget && actTarget.nodeType === 1) {
                    var aTag = (actTarget.tagName || '').toLowerCase();
                    var aType = (actTarget.type || (actTarget.getAttribute && actTarget.getAttribute('type')) || '').toLowerCase();
                    var key = event.key || '';
                    var keyCode = event.keyCode || 0;

                    // Enter key (keydown)
                    if (type === 'keydown' && (key === 'Enter' || keyCode === 13)) {
                        var isButtonLike = (aTag === 'button' || (aTag === 'input' && (aType === 'button' || aType === 'submit' || aType === 'reset')) || (aTag === 'a' && (actTarget.href || actTarget.getAttribute('href'))));
                        if (isButtonLike && typeof actTarget.click === 'function') {
                            actTarget.click();
                        } else if (aTag === 'input' && (aType === 'text' || aType === 'search' || aType === 'url' || aType === 'email' || aType === 'password' || aType === 'tel' || aType === 'number' || !aType)) {
                            var form = actTarget.form || (actTarget.closest ? actTarget.closest('form') : null);
                            if (form && form.isConnected) {
                                var submitBtn = form.querySelector ? form.querySelector('button[type="submit"], input[type="submit"], button:not([type])') : null;
                                if (submitBtn && typeof submitBtn.click === 'function') {
                                    submitBtn.click();
                                } else if (typeof form.requestSubmit === 'function') {
                                    try { form.requestSubmit(); } catch(e) { if (typeof form.submit === 'function') form.submit(); }
                                } else if (typeof form.submit === 'function') {
                                    form.submit();
                                }
                            }
                        }
                    }
                    // Spacebar key (keydown -> prevent scroll, keyup -> click)
                    else if (key === ' ' || key === 'Spacebar' || keyCode === 32) {
                        var isButtonOrToggle = (aTag === 'button' || (aTag === 'input' && (aType === 'button' || aType === 'submit' || aType === 'reset' || aType === 'checkbox' || aType === 'radio')));
                        if (isButtonOrToggle) {
                            if (type === 'keydown') {
                                if (typeof event.preventDefault === 'function') event.preventDefault();
                            } else if (type === 'keyup') {
                                if (typeof actTarget.click === 'function') actTarget.click();
                            }
                        }
                    }
                }
            }
        } finally {
            event._dispatchFlag = false;
            event._stopped = false;
            event._stopImmediate = false;
            event.eventPhase = 0;
            event.currentTarget = null;
            event.target = _retarget(target, document);
        }

        // Post-dispatch activation / legacy-canceled-activation behavior (eventPhase === Event.NONE)
        if (activationTarget) {
            var actTag = (activationTarget.tagName || '').toLowerCase();
            var curInputType = (actTag === 'input') ? _getInputTypeLower(activationTarget) : '';
            var isCanceledOrMorphed = event.defaultPrevented || (preActState && actTag === 'input' && curInputType !== preActState.kind);
            if (isCanceledOrMorphed && preActState && actTag === 'input') {
                _applyCheckedState(activationTarget, preActState.prevChecked, false);
                if (preActState.kind === 'radio' && preActState.prevRadioEl) {
                    _applyCheckedState(preActState.prevRadioEl, true, false);
                }
            } else if (!event.defaultPrevented) {
                if (actTag === 'input' || actTag === 'button') {
                    var actType = _getInputTypeLower(activationTarget) || (actTag === 'button' ? 'submit' : '');
                    if (actType === 'checkbox' && actTag === 'input') {
                        if (typeof globalThis.Event === 'function') {
                            activationTarget.dispatchEvent(new globalThis.Event('input', { bubbles: true, composed: true }));
                            activationTarget.dispatchEvent(new globalThis.Event('change', { bubbles: true }));
                        }
                    } else if (actType === 'radio' && actTag === 'input') {
                        if (!preActState || !preActState.prevChecked) {
                            if (typeof globalThis.Event === 'function') {
                                activationTarget.dispatchEvent(new globalThis.Event('input', { bubbles: true, composed: true }));
                                activationTarget.dispatchEvent(new globalThis.Event('change', { bubbles: true }));
                            }
                        }
                    } else if ((actType === 'submit' || actType === 'image') && !activationTarget.disabled) {
                        var form = activationTarget.form || (activationTarget.closest ? activationTarget.closest('form') : null);
                        if (form && form.isConnected) {
                            if (typeof form.requestSubmit === 'function') {
                                try { form.requestSubmit(activationTarget); } catch(e) { if (typeof form.submit === 'function') form.submit(); }
                            } else if (typeof form.submit === 'function') {
                                form.submit();
                            }
                        }
                    } else if (actType === 'reset' && !activationTarget.disabled) {
                        var rform = activationTarget.form || (activationTarget.closest ? activationTarget.closest('form') : null);
                        if (rform && rform.isConnected && typeof rform.reset === 'function') {
                            rform.reset();
                        }
                    }
                } else if (actTag === 'a' || actTag === 'area') {
                    var rawHref = activationTarget.getAttribute ? activationTarget.getAttribute('href') : null;
                    if (rawHref !== null) {
                        if (rawHref.indexOf('javascript:') === 0) {
                            var jsCode = rawHref.slice(11);
                            try { (0, eval)(jsCode); } catch(e) {}
                        } else if (rawHref.indexOf('#') === 0 && typeof window !== 'undefined' && window.location) {
                            try { window.location.hash = rawHref; } catch(e) {}
                        }
                    }
                } else if (actTag === 'summary') {
                    var details = activationTarget.parentNode || activationTarget._parentNode;
                    if (details && details.nodeType === 1 && (details.tagName || '').toLowerCase() === 'details') {
                        var wasOpen = details.hasAttribute('open');
                        if (wasOpen) details.removeAttribute('open');
                        else details.setAttribute('open', '');
                        if (typeof details.dispatchEvent === 'function') {
                            try {
                                var tgEvt = (typeof globalThis.ToggleEvent === 'function')
                                    ? new globalThis.ToggleEvent('toggle', { oldState: wasOpen ? 'open' : 'closed', newState: wasOpen ? 'closed' : 'open' })
                                    : new globalThis.Event('toggle');
                                details.dispatchEvent(tgEvt);
                            } catch(e) {}
                        }
                    }
                } else if (actTag === 'label') {
                    var ctrl = _findLabelControl(activationTarget);
                    if (ctrl && !ctrl.disabled && ctrl !== target && typeof ctrl.click === 'function' && !activationTarget._activatingControl) {
                        activationTarget._activatingControl = true;
                        try { ctrl.click(); } finally { activationTarget._activatingControl = false; }
                    }
                }
            }
        }
        return !event.defaultPrevented;
    }

