    // ── 25. Image / Audio constructors ────────────────────────────────────────
    var _HTMLImageElement = globalThis.HTMLImageElement || function HTMLImageElement() {
        return Reflect.construct(globalThis.HTMLElement, arguments, new.target);
    };
    globalThis.Image = function Image(width, height) {
        var img = (typeof document !== 'undefined' && document.createElement) ? document.createElement('img') : Object.create(_HTMLImageElement.prototype);
        if (width  !== undefined) img.width  = width;
        if (height !== undefined) img.height = height;
        return img;
    };
    globalThis.Image.prototype = _HTMLImageElement.prototype;
    globalThis.HTMLImageElement = _HTMLImageElement;

    var _HTMLAudioElement = globalThis.HTMLAudioElement || function HTMLAudioElement() {
        return Reflect.construct(globalThis.HTMLElement, arguments, new.target);
    };
    globalThis.Audio = function Audio(src) {
        var audio = (typeof document !== 'undefined' && document.createElement) ? document.createElement('audio') : Object.create(_HTMLAudioElement.prototype);
        if (src !== undefined) audio.src = src;
        return audio;
    };
    globalThis.Audio.prototype = _HTMLAudioElement.prototype;
    globalThis.HTMLAudioElement = _HTMLAudioElement;

    // ── 26. Observers ─────────────────────────────────────────────────────────
    function MutationRecord(type, target) {
        this.type = type;
        this.target = target;
        this.addedNodes = [];
        this.removedNodes = [];
        this.previousSibling = null;
        this.nextSibling = null;
        this.attributeName = null;
        this.attributeNamespace = null;
        this.oldValue = null;
    }
    MutationRecord.prototype[Symbol.toStringTag] = 'MutationRecord';
    globalThis.MutationRecord = MutationRecord;
    if (globalThis.window) globalThis.window.MutationRecord = MutationRecord;

    // All observers, in creation order. Notifications are always delivered in this
    // order, regardless of which observer happened to receive a record first.
    var _mutationObservers = [];
    var _mutationMicrotaskQueued = false;

    function _queueMutationObserverMicrotask() {
        if (_mutationMicrotaskQueued) return;
        _mutationMicrotaskQueued = true;
        var deliver = function() {
            _mutationMicrotaskQueued = false;
            var observers = _mutationObservers.slice();
            for (var i = 0; i < observers.length; i++) {
                var obs = observers[i];
                if (!obs._pending) continue;
                obs._pending = false;
                var records = obs.takeRecords();
                obs._transient = [];
                if (records.length > 0) {
                    try {
                        obs._cb(records, obs);
                    } catch(e) {
                        if (typeof console !== 'undefined' && console.error) console.error(e);
                    }
                }
            }
        };
        if (typeof queueMicrotask === 'function') {
            queueMicrotask(deliver);
        } else if (typeof Promise !== 'undefined') {
            Promise.resolve().then(deliver);
        } else if (typeof setTimeout !== 'undefined') {
            setTimeout(deliver, 0);
        } else {
            deliver();
        }
    }

    function MutationObserver(cb) {
        if (typeof cb !== 'function') throw new TypeError("MutationObserver callback must be a function");
        this._cb = cb;
        this._observations = [];
        this._transient = [];
        this._records = [];
        this._pending = false;
    }
    MutationObserver.prototype.observe = function(target, options) {
        if (!target || (typeof target !== 'object' && typeof target !== 'function')) {
            throw new TypeError("Failed to execute 'observe' on 'MutationObserver': parameter 1 is not of type 'Node'.");
        }
        var opts = options || {};
        var childList = Boolean(opts.childList);
        var attributes = Boolean(opts.attributes);
        var characterData = Boolean(opts.characterData);
        var subtree = Boolean(opts.subtree);
        var attributeOldValue = Boolean(opts.attributeOldValue);
        var characterDataOldValue = Boolean(opts.characterDataOldValue);
        var attributeFilter = opts.attributeFilter;

        if (('attributeOldValue' in opts || 'attributeFilter' in opts) && !('attributes' in opts)) {
            attributes = true;
        }
        if ('characterDataOldValue' in opts && !('characterData' in opts)) {
            characterData = true;
        }
        if (!childList && !attributes && !characterData) {
            throw new TypeError("At least one of childList, attributes, or characterData must be true");
        }
        if (opts.attributeOldValue && !attributes) {
            throw new TypeError("attributeOldValue cannot be true when attributes is false");
        }
        if ('attributeFilter' in opts && !attributes) {
            throw new TypeError("attributeFilter cannot be specified when attributes is false");
        }
        if (opts.characterDataOldValue && !characterData) {
            throw new TypeError("characterDataOldValue cannot be true when characterData is false");
        }

        var normalizedOpts = {
            childList: childList,
            attributes: attributes,
            characterData: characterData,
            subtree: subtree,
            attributeOldValue: attributeOldValue,
            characterDataOldValue: characterDataOldValue,
            attributeFilter: attributeFilter
        };
        this._observations = this._observations.filter(function(o) { return o.target !== target; });
        this._observations.push({ target: target, options: normalizedOpts });
        if (_mutationObservers.indexOf(this) === -1) {
            _mutationObservers.push(this);
        }
    };
    MutationObserver.prototype.disconnect = function() {
        this._observations = [];
        this._transient = [];
        this._records = [];
        this._pending = false;
        var self = this;
        _mutationObservers = _mutationObservers.filter(function(o) { return o !== self; });
    };
    MutationObserver.prototype.takeRecords = function() {
        var recs = this._records.slice();
        this._records = [];
        return recs;
    };
    MutationObserver.prototype._queueRecord = function(record) {
        this._records.push(record);
        this._pending = true;
        _queueMutationObserverMicrotask();
    };
    MutationObserver.prototype[Symbol.toStringTag] = 'MutationObserver';
    globalThis.MutationObserver = MutationObserver;
    if (globalThis.window) globalThis.window.MutationObserver = MutationObserver;

    globalThis._reportDOMMutation = function(detail) {
        globalThis._domMutationVersion = (globalThis._domMutationVersion || 0) + 1;
        if (_mutationObservers.length === 0) return;
        for (var i = 0; i < _mutationObservers.length; i++) {
            var obs = _mutationObservers[i];
            if (obs._observations.length === 0) continue;
            var wantChildList = false, wantAttrs = false, wantCharData = false;
            var wantAttrOld = false, wantCharOld = false;
            var matchedAny = false;
            for (var j = 0; j < obs._observations.length; j++) {
                var ob = obs._observations[j];
                var matchesTarget = (ob.target === detail.target);
                if (!matchesTarget && ob.options.subtree && ob.target.contains) {
                    matchesTarget = ob.target.contains(detail.target);
                }
                if (!matchesTarget) {
                    // Transient registered observers keep a removed subtree under
                    // observation until its removal record has been delivered.
                    for (var t = 0; t < obs._transient.length; t++) {
                        var transient = obs._transient[t];
                        if (transient.target === detail.target ||
                            (transient.target.contains && transient.target.contains(detail.target))) {
                            matchesTarget = true;
                            break;
                        }
                    }
                }
                if (!matchesTarget) continue;

                var opt = ob.options;
                // Register transient observations for a removed subtree regardless
                // of whether this observer also watches childList.
                if (detail.type === 'childList' && opt.subtree &&
                    detail.removedNodes && detail.removedNodes.length > 0) {
                    for (var r = 0; r < detail.removedNodes.length; r++) {
                        if (detail.removedNodes[r]) {
                            obs._transient.push({ target: detail.removedNodes[r], options: opt });
                        }
                    }
                }
                if (detail.type === 'childList' && opt.childList) {
                    wantChildList = true;
                    matchedAny = true;
                } else if (detail.type === 'attributes' && (opt.attributes || opt.attributeFilter || opt.attributeOldValue)) {
                    if (opt.attributeFilter && Array.isArray(opt.attributeFilter) && opt.attributeFilter.indexOf(detail.attributeName) === -1) {
                        continue;
                    }
                    wantAttrs = true;
                    if (opt.attributeOldValue) wantAttrOld = true;
                    matchedAny = true;
                } else if (detail.type === 'characterData' && (opt.characterData || opt.characterDataOldValue)) {
                    wantCharData = true;
                    if (opt.characterDataOldValue) wantCharOld = true;
                    matchedAny = true;
                }
            }
            if (!matchedAny) continue;
            if (wantChildList) {
                var rec = new MutationRecord('childList', detail.target);
                rec.addedNodes = detail.addedNodes || [];
                rec.removedNodes = detail.removedNodes || [];
                rec.previousSibling = detail.previousSibling || null;
                rec.nextSibling = detail.nextSibling || null;
                obs._queueRecord(rec);
            } else if (wantAttrs) {
                var rec2 = new MutationRecord('attributes', detail.target);
                rec2.attributeName = detail.attributeName;
                rec2.attributeNamespace = detail.attributeNamespace || null;
                if (wantAttrOld) rec2.oldValue = detail.oldValue !== undefined ? detail.oldValue : null;
                obs._queueRecord(rec2);
            } else if (wantCharData) {
                var rec3 = new MutationRecord('characterData', detail.target);
                if (wantCharOld) rec3.oldValue = detail.oldValue !== undefined ? detail.oldValue : null;
                obs._queueRecord(rec3);
            }
        }
    };

    function IntersectionObserverEntry(target, rootBounds, boundingClientRect, intersectionRect, isIntersecting, intersectionRatio, time) {
        this.target = target;
        var toDOMRectReadOnly = function(r) {
            if (!r) return null;
            if (globalThis.DOMRectReadOnly) {
                if (r instanceof globalThis.DOMRectReadOnly) return r;
                return new globalThis.DOMRectReadOnly(
                    r.x !== undefined ? r.x : (r.left !== undefined ? r.left : 0),
                    r.y !== undefined ? r.y : (r.top !== undefined ? r.top : 0),
                    r.width !== undefined ? r.width : 0,
                    r.height !== undefined ? r.height : 0
                );
            }
            return r;
        };
        this.rootBounds = toDOMRectReadOnly(rootBounds);
        this.boundingClientRect = toDOMRectReadOnly(boundingClientRect);
        this.intersectionRect = toDOMRectReadOnly(intersectionRect);
        this.isIntersecting = !!isIntersecting;
        this.intersectionRatio = Number(intersectionRatio) || 0;
        this.time = (typeof time === 'number') ? time : ((typeof performance !== 'undefined' && performance.now) ? performance.now() : Date.now());
        this.isVisible = false;
    }
    IntersectionObserverEntry.prototype[Symbol.toStringTag] = 'IntersectionObserverEntry';
    globalThis.IntersectionObserverEntry = IntersectionObserverEntry;
    if (globalThis.window) globalThis.window.IntersectionObserverEntry = IntersectionObserverEntry;

    var _activeIntersectionObservers = [];
    var _activeResizeObservers = [];
    function _updateObserversActiveState() {
        if (typeof globalThis._mangoSetObserversActive === 'function') {
            globalThis._mangoSetObserversActive(
                _activeResizeObservers.length > 0 || _activeIntersectionObservers.length > 0
            );
        }
    }

    function IntersectionObserver(cb, options) {
        if (typeof cb !== 'function') throw new TypeError("Failed to construct 'IntersectionObserver': The callback provided as parameter 1 is not a function.");
        this._cb = cb;
        var opts = options || {};
        this._options = opts;
        this.root = opts.root || null;

        var rm = "0px 0px 0px 0px";
        if (typeof opts.rootMargin === 'string' && opts.rootMargin.trim()) {
            var parts = opts.rootMargin.trim().split(/\s+/);
            if (parts.length === 1) {
                rm = parts[0] + " " + parts[0] + " " + parts[0] + " " + parts[0];
            } else if (parts.length === 2) {
                rm = parts[0] + " " + parts[1] + " " + parts[0] + " " + parts[1];
            } else if (parts.length === 3) {
                rm = parts[0] + " " + parts[1] + " " + parts[2] + " " + parts[1];
            } else if (parts.length >= 4) {
                rm = parts.slice(0, 4).join(" ");
            }
        }
        this.rootMargin = rm;

        var rawThresholds = opts.threshold !== undefined
            ? (Array.isArray(opts.threshold) ? opts.threshold : [opts.threshold])
            : [0];
        var thresholds = [];
        for (var i = 0; i < rawThresholds.length; i++) {
            var val = Number(rawThresholds[i]);
            if (isNaN(val) || val < 0.0 || val > 1.0) {
                throw new RangeError("Failed to construct 'IntersectionObserver': Threshold values must be numbers between 0.0 and 1.0 inclusive.");
            }
            thresholds.push(val);
        }
        thresholds.sort(function(a, b) { return a - b; });
        this.thresholds = Object.freeze(thresholds);

        this._targets = [];
        this._records = [];
        this._scheduled = false;
    }
    IntersectionObserver.prototype.observe = function(target) {
        if (!target || (typeof target !== 'object' && typeof target !== 'function')) {
            throw new TypeError("Failed to execute 'observe' on 'IntersectionObserver': parameter 1 is not of type 'Element'.");
        }
        var exists = false;
        for (var i = 0; i < this._targets.length; i++) {
            if (this._targets[i].target === target) { exists = true; break; }
        }
        if (!exists) {
            this._targets.push({ target: target, lastIntersecting: undefined, lastThresholdIdx: -1 });
        }
        if (_activeIntersectionObservers.indexOf(this) === -1) {
            _activeIntersectionObservers.push(this);
            _updateObserversActiveState();
        }
        this._computeAndSchedule();
    };
    IntersectionObserver.prototype.unobserve = function(target) {
        if (!target || (typeof target !== 'object' && typeof target !== 'function')) {
            throw new TypeError("Failed to execute 'unobserve' on 'IntersectionObserver': parameter 1 is not of type 'Element'.");
        }
        this._targets = this._targets.filter(function(entry) { return entry.target !== target; });
        this._records = this._records.filter(function(r) { return r.target !== target; });
        if (this._targets.length === 0) {
            var self = this;
            _activeIntersectionObservers = _activeIntersectionObservers.filter(function(o) { return o !== self; });
            _updateObserversActiveState();
        }
    };
    IntersectionObserver.prototype.disconnect = function() {
        this._targets = [];
        this._records = [];
        var self = this;
        _activeIntersectionObservers = _activeIntersectionObservers.filter(function(o) { return o !== self; });
        _updateObserversActiveState();
    };
    IntersectionObserver.prototype.takeRecords = function() {
        var recs = this._records.slice();
        this._records = [];
        return recs;
    };
    IntersectionObserver.prototype._computeAndSchedule = function() {
        var self = this;
        var rootRect;
        if (self.root && typeof self.root.getBoundingClientRect === 'function') {
            rootRect = self.root.getBoundingClientRect();
        } else {
            var vw = (typeof window !== 'undefined' && window.innerWidth) || 800;
            var vh = (typeof window !== 'undefined' && window.innerHeight) || 600;
            rootRect = (globalThis.DOMRectReadOnly) ? new globalThis.DOMRectReadOnly(0, 0, vw, vh) : { x:0, y:0, top:0, left:0, width:vw, height:vh, right:vw, bottom:vh };
        }

        var mTop = 0, mRight = 0, mBottom = 0, mLeft = 0;
        if (self.rootMargin) {
            var parts = String(self.rootMargin).trim().split(/\s+/).map(function(p) { return parseFloat(p) || 0; });
            if (parts.length === 1) { mTop = mRight = mBottom = mLeft = parts[0]; }
            else if (parts.length === 2) { mTop = mBottom = parts[0]; mRight = mLeft = parts[1]; }
            else if (parts.length === 3) { mTop = parts[0]; mRight = parts[1]; mBottom = parts[2]; }
            else if (parts.length >= 4) { mTop = parts[0]; mRight = parts[1]; mBottom = parts[2]; mLeft = parts[3]; }
        }
        var rLeft = rootRect.left - mLeft;
        var rTop = rootRect.top - mTop;
        var rRight = rootRect.right + mRight;
        var rBottom = rootRect.bottom + mBottom;
        var rWidth = rRight - rLeft;
        var rHeight = rBottom - rTop;
        var expandedRootRect = (globalThis.DOMRectReadOnly) ? new globalThis.DOMRectReadOnly(rLeft, rTop, rWidth, rHeight) : { x:rLeft, y:rTop, top:rTop, left:rLeft, width:rWidth, height:rHeight, right:rRight, bottom:rBottom };

        for (var i = 0; i < self._targets.length; i++) {
            var state = self._targets[i];
            var target = state.target;
            var bRectRaw = (typeof target.getBoundingClientRect === 'function') ? target.getBoundingClientRect() : { x:0, y:0, top:0, left:0, width:0, height:0, right:0, bottom:0 };
            var bRect = (globalThis.DOMRectReadOnly && !(bRectRaw instanceof globalThis.DOMRectReadOnly))
                ? new globalThis.DOMRectReadOnly(bRectRaw.x !== undefined ? bRectRaw.x : (bRectRaw.left || 0), bRectRaw.y !== undefined ? bRectRaw.y : (bRectRaw.top || 0), bRectRaw.width || 0, bRectRaw.height || 0)
                : bRectRaw;
            var iLeft = Math.max(bRect.left, rLeft);
            var iTop = Math.max(bRect.top, rTop);
            var iRight = Math.min(bRect.right, rRight);
            var iBottom = Math.min(bRect.bottom, rBottom);

            var isIntersecting = (iRight > iLeft && iBottom > iTop) ||
                (bRect.width === 0 && bRect.height === 0 && bRect.left >= rLeft && bRect.right <= rRight && bRect.top >= rTop && bRect.bottom <= rBottom);
            var iWidth = isIntersecting ? Math.max(0, iRight - iLeft) : 0;
            var iHeight = isIntersecting ? Math.max(0, iBottom - iTop) : 0;
            var intersectRect = (globalThis.DOMRectReadOnly) ? new globalThis.DOMRectReadOnly(isIntersecting ? iLeft : 0, isIntersecting ? iTop : 0, iWidth, iHeight) : { x: isIntersecting ? iLeft : 0, y: isIntersecting ? iTop : 0, top: isIntersecting ? iTop : 0, left: isIntersecting ? iLeft : 0, width: iWidth, height: iHeight, right: isIntersecting ? iRight : 0, bottom: isIntersecting ? iBottom : 0 };

            var targetArea = (bRect.width || 0) * (bRect.height || 0);
            var intersectArea = iWidth * iHeight;
            var ratio = 0;
            if (targetArea > 0) {
                ratio = intersectArea / targetArea;
            } else if (isIntersecting) {
                ratio = 1;
            }

            // Compute W3C IntersectionObserver threshold bucket index so callbacks only
            // fire on initial observation or when a configured threshold is crossed.
            var thresholdIdx = 0;
            if (isIntersecting) {
                for (var ti = 0; ti < self.thresholds.length; ti++) {
                    var th = self.thresholds[ti];
                    if (ratio >= th && (ratio > 0 || th === 0)) {
                        thresholdIdx = ti + 1;
                    }
                }
            }

            if (state.lastIntersecting !== undefined
                && state.lastIntersecting === isIntersecting
                && state.lastThresholdIdx === thresholdIdx) {
                continue;
            }
            state.lastIntersecting = isIntersecting;
            state.lastThresholdIdx = thresholdIdx;

            var entry = new IntersectionObserverEntry(target, expandedRootRect, bRect, intersectRect, isIntersecting, ratio);
            self._records.push(entry);
        }

        if (!self._scheduled) {
            self._scheduled = true;
            var deliver = function() {
                self._scheduled = false;
                var records = self.takeRecords();
                if (records.length > 0) {
                    try {
                        self._cb(records, self);
                    } catch(e) {
                        if (typeof console !== 'undefined' && console.error) console.error(e);
                    }
                }
            };
            if (typeof queueMicrotask === 'function') {
                queueMicrotask(deliver);
            } else if (typeof Promise !== 'undefined') {
                Promise.resolve().then(deliver);
            } else if (typeof setTimeout !== 'undefined') {
                setTimeout(deliver, 0);
            } else {
                deliver();
            }
        }
    };
    IntersectionObserver.prototype[Symbol.toStringTag] = 'IntersectionObserver';
    globalThis.IntersectionObserver = IntersectionObserver;
    if (globalThis.window) globalThis.window.IntersectionObserver = IntersectionObserver;

    // ── Lazy Loading with IntersectionObserver (loading="lazy") ────────────────
    var _lazyLoadObserver = null;
    function _getLazyObserver() {
        if (!_lazyLoadObserver && typeof IntersectionObserver === 'function') {
            _lazyLoadObserver = new IntersectionObserver(function(entries) {
                entries.forEach(function(entry) {
                    if (entry.isIntersecting) {
                        var el = entry.target;
                        if (el) {
                            var dataSrc = el.getAttribute ? el.getAttribute('data-src') : null;
                            if (dataSrc) {
                                if (el.setAttribute) el.setAttribute('src', dataSrc);
                                else el.src = dataSrc;
                                if (el.removeAttribute) el.removeAttribute('data-src');
                            }
                            el._lazyLoaded = true;
                            if (_lazyLoadObserver) _lazyLoadObserver.unobserve(el);
                        }
                    }
                });
            }, { rootMargin: '200px 0px' });
        }
        return _lazyLoadObserver;
    }

    function _setupLazyLoadingProperty(proto) {
        if (!proto) return;
        Object.defineProperty(proto, 'loading', {
            get: function() { return this.getAttribute ? (this.getAttribute('loading') || 'eager') : 'eager'; },
            set: function(val) {
                var s = String(val).toLowerCase();
                if (this.setAttribute) this.setAttribute('loading', s);
                if (s === 'lazy') {
                    var obs = _getLazyObserver();
                    if (obs) obs.observe(this);
                }
            },
            configurable: true
        });
    }
    _setupLazyLoadingProperty(globalThis.HTMLElement ? globalThis.HTMLElement.prototype : null);
    _setupLazyLoadingProperty(globalThis.HTMLImageElement ? globalThis.HTMLImageElement.prototype : null);
    _setupLazyLoadingProperty(globalThis.HTMLIFrameElement ? globalThis.HTMLIFrameElement.prototype : null);

    function ResizeObserverSize(inlineSize, blockSize) {
        this.inlineSize = Number(inlineSize) || 0;
        this.blockSize = Number(blockSize) || 0;
        Object.freeze(this);
    }
    ResizeObserverSize.prototype[Symbol.toStringTag] = 'ResizeObserverSize';
    globalThis.ResizeObserverSize = ResizeObserverSize;
    if (globalThis.window) globalThis.window.ResizeObserverSize = ResizeObserverSize;

    function ResizeObserverEntry(target, cw, ch, bw, bh, cs) {
        this.target = target;
        var r = (bw !== undefined && bh !== undefined)
            ? { x: 0, y: 0, width: bw, height: bh }
            : ((target && typeof target.getBoundingClientRect === 'function') ? target.getBoundingClientRect() : { x:0, y:0, width:0, height:0 });
        var w = (bw !== undefined) ? bw : (r.width || 0);
        var h = (bh !== undefined) ? bh : (r.height || 0);
        if (w === 0 && target && bw === undefined) {
            if (typeof target.offsetWidth === 'number' && target.offsetWidth > 0) w = target.offsetWidth;
            else if (typeof target.clientWidth === 'number' && target.clientWidth > 0) w = target.clientWidth;
        }
        if (h === 0 && target && bh === undefined) {
            if (typeof target.offsetHeight === 'number' && target.offsetHeight > 0) h = target.offsetHeight;
            else if (typeof target.clientHeight === 'number' && target.clientHeight > 0) h = target.clientHeight;
        }
        var cStyle = cs || (target && typeof globalThis.getComputedStyle === 'function' ? globalThis.getComputedStyle(target) : null);
        if (cw === undefined || ch === undefined) {
            var bt = cStyle ? (parseFloat(cStyle.borderTopWidth) || 0) : 0;
            var br = cStyle ? (parseFloat(cStyle.borderRightWidth) || 0) : 0;
            var bb = cStyle ? (parseFloat(cStyle.borderBottomWidth) || 0) : 0;
            var bl = cStyle ? (parseFloat(cStyle.borderLeftWidth) || 0) : 0;
            var pt = cStyle ? (parseFloat(cStyle.paddingTop) || 0) : 0;
            var pr = cStyle ? (parseFloat(cStyle.paddingRight) || 0) : 0;
            var pb = cStyle ? (parseFloat(cStyle.paddingBottom) || 0) : 0;
            var pl = cStyle ? (parseFloat(cStyle.paddingLeft) || 0) : 0;
            cw = Math.max(0, w - bl - br - pl - pr);
            ch = Math.max(0, h - bt - bb - pt - pb);
        }
        var wm = cStyle && cStyle.writingMode ? String(cStyle.writingMode).toLowerCase() : 'horizontal-tb';
        var isVert = wm.indexOf('vertical') === 0 || wm.indexOf('sideways') === 0;
        var bInl = isVert ? h : w, bBlk = isVert ? w : h;
        var cInl = isVert ? ch : cw, cBlk = isVert ? cw : ch;
        var rx = r.x !== undefined ? r.x : (r.left || 0);
        var ry = r.y !== undefined ? r.y : (r.top || 0);
        this.contentRect = (globalThis.DOMRectReadOnly) ? new globalThis.DOMRectReadOnly(0, 0, cw, ch) : { x: 0, y: 0, width: cw, height: ch, top: 0, left: 0, right: cw, bottom: ch };
        this.borderBoxSize = Object.freeze([new ResizeObserverSize(bInl, bBlk)]);
        this.contentBoxSize = Object.freeze([new ResizeObserverSize(cInl, cBlk)]);
        var dpr = (typeof window !== 'undefined' && window.devicePixelRatio) || 1;
        this.devicePixelContentBoxSize = Object.freeze([new ResizeObserverSize(Math.round(cInl * dpr), Math.round(cBlk * dpr))]);
    }
    ResizeObserverEntry.prototype[Symbol.toStringTag] = 'ResizeObserverEntry';
    globalThis.ResizeObserverEntry = ResizeObserverEntry;
    if (globalThis.window) globalThis.window.ResizeObserverEntry = ResizeObserverEntry;

    var _resizeObserverLoopCount = 0;
    var _resizeObserverResetScheduled = false;

    function ResizeObserver(cb) {
        if (typeof cb !== 'function') throw new TypeError("Failed to construct 'ResizeObserver': The callback provided as parameter 1 is not a function.");
        this._cb = cb;
        this._targets = [];
        this._records = [];
        this._scheduled = false;
    }
    ResizeObserver.prototype.observe = function(target, options) {
        if (!target || (typeof target !== 'object' && typeof target !== 'function')) {
            throw new TypeError("Failed to execute 'observe' on 'ResizeObserver': parameter 1 is not of type 'Element'.");
        }
        var idx = this._targets.findIndex(function(t) { return t.target === target; });
        if (idx === -1) {
            this._targets.push({ target: target, options: options || {}, _lastW: -1, _lastH: -1 });
        }
        if (_activeResizeObservers.indexOf(this) === -1) {
            _activeResizeObservers.push(this);
            _updateObserversActiveState();
        }
        if (!globalThis._mangoHostDrivesObservers) {
            this._scheduleDelivery();
        }
    };
    ResizeObserver.prototype.unobserve = function(target) {
        if (!target || (typeof target !== 'object' && typeof target !== 'function')) {
            throw new TypeError("Failed to execute 'unobserve' on 'ResizeObserver': parameter 1 is not of type 'Element'.");
        }
        this._targets = this._targets.filter(function(t) { return t.target !== target; });
        this._records = this._records.filter(function(r) { return r.target !== target; });
        if (this._targets.length === 0) {
            var self = this;
            _activeResizeObservers = _activeResizeObservers.filter(function(o) { return o !== self; });
            _updateObserversActiveState();
        }
    };
    ResizeObserver.prototype.disconnect = function() {
        this._targets = [];
        this._records = [];
        var self = this;
        _activeResizeObservers = _activeResizeObservers.filter(function(o) { return o !== self; });
        _updateObserversActiveState();
    };
    ResizeObserver.prototype.takeRecords = function() {
        var recs = this._records.slice();
        this._records = [];
        return recs;
    };
    ResizeObserver.prototype._scheduleDelivery = function() {
        this._records = this._targets.map(function(t) {
            var el = t.target;
            var r = (typeof el.getBoundingClientRect === 'function') ? el.getBoundingClientRect() : null;
            if (r) {
                t._lastW = r.width;
                t._lastH = r.height;
            }
            return new ResizeObserverEntry(t.target);
        });

        if (this._scheduled) return;
        this._scheduled = true;
        _resizeObserverLoopCount++;
        if (_resizeObserverLoopCount > 20) {
            this._scheduled = false;
            if (typeof window !== 'undefined' && typeof window.dispatchEvent === 'function') {
                var errEvt;
                if (typeof globalThis.ErrorEvent === 'function') {
                    errEvt = new globalThis.ErrorEvent('error', {
                        message: 'ResizeObserver loop completed with undelivered notifications.'
                    });
                } else if (typeof globalThis.Event === 'function') {
                    errEvt = new globalThis.Event('error');
                    errEvt.message = 'ResizeObserver loop completed with undelivered notifications.';
                }
                if (errEvt) window.dispatchEvent(errEvt);
            }
            return;
        }
        if (!_resizeObserverResetScheduled) {
            _resizeObserverResetScheduled = true;
            var resetLoop = function() {
                _resizeObserverLoopCount = 0;
                _resizeObserverResetScheduled = false;
            };
            if (typeof setTimeout !== 'undefined') setTimeout(resetLoop, 0);
            else if (typeof queueMicrotask === 'function') queueMicrotask(resetLoop);
        }
        var self = this;
        var deliver = function() {
            self._scheduled = false;
            var records = self.takeRecords();
            if (records.length > 0) {
                try {
                    self._cb(records, self);
                } catch(e) {
                    if (typeof console !== 'undefined' && console.error) console.error(e);
                }
            }
        };
        if (typeof queueMicrotask === 'function') {
            queueMicrotask(deliver);
        } else if (typeof Promise !== 'undefined') {
            Promise.resolve().then(deliver);
        } else if (typeof setTimeout !== 'undefined') {
            setTimeout(deliver, 0);
        } else {
            deliver();
        }
    };
    ResizeObserver.prototype[Symbol.toStringTag] = 'ResizeObserver';
    globalThis.ResizeObserver = ResizeObserver;
    if (globalThis.window) globalThis.window.ResizeObserver = ResizeObserver;

    var _resizeObserverNotifyCount = 0;
    function _checkResizeObservers() {
        if (_resizeObserverNotifyCount > 10) return;
        _resizeObserverNotifyCount++;
        for (var i = 0; i < _activeResizeObservers.length; i++) {
            var ro = _activeResizeObservers[i];
            if (ro._inCallback) continue;
            var entries = [];
            for (var j = 0; j < ro._targets.length; j++) {
                var item = ro._targets[j];
                var el = item.target;
                if (!el || !el.isConnected) continue;
                var r = (typeof el.getBoundingClientRect === 'function') ? el.getBoundingClientRect() : null;
                var w = r ? r.width : (el.offsetWidth || 0);
                var h = r ? r.height : (el.offsetHeight || 0);
                var cs = (typeof globalThis.getComputedStyle === 'function') ? globalThis.getComputedStyle(el) : null;
                var bt = cs ? (parseFloat(cs.borderTopWidth) || 0) : 0;
                var br = cs ? (parseFloat(cs.borderRightWidth) || 0) : 0;
                var bb = cs ? (parseFloat(cs.borderBottomWidth) || 0) : 0;
                var bl = cs ? (parseFloat(cs.borderLeftWidth) || 0) : 0;
                var pt = cs ? (parseFloat(cs.paddingTop) || 0) : 0;
                var pr = cs ? (parseFloat(cs.paddingRight) || 0) : 0;
                var pb = cs ? (parseFloat(cs.paddingBottom) || 0) : 0;
                var pl = cs ? (parseFloat(cs.paddingLeft) || 0) : 0;
                var cw = Math.max(0, w - bl - br - pl - pr);
                var ch = Math.max(0, h - bt - bb - pt - pb);
                if (item._lastW === undefined || item._lastW === -1 || Math.abs(cw - item._lastW) >= 0.5 || Math.abs(ch - item._lastH) >= 0.5 || Math.abs(w - (item._lastBW || 0)) >= 0.5 || Math.abs(h - (item._lastBH || 0)) >= 0.5) {
                    item._lastW = cw;
                    item._lastH = ch;
                    item._lastBW = w;
                    item._lastBH = h;
                    entries.push(new ResizeObserverEntry(el, cw, ch, w, h, cs));
                }
            }
            if (entries.length > 0) {
                ro._inCallback = true;
                try {
                    ro._cb(entries, ro);
                } catch(e) {
                    if (typeof console !== 'undefined' && console.error) console.error(e);
                } finally {
                    ro._inCallback = false;
                }
            }
        }
    }

    function _checkIntersectionObservers() {
        for (var i = 0; i < _activeIntersectionObservers.length; i++) {
            var io = _activeIntersectionObservers[i];
            if (typeof io._computeAndSchedule === 'function') {
                io._computeAndSchedule();
            }
        }
    }

    globalThis._mangoNotifyObservers = function() {
        _resizeObserverNotifyCount = 0;
        _checkResizeObservers();
        _checkIntersectionObservers();
    };

    var _supportedPerformanceEntryTypes = Object.freeze([
        'element', 'event', 'first-input', 'largest-contentful-paint',
        'layout-shift', 'long-animation-frame', 'longtask', 'mark',
        'measure', 'navigation', 'paint', 'resource', 'visibility-state',
        'soft-navigation'
    ]);
    globalThis.PerformanceObserver = function(cb) {
        this._cb = cb;
        this.observe = function() {};
        this.disconnect = function() {};
        this.takeRecords = function() { return []; };
    };
    globalThis.PerformanceObserver.supportedEntryTypes = _supportedPerformanceEntryTypes;
    globalThis.PerformanceObserver.prototype.observe = function() {};
    globalThis.PerformanceObserver.prototype.disconnect = function() {};
    globalThis.PerformanceObserver.prototype.takeRecords = function() { return []; };
    if (globalThis.window) globalThis.window.PerformanceObserver = globalThis.PerformanceObserver;

