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
        if (this.disabled) return;
        if (typeof document !== 'undefined') {
            var prev = document.activeElement;
            if (prev === this) return;
            document.activeElement = this;
            if (prev && prev !== this && prev !== document.body && prev !== document.documentElement && prev.dispatchEvent) {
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
        if (this.disabled) return;
        var evt = (typeof globalThis.MouseEvent === 'function')
            ? new globalThis.MouseEvent('click', { bubbles: true, cancelable: true, composed: true, view: (typeof window !== 'undefined' ? window : null), detail: 1 })
            : { type: 'click', target: this, bubbles: true, cancelable: true, composed: true, defaultPrevented: false };
        var notPrevented = this.dispatchEvent(evt);
        if (notPrevented !== false && !evt.defaultPrevented) {
            var tag = (this.tagName || '').toLowerCase();
            if (tag === 'a') {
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
            }
        }
    };
    globalThis.Element.prototype.scrollIntoView = function(options) {
        var rect = null;
        var csPos = (typeof getComputedStyle === 'function') ? getComputedStyle(this).position : (this.style ? this.style.position : '');
        if (csPos === 'sticky' && this.style) {
            var prevInlinePos = this.style.position;
            this.style.position = 'static';
            rect = this.getBoundingClientRect();
            if (prevInlinePos) this.style.position = prevInlinePos;
            else this.style.removeProperty('position');
        } else {
            rect = this.getBoundingClientRect();
        }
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
        var isRoot = (typeof document !== 'undefined') && (el === document.body || el === document.documentElement || el === document.scrollingElement);
        var startTime = Date.now();
        var duration = 200;
        function step() {
            var elapsed = Date.now() - startTime;
            var progress = Math.min(1.0, elapsed / duration);
            var ease = 1.0 - Math.pow(1.0 - progress, 3);
            el._suppressScrollend = (progress < 1.0);
            el.scrollLeft = startLeft + (endLeft - startLeft) * ease;
            el.scrollTop = startTop + (endTop - startTop) * ease;
            el._suppressScrollend = false;
            if (progress < 1.0) {
                if (typeof globalThis.requestAnimationFrame === 'function') {
                    globalThis.requestAnimationFrame(step);
                } else if (typeof setTimeout === 'function') {
                    setTimeout(step, 16);
                }
            } else if (typeof globalThis._fireScrollEndNow === 'function') {
                setTimeout(function() { globalThis._fireScrollEndNow(el, isRoot); }, 0);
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
        var p = this.parentNode;
        if (!p || !p.insertBefore) return;
        for (var i = 0; i < arguments.length; i++) {
            var arg = arguments[i];
            var node = (arg && (arg.nodeType !== undefined || arg._nodeId !== undefined)) ? arg : (typeof document !== 'undefined' && document.createTextNode ? document.createTextNode(String(arg)) : String(arg));
            p.insertBefore(node, this);
        }
    };
    globalThis.Element.prototype.after         = function() {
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
        if (typeof _doReplaceChildren === 'function') {
            return _doReplaceChildren(this, arguments, false);
        } else if (typeof globalThis !== 'undefined' && globalThis._doReplaceChildren) {
            return globalThis._doReplaceChildren(this, arguments, false);
        }
    };
    globalThis.Element.prototype.remove        = function() {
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

    function _parseCisPair(str) {
        if (typeof str !== 'string') return null;
        var toks = _splitTopLevelSpaces(str.trim());
        if (toks.length === 0) return null;
        if (toks.length === 1) {
            return [{ auto: false, val: toks[0] }, { auto: false, val: toks[0] }];
        }
        if (toks.length === 2) {
            if (toks[0].toLowerCase() === 'auto') {
                return [{ auto: true, val: toks[1] }, { auto: true, val: toks[1] }];
            }
            return [{ auto: false, val: toks[0] }, { auto: false, val: toks[1] }];
        }
        if (toks.length === 3) {
            if (toks[0].toLowerCase() === 'auto') {
                return [{ auto: true, val: toks[1] }, { auto: false, val: toks[2] }];
            }
            if (toks[1].toLowerCase() === 'auto') {
                return [{ auto: false, val: toks[0] }, { auto: true, val: toks[2] }];
            }
        }
        if (toks.length === 4 && toks[0].toLowerCase() === 'auto' && toks[2].toLowerCase() === 'auto') {
            return [{ auto: true, val: toks[1] }, { auto: true, val: toks[3] }];
        }
        return null;
    }

    function _formatCisAxis(axis) {
        return axis.auto ? ('auto ' + axis.val) : axis.val;
    }

    function _interpolateValues(valA, valB, t, prop) {
        if (valA === valB) return valA;
        if (prop && prop.indexOf('contain-intrinsic') === 0 && typeof valA === 'string' && typeof valB === 'string') {
            if (prop === 'contain-intrinsic-size') {
                var pA = _parseCisPair(valA);
                var pB = _parseCisPair(valB);
                if (pA && pB && pA[0].auto === pB[0].auto && pA[1].auto === pB[1].auto
                    && pA[0].val !== 'none' && pB[0].val !== 'none'
                    && pA[1].val !== 'none' && pB[1].val !== 'none') {
                    var wStr = _interpolateSingle(pA[0].val, pB[0].val, t);
                    var hStr = _interpolateSingle(pA[1].val, pB[1].val, t);
                    var wNum = parseFloat(wStr);
                    var hNum = parseFloat(hStr);
                    if (!isNaN(wNum) && wNum < 0) wStr = '0px';
                    if (!isNaN(hNum) && hNum < 0) hStr = '0px';
                    return _formatCisAxis({ auto: pA[0].auto, val: wStr }) + ' ' + _formatCisAxis({ auto: pA[1].auto, val: hStr });
                }
                return t < 0.5 ? valA : valB;
            }
            var cA = _parseCisPair(valA);
            var cB = _parseCisPair(valB);
            if (cA && cB && cA[0].auto === cB[0].auto && cA[0].val !== 'none' && cB[0].val !== 'none') {
                var rStr = _interpolateSingle(cA[0].val, cB[0].val, t);
                var rNum = parseFloat(rStr);
                if (!isNaN(rNum) && rNum < 0) rStr = '0px';
                return _formatCisAxis({ auto: cA[0].auto, val: rStr });
            }
            return t < 0.5 ? valA : valB;
        }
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

