    var _CSS_PROPERTIES = [
        "opacity", "transform", "transform-origin", "transform-style", "transition",
        "transition-property", "transition-duration", "transition-timing-function", "transition-delay", "transition-behavior",
        "animation", "animation-name", "animation-duration", "animation-timing-function", "animation-delay",
        "animation-iteration-count", "animation-direction", "animation-fill-mode", "animation-play-state",
        "animation-composition", "animation-timeline",
        "width", "height", "min-width", "min-height", "max-width", "max-height",
        "margin", "margin-top", "margin-right", "margin-bottom", "margin-left", "margin-trim",
        "padding", "padding-top", "padding-right", "padding-bottom", "padding-left",
        "border", "border-top", "border-right", "border-bottom", "border-left",
        "border-width", "border-top-width", "border-right-width", "border-bottom-width", "border-left-width",
        "border-style", "border-top-style", "border-right-style", "border-bottom-style", "border-left-style",
        "border-color", "border-top-color", "border-right-color", "border-bottom-color", "border-left-color",
        "border-radius", "border-top-left-radius", "border-top-right-radius", "border-bottom-right-radius", "border-bottom-left-radius",
        "border-image", "border-collapse", "border-spacing",
        "display", "position", "top", "right", "bottom", "left", "z-index", "visibility",
        "color", "background", "background-color", "background-image", "background-size", "background-position",
        "background-repeat", "background-origin", "background-clip", "background-attachment",
        "font", "font-family", "font-size", "font-weight", "font-style", "font-variant",
        "font-display", "font-feature-settings", "font-variation-settings", "font-palette",
        "font-synthesis", "font-synthesis-weight", "font-synthesis-style", "font-synthesis-small-caps",
        "line-height", "letter-spacing", "word-spacing", "text-align", "text-decoration", "text-transform",
        "text-decoration-color", "text-decoration-line", "text-decoration-style", "text-decoration-thickness",
        "text-indent", "text-overflow", "text-shadow", "text-wrap", "text-spacing-trim", "text-underline-offset",
        "white-space", "word-break", "overflow-wrap", "hyphens", "quotes", "ruby-align", "ruby-position",
        "flex", "flex-grow", "flex-shrink", "flex-basis", "flex-direction", "flex-wrap", "flex-flow",
        "justify-content", "align-items", "align-self", "align-content", "justify-items", "justify-self", "place-content", "place-items", "place-self", "order",
        "gap", "row-gap", "column-gap",
        "grid", "grid-template-columns", "grid-template-rows", "grid-template-areas", "grid-column", "grid-row",
        "grid-area", "grid-gap", "grid-row-gap", "grid-column-gap", "grid-auto-flow", "grid-auto-rows", "grid-auto-columns",
        "overflow", "overflow-x", "overflow-y", "box-sizing", "box-shadow", "clip", "clip-path",
        "filter", "backdrop-filter", "mix-blend-mode", "isolation", "pointer-events", "cursor", "user-select",
        "outline", "outline-width", "outline-style", "outline-color", "outline-offset",
        "aspect-ratio", "content", "vertical-align", "float", "clear", "will-change", "contain", "content-visibility",
        "contain-intrinsic-size", "contain-intrinsic-width", "contain-intrinsic-height",
        "contain-intrinsic-inline-size", "contain-intrinsic-block-size",
        "container", "container-name", "container-type",
        "anchor-name", "position-anchor", "position-area", "position-try", "position-try-options", "position-try-order", "position-try-fallbacks", "inset-area", "overlay",
        "block-size", "inline-size", "min-block-size", "min-inline-size", "max-block-size", "max-inline-size",
        "inset", "inset-block", "inset-inline", "inset-block-start", "inset-block-end", "inset-inline-start", "inset-inline-end",
        "margin-block", "margin-inline", "margin-block-start", "margin-block-end", "margin-inline-start", "margin-inline-end",
        "padding-block", "padding-inline", "padding-block-start", "padding-block-end", "padding-inline-start", "padding-inline-end",
        "border-block", "border-inline", "border-block-width", "border-inline-width", "border-block-style", "border-inline-style", "border-block-color", "border-inline-color",
        "border-block-start", "border-block-end", "border-inline-start", "border-inline-end",
        "border-block-start-width", "border-block-end-width", "border-inline-start-width", "border-inline-end-width",
        "border-block-start-style", "border-block-end-style", "border-inline-start-style", "border-inline-end-style",
        "border-block-start-color", "border-block-end-color", "border-inline-start-color", "border-inline-end-color",
        "mask", "mask-image", "mask-size", "mask-repeat", "mask-position", "mask-clip", "mask-origin", "mask-composite", "mask-mode",
        "scrollbar-width", "scrollbar-color", "scrollbar-gutter", "scroll-behavior", "scroll-snap-type",
        "overscroll-behavior", "overscroll-behavior-block", "overscroll-behavior-inline", "overscroll-behavior-x", "overscroll-behavior-y",
        "scroll-timeline", "scroll-timeline-axis", "scroll-timeline-name", "view-timeline", "view-timeline-axis", "view-timeline-name", "view-transition-name",
        "accent-color", "appearance", "all", "color-scheme", "field-sizing", "frame-sizing", "forced-color-adjust", "interpolate-size", "touch-action",
        "offset", "offset-anchor", "offset-distance", "offset-path", "offset-position", "offset-rotate",
        "baseline-source", "box-decoration-break", "break-inside", "break-before", "break-after",
        "column-count", "column-width", "column-rule", "column-rule-color", "column-rule-style", "column-rule-width", "column-span",
        "counter-increment", "counter-reset", "counter-set", "object-fit", "object-position",
        "writing-mode", "direction", "fill", "stroke", "stroke-width", "stop-color", "stop-opacity"
    ];
    var _CSS_PROPERTIES_MAP = Object.create(null);
    for (var _cpi = 0; _cpi < _CSS_PROPERTIES.length; _cpi++) {
        var _cp = _CSS_PROPERTIES[_cpi];
        _CSS_PROPERTIES_MAP[_cp] = true;
        var _camel = _cp.replace(/-([a-z])/g, function(g) { return g[1].toUpperCase(); });
        _CSS_PROPERTIES_MAP[_camel] = true;
    }
    function _isCssProperty(p) {
        if (!p || typeof p !== 'string') return false;
        return _CSS_PROPERTIES_MAP[p] === true || _CSS_PROPERTIES_MAP[p.toLowerCase()] === true;
    }
    try { globalThis._isCssProperty = _isCssProperty; globalThis._CSS_PROPERTIES = _CSS_PROPERTIES; } catch(e) {}

    if (typeof globalThis.CSSStyleDeclaration === 'undefined') {
        function CSSStyleDeclaration() {}
        CSSStyleDeclaration.prototype[Symbol.toStringTag] = 'CSSStyleDeclaration';
        globalThis.CSSStyleDeclaration = CSSStyleDeclaration;
    }

    function _parseTransitionShorthand(str) {
        if (!str || str === 'none') return null;
        var parts = String(str).trim().split(/\s+/);
        var prop = 'all';
        var duration = 0;
        var delay = 0;
        var timing = 'ease';
        var reassembled = [];
        var current = '';
        for (var i = 0; i < parts.length; i++) {
            current += (current ? ' ' : '') + parts[i];
            var openCount = (current.match(/\(/g) || []).length;
            var closeCount = (current.match(/\)/g) || []).length;
            if (openCount === closeCount) {
                reassembled.push(current);
                current = '';
            }
        }
        if (current) reassembled.push(current);

        for (var i = 0; i < reassembled.length; i++) {
            var part = reassembled[i];
            if (/^-?\d+(\.\d+)?(ms|s)$/.test(part)) {
                var ms = part.endsWith('ms') ? parseFloat(part) : parseFloat(part) * 1000;
                if (duration === 0) duration = ms;
                else delay = ms;
            } else if (part === 'linear' || part === 'ease' || part === 'ease-in' || part === 'ease-out' || part === 'ease-in-out' || part.startsWith('steps(') || part.startsWith('cubic-bezier(')) {
                timing = part;
            } else {
                prop = part;
            }
        }
        return { property: prop, duration: duration, delay: delay, timing: timing };
    }

    function _parseDuration(str) {
        if (!str) return 0;
        var st = String(str).trim();
        if (st.endsWith('ms')) return parseFloat(st) || 0;
        if (st.endsWith('s')) return (parseFloat(st) || 0) * 1000;
        return parseFloat(st) || 0;
    }

    function _getElementTransition(el, prop, pseudo) {
        if (!el) return null;
        if (!pseudo && el.style) {
            var inlineT = el.style.transition || (typeof el.style.getPropertyValue === 'function' && el.style.getPropertyValue('transition'));
            if (inlineT && inlineT !== 'none') {
                var p = _parseTransitionShorthand(inlineT);
                if (p && (p.property === 'all' || p.property === prop)) return p;
            }
            var tProp = el.style.transitionProperty || (typeof el.style.getPropertyValue === 'function' && el.style.getPropertyValue('transition-property')) || '';
            var tDur = el.style.transitionDuration || (typeof el.style.getPropertyValue === 'function' && el.style.getPropertyValue('transition-duration')) || '';
            if (tDur) {
                var dur = _parseDuration(tDur);
                var delStr = el.style.transitionDelay || (typeof el.style.getPropertyValue === 'function' && el.style.getPropertyValue('transition-delay')) || '0s';
                var del = _parseDuration(delStr);
                var timing = el.style.transitionTimingFunction || (typeof el.style.getPropertyValue === 'function' && el.style.getPropertyValue('transition-timing-function')) || 'ease';
                var propNorm = tProp ? String(tProp).trim() : 'all';
                if (propNorm === 'all' || propNorm === prop) {
                    return { property: propNorm, duration: dur, delay: del, timing: timing };
                }
            }
        }
        return null;
    }

    function _startTransitionOnElement(el, prop, fromVal, toVal, pseudo) {
        var trans = _getElementTransition(el, prop, pseudo);
        if (!trans || trans.duration <= 0) return false;

        var anim = null;
        if (typeof globalThis.Animation === 'function') {
            anim = new globalThis.Animation();
            anim.transitionProperty = prop;
            anim.playState = 'running';
            anim._currentTime = 16;
            anim._duration = trans.duration;
            anim.startTime = Date.now();
            if (typeof globalThis._activeWebAnimations !== 'undefined') {
                globalThis._activeWebAnimations.add(anim);
            }
        }

        if (pseudo) {
            var normPseudo = '::' + String(pseudo).replace(/^:+/, '');
            el._pseudoActiveTransitions = el._pseudoActiveTransitions || {};
            el._pseudoActiveTransitions[normPseudo] = el._pseudoActiveTransitions[normPseudo] || {};
            el._pseudoActiveTransitions[normPseudo][prop] = {
                from: fromVal,
                to: toVal,
                duration: trans.duration,
                delay: trans.delay || 0,
                timing: trans.timing,
                elapsed: 16,
                anim: anim
            };
        } else {
            el._activeTransitions = el._activeTransitions || {};
            el._activeTransitions[prop] = {
                from: fromVal,
                to: toVal,
                duration: trans.duration,
                delay: trans.delay || 0,
                timing: trans.timing,
                elapsed: 16,
                anim: anim
            };
            el._animations = el._animations || [];
            if (anim) {
                el._animations.push(anim);
            }
        }

        var dispatchEvents = function() {
            var TE = (typeof globalThis.TransitionEvent === 'function') ? globalThis.TransitionEvent : null;
            if (TE) {
                var evRun = new TE('transitionrun', {
                    propertyName: prop,
                    elapsedTime: 0,
                    pseudoElement: pseudo ? ('::' + String(pseudo).replace(/^:+/, '')) : '',
                    bubbles: true,
                    cancelable: true
                });
                el.dispatchEvent(evRun);

                var evStart = new TE('transitionstart', {
                    propertyName: prop,
                    elapsedTime: 0,
                    pseudoElement: pseudo ? ('::' + String(pseudo).replace(/^:+/, '')) : '',
                    bubbles: true,
                    cancelable: true
                });
                el.dispatchEvent(evStart);
            }
        };

        if (typeof queueMicrotask === 'function') {
            queueMicrotask(dispatchEvents);
        } else {
            setTimeout(dispatchEvents, 0);
        }

        return true;
    }

    function _checkClassChangeTransitions(_el) {
        // Transitions are natively calculated and tracked by Mango's layout engine.
    }

    globalThis._getElementTransition = _getElementTransition;
    globalThis._startTransitionOnElement = _startTransitionOnElement;
    globalThis._checkClassChangeTransitions = _checkClassChangeTransitions;

    function _createStyleObject(nodeId, el) {
        var proto = globalThis.CSSStyleDeclaration.prototype;
        var base = Object.create(proto);
        base._nodeId = nodeId;
        base._el = el || null;
        base._props = {};
        base._priorities = {};
        base._syncing = false;

        // CSSStyleDeclaration is a live view of the element's existing
        // `style` attribute.  Start with those declarations so changing one
        // property does not serialize a new attribute that drops every other
        // inline declaration (for example, `style.height = '100px'` must
        // preserve the element's width and background).
        var initial = "";
        if (el && typeof el.getAttributeNS === 'function') {
            initial = el.getAttributeNS(null, "style") || "";
        } else if (el && typeof el.getAttribute === 'function') {
            initial = el.getAttribute("style") || "";
        } else if (nodeId !== undefined && nodeId !== null && typeof _getAttribute === 'function') {
            initial = _getAttribute(nodeId, "style") || "";
        }
        var initialDecls = String(initial).split(';');
        for (var initialIndex = 0; initialIndex < initialDecls.length; initialIndex++) {
            var initialDecl = initialDecls[initialIndex].trim();
            if (!initialDecl) continue;
            var initialColon = initialDecl.indexOf(':');
            if (initialColon === -1) continue;
            var initialProp = initialDecl.slice(0, initialColon).trim().toLowerCase();
            var initialValue = initialDecl.slice(initialColon + 1).trim();
            var initialImp = /\s*!\s*important\s*$/i.exec(initialValue);
            if (initialImp) {
                initialValue = initialValue.slice(0, initialImp.index).trim();
            }
            if (initialProp && initialValue) {
                base._props[initialProp] = initialValue;
                if (initialImp) base._priorities[initialProp] = 'important';
            }
        }

        function syncToDom() {
            if (base._syncing) return;
            base._syncing = true;
            try {
                var str = "";
                for (var k in base._props) {
                    if (base._props.hasOwnProperty(k) && base._props[k] !== undefined && base._props[k] !== null && base._props[k] !== "") {
                        var prioSuffix = (base._priorities && base._priorities[k] === 'important') ? " !important" : "";
                        str += k + ": " + base._props[k] + prioSuffix + "; ";
                    }
                }
                var trimmed = str.trim();
                base._lastRawStyle = trimmed;
                if (nodeId !== undefined && nodeId !== null && typeof _setAttribute === 'function') {
                    _setAttribute(nodeId, "style", trimmed);
                }
                if (el && typeof el.setAttribute === 'function') {
                    el.setAttribute("style", trimmed);
                }
            } finally {
                base._syncing = false;
            }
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

        base.getPropertyValue = function(p) {
            if (!p) return "";
            var raw = String(p).trim();
            if (raw.startsWith('--')) {
                return (base._props && base._props[raw] !== undefined) ? String(base._props[raw]) : "";
            }
            var kebab = raw.replace(/([a-z0-9])([A-Z])/g, '$1-$2').toLowerCase();
            kebab = WEBKIT_ALIASES[kebab] || kebab;
            if (kebab === 'css-float') kebab = 'float';
            if (kebab === 'css-float') kebab = 'float';
            if (kebab === 'all') {
                return base._all || (base._props && base._props['all']) || "";
            }
            if (kebab === 'flex') {
                if (!base._props) return "";
                var grow = base._props['flex-grow'];
                var shrink = base._props['flex-shrink'];
                var basis = base._props['flex-basis'];
                if (grow !== undefined && shrink !== undefined && basis !== undefined) {
                    return grow + " " + shrink + " " + basis;
                }
                return base._props['flex'] || "";
            }
            if (kebab === 'margin') {
                if (base._props && base._props['margin-top'] !== undefined
                    && base._props['margin-right'] !== undefined
                    && base._props['margin-bottom'] !== undefined
                    && base._props['margin-left'] !== undefined) {
                    var t = base._props['margin-top'];
                    var r = base._props['margin-right'];
                    var b = base._props['margin-bottom'];
                    var l = base._props['margin-left'];
                    if (t === r && t === b && t === l) return t;
                    if (t === b && r === l) return t + " " + r;
                    if (r === l) return t + " " + r + " " + b;
                    return t + " " + r + " " + b + " " + l;
                }
                return (base._props && base._props['margin']) || "";
            }
            if (kebab === 'padding') {
                if (base._props && base._props['padding-top'] !== undefined
                    && base._props['padding-right'] !== undefined
                    && base._props['padding-bottom'] !== undefined
                    && base._props['padding-left'] !== undefined) {
                    var t = base._props['padding-top'];
                    var r = base._props['padding-right'];
                    var b = base._props['padding-bottom'];
                    var l = base._props['padding-left'];
                    if (t === r && t === b && t === l) return t;
                    if (t === b && r === l) return t + " " + r;
                    if (r === l) return t + " " + r + " " + b;
                    return t + " " + r + " " + b + " " + l;
                }
                return (base._props && base._props['padding']) || "";
            }
            if (kebab === 'overflow') {
                if (base._props) {
                    var ox = base._props['overflow-x'];
                    var oy = base._props['overflow-y'];
                    if (ox !== undefined && oy !== undefined) {
                        return ox === oy ? ox : ox + " " + oy;
                    }
                    if (ox !== undefined) return ox;
                    if (oy !== undefined) return oy;
                    return base._props['overflow'] || "";
                }
                return "";
            }
            if (kebab === 'flex-flow') {
                if (!base._props || (base._props['flex-direction'] === undefined && base._props['flex-wrap'] === undefined)) {
                    return base._props ? (base._props['flex-flow'] || "") : "";
                }
                var dir = base._props['flex-direction'] || 'row';
                var wrap = base._props['flex-wrap'] || 'nowrap';
                if (dir === 'row' && wrap === 'nowrap') return 'row';
                if (dir === 'row') return wrap;
                if (wrap === 'nowrap') return dir;
                return dir + " " + wrap;
            }
            if (kebab === 'place-self') {
                if (base._props) {
                    var asVal = base._props['align-self'];
                    var jsVal = base._props['justify-self'];
                    if (asVal !== undefined && jsVal !== undefined && asVal !== "" && jsVal !== "") {
                        return asVal === jsVal ? asVal : asVal + " " + jsVal;
                    }
                    if (base._props['place-self'] !== undefined) return String(base._props['place-self']);
                }
                return "";
            }
            if (kebab === 'place-items') {
                if (base._props) {
                    var aiVal = base._props['align-items'];
                    var jiVal = base._props['justify-items'];
                    if (aiVal !== undefined && jiVal !== undefined && aiVal !== "" && jiVal !== "") {
                        return aiVal === jiVal ? aiVal : aiVal + " " + jiVal;
                    }
                    if (base._props['place-items'] !== undefined) return String(base._props['place-items']);
                }
                return "";
            }
            if (kebab === 'place-content') {
                if (base._props) {
                    var acVal = base._props['align-content'];
                    var jcVal = base._props['justify-content'];
                    if (acVal !== undefined && jcVal !== undefined && acVal !== "" && jcVal !== "") {
                        return acVal === jcVal ? acVal : acVal + " " + jcVal;
                    }
                    if (base._props['place-content'] !== undefined) return String(base._props['place-content']);
                }
                return "";
            }
            if (kebab === 'margin-trim') {
                var mt = base._props && base._props['margin-trim'];
                if (mt === 'block-start block-end' || mt === 'block-end block-start') return 'block';
                return mt || "";
            }
            if (kebab === 'contain-intrinsic-size') {
                if (base._props) {
                    var ciw = base._props['contain-intrinsic-width'];
                    var cih = base._props['contain-intrinsic-height'];
                    if (ciw !== undefined && cih !== undefined) {
                        return ciw === cih ? ciw : ciw + " " + cih;
                    }
                    return base._props['contain-intrinsic-size'] || "";
                }
                return "";
            }
            if (kebab === 'inset-block') {
                var s = base._props && base._props['inset-block-start'];
                var e = base._props && base._props['inset-block-end'];
                if (s !== undefined && e !== undefined) {
                    if (s === e) return s;
                    return s + " " + e;
                }
                return "";
            }
            if (kebab === 'inset-inline') {
                var s = base._props && base._props['inset-inline-start'];
                var e = base._props && base._props['inset-inline-end'];
                if (s !== undefined && e !== undefined) {
                    if (s === e) return s;
                    return s + " " + e;
                }
                return "";
            }
            if (kebab === 'inset') {
                var t = base._props && (base._props['top'] || base._props['inset-block-start']);
                var r = base._props && (base._props['right'] || base._props['inset-inline-end']);
                var b = base._props && (base._props['bottom'] || base._props['inset-block-end']);
                var l = base._props && (base._props['left'] || base._props['inset-inline-start']);
                if (t !== undefined && r !== undefined && b !== undefined && l !== undefined) {
                    if (t === r && t === b && t === l) return t;
                    if (t === b && r === l) return t + " " + r;
                    if (r === l) return t + " " + r + " " + b;
                    return t + " " + r + " " + b + " " + l;
                }
                return "";
            }
            if (kebab === 'text-decoration') {
                if (!base._props) return "";
                var line = base._props['text-decoration-line'];
                var thick = base._props['text-decoration-thickness'];
                var st = base._props['text-decoration-style'];
                var clr = base._props['text-decoration-color'];
                if (line === undefined && thick === undefined && st === undefined && clr === undefined) {
                    return base._props['text-decoration'] || "";
                }
                var isLineInit = !line || line === 'none';
                var isThickInit = !thick || thick === 'auto';
                var isStInit = !st || st === 'solid';
                var isClrInit = !clr || clr === 'currentcolor';
                if (isLineInit && isThickInit && isStInit && isClrInit) {
                    return "none";
                }
                var parts = [];
                if (!isLineInit) parts.push(line);
                if (!isThickInit) parts.push(thick);
                if (!isStInit) parts.push(st);
                if (!isClrInit) parts.push(clr);
                return parts.length > 0 ? parts.join(" ") : "none";
            }
            if (base._props && base._props[kebab] !== undefined) return String(base._props[kebab]);
            var camel = kebab.replace(/-([a-z])/g, function(g) { return g[1].toUpperCase(); });
            if (base._props && base._props[camel] !== undefined) return String(base._props[camel]);
            return "";
        };

        base.getPropertyPriority = function(p) {
            if (!p) return "";
            var raw = String(p).trim();
            if (raw.startsWith('--')) {
                return (base._priorities && base._priorities[raw]) || "";
            }
            var kebab = raw.replace(/([a-z0-9])([A-Z])/g, '$1-$2').toLowerCase();
            kebab = WEBKIT_ALIASES[kebab] || kebab;
            if (kebab === 'css-float') kebab = 'float';
            return (base._priorities && base._priorities[kebab]) || "";
        };

        base.setProperty = function(p, v, priority) {
            if (!p) return;
            if (!base._priorities) base._priorities = {};
            var prioNorm = (priority !== undefined && priority !== null) ? String(priority).trim().toLowerCase() : "";
            if (prioNorm !== "" && prioNorm !== "important") return;
            var raw = String(p).trim();
            if (raw.startsWith('--')) {
                var sVal = (v === null || v === undefined) ? "" : String(v).trim();
                if (!base._props) base._props = {};
                if (sVal === "") {
                    delete base._props[raw];
                    delete base._priorities[raw];
                } else {
                    base._props[raw] = sVal;
                    if (prioNorm === "important") base._priorities[raw] = "important";
                    else delete base._priorities[raw];
                }
                syncToDom();
                return;
            }
            var kebab = raw.replace(/([a-z0-9])([A-Z])/g, '$1-$2').toLowerCase();
            kebab = WEBKIT_ALIASES[kebab] || kebab;
            if (kebab === 'css-float') kebab = 'float';
            var camel = kebab.replace(/-([a-z])/g, function(g) { return g[1].toUpperCase(); });
            var sVal = (v === null || v === undefined) ? "" : String(v).trim();
            if (!base._props) base._props = {};

            if (!base._syncing) {
                var oldVal = base.getPropertyValue(kebab);
                var transProp = base._props['transition-property'] || (base._el && base._el.style && base._el.style.transitionProperty) || '';
                var transDur = base._props['transition-duration'] || (base._el && base._el.style && base._el.style.transitionDuration) || '';
                var transDelay = base._props['transition-delay'] || (base._el && base._el.style && base._el.style.transitionDelay) || '0s';
                var transTiming = base._props['transition-timing-function'] || (base._el && base._el.style && base._el.style.transitionTimingFunction) || 'ease';

                if (base._el && (!transDur || !transProp)) {
                    var elTrans = _getElementTransition(base._el, kebab);
                    if (elTrans) {
                        transProp = elTrans.property;
                        transDur = elTrans.duration + 'ms';
                        transDelay = elTrans.delay + 'ms';
                        transTiming = elTrans.timing;
                    }
                }

                if (base._el && transDur && transProp) {
                    var parseSeconds = function(str) {
                        if (!str) return 0;
                        var st = String(str).trim();
                        if (st.endsWith('ms')) return parseFloat(st) || 0;
                        if (st.endsWith('s')) return (parseFloat(st) || 0) * 1000;
                        return parseFloat(st) || 0;
                    };
                    var durMs = parseSeconds(transDur);
                    var delMs = parseSeconds(transDelay);
                    var propMatches = (transProp === 'all' || transProp === kebab ||
                                       (kebab.startsWith('margin') && transProp === 'margin') ||
                                       (kebab.startsWith('padding') && transProp === 'padding'));
                    var transBehavior = base._props['transition-behavior'] || (base._el && base._el.style && base._el.style.transitionBehavior) || 'normal';
                    if (propMatches && (durMs > 0 || delMs < 0)) {
                        var fromVal = oldVal;
                        if (!fromVal && base._el && typeof getComputedStyle === 'function') {
                            fromVal = getComputedStyle(base._el).getPropertyValue(kebab) || '';
                        }
                        var toVal = sVal;
                        if (!toVal && base._el && typeof getComputedStyle === 'function') {
                            toVal = getComputedStyle(base._el).getPropertyValue(kebab) || '';
                        }
                        var resolveCssWide = function(val) {
                            if (val === 'initial' || val === 'unset') {
                                if (kebab.startsWith('margin') || kebab.startsWith('padding') || kebab.startsWith('border')) {
                                    return '0px';
                                }
                                if (kebab === 'top' || kebab === 'right' || kebab === 'bottom' || kebab === 'left') {
                                    return 'auto';
                                }
                                if (kebab === 'opacity') return '1';
                                if (kebab === 'color') return 'rgb(0, 0, 0)';
                            } else if (val === 'inherit') {
                                var parentCs = (base._el && base._el.parentElement && typeof getComputedStyle === 'function') ? getComputedStyle(base._el.parentElement) : null;
                                if (parentCs) {
                                    return parentCs.getPropertyValue(kebab) || ((kebab === 'top' || kebab === 'right' || kebab === 'bottom' || kebab === 'left') ? 'auto' : '0px');
                                }
                                return (kebab === 'top' || kebab === 'right' || kebab === 'bottom' || kebab === 'left') ? 'auto' : '0px';
                            }
                            return val;
                        };
                        if (!fromVal && kebab === 'transform') fromVal = 'none';
                        if (!fromVal && (kebab === 'left' || kebab === 'top' || kebab === 'right' || kebab === 'bottom')) fromVal = '0px';
                        fromVal = resolveCssWide(fromVal);
                        toVal = resolveCssWide(toVal);
                        var canInterpolate = function(a, b) {
                            if (!a || !b || a === b) return false;
                            if (kebab === 'transform' || /translateX/i.test(a) || /translateX/i.test(b) || a === 'none' || b === 'none') return true;
                            var isLength = function(v) {
                                return typeof v === 'string' && /^-?\d+(\.\d+)?(px|%|em|rem|vh|vw|pt|pc|in|cm|mm)$/.test(v.trim());
                            };
                            var isNum = function(v) {
                                return typeof v === 'string' && /^-?\d+(\.\d+)?$/.test(v.trim());
                            };
                            var isColor = function(v) {
                                return typeof v === 'string' && (v.startsWith('rgb') || v.startsWith('#') || v.startsWith('hsl'));
                            };
                            if (isLength(a) && isLength(b)) return true;
                            if (isNum(a) && isNum(b)) return true;
                            if (isColor(a) && isColor(b)) return true;
                            if (a.indexOf(' ') !== -1 || b.indexOf(' ') !== -1) {
                                var pa = a.trim().split(/\s+/);
                                var pb = b.trim().split(/\s+/);
                                if (pa.length === pb.length && pa.every(isLength) && pb.every(isLength)) return true;
                            }
                            return true;
                        };
                        if (fromVal && toVal && fromVal !== toVal && (canInterpolate(fromVal, toVal) || transBehavior === 'allow-discrete')) {
                            _startTransitionOnElement(base._el, kebab, fromVal, toVal);
                        } else if (base._el && base._el._activeTransitions) {
                            delete base._el._activeTransitions[kebab];
                        }
                    }
                }
            }

            if (sVal === "") {
                if (kebab === 'all') {
                    base._all = "";
                } else if (kebab === 'flex') {
                    delete base._props['flex-grow'];
                    delete base._props['flex-shrink'];
                    delete base._props['flex-basis'];
                    delete base.flexGrow; delete base.flexShrink; delete base.flexBasis;
                    delete base['flex-grow']; delete base['flex-shrink']; delete base['flex-basis'];
                } else if (kebab === 'flex-flow') {
                    delete base._props['flex-direction'];
                    delete base._props['flex-wrap'];
                    delete base.flexDirection; delete base.flexWrap;
                    delete base['flex-direction']; delete base['flex-wrap'];
                } else if (kebab === 'margin') {
                    delete base._props['margin-top'];
                    delete base._props['margin-right'];
                    delete base._props['margin-bottom'];
                    delete base._props['margin-left'];
                    delete base.marginTop; delete base.marginRight; delete base.marginBottom; delete base.marginLeft;
                    delete base['margin-top']; delete base['margin-right']; delete base['margin-bottom']; delete base['margin-left'];
                } else if (kebab === 'padding') {
                    delete base._props['padding-top'];
                    delete base._props['padding-right'];
                    delete base._props['padding-bottom'];
                    delete base._props['padding-left'];
                    delete base.paddingTop; delete base.paddingRight; delete base.paddingBottom; delete base.paddingLeft;
                    delete base['padding-top']; delete base['padding-right']; delete base['padding-bottom']; delete base['padding-left'];
                } else if (kebab === 'overflow') {
                    delete base._props['overflow-x'];
                    delete base._props['overflow-y'];
                    delete base.overflowX; delete base.overflowY;
                    delete base['overflow-x']; delete base['overflow-y'];
                } else if (kebab === 'inset-block') {
                    delete base._props['inset-block-start'];
                    delete base._props['inset-block-end'];
                    delete base.insetBlockStart; delete base.insetBlockEnd;
                    delete base['inset-block-start']; delete base['inset-block-end'];
                } else if (kebab === 'inset-inline') {
                    delete base._props['inset-inline-start'];
                    delete base._props['inset-inline-end'];
                    delete base.insetInlineStart; delete base.insetInlineEnd;
                    delete base['inset-inline-start']; delete base['inset-inline-end'];
                } else if (kebab === 'inset') {
                    delete base._props['top']; delete base._props['right']; delete base._props['bottom']; delete base._props['left'];
                    delete base._props['inset-block-start']; delete base._props['inset-block-end'];
                    delete base._props['inset-inline-start']; delete base._props['inset-inline-end'];
                } else if (kebab === 'text-decoration') {
                    delete base._props['text-decoration-line'];
                    delete base._props['text-decoration-thickness'];
                    delete base._props['text-decoration-style'];
                    delete base._props['text-decoration-color'];
                } else if (kebab === 'place-self') {
                    delete base._props['align-self'];
                    delete base._props['justify-self'];
                } else if (kebab === 'place-items') {
                    delete base._props['align-items'];
                    delete base._props['justify-items'];
                } else if (kebab === 'place-content') {
                    delete base._props['align-content'];
                    delete base._props['justify-content'];
                }
                delete base._props[kebab];
                if (base._priorities) delete base._priorities[kebab];
                syncToDom();
                return;
            }

            if (sVal === 'inherit' || sVal === 'initial' || sVal === 'unset' || sVal === 'revert' || sVal === 'revert-layer' || sVal === 'revert-rule' || sVal.startsWith('var(')) {
                var applyKW = function(propKey) {
                    base._props[propKey] = sVal;
                    if (prioNorm === 'important') base._priorities[propKey] = 'important';
                    else if (base._priorities) delete base._priorities[propKey];
                };
                if (kebab === 'all') {
                    base._all = sVal;
                }
                if (kebab === 'flex') {
                    delete base._props['flex-grow'];
                    delete base._props['flex-shrink'];
                    delete base._props['flex-basis'];
                }
                if (kebab === 'margin') {
                    applyKW('margin-top');
                    applyKW('margin-right');
                    applyKW('margin-bottom');
                    applyKW('margin-left');
                }
                if (kebab === 'padding') {
                    applyKW('padding-top');
                    applyKW('padding-right');
                    applyKW('padding-bottom');
                    applyKW('padding-left');
                }
                if (kebab === 'place-self') {
                    applyKW('align-self');
                    applyKW('justify-self');
                } else if (kebab === 'place-items') {
                    applyKW('align-items');
                    applyKW('justify-items');
                } else if (kebab === 'place-content') {
                    applyKW('align-content');
                    applyKW('justify-content');
                } else {
                    applyKW(kebab);
                }
                syncToDom();
                return;
            }

            if (typeof _parseCssDeclaration === 'function') {
                var decls = _parseCssDeclaration(kebab, sVal);
                if (!decls || decls.length === 0) {
                    // Invalid CSS declaration under W3C grammar: ignore silently
                    return;
                }
                if (kebab === 'all') {
                    base._all = sVal;
                }
                if (kebab === 'flex' || kebab === 'margin' || kebab === 'padding' || kebab === 'flex-flow' || kebab === 'inset' || kebab === 'inset-block' || kebab === 'inset-inline' || kebab === 'overflow' || kebab === 'text-decoration' || kebab === 'place-self' || kebab === 'place-items' || kebab === 'place-content') {
                    delete base._props[kebab];
                    if (base._priorities) delete base._priorities[kebab];
                }
                for (var i = 0; i < decls.length; i++) {
                    var dName = decls[i][0];
                    var dVal = decls[i][1];
                    base._props[dName] = dVal;
                    if (prioNorm === 'important') base._priorities[dName] = 'important';
                    else if (base._priorities) delete base._priorities[dName];
                }
            } else {
                base._props[kebab] = sVal;
                if (prioNorm === 'important') base._priorities[kebab] = 'important';
                else if (base._priorities) delete base._priorities[kebab];
            }
            syncToDom();
        };

        base.removeProperty = function(p) {
            if (!p) return "";
            var raw = String(p).trim();
            if (raw.startsWith('--')) {
                var prevCustom = base.getPropertyValue(raw);
                if (base._props) delete base._props[raw];
                syncToDom();
                return prevCustom;
            }
            var kebab = raw.replace(/([a-z0-9])([A-Z])/g, '$1-$2').toLowerCase();
            kebab = WEBKIT_ALIASES[kebab] || kebab;
            if (kebab === 'css-float') kebab = 'float';
            var prev = base.getPropertyValue(kebab);
            base.setProperty(kebab, "");
            return prev;
        };

        base.item = function(idx) {
            var keys = base._props ? Object.keys(base._props) : [];
            var i = Number(idx);
            return (i >= 0 && i < keys.length) ? keys[i] : "";
        };

