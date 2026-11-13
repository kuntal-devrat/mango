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
        _mutationObservers.push(this);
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
    };
    MutationObserver.prototype.disconnect = function() {
        this._observations = [];
        this._transient = [];
        this._records = [];
        this._pending = false;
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
                    var rec = new MutationRecord('childList', detail.target);
                    rec.addedNodes = detail.addedNodes || [];
                    rec.removedNodes = detail.removedNodes || [];
                    rec.previousSibling = detail.previousSibling || null;
                    rec.nextSibling = detail.nextSibling || null;
                    obs._queueRecord(rec);
                } else if (detail.type === 'attributes' && (opt.attributes || opt.attributeFilter || opt.attributeOldValue)) {
                    if (opt.attributeFilter && Array.isArray(opt.attributeFilter) && opt.attributeFilter.indexOf(detail.attributeName) === -1) {
                        continue;
                    }
                    var rec = new MutationRecord('attributes', detail.target);
                    rec.attributeName = detail.attributeName;
                    rec.attributeNamespace = detail.attributeNamespace || null;
                    if (opt.attributeOldValue) rec.oldValue = detail.oldValue !== undefined ? detail.oldValue : null;
                    obs._queueRecord(rec);
                } else if (detail.type === 'characterData' && (opt.characterData || opt.characterDataOldValue)) {
                    var rec = new MutationRecord('characterData', detail.target);
                    if (opt.characterDataOldValue) rec.oldValue = detail.oldValue !== undefined ? detail.oldValue : null;
                    obs._queueRecord(rec);
                }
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
        _activeIntersectionObservers.push(this);
        _updateObserversActiveState();
    }
    IntersectionObserver.prototype.observe = function(target) {
        if (!target || (typeof target !== 'object' && typeof target !== 'function')) {
            throw new TypeError("Failed to execute 'observe' on 'IntersectionObserver': parameter 1 is not of type 'Element'.");
        }
        if (this._targets.indexOf(target) === -1) {
            this._targets.push(target);
        }
        this._computeAndSchedule();
    };
    IntersectionObserver.prototype.unobserve = function(target) {
        if (!target || (typeof target !== 'object' && typeof target !== 'function')) {
            throw new TypeError("Failed to execute 'unobserve' on 'IntersectionObserver': parameter 1 is not of type 'Element'.");
        }
        this._targets = this._targets.filter(function(t) { return t !== target; });
        this._records = this._records.filter(function(r) { return r.target !== target; });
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
            var target = self._targets[i];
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

    function ResizeObserverEntry(target) {
        this.target = target;
        var r = (target && typeof target.getBoundingClientRect === 'function') ? target.getBoundingClientRect() : { x:0, y:0, width:0, height:0 };
        var w = r.width || 0;
        var h = r.height || 0;
        if (w === 0 && target) {
            if (typeof target.offsetWidth === 'number' && target.offsetWidth > 0) w = target.offsetWidth;
            else if (typeof target.clientWidth === 'number' && target.clientWidth > 0) w = target.clientWidth;
        }
        if (h === 0 && target) {
            if (typeof target.offsetHeight === 'number' && target.offsetHeight > 0) h = target.offsetHeight;
            else if (typeof target.clientHeight === 'number' && target.clientHeight > 0) h = target.clientHeight;
        }
        var rx = r.x !== undefined ? r.x : (r.left || 0);
        var ry = r.y !== undefined ? r.y : (r.top || 0);
        this.contentRect = (globalThis.DOMRectReadOnly) ? new globalThis.DOMRectReadOnly(rx, ry, w, h) : { x: rx, y: ry, width: w, height: h, top: ry, left: rx, right: rx + w, bottom: ry + h };
        this.borderBoxSize = Object.freeze([new ResizeObserverSize(w, h)]);
        this.contentBoxSize = Object.freeze([new ResizeObserverSize(w, h)]);
        var dpr = (typeof window !== 'undefined' && window.devicePixelRatio) || 1;
        this.devicePixelContentBoxSize = Object.freeze([new ResizeObserverSize(Math.round(w * dpr), Math.round(h * dpr))]);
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
        _activeResizeObservers.push(this);
        _updateObserversActiveState();
    }
    ResizeObserver.prototype.observe = function(target, options) {
        if (!target || (typeof target !== 'object' && typeof target !== 'function')) {
            throw new TypeError("Failed to execute 'observe' on 'ResizeObserver': parameter 1 is not of type 'Element'.");
        }
        var idx = this._targets.findIndex(function(t) { return t.target === target; });
        if (idx === -1) {
            this._targets.push({ target: target, options: options || {}, _lastW: -1, _lastH: -1 });
        }
        this._scheduleDelivery();
    };
    ResizeObserver.prototype.unobserve = function(target) {
        if (!target || (typeof target !== 'object' && typeof target !== 'function')) {
            throw new TypeError("Failed to execute 'unobserve' on 'ResizeObserver': parameter 1 is not of type 'Element'.");
        }
        this._targets = this._targets.filter(function(t) { return t.target !== target; });
        this._records = this._records.filter(function(r) { return r.target !== target; });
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

    function _checkResizeObservers() {
        for (var i = 0; i < _activeResizeObservers.length; i++) {
            var ro = _activeResizeObservers[i];
            var entries = [];
            for (var j = 0; j < ro._targets.length; j++) {
                var item = ro._targets[j];
                var el = item.target;
                if (!el || !el.isConnected) continue;
                var r = (typeof el.getBoundingClientRect === 'function') ? el.getBoundingClientRect() : null;
                var w = r ? r.width : (el.offsetWidth || 0);
                var h = r ? r.height : (el.offsetHeight || 0);
                if (item._lastW === undefined || item._lastW === -1 || w !== item._lastW || h !== item._lastH) {
                    item._lastW = w;
                    item._lastH = h;
                    entries.push(new ResizeObserverEntry(el));
                }
            }
            if (entries.length > 0) {
                try {
                    ro._cb(entries, ro);
                } catch(e) {
                    if (typeof console !== 'undefined' && console.error) console.error(e);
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

    // ── 27. Event classes ─────────────────────────────────────────────────────
    globalThis.Event = function(type, dict) {
        this.type              = String(type);
        this.bubbles           = !!(dict && dict.bubbles);
        this._cancelable       = !!(dict && dict.cancelable);
        this.composed          = !!(dict && dict.composed);
        this.defaultPrevented  = false;
        this.cancelBubble      = false;
        this.timeStamp         = Date.now();
        this.eventPhase        = 0;
        this.isTrusted         = false;
        this.target            = null;
        this.currentTarget     = null;
        this._stopped          = false;
        this._stopImmediate    = false;
        this._currentPassive   = false;
        this.preventDefault    = function() {
            if (this._currentPassive) {
                if (typeof console !== 'undefined' && console.warn) {
                    console.warn("Unable to preventDefault inside passive event listener invocation.");
                }
                return;
            }
            if (this._cancelable) {
                this.defaultPrevented = true;
            }
        };
        this.stopPropagation   = function() {
            this._stopped = true;
            this.cancelBubble = true;
        };
        this.stopImmediatePropagation = function() {
            this._stopped = true;
            this._stopImmediate = true;
            this.cancelBubble = true;
        };
        this.composedPath      = function() { return []; };
    };
    Object.defineProperty(globalThis.Event.prototype, 'cancelable', {
        get: function() {
            if (this._currentPassive && (this.type === 'wheel' || this.type === 'mousewheel' || this.type === 'touchstart' || this.type === 'touchmove')) {
                return false;
            }
            return !!this._cancelable;
        },
        set: function(v) {
            this._cancelable = !!v;
        },
        configurable: true,
        enumerable: true
    });
    globalThis.Event.NONE = 0;
    globalThis.Event.CAPTURING_PHASE = 1;
    globalThis.Event.AT_TARGET = 2;
    globalThis.Event.BUBBLING_PHASE = 3;
    globalThis.Event.prototype.preventDefault = function() {
        if (this._currentPassive) {
            if (typeof console !== 'undefined' && console.warn) {
                console.warn("Unable to preventDefault inside passive event listener invocation.");
            }
            return;
        }
        if (this.cancelable) {
            this.defaultPrevented = true;
        }
    };
    globalThis.Event.prototype.stopPropagation = function() {
        this._stopped = true;
        this.cancelBubble = true;
    };
    globalThis.Event.prototype.stopImmediatePropagation = function() {
        this._stopped = true;
        this._stopImmediate = true;
        this.cancelBubble = true;
    };
    globalThis.Event.prototype.composedPath = function() { return []; };
    globalThis.Event.prototype.initEvent = function(type, bubbles, cancelable) {
        this.type = String(type || "");
        this.bubbles = !!bubbles;
        this.cancelable = !!cancelable;
    };
    globalThis.Event.prototype.constructor = globalThis.Event;

    globalThis.UIEvent = function(type, dict) {
        globalThis.Event.call(this, type, dict);
        this.view   = (dict && dict.view)   || globalThis.window;
        this.detail = (dict && dict.detail) || 0;
    };
    globalThis.UIEvent.prototype = Object.create(globalThis.Event.prototype);
    globalThis.UIEvent.prototype.initUIEvent = function(type, bubbles, cancelable, view, detail) {
        this.initEvent(type, bubbles, cancelable);
        this.view = view || null;
        this.detail = (detail !== undefined) ? Number(detail) : 0;
    };
    globalThis.UIEvent.prototype.constructor = globalThis.UIEvent;

    globalThis.MouseEvent = function(type, dict) {
        globalThis.UIEvent.call(this, type, dict);
        dict = dict || {};
        this.clientX  = dict.clientX  || 0; this.clientY  = dict.clientY  || 0;
        this.screenX  = dict.screenX  || 0; this.screenY  = dict.screenY  || 0;
        this.pageX    = dict.pageX    || 0; this.pageY    = dict.pageY    || 0;
        this.offsetX  = dict.offsetX  || 0; this.offsetY  = dict.offsetY  || 0;
        this.button   = dict.button   || 0; this.buttons  = dict.buttons  || 0;
        this.ctrlKey  = !!dict.ctrlKey;  this.shiftKey = !!dict.shiftKey;
        this.altKey   = !!dict.altKey;   this.metaKey  = !!dict.metaKey;
        this.relatedTarget = dict.relatedTarget || null;
        this.getModifierState = function(key) { return false; };
    };
    globalThis.MouseEvent.prototype = Object.create(globalThis.UIEvent.prototype);
    globalThis.MouseEvent.prototype.constructor = globalThis.MouseEvent;
    globalThis.MouseEvent.prototype.initMouseEvent = function(type, bubbles, cancelable, view, detail, sx, sy, cx, cy, ctrl, alt, shift, meta, button, rel) {
        this.initUIEvent(type, bubbles, cancelable, view, detail);
        this.screenX = sx || 0;
        this.screenY = sy || 0;
        this.clientX = cx || 0;
        this.clientY = cy || 0;
        this.ctrlKey = !!ctrl;
        this.altKey = !!alt;
        this.shiftKey = !!shift;
        this.metaKey = !!meta;
        this.button = button || 0;
        this.relatedTarget = rel || null;
    };

    globalThis.PointerEvent = function(type, dict) {
        globalThis.MouseEvent.call(this, type, dict);
        dict = dict || {};
        this.pointerId          = dict.pointerId          !== undefined ? dict.pointerId : 0;
        this.pointerType        = dict.pointerType        !== undefined ? dict.pointerType : 'mouse';
        this.isPrimary          = dict.isPrimary          !== false;
        this.pressure           = dict.pressure           !== undefined ? dict.pressure : 0;
        this.tangentialPressure = dict.tangentialPressure !== undefined ? dict.tangentialPressure : 0;
        this.tiltX              = dict.tiltX              !== undefined ? dict.tiltX : 0;
        this.tiltY              = dict.tiltY              !== undefined ? dict.tiltY : 0;
        this.twist              = dict.twist              !== undefined ? dict.twist : 0;
        this.altitudeAngle      = dict.altitudeAngle      !== undefined ? dict.altitudeAngle : (Math.PI / 2);
        this.azimuthAngle       = dict.azimuthAngle       !== undefined ? dict.azimuthAngle : 0;
        this.width              = dict.width              !== undefined ? dict.width : 1;
        this.height             = dict.height             !== undefined ? dict.height : 1;
    };
    globalThis.PointerEvent.prototype = Object.create(globalThis.MouseEvent.prototype);
    globalThis.PointerEvent.prototype.constructor = globalThis.PointerEvent;
    globalThis.PointerEvent.prototype.getCoalescedEvents = function() { return []; };
    globalThis.PointerEvent.prototype.getPredictedEvents = function() { return []; };
    globalThis.PointerEvent.prototype[Symbol.toStringTag] = 'PointerEvent';

    globalThis.KeyboardEvent = function(type, dict) {
        globalThis.UIEvent.call(this, type, dict);
        dict = dict || {};
        this.key      = dict.key      || '';   this.code     = dict.code     || '';
        this.keyCode  = dict.keyCode  || 0;    this.charCode = dict.charCode || 0;
        this.which    = dict.which    || 0;    this.location = dict.location || 0;
        this.repeat   = !!dict.repeat;
        this.ctrlKey  = !!dict.ctrlKey;  this.shiftKey = !!dict.shiftKey;
        this.altKey   = !!dict.altKey;   this.metaKey  = !!dict.metaKey;
        this.getModifierState = function(k) { return false; };
    };
    globalThis.KeyboardEvent.prototype = Object.create(globalThis.UIEvent.prototype);
    globalThis.KeyboardEvent.prototype.constructor = globalThis.KeyboardEvent;
    globalThis.KeyboardEvent.DOM_KEY_LOCATION_STANDARD = 0;
    globalThis.KeyboardEvent.DOM_KEY_LOCATION_LEFT     = 1;
    globalThis.KeyboardEvent.DOM_KEY_LOCATION_RIGHT    = 2;
    globalThis.KeyboardEvent.DOM_KEY_LOCATION_NUMPAD   = 3;

    globalThis.FocusEvent = function(type, dict) {
        globalThis.UIEvent.call(this, type, dict);
        this.relatedTarget = (dict && dict.relatedTarget) || null;
    };
    globalThis.FocusEvent.prototype = Object.create(globalThis.UIEvent.prototype);
    globalThis.FocusEvent.prototype.constructor = globalThis.FocusEvent;

    globalThis.InputEvent = function(type, dict) {
        globalThis.UIEvent.call(this, type, dict);
        dict = dict || {};
        this.data           = dict.data           || null;
        this.inputType      = dict.inputType      || '';
        this.isComposing    = !!dict.isComposing;
        this.dataTransfer   = dict.dataTransfer   || null;
    };
    globalThis.InputEvent.prototype = Object.create(globalThis.UIEvent.prototype);
    globalThis.InputEvent.prototype.constructor = globalThis.InputEvent;

    globalThis.WheelEvent = function(type, dict) {
        globalThis.MouseEvent.call(this, type, dict);
        dict = dict || {};
        this.deltaX    = dict.deltaX    || 0;
        this.deltaY    = dict.deltaY    || 0;
        this.deltaZ    = dict.deltaZ    || 0;
        this.deltaMode = dict.deltaMode || 0;
    };
    globalThis.WheelEvent.prototype = Object.create(globalThis.MouseEvent.prototype);
    globalThis.WheelEvent.prototype.constructor = globalThis.WheelEvent;
    globalThis.WheelEvent.DOM_DELTA_PIXEL = 0;
    globalThis.WheelEvent.DOM_DELTA_LINE  = 1;
    globalThis.WheelEvent.DOM_DELTA_PAGE  = 2;

    // Drag and Drop API (HTML5 §7.6 / Section 8.3)
    globalThis.DataTransfer = function() {
        this.dropEffect = 'none';
        this.effectAllowed = 'none';
        this._data = {};
        this.files = [];
        var self = this;
        this.items = {
            get length() { return Object.keys(self._data).length; },
            add: function(data, type) {
                var k = (type || 'text/plain').toLowerCase();
                self._data[k] = String(data);
                return { kind: 'string', type: k };
            },
            remove: function(idx) {
                var keys = Object.keys(self._data);
                if (idx >= 0 && idx < keys.length) {
                    delete self._data[keys[idx]];
                }
            },
            clear: function() {
                self._data = {};
            }
        };
    };
    Object.defineProperty(globalThis.DataTransfer.prototype, 'types', {
        get: function() {
            return Object.freeze(Object.keys(this._data || {}));
        },
        enumerable: true,
        configurable: true
    });
    globalThis.DataTransfer.prototype.setData = function(format, data) {
        if (!this._data) this._data = {};
        this._data[String(format).toLowerCase()] = String(data);
    };
    globalThis.DataTransfer.prototype.getData = function(format) {
        if (!this._data) return '';
        return this._data[String(format).toLowerCase()] || '';
    };
    globalThis.DataTransfer.prototype.clearData = function(format) {
        if (!this._data) return;
        if (format === undefined) {
            this._data = {};
        } else {
            delete this._data[String(format).toLowerCase()];
        }
    };
    globalThis.DataTransfer.prototype.setDragImage = function(img, x, y) {
        this._dragImage = { image: img, x: x || 0, y: y || 0 };
    };

    globalThis.DragEvent = function(type, dict) {
        globalThis.MouseEvent.call(this, type, dict);
        dict = dict || {};
        this.dataTransfer = (dict && dict.dataTransfer !== undefined) ? dict.dataTransfer : new globalThis.DataTransfer();
    };
    globalThis.DragEvent.prototype = Object.create(globalThis.MouseEvent.prototype);
    globalThis.DragEvent.prototype.constructor = globalThis.DragEvent;

    globalThis.TouchEvent = function(type, dict) {
        globalThis.UIEvent.call(this, type, dict);
        dict = dict || {};
        this.touches        = dict.touches        || [];
        this.targetTouches  = dict.targetTouches  || [];
        this.changedTouches = dict.changedTouches || [];
    };
    globalThis.TouchEvent.prototype = Object.create(globalThis.UIEvent.prototype);
    globalThis.TouchEvent.prototype.constructor = globalThis.TouchEvent;

    globalThis.CustomEvent = function(type, dict) {
        globalThis.Event.call(this, type, dict);
        this.detail = (dict && dict.detail !== undefined) ? dict.detail : null;
    };
    globalThis.CustomEvent.prototype = Object.create(globalThis.Event.prototype);
    globalThis.CustomEvent.prototype.constructor = globalThis.CustomEvent;
    globalThis.CustomEvent.prototype.initCustomEvent = function(t, b, c, d) {
        this.initEvent(t, b, c);
        this.detail = d;
    };

    globalThis.ToggleEvent = function(type, dict) {
        globalThis.Event.call(this, type, dict);
        dict = dict || {};
        this.oldState = (dict && dict.oldState !== undefined) ? String(dict.oldState) : 'closed';
        this.newState = (dict && dict.newState !== undefined) ? String(dict.newState) : 'closed';
    };
    globalThis.ToggleEvent.prototype = Object.create(globalThis.Event.prototype);
    globalThis.ToggleEvent.prototype.constructor = globalThis.ToggleEvent;

    globalThis.HashChangeEvent = function(type, dict) {
        globalThis.Event.call(this, type, dict);
        this.oldURL = (dict && dict.oldURL) || '';
        this.newURL = (dict && dict.newURL) || '';
    };
    globalThis.HashChangeEvent.prototype = Object.create(globalThis.Event.prototype);
    globalThis.HashChangeEvent.prototype.constructor = globalThis.HashChangeEvent;

    globalThis.PopStateEvent = function(type, dict) {
        globalThis.Event.call(this, type, dict);
        this.state = (dict && dict.state) || null;
    };
    globalThis.PopStateEvent.prototype = Object.create(globalThis.Event.prototype);
    globalThis.PopStateEvent.prototype.constructor = globalThis.PopStateEvent;

    globalThis.ErrorEvent = function(type, dict) {
        globalThis.Event.call(this, type, dict);
        dict = dict || {};
        this.message  = dict.message  || '';
        this.filename = dict.filename || '';
        this.lineno   = dict.lineno   || 0;
        this.colno    = dict.colno    || 0;
        this.error    = dict.error    || null;
    };
    globalThis.ErrorEvent.prototype = Object.create(globalThis.Event.prototype);
    globalThis.ErrorEvent.prototype.constructor = globalThis.ErrorEvent;

    globalThis.StorageEvent = function(type, dict) {
        globalThis.Event.call(this, type, dict);
        dict = dict || {};
        this.key         = dict.key         || null;
        this.oldValue    = dict.oldValue    || null;
        this.newValue    = dict.newValue    || null;
        this.url         = dict.url         || '';
        this.storageArea = dict.storageArea || null;
    };
    globalThis.StorageEvent.prototype = Object.create(globalThis.Event.prototype);
    globalThis.StorageEvent.prototype.constructor = globalThis.StorageEvent;

    // TransitionEvent / AnimationEvent (for CSS animation callbacks)
    globalThis.TransitionEvent = function(type, dict) {
        globalThis.Event.call(this, type, dict);
        dict = dict || {};
        this.propertyName = dict.propertyName || '';
        this.elapsedTime  = dict.elapsedTime  || 0;
        this.pseudoElement= dict.pseudoElement|| '';
    };
    globalThis.TransitionEvent.prototype = Object.create(globalThis.Event.prototype);
    globalThis.TransitionEvent.prototype.constructor = globalThis.TransitionEvent;

    globalThis.AnimationEvent = function(type, dict) {
        globalThis.Event.call(this, type, dict);
        dict = dict || {};
        this.animationName = dict.animationName || '';
        this.elapsedTime   = dict.elapsedTime   || 0;
        this.pseudoElement = dict.pseudoElement || '';
    };
    globalThis.AnimationEvent.prototype = Object.create(globalThis.Event.prototype);
    globalThis.AnimationEvent.prototype.constructor = globalThis.AnimationEvent;

    globalThis.SubmitEvent = function(type, dict) {
        globalThis.Event.call(this, type, dict);
        dict = dict || {};
        this.submitter = dict.submitter || null;
    };
    globalThis.SubmitEvent.prototype = Object.create(globalThis.Event.prototype);
    globalThis.SubmitEvent.prototype.constructor = globalThis.SubmitEvent;

    globalThis.FormDataEvent = function(type, dict) {
        globalThis.Event.call(this, type, dict);
        dict = dict || {};
        this.formData = dict.formData || null;
    };
    globalThis.FormDataEvent.prototype = Object.create(globalThis.Event.prototype);
    globalThis.FormDataEvent.prototype.constructor = globalThis.FormDataEvent;

    globalThis.PageTransitionEvent = function(type, dict) {
        globalThis.Event.call(this, type, dict);
        dict = dict || {};
        this.persisted = !!dict.persisted;
    };
    globalThis.PageTransitionEvent.prototype = Object.create(globalThis.Event.prototype);
    globalThis.PageTransitionEvent.prototype.constructor = globalThis.PageTransitionEvent;

    globalThis.MessageEvent = function(type, dict) {
        globalThis.Event.call(this, type, dict);
        dict = dict || {};
        this.data = dict.data !== undefined ? dict.data : null;
        this.origin = dict.origin || '';
        this.lastEventId = dict.lastEventId || '';
        this.source = dict.source || null;
        this.ports = dict.ports || [];
    };
    globalThis.MessageEvent.prototype = Object.create(globalThis.Event.prototype);
    globalThis.MessageEvent.prototype.constructor = globalThis.MessageEvent;

    globalThis.BeforeUnloadEvent = function(type, dict) {
        globalThis.Event.call(this, type, dict);
        dict = dict || {};
        this.returnValue = (dict && dict.returnValue !== undefined) ? String(dict.returnValue) : '';
    };
    globalThis.BeforeUnloadEvent.prototype = Object.create(globalThis.Event.prototype);
    globalThis.BeforeUnloadEvent.prototype.constructor = globalThis.BeforeUnloadEvent;

    globalThis.CompositionEvent = function(type, dict) {
        globalThis.UIEvent.call(this, type, dict);
        dict = dict || {};
        this.data = (dict && dict.data !== undefined) ? String(dict.data) : '';
    };
    globalThis.CompositionEvent.prototype = Object.create(globalThis.UIEvent.prototype);
    globalThis.CompositionEvent.prototype.constructor = globalThis.CompositionEvent;
    globalThis.CompositionEvent.prototype.initCompositionEvent = function(type, bubbles, cancelable, view, data) {
        this.initUIEvent(type, bubbles, cancelable, view, 0);
        this.data = (data !== undefined) ? String(data) : '';
    };

    globalThis.DeviceMotionEvent = function(type, dict) {
        globalThis.Event.call(this, type, dict);
        dict = dict || {};
        this.acceleration = dict.acceleration || null;
        this.accelerationIncludingGravity = dict.accelerationIncludingGravity || null;
        this.rotationRate = dict.rotationRate || null;
        this.interval = (dict.interval !== undefined) ? Number(dict.interval) : 0;
    };
    globalThis.DeviceMotionEvent.prototype = Object.create(globalThis.Event.prototype);
    globalThis.DeviceMotionEvent.prototype.constructor = globalThis.DeviceMotionEvent;

    globalThis.DeviceOrientationEvent = function(type, dict) {
        globalThis.Event.call(this, type, dict);
        dict = dict || {};
        this.alpha = dict.alpha !== undefined ? dict.alpha : null;
        this.beta = dict.beta !== undefined ? dict.beta : null;
        this.gamma = dict.gamma !== undefined ? dict.gamma : null;
        this.absolute = !!dict.absolute;
    };
    globalThis.DeviceOrientationEvent.prototype = Object.create(globalThis.Event.prototype);
    globalThis.DeviceOrientationEvent.prototype.constructor = globalThis.DeviceOrientationEvent;

    globalThis.TextEvent = function(type, dict) {
        globalThis.UIEvent.call(this, type, dict);
        dict = dict || {};
        this.data = (dict && dict.data !== undefined) ? String(dict.data) : '';
    };
    globalThis.TextEvent.prototype = Object.create(globalThis.UIEvent.prototype);
    globalThis.TextEvent.prototype.constructor = globalThis.TextEvent;
    globalThis.TextEvent.prototype.initTextEvent = function(type, bubbles, cancelable, view, data) {
        this.initUIEvent(type, bubbles, cancelable, view, 0);
        this.data = (data !== undefined) ? String(data) : '';
    };

    if (globalThis.window) {
        var _allEvtTypes = [
            'Event', 'UIEvent', 'MouseEvent', 'PointerEvent', 'KeyboardEvent', 'FocusEvent',
            'InputEvent', 'WheelEvent', 'DragEvent', 'TouchEvent', 'CustomEvent', 'ToggleEvent',
            'HashChangeEvent', 'PopStateEvent', 'ErrorEvent', 'StorageEvent', 'TransitionEvent',
            'AnimationEvent', 'SubmitEvent', 'FormDataEvent', 'PageTransitionEvent', 'MessageEvent',
            'BeforeUnloadEvent', 'CompositionEvent', 'DeviceMotionEvent', 'DeviceOrientationEvent', 'TextEvent'
        ];
        for (var _ei = 0; _ei < _allEvtTypes.length; _ei++) {
            var _ename = _allEvtTypes[_ei];
            if (globalThis[_ename] && !globalThis.window[_ename]) {
                globalThis.window[_ename] = globalThis[_ename];
            }
        }
    }

