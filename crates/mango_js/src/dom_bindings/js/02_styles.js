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
        "justify-content", "align-items", "align-self", "align-content", "justify-items", "justify-self", "order",
        "gap", "row-gap", "column-gap",
        "grid", "grid-template-columns", "grid-template-rows", "grid-template-areas", "grid-column", "grid-row",
        "grid-area", "grid-gap", "grid-row-gap", "grid-column-gap", "grid-auto-flow", "grid-auto-rows", "grid-auto-columns",
        "overflow", "overflow-x", "overflow-y", "box-sizing", "box-shadow", "clip", "clip-path",
        "filter", "backdrop-filter", "mix-blend-mode", "isolation", "pointer-events", "cursor", "user-select",
        "outline", "outline-width", "outline-style", "outline-color", "outline-offset",
        "aspect-ratio", "content", "vertical-align", "float", "clear", "will-change", "contain", "content-visibility",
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
        "accent-color", "appearance", "all", "color-scheme", "field-sizing", "forced-color-adjust", "interpolate-size", "touch-action",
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
            if (inlineT) {
                var p = _parseTransitionShorthand(inlineT);
                if (p && (p.property === 'all' || p.property === prop)) return p;
            }
        }
        var doc = el.ownerDocument || (typeof document !== 'undefined' ? document : null);
        if (!doc) return null;
        var styleNodes = (typeof doc.querySelectorAll === 'function') ? doc.querySelectorAll('style') : [];
        for (var sIdx = 0; sIdx < styleNodes.length; sIdx++) {
            var txt = styleNodes[sIdx].textContent || '';
            var ruleRegex = /([^{}]+)\{([^}]+)\}/g;
            var m;
            while ((m = ruleRegex.exec(txt)) !== null) {
                var sel = m[1].trim();
                var body = m[2];
                var matchesSel = false;
                if (pseudo) {
                    var normP = '::' + String(pseudo).replace(/^:+/, '');
                    if (sel.indexOf(normP) !== -1 || (normP === '::before' && sel.indexOf(':before') !== -1) || (normP === '::after' && sel.indexOf(':after') !== -1)) {
                        var baseSel = sel.replace(/::?(?:before|after)/g, '').trim();
                        if (!baseSel || (el.id && baseSel.indexOf('#' + el.id) !== -1) || (typeof el.matches === 'function' && el.matches(baseSel))) {
                            matchesSel = true;
                        }
                    }
                } else {
                    if (sel.indexOf('::') === -1 && sel.indexOf(':before') === -1 && sel.indexOf(':after') === -1) {
                        if ((el.id && sel.indexOf('#' + el.id) !== -1) || (typeof el.matches === 'function' && el.matches(sel))) {
                            matchesSel = true;
                        }
                    }
                }
                if (matchesSel) {
                    var transMatch = /(?:^|;)\s*transition\s*:\s*([^;]+)/i.exec(body);
                    if (transMatch) {
                        var p = _parseTransitionShorthand(transMatch[1]);
                        if (p && (p.property === 'all' || p.property === prop)) return p;
                    }
                    var durMatch = /(?:^|;)\s*transition-duration\s*:\s*([^;]+)/i.exec(body);
                    if (durMatch) {
                        var propMatch = /(?:^|;)\s*transition-property\s*:\s*([^;]+)/i.exec(body);
                        var tp = propMatch ? propMatch[1].trim() : 'all';
                        if (tp === 'all' || tp === prop) {
                            var tfMatch = /(?:^|;)\s*transition-timing-function\s*:\s*([^;]+)/i.exec(body);
                            var tdMatch = /(?:^|;)\s*transition-delay\s*:\s*([^;]+)/i.exec(body);
                            return {
                                property: tp,
                                duration: _parseDuration(durMatch[1]),
                                delay: tdMatch ? _parseDuration(tdMatch[1]) : 0,
                                timing: tfMatch ? tfMatch[1].trim() : 'ease'
                            };
                        }
                    }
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

    function _checkClassChangeTransitions(el) {
        if (!el) return;
        var doc = el.ownerDocument || (typeof document !== 'undefined' ? document : null);
        if (!doc) return;
        var styleNodes = (typeof doc.querySelectorAll === 'function') ? doc.querySelectorAll('style') : [];
        for (var sIdx = 0; sIdx < styleNodes.length; sIdx++) {
            var txt = styleNodes[sIdx].textContent || '';
            var ruleRegex = /([^{}]+)\{([^}]+)\}/g;
            var m;
            while ((m = ruleRegex.exec(txt)) !== null) {
                var sel = m[1].trim();
                var body = m[2];
                if (sel.indexOf('::before') !== -1 || sel.indexOf(':before') !== -1) {
                    var baseSel = sel.replace(/::?before/g, '').trim();
                    if (baseSel) {
                        var isMatch = false;
                        if (typeof el.matches === 'function') {
                            try { isMatch = el.matches(baseSel); } catch(e) {}
                        }
                        if (!isMatch && el.id) {
                            var parts = baseSel.split('.');
                            if (parts[0] === '#' + el.id) {
                                var allCls = true;
                                for (var pi = 1; pi < parts.length; pi++) {
                                    if (!el.classList || !el.classList.contains(parts[pi])) { allCls = false; break; }
                                }
                                if (allCls) isMatch = true;
                            }
                        }
                        if (isMatch) {
                            var leftMatch = /(?:^|;)\s*left\s*:\s*([^;]+)/i.exec(body);
                            if (leftMatch) {
                                var toVal = leftMatch[1].trim();
                                _startTransitionOnElement(el, 'left', '0px', toVal, '::before');
                            }
                            var transFormMatch = /(?:^|;)\s*transform\s*:\s*([^;]+)/i.exec(body);
                            if (transFormMatch) {
                                var toVal = transFormMatch[1].trim();
                                _startTransitionOnElement(el, 'transform', 'none', toVal, '::before');
                            }
                        }
                    }
                }
            }
        }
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
            if (initialProp && initialValue) base._props[initialProp] = initialValue;
        }

        function syncToDom() {
            if (base._syncing) return;
            base._syncing = true;
            try {
                var str = "";
                for (var k in base._props) {
                    if (base._props.hasOwnProperty(k) && base._props[k] !== undefined && base._props[k] !== null && base._props[k] !== "") {
                        str += k + ": " + base._props[k] + "; ";
                    }
                }
                var trimmed = str.trim();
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
            if (kebab === 'margin-trim') {
                var mt = base._props && base._props['margin-trim'];
                if (mt === 'block-start block-end' || mt === 'block-end block-start') return 'block';
                return mt || "";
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
            return "";
        };

        base.setProperty = function(p, v, priority) {
            if (!p) return;
            var raw = String(p).trim();
            if (raw.startsWith('--')) {
                var sVal = (v === null || v === undefined) ? "" : String(v).trim();
                if (!base._props) base._props = {};
                if (sVal === "") {
                    delete base._props[raw];
                } else {
                    base._props[raw] = sVal;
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
                }
                delete base._props[kebab];
                syncToDom();
                return;
            }

            if (sVal === 'inherit' || sVal === 'initial' || sVal === 'unset' || sVal.startsWith('var(')) {
                if (kebab === 'all') {
                    base._all = sVal;
                }
                if (kebab === 'flex') {
                    delete base._props['flex-grow'];
                    delete base._props['flex-shrink'];
                    delete base._props['flex-basis'];
                }
                if (kebab === 'margin') {
                    base._props['margin-top'] = sVal;
                    base._props['margin-right'] = sVal;
                    base._props['margin-bottom'] = sVal;
                    base._props['margin-left'] = sVal;
                }
                if (kebab === 'padding') {
                    base._props['padding-top'] = sVal;
                    base._props['padding-right'] = sVal;
                    base._props['padding-bottom'] = sVal;
                    base._props['padding-left'] = sVal;
                }
                base._props[kebab] = sVal;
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
                if (kebab === 'flex' || kebab === 'margin' || kebab === 'padding' || kebab === 'flex-flow' || kebab === 'inset' || kebab === 'inset-block' || kebab === 'inset-inline' || kebab === 'overflow' || kebab === 'text-decoration') {
                    delete base._props[kebab];
                }
                for (var i = 0; i < decls.length; i++) {
                    var dName = decls[i][0];
                    var dVal = decls[i][1];
                    base._props[dName] = dVal;
                }
            } else {
                base._props[kebab] = sVal;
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

        Object.defineProperty(base, 'cssText', {
            get: function() {
                var str = "";
                if (base._props) {
                    for (var k in base._props) {
                        if (base._props.hasOwnProperty(k) && base._props[k] !== undefined && base._props[k] !== null && base._props[k] !== "") {
                            str += k + ": " + base._props[k] + "; ";
                        }
                    }
                }
                return str.trim();
            },
            set: function(val) {
                base._props = {};
                var s = (val === null || val === undefined) ? "" : String(val);
                if (s) {
                    var decls = s.split(';');
                    for (var i = 0; i < decls.length; i++) {
                        var d = decls[i].trim();
                        if (!d) continue;
                        var colon = d.indexOf(':');
                        if (colon !== -1) {
                            var k = d.slice(0, colon).trim().toLowerCase();
                            var v = d.slice(colon + 1).trim();
                            base._props[k] = v;
                        }
                    }
                }
                syncToDom();
            },
            configurable: true,
            enumerable: true
        });

        Object.defineProperty(base, 'length', {
            get: function() {
                return base._props ? Object.keys(base._props).length : 0;
            },
            configurable: true,
            enumerable: false
        });

        Object.defineProperty(base, 'cssFloat', {
            get: function() { return base.getPropertyValue('float'); },
            set: function(v) { base.setProperty('float', v); },
            configurable: true,
            enumerable: true
        });

        var rawStyle = null;
        if (el && typeof el.getAttribute === 'function') {
            rawStyle = el.getAttribute("style");
        }
        if ((rawStyle === null || rawStyle === undefined)
            && nodeId !== undefined && typeof _getAttribute === 'function') {
            rawStyle = _getAttribute(nodeId, "style");
        }
        if (rawStyle) {
            var decls = rawStyle.split(';');
            for (var i = 0; i < decls.length; i++) {
                var d = decls[i].trim();
                if (!d) continue;
                var colon = d.indexOf(':');
                if (colon !== -1) {
                    var prop = d.slice(0, colon).trim().toLowerCase();
                    var val = d.slice(colon + 1).trim();
                    base._props[prop] = val;
                }
            }
        }

        return new Proxy(base, {
            get: function(target, prop, receiver) {
                if (typeof prop === 'string') {
                    if (prop.startsWith('_')) {
                        return target[prop];
                    }
                    if (prop === 'cssFloat') {
                        return target.getPropertyValue('float');
                    }
                    if (prop in target && typeof target[prop] === 'function') return target[prop];
                    var kebab = prop.replace(/([A-Z])/g, '-$1').toLowerCase();
                    if (kebab === 'css-float') kebab = 'float';
                    var val = target.getPropertyValue(kebab);
                    if (val !== "") return val;
                    if (target._props && target._props[prop] !== undefined) return target._props[prop];
                    if (target._props && target._props[kebab] !== undefined) return target._props[kebab];
                    if (prop in target) return target[prop];
                    var idx = Number(prop);
                    if (Number.isInteger(idx) && idx >= 0 && String(idx) === prop) {
                        var keys = target._props ? Object.keys(target._props) : [];
                        return keys[idx] || "";
                    }
                    if (_isCssProperty(kebab) || _isCssProperty(prop)) {
                        return "";
                    }
                }
                if (prop === Symbol.iterator) {
                    return function*() {
                        var keys = target._props ? Object.keys(target._props) : [];
                        for (var i = 0; i < keys.length; i++) {
                            yield keys[i];
                        }
                    };
                }
                return target[prop];
            },
            set: function(target, prop, value, receiver) {
                if (prop === 'cssText') {
                    target.cssText = value;
                    return true;
                }
                if (prop === 'cssFloat') {
                    target.setProperty('float', value);
                    return true;
                }
                if (typeof prop === 'string') {
                    if (prop.startsWith('_') || typeof target[prop] === 'function') {
                        target[prop] = value;
                        return true;
                    }
                    target.setProperty(prop, value);
                    return true;
                }
                target[prop] = value;
                return true;
            },
            has: function(target, prop) {
                if (typeof prop === 'string') {
                    if (prop.startsWith('_')) return prop in target;
                    if (prop in target) return true;
                    var kebab = prop.replace(/([A-Z])/g, '-$1').toLowerCase();
                    if (kebab === 'css-float') kebab = 'float';
                    return _isCssProperty(kebab) || _isCssProperty(prop);
                }
                return prop in target;
            }
        });
    }

    function _createClassList(nodeId, el) {
        var proto = (typeof globalThis.DOMTokenList !== 'undefined') ? globalThis.DOMTokenList.prototype : Object.prototype;
        var base = Object.create(proto);

        function getClassStr() {
            if (nodeId !== undefined && nodeId !== null && typeof _getAttribute === 'function') {
                var s = _getAttribute(nodeId, "class");
                return (s !== null && s !== undefined) ? s : "";
            }
            if (el && typeof el.getAttribute === 'function' && el._nodeId !== undefined) {
                var s = el.getAttribute("class");
                return (s !== null && s !== undefined) ? s : "";
            }
            return (el && el._className) || "";
        }
        function hasClassAttr() {
            if (nodeId !== undefined && nodeId !== null && typeof _getAttribute === 'function') {
                return _getAttribute(nodeId, "class") !== null;
            }
            if (el && typeof el.hasAttribute === 'function' && el._nodeId !== undefined) {
                return el.hasAttribute("class");
            }
            return !!(el && el._className !== undefined && el._className !== null);
        }
        function setClassStr(val) {
            if (nodeId !== undefined && nodeId !== null && typeof _setAttribute === 'function') {
                _setAttribute(nodeId, "class", val);
            }
            if (el && typeof el.setAttribute === 'function') {
                el.setAttribute("class", val);
            }
            if (el) el._className = val;
        }
        function getTokens() {
            var cur = getClassStr();
            if (!cur) return [];
            var raw = cur.replace(/^[ \t\r\n\f]+|[ \t\r\n\f]+$/g, '').split(/[ \t\r\n\f]+/).filter(Boolean);
            var res = [];
            for (var i = 0; i < raw.length; i++) {
                if (res.indexOf(raw[i]) === -1) res.push(raw[i]);
            }
            return res;
        }
        function setTokens(tokens) {
            if (tokens.length === 0 && !hasClassAttr()) {
                return;
            }
            setClassStr(tokens.join(" "));
            if (el) _checkClassChangeTransitions(el);
        }

        function validateTokensAll(args) {
            var list = [];
            for (var i = 0; i < args.length; i++) {
                var t = String(args[i]);
                if (t === "") throw new (globalThis.DOMException || Error)("The token provided must not be empty.", "SyntaxError");
                list.push(t);
            }
            for (var i = 0; i < list.length; i++) {
                if (/[\t\n\f\r ]/.test(list[i])) throw new (globalThis.DOMException || Error)("The token provided contains HTML space characters, which are not valid in tokens.", "InvalidCharacterError");
            }
            return list;
        }

        base.item = function(index) {
            var tokens = getTokens();
            var i = Number(index);
            if (isNaN(i) || i < 0 || i >= tokens.length) return null;
            return tokens[i];
        };
        base.contains = function(cls) {
            var t = String(cls);
            if (t === "" || /[\t\n\f\r ]/.test(t)) return false;
            var tokens = getTokens();
            return tokens.indexOf(t) !== -1;
        };
        base.add = function() {
            var toAdd = validateTokensAll(arguments);
            var tokens = getTokens();
            for (var i = 0; i < toAdd.length; i++) {
                var token = toAdd[i];
                if (tokens.indexOf(token) === -1) {
                    tokens.push(token);
                }
            }
            setTokens(tokens);
        };
        base.remove = function() {
            var toRemove = validateTokensAll(arguments);
            var tokens = getTokens();
            for (var i = 0; i < toRemove.length; i++) {
                var token = toRemove[i];
                var idx = tokens.indexOf(token);
                while (idx !== -1) {
                    tokens.splice(idx, 1);
                    idx = tokens.indexOf(token);
                }
            }
            setTokens(tokens);
        };
        base.toggle = function(cls, force) {
            var token = validateTokensAll([cls])[0];
            var tokens = getTokens();
            var idx = tokens.indexOf(token);
            if (force === undefined) {
                if (idx !== -1) {
                    tokens.splice(idx, 1);
                    setTokens(tokens);
                    return false;
                } else {
                    tokens.push(token);
                    setTokens(tokens);
                    return true;
                }
            } else if (force) {
                if (idx === -1) {
                    tokens.push(token);
                    setTokens(tokens);
                }
                return true;
            } else {
                if (idx !== -1) {
                    tokens.splice(idx, 1);
                    setTokens(tokens);
                }
                return false;
            }
        };
        base.replace = function(oldToken, newToken) {
            var tokensValidated = validateTokensAll([oldToken, newToken]);
            var oldT = tokensValidated[0];
            var newT = tokensValidated[1];
            var tokens = getTokens();
            var idx = tokens.indexOf(oldT);
            if (idx === -1) return false;
            var existingNew = tokens.indexOf(newT);
            if (existingNew !== -1 && existingNew !== idx) {
                if (existingNew < idx) {
                    tokens.splice(idx, 1);
                } else {
                    tokens[idx] = newT;
                    tokens.splice(existingNew, 1);
                }
            } else {
                tokens[idx] = newT;
            }
            setTokens(tokens);
            return true;
        };
        base.supports = function() {
            throw new TypeError("DOMTokenList has no supported tokens");
        };
        base.toString = function() { return getClassStr(); };
        base.forEach = function(callback, thisArg) {
            var tokens = getTokens();
            for (var i = 0; i < tokens.length; i++) {
                callback.call(thisArg, tokens[i], i, this);
            }
        };
        base.entries = function() {
            var tokens = getTokens();
            var i = 0;
            return {
                next: function() {
                    if (i < tokens.length) {
                        return { value: [i, tokens[i++]], done: false };
                    }
                    return { value: undefined, done: true };
                },
                [Symbol.iterator]: function() { return this; }
            };
        };
        base.keys = function() {
            var tokens = getTokens();
            var i = 0;
            return {
                next: function() {
                    if (i < tokens.length) {
                        return { value: i++, done: false };
                    }
                    return { value: undefined, done: true };
                },
                [Symbol.iterator]: function() { return this; }
            };
        };
        base.values = function() {
            var tokens = getTokens();
            var i = 0;
            return {
                next: function() {
                    if (i < tokens.length) {
                        return { value: tokens[i++], done: false };
                    }
                    return { value: undefined, done: true };
                },
                [Symbol.iterator]: function() { return this; }
            };
        };
        base[Symbol.iterator] = function() {
            return this.values();
        };
        base[Symbol.toStringTag] = 'DOMTokenList';

        return new Proxy(base, {
            get: function(target, prop, receiver) {
                if (prop === 'length') {
                    return getTokens().length;
                }
                if (prop === 'value') {
                    return getClassStr();
                }
                if (typeof prop === 'string') {
                    var idx = Number(prop);
                    if (Number.isInteger(idx) && idx >= 0 && String(idx) === prop) {
                        var tokens = getTokens();
                        return tokens[idx];
                    }
                }
                if (prop in target) {
                    return target[prop];
                }
                return undefined;
            },
            set: function(target, prop, value) {
                if (prop === 'value') {
                    setClassStr(String(value));
                    return true;
                }
                target[prop] = value;
                return true;
            },
            has: function(target, prop) {
                if (prop === 'length' || prop === 'value') return true;
                if (typeof prop === 'string') {
                    var idx = Number(prop);
                    if (Number.isInteger(idx) && idx >= 0 && String(idx) === prop) {
                        return idx < getTokens().length;
                    }
                }
                return prop in target;
            },
            ownKeys: function(target) {
                var keys = Reflect.ownKeys(target);
                var tokens = getTokens();
                for (var i = 0; i < tokens.length; i++) {
                    var s = String(i);
                    if (keys.indexOf(s) === -1) keys.push(s);
                }
                if (keys.indexOf('length') === -1) keys.push('length');
                if (keys.indexOf('value') === -1) keys.push('value');
                return keys;
            },
            getOwnPropertyDescriptor: function(target, prop) {
                if (prop === 'length') {
                    return { value: getTokens().length, writable: false, enumerable: false, configurable: true };
                }
                if (prop === 'value') {
                    return { value: getClassStr(), writable: true, enumerable: true, configurable: true };
                }
                if (typeof prop === 'string') {
                    var idx = Number(prop);
                    if (Number.isInteger(idx) && idx >= 0 && String(idx) === prop) {
                        var tokens = getTokens();
                        if (idx < tokens.length) {
                            return { value: tokens[idx], writable: false, enumerable: true, configurable: true };
                        }
                    }
                }
                return Object.getOwnPropertyDescriptor(target, prop);
            }
        });
    }

    function _getTransitionSpec(el, propName) {
        if (!el) return null;
        var t = (el.style && el.style.transition) || '';
        if (t === 'none') t = '';
        if (!t && typeof window !== 'undefined' && window.getComputedStyle) {
            try {
                var cs = window.getComputedStyle(el);
                var cand = (cs && (cs.transition || cs.transitionProperty)) || '';
                if (cand && cand !== 'none') t = cand;
            } catch(e) {}
        }
        if (!t || t === 'none') {
            t = '';
            var styles = (typeof document !== 'undefined' && document.querySelectorAll) ? document.querySelectorAll('style') : [];
            if (styles && styles.length > 0) {
                for (var i = 0; i < styles.length; i++) {
                    var text = (styles[i].innerHTML !== undefined && styles[i].innerHTML !== '')
                        ? styles[i].innerHTML
                        : (styles[i].textContent || styles[i].innerText || '');
                    if (text.indexOf(propName) !== -1) {
                        var parts = text.split('}');
                        for (var j = 0; j < parts.length; j++) {
                            var rule = parts[j];
                            if (rule.indexOf(propName) !== -1) {
                                var brace = rule.indexOf('{');
                                if (brace !== -1) {
                                    var sel = rule.substring(0, brace).trim();
                                    var matched = false;
                                    var tested = false;
                                    try {
                                        if (typeof el.matches === 'function') {
                                            matched = el.matches(sel);
                                            tested = true;
                                        }
                                    } catch(e) {}
                                    if (!tested) {
                                        if (el.id && sel === ('#' + el.id)) matched = true;
                                        else if (sel === '[popover]' && (el.hasAttribute('popover') || el.popover !== null)) matched = true;
                                        else if (el.className && el.className.split(/\s+/).some(function(c) { return c && sel === ('.' + c); })) matched = true;
                                    }
                                    if (matched) {
                                        t += ' ' + rule.substring(brace + 1);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        if (t.indexOf(propName) !== -1) {
            var isAllowDiscrete = t.indexOf('allow-discrete') !== -1;
            var isStepEnd = t.indexOf('step-end') !== -1;
            var matchDur = /(\d+(?:\.\d+)?)\s*(s|ms)/.exec(t);
            var durationMs = 0;
            if (matchDur) {
                durationMs = parseFloat(matchDur[1]) * (matchDur[2] === 's' ? 1000 : 1);
            }
            return {
                hasTransition: true,
                allowDiscrete: isAllowDiscrete || isStepEnd,
                stepEnd: isStepEnd,
                durationMs: durationMs
            };
        }
        return null;
    }
    try { globalThis._getTransitionSpec = _getTransitionSpec; } catch(e) {}
