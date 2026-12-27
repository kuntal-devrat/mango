            get popoverTargetElement() {
                var targetId = this.getAttribute('popovertarget');
                if (!targetId || typeof document === 'undefined') return null;
                return document.getElementById(targetId);
            },
            set popoverTargetElement(el) {
                if (el && el.id) {
                    this.setAttribute('popovertarget', el.id);
                } else if (!el) {
                    this.removeAttribute('popovertarget');
                }
            },
            get popoverTargetAction() {
                var act = this.getAttribute('popovertargetaction');
                if (!act) return 'toggle';
                var lower = String(act).toLowerCase();
                return (lower === 'show' || lower === 'hide') ? lower : 'toggle';
            },
            set popoverTargetAction(val) {
                if (val) this.setAttribute('popovertargetaction', String(val).toLowerCase());
                else this.removeAttribute('popovertargetaction');
            },
            addEventListener: function(type, listener, options) {
                _addDOMEventListener(this, type, listener, options);
            },
            removeEventListener: function(type, listener, options) {
                _removeDOMEventListener(this, type, listener, options);
            },
            getBoundingClientRect: function() {
                var r = (typeof _getElementRect === 'function' && this._nodeId !== undefined) ? _getElementRect(this._nodeId) : null;
                var x = (r && typeof r[0] === 'number') ? r[0] : 0;
                var y = (r && typeof r[1] === 'number') ? r[1] : 0;
                if (this._activeTransitions) {
                    var solveFn = (typeof _solveEasing === 'function') ? _solveEasing : globalThis._solveEasing;
                    if (this._activeTransitions.left) {
                        var tr = this._activeTransitions.left;
                        var rawFrom = parseFloat(tr.from) || 0;
                        var rawTo = parseFloat(tr.to) || 0;
                        var rawT = (tr.duration > 0) ? (tr.elapsed - tr.delay) / tr.duration : 1.0;
                        var easedT = solveFn ? solveFn(tr.timing, rawT) : rawT;
                        var curLeft = rawFrom + (rawTo - rawFrom) * easedT;
                        x = x - rawTo + curLeft;
                    }
                    if (this._activeTransitions.top) {
                        var tr = this._activeTransitions.top;
                        var rawFrom = parseFloat(tr.from) || 0;
                        var rawTo = parseFloat(tr.to) || 0;
                        var rawT = (tr.duration > 0) ? (tr.elapsed - tr.delay) / tr.duration : 1.0;
                        var easedT = solveFn ? solveFn(tr.timing, rawT) : rawT;
                        var curTop = rawFrom + (rawTo - rawFrom) * easedT;
                        y = y - rawTo + curTop;
                    }
                    if (this._activeTransitions.transform) {
                        var tr = this._activeTransitions.transform;
                        var rawT = (tr.duration > 0) ? (tr.elapsed - tr.delay) / tr.duration : 1.0;
                        var easedT = solveFn ? solveFn(tr.timing, rawT) : rawT;
                        var mA = /translateX\(\s*(-?[\d.]+)\s*px\s*\)/i.exec(tr.from || '');
                        var mB = /translateX\(\s*(-?[\d.]+)\s*px\s*\)/i.exec(tr.to || '');
                        var pxA = mA ? parseFloat(mA[1]) : 0;
                        var pxB = mB ? parseFloat(mB[1]) : 0;
                        var curTx = pxA + (pxB - pxA) * easedT;
                        x += curTx;
                    }
                }
                var w = (r && typeof r[2] === 'number' && r[2] > 0) ? r[2] : 0;
                var h = (r && typeof r[3] === 'number' && r[3] > 0) ? r[3] : 0;
                if (w === 0 && h === 0 && !(r && r.length >= 5 && r[4] === 1)) {
                    var isNone = (this.style && (this.style.display === 'none' || this.style.display === 'None'));
                    if (isNone) {
                        w = 0;
                        h = 0;
                    } else if (this.isConnected) {
                        w = (this.style && this.style.width && parseFloat(this.style.width)) || (this.children && this.children.length > 0 ? 100 : 50);
                        h = (this.style && this.style.height && parseFloat(this.style.height)) || 20;
                    }
                }
                if (typeof globalThis !== 'undefined' && globalThis.DOMRect) {
                    try { return new globalThis.DOMRect(x, y, w, h); } catch(e) {}
                }
                var rect = {
                    x: x, y: y, top: y, left: x,
                    right: x + w, bottom: y + h,
                    width: w, height: h
                };
                rect.toJSON = function() {
                    return { x: this.x, y: this.y, top: this.top, left: this.left, right: this.right, bottom: this.bottom, width: this.width, height: this.height };
                };
                return rect;
            },
            getClientRects: function() {
                var r = this.getBoundingClientRect();
                if (typeof globalThis !== 'undefined' && globalThis.DOMRectList) {
                    return new globalThis.DOMRectList([r]);
                }
                return [r];
            },
            contains: function(other) {
                if (arguments.length === 0) throw new TypeError("Failed to execute 'contains' on 'Node': 1 argument required, but only 0 present.");
                if (other === null || other === undefined) return false;
                if (typeof other !== 'object' || (other.nodeType === undefined && other._nodeId === undefined)) {
                    throw new TypeError("Failed to execute 'contains' on 'Node': parameter 1 is not of type 'Node'.");
                }
                var otherId = other._nodeId;
                if (otherId === undefined || otherId === null) return false;
                return _elementContains(this._nodeId, otherId);
            },
            compareDocumentPosition: function(other) {
                if (typeof _compareDocumentPositionNodes === 'function') {
                    return _compareDocumentPositionNodes(this, other);
                }
                if (this === other) return 0;
                return 1 | 32 | 4;
            },
            hasChildNodes: function() { return (_getChildren(this._nodeId) || []).length > 0 || (_getChildNodeIds(this._nodeId) || []).length > 0; },
            getRootNode: function(options) {
                var cur = this;
                var composed = options && !!options.composed;
                while (cur) {
                    var parent = cur.parentNode || cur.parentElement;
                    if (!parent) {
                        if (composed && cur.host) {
                            cur = cur.host;
                            continue;
                        }
                        break;
                    }
                    cur = parent;
                }
                return cur || document;
            },
            getElementsByTagName: function(tag) {
                return (typeof _defaultGetElementsByTagName === 'function') ? _defaultGetElementsByTagName(this, tag) : [];
            },
            getElementsByTagNameNS: function(ns, tag) {
                return (typeof _defaultGetElementsByTagNameNS === 'function') ? _defaultGetElementsByTagNameNS(this, ns, tag) : [];
            },
            getElementsByClassName: function(cls) {
                return (typeof _defaultGetElementsByClassName === 'function') ? _defaultGetElementsByClassName(this, cls) : [];
            },
            focus: function(options) {
                if (this.disabled) return;
                var prev = document.activeElement;
                if (prev === this) return;
                document.activeElement = this;
                _setFocusState(this._nodeId, true);
                if (prev && prev !== this && prev !== document.body && prev !== document.documentElement) {
                    if (prev._nodeId) _setFocusState(prev._nodeId, false);
                    if (prev.dispatchEvent) {
                        var bEvt = (typeof globalThis.FocusEvent === 'function')
                            ? new globalThis.FocusEvent('blur', { bubbles: false, relatedTarget: this })
                            : { type: 'blur', target: prev, relatedTarget: this, bubbles: false };
                        prev.dispatchEvent(bEvt);
                        var foEvt = (typeof globalThis.FocusEvent === 'function')
                            ? new globalThis.FocusEvent('focusout', { bubbles: true, relatedTarget: this })
                            : { type: 'focusout', target: prev, relatedTarget: this, bubbles: true };
                        prev.dispatchEvent(foEvt);
                    }
                }
                var fEvt = (typeof globalThis.FocusEvent === 'function')
                    ? new globalThis.FocusEvent('focus', { bubbles: false, relatedTarget: prev })
                    : { type: 'focus', target: this, relatedTarget: prev, bubbles: false };
                this.dispatchEvent(fEvt);
                var fiEvt = (typeof globalThis.FocusEvent === 'function')
                    ? new globalThis.FocusEvent('focusin', { bubbles: true, relatedTarget: prev })
                    : { type: 'focusin', target: this, relatedTarget: prev, bubbles: true };
                this.dispatchEvent(fiEvt);
            },
            blur: function() {
                _setFocusState(this._nodeId, false);
                var wasActive = (document.activeElement === this);
                if (wasActive) {
                    document.activeElement = document.body || null;
                }
                var next = document.activeElement;
                var bEvt = (typeof globalThis.FocusEvent === 'function')
                    ? new globalThis.FocusEvent('blur', { bubbles: false, relatedTarget: next })
                    : { type: 'blur', target: this, relatedTarget: next, bubbles: false };
                this.dispatchEvent(bEvt);
                var foEvt = (typeof globalThis.FocusEvent === 'function')
                    ? new globalThis.FocusEvent('focusout', { bubbles: true, relatedTarget: next })
                    : { type: 'focusout', target: this, relatedTarget: next, bubbles: true };
                this.dispatchEvent(foEvt);
            },
            click: function() {
                if (this.disabled) return;
                var evt;
                if (typeof globalThis.MouseEvent === 'function') {
                    try {
                        evt = new globalThis.MouseEvent('click', {
                            bubbles: true,
                            cancelable: true,
                            composed: true,
                            view: (typeof window !== 'undefined' ? window : null),
                            detail: 1
                        });
                    } catch(e) {
                        evt = { type: 'click', target: this, bubbles: true, cancelable: true, composed: true, defaultPrevented: false };
                    }
                } else {
                    evt = { type: 'click', target: this, bubbles: true, cancelable: true, composed: true, defaultPrevented: false };
                }
                var notPrevented = this.dispatchEvent(evt);
                if (notPrevented !== false && !evt.defaultPrevented) {
                    if (this.popoverTargetElement) {
                        var targetEl = this.popoverTargetElement;
                        var act = this.popoverTargetAction;
                        if (act === 'show') {
                            try { targetEl.showPopover(); } catch(e) {}
                        } else if (act === 'hide') {
                            try { targetEl.hidePopover(); } catch(e) {}
                        } else {
                            try { targetEl.togglePopover(); } catch(e) {}
                        }
                    }
                }
            },
            getElementsByName: function(name) {
                var self = this;
                return _createNodeList(function() {
                    var ids = _querySelectorAll(self._nodeId, '[name="' + String(name) + '"]') || [];
                    return ids.map(_wrapElement);
                });
            },
            hasPointerCapture: function(pointerId) {
                return (typeof globalThis._hasPointerCapture === 'function') ? globalThis._hasPointerCapture(this, pointerId) : false;
            },
            setPointerCapture: function(pointerId) {
                if (typeof globalThis._setPointerCapture === 'function') globalThis._setPointerCapture(this, pointerId);
            },
            releasePointerCapture: function(pointerId) {
                if (typeof globalThis._releasePointerCapture === 'function') globalThis._releasePointerCapture(this, pointerId);
            },
            get parentNode() {
                var p = (typeof _getParentNode === 'function') ? _getParentNode(this._nodeId) : -1;
                if (p === -1) return this._parentNode || null;
                if (p === 0) return document;
                return _wrapElement(p);
            },
            get parentElement() {
                var p = this.parentNode;
                return (p && p.nodeType === 1) ? p : null;
            },
            get children() {
                var self = this;
                return _createHTMLCollection(function() {
                    var arr = _getChildren(self._nodeId) || [];
                    return arr.map(_wrapElement);
                });
            },
            get childNodes() {
                if (this._cachedChildNodes) return this._cachedChildNodes;
                var self = this;
                this._cachedChildNodes = _createNodeList(function() {
                    var arr = _getChildNodeIds(self._nodeId) || [];
                    return arr.map(_wrapElement);
                });
                return this._cachedChildNodes;
            },
            get firstChild() {
                var id = _getFirstChild(this._nodeId);
                return id !== null ? _wrapElement(id) : null;
            },
            get lastChild() {
                var id = _getLastChild(this._nodeId);
                return id !== null ? _wrapElement(id) : null;
            },
            get nextSibling() {
                if (this._nodeId !== undefined && typeof _getNextSibling === 'function') {
                    var id = _getNextSibling(this._nodeId);
                    return (id !== null && id !== undefined && id !== -1) ? _wrapElement(id) : null;
                }
                var p = this.parentNode || this._parentNode;
                if (p) {
                    var k = p.childNodes || p._childNodes;
                    if (k) {
                        for (var i = 0; i < k.length; i++) {
                            if (k[i] === this || (k[i] && k[i]._nodeId !== undefined && k[i]._nodeId === this._nodeId)) return i + 1 < k.length ? k[i + 1] : null;
                        }
                    }
                }
                return null;
            },
            get previousSibling() {
                if (this._nodeId !== undefined && typeof _getPreviousSibling === 'function') {
                    var id = _getPreviousSibling(this._nodeId);
                    return (id !== null && id !== undefined && id !== -1) ? _wrapElement(id) : null;
                }
                var p = this.parentNode || this._parentNode;
                if (p) {
                    var k = p.childNodes || p._childNodes;
                    if (k) {
                        for (var i = 0; i < k.length; i++) {
                            if (k[i] === this || (k[i] && k[i]._nodeId !== undefined && k[i]._nodeId === this._nodeId)) return i > 0 ? k[i - 1] : null;
                        }
                    }
                }
                return null;
            },
            get childElementCount() {
                return (_getChildren(this._nodeId) || []).length;
            },
            get firstElementChild() {
                var c = _getFirstElementChild(this._nodeId);
                return c !== null ? _wrapElement(c) : null;
            },
            get lastElementChild() {
                var c = _getLastElementChild(this._nodeId);
                return c !== null ? _wrapElement(c) : null;
            },
            get nextElementSibling() {
                var s = _getNextElementSibling(this._nodeId);
                return s !== null ? _wrapElement(s) : null;
            },
            get previousElementSibling() {
                var s = _getPreviousElementSibling(this._nodeId);
                return s !== null ? _wrapElement(s) : null;
            },
            get offsetWidth() { return Math.round(this.getBoundingClientRect().width); },
            get offsetHeight() { return Math.round(this.getBoundingClientRect().height); },
            get offsetParent() {
                var curVer = (typeof globalThis !== 'undefined' && globalThis._domMutationVersion) || 0;
                if (this._cachedOffsetParentVersion === curVer && this._cachedOffsetParent !== undefined) {
                    return this._cachedOffsetParent;
                }
                var res = (function(self) {
                    if (typeof window !== 'undefined' && window.getComputedStyle) {
                        var cs = window.getComputedStyle(self);
                        if (cs && cs.position === 'fixed') return null;
                    }
                    if (self.tagName === 'BODY' || self.tagName === 'HTML') return null;
                    var cur = self.parentElement;
                    while (cur && cur.tagName !== 'BODY' && cur.tagName !== 'HTML') {
                        if (cur._cachedPositionVer === curVer && cur._cachedPosition) {
                            if (cur._cachedPosition !== 'static') return cur;
                        } else if (cur.style && cur.style.position && cur.style.position !== 'static') {
                            cur._cachedPosition = cur.style.position;
                            cur._cachedPositionVer = curVer;
                            return cur;
                        } else if (typeof window !== 'undefined' && window.getComputedStyle) {
                            var s = window.getComputedStyle(cur);
                            if (s && s.position) {
                                cur._cachedPosition = s.position;
                                cur._cachedPositionVer = curVer;
                                if (s.position !== 'static') return cur;
                            }
                        }
                        cur = cur.parentElement;
                    }
                    if (cur && cur.tagName === 'BODY') return cur;
                    return null;
                })(this);
                this._cachedOffsetParent = res;
                this._cachedOffsetParentVersion = curVer;
                return res;
            },
            get offsetLeft() {
                var p = this.offsetParent;
                if (p && p.tagName !== 'BODY' && p.tagName !== 'HTML') {
                    var diff = this.getBoundingClientRect().left - p.getBoundingClientRect().left;
                    return Math.round(diff - (p.clientLeft || 0) + (p.scrollLeft || 0));
                }
                var scrollX = (typeof window !== 'undefined' ? (window.scrollX || window.pageXOffset || 0) : 0);
                return Math.round(this.getBoundingClientRect().left + scrollX);
            },
            get offsetTop() {
                var p = this.offsetParent;
                if (p && p.tagName !== 'BODY' && p.tagName !== 'HTML') {
                    var diff = this.getBoundingClientRect().top - p.getBoundingClientRect().top;
                    return Math.round(diff - (p.clientTop || 0) + (p.scrollTop || 0));
                }
                var scrollY = (typeof window !== 'undefined' ? (window.scrollY || window.pageYOffset || 0) : 0);
                return Math.round(this.getBoundingClientRect().top + scrollY);
            },
            get clientWidth() {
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
                if (bl === 0 && br === 0 && typeof window !== 'undefined' && window.getComputedStyle) {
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
                if (!overflowY && typeof window !== 'undefined' && window.getComputedStyle) {
                    var cs = window.getComputedStyle(this);
                    if (cs) overflowY = cs.overflowY || cs.overflow || '';
                }
                var csContain = '';
                var csCv = '';
                if (typeof window !== 'undefined' && window.getComputedStyle) {
                    var cs2 = this._cachedComputedStyle || window.getComputedStyle(this);
                    if (cs2) {
                        csContain = cs2.contain || '';
                        csCv = cs2.contentVisibility || '';
                    }
                }
                var isHorizContained = csCv === 'hidden' || csContain.indexOf('size') !== -1 || csContain === 'strict';
                var sbW = 0;
                if (!isHorizContained) {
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
                }
                return Math.max(0, Math.round(this.getBoundingClientRect().width - bl - br - sbW));
            },
            get clientHeight() {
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
                if (bt === 0 && bb === 0 && typeof window !== 'undefined' && window.getComputedStyle) {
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
                if (!overflowX && typeof window !== 'undefined' && window.getComputedStyle) {
                    var cs = window.getComputedStyle(this);
                    if (cs) overflowX = cs.overflowX || cs.overflow || '';
                }
                var csContain = '';
                var csCv = '';
                if (typeof window !== 'undefined' && window.getComputedStyle) {
                    var cs2 = this._cachedComputedStyle || window.getComputedStyle(this);
                    if (cs2) {
                        csContain = cs2.contain || '';
                        csCv = cs2.contentVisibility || '';
                    }
                }
                var isVertContained = csCv === 'hidden' || csContain.indexOf('size') !== -1 || csContain === 'strict';
                var sbH = 0;
                if (!isVertContained) {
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
                }
                return Math.max(0, Math.round(this.getBoundingClientRect().height - bt - bb - sbH));
            },
            get clientTop() {
                var s = this.style;
                var bt = (s && (parseFloat(s.borderTopWidth) || parseFloat(s.borderWidth) || parseFloat(s.border))) || 0;
                if (bt === 0 && this._cachedComputedStyle) {
                    bt = parseFloat(this._cachedComputedStyle.borderTopWidth) || 0;
                }
                if (bt === 0 && typeof window !== 'undefined' && window.getComputedStyle) {
                    var cs = window.getComputedStyle(this);
                    if (cs) bt = parseFloat(cs.borderTopWidth) || 0;
                }
                return Math.round(bt);
            },
            get clientLeft() {
                var s = this.style;
                var bl = (s && (parseFloat(s.borderLeftWidth) || parseFloat(s.borderWidth) || parseFloat(s.border))) || 0;
                if (bl === 0 && this._cachedComputedStyle) {
                    bl = parseFloat(this._cachedComputedStyle.borderLeftWidth) || 0;
                }
                if (bl === 0 && typeof window !== 'undefined' && window.getComputedStyle) {
                    var cs = window.getComputedStyle(this);
                    if (cs) bl = parseFloat(cs.borderLeftWidth) || 0;
                }
                return Math.round(bl);
            },
            get scrollWidth() {
                var cw = this.clientWidth;
                if (typeof _getElementScrollSize === 'function' && this._nodeId !== undefined) {
                    var ss = _getElementScrollSize(this._nodeId);
                    if (ss && ss[0] > 0) return Math.max(cw, Math.round(ss[0]));
                }
                if (!this.children || this.children.length === 0) return cw;
                var rect = this.getBoundingClientRect();
                var s = this.style;
                var bl = (s && (parseFloat(s.borderLeftWidth) || parseFloat(s.borderWidth) || parseFloat(s.border))) || 0;
                if (bl === 0 && this._cachedComputedStyle) {
                    bl = parseFloat(this._cachedComputedStyle.borderLeftWidth) || 0;
                }
                if (bl === 0 && typeof window !== 'undefined' && window.getComputedStyle) {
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
            get scrollHeight() {
                var ch = this.clientHeight;
                if (typeof _getElementScrollSize === 'function' && this._nodeId !== undefined) {
                    var ss = _getElementScrollSize(this._nodeId);
                    if (ss && ss[1] > 0) return Math.max(ch, Math.round(ss[1]));
                }
                if (!this.children || this.children.length === 0) return ch;
                var rect = this.getBoundingClientRect();
                var s = this.style;
                var bt = (s && (parseFloat(s.borderTopWidth) || parseFloat(s.borderWidth) || parseFloat(s.border))) || 0;
                if (bt === 0 && this._cachedComputedStyle) {
                    bt = parseFloat(this._cachedComputedStyle.borderTopWidth) || 0;
                }
                if (bt === 0 && typeof window !== 'undefined' && window.getComputedStyle) {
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
            get scrollTop() { return this._scrollTop || 0; },
            set scrollTop(v) {
                var num = Number(v);
                if (isNaN(num)) num = 0;
                var prev = this._scrollTop || 0;
                var isRoot = (typeof document !== 'undefined') && (this === document.body || this === document.documentElement || this === document.scrollingElement);
                var ch = this.clientHeight || 0;
                var sh = this.scrollHeight || 0;
                var next = Math.max(0, num);
                if (sh > ch && ch > 0) {
                    var cs = (typeof getComputedStyle === 'function') ? getComputedStyle(this) : null;
                    var ov = cs ? cs.overflowY : '';
                    if (ov === 'auto' || ov === 'scroll' || isRoot) {
                        next = Math.min(next, sh - ch);
                    }
                } else if (next > 0 && !isRoot) {
                    var cs2 = (typeof getComputedStyle === 'function') ? getComputedStyle(this) : null;
                    if (cs2 && (cs2.overflowY === 'auto' || cs2.overflowY === 'scroll') && sh <= ch) {
                        next = 0;
                    }
                }
                this._scrollTop = next;
                if (isRoot) {
                    if (typeof window !== 'undefined') window.scrollY = next;
                }
                if (next !== prev) {
                    this.setAttribute('_mango_scroll_top', String(next));
                    if (typeof globalThis._scheduleScrollEvents === 'function') {
                        globalThis._scheduleScrollEvents(this, isRoot, !!this._suppressScrollend);
                    }
                }
            },
            get scrollLeft() { return this._scrollLeft || 0; },
            set scrollLeft(v) {
                var num = Number(v);
                if (isNaN(num)) num = 0;
                var prev = this._scrollLeft || 0;
                var isRoot = (typeof document !== 'undefined') && (this === document.body || this === document.documentElement || this === document.scrollingElement);
                var cw = this.clientWidth || 0;
                var sw = this.scrollWidth || 0;
                var next = num;
                if (next < 0) {
                    var csDir = (typeof getComputedStyle === 'function') ? getComputedStyle(this) : null;
                    if (!csDir || csDir.direction !== 'rtl') next = 0;
                }
                if (sw > cw && cw > 0 && next > 0) {
                    var cs = (typeof getComputedStyle === 'function') ? getComputedStyle(this) : null;
                    var ov = cs ? cs.overflowX : '';
                    if (ov === 'auto' || ov === 'scroll' || isRoot) {
                        next = Math.min(next, sw - cw);
                    }
                } else if (next > 0 && !isRoot) {
                    var cs2 = (typeof getComputedStyle === 'function') ? getComputedStyle(this) : null;
                    if (cs2 && (cs2.overflowX === 'auto' || cs2.overflowX === 'scroll') && sw <= cw) {
                        next = 0;
                    }
                }
                this._scrollLeft = next;
                if (isRoot) {
                    if (typeof window !== 'undefined') window.scrollX = next;
                }
                if (next !== prev) {
                    this.setAttribute('_mango_scroll_left', String(next));
                    if (typeof globalThis._scheduleScrollEvents === 'function') {
                        globalThis._scheduleScrollEvents(this, isRoot, !!this._suppressScrollend);
                    }
                }
            },
            scrollTo: function(x, y) {
                if (typeof x === 'object' && x !== null) {
                    if (x.behavior === 'smooth' && globalThis.Element && globalThis.Element.prototype && globalThis.Element.prototype.scrollTo) {
                        return globalThis.Element.prototype.scrollTo.call(this, x, y);
                    }
                    if (x.left !== undefined) this.scrollLeft = x.left;
                    if (x.top !== undefined) this.scrollTop = x.top;
                } else {
                    if (x !== undefined) this.scrollLeft = x;
                    if (y !== undefined) this.scrollTop = y;
                }
            },
            scrollBy: function(x, y) {
                if (typeof x === 'object' && x !== null) {
                    if (x.behavior === 'smooth' && globalThis.Element && globalThis.Element.prototype && globalThis.Element.prototype.scrollBy) {
                        return globalThis.Element.prototype.scrollBy.call(this, x, y);
                    }
                    if (x.left !== undefined) this.scrollLeft += x.left;
                    if (x.top !== undefined) this.scrollTop += x.top;
                } else {
                    if (x !== undefined) this.scrollLeft += x;
                    if (y !== undefined) this.scrollTop += y;
                }
            },
            scroll: function(x, y) {
                this.scrollTo(x, y);
            },
            scrollIntoView: function(options) {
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
            },
            cloneNode: function(deep) {
                if (this.nodeType === 4 && typeof globalThis._makeCDATASectionNode === 'function') {
                    var cdataDoc = this.ownerDocument || (typeof document !== 'undefined' ? document : null);
                    if (cdataDoc) {
                        return globalThis._makeCDATASectionNode(cdataDoc, (this.data !== undefined ? this.data : this.nodeValue) || '');
                    }
                }
                var cloneId = _cloneNode(this._nodeId, !!deep);
                var cloned = _wrapElement(cloneId);
                if (cloned) {
                    var p = this.prefix || this._prefix;
                    if (p) { cloned._prefix = p; cloned.prefix = p; }
                    var curNs = this.namespaceURI || this._namespaceURI;
                    if (curNs) { cloned._namespaceURI = curNs; cloned.namespaceURI = curNs; }
                    var l = this.localName || this._localName;
                    if (l) { cloned._localName = l; cloned.localName = l; }
                    var q = this._qualifiedName || (p ? (p + ':' + l) : l);
                    if (q) cloned._qualifiedName = q;
                    delete cloned.tagName;
                    delete cloned.nodeName;
                    if (this._isPI) {
                        cloned._isPI = true;
                        cloned._target = this._target;
                        if (globalThis.ProcessingInstruction) Object.setPrototypeOf(cloned, globalThis.ProcessingInstruction.prototype);
                    }
                    if (typeof globalThis !== 'undefined' && globalThis._upgradeTree) {
                        globalThis._upgradeTree(cloned, null, null);
                    }
                }
                return cloned;
            },
            get isConnected() {
                var cur = this;
                var depth = 0;
                while (cur && depth++ < 1000) {
                    if (cur === document || cur.nodeType === 9) return true;
                    if (cur.nodeType === 11 && cur.host) { cur = cur.host; continue; }
                    var p = cur.parentElement || cur.parentNode || cur.host;
                    if (!p || p === cur) break;
                    cur = p;
                }
                return false;
            },
            get ownerDocument() {
                if (this._ownerDocument !== undefined) return this._ownerDocument;
                if (this.nodeType === 9 || this === document) return null;
                return typeof document !== 'undefined' ? document : null;
            },
            set ownerDocument(val) {
                this._ownerDocument = val;
            },
            get polymerController() { return this._polymerController; },
            set polymerController(val) {
                this._polymerController = val;
            },
            // DOM insertion conveniences. `append`/`prepend` accept Node or string.
            _toNode: function(item) {
                if (item !== null && typeof item === 'object' && (item._nodeId !== undefined || item.nodeType !== undefined)) {
                    return item;
                }
                return _wrapElement(_origCTN(String(item)));
            },
            append: function() {
                if (arguments.length === 0) return;
                var nodes = [];
                for (var i = 0; i < arguments.length; i++) nodes.push(this._toNode(arguments[i]));
                if (nodes.length === 1) {
                    this.appendChild(nodes[0]);
                } else {
                    if (typeof _ensurePreInsertionValidity === 'function') {
                        for (var i = 0; i < nodes.length; i++) _ensurePreInsertionValidity(this, nodes[i], null);
                    }
                    var frag = _wrapElement(_createFragment());
                    for (var i = 0; i < nodes.length; i++) frag.appendChild(nodes[i]);
                    this.appendChild(frag);
                }
            },
            prepend: function() {
                if (arguments.length === 0) return;
                var nodes = [];
                for (var i = 0; i < arguments.length; i++) nodes.push(this._toNode(arguments[i]));
                var first = this.firstChild;
                if (nodes.length === 1) {
                    if (first) this.insertBefore(nodes[0], first);
                    else this.appendChild(nodes[0]);
                } else {
                    if (typeof _ensurePreInsertionValidity === 'function') {
                        for (var i = 0; i < nodes.length; i++) _ensurePreInsertionValidity(this, nodes[i], first);
                    }
                    var frag = _wrapElement(_createFragment());
                    for (var i = 0; i < nodes.length; i++) frag.appendChild(nodes[i]);
                    if (first) this.insertBefore(frag, first);
                    else this.appendChild(frag);
                }
            },
            before: function() {
                var parent = this.parentElement || this.parentNode;
                if (!parent || parent === document) {
                    var pId = _getParent(this._nodeId);
                    if (pId === null) return;
                    parent = _wrapElement(pId);
                }
                if (!parent) return;
                var cur = this.previousSibling;
                var viablePrev = null;
                while (cur) {
                    var inArgs = false;
                    for (var i = 0; i < arguments.length; i++) {
                        if (arguments[i] === cur || (cur._nodeId !== undefined && arguments[i] && arguments[i]._nodeId === cur._nodeId)) {
                            inArgs = true;
                            break;
                        }
                    }
                    if (!inArgs) { viablePrev = cur; break; }
                    cur = cur.previousSibling;
                }
                var insertNode;
                if (arguments.length === 1 && arguments[0] && typeof arguments[0] === 'object' && (arguments[0]._nodeId !== undefined || arguments[0].nodeType !== undefined)) {
                    insertNode = arguments[0];
                } else {
                    var frag = _wrapElement(_createFragment());
                    for (var i = 0; i < arguments.length; i++) {
                        frag.appendChild(this._toNode(arguments[i]));
                    }
                    insertNode = frag;
                }
                if (this.parentNode === parent) {
                    parent.insertBefore(insertNode, this);
                } else {
                    var ref = viablePrev ? viablePrev.nextSibling : parent.firstChild;
                    parent.insertBefore(insertNode, ref);
                }
            },
            after: function() {
                var parent = this.parentElement || this.parentNode;
                if (!parent || parent === document) {
                    var pId = _getParent(this._nodeId);
                    if (pId === null) return;
                    parent = _wrapElement(pId);
                }
                if (!parent) return;
                var cur = this.nextSibling;
                var viableNext = null;
                while (cur) {
                    var inArgs = false;
                    for (var i = 0; i < arguments.length; i++) {
                        if (arguments[i] === cur || (cur._nodeId !== undefined && arguments[i] && arguments[i]._nodeId === cur._nodeId)) {
                            inArgs = true;
                            break;
                        }
                    }
                    if (!inArgs) { viableNext = cur; break; }
                    cur = cur.nextSibling;
                }
                var insertNode;
                if (arguments.length === 1 && arguments[0] && typeof arguments[0] === 'object' && (arguments[0]._nodeId !== undefined || arguments[0].nodeType !== undefined)) {
                    insertNode = arguments[0];
                } else {
                    var frag = _wrapElement(_createFragment());
                    for (var i = 0; i < arguments.length; i++) {
                        frag.appendChild(this._toNode(arguments[i]));
                    }
                    insertNode = frag;
                }
                parent.insertBefore(insertNode, viableNext);
            },
            replaceWith: function() {
                var parent = this.parentElement || this.parentNode;
                if (!parent || parent === document) {
                    var pId = _getParent(this._nodeId);
                    if (pId === null) return;
                    parent = _wrapElement(pId);
                }
                if (!parent) return;
                var cur = this.nextSibling;
                var viableNext = null;
                while (cur) {
                    var inArgs = false;
                    for (var i = 0; i < arguments.length; i++) {
                        if (arguments[i] === cur || (cur._nodeId !== undefined && arguments[i] && arguments[i]._nodeId === cur._nodeId)) {
                            inArgs = true;
                            break;
                        }
                    }
                    if (!inArgs) { viableNext = cur; break; }
                    cur = cur.nextSibling;
                }
                var insertNode;
                if (arguments.length === 1 && arguments[0] && typeof arguments[0] === 'object' && (arguments[0]._nodeId !== undefined || arguments[0].nodeType !== undefined)) {
                    insertNode = arguments[0];
                } else {
                    var frag = _wrapElement(_createFragment());
                    for (var i = 0; i < arguments.length; i++) {
                        frag.appendChild(this._toNode(arguments[i]));
                    }
                    insertNode = frag;
                }
                if (this.parentNode === parent) {
                    parent.insertBefore(insertNode, this);
                    if (this.parentNode === parent) {
                        parent.removeChild(this);
                    }
                } else {
                    parent.insertBefore(insertNode, viableNext);
                }
            },
            replaceChildren: function() {
                if (typeof _doReplaceChildren === 'function') {
                    _doReplaceChildren(this, arguments, false);
                } else if (typeof globalThis !== 'undefined' && globalThis._doReplaceChildren) {
                    globalThis._doReplaceChildren(this, arguments, false);
                }
            },
            remove: function() {
                var index = arguments[0];
                var tag = (this.tagName || '').toLowerCase();
                if (tag === 'select' && arguments.length > 0 && typeof index === 'number') {
                    var opts = this.options || [];
                    var opt = opts[index];
                    if (opt) {
                        var pId = _getParent(opt._nodeId);
                        if (pId !== null) {
                            var pObj = _wrapElement(pId);
                            if (pObj && pObj.removeChild) pObj.removeChild(opt);
                            else {
                                _removeChild(pId, opt._nodeId);
                                _invokeDisconnectedCallback(opt);
                            }
                        }
                    }
                    return;
                }
                var p = this.parentElement || this.parentNode || this._parentNode;
                if (p && p.removeChild) {
                    p.removeChild(this);
                    return;
                }
                var parentId = _getParent(this._nodeId);
                if (parentId !== null) {
                    var parentObj = _wrapElement(parentId);
                    if (parentObj && parentObj.removeChild) {
                        parentObj.removeChild(this);
                    } else {
                        _removeChild(parentId, this._nodeId);
                        _invokeDisconnectedCallback(this);
                    }
                }
            },
            dispatchEvent: function(evt) {
                if (arguments.length === 0 || !evt || typeof evt !== 'object') {
                    throw new TypeError("Failed to execute 'dispatchEvent' on 'EventTarget': 1 argument required, but only 0 present.");
                }
                if (evt._dispatchFlag || evt._initialized === false) {
                    var DOMEx = (typeof globalThis !== 'undefined' && globalThis.DOMException) || Error;
                    throw new DOMEx("The event is already being dispatched or is uninitialized.", "InvalidStateError");
                }
                evt._isTrusted = false;
                return _dispatchDOMEvent(this, evt);
            }
        };

        var nt = el.nodeType;
        if (nt !== 1) {
            delete el.data;
            delete el.hasAttributes; delete el.attributes; delete el.getAttributeNames;
            delete el.getAttribute; delete el.setAttribute; delete el.removeAttribute;
            delete el.hasAttribute; delete el.toggleAttribute; delete el.prefix; delete el.localName; delete el.namespaceURI;
        }
        _storeWrapper(nodeId, el);
        _ensureWrapperPrototype(el);
        if (typeof _registerWrapperProto === 'function') {
            _registerWrapperProto(nodeId, el);
        }
        return el;
    }

