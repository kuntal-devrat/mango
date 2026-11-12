    // ── 8. Window EventTarget ─────────────────────────────────────────────────
    // EventTarget methods are inherited from Window.prototype -> EventTarget.prototype per WebIDL.

    // ── 9. Timers with closure preservation ──────────────────────────────────
    var _timerCallbacks = {};
    var _timerNextId = 1;
    globalThis._mangoRunTimer = function(id) {
        var item = _timerCallbacks[id];
        if (!item) return;
        try {
            if (typeof item.fn === 'function') item.fn.apply(globalThis, item.args || []);
            else if (typeof item.fn === 'string') (0, eval)(item.fn);
        } catch(e) {
            if (typeof console !== 'undefined' && console.warn) {
                console.warn("[_mangoRunTimer error]:", (e && e.stack) ? e.stack : e);
            }
        }
        if (!item.repeat) delete _timerCallbacks[id];
    };
    globalThis.setTimeout = function(fn, delay) {
        var args = Array.prototype.slice.call(arguments, 2);
        var id = _timerNextId++;
        _timerCallbacks[id] = { fn: fn, repeat: false, args: args };
        if (typeof _mangoScheduleTimer === 'function' && _mangoScheduleTimer(id, Number(delay) || 0, false) === false) {
            delete _timerCallbacks[id];
        }
        return id;
    };
    globalThis.setInterval = function(fn, delay) {
        var args = Array.prototype.slice.call(arguments, 2);
        var id = _timerNextId++;
        _timerCallbacks[id] = { fn: fn, repeat: true, args: args };
        if (typeof _mangoScheduleTimer === 'function' && _mangoScheduleTimer(id, Number(delay) || 0, true) === false) {
            delete _timerCallbacks[id];
        }
        return id;
    };
    globalThis.clearTimeout = function(id) {
        var numId = Number(id) || 0;
        delete _timerCallbacks[numId];
        if (typeof _mangoCancelTimer === 'function') _mangoCancelTimer(numId);
    };
    globalThis.clearInterval = globalThis.clearTimeout;

    // ── 10. requestAnimationFrame ─────────────────────────────────────────────
    var _rafCallbacks = new Map();
    var _rafNextId = 1;
    globalThis.requestAnimationFrame = function(cb) {
        if (typeof cb !== 'function') throw new TypeError("requestAnimationFrame callback must be a function");
        var id = _rafNextId++;
        _rafCallbacks.set(id, cb);
        if (typeof _mangoNotifyRafQueued === 'function') {
            _mangoNotifyRafQueued();
        }
        return id;
    };
    globalThis.cancelAnimationFrame = function(id) {
        var numId = Number(id) || 0;
        _rafCallbacks.delete(numId);
    };
    globalThis._mangoRunAnimationFrames = function(now) {
        var ts = Number(now);
        if (!Number.isFinite(ts) || ts <= 0) {
            ts = (typeof performance !== 'undefined' && typeof performance.now === 'function')
                ? performance.now()
                : Date.now();
        }

        // 1. Advance running Web Animations (WAAPI)
        var animRan = 0;
        if (typeof globalThis._tickWebAnimations === 'function') {
            try {
                animRan = globalThis._tickWebAnimations(ts) || 0;
            } catch(e) {
                if (typeof console !== 'undefined' && console.warn) {
                    console.warn("[_tickWebAnimations error]:", (e && e.stack) ? e.stack : e);
                }
            }
        }

        // 2. Dispatch pending requestAnimationFrame callbacks
        if (_rafCallbacks.size === 0) return animRan;
        var current = Array.from(_rafCallbacks.entries());
        _rafCallbacks.clear();
        for (var i = 0; i < current.length; i++) {
            var fn = current[i][1];
            try {
                fn(ts);
            } catch(e) {
                if (typeof console !== 'undefined' && console.warn) {
                    console.warn("[requestAnimationFrame error]:", (e && e.stack) ? e.stack : e);
                }
            }
        }
        return current.length + animRan;
    };
    globalThis.requestIdleCallback = function(cb, opts) {
        return globalThis.setTimeout(function() {
            var start = Date.now();
            try {
                if (typeof cb === 'function') {
                    cb({
                        didTimeout: false,
                        timeRemaining: function() { return Math.max(0, 50 - (Date.now() - start)); }
                    });
                }
            } catch(e) {}
        }, 1);
    };
    globalThis.cancelIdleCallback = globalThis.clearTimeout;

    // ── 11. matchMedia & MediaQueryList ───────────────────────────────────────
    function MediaQueryListEvent(type, eventInitDict) {
        if (typeof Event === 'function') {
            Event.call(this, type, eventInitDict);
        } else {
            this.type = String(type);
        }
        this.media = (eventInitDict && eventInitDict.media) || '';
        this.matches = !!(eventInitDict && eventInitDict.matches);
    }
    if (typeof Event === 'function') {
        MediaQueryListEvent.prototype = Object.create(Event.prototype);
        MediaQueryListEvent.prototype.constructor = MediaQueryListEvent;
    }
    MediaQueryListEvent.prototype[Symbol.toStringTag] = 'MediaQueryListEvent';
    globalThis.MediaQueryListEvent = MediaQueryListEvent;
    if (globalThis.window) globalThis.window.MediaQueryListEvent = MediaQueryListEvent;

    function MediaQueryList(query, matches) {
        this.media = String(query || '');
        this._matches = !!matches;
        this.onchange = null;
        this._listeners = [];
    }
    MediaQueryList.prototype = Object.create((typeof EventTarget !== 'undefined' ? EventTarget.prototype : Object.prototype));
    MediaQueryList.prototype.constructor = MediaQueryList;
    MediaQueryList.prototype[Symbol.toStringTag] = 'MediaQueryList';
    Object.defineProperty(MediaQueryList.prototype, 'matches', {
        get: function() { return this._matches; },
        enumerable: true,
        configurable: true
    });
    MediaQueryList.prototype.addListener = function(fn) {
        this.addEventListener('change', fn);
    };
    MediaQueryList.prototype.removeListener = function(fn) {
        this.removeEventListener('change', fn);
    };
    MediaQueryList.prototype.addEventListener = function(type, fn) {
        if (typeof fn === 'function') {
            if (!this._listeners.some(function(l) { return l.type === type && l.fn === fn; })) {
                this._listeners.push({ type: type, fn: fn });
            }
        }
    };
    MediaQueryList.prototype.removeEventListener = function(type, fn) {
        this._listeners = this._listeners.filter(function(l) { return !(l.type === type && l.fn === fn); });
    };
    MediaQueryList.prototype.dispatchEvent = function(evt) {
        var t = (evt && evt.type) || 'change';
        if (t === 'change' && typeof this.onchange === 'function') {
            try { this.onchange.call(this, evt); } catch(e) {}
        }
        for (var i = 0; i < this._listeners.length; i++) {
            if (this._listeners[i].type === t) {
                try { this._listeners[i].fn.call(this, evt); } catch(e) {}
            }
        }
        return true;
    };
    globalThis.MediaQueryList = MediaQueryList;
    if (globalThis.window) globalThis.window.MediaQueryList = MediaQueryList;

    function _evaluateMediaQuery(qs, curW, curH) {
        qs = qs.trim();
        if (!qs || qs === 'all') return true;

        var orParts = qs.split(',');
        if (orParts.length > 1) {
            for (var p = 0; p < orParts.length; p++) {
                if (_evaluateMediaQuery(orParts[p], curW, curH)) return true;
            }
            return false;
        }

        var isNot = false;
        if (/^\s*not\s+/i.test(qs)) {
            isNot = true;
            qs = qs.replace(/^\s*not\s+/i, '');
        }
        qs = qs.replace(/^\s*only\s+/i, '');

        var parseLen = function(m) {
            if (!m) return null;
            var val = parseFloat(m[1]) || 0;
            var unit = (m[2] || 'px').toLowerCase();
            return (unit === 'rem' || unit === 'em') ? val * 16 : val;
        };

        var match = true;
        var andParts = qs.split(/\s+and\s+/i);
        for (var i = 0; i < andParts.length; i++) {
            var part = andParts[i].trim();
            if (!part) continue;

            var lowPart = part.toLowerCase();
            if (lowPart === 'screen' || lowPart === 'all') continue;
            if (lowPart === 'print' || lowPart === 'speech') { match = false; break; }

            if (part.startsWith('(') && part.endsWith(')')) {
                part = part.slice(1, -1).trim();
            }

            var rangeW = part.match(/^width\s*([<>]=?)\s*(\d+(?:\.\d+)?)\s*(px|rem|em)?$/i);
            if (rangeW) {
                var op = rangeW[1];
                var val = parseLen([null, rangeW[2], rangeW[3]]);
                if (op === '>=' && !(curW >= val)) { match = false; break; }
                if (op === '<=' && !(curW <= val)) { match = false; break; }
                if (op === '>' && !(curW > val)) { match = false; break; }
                if (op === '<' && !(curW < val)) { match = false; break; }
                continue;
            }

            var rangeH = part.match(/^height\s*([<>]=?)\s*(\d+(?:\.\d+)?)\s*(px|rem|em)?$/i);
            if (rangeH) {
                var opH = rangeH[1];
                var valH = parseLen([null, rangeH[2], rangeH[3]]);
                if (opH === '>=' && !(curH >= valH)) { match = false; break; }
                if (opH === '<=' && !(curH <= valH)) { match = false; break; }
                if (opH === '>' && !(curH > valH)) { match = false; break; }
                if (opH === '<' && !(curH < valH)) { match = false; break; }
                continue;
            }

            var minW = parseLen(part.match(/min-width:\s*(\d+(?:\.\d+)?)\s*(px|rem|em)?/i));
            if (minW !== null) { if (curW < minW) { match = false; break; } continue; }
            var maxW = parseLen(part.match(/max-width:\s*(\d+(?:\.\d+)?)\s*(px|rem|em)?/i));
            if (maxW !== null) { if (curW > maxW) { match = false; break; } continue; }
            var minH = parseLen(part.match(/min-height:\s*(\d+(?:\.\d+)?)\s*(px|rem|em)?/i));
            if (minH !== null) { if (curH < minH) { match = false; break; } continue; }
            var maxH = parseLen(part.match(/max-height:\s*(\d+(?:\.\d+)?)\s*(px|rem|em)?/i));
            if (maxH !== null) { if (curH > maxH) { match = false; break; } continue; }

            var matchMap = {
                "prefers-color-scheme: light": true,
                "prefers-color-scheme: dark": false,
                "prefers-reduced-motion: no-preference": true,
                "prefers-reduced-motion: reduce": false,
                "hover: hover": true,
                "hover: none": false,
                "pointer: fine": true,
                "pointer: coarse": false,
                "pointer: none": false,
                "orientation: landscape": curW >= curH,
                "orientation: portrait": curW < curH,
                "display-mode: browser": true,
                "display-mode: standalone": false,
                "color": true,
                "monochrome": false
            };

            var normalizedPart = part.toLowerCase();
            if (normalizedPart in matchMap) {
                if (!matchMap[normalizedPart]) { match = false; break; }
                continue;
            }
        }

        return isNot ? !match : match;
    }

    globalThis.matchMedia = function(q) {
        var qs = String(q || "");
        var curW = (typeof window !== 'undefined' && window.innerWidth) || globalThis.innerWidth || 800;
        var curH = (typeof window !== 'undefined' && window.innerHeight) || globalThis.innerHeight || 600;
        var matched = _evaluateMediaQuery(qs, curW, curH);
        return new MediaQueryList(qs, matched);
    };
    if (globalThis.window) {
        globalThis.window.matchMedia = globalThis.matchMedia;
    }

    // ── 12. getComputedStyle & CSSStyleDeclaration ────────────────────────────
    function CSSStyleDeclaration(el) {
        this._el = el || null;
    }
    var WEBKIT_ALIASES = {
        '-webkit-align-content': 'align-content',
        '-webkit-align-items': 'align-items',
        '-webkit-align-self': 'align-self',
        '-webkit-flex': 'flex',
        '-webkit-flex-basis': 'flex-basis',
        '-webkit-flex-direction': 'flex-direction',
        '-webkit-flex-flow': 'flex-flow',
        '-webkit-flex-grow': 'flex-grow',
        '-webkit-flex-shrink': 'flex-shrink',
        '-webkit-flex-wrap': 'flex-wrap',
        '-webkit-justify-content': 'justify-content',
        '-webkit-order': 'order'
    };

    var SHORTHAND_EXPANSIONS = {
        'border': [
            'border-top', 'border-right', 'border-bottom', 'border-left',
            'border-color', 'border-top-color', 'border-right-color', 'border-bottom-color', 'border-left-color',
            'border-style', 'border-top-style', 'border-right-style', 'border-bottom-style', 'border-left-style',
            'border-width', 'border-top-width', 'border-right-width', 'border-bottom-width', 'border-left-width',
            'border-image', 'border-image-source', 'border-image-slice', 'border-image-width', 'border-image-outset', 'border-image-repeat'
        ],
        'border-top': ['border-top-width', 'border-top-style', 'border-top-color'],
        'border-right': ['border-right-width', 'border-right-style', 'border-right-color'],
        'border-bottom': ['border-bottom-width', 'border-bottom-style', 'border-bottom-color'],
        'border-left': ['border-left-width', 'border-left-style', 'border-left-color'],
        'border-color': ['border-top-color', 'border-right-color', 'border-bottom-color', 'border-left-color'],
        'border-style': ['border-top-style', 'border-right-style', 'border-bottom-style', 'border-left-style'],
        'border-width': ['border-top-width', 'border-right-width', 'border-bottom-width', 'border-left-width'],
        'border-radius': ['border-top-left-radius', 'border-top-right-radius', 'border-bottom-right-radius', 'border-bottom-left-radius'],
        'margin': ['margin-top', 'margin-right', 'margin-bottom', 'margin-left'],
        'padding': ['padding-top', 'padding-right', 'padding-bottom', 'padding-left'],
        'outline': ['outline-color', 'outline-style', 'outline-width'],
        'overflow': ['overflow-x', 'overflow-y'],
        'background': [
            'background-color', 'background-image', 'background-repeat',
            'background-attachment', 'background-position', 'background-size',
            'background-origin', 'background-clip'
        ],
        'flex': ['flex-grow', 'flex-shrink', 'flex-basis'],
        'flex-flow': ['flex-direction', 'flex-wrap'],
        'place-content': ['align-content', 'justify-content'],
        'place-items': ['align-items', 'justify-items'],
        'place-self': ['align-self', 'justify-self'],
        'gap': ['row-gap', 'column-gap']
    };

    var CSS_WIDE_KEYWORDS = {
        'initial': true,
        'inherit': true,
        'unset': true,
        'revert': true,
        'revert-layer': true
    };

    CSSStyleDeclaration.prototype.getPropertyValue = function(prop) {
        if (this._isComputed && this._el) {
            var curVer = globalThis._domMutationVersion || 0;
            if (this._lastMutationVersion !== curVer) {
                _computeForElement(this, this._el, this._pseudo);
                this._lastMutationVersion = curVer;
            }
        }
        var raw = String(prop || '').trim();
        if (!raw) return "";
        if (raw.startsWith('--')) {
            if (this._props && this._props[raw] !== undefined) return String(this._props[raw]);
            if (Object.prototype.hasOwnProperty.call(this, raw)) return String(this[raw]);
            return "";
        }
        var p = raw.replace(/([a-z0-9])([A-Z])/g, '$1-$2').toLowerCase();
        p = WEBKIT_ALIASES[p] || p;
        var camel = p.replace(/-([a-z])/g, function(g) { return g[1].toUpperCase(); });
        if (p === 'animation-name' && this._props && this._props['animation'] === 'none' && this._props['animation-name'] === undefined) return 'none';
        if (p === 'place-self' && this._props && this._props['place-self'] !== undefined) return String(this._props['place-self']);
        if (this._props && this._props[p] !== undefined) return String(this._props[p]);
        if (this._props && this._props[camel] !== undefined) return String(this._props[camel]);
        if (Object.prototype.hasOwnProperty.call(this, p)) return String(this[p]);
        if (Object.prototype.hasOwnProperty.call(this, camel)) return String(this[camel]);
        return "";
    };
    CSSStyleDeclaration.prototype.getPropertyPriority = function(prop) {
        return "";
    };
    CSSStyleDeclaration.prototype.setProperty = function(prop, val, prio) {
        if (!this._props) this._props = {};
        var p = String(prop || '').trim().toLowerCase();
        p = WEBKIT_ALIASES[p] || p;
        var sVal = String(val);
        this._props[p] = sVal;
        var camel = p.replace(/-([a-z])/g, function(g) { return g[1].toUpperCase(); });
        this._props[camel] = sVal;
        if (p === 'animation' && String(val).trim() === 'none') {
            this._props['animation-name'] = 'none';
        }
        if (p === 'place-self') {
            var parts = String(val).trim().split(/\s+/);
            this._props['align-self'] = parts[0];
            this._props['justify-self'] = parts[1] || parts[0];
        }
        var valTrimLower = sVal.trim().toLowerCase();
        if (CSS_WIDE_KEYWORDS[valTrimLower]) {
            var subs = SHORTHAND_EXPANSIONS[p];
            if (subs) {
                for (var si = 0; si < subs.length; si++) {
                    var subProp = subs[si];
                    this._props[subProp] = sVal;
                    var subCamel = subProp.replace(/-([a-z])/g, function(g) { return g[1].toUpperCase(); });
                    this._props[subCamel] = sVal;
                }
            }
        }
        if (this._rule && typeof this._rule._notifyMutate === 'function') {
            this._rule._notifyMutate();
        } else {
            globalThis._domMutationVersion = (globalThis._domMutationVersion || 0) + 1;
        }
    };
    CSSStyleDeclaration.prototype.removeProperty = function(prop) {
        if (!this._props) this._props = {};
        var p = String(prop || '').trim().toLowerCase();
        p = WEBKIT_ALIASES[p] || p;
        var prev = this._props[p];
        delete this._props[p];
        var camel = p.replace(/-([a-z])/g, function(g) { return g[1].toUpperCase(); });
        delete this._props[camel];
        if (this._rule && typeof this._rule._notifyMutate === 'function') {
            this._rule._notifyMutate();
        } else {
            globalThis._domMutationVersion = (globalThis._domMutationVersion || 0) + 1;
        }
        return prev || "";
    };
    Object.defineProperty(CSSStyleDeclaration.prototype, 'cssText', {
        get: function() {
            var parts = [];
            var props = this._props || {};
            for (var k in props) {
                if (Object.prototype.hasOwnProperty.call(props, k) && props[k] !== undefined && props[k] !== "") {
                    parts.push(k + ': ' + props[k] + ';');
                }
            }
            return parts.join(' ');
        },
        set: function(val) {
            if (this._props) {
                var keys = Object.keys(this._props);
                for (var k = 0; k < keys.length; k++) {
                    if (typeof this.removeProperty === 'function') {
                        this.removeProperty(keys[k]);
                    } else {
                        delete this._props[keys[k]];
                    }
                }
            } else {
                this._props = {};
            }
            var decls = String(val || '').split(';');
            for (var i = 0; i < decls.length; i++) {
                var d = decls[i].trim();
                if (!d) continue;
                var colon = d.indexOf(':');
                if (colon !== -1) {
                    var p = d.slice(0, colon).trim();
                    var v = d.slice(colon + 1).trim();
                    if (typeof this.setProperty === 'function') {
                        this.setProperty(p, v);
                    } else {
                        var normP = String(p || '').trim().toLowerCase();
                        normP = WEBKIT_ALIASES[normP] || normP;
                        this._props[normP] = v;
                        var camel = normP.replace(/-([a-z])/g, function(g) { return g[1].toUpperCase(); });
                        this._props[camel] = v;
                    }
                }
            }
            if (this._rule && typeof this._rule._notifyMutate === 'function') {
                this._rule._notifyMutate();
            } else {
                globalThis._domMutationVersion = (globalThis._domMutationVersion || 0) + 1;
            }
        },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(CSSStyleDeclaration.prototype, 'cssFloat', {
        get: function() {
            return this.getPropertyValue('float');
        },
        set: function(val) {
            this.setProperty('float', val);
        },
        configurable: true,
        enumerable: true
    });
    CSSStyleDeclaration.prototype.item = function(index) {
        if (this._isComputed && this._el) {
            var curVer = globalThis._domMutationVersion || 0;
            if (this._lastMutationVersion !== curVer) {
                _computeForElement(this, this._el, this._pseudo);
                this._lastMutationVersion = curVer;
            }
        }
        var i = Number(index);
        return (i >= 0 && i < this.length) ? this[i] : "";
    };
    CSSStyleDeclaration.prototype[Symbol.iterator] = function() {
        if (this._isComputed && this._el) {
            var curVer = globalThis._domMutationVersion || 0;
            if (this._lastMutationVersion !== curVer) {
                _computeForElement(this, this._el, this._pseudo);
                this._lastMutationVersion = curVer;
            }
        }
        var self = this;
        var idx = 0;
        return {
            next: function() {
                if (idx < self.length) {
                    return { value: self[idx++], done: false };
                } else {
                    return { value: undefined, done: true };
                }
            }
        };
    };
    CSSStyleDeclaration.prototype[Symbol.toStringTag] = 'CSSStyleDeclaration';
    var _CSS_PROPS_LIST = (typeof globalThis._CSS_PROPERTIES !== 'undefined') ? globalThis._CSS_PROPERTIES : [
        "opacity", "transform", "transition", "transition-behavior", "animation", "width", "height", "display", "position",
        "top", "right", "bottom", "left", "z-index", "visibility", "color", "background", "background-color",
        "margin", "margin-top", "margin-right", "margin-bottom", "margin-left",
        "padding", "padding-top", "padding-right", "padding-bottom", "padding-left",
        "border", "border-radius", "font-size", "font-family", "font-weight", "line-height",
        "flex", "flex-direction", "justify-content", "align-items", "gap", "overflow", "box-sizing"
    ];
    for (var _cpi = 0; _cpi < _CSS_PROPS_LIST.length; _cpi++) {
        (function(kebab) {
            var camel = kebab.replace(/-([a-z])/g, function(g) { return g[1].toUpperCase(); });
            if (!(camel in CSSStyleDeclaration.prototype)) {
                Object.defineProperty(CSSStyleDeclaration.prototype, camel, {
                    get: function() { return this.getPropertyValue(kebab); },
                    set: function(val) { this.setProperty(kebab, val); },
                    enumerable: true,
                    configurable: true
                });
            }
            if (camel !== kebab && !(kebab in CSSStyleDeclaration.prototype)) {
                Object.defineProperty(CSSStyleDeclaration.prototype, kebab, {
                    get: function() { return this.getPropertyValue(kebab); },
                    set: function(val) { this.setProperty(kebab, val); },
                    enumerable: false,
                    configurable: true
                });
            }
        })(_CSS_PROPS_LIST[_cpi]);
    }
    globalThis.CSSStyleDeclaration = CSSStyleDeclaration;

    function _computeForElement(cs, el, pseudo) {
        if (!el) return;
        var s = el.style ? el.style : {};
        var vw = 1280, vh = 900;
        var win = (el.ownerDocument && el.ownerDocument.defaultView) || (typeof window !== 'undefined' ? window : globalThis);
        if (win && win.frameElement) {
            var fe = win.frameElement;
            var styleAttr = fe.getAttribute ? fe.getAttribute('style') : null;
            var wStr = '', hStr = '';
            if (styleAttr) {
                var wMatch = /(?:^|;)\s*width\s*:\s*([^;]+)/i.exec(styleAttr);
                if (wMatch) wStr = wMatch[1].trim();
                var hMatch = /(?:^|;)\s*height\s*:\s*([^;]+)/i.exec(styleAttr);
                if (hMatch) hStr = hMatch[1].trim();
            }
            if (!wStr && styleAttr !== null && fe.style) wStr = fe.style.width || '';
            if (!hStr && styleAttr !== null && fe.style) hStr = fe.style.height || '';
            if (!wStr && fe.getAttribute && fe.hasAttribute && fe.hasAttribute('width')) wStr = fe.getAttribute('width') || '';
            if (!hStr && fe.getAttribute && fe.hasAttribute && fe.hasAttribute('height')) hStr = fe.getAttribute('height') || '';
            var pw = parseFloat(wStr);
            var ph = parseFloat(hStr);
            vw = isNaN(pw) ? 0 : pw;
            vh = isNaN(ph) ? 0 : ph;
        }
        var getComputedStyleFn = (typeof _getComputedStyle === 'function') ? _getComputedStyle : (typeof globalThis !== 'undefined' ? globalThis._getComputedStyle : null);
        var backendProps = (el._nodeId !== undefined && typeof getComputedStyleFn === 'function')
            ? getComputedStyleFn(el._nodeId, vw, vh)
            : null;

        var rect = (typeof el.getBoundingClientRect === 'function') ? el.getBoundingClientRect() : null;
        var widthStr = (backendProps && backendProps.width) ? backendProps.width : ((rect && rect.width > 0) ? (rect.width + 'px') : (s.width || '0px'));
        var heightStr = (backendProps && backendProps.height) ? backendProps.height : ((rect && rect.height > 0) ? (rect.height + 'px') : (s.height || '0px'));

        var tag = el.tagName ? el.tagName.toUpperCase() : '';
        var defaultDisplay = 'block';
        if (tag === 'SPAN' || tag === 'A' || tag === 'B' || tag === 'I' || tag === 'EM' || tag === 'STRONG' || tag === 'LABEL') {
            defaultDisplay = 'inline';
        } else if (tag === 'BUTTON' || tag === 'INPUT' || tag === 'SELECT' || tag === 'TEXTAREA' || tag === 'IMG') {
            defaultDisplay = 'inline-block';
        } else if (tag === 'TABLE') {
            defaultDisplay = 'table';
        } else if (tag === 'TR') {
            defaultDisplay = 'table-row';
        } else if (tag === 'TD' || tag === 'TH') {
            defaultDisplay = 'table-cell';
        } else if (tag === 'LI') {
            defaultDisplay = 'list-item';
        }

        var pRect = null;
        var usedMarginTop = (backendProps && (backendProps['margin-top'] || backendProps.marginTop));
        var usedMarginRight = (backendProps && (backendProps['margin-right'] || backendProps.marginRight));
        var usedMarginBottom = (backendProps && (backendProps['margin-bottom'] || backendProps.marginBottom));
        var usedMarginLeft = (backendProps && (backendProps['margin-left'] || backendProps.marginLeft));

        if ((!usedMarginTop || usedMarginTop === 'auto' || !usedMarginLeft || usedMarginLeft === 'auto' || !usedMarginRight || usedMarginRight === 'auto' || !usedMarginBottom || usedMarginBottom === 'auto') && el.parentElement && typeof el.parentElement.getBoundingClientRect === 'function') {
            pRect = el.parentElement.getBoundingClientRect();
        }

        if ((!usedMarginTop || usedMarginTop === 'auto') && rect && pRect) {
            usedMarginTop = Math.max(0, Math.round(rect.top - pRect.top)) + 'px';
        }
        if ((!usedMarginLeft || usedMarginLeft === 'auto') && rect && pRect) {
            usedMarginLeft = Math.max(0, Math.round(rect.left - pRect.left)) + 'px';
        }
        if ((!usedMarginRight || usedMarginRight === 'auto') && rect && pRect) {
            usedMarginRight = Math.max(0, Math.round(pRect.right - rect.right)) + 'px';
        }
        if ((!usedMarginBottom || usedMarginBottom === 'auto') && rect && pRect) {
            usedMarginBottom = Math.max(0, Math.round(pRect.bottom - rect.bottom)) + 'px';
        }

        var isTopLayer = (el.hasAttribute && (el.getAttribute('data-mango-modal') === 'true' || el.hasAttribute('data-mango-modal')));
        var computedPosition = (backendProps && backendProps.position) || s.position || 'static';
        if (isTopLayer && computedPosition !== 'fixed') {
            computedPosition = 'absolute';
        }

        function serialize4Box(t, r, b, l) {
            if (t === r && r === b && b === l) return t;
            if (t === b && r === l) return t + ' ' + r;
            if (r === l) return t + ' ' + r + ' ' + b;
            return t + ' ' + r + ' ' + b + ' ' + l;
        }

        var curMt = (backendProps && (backendProps['margin-top'] || backendProps.marginTop)) || usedMarginTop || s.marginTop || s.margin || '0px';
        var curMr = (backendProps && (backendProps['margin-right'] || backendProps.marginRight)) || usedMarginRight || s.marginRight || s.margin || '0px';
        var curMb = (backendProps && (backendProps['margin-bottom'] || backendProps.marginBottom)) || usedMarginBottom || s.marginBottom || s.margin || '0px';
        var curMl = (backendProps && (backendProps['margin-left'] || backendProps.marginLeft)) || usedMarginLeft || s.marginLeft || s.margin || '0px';
        var resolvedMargin = (backendProps && backendProps.margin) || serialize4Box(curMt, curMr, curMb, curMl);

        var curPt = (backendProps && (backendProps['padding-top'] || backendProps.paddingTop)) || s.paddingTop || s.padding || '0px';
        var curPr = (backendProps && (backendProps['padding-right'] || backendProps.paddingRight)) || s.paddingRight || s.padding || '0px';
        var curPb = (backendProps && (backendProps['padding-bottom'] || backendProps.paddingBottom)) || s.paddingBottom || s.padding || '0px';
        var curPl = (backendProps && (backendProps['padding-left'] || backendProps.paddingLeft)) || s.paddingLeft || s.padding || '0px';
        var resolvedPadding = (backendProps && backendProps.padding) || serialize4Box(curPt, curPr, curPb, curPl);

        var props = {
            display:          (backendProps && backendProps.display) || s.display          || defaultDisplay,
            visibility:       (backendProps && backendProps.visibility) || s.visibility       || 'visible',
            opacity:          (backendProps && backendProps.opacity) || s.opacity          || '1',
            width:            widthStr,
            height:           heightStr,
            color:            (backendProps && backendProps.color) || s.color            || 'rgb(0, 0, 0)',
            backgroundColor:  (backendProps && (backendProps['background-color'] || backendProps.backgroundColor)) || s.backgroundColor  || 'rgba(0, 0, 0, 0)',
            fontSize:         (backendProps && (backendProps['font-size'] || backendProps.fontSize)) || s.fontSize         || '16px',
            fontFamily:       (backendProps && (backendProps['font-family'] || backendProps.fontFamily)) || s.fontFamily       || 'sans-serif',
            fontWeight:       (backendProps && (backendProps['font-weight'] || backendProps.fontWeight)) || s.fontWeight       || 'normal',
            lineHeight:       (backendProps && (backendProps['line-height'] || backendProps.lineHeight)) || s.lineHeight       || 'normal',
            position:         computedPosition,
            top:              s.top              || 'auto',
            left:             s.left             || 'auto',
            right:            s.right            || 'auto',
            bottom:           s.bottom           || 'auto',
            margin:           resolvedMargin,
            marginTop:        curMt,
            marginRight:      curMr,
            marginBottom:     curMb,
            marginLeft:       curMl,
            padding:          resolvedPadding,
            paddingTop:       curPt,
            paddingRight:     curPr,
            paddingBottom:    curPb,
            paddingLeft:      curPl,
            border:           s.border           || '0px none rgb(0, 0, 0)',
            borderWidth:      (backendProps && (backendProps['border-width'] || backendProps.borderWidth || backendProps['border-top-width'])) || s.borderWidth || '0px',
            borderTopWidth:   s.borderTopWidth   || s.borderWidth || '0px',
            borderRightWidth: s.borderRightWidth || s.borderWidth || '0px',
            borderBottomWidth:s.borderBottomWidth|| s.borderWidth || '0px',
            borderLeftWidth:  s.borderLeftWidth  || s.borderWidth || '0px',
            borderStyle:      (backendProps && (backendProps['border-style'] || backendProps.borderStyle || backendProps['border-top-style'])) || s.borderStyle || 'none',
            borderColor:      (backendProps && (backendProps['border-color'] || backendProps.borderColor || backendProps['border-top-color'])) || s.borderColor || 'rgb(0, 0, 0)',
            boxSizing:        (backendProps && (backendProps['box-sizing'] || backendProps.boxSizing)) || s.boxSizing        || 'content-box',
            transform:        s.transform        || 'none',
            transition:       s.transition       || 'none',
            overflow:         s.overflow         || 'visible',
            overflowX:        s.overflowX        || s.overflow || 'visible',
            overflowY:        s.overflowY        || s.overflow || 'visible',
            zIndex:           (backendProps && (backendProps['z-index'] || backendProps.zIndex)) || s.zIndex || 'auto',
            flexDirection:    s.flexDirection    || 'row',
            alignItems:       s.alignItems       || 'stretch',
            justifyContent:   s.justifyContent   || 'flex-start',
            cursor:           (backendProps && (backendProps.cursor || backendProps['cursor'])) || s.cursor || 'auto',
            textTransform:    (backendProps && (backendProps['text-transform'] || backendProps.textTransform)) || s.textTransform || 'none',
            whiteSpace:       (backendProps && (backendProps['white-space'] || backendProps.whiteSpace)) || s.whiteSpace || 'normal',
            overlay:          (el._overlayTransition === 'in') ? 'none' : ((el.hasAttribute && (el.hasAttribute('data-mango-popover-open') || el.hasAttribute(':popover-open') || (el.tagName === 'DIALOG' && el.hasAttribute('open')) || el._overlayTransition === 'out')) ? 'auto' : 'none')
        };

        if (backendProps) {
            for (var bp in backendProps) {
                if (Object.prototype.hasOwnProperty.call(backendProps, bp)) {
                    var val = backendProps[bp];
                    props[bp] = val;
                    if (!bp.startsWith('--')) {
                        var camel = bp.replace(/-([a-z])/g, function(g) { return g[1].toUpperCase(); });
                        props[camel] = val;
                    }
                }
            }
        }

        // CSSOM § 2.2: `width` / `height` must expose the *used* value, so the
        // size derived from layout wins over the backend's specified value.
        props.width = widthStr;
        props.height = heightStr;

        var activeTrans = null;
        if (pseudo) {
            var normP = '::' + String(pseudo).replace(/^:+/, '');
            if (el._pseudoActiveTransitions) {
                activeTrans = el._pseudoActiveTransitions[normP] || el._pseudoActiveTransitions[pseudo];
            }
        } else if (el._activeTransitions) {
            activeTrans = el._activeTransitions;
        }

        if (activeTrans) {
            var solveFn = (typeof _solveEasing === 'function') ? _solveEasing : globalThis._solveEasing;
            var interpFn = (typeof _interpolateValues === 'function') ? _interpolateValues : globalThis._interpolateValues;
            for (var tp in activeTrans) {
                var tr = activeTrans[tp];
                var elapsed = tr.elapsed || 0;
                var rawT = (tr.duration > 0) ? (elapsed - tr.delay) / tr.duration : 1.0;
                if (solveFn && interpFn) {
                    var easedT = solveFn(tr.timing, rawT);
                    var blended = interpFn(tr.from, tr.to, easedT);
                    props[tp] = blended;
                    var camelTp = tp.replace(/-([a-z])/g, function(g) { return g[1].toUpperCase(); });
                    props[camelTp] = blended;
                    if (tp === 'margin') {
                        var mparts = (blended.indexOf(' ') !== -1) ? blended.split(/\s+/) : [blended, blended, blended, blended];
                        if (mparts.length === 2) mparts = [mparts[0], mparts[1], mparts[0], mparts[1]];
                        if (mparts.length === 3) mparts = [mparts[0], mparts[1], mparts[2], mparts[1]];
                        props.marginTop = mparts[0];
                        props.marginRight = mparts[1];
                        props.marginBottom = mparts[2];
                        props.marginLeft = mparts[3];
                        props['margin-top'] = mparts[0];
                        props['margin-right'] = mparts[1];
                        props['margin-bottom'] = mparts[2];
                        props['margin-left'] = mparts[3];
                    } else if (tp === 'padding') {
                        var pparts = (blended.indexOf(' ') !== -1) ? blended.split(/\s+/) : [blended, blended, blended, blended];
                        if (pparts.length === 2) pparts = [pparts[0], pparts[1], pparts[0], pparts[1]];
                        if (pparts.length === 3) pparts = [pparts[0], pparts[1], pparts[2], pparts[1]];
                        pparts = pparts.map(function(p) {
                            var v = parseFloat(p);
                            if (!isNaN(v) && v < 0) return '0px';
                            return p;
                        });
                        var resolvedP = serialize4Box(pparts[0], pparts[1], pparts[2], pparts[3]);
                        props.padding = resolvedP;
                        props.paddingTop = pparts[0];
                        props.paddingRight = pparts[1];
                        props.paddingBottom = pparts[2];
                        props.paddingLeft = pparts[3];
                        props['padding-top'] = pparts[0];
                        props['padding-right'] = pparts[1];
                        props['padding-bottom'] = pparts[2];
                        props['padding-left'] = pparts[3];
                    }
                }
            }
        }

        var propNames = Object.keys(props);
        cs.length = propNames.length;
        cs._length = propNames.length;
        for (var i = 0; i < propNames.length; i++) {
            var k = propNames[i];
            var v = props[k];
            cs[k] = v;
            if (!k.startsWith('--')) {
                var kebab = k.replace(/([A-Z])/g, '-$1').toLowerCase();
                cs[kebab] = v;
                cs[i] = kebab;
            } else {
                cs[i] = k;
            }
        }
        cs._props = props;
        cs._lastMutationVersion = (typeof globalThis !== 'undefined' && globalThis._domMutationVersion) || 0;
    }

    globalThis.getComputedStyle = function(el, pseudo) {
        if (!el) return new CSSStyleDeclaration(el);
        var ssVer = (typeof globalThis !== 'undefined' && ((globalThis._domMutationVersion || 0) + ((globalThis._styleSheetVersion || 0) * 1000000))) || 0;
        var elVer = el._styleVersion || 0;
        if (!pseudo && el._cachedComputedStyle && el._cachedComputedSSVer === ssVer && el._cachedComputedElVer === elVer) {
            return el._cachedComputedStyle;
        }
        var cs = new CSSStyleDeclaration(el);
        cs._isComputed = true;
        cs._pseudo = pseudo;
        _computeForElement(cs, el, pseudo);
        if (!pseudo) {
            el._cachedComputedStyle = cs;
            el._cachedComputedSSVer = ssVer;
            el._cachedComputedElVer = elVer;
        }
        return cs;
    };
    if (typeof window !== 'undefined') {
        window.getComputedStyle = globalThis.getComputedStyle;
    }

    // ── 12.1 CSS Namespace (supports & escape) ────────────────────────────────
    if (typeof globalThis.CSS === 'undefined') {
        globalThis.CSS = {};
    }
    if (!globalThis.CSS.supports) {
        globalThis.CSS.supports = function(propOrCondition, value) {
            if (typeof _cssSupports === 'function') {
                if (arguments.length >= 2) {
                    return _cssSupports(propOrCondition, value);
                }
                if (arguments.length === 1) {
                    return _cssSupports(propOrCondition, null);
                }
            }
            return false;
        };
    }
    if (!globalThis.CSS.escape) {
        globalThis.CSS.escape = function(ident) {
            return String(ident).replace(/([\x00-\x1f\x7f]|^-?\d|^-[-\d]|[^a-zA-Z0-9_\-\u0080-\uFFFF])/g, function(ch) {
                return '\\' + ch;
            });
        };
    }
    if (typeof window !== 'undefined') {
        window.CSS = globalThis.CSS;
    }

    // ── 13. URL & URLSearchParams ─────────────────────────────────────────────
    function safeDecode(val) {
        try {
            return decodeURIComponent(val.replace(/\+/g, ' '));
        } catch (_) {
            return val.replace(/\+/g, ' ');
        }
    }

    function URLSearchParams(init) {
        this._entries = [];
        if (init) {
            if (typeof init === 'string') {
                var s = init.replace(/^\?/, '');
                if (s.length > 0) {
                    var pairs = s.split('&');
                    for (var i = 0; i < pairs.length; i++) {
                        var pair = pairs[i];
                        var idx = pair.indexOf('=');
                        if (idx !== -1) {
                            var k = safeDecode(pair.substring(0, idx));
                            var v = safeDecode(pair.substring(idx + 1));
                            this._entries.push([k, v]);
                        } else if (pair.length > 0) {
                            var k = safeDecode(pair);
                            this._entries.push([k, '']);
                        }
                    }
                }
            } else if (typeof init[Symbol.iterator] === 'function') {
                for (var pair of init) {
                    if (!pair || typeof pair[Symbol.iterator] !== 'function') {
                        throw new TypeError("Each pair in iterable must be an iterable");
                    }
                    var item = Array.from(pair);
                    if (item.length !== 2) {
                        throw new TypeError("Each pair must contain exactly 2 elements, found " + item.length);
                    }
                    this._entries.push([String(item[0]), String(item[1])]);
                }
            } else if (typeof init === 'object') {
                var keys = Object.keys(init);
                for (var i = 0; i < keys.length; i++) {
                    var k = keys[i];
                    this._entries.push([String(k), String(init[k])]);
                }
            }
        }
    }
    URLSearchParams.prototype = {
        constructor: URLSearchParams,
        append: function(name, value) {
            this._entries.push([String(name), String(value)]);
            if (this._url) this._url._syncFromSearchParams();
        },
        delete: function(name, value) {
            var strName = String(name);
            if (value !== undefined) {
                var strVal = String(value);
                this._entries = this._entries.filter(function(e) { return !(e[0] === strName && e[1] === strVal); });
            } else {
                this._entries = this._entries.filter(function(e) { return e[0] !== strName; });
            }
            if (this._url) this._url._syncFromSearchParams();
        },
        get: function(name) {
            var strName = String(name);
            for (var i = 0; i < this._entries.length; i++) {
                if (this._entries[i][0] === strName) return this._entries[i][1];
            }
            return null;
        },
        getAll: function(name) {
            var strName = String(name);
            var res = [];
            for (var i = 0; i < this._entries.length; i++) {
                if (this._entries[i][0] === strName) res.push(this._entries[i][1]);
            }
            return res;
        },
        has: function(name, value) {
            var strName = String(name);
            if (value !== undefined) {
                var strVal = String(value);
                for (var i = 0; i < this._entries.length; i++) {
                    if (this._entries[i][0] === strName && this._entries[i][1] === strVal) return true;
                }
                return false;
            }
            for (var i = 0; i < this._entries.length; i++) {
                if (this._entries[i][0] === strName) return true;
            }
            return false;
        },
        set: function(name, value) {
            var strName = String(name);
            var strVal = String(value);
            var found = false;
            var newEntries = [];
            for (var i = 0; i < this._entries.length; i++) {
                if (this._entries[i][0] === strName) {
                    if (!found) {
                        newEntries.push([strName, strVal]);
                        found = true;
                    }
                } else {
                    newEntries.push(this._entries[i]);
                }
            }
            if (!found) newEntries.push([strName, strVal]);
            this._entries = newEntries;
            if (this._url) this._url._syncFromSearchParams();
        },
        sort: function() {
            this._entries.sort(function(a, b) {
                if (a[0] < b[0]) return -1;
                if (a[0] > b[0]) return 1;
                return 0;
            });
            if (this._url) this._url._syncFromSearchParams();
        },
        forEach: function(cb, thisArg) {
            for (var i = 0; i < this._entries.length; i++) {
                var e = this._entries[i];
                cb.call(thisArg, e[1], e[0], this);
            }
        },
        *keys() {
            for (var i = 0; i < this._entries.length; i++) {
                yield this._entries[i][0];
            }
        },
        *values() {
            for (var i = 0; i < this._entries.length; i++) {
                yield this._entries[i][1];
            }
        },
        *entries() {
            for (var i = 0; i < this._entries.length; i++) {
                var e = this._entries[i];
                yield [e[0], e[1]];
            }
        },
        toString: function() {
            var parts = [];
            for (var i = 0; i < this._entries.length; i++) {
                var e = this._entries[i];
                parts.push(encodeURIComponent(e[0]).replace(/%20/g, '+') + '=' + encodeURIComponent(e[1]).replace(/%20/g, '+'));
            }
            return parts.join('&');
        }
    };
    URLSearchParams.prototype[Symbol.iterator] = URLSearchParams.prototype.entries;
    URLSearchParams.prototype[Symbol.toStringTag] = 'URLSearchParams';
    Object.defineProperty(URLSearchParams.prototype, 'size', {
        get: function() { return this._entries.length; }
    });
    globalThis.URLSearchParams = URLSearchParams;

    function URL(url, base) {
        if (!url && url !== '') throw new TypeError('Invalid URL: url is required');
        var rawUrl = String(url);
        var full;
        if (base === undefined || base === null || base === '') {
            if (!/^[a-zA-Z][a-zA-Z0-9+.-]*:/.test(rawUrl)) {
                base = (typeof document !== 'undefined' && document.baseURI)
                    || (typeof location !== 'undefined' && location.href)
                    || (typeof globalThis !== 'undefined' && globalThis.location && globalThis.location.href);
            }
        }
        if (base !== undefined && base !== null && base !== '') {
            var baseStr = (typeof base === 'object' && base && base.href) ? String(base.href) : String(base);
            if (/^[a-zA-Z][a-zA-Z0-9+.-]*:/.test(rawUrl)) {
                full = rawUrl;
            } else {
                var bSi = baseStr.indexOf('://');
                if (bSi === -1) throw new TypeError('Invalid base URL: ' + baseStr);
                var bScheme = baseStr.substring(0, bSi + 3);
                var bRest = baseStr.substring(bSi + 3);
                var bSlash = bRest.indexOf('/');
                var bHost = bSlash !== -1 ? bRest.substring(0, bSlash) : bRest;
                var bPath = bSlash !== -1 ? bRest.substring(bSlash).split('?')[0].split('#')[0] : '/';
                if (rawUrl.indexOf('//') === 0) {
                    full = baseStr.substring(0, bSi + 1) + rawUrl;
                } else if (rawUrl.charAt(0) === '/') {
                    full = bScheme + bHost + rawUrl;
                } else if (rawUrl.charAt(0) === '?') {
                    full = bScheme + bHost + bPath + rawUrl;
                } else if (rawUrl.charAt(0) === '#') {
                    var bQuery = bRest.indexOf('?') !== -1 ? '?' + bRest.substring(bRest.indexOf('?') + 1).split('#')[0] : '';
                    full = bScheme + bHost + bPath + bQuery + rawUrl;
                } else {
                    var lastSlash = bPath.lastIndexOf('/');
                    var dir = lastSlash !== -1 ? bPath.substring(0, lastSlash + 1) : '/';
                    full = bScheme + bHost + dir + rawUrl;
                }
            }
        } else {
            if (!/^[a-zA-Z][a-zA-Z0-9+.-]*:/.test(rawUrl)) {
                throw new TypeError('Invalid URL: ' + rawUrl);
            }
            full = rawUrl;
        }
        
        this._searchParams = null;
        this._parse(full);
    }
    URL.prototype = {
        _parse: function(full) {
            var si = full.indexOf('://');
            if (si === -1) {
                var col = full.indexOf(':');
                if (col !== -1) {
                    this.protocol = full.substring(0, col + 1).toLowerCase();
                    this.pathname = full.substring(col + 1);
                    this.host = '';
                    this.hostname = '';
                    this.port = '';
                    this.search = '';
                    this.hash = '';
                    this.origin = 'null';
                    this.href = full;
                    return;
                }
                throw new TypeError('Invalid URL: ' + full);
            }
            this.protocol = full.substring(0, si + 1).toLowerCase();
            var rest = full.substring(si + 3);
            var slash = rest.indexOf('/');
            var qm = rest.indexOf('?');
            var hash = rest.indexOf('#');
            var firstSep = Math.min(slash === -1 ? 99999 : slash, qm === -1 ? 99999 : qm, hash === -1 ? 99999 : hash);
            var authority = firstSep < 99999 ? rest.substring(0, firstSep) : rest;
            var pathAndRest = firstSep < 99999 ? rest.substring(firstSep) : '/';
            
            this.host = authority;
            var at = authority.indexOf('@');
            var hostPort = at !== -1 ? authority.substring(at + 1) : authority;
            var colon = hostPort.lastIndexOf(':');
            if (colon !== -1 && hostPort.indexOf(']') === -1) {
                this.hostname = hostPort.substring(0, colon);
                this.port = hostPort.substring(colon + 1);
            } else {
                this.hostname = hostPort;
                this.port = '';
            }
            
            var qIdx = pathAndRest.indexOf('?');
            var hIdx = pathAndRest.indexOf('#');
            if (qIdx !== -1) {
                this.pathname = pathAndRest.substring(0, qIdx) || '/';
                if (hIdx !== -1 && hIdx > qIdx) {
                    this.search = pathAndRest.substring(qIdx, hIdx);
                    this.hash = pathAndRest.substring(hIdx);
                } else {
                    this.search = pathAndRest.substring(qIdx);
                    this.hash = '';
                }
            } else if (hIdx !== -1) {
                this.pathname = pathAndRest.substring(0, hIdx) || '/';
                this.search = '';
                this.hash = pathAndRest.substring(hIdx);
            } else {
                this.pathname = pathAndRest || '/';
                this.search = '';
                this.hash = '';
            }
            var segments = this.pathname.split('/');
            var normalized = [];
            for (var si_idx = 0; si_idx < segments.length; si_idx++) {
                var seg = segments[si_idx];
                if (seg === '' && si_idx > 0 && si_idx < segments.length - 1) continue;
                if (seg === '.') continue;
                if (seg === '..') {
                    if (normalized.length > 1) {
                        normalized.pop();
                    }
                } else {
                    normalized.push(seg);
                }
            }
            this.pathname = (normalized.join('/') || '/').replace(/[^\x00-\x7F]/g, encodeURIComponent);
            if (!this.pathname.startsWith('/')) this.pathname = '/' + this.pathname;
            if (this.search) this.search = this.search.replace(/[^\x00-\x7F]/g, encodeURIComponent);
            if (this.hash) this.hash = this.hash.replace(/[^\x00-\x7F]/g, encodeURIComponent);
            this.origin = this.protocol + '//' + this.host;
            this._updateHref();
        },
        _updateHref: function() {
            this.href = this.origin + this.pathname + this.search + this.hash;
        },
        _syncFromSearchParams: function() {
            if (!this._searchParams) return;
            var s = this._searchParams.toString();
            this.search = s.length > 0 ? '?' + s : '';
            this._updateHref();
        },
        get searchParams() {
            if (!this._searchParams) {
                this._searchParams = new URLSearchParams(this.search);
                this._searchParams._url = this;
            }
            return this._searchParams;
        },
        toJSON: function() {
            return this.href;
        },
        toString: function() {
            return this.href;
        }
    };
    URL.canParse = function(url, base) {
        try {
            new URL(url, base);
            return true;
        } catch(e) {
            return false;
        }
    };
    URL.createObjectURL = function(blob) {
        var url = 'blob:mango-' + Math.random().toString(36).substring(2);
        if (blob && typeof blob.text === 'function') {
            try {
                blob.text().then(function(t) {
                    if (typeof _mangoBlobRegister === 'function') _mangoBlobRegister(url, t);
                });
            } catch(e) {}
        } else if (blob && blob._bytes && typeof _mangoBlobRegister === 'function') {
            try {
                var str = (typeof TextDecoder !== 'undefined') ? new TextDecoder().decode(blob._bytes) : String(blob._bytes);
                _mangoBlobRegister(url, str);
            } catch(e) {}
        }
        return url;
    };
    URL.revokeObjectURL = function(url) {};
    globalThis.URL = URL;

    // ── CSS Font Loading Module Level 3 (§ 2 FontFace & FontFaceSet) ─────────
    function FontFace(family, source, descriptors) {
        if (arguments.length < 2) {
            throw new TypeError("Failed to construct 'FontFace': 2 arguments required, but only " + arguments.length + " present.");
        }
        descriptors = descriptors || {};
        this._family = String(family).trim();
        this._source = source;
        this._style = descriptors.style || 'normal';
        this._weight = descriptors.weight || 'normal';
        this._stretch = descriptors.stretch || 'normal';
        this._unicodeRange = descriptors.unicodeRange || 'U+0-10ffff';
        this._featureSettings = descriptors.featureSettings || 'normal';
        this._variationSettings = descriptors.variationSettings || 'normal';
        this._display = descriptors.display || 'auto';
        this._ascentOverride = descriptors.ascentOverride || 'normal';
        this._descentOverride = descriptors.descentOverride || 'normal';
        this._lineGapOverride = descriptors.lineGapOverride || 'normal';

        this.status = 'unloaded';
        var self = this;
        this._loadedPromise = new Promise(function(resolve) {
            self._resolveLoaded = resolve;
        });
    }

    FontFace.prototype.load = function() {
        this.status = 'loaded';
        if (this._resolveLoaded) {
            this._resolveLoaded(this);
        }
        return Promise.resolve(this);
    };

    Object.defineProperty(FontFace.prototype, 'family', {
        get: function() { return this._family; },
        set: function(v) { this._family = String(v).trim(); },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(FontFace.prototype, 'style', {
        get: function() { return this._style; },
        set: function(v) { this._style = String(v); },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(FontFace.prototype, 'weight', {
        get: function() { return this._weight; },
        set: function(v) { this._weight = String(v); },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(FontFace.prototype, 'stretch', {
        get: function() { return this._stretch; },
        set: function(v) { this._stretch = String(v); },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(FontFace.prototype, 'unicodeRange', {
        get: function() { return this._unicodeRange; },
        set: function(v) { this._unicodeRange = String(v); },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(FontFace.prototype, 'featureSettings', {
        get: function() { return this._featureSettings; },
        set: function(v) { this._featureSettings = String(v); },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(FontFace.prototype, 'variationSettings', {
        get: function() { return this._variationSettings; },
        set: function(v) { this._variationSettings = String(v); },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(FontFace.prototype, 'display', {
        get: function() { return this._display; },
        set: function(v) { this._display = String(v); },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(FontFace.prototype, 'ascentOverride', {
        get: function() { return this._ascentOverride; },
        set: function(v) { this._ascentOverride = String(v); },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(FontFace.prototype, 'descentOverride', {
        get: function() { return this._descentOverride; },
        set: function(v) { this._descentOverride = String(v); },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(FontFace.prototype, 'lineGapOverride', {
        get: function() { return this._lineGapOverride; },
        set: function(v) { this._lineGapOverride = String(v); },
        configurable: true,
        enumerable: true
    });

    Object.defineProperty(FontFace.prototype, 'loaded', {
        get: function() {
            if (this.status === 'loaded') return Promise.resolve(this);
            return this._loadedPromise;
        },
        configurable: true,
        enumerable: true
    });

    Object.defineProperty(FontFace.prototype, Symbol.toStringTag, {
        value: 'FontFace',
        configurable: true
    });

    function FontFaceSet() {
        this._fonts = new Set();
        this.status = 'loaded';
        this.onloading = null;
        this.onloadingdone = null;
        this.onloadingerror = null;
    }

    FontFaceSet.prototype.add = function(font) {
        if (!(font instanceof FontFace)) {
            throw new TypeError("Failed to execute 'add' on 'FontFaceSet': parameter 1 is not of type 'FontFace'.");
        }
        this._fonts.add(font);
        return this;
    };
    FontFaceSet.prototype.delete = function(font) {
        return this._fonts.delete(font);
    };
    FontFaceSet.prototype.clear = function() {
        this._fonts.clear();
    };
    FontFaceSet.prototype.has = function(font) {
        return this._fonts.has(font);
    };
    FontFaceSet.prototype.forEach = function(cb, thisArg) {
        var self = this;
        this._fonts.forEach(function(val) {
            cb.call(thisArg, val, val, self);
        });
    };
    FontFaceSet.prototype.entries = function() {
        return this._fonts.entries();
    };
    FontFaceSet.prototype.keys = function() {
        return this._fonts.keys();
    };
    FontFaceSet.prototype.values = function() {
        return this._fonts.values();
    };
    if (typeof Symbol !== 'undefined' && Symbol.iterator) {
        FontFaceSet.prototype[Symbol.iterator] = function() {
            return this._fonts[Symbol.iterator]();
        };
    }
    Object.defineProperty(FontFaceSet.prototype, 'size', {
        get: function() { return this._fonts.size; },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(FontFaceSet.prototype, 'ready', {
        get: function() { return Promise.resolve(this); },
        configurable: true,
        enumerable: true
    });

    FontFaceSet.prototype.check = function(font, text) {
        return true;
    };
    FontFaceSet.prototype.load = function(font, text) {
        return Promise.resolve(Array.from(this._fonts));
    };

    FontFaceSet.prototype.addEventListener = function(type, listener) {};
    FontFaceSet.prototype.removeEventListener = function(type, listener) {};
    FontFaceSet.prototype.dispatchEvent = function(evt) { return true; };

    Object.defineProperty(FontFaceSet.prototype, Symbol.toStringTag, {
        value: 'FontFaceSet',
        configurable: true
    });

    globalThis.FontFace = FontFace;
    globalThis.FontFaceSet = FontFaceSet;
    if (typeof window !== 'undefined') {
        window.FontFace = FontFace;
        window.FontFaceSet = FontFaceSet;
    }

