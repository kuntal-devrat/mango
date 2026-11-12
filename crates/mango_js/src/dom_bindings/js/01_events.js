    function _normalizeEventOptions(options) {
        var capture = false;
        var once = false;
        var passive = false;
        var signal = null;
        if (typeof options === 'boolean') {
            capture = options;
        } else if (options && typeof options === 'object') {
            capture = !!options.capture;
            once = !!options.once;
            passive = !!options.passive;
            signal = options.signal || null;
        }
        return { capture: capture, once: once, passive: passive, signal: signal };
    }

    function _addDOMEventListener(target, type, listener, options) {
        if (!listener || !target) return;
        type = String(type);
        if (!target._listeners) target._listeners = {};
        if (!target._listeners[type]) target._listeners[type] = [];

        var opts = _normalizeEventOptions(options);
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

        if (opts.signal && typeof opts.signal.addEventListener === 'function') {
            var onAbort = function() {
                _removeDOMEventListener(target, type, listener, { capture: opts.capture });
                if (typeof opts.signal.removeEventListener === 'function') {
                    opts.signal.removeEventListener('abort', onAbort);
                }
            };
            opts.signal.addEventListener('abort', onAbort);
        }

        if (typeof document !== 'undefined' && (target === document || (typeof globalThis !== 'undefined' && target === globalThis)) && (type === 'DOMContentLoaded' || type === 'load')) {
            if (document.readyState === 'complete') {
                setTimeout(function() {
                    try {
                        if (typeof listener === 'function') listener.call(target, { type: type, target: target, bubbles: false });
                        else if (listener && typeof listener.handleEvent === 'function') listener.handleEvent({ type: type, target: target, bubbles: false });
                    } catch(e) {}
                }, 0);
            }
        }
    }

    function _removeDOMEventListener(target, type, listener, options) {
        if (!target || !target._listeners) return;
        type = String(type);
        if (!target._listeners[type]) return;
        var capture = false;
        if (typeof options === 'boolean') {
            capture = options;
        } else if (options && typeof options === 'object') {
            capture = !!options.capture;
        }
        target._listeners[type] = target._listeners[type].filter(function(item) {
            return !(item.fn === listener && item.capture === capture);
        });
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
        if (target && (target.nodeType === 3 || target.nodeType === 4)) {
            target = target.parentElement || target.parentNode || target;
        }
        var type = String(event.type);
        if (event.composed === undefined) {
            var isComp = (type === 'click' || type.startsWith('pointer') || type.startsWith('mouse') || type.startsWith('key') || type.startsWith('touch') || type === 'focus' || type === 'blur' || type === 'focusin' || type === 'focusout');
            if (isComp) event.composed = true;
        }
        event.target = target;
        event.isTrusted = !!event.isTrusted;
        event.defaultPrevented = !!event.defaultPrevented;
        event._stopped = false;
        event._stopImmediate = false;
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
            if (typeof globalThis !== 'undefined' && cur === globalThis.window) {
                break;
            } else if (cur === document) {
                if (typeof globalThis !== 'undefined' && globalThis.window && globalThis.window !== document) {
                    path.push(globalThis.window);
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

        function invokeListenersOnNode(node, phaseIsCapture) {
            if (!node) return;
            event.target = _retarget(target, node);
            event.currentTarget = node;
            if (node === event.target) {
                event.eventPhase = 2; /* AT_TARGET */
            } else if (phaseIsCapture) {
                event.eventPhase = 1; /* CAPTURING_PHASE */
            } else {
                event.eventPhase = 3; /* BUBBLING_PHASE */
            }

            if (node._listeners && node._listeners[type]) {
                var listeners = node._listeners[type].slice();
                for (var i = 0; i < listeners.length; i++) {
                    if (event._stopImmediate) break;
                    var entry = listeners[i];
                    if (event.eventPhase === 2 /* AT_TARGET */ || entry.capture === phaseIsCapture) {
                        if (entry.once) {
                            _removeDOMEventListener(node, type, entry.fn, { capture: entry.capture });
                        }
                        event._currentPassive = !!entry.passive;
                        try {
                            if (typeof entry.fn === 'function') {
                                entry.fn.call(node, event);
                            } else if (entry.fn && typeof entry.fn.handleEvent === 'function') {
                                entry.fn.handleEvent(event);
                            }
                        } catch (e) {
                            if (typeof console !== 'undefined' && console.error) console.error(e);
                        } finally {
                            event._currentPassive = false;
                        }
                    }
                }
            }

            if (!phaseIsCapture && !event._stopImmediate) {
                if (typeof node[onProp] !== 'function' && typeof node.getAttribute === 'function') {
                    var attrCode = node.getAttribute(onProp);
                    if (attrCode) {
                        try {
                            node[onProp] = new Function("event", "with (this) { " + attrCode + "\n}");
                        } catch (e) {}
                    }
                }
                if (typeof node[onProp] === 'function') {
                    try {
                        node[onProp].call(node, event);
                    } catch (e) {
                        if (typeof console !== 'undefined' && console.error) console.error(e);
                    }
                }
            }
        }

        // Phase 1: Capturing Phase (window -> document -> ancestors down to target's parent)
        for (var j = path.length - 1; j > 0; j--) {
            if (event._stopped || event._stopImmediate) break;
            invokeListenersOnNode(path[j], true);
        }

        // Phase 2: At Target Phase
        if (!event._stopped && !event._stopImmediate) {
            invokeListenersOnNode(target, false);
        }

        // Phase 3: Bubbling Phase (target's parent -> document -> window)
        if (event.bubbles && !event._stopped && !event._stopImmediate) {
            for (var k = 1; k < path.length; k++) {
                if (event._stopped || event._stopImmediate) break;
                invokeListenersOnNode(path[k], false);
            }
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
                        if (form) {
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

        event.eventPhase = 0;
        event.currentTarget = null;
        event.target = _retarget(target, document);
        return !event.defaultPrevented;
    }

