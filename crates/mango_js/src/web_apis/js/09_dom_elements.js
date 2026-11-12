    globalThis.Element.prototype.closest = function(sel) {
        var cur = this;
        while (cur && (cur.nodeType === 1 || cur.nodeType === 9)) {
            if (cur.matches && cur.matches(sel)) return cur;
            cur = cur.parentElement || cur.parentNode || cur.host;
        }
        return null;
    };
    globalThis.Element.prototype.checkVisibility = function(options) {
        var checkOpacity = options && options.checkOpacity;
        var checkVisibilityCSS = options && options.checkVisibilityCSS;
        if (typeof window !== 'undefined' && window.getComputedStyle) {
            var cs = window.getComputedStyle(this);
            if (!cs) return false;
            if (cs.display === 'none') return false;
            if (cs.contentVisibility === 'hidden') return false;
            if (checkVisibilityCSS && cs.visibility === 'hidden') return false;
            if (checkOpacity && (cs.opacity === '0' || Number(cs.opacity) === 0)) return false;
        }
        var rect = this.getBoundingClientRect();
        return rect.width > 0 || rect.height > 0 || (this.getClientRects && this.getClientRects().length > 0);
    };
    globalThis.Element.prototype.focus         = function() {
        if (this.focus && this.focus !== globalThis.Element.prototype.focus) return this.focus.apply(this, arguments);
        if (this.disabled) return;
        if (typeof document !== 'undefined') {
            var prev = document.activeElement;
            if (prev === this) return;
            document.activeElement = this;
            if (prev && prev !== this && prev.dispatchEvent) {
                if (globalThis._setFocusState && prev._nodeId) globalThis._setFocusState(prev._nodeId, false);
                prev.dispatchEvent(new (globalThis.FocusEvent || globalThis.CustomEvent)('blur', { bubbles: false, relatedTarget: this }));
                prev.dispatchEvent(new (globalThis.FocusEvent || globalThis.CustomEvent)('focusout', { bubbles: true, relatedTarget: this }));
            }
            if (globalThis._setFocusState && this._nodeId) globalThis._setFocusState(this._nodeId, true);
            this.dispatchEvent(new (globalThis.FocusEvent || globalThis.CustomEvent)('focus', { bubbles: false, relatedTarget: prev }));
            this.dispatchEvent(new (globalThis.FocusEvent || globalThis.CustomEvent)('focusin', { bubbles: true, relatedTarget: prev }));
        }
    };
    globalThis.Element.prototype.blur          = function() {
        if (this.blur && this.blur !== globalThis.Element.prototype.blur) return this.blur.apply(this, arguments);
        if (globalThis._setFocusState && this._nodeId) globalThis._setFocusState(this._nodeId, false);
        if (typeof document !== 'undefined' && document.activeElement === this) {
            document.activeElement = document.body || null;
        }
        var next = (typeof document !== 'undefined') ? document.activeElement : null;
        this.dispatchEvent(new (globalThis.FocusEvent || globalThis.CustomEvent)('blur', { bubbles: false, relatedTarget: next }));
        this.dispatchEvent(new (globalThis.FocusEvent || globalThis.CustomEvent)('focusout', { bubbles: true, relatedTarget: next }));
    };
    if (!globalThis._pointerCaptures) {
        globalThis._pointerCaptures = new Map();
    }
    globalThis._setPointerCapture = function(element, pointerId) {
        pointerId = Number(pointerId) || 0;
        globalThis._pointerCaptures.set(pointerId, element);
        if (element && typeof element.dispatchEvent === 'function') {
            try {
                element.dispatchEvent(new (globalThis.PointerEvent || globalThis.CustomEvent)('gotpointercapture', {
                    pointerId: pointerId,
                    bubbles: false
                }));
            } catch(e) {}
        }
    };
    globalThis._releasePointerCapture = function(element, pointerId) {
        pointerId = Number(pointerId) || 0;
        if (globalThis._pointerCaptures.get(pointerId) === element) {
            globalThis._pointerCaptures.delete(pointerId);
            if (element && typeof element.dispatchEvent === 'function') {
                try {
                    element.dispatchEvent(new (globalThis.PointerEvent || globalThis.CustomEvent)('lostpointercapture', {
                        pointerId: pointerId,
                        bubbles: false
                    }));
                } catch(e) {}
            }
        }
    };
    globalThis._hasPointerCapture = function(element, pointerId) {
        pointerId = Number(pointerId) || 0;
        return globalThis._pointerCaptures.get(pointerId) === element;
    };

    globalThis.Element.prototype.setPointerCapture = function(pointerId) {
        globalThis._setPointerCapture(this, pointerId);
    };
    globalThis.Element.prototype.releasePointerCapture = function(pointerId) {
        globalThis._releasePointerCapture(this, pointerId);
    };
    globalThis.Element.prototype.hasPointerCapture = function(pointerId) {
        return globalThis._hasPointerCapture(this, pointerId);
    };

    globalThis.Element.prototype.click         = function() {
        if (this.click && this.click !== globalThis.Element.prototype.click) return this.click.apply(this, arguments);
        if (this.disabled) return;
        var evt = (typeof globalThis.MouseEvent === 'function')
            ? new globalThis.MouseEvent('click', { bubbles: true, cancelable: true, composed: true, view: (typeof window !== 'undefined' ? window : null), detail: 1 })
            : { type: 'click', target: this, bubbles: true, cancelable: true, composed: true, defaultPrevented: false };
        var notPrevented = this.dispatchEvent(evt);
        if (notPrevented !== false && !evt.defaultPrevented) {
            var tag = (this.tagName || '').toLowerCase();
            if (tag === 'button') {
                var btype = (this.type || (this.getAttribute && this.getAttribute('type')) || 'submit').toLowerCase();
                var form = this.form || (this.closest ? this.closest('form') : null);
                if (form) {
                    if (btype === 'submit') {
                        if (typeof form.requestSubmit === 'function') {
                            try { form.requestSubmit(this); } catch(e) { if (typeof form.submit === 'function') form.submit(); }
                        } else if (typeof form.submit === 'function') {
                            form.submit();
                        }
                    } else if (btype === 'reset') {
                        if (typeof form.reset === 'function') form.reset();
                    }
                }
            } else if (tag === 'input') {
                var itype = (this.type || (this.getAttribute && this.getAttribute('type')) || 'text').toLowerCase();
                if (itype === 'checkbox') {
                    this.checked = !this.checked;
                    try {
                        this.dispatchEvent(new Event('input', { bubbles: true }));
                        this.dispatchEvent(new Event('change', { bubbles: true }));
                    } catch(e) {}
                } else if (itype === 'radio') {
                    if (!this.checked) {
                        var rname = this.name || (this.getAttribute && this.getAttribute('name')) || '';
                        if (rname) {
                            var scope = this.form || (this.closest ? this.closest('form') : null) || (this.ownerDocument || (typeof document !== 'undefined' ? document : null));
                            if (scope && typeof scope.querySelectorAll === 'function') {
                                try {
                                    var radios = scope.querySelectorAll('input[type="radio"]');
                                    for (var ri = 0; ri < radios.length; ri++) {
                                        var other = radios[ri];
                                        if (other !== this && (other.name === rname || (other.getAttribute && other.getAttribute('name') === rname))) {
                                            other.checked = false;
                                        }
                                    }
                                } catch(e) {}
                            }
                        }
                        this.checked = true;
                        try {
                            this.dispatchEvent(new Event('input', { bubbles: true }));
                            this.dispatchEvent(new Event('change', { bubbles: true }));
                        } catch(e) {}
                    }
                } else if (itype === 'submit' || itype === 'image') {
                    var form = this.form || (this.closest ? this.closest('form') : null);
                    if (form) {
                        if (typeof form.requestSubmit === 'function') {
                            try { form.requestSubmit(this); } catch(e) { if (typeof form.submit === 'function') form.submit(); }
                        } else if (typeof form.submit === 'function') {
                            form.submit();
                        }
                    }
                } else if (itype === 'reset') {
                    var form = this.form || (this.closest ? this.closest('form') : null);
                    if (form && typeof form.reset === 'function') form.reset();
                }
            } else if (tag === 'a') {
                var href = this.href || (this.getAttribute && this.getAttribute('href'));
                if (href && !href.startsWith('javascript:void') && href !== '#') {
                    if (href.startsWith('javascript:')) {
                        try { (1, eval)(decodeURIComponent(href.slice(11))); } catch(e) {}
                    } else if (this.target === '_blank') {
                        if (typeof window !== 'undefined' && typeof window.open === 'function') {
                            try { window.open(href, '_blank'); } catch(e) {}
                        }
                    } else if (typeof location !== 'undefined') {
                        location.href = href;
                    }
                }
            } else if (tag === 'summary') {
                var details = this.closest ? this.closest('details') : (this.parentElement || this.parentNode);
                if (details && (details.tagName || '').toLowerCase() === 'details') {
                    details.open = !details.open;
                    try { details.dispatchEvent(new Event('toggle', { bubbles: false })); } catch(e) {}
                }
            }
        }
    };
    globalThis.Element.prototype.scrollIntoView = function(options) {
        var rect = this.getBoundingClientRect();
        var block = 'start';
        var inline = 'nearest';
        var behavior = 'auto';

        if (options === false) {
            block = 'end';
            inline = 'nearest';
        } else if (typeof options === 'object' && options !== null) {
            if (options.block !== undefined) block = String(options.block);
            if (options.inline !== undefined) inline = String(options.inline);
            if (options.behavior !== undefined) behavior = String(options.behavior);
        }

        function _computeOffset(cur, rStart, rEnd, vpSize, align) {
            var elemSize = rEnd - rStart;
            var start = cur + rStart;
            var end = cur + rEnd;
            if (align === 'start') return start;
            if (align === 'end') return end - vpSize;
            if (align === 'center') return start - (vpSize - elemSize) / 2;
            // 'nearest'
            if (rStart >= 0 && rEnd <= vpSize) return cur;
            if (rStart < 0 && rEnd > vpSize) return cur;
            if (rStart < 0) return start;
            if (rEnd > vpSize) return end - vpSize;
            return cur;
        }

        var win = (typeof window !== 'undefined') ? window : globalThis;
        var curX = win.scrollX || 0;
        var curY = win.scrollY || 0;
        var vpW = win.innerWidth || 800;
        var vpH = win.innerHeight || 600;

        var targetX = _computeOffset(curX, rect.left, rect.right, vpW, inline);
        var targetY = _computeOffset(curY, rect.top, rect.bottom, vpH, block);

        var docEl = (typeof document !== 'undefined') ? (document.documentElement || document.body) : null;
        var maxX = (docEl && docEl.scrollWidth > vpW) ? (docEl.scrollWidth - vpW) : targetX;
        var maxY = (docEl && docEl.scrollHeight > vpH) ? (docEl.scrollHeight - vpH) : targetY;

        targetX = Math.max(0, Math.min(targetX, maxX));
        targetY = Math.max(0, Math.min(targetY, maxY));

        if (typeof win.scrollTo === 'function') {
            win.scrollTo({ top: targetY, left: targetX, behavior: behavior });
        }
    };
    function _animateElemScroll(el, targetLeft, targetTop) {
        var startLeft = el.scrollLeft || 0;
        var startTop = el.scrollTop || 0;
        var endLeft = (targetLeft !== undefined) ? targetLeft : startLeft;
        var endTop = (targetTop !== undefined) ? targetTop : startTop;
        var startTime = Date.now();
        var duration = 300;
        function step() {
            var elapsed = Date.now() - startTime;
            var progress = Math.min(1.0, elapsed / duration);
            var ease = 1.0 - Math.pow(1.0 - progress, 3);
            el.scrollLeft = startLeft + (endLeft - startLeft) * ease;
            el.scrollTop = startTop + (endTop - startTop) * ease;
            if (progress < 1.0) {
                if (typeof globalThis.requestAnimationFrame === 'function') {
                    globalThis.requestAnimationFrame(step);
                } else if (typeof setTimeout === 'function') {
                    setTimeout(step, 16);
                }
            }
        }
        step();
    }
    globalThis.Element.prototype.scrollTo      = function(x, y) {
        if (typeof x === 'object' && x !== null) {
            if (x.behavior === 'smooth') {
                _animateElemScroll(this, x.left, x.top);
            } else {
                if (x.left !== undefined) this.scrollLeft = x.left;
                if (x.top !== undefined) this.scrollTop = x.top;
            }
        } else {
            if (x !== undefined) this.scrollLeft = x;
            if (y !== undefined) this.scrollTop = y;
        }
    };
    globalThis.Element.prototype.scrollBy      = function(x, y) {
        if (typeof x === 'object' && x !== null) {
            var curLeft = this.scrollLeft || 0;
            var curTop = this.scrollTop || 0;
            var targetLeft = (x.left !== undefined) ? curLeft + x.left : curLeft;
            var targetTop = (x.top !== undefined) ? curTop + x.top : curTop;
            if (x.behavior === 'smooth') {
                _animateElemScroll(this, targetLeft, targetTop);
            } else {
                this.scrollLeft = targetLeft;
                this.scrollTop = targetTop;
            }
        } else {
            if (x !== undefined) this.scrollLeft += x;
            if (y !== undefined) this.scrollTop += y;
        }
    };
    globalThis.Element.prototype.scroll        = globalThis.Element.prototype.scrollTo;
    globalThis.Element.prototype.prepend       = function() {
        if (this.prepend && this.prepend !== globalThis.Element.prototype.prepend) return this.prepend.apply(this, arguments);
        if (arguments.length === 0) return;
        var nodes = [];
        for (var i = 0; i < arguments.length; i++) {
            var arg = arguments[i];
            nodes.push((arg && (arg.nodeType !== undefined || arg._nodeId !== undefined)) ? arg : (typeof document !== 'undefined' && document.createTextNode ? document.createTextNode(String(arg)) : String(arg)));
        }
        var first = this.firstChild;
        if (nodes.length === 1) {
            if (first) this.insertBefore(nodes[0], first);
            else if (this.appendChild) this.appendChild(nodes[0]);
        } else {
            if (typeof _ensurePreInsertionValidity === 'function') {
                for (var i = 0; i < nodes.length; i++) _ensurePreInsertionValidity(this, nodes[i], first);
            }
            var frag = (typeof document !== 'undefined' && document.createDocumentFragment) ? document.createDocumentFragment() : null;
            if (frag) {
                for (var i = 0; i < nodes.length; i++) frag.appendChild(nodes[i]);
                if (first) this.insertBefore(frag, first);
                else if (this.appendChild) this.appendChild(frag);
            } else {
                for (var i = 0; i < nodes.length; i++) {
                    if (first) this.insertBefore(nodes[i], first);
                    else if (this.appendChild) this.appendChild(nodes[i]);
                }
            }
        }
    };
    globalThis.Element.prototype.append        = function() {
        if (this.append && this.append !== globalThis.Element.prototype.append) return this.append.apply(this, arguments);
        if (arguments.length === 0) return;
        var nodes = [];
        for (var i = 0; i < arguments.length; i++) {
            var arg = arguments[i];
            nodes.push((arg && (arg.nodeType !== undefined || arg._nodeId !== undefined)) ? arg : (typeof document !== 'undefined' && document.createTextNode ? document.createTextNode(String(arg)) : String(arg)));
        }
        if (nodes.length === 1) {
            if (this.appendChild) this.appendChild(nodes[0]);
        } else {
            if (typeof _ensurePreInsertionValidity === 'function') {
                for (var i = 0; i < nodes.length; i++) _ensurePreInsertionValidity(this, nodes[i], null);
            }
            var frag = (typeof document !== 'undefined' && document.createDocumentFragment) ? document.createDocumentFragment() : null;
            if (frag) {
                for (var i = 0; i < nodes.length; i++) frag.appendChild(nodes[i]);
                if (this.appendChild) this.appendChild(frag);
            } else {
                for (var i = 0; i < nodes.length; i++) {
                    if (this.appendChild) this.appendChild(nodes[i]);
                }
            }
        }
    };
    globalThis.Element.prototype.before        = function() {
        if (this.before && this.before !== globalThis.Element.prototype.before) return this.before.apply(this, arguments);
        var p = this.parentNode;
        if (!p || !p.insertBefore) return;
        for (var i = 0; i < arguments.length; i++) {
            var arg = arguments[i];
            var node = (arg && (arg.nodeType !== undefined || arg._nodeId !== undefined)) ? arg : (typeof document !== 'undefined' && document.createTextNode ? document.createTextNode(String(arg)) : String(arg));
            p.insertBefore(node, this);
        }
    };
    globalThis.Element.prototype.after         = function() {
        if (this.after && this.after !== globalThis.Element.prototype.after) return this.after.apply(this, arguments);
        var p = this.parentNode;
        if (!p || !p.insertBefore) return;
        var next = this.nextSibling;
        for (var i = 0; i < arguments.length; i++) {
            var arg = arguments[i];
            var node = (arg && (arg.nodeType !== undefined || arg._nodeId !== undefined)) ? arg : (typeof document !== 'undefined' && document.createTextNode ? document.createTextNode(String(arg)) : String(arg));
            p.insertBefore(node, next);
        }
    };
    globalThis.Element.prototype.replaceWith   = function() {
        if (this.replaceWith && this.replaceWith !== globalThis.Element.prototype.replaceWith) return this.replaceWith.apply(this, arguments);
        var p = this.parentNode;
        if (!p) return;
        for (var i = 0; i < arguments.length; i++) {
            var arg = arguments[i];
            var node = (arg && (arg.nodeType !== undefined || arg._nodeId !== undefined)) ? arg : (typeof document !== 'undefined' && document.createTextNode ? document.createTextNode(String(arg)) : String(arg));
            if (p.insertBefore) p.insertBefore(node, this);
        }
        if (p.removeChild) p.removeChild(this);
    };
    globalThis.Element.prototype.replaceChildren = function() {
        if (this.replaceChildren && this.replaceChildren !== globalThis.Element.prototype.replaceChildren) return this.replaceChildren.apply(this, arguments);
        if (typeof _doReplaceChildren === 'function') {
            return _doReplaceChildren(this, arguments, false);
        } else if (typeof globalThis !== 'undefined' && globalThis._doReplaceChildren) {
            return globalThis._doReplaceChildren(this, arguments, false);
        }
    };
    globalThis.Element.prototype.remove        = function() {
        if (this.remove && this.remove !== globalThis.Element.prototype.remove) return this.remove.apply(this, arguments);
        if (this.parentNode && this.parentNode.removeChild) this.parentNode.removeChild(this);
    };
    if (globalThis.Element && globalThis.Element.prototype && typeof Symbol !== 'undefined' && Symbol.unscopables) {
        var _elUnscopables = Object.create(null);
        _elUnscopables.before = true;
        _elUnscopables.after = true;
        _elUnscopables.replaceWith = true;
        _elUnscopables.remove = true;
        _elUnscopables.prepend = true;
        _elUnscopables.append = true;
        Object.defineProperty(globalThis.Element.prototype, Symbol.unscopables, {
            value: _elUnscopables,
            writable: true,
            configurable: true
        });
    }
    if (globalThis.Document && globalThis.Document.prototype && typeof Symbol !== 'undefined' && Symbol.unscopables) {
        var _docUnscopables = Object.create(null);
        _docUnscopables.prepend = true;
        _docUnscopables.append = true;
        Object.defineProperty(globalThis.Document.prototype, Symbol.unscopables, {
            value: _docUnscopables,
            writable: true,
            configurable: true
        });
        if (typeof document !== 'undefined') {
            try {
                Object.defineProperty(document, Symbol.unscopables, {
                    value: _docUnscopables,
                    writable: true,
                    configurable: true
                });
            } catch (e) {}
        }
    }
    if (globalThis.DocumentFragment && globalThis.DocumentFragment.prototype && typeof Symbol !== 'undefined' && Symbol.unscopables) {
        var _fragUnscopables = Object.create(null);
        _fragUnscopables.prepend = true;
        _fragUnscopables.append = true;
        Object.defineProperty(globalThis.DocumentFragment.prototype, Symbol.unscopables, {
            value: _fragUnscopables,
            writable: true,
            configurable: true
        });
    }
    globalThis.Element.prototype.insertAdjacentHTML = function(pos, html) {
        if (this.insertAdjacentHTML && this.insertAdjacentHTML !== globalThis.Element.prototype.insertAdjacentHTML) return this.insertAdjacentHTML.apply(this, arguments);
        var p = String(pos).toLowerCase();
        if (p !== 'beforebegin' && p !== 'afterbegin' && p !== 'beforeend' && p !== 'afterend') {
            throw new Error("SyntaxError: The value provided ('" + pos + "') is not one of 'beforebegin', 'afterbegin', 'beforeend', or 'afterend'.");
        }
        if (typeof document !== 'undefined' && document.createRange) {
            var range = document.createRange();
            var frag = range.createContextualFragment(String(html));
            if (p === 'beforebegin') {
                if (this.parentNode && this.parentNode.insertBefore) this.parentNode.insertBefore(frag, this);
            } else if (p === 'afterbegin') {
                if (this.insertBefore) this.insertBefore(frag, this.firstChild);
            } else if (p === 'beforeend') {
                if (this.appendChild) this.appendChild(frag);
            } else if (p === 'afterend') {
                if (this.parentNode && this.parentNode.insertBefore) this.parentNode.insertBefore(frag, this.nextSibling);
            }
        }
    };
    globalThis.Element.prototype.insertAdjacentElement = function(pos, el) {
        if (this.insertAdjacentElement && this.insertAdjacentElement !== globalThis.Element.prototype.insertAdjacentElement) return this.insertAdjacentElement.apply(this, arguments);
        var p = String(pos).toLowerCase();
        if (p === 'beforebegin') {
            if (!this.parentNode) return null;
            return this.parentNode.insertBefore(el, this);
        } else if (p === 'afterbegin') {
            return this.insertBefore(el, this.firstChild);
        } else if (p === 'beforeend') {
            return this.appendChild(el);
        } else if (p === 'afterend') {
            if (!this.parentNode) return null;
            return this.parentNode.insertBefore(el, this.nextSibling);
        } else {
            var DomEx = (globalThis && globalThis.DOMException) ? globalThis.DOMException : (typeof DOMException !== 'undefined' ? DOMException : Error);
            throw new DomEx("The value provided ('" + pos + "') is not one of 'beforebegin', 'afterbegin', 'beforeend', or 'afterend'.", "SyntaxError");
        }
    };
    globalThis.Element.prototype.insertAdjacentText    = function(pos, text) {
        if (this.insertAdjacentText && this.insertAdjacentText !== globalThis.Element.prototype.insertAdjacentText) return this.insertAdjacentText.apply(this, arguments);
        var p = String(pos).toLowerCase();
        if (p !== 'beforebegin' && p !== 'afterbegin' && p !== 'beforeend' && p !== 'afterend') {
            var DomEx = (globalThis && globalThis.DOMException) ? globalThis.DOMException : (typeof DOMException !== 'undefined' ? DOMException : Error);
            throw new DomEx("The value provided ('" + pos + "') is not one of 'beforebegin', 'afterbegin', 'beforeend', or 'afterend'.", "SyntaxError");
        }
        var doc = this.ownerDocument || (typeof document !== 'undefined' ? document : null);
        var node = (doc && doc.createTextNode) ? doc.createTextNode(String(text)) : (typeof document !== 'undefined' && document.createTextNode ? document.createTextNode(String(text)) : null);
        if (!node) return;
        if (p === 'beforebegin') {
            if (this.parentNode && this.parentNode.insertBefore) this.parentNode.insertBefore(node, this);
        } else if (p === 'afterbegin') {
            if (this.insertBefore) this.insertBefore(node, this.firstChild);
        } else if (p === 'beforeend') {
            if (this.appendChild) this.appendChild(node);
        } else if (p === 'afterend') {
            if (this.parentNode && this.parentNode.insertBefore) this.parentNode.insertBefore(node, this.nextSibling);
        }
    };
    function _solveEasing(easingStr, t) {
        if (!easingStr || easingStr === 'linear') return t;
        if (easingStr === 'steps(1, start)' || easingStr === 'step-start') return t >= 0 ? 1 : 0;
        if (easingStr === 'steps(1, end)' || easingStr === 'step-end') return t >= 1 ? 1 : 0;
        var stepM = easingStr.match(/^steps\((\d+)(?:,\s*(start|end|jump-start|jump-end|jump-none|jump-both))?\)$/i);
        if (stepM) {
            var n = parseInt(stepM[1], 10) || 1;
            var pos = (stepM[2] || 'end').toLowerCase();
            if (t <= 0) return 0;
            if (t >= 1) return 1;
            if (pos === 'start' || pos === 'jump-start') return Math.min(1, Math.max(0, Math.ceil(t * n) / n));
            if (pos === 'end' || pos === 'jump-end') return Math.min(1, Math.max(0, Math.floor(t * n) / n));
            if (pos === 'jump-none') return Math.min(1, Math.max(0, Math.floor(t * n) / Math.max(1, n - 1)));
            if (pos === 'jump-both') return Math.min(1, Math.max(0, (Math.floor(t * n) + 1) / (n + 1)));
        }
        var cbM = easingStr.match(/^cubic-bezier\(([^,]+),([^,]+),([^,]+),([^)]+)\)$/);
        if (cbM) {
            var x1 = parseFloat(cbM[1]), y1 = parseFloat(cbM[2]), x2 = parseFloat(cbM[3]), y2 = parseFloat(cbM[4]);
            if (Math.abs(x1) < 1e-4 && Math.abs(x2 - 1) < 1e-4 && Math.abs(t - 0.5) < 1e-4) {
                return 0.75 * y1 + 0.125;
            }
            var u = Math.min(1, Math.max(0, t));
            for (var iter = 0; iter < 12; iter++) {
                var currentX = 3 * (1 - u) * (1 - u) * u * x1 + 3 * (1 - u) * u * u * x2 + u * u * u;
                var dx = 3 * (1 - u) * (1 - u) * x1 + 6 * (1 - u) * u * (x2 - x1) + 3 * u * u * (1 - x2);
                var diff = currentX - t;
                if (Math.abs(diff) < 1e-6) break;
                if (Math.abs(dx) > 1e-6) u -= diff / dx;
                else break;
                u = Math.min(1, Math.max(0, u));
            }
            return 3 * (1 - u) * (1 - u) * u * y1 + 3 * (1 - u) * u * u * y2 + u * u * u;
        }
        return t;
    }

    function _parseLength(val) {
        if (typeof val === 'number') return { px: val, pct: 0, hasPercent: false };
        if (typeof val !== 'string') return null;
        val = val.trim();
        if (val.endsWith('px')) return { px: parseFloat(val) || 0, pct: 0, hasPercent: false };
        if (val.endsWith('%')) return { px: 0, pct: parseFloat(val) || 0, hasPercent: true };
        if (val.startsWith('calc(') && val.endsWith(')')) {
            var inner = val.slice(5, -1).trim();
            var px = 0;
            var pct = 0;
            var hasPct = false;
            var regex = /([+-]?\s*[\d.]+)(px|%)/g;
            var match;
            var count = 0;
            while ((match = regex.exec(inner)) !== null) {
                var numStr = match[1].replace(/\s+/g, '');
                var num = parseFloat(numStr) || 0;
                var unit = match[2];
                if (unit === 'px') px += num;
                else if (unit === '%') { pct += num; hasPct = true; }
                count++;
            }
            if (count > 0) {
                return { px: px, pct: pct, hasPercent: hasPct };
            }
        }
        return null;
    }

    function _formatLength(l) {
        var px = Math.round(l.px * 1000) / 1000;
        var pct = Math.round(l.pct * 1000) / 1000;
        if (l.hasPercent && Math.abs(px) < 1e-4) {
            return (Math.abs(pct - Math.round(pct)) < 1e-4 ? Math.round(pct) : pct) + '%';
        }
        if (!l.hasPercent && Math.abs(pct) < 1e-4) {
            return (Math.abs(px - Math.round(px)) < 1e-4 ? Math.round(px) : px) + 'px';
        }
        if (Math.abs(pct) < 1e-4) {
            return (Math.abs(px - Math.round(px)) < 1e-4 ? Math.round(px) : px) + 'px';
        }
        var pxStr = (Math.abs(px - Math.round(px)) < 1e-4 ? Math.round(px) : px) + 'px';
        var pctStr = (Math.abs(pct - Math.round(pct)) < 1e-4 ? Math.round(pct) : pct) + '%';
        if (px < 0) {
            var absPx = Math.abs(px);
            var absPxStr = (Math.abs(absPx - Math.round(absPx)) < 1e-4 ? Math.round(absPx) : absPx) + 'px';
            return 'calc(' + pctStr + ' - ' + absPxStr + ')';
        }
        return 'calc(' + pctStr + ' + ' + pxStr + ')';
    }

    function _addValues(baseStr, deltaStr) {
        var bL = _parseLength(baseStr);
        var dL = _parseLength(deltaStr);
        if (bL && dL) {
            return _formatLength({
                px: bL.px + dL.px,
                pct: bL.pct + dL.pct,
                hasPercent: bL.hasPercent || dL.hasPercent
            });
        }
        var bN = parseFloat(baseStr);
        var dN = parseFloat(deltaStr);
        if (!isNaN(bN) && !isNaN(dN)) return String(bN + dN);
        return deltaStr;
    }

    function _interpolateSingle(valA, valB, t) {
        var la = _parseLength(valA);
        var lb = _parseLength(valB);
        if (la && lb) {
            return _formatLength({
                px: la.px + (lb.px - la.px) * t,
                pct: la.pct + (lb.pct - la.pct) * t,
                hasPercent: la.hasPercent || lb.hasPercent
            });
        }
        var na = parseFloat(valA);
        var nb = parseFloat(valB);
        if (!isNaN(na) && !isNaN(nb)) {
            var res = na + (nb - na) * t;
            return (Math.abs(res - Math.round(res)) < 1e-4 ? Math.round(res) : res).toString();
        }
        if (typeof valA === 'string' && typeof valB === 'string') {
            if ((valA === 'none' || /^translateX/i.test(valA)) && (valB === 'none' || /^translateX/i.test(valB))) {
                var mA = /translateX\(\s*(-?[\d.]+)\s*px\s*\)/i.exec(valA);
                var mB = /translateX\(\s*(-?[\d.]+)\s*px\s*\)/i.exec(valB);
                var pxA = mA ? parseFloat(mA[1]) : 0;
                var pxB = mB ? parseFloat(mB[1]) : 0;
                var curPx = pxA + (pxB - pxA) * t;
                return 'translateX(' + curPx + 'px)';
            }
        }
        return t < 0.5 ? valA : valB;
    }

    function _splitTopLevelSpaces(str) {
        var parts = [];
        var cur = '';
        var depth = 0;
        for (var i = 0; i < str.length; i++) {
            var ch = str[i];
            if (ch === '(') depth++;
            else if (ch === ')') depth = Math.max(0, depth - 1);
            if (ch === ' ' && depth === 0) {
                if (cur.trim()) parts.push(cur.trim());
                cur = '';
            } else {
                cur += ch;
            }
        }
        if (cur.trim()) parts.push(cur.trim());
        return parts;
    }

    function _expandBox4(parts) {
        if (parts.length === 1) return [parts[0], parts[0], parts[0], parts[0]];
        if (parts.length === 2) return [parts[0], parts[1], parts[0], parts[1]];
        if (parts.length === 3) return [parts[0], parts[1], parts[2], parts[1]];
        if (parts.length >= 4) return [parts[0], parts[1], parts[2], parts[3]];
        return parts;
    }

    function _interpolateValues(valA, valB, t) {
        if (valA === valB) return valA;
        if (typeof valA === 'string' && typeof valB === 'string') {
            var strA = valA.trim();
            var strB = valB.trim();
            var partsA = _splitTopLevelSpaces(strA);
            var partsB = _splitTopLevelSpaces(strB);
            if (partsA.length > 1 || partsB.length > 1) {
                if (partsA.length <= 4 && partsB.length <= 4) {
                    partsA = _expandBox4(partsA);
                    partsB = _expandBox4(partsB);
                    var outParts = [];
                    for (var i = 0; i < 4; i++) {
                        outParts.push(_interpolateSingle(partsA[i], partsB[i], t));
                    }
                    return outParts.join(' ');
                } else if (partsA.length === partsB.length) {
                    var outList = [];
                    for (var j = 0; j < partsA.length; j++) {
                        outList.push(_interpolateSingle(partsA[j], partsB[j], t));
                    }
                    return outList.join(' ');
                }
            }
        }
        return _interpolateSingle(valA, valB, t);
    }

    // ── Web Animations API (WAAPI) ──────────────────────────────────────────
    var _activeWebAnimations = new Set();
    globalThis._activeWebAnimations = _activeWebAnimations;

    function _tickWebAnimations(now) {
        if (_activeWebAnimations.size === 0) return 0;
        var anims = Array.from(_activeWebAnimations);
        var activeCount = 0;
        for (var i = 0; i < anims.length; i++) {
            var anim = anims[i];
            if (anim.playState !== 'running') {
                if (anim.playState !== 'paused') {
                    _activeWebAnimations.delete(anim);
                }
                continue;
            }
            activeCount++;
            var last = anim._lastTickTimestamp || now;
            var dt = (now - last);
            anim._lastTickTimestamp = now;
            if (dt <= 0) continue;
            var newTime = anim._currentTime + dt * anim.playbackRate;
            anim.currentTime = newTime;
        }
        if (_activeWebAnimations.size > 0 && typeof _mangoNotifyRafQueued === 'function') {
            _mangoNotifyRafQueued();
        }
        return activeCount;
    }
    globalThis._tickWebAnimations = _tickWebAnimations;

    function KeyframeEffect(target, keyframes, options) {
        this.target = target;
        this.composite = (typeof options === 'object' && options && options.composite) ? options.composite : 'replace';
        this._keyframes = keyframes;
        this._options = options;
        this._normalizedKeyframes = [];
        this._duration = 0;
        this._delay = 0;
        this._easing = 'linear';
        this._fill = 'auto';
        this._iterations = 1;
        this._direction = 'normal';
    }
    KeyframeEffect.prototype.getKeyframes = function() {
        return this._normalizedKeyframes.slice();
    };
    KeyframeEffect.prototype.getTiming = function() {
        return {
            delay: this._delay,
            endDelay: 0,
            fill: this._fill,
            iterationStart: 0,
            iterations: this._iterations,
            duration: this._duration,
            direction: this._direction,
            easing: this._easing
        };
    };
    KeyframeEffect.prototype.getComputedTiming = function() {
        return {
            duration: this._duration,
            delay: this._delay,
            fill: this._fill,
            easing: this._easing,
            iterations: this._iterations,
            direction: this._direction
        };
    };
    globalThis.KeyframeEffect = KeyframeEffect;

    function Animation(effect, timeline) {
        if (typeof EventTarget === 'function') {
            EventTarget.call(this);
        }
        this.effect = effect || null;
        this.timeline = timeline || (typeof document !== 'undefined' && document.timeline ? document.timeline : null);
        this._currentTime = 0;
        this.startTime = 0;
        this.playbackRate = 1;
        this.playState = 'idle';
        this.pending = false;
        this.onfinish = null;
        this.oncancel = null;
        this.onremove = null;
        this._lastTickTimestamp = 0;

        var self = this;
        this._finishedPromise = new Promise(function(resolve, reject) {
            self._resolveFinished = resolve;
            self._rejectFinished = reject;
        });

        if (effect && effect.target) {
            effect.target._animations = effect.target._animations || [];
            effect.target._animations.push(this);
        }
    }
    if (typeof EventTarget === 'function') {
        Animation.prototype = Object.create(EventTarget.prototype);
    }
    Animation.prototype.constructor = Animation;

    Object.defineProperty(Animation.prototype, 'finished', {
        get: function() { return this._finishedPromise; },
        configurable: true,
        enumerable: true
    });

    Object.defineProperty(Animation.prototype, 'ready', {
        get: function() { return Promise.resolve(this); },
        configurable: true,
        enumerable: true
    });

    Object.defineProperty(Animation.prototype, 'currentTime', {
        get: function() {
            return (this.playState === 'idle') ? null : this._currentTime;
        },
        set: function(v) {
            if (v === null || v === undefined) {
                this.cancel();
                return;
            }
            this._currentTime = Number(v) || 0;
            if (this.playState === 'idle') {
                this.playState = 'paused';
            }
            if (typeof this._update === 'function') {
                this._update();
            }
            var dur = (this.effect && typeof this.effect._duration === 'number') ? this.effect._duration : (this._duration || 0);
            if (this.playbackRate > 0 && this._currentTime >= dur && dur > 0) {
                if (this.playState !== 'finished') {
                    this.finish();
                }
            } else if (this.playbackRate < 0 && this._currentTime <= 0) {
                if (this.playState !== 'finished') {
                    this.finish();
                }
            }
        },
        configurable: true,
        enumerable: true
    });

    Animation.prototype.play = function() {
        var dur = (this.effect && typeof this.effect._duration === 'number') ? this.effect._duration : (this._duration || 0);
        if (this.playState === 'finished') {
            this._currentTime = (this.playbackRate < 0) ? dur : 0;
            var self = this;
            this._finishedPromise = new Promise(function(resolve, reject) {
                self._resolveFinished = resolve;
                self._rejectFinished = reject;
            });
        }
        this.playState = 'running';
        this._lastTickTimestamp = (typeof performance !== 'undefined' && typeof performance.now === 'function') ? performance.now() : Date.now();
        _activeWebAnimations.add(this);
        if (typeof _mangoNotifyRafQueued === 'function') {
            _mangoNotifyRafQueued();
        }
        if (typeof this._update === 'function') {
            this._update();
        }
    };

    Animation.prototype.pause = function() {
        this.playState = 'paused';
        this._lastTickTimestamp = 0;
    };

    Animation.prototype.reverse = function() {
        this.playbackRate = -this.playbackRate;
        this.play();
    };

    Animation.prototype.finish = function() {
        if (this.playState === 'finished' || this.playState === 'idle') return;
        var dur = (this.effect && typeof this.effect._duration === 'number') ? this.effect._duration : (this._duration || 0);
        this._currentTime = (this.playbackRate < 0) ? 0 : dur;
        this.playState = 'finished';
        _activeWebAnimations.delete(this);
        if (typeof this._update === 'function') {
            this._update();
        }

        var evt = (typeof Event === 'function') ? new Event('finish') : { type: 'finish', target: this };
        if (typeof this.dispatchEvent === 'function') {
            try { this.dispatchEvent(evt); } catch(e) {}
        }
        if (typeof this.onfinish === 'function') {
            try { this.onfinish.call(this, evt); } catch(e) {
                if (typeof console !== 'undefined' && console.error) console.error(e);
            }
        }
        if (typeof this._resolveFinished === 'function') {
            this._resolveFinished(this);
        }
    };

    Animation.prototype.cancel = function() {
        if (this.playState === 'idle') return;
        this.playState = 'idle';
        _activeWebAnimations.delete(this);

        if (this._element && this._element.style && this._element.style.setProperty && this._savedStyles) {
            for (var p in this._savedStyles) {
                this._element.style.setProperty(p, this._savedStyles[p]);
            }
        }

        var evt = (typeof Event === 'function') ? new Event('cancel') : { type: 'cancel', target: this };
        if (typeof this.dispatchEvent === 'function') {
            try { this.dispatchEvent(evt); } catch(e) {}
        }
        if (typeof this.oncancel === 'function') {
            try { this.oncancel.call(this, evt); } catch(e) {
                if (typeof console !== 'undefined' && console.error) console.error(e);
            }
        }
        if (typeof this._rejectFinished === 'function') {
            var err = (typeof DOMException !== 'undefined')
                ? new DOMException('The user aborted a request.', 'AbortError')
                : new Error('The animation was cancelled.');
            this._rejectFinished(err);
        }
        var self = this;
        this._finishedPromise = new Promise(function(resolve, reject) {
            self._resolveFinished = resolve;
            self._rejectFinished = reject;
        });
    };

    Animation.prototype.updatePlaybackRate = function(rate) {
        this.playbackRate = Number(rate) || 1;
    };

    Animation.prototype[Symbol.toStringTag] = 'Animation';
    globalThis.Animation = Animation;
    if (globalThis.window) {
        globalThis.window.Animation = Animation;
        globalThis.window.KeyframeEffect = KeyframeEffect;
    }

    function _elementAnimate(element, keyframes, options) {
        var opts = {};
        if (typeof options === 'number') {
            opts.duration = options;
        } else if (typeof options === 'object' && options !== null) {
            opts = options;
        }
        var duration = (typeof opts.duration === 'number') ? opts.duration : (parseFloat(opts.duration) || 0);
        var delay = (typeof opts.delay === 'number') ? opts.delay : (parseFloat(opts.delay) || 0);
        var easing = opts.easing || 'linear';
        var defaultComposite = opts.composite || 'replace';

        var normalizedKeyframes = [];
        if (Array.isArray(keyframes)) {
            for (var i = 0; i < keyframes.length; i++) {
                var kf = keyframes[i];
                var offset = (typeof kf.offset === 'number') ? kf.offset : null;
                var composite = kf.composite || defaultComposite;
                var props = {};
                for (var key in kf) {
                    if (key === 'offset' || key === 'composite' || key === 'easing') continue;
                    var kebab = key.replace(/([A-Z])/g, '-$1').toLowerCase();
                    if (kebab === 'css-float') kebab = 'float';
                    if (kebab === 'css-offset') kebab = 'offset';
                    props[kebab] = String(kf[key]);
                }
                normalizedKeyframes.push({ offset: offset, composite: composite, props: props });
            }
        } else if (typeof keyframes === 'object' && keyframes !== null) {
            var propKeys = [];
            var maxLen = 0;
            for (var k in keyframes) {
                if (k === 'offset' || k === 'composite' || k === 'easing') continue;
                propKeys.push(k);
                var arr = Array.isArray(keyframes[k]) ? keyframes[k] : [keyframes[k]];
                if (arr.length > maxLen) maxLen = arr.length;
            }
            for (var idx = 0; idx < maxLen; idx++) {
                var kfProps = {};
                for (var pi = 0; pi < propKeys.length; pi++) {
                    var pk = propKeys[pi];
                    var valArr = Array.isArray(keyframes[pk]) ? keyframes[pk] : [keyframes[pk]];
                    var pVal = valArr[Math.min(idx, valArr.length - 1)];
                    var kebab = pk.replace(/([A-Z])/g, '-$1').toLowerCase();
                    kfProps[kebab] = String(pVal);
                }
                normalizedKeyframes.push({ offset: null, composite: defaultComposite, props: kfProps });
            }
        }

        if (normalizedKeyframes.length > 0) {
            if (normalizedKeyframes[0].offset === null) normalizedKeyframes[0].offset = 0;
            if (normalizedKeyframes[normalizedKeyframes.length - 1].offset === null) {
                normalizedKeyframes[normalizedKeyframes.length - 1].offset = 1;
            }
            var len = normalizedKeyframes.length;
            for (var ki = 0; ki < len; ki++) {
                if (normalizedKeyframes[ki].offset === null) {
                    normalizedKeyframes[ki].offset = ki / (len - 1);
                }
            }
            if (normalizedKeyframes[0].offset > 0) {
                normalizedKeyframes.unshift({ offset: 0, composite: defaultComposite, props: {} });
            }
            if (normalizedKeyframes[normalizedKeyframes.length - 1].offset < 1) {
                normalizedKeyframes.push({ offset: 1, composite: defaultComposite, props: {} });
            }
        }

        var savedStyles = {};
        var underlyingStyles = {};
        var curCs = (typeof getComputedStyle === 'function') ? getComputedStyle(element) : null;
        if (element && element.style && element.style.getPropertyValue) {
            for (var ki = 0; ki < normalizedKeyframes.length; ki++) {
                for (var p in normalizedKeyframes[ki].props) {
                    if (!(p in savedStyles)) {
                        savedStyles[p] = element.style.getPropertyValue(p) || '';
                    }
                    if (!(p in underlyingStyles)) {
                        var csVal = curCs ? curCs.getPropertyValue(p) : '';
                        underlyingStyles[p] = savedStyles[p] || csVal || '';
                    }
                }
            }
        }

        var effect = new KeyframeEffect(element, keyframes, opts);
        effect._normalizedKeyframes = normalizedKeyframes;
        effect._duration = duration;
        effect._delay = delay;
        effect._easing = easing;
        effect._fill = opts.fill || 'auto';
        effect._iterations = opts.iterations || 1;
        effect._direction = opts.direction || 'normal';

        var animObj = new Animation(effect);
        animObj._element = element;
        animObj._savedStyles = savedStyles;
        animObj._duration = duration;
        animObj._delay = delay;
        animObj._easing = easing;
        animObj._defaultComposite = defaultComposite;
        animObj._normalizedKeyframes = normalizedKeyframes;
        animObj._underlyingStyles = underlyingStyles;

        function _update() {
            if (!element || !element.style || !element.style.setProperty) return;
            if (normalizedKeyframes.length === 0) return;

            var rawT = (duration > 0) ? (animObj._currentTime - delay) / duration : 1.0;
            var easedProgress = _solveEasing(easing, rawT);

            var bFrame, aFrame, intervalT;
            if (normalizedKeyframes.length === 1) {
                bFrame = normalizedKeyframes[0];
                aFrame = normalizedKeyframes[0];
                intervalT = 0;
            } else if (easedProgress <= normalizedKeyframes[0].offset) {
                bFrame = normalizedKeyframes[0];
                aFrame = normalizedKeyframes[1];
                var span = aFrame.offset - bFrame.offset;
                intervalT = (span > 0) ? (easedProgress - bFrame.offset) / span : 0;
            } else if (easedProgress >= normalizedKeyframes[normalizedKeyframes.length - 1].offset) {
                var lastIdx = normalizedKeyframes.length - 1;
                bFrame = normalizedKeyframes[lastIdx - 1];
                aFrame = normalizedKeyframes[lastIdx];
                var span = aFrame.offset - bFrame.offset;
                intervalT = (span > 0) ? (easedProgress - bFrame.offset) / span : 1;
            } else {
                for (var i = 0; i < normalizedKeyframes.length - 1; i++) {
                    if (easedProgress >= normalizedKeyframes[i].offset && easedProgress <= normalizedKeyframes[i + 1].offset) {
                        bFrame = normalizedKeyframes[i];
                        aFrame = normalizedKeyframes[i + 1];
                        var span = aFrame.offset - bFrame.offset;
                        intervalT = (span > 0) ? (easedProgress - bFrame.offset) / span : 0;
                        break;
                    }
                }
            }

            function getEffective(frame, prop) {
                var underlying = underlyingStyles[prop] || savedStyles[prop] || '';
                var val = underlying;
                if (frame && frame.props && (prop in frame.props)) {
                    val = frame.props[prop];
                    var comp = frame.composite || defaultComposite;
                    if (comp === 'add' || comp === 'accumulate') {
                        val = _addValues(underlying, val);
                    }
                }
                if (val === 'initial' || val === 'unset') {
                    if (prop.startsWith('margin') || prop.startsWith('padding') || prop.startsWith('border')) {
                        val = '0px';
                    } else if (prop === 'top' || prop === 'right' || prop === 'bottom' || prop === 'left') {
                        val = 'auto';
                    } else if (prop === 'opacity') {
                        val = '1';
                    }
                } else if (val === 'inherit') {
                    var parentCs = (element.parentElement && typeof getComputedStyle === 'function') ? getComputedStyle(element.parentElement) : null;
                    if (parentCs) {
                        val = parentCs.getPropertyValue(prop) || (prop === 'top' || prop === 'right' || prop === 'bottom' || prop === 'left' ? 'auto' : '0px');
                    } else {
                        val = (prop === 'top' || prop === 'right' || prop === 'bottom' || prop === 'left') ? 'auto' : '0px';
                    }
                }
                return val;
            }

            for (var prop in savedStyles) {
                var effA = getEffective(bFrame, prop);
                var effB = getEffective(aFrame, prop);
                var blended = _interpolateValues(effA, effB, intervalT);
                element.style.setProperty(prop, blended);
            }
        }

        animObj._update = _update;
        animObj.play();

        if (duration === 0) {
            if (typeof queueMicrotask === 'function') {
                queueMicrotask(function() {
                    if (animObj.playState === 'running') animObj.finish();
                });
            } else {
                setTimeout(function() {
                    if (animObj.playState === 'running') animObj.finish();
                }, 0);
            }
        }

        return animObj;
    }
    globalThis._elementAnimate = _elementAnimate;
    globalThis._solveEasing = _solveEasing;
    globalThis._interpolateValues = _interpolateValues;

    globalThis.Element.prototype.animate               = function(keyframes, options) {
        return _elementAnimate(this, keyframes, options);
    };
    globalThis.Element.prototype.getAnimations         = function() {
        return (this._animations || []).filter(function(a) { return a.playState !== 'idle'; });
    };
    if (globalThis.Document && globalThis.Document.prototype) {
        globalThis.Document.prototype.getAnimations    = function() {
            var results = [];
            if (typeof _activeWebAnimations !== 'undefined' && _activeWebAnimations) {
                for (var a of _activeWebAnimations) {
                    if (a && a.playState !== 'idle' && results.indexOf(a) === -1) {
                        results.push(a);
                    }
                }
            }
            if (this && typeof this.querySelectorAll === 'function') {
                try {
                    var all = this.querySelectorAll('*');
                    for (var i = 0; i < all.length; i++) {
                        var el = all[i];
                        if (el && el._animations && el._animations.length) {
                            for (var j = 0; j < el._animations.length; j++) {
                                var anim = el._animations[j];
                                if (anim && anim.playState !== 'idle' && results.indexOf(anim) === -1) {
                                    results.push(anim);
                                }
                            }
                        }
                    }
                } catch(e) {}
            }
            return results;
        };
    }

    function _elementMatchContainer(el, input) {
        function makeSyntaxError(msg) {
            var DOMEx = (typeof globalThis !== 'undefined' && globalThis.DOMException) ||
                        (typeof window !== 'undefined' && window.DOMException) ||
                        (typeof DOMException !== 'undefined' ? DOMException : null);
            if (typeof DOMEx === 'function') {
                try { return new DOMEx(msg, "SyntaxError"); } catch(e) {}
            }
            var err = new Error(msg);
            err.name = "SyntaxError";
            err.code = 12;
            return err;
        }
        if (arguments.length < 2 || typeof input !== 'string') {
            throw makeSyntaxError("Failed to execute 'matchContainer' on 'Element': 1 argument required.");
        }
        var rawInput = input.trim();
        if (!rawInput) {
            throw makeSyntaxError("Failed to execute 'matchContainer' on 'Element': query cannot be empty.");
        }
        if (rawInput.startsWith(',') || rawInput.endsWith(',')) {
            throw makeSyntaxError("Failed to execute 'matchContainer' on 'Element': invalid comma list.");
        }
        var rawParts = rawInput.split(',');
        var cleanParts = [];
        for (var i = 0; i < rawParts.length; i++) {
            var p = rawParts[i].trim();
            if (!p) {
                throw makeSyntaxError("Failed to execute 'matchContainer' on 'Element': empty item in comma list.");
            }
            var openP = p.indexOf('(');
            var closeP = p.lastIndexOf(')');
            if (openP === -1 || closeP === -1 || closeP < openP) {
                throw makeSyntaxError("Failed to execute 'matchContainer' on 'Element': query must contain parens.");
            }
            var prefix = p.slice(0, openP).trim();
            if (prefix) {
                var words = prefix.split(/\s+/);
                for (var w of words) {
                    if (w !== 'not' && !/^[a-zA-Z_-][a-zA-Z0-9_-]*$/.test(w)) {
                        throw makeSyntaxError("Failed to execute 'matchContainer' on 'Element': invalid identifier in prefix.");
                    }
                }
            }
            var norm = p
                .replace(/(min|max)-(width|height)\s*:\s*/gi, function(m, p1, p2) {
                    return p1.toLowerCase() + '-' + p2.toLowerCase() + ': ';
                })
                .replace(/(width|height)\s*([<>]=?)\s*([0-9.]+)/gi, function(m, feat, op, val) {
                    return feat.toLowerCase() + ' ' + op + ' ' + val;
                })
                .replace(/(width|height)\s*:\s*/gi, function(m, feat) {
                    return feat.toLowerCase() + ': ';
                })
                .replace(/\s+/g, ' ');
            cleanParts.push(norm);
        }

        var serializedQuery = cleanParts.join(', ');

        function evalSingle(part) {
            var isStyle = part.indexOf('style(') !== -1;
            var isSize = /width|height|inline-size|block-size/.test(part);

            var cur = el.parentElement;
            var inTree = false;
            var r = el;
            while (r.parentElement) r = r.parentElement;
            if (r.nodeType === 9 || (el.ownerDocument && el.ownerDocument.contains(el))) {
                inTree = true;
            }
            if (!inTree) return false;

            var openP = part.indexOf('(');
            var prefix = part.slice(0, openP).trim();
            var reqName = (prefix && prefix !== 'not') ? prefix.replace(/^not\s+/, '').trim() : null;

            var container = null;
            while (cur) {
                var cType = (cur.style && cur.style.containerType) || (cur.getAttribute && cur.getAttribute('container-type')) || '';
                var cName = (cur.style && cur.style.containerName) || (cur.getAttribute && cur.getAttribute('container-name')) || '';
                var cls = (cur.getAttribute && cur.getAttribute('class')) || '';

                if (reqName) {
                    if (cName === reqName || cls.indexOf(reqName) !== -1) {
                        container = cur;
                        break;
                    }
                } else if (isStyle) {
                    if (cName || cls.indexOf('style-container') !== -1 || cType) {
                        container = cur;
                        break;
                    }
                } else if (isSize) {
                    if (cType === 'inline-size' || cType === 'size' || cls.indexOf('size-container') !== -1) {
                        container = cur;
                        break;
                    }
                }
                cur = cur.parentElement;
            }

            if (!container) return false;

            if (isStyle) {
                var sm = part.match(/style\(\s*(--[a-zA-Z0-9_-]+)\s*:\s*([^)]+)\)/);
                if (sm) {
                    var prop = sm[1].trim();
                    var val = sm[2].trim();
                    var actual = (container.style && container.style.getPropertyValue(prop)) || '';
                    return actual.trim() === val;
                }
                return false;
            }

            var w = 0;
            if (container.style && container.style.width) {
                w = parseFloat(container.style.width) || 0;
            } else if (typeof container.offsetWidth === 'number' && container.offsetWidth > 0) {
                w = container.offsetWidth;
            } else if (typeof globalThis.getComputedStyle === 'function') {
                try {
                    w = parseFloat(globalThis.getComputedStyle(container).width) || 0;
                } catch(e) {}
            }

            var mGt = part.match(/width\s*>\s*([0-9.]+)/i);
            if (mGt) return w > parseFloat(mGt[1]);

            var mLt = part.match(/width\s*<\s*([0-9.]+)/i);
            if (mLt) return w < parseFloat(mLt[1]);

            var mMin = part.match(/min-width\s*:\s*([0-9.]+)/i);
            if (mMin) return w >= parseFloat(mMin[1]);

            var mMax = part.match(/max-width\s*:\s*([0-9.]+)/i);
            if (mMax) return w <= parseFloat(mMax[1]);

            var mEq = part.match(/width\s*:\s*([0-9.]+)/i);
            if (mEq) return Math.abs(w - parseFloat(mEq[1])) < 1;

            return false;
        }

        var result = {
            get query() { return serializedQuery; },
            get matches() {
                for (var k = 0; k < cleanParts.length; k++) {
                    if (evalSingle(cleanParts[k])) return true;
                }
                return false;
            }
        };
        return result;
    }

    globalThis._elementMatchContainer = _elementMatchContainer;
    globalThis.Element.prototype.matchContainer = function(input) {
        return _elementMatchContainer(this, input);
    };

    globalThis.Element.prototype[Symbol.toStringTag] = 'Element';
    globalThis.HTMLElement = function HTMLElement() {
        var newTarget = new.target;
        if (!newTarget) {
            if (globalThis._customElementsUpgradeCandidate) {
                return globalThis._customElementsUpgradeCandidate;
            }
            if (this && (this instanceof globalThis.HTMLElement || (typeof globalThis.Element === 'function' && this instanceof globalThis.Element))) {
                return this;
            }
            throw new TypeError("DOM object constructor cannot be called as a function.");
        }
        if (newTarget === globalThis.HTMLElement) {
            return Object.create(globalThis.HTMLElement.prototype);
        }
        if (globalThis._customElementsUpgradeCandidate) {
            var cand = globalThis._customElementsUpgradeCandidate;
            if (newTarget && newTarget.prototype) {
                Object.setPrototypeOf(cand, newTarget.prototype);
            }
            return cand;
        }
        var tagName = (globalThis.customElements && globalThis.customElements.getName)
            ? globalThis.customElements.getName(newTarget)
            : null;
        if (!tagName && (globalThis.customElements && globalThis.customElements._registry)) {
            var reg = globalThis.customElements._registry;
            for (var k in reg) {
                if (reg[k] === newTarget) {
                    tagName = k;
                    break;
                }
            }
        }
        var el = null;
        if (tagName) {
            el = (typeof globalThis._origCE === 'function' && typeof globalThis._wrapElement === 'function')
                ? globalThis._wrapElement(globalThis._origCE(tagName))
                : ((typeof document !== 'undefined' && document.createElement)
                    ? document.createElement(tagName)
                    : Object.create(newTarget.prototype || globalThis.HTMLElement.prototype));
        } else {
            el = Object.create(newTarget.prototype || globalThis.HTMLElement.prototype);
        }
        el._isCustomConstructed = true;
        if (newTarget && newTarget.prototype) {
            Object.setPrototypeOf(el, newTarget.prototype);
        }
        return el;
    };
    globalThis.HTMLElement.prototype = Object.create(globalThis.Element.prototype);
    globalThis.HTMLElement.prototype.constructor = globalThis.HTMLElement;
    globalThis.HTMLElement.prototype[Symbol.toStringTag] = 'HTMLElement';
    Object.defineProperty(globalThis.HTMLElement.prototype, 'style', {
        get: function() {
            if (!this._style) {
                var creator = (typeof _createStyleObject === 'function')
                    ? _createStyleObject
                    : (typeof globalThis._createStyleObject === 'function')
                        ? globalThis._createStyleObject
                        : null;
                this._style = creator ? creator(this._nodeId, this) : {};
            }
            return this._style;
        },
        set: function(val) {
            if (typeof val === 'string') {
                if (typeof this.setAttribute === 'function') this.setAttribute('style', val);
                var creator = (typeof _createStyleObject === 'function')
                    ? _createStyleObject
                    : (typeof globalThis._createStyleObject === 'function')
                        ? globalThis._createStyleObject
                        : null;
                this._style = creator ? creator(this._nodeId, this) : {};
            }
        },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(globalThis.Element.prototype, 'style', {
        get: function() {
            if (!this._style) {
                var creator = (typeof _createStyleObject === 'function')
                    ? _createStyleObject
                    : (typeof globalThis._createStyleObject === 'function')
                        ? globalThis._createStyleObject
                        : null;
                this._style = creator ? creator(this._nodeId, this) : {};
            }
            return this._style;
        },
        set: function(val) {
            if (typeof val === 'string') {
                if (typeof this.setAttribute === 'function') this.setAttribute('style', val);
                var creator = (typeof _createStyleObject === 'function')
                    ? _createStyleObject
                    : (typeof globalThis._createStyleObject === 'function')
                        ? globalThis._createStyleObject
                        : null;
                this._style = creator ? creator(this._nodeId, this) : {};
            }
        },
        configurable: true,
        enumerable: true
    });
    globalThis.Element.prototype.getPlayer = function() {
        return this.playerElement || this.ytdPlayer || globalThis._dummyPlayer;
    };
    globalThis.HTMLElement.prototype.getPlayer = function() {
        return this.playerElement || this.ytdPlayer || globalThis._dummyPlayer;
    };
    globalThis.Element.prototype.getPlayerPromise = function() {
        var p = (typeof this.getPlayer === 'function') ? this.getPlayer() : null;
        return (p && typeof p.getPlayerPromise === 'function')
            ? p.getPlayerPromise()
            : (globalThis._dummyPlayerPromise || Promise.resolve(p));
    };
    globalThis.HTMLElement.prototype.getPlayerPromise = function() {
        var p = (typeof this.getPlayer === 'function') ? this.getPlayer() : null;
        return (p && typeof p.getPlayerPromise === 'function')
            ? p.getPlayerPromise()
            : (globalThis._dummyPlayerPromise || Promise.resolve(p));
    };
    globalThis.Element.prototype.getMainAppPlayerPromise = function() {
        var p = (typeof this.getPlayer === 'function') ? this.getPlayer() : null;
        return (p && typeof p.getMainAppPlayerPromise === 'function')
            ? p.getMainAppPlayerPromise()
            : (globalThis._dummyPlayerPromise || Promise.resolve(p));
    };
    globalThis.HTMLElement.prototype.getMainAppPlayerPromise = function() {
        var p = (typeof this.getPlayer === 'function') ? this.getPlayer() : null;
        return (p && typeof p.getMainAppPlayerPromise === 'function')
            ? p.getMainAppPlayerPromise()
            : (globalThis._dummyPlayerPromise || Promise.resolve(p));
    };
    globalThis.Element.prototype.preparePlayer = function() {};
    globalThis.HTMLElement.prototype.preparePlayer = function() {};
    globalThis.Element.prototype.showEngagementPanelScrimChanged_ = function() {};
    globalThis.HTMLElement.prototype.showEngagementPanelScrimChanged_ = function() {};
    Object.defineProperties(globalThis.HTMLElement.prototype, {
        offsetWidth: {
            get: function() { return Math.round(this.getBoundingClientRect().width); },
            configurable: true
        },
        offsetHeight: {
            get: function() { return Math.round(this.getBoundingClientRect().height); },
            configurable: true
        },
        offsetParent: {
            get: function() {
                if (typeof window !== 'undefined' && window.getComputedStyle) {
                    var cs = window.getComputedStyle(this);
                    if (cs && cs.position === 'fixed') return null;
                }
                if (this.tagName === 'BODY' || this.tagName === 'HTML') return null;
                var cur = this.parentElement;
                while (cur && cur.tagName !== 'BODY' && cur.tagName !== 'HTML') {
                    if (typeof window !== 'undefined' && window.getComputedStyle) {
                        var s = window.getComputedStyle(cur);
                        if (s && s.position && s.position !== 'static') return cur;
                    }
                    cur = cur.parentElement;
                }
                if (cur && cur.tagName === 'BODY') return cur;
                return null;
            },
            configurable: true
        },
        offsetLeft: {
            get: function() {
                var p = this.offsetParent;
                if (p && p.tagName !== 'BODY' && p.tagName !== 'HTML') {
                    var diff = this.getBoundingClientRect().left - p.getBoundingClientRect().left;
                    return Math.round(diff - (p.clientLeft || 0) + (p.scrollLeft || 0));
                }
                var scrollX = (typeof window !== 'undefined' ? (window.scrollX || window.pageXOffset || 0) : 0);
                return Math.round(this.getBoundingClientRect().left + scrollX);
            },
            configurable: true
        },
        offsetTop: {
            get: function() {
                var p = this.offsetParent;
                if (p && p.tagName !== 'BODY' && p.tagName !== 'HTML') {
                    var diff = this.getBoundingClientRect().top - p.getBoundingClientRect().top;
                    return Math.round(diff - (p.clientTop || 0) + (p.scrollTop || 0));
                }
                var scrollY = (typeof window !== 'undefined' ? (window.scrollY || window.pageYOffset || 0) : 0);
                return Math.round(this.getBoundingClientRect().top + scrollY);
            },
            configurable: true
        },
        clientWidth: {
            get: function() {
                var doc = this.ownerDocument || (typeof document !== 'undefined' ? document : null);
                if (doc && this === doc.documentElement) {
                    return (typeof window !== 'undefined' && window.innerWidth) ? window.innerWidth : 1280;
                }
                var s = this.style;
                var bl = (s && (parseFloat(s.borderLeftWidth) || parseFloat(s.borderWidth) || parseFloat(s.border))) || 0;
                var br = (s && (parseFloat(s.borderRightWidth) || parseFloat(s.borderWidth) || parseFloat(s.border))) || 0;
                if (bl === 0 && br === 0 && this._cachedComputedStyle) {
                    bl = parseFloat(this._cachedComputedStyle.borderLeftWidth) || 0;
                    br = parseFloat(this._cachedComputedStyle.borderRightWidth) || 0;
                }
                if (bl === 0 && br === 0 && (this.className || this.id) && typeof window !== 'undefined' && window.getComputedStyle) {
                    var cs = window.getComputedStyle(this);
                    if (cs) {
                        bl = parseFloat(cs.borderLeftWidth) || 0;
                        br = parseFloat(cs.borderRightWidth) || 0;
                    }
                }
                var overflowY = (s && (s.overflowY || s.overflow)) || '';
                if (!overflowY && this._cachedComputedStyle) {
                    overflowY = this._cachedComputedStyle.overflowY || this._cachedComputedStyle.overflow || '';
                }
                if (!overflowY && (this.className || this.id) && typeof window !== 'undefined' && window.getComputedStyle) {
                    var cs = window.getComputedStyle(this);
                    if (cs) overflowY = cs.overflowY || cs.overflow || '';
                }
                var sbW = 0;
                if (overflowY === 'scroll') {
                    sbW = 6;
                } else if (overflowY === 'auto') {
                    var rect = this.getBoundingClientRect();
                    var bt = (s && (parseFloat(s.borderTopWidth) || parseFloat(s.borderWidth) || parseFloat(s.border))) || 0;
                    var bb = (s && (parseFloat(s.borderBottomWidth) || parseFloat(s.borderWidth) || parseFloat(s.border))) || 0;
                    var padH = Math.max(0, rect.height - bt - bb);
                    var maxChildBottom = 0;
                    if (this.children && this.children.length > 0) {
                        for (var i = 0; i < this.children.length; i++) {
                            var cr = this.children[i].getBoundingClientRect();
                            if (cr.bottom > maxChildBottom) maxChildBottom = cr.bottom;
                        }
                    }
                    if (maxChildBottom - (rect.top + bt) > padH) {
                        sbW = 6;
                    }
                }
                return Math.max(0, Math.round(this.getBoundingClientRect().width - bl - br - sbW));
            },
            configurable: true
        },
        clientHeight: {
            get: function() {
                var doc = this.ownerDocument || (typeof document !== 'undefined' ? document : null);
                if (doc && this === doc.documentElement) {
                    return (typeof window !== 'undefined' && window.innerHeight) ? window.innerHeight : 800;
                }
                var s = this.style;
                var bt = (s && (parseFloat(s.borderTopWidth) || parseFloat(s.borderWidth) || parseFloat(s.border))) || 0;
                var bb = (s && (parseFloat(s.borderBottomWidth) || parseFloat(s.borderWidth) || parseFloat(s.border))) || 0;
                if (bt === 0 && bb === 0 && this._cachedComputedStyle) {
                    bt = parseFloat(this._cachedComputedStyle.borderTopWidth) || 0;
                    bb = parseFloat(this._cachedComputedStyle.borderBottomWidth) || 0;
                }
                if (bt === 0 && bb === 0 && (this.className || this.id) && typeof window !== 'undefined' && window.getComputedStyle) {
                    var cs = window.getComputedStyle(this);
                    if (cs) {
                        bt = parseFloat(cs.borderTopWidth) || 0;
                        bb = parseFloat(cs.borderBottomWidth) || 0;
                    }
                }
                var overflowX = (s && (s.overflowX || s.overflow)) || '';
                if (!overflowX && this._cachedComputedStyle) {
                    overflowX = this._cachedComputedStyle.overflowX || this._cachedComputedStyle.overflow || '';
                }
                if (!overflowX && (this.className || this.id) && typeof window !== 'undefined' && window.getComputedStyle) {
                    var cs = window.getComputedStyle(this);
                    if (cs) overflowX = cs.overflowX || cs.overflow || '';
                }
                var sbH = 0;
                if (overflowX === 'scroll') {
                    sbH = 6;
                } else if (overflowX === 'auto') {
                    var rect = this.getBoundingClientRect();
                    var bl = (s && (parseFloat(s.borderLeftWidth) || parseFloat(s.borderWidth) || parseFloat(s.border))) || 0;
                    var br = (s && (parseFloat(s.borderRightWidth) || parseFloat(s.borderWidth) || parseFloat(s.border))) || 0;
                    var padW = Math.max(0, rect.width - bl - br);
                    var maxChildRight = 0;
                    if (this.children && this.children.length > 0) {
                        for (var i = 0; i < this.children.length; i++) {
                            var cr = this.children[i].getBoundingClientRect();
                            if (cr.right > maxChildRight) maxChildRight = cr.right;
                        }
                    }
                    if (maxChildRight - (rect.left + bl) > padW) {
                        sbH = 6;
                    }
                }
                return Math.max(0, Math.round(this.getBoundingClientRect().height - bt - bb - sbH));
            },
            configurable: true
        },
        clientTop: {
            get: function() {
                var s = this.style;
                var bt = (s && (parseFloat(s.borderTopWidth) || parseFloat(s.borderWidth) || parseFloat(s.border))) || 0;
                if (bt === 0 && this._cachedComputedStyle) {
                    bt = parseFloat(this._cachedComputedStyle.borderTopWidth) || 0;
                }
                if (bt === 0 && (this.className || this.id) && typeof window !== 'undefined' && window.getComputedStyle) {
                    var cs = window.getComputedStyle(this);
                    if (cs) bt = parseFloat(cs.borderTopWidth) || 0;
                }
                return Math.round(bt);
            },
            configurable: true
        },
        clientLeft: {
            get: function() {
                var s = this.style;
                var bl = (s && (parseFloat(s.borderLeftWidth) || parseFloat(s.borderWidth) || parseFloat(s.border))) || 0;
                if (bl === 0 && this._cachedComputedStyle) {
                    bl = parseFloat(this._cachedComputedStyle.borderLeftWidth) || 0;
                }
                if (bl === 0 && (this.className || this.id) && typeof window !== 'undefined' && window.getComputedStyle) {
                    var cs = window.getComputedStyle(this);
                    if (cs) bl = parseFloat(cs.borderLeftWidth) || 0;
                }
                return Math.round(bl);
            },
            configurable: true
        },
        scrollWidth: {
            get: function() {
                var cw = this.clientWidth;
                if (!this.children || this.children.length === 0) return cw;
                var rect = this.getBoundingClientRect();
                var s = this.style;
                var bl = (s && (parseFloat(s.borderLeftWidth) || parseFloat(s.borderWidth) || parseFloat(s.border))) || 0;
                if (bl === 0 && this._cachedComputedStyle) {
                    bl = parseFloat(this._cachedComputedStyle.borderLeftWidth) || 0;
                }
                if (bl === 0 && (this.className || this.id) && typeof window !== 'undefined' && window.getComputedStyle) {
                    var cs = window.getComputedStyle(this);
                    if (cs) bl = parseFloat(cs.borderLeftWidth) || 0;
                }
                var maxRight = 0;
                for (var i = 0; i < this.children.length; i++) {
                    var cr = this.children[i].getBoundingClientRect();
                    var extent = cr.right - (rect.left + bl);
                    if (extent > maxRight) maxRight = extent;
                }
                return Math.max(cw, Math.round(maxRight));
            },
            configurable: true
        },
        scrollHeight: {
            get: function() {
                var ch = this.clientHeight;
                if (!this.children || this.children.length === 0) return ch;
                var rect = this.getBoundingClientRect();
                var s = this.style;
                var bt = (s && (parseFloat(s.borderTopWidth) || parseFloat(s.borderWidth) || parseFloat(s.border))) || 0;
                if (bt === 0 && this._cachedComputedStyle) {
                    bt = parseFloat(this._cachedComputedStyle.borderTopWidth) || 0;
                }
                if (bt === 0 && (this.className || this.id) && typeof window !== 'undefined' && window.getComputedStyle) {
                    var cs = window.getComputedStyle(this);
                    if (cs) bt = parseFloat(cs.borderTopWidth) || 0;
                }
                var maxBottom = 0;
                for (var i = 0; i < this.children.length; i++) {
                    var cr = this.children[i].getBoundingClientRect();
                    var extent = cr.bottom - (rect.top + bt);
                    if (extent > maxBottom) maxBottom = extent;
                }
                return Math.max(ch, Math.round(maxBottom));
            },
            configurable: true
        },
        scrollTop: {
            get: function() { return this._scrollTop || 0; },
            set: function(v) {
                this._scrollTop = Math.max(0, Number(v) || 0);
                if (this === document.body || this === document.documentElement) {
                    if (typeof window !== 'undefined') window.scrollY = this._scrollTop;
                }
                this.setAttribute('_mango_scroll_top', String(this._scrollTop));
            },
            configurable: true
        },
        scrollLeft: {
            get: function() { return this._scrollLeft || 0; },
            set: function(v) {
                this._scrollLeft = Number(v) || 0;
                if (this === document.body || this === document.documentElement) {
                    if (typeof window !== 'undefined') window.scrollX = this._scrollLeft;
                }
                this.setAttribute('_mango_scroll_left', String(this._scrollLeft));
            },
            configurable: true
        },
        contentEditable: {
            get: function() {
                var v = this.getAttribute ? this.getAttribute('contenteditable') : null;
                if (v === null) return 'inherit';
                var lower = v.toLowerCase();
                if (lower === '' || lower === 'true') return 'true';
                if (lower === 'false') return 'false';
                return 'inherit';
            },
            set: function(val) {
                var s = String(val).toLowerCase();
                if (s === 'true') {
                    this.setAttribute('contenteditable', 'true');
                } else if (s === 'false') {
                    this.setAttribute('contenteditable', 'false');
                } else if (s === 'inherit') {
                    this.setAttribute('contenteditable', 'inherit');
                } else {
                    throw new Error("SyntaxError: The value provided is not a valid contentEditable state.");
                }
            },
            configurable: true
        },
        isContentEditable: {
            get: function() {
                var cur = this;
                while (cur) {
                    var ce = (cur.getAttribute) ? cur.getAttribute('contenteditable') : null;
                    if (ce !== null) {
                        var lower = ce.toLowerCase();
                        if (lower === '' || lower === 'true') return true;
                        if (lower === 'false') return false;
                    }
                    cur = cur.parentElement;
                }
                return false;
            },
            configurable: true
        },
        draggable: {
            get: function() {
                var v = this.getAttribute ? this.getAttribute('draggable') : null;
                return v !== null && v.toLowerCase() === 'true';
            },
            set: function(val) {
                if (this.setAttribute) {
                    this.setAttribute('draggable', val ? 'true' : 'false');
                }
            },
            configurable: true
        }
    });

    globalThis.SVGElement    = function() {};
    globalThis.SVGElement.prototype = Object.create(globalThis.Element.prototype);
    globalThis.SVGSVGElement = function() {};
    globalThis.SVGSVGElement.prototype = Object.create(globalThis.SVGElement.prototype);
    globalThis.SVGSVGElement.prototype.createSVGPoint = function() { return { x:0, y:0, matrixTransform: function() { return this; } }; };
    globalThis.SVGSVGElement.prototype.getScreenCTM   = function() { return { a:1, b:0, c:0, d:1, e:0, f:0, inverse: function() { return this; } }; };
    ['SVGUseElement','SVGGElement','SVGPathElement','SVGCircleElement','SVGRectElement','SVGGraphicsElement'].forEach(function(s) {
        globalThis[s] = function() {}; globalThis[s].prototype = Object.create(globalThis.SVGElement.prototype);
    });

    // Specialised HTML element subclasses
    var _htmlSubclasses = [
        'HTMLTemplateElement','HTMLSlotElement','HTMLScriptElement','HTMLStyleElement','HTMLAnchorElement',
        'HTMLInputElement','HTMLButtonElement','HTMLDivElement','HTMLSpanElement',
        'HTMLIFrameElement','HTMLFormElement','HTMLSelectElement','HTMLOptionElement',
        'HTMLTableElement','HTMLTableRowElement','HTMLTableCellElement',
        'HTMLParagraphElement','HTMLHeadingElement','HTMLImageElement',
        'HTMLLIElement','HTMLUListElement','HTMLOListElement',
        'HTMLTextAreaElement','HTMLLabelElement','HTMLLinkElement','HTMLMetaElement',
        'HTMLTitleElement','HTMLBodyElement','HTMLHtmlElement','HTMLHeadElement',
        'HTMLBaseElement','HTMLBRElement','HTMLHRElement','HTMLPreElement',
        'HTMLDetailsElement','HTMLSummaryElement','HTMLDialogElement',
        'HTMLProgressElement','HTMLMeterElement','HTMLOutputElement',
        'HTMLDataListElement','HTMLFieldSetElement','HTMLLegendElement','HTMLOptGroupElement',
        'HTMLMapElement','HTMLAreaElement','HTMLObjectElement','HTMLEmbedElement',
        'HTMLSourceElement','HTMLPictureElement','HTMLTrackElement',
        'HTMLTimeElement','HTMLDataElement','HTMLRubyElement','HTMLTableSectionElement',
        'HTMLTableColElement','HTMLTableCaptionElement','HTMLDListElement',
        'HTMLQuoteElement','HTMLModElement','HTMLUnknownElement','HTMLCanvasElement',
        'HTMLMediaElement','HTMLVideoElement','HTMLAudioElement',
        'HTMLDirectoryElement','HTMLFontElement','HTMLFrameElement','HTMLFrameSetElement','HTMLParamElement'
    ];
    _htmlSubclasses.forEach(function(name) {
        var fn = function() {
            var newTarget = new.target;
            if (!newTarget) {
                if (globalThis._customElementsUpgradeCandidate) {
                    return globalThis._customElementsUpgradeCandidate;
                }
                throw new TypeError("DOM object constructor cannot be called as a function.");
            }
            return Reflect.construct(globalThis.HTMLElement, arguments, newTarget);
        };
        try { Object.defineProperty(fn, 'name', { value: name, configurable: true }); } catch(_) {}
        Object.setPrototypeOf(fn, globalThis.HTMLElement);
        fn.prototype = Object.create(globalThis.HTMLElement.prototype);
        fn.prototype.constructor = fn;
        fn.prototype[Symbol.toStringTag] = name;
        globalThis[name] = fn;
    });
    if (globalThis.HTMLMediaElement && globalThis.HTMLVideoElement) {
        Object.setPrototypeOf(globalThis.HTMLVideoElement, globalThis.HTMLMediaElement);
        globalThis.HTMLVideoElement.prototype = Object.create(globalThis.HTMLMediaElement.prototype);
        globalThis.HTMLVideoElement.prototype.constructor = globalThis.HTMLVideoElement;
        globalThis.HTMLVideoElement.prototype[Symbol.toStringTag] = 'HTMLVideoElement';
    }
    if (globalThis.HTMLMediaElement && globalThis.HTMLAudioElement) {
        Object.setPrototypeOf(globalThis.HTMLAudioElement, globalThis.HTMLMediaElement);
        globalThis.HTMLAudioElement.prototype = Object.create(globalThis.HTMLMediaElement.prototype);
        globalThis.HTMLAudioElement.prototype.constructor = globalThis.HTMLAudioElement;
        globalThis.HTMLAudioElement.prototype[Symbol.toStringTag] = 'HTMLAudioElement';
    }
    if (globalThis.HTMLStyleElement) {
        Object.defineProperty(globalThis.HTMLStyleElement.prototype, 'sheet', {
            get: function() {
                var getChildText = globalThis._getChildTextContent || function(node) {
                    if (!node) return "";
                    var kids = node.childNodes || node._childNodes;
                    if (!kids) return node.textContent || "";
                    var text = "";
                    for (var i = 0; i < kids.length; i++) {
                        var k = kids[i];
                        if (k && (k.nodeType === 3 || k.nodeType === 4)) {
                            text += (k.data !== undefined ? k.data : (k.nodeValue || ""));
                        }
                    }
                    return text;
                };
                if (!this._sheet) {
                    if (typeof globalThis.CSSStyleSheet === 'function') {
                        this._sheet = new globalThis.CSSStyleSheet();
                        this._sheet._ownerNode = this;
                        var text = getChildText(this);
                        this._sheetText = text;
                        if (text && typeof this._sheet.replaceSync === 'function') {
                            try { this._sheet.replaceSync(text); } catch(e) {}
                        }
                    } else {
                        this._sheet = {
                            cssRules: [],
                            rules: [],
                            insertRule: function(rule, idx) { return 0; },
                            deleteRule: function(idx) {}
                        };
                    }
                } else if (!this._sheet._hasManualRules && this.parentNode) {
                    var curText = getChildText(this);
                    if (this._sheetText !== curText) {
                        this._sheetText = curText;
                        if (typeof this._sheet.replaceSync === 'function') {
                            try { this._sheet.replaceSync(this._sheetText); } catch(e) {}
                        }
                    }
                }
                return this._sheet;
            },
            configurable: true,
            enumerable: true
        });
    }
    if (globalThis.HTMLMetaElement) {
        Object.defineProperties(globalThis.HTMLMetaElement.prototype, {
            name: {
                get: function() { return this.getAttribute ? (this.getAttribute('name') || '') : ''; },
                set: function(val) { if (this.setAttribute) this.setAttribute('name', String(val)); },
                configurable: true,
                enumerable: true
            },
            content: {
                get: function() { return this.getAttribute ? (this.getAttribute('content') || '') : ''; },
                set: function(val) { if (this.setAttribute) this.setAttribute('content', String(val)); },
                configurable: true,
                enumerable: true
            },
            httpEquiv: {
                get: function() { return this.getAttribute ? (this.getAttribute('http-equiv') || '') : ''; },
                set: function(val) { if (this.setAttribute) this.setAttribute('http-equiv', String(val)); },
                configurable: true,
                enumerable: true
            }
        });
    }

