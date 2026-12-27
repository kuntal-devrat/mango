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
            configurable: true
        },
        clientTop: {
            get: function() {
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
            configurable: true
        },
        clientLeft: {
            get: function() {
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
            configurable: true
        },
        scrollWidth: {
            get: function() {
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
            configurable: true
        },
        scrollHeight: {
            get: function() {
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
            configurable: true
        },
        scrollTop: {
            get: function() { return this._scrollTop || 0; },
            set: function(v) {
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
            configurable: true
        },
        scrollLeft: {
            get: function() { return this._scrollLeft || 0; },
            set: function(v) {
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
            configurable: true
        },
        onscrollend: {
            get: function() { return this._onscrollend !== undefined ? this._onscrollend : null; },
            set: function(fn) { this._onscrollend = (typeof fn === 'function') ? fn : null; },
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
        },
        inert: {
            get: function() { return Boolean(this.hasAttribute && this.hasAttribute('inert')); },
            set: function(val) {
                if (val) { if (this.setAttribute) this.setAttribute('inert', ''); }
                else { if (this.removeAttribute) this.removeAttribute('inert'); }
            },
            configurable: true
        },
        hidden: {
            get: function() { return Boolean(this.hasAttribute && this.hasAttribute('hidden')); },
            set: function(val) {
                if (val) { if (this.setAttribute) this.setAttribute('hidden', ''); }
                else { if (this.removeAttribute) this.removeAttribute('hidden'); }
            },
            configurable: true
        }
    });

    if (globalThis.Element && globalThis.Element.prototype && globalThis.HTMLElement && globalThis.HTMLElement.prototype) {
        ['clientWidth', 'clientHeight', 'clientTop', 'clientLeft', 'scrollWidth', 'scrollHeight'].forEach(function(prop) {
            if (!Object.getOwnPropertyDescriptor(globalThis.Element.prototype, prop)) {
                var desc = Object.getOwnPropertyDescriptor(globalThis.HTMLElement.prototype, prop);
                if (desc) Object.defineProperty(globalThis.Element.prototype, prop, desc);
            }
        });
    }

    globalThis.SVGElement    = function() {};
    globalThis.SVGElement.prototype = Object.create(globalThis.Element.prototype);
    globalThis.SVGSVGElement = function() {};
    globalThis.SVGSVGElement.prototype = Object.create(globalThis.SVGElement.prototype);
    globalThis.SVGSVGElement.prototype.createSVGPoint = function() { return { x:0, y:0, matrixTransform: function() { return this; } }; };
    globalThis.SVGSVGElement.prototype.getScreenCTM   = function() { return { a:1, b:0, c:0, d:1, e:0, f:0, inverse: function() { return this; } }; };
    ['SVGUseElement','SVGGElement','SVGPathElement','SVGCircleElement','SVGRectElement','SVGGraphicsElement','SVGAElement'].forEach(function(s) {
        globalThis[s] = function() {}; globalThis[s].prototype = Object.create(globalThis.SVGElement.prototype);
    });
    globalThis.MathMLElement = function() {};
    globalThis.MathMLElement.prototype = Object.create(globalThis.Element.prototype);
    globalThis.MathMLElement.prototype.constructor = globalThis.MathMLElement;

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

