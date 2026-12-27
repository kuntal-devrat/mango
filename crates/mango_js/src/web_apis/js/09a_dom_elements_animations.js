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
        if (activeCount > 0 && typeof _mangoNotifyRafQueued === 'function') {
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
                var blended = _interpolateValues(effA, effB, intervalT, prop);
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

    var _cssAnimationElements = new Set();

    function _parseCssTimeMs(s) {
        if (!s) return 0;
        var t = String(s).trim().toLowerCase();
        if (t.endsWith('ms')) return parseFloat(t) || 0;
        if (t.endsWith('s')) return (parseFloat(t) || 0) * 1000;
        return parseFloat(t) || 0;
    }

    function _syncCssAnimationsForElement(el) {
        if (!el || el._nodeId === undefined || typeof globalThis._getCssAnimations !== 'function') return;
        var info;
        try { info = JSON.parse(globalThis._getCssAnimations(el._nodeId)); } catch (e) { return; }
        if (!info) return;
        el._cssAnimMap = el._cssAnimMap || {};
        el._animations = el._animations || [];

        if (info.synced && info.items && info.items.length > 0) {
            _cssAnimationElements.add(el);
            for (var i = 0; i < info.items.length; i++) {
                var item = info.items[i];
                var anim = el._cssAnimMap[item.name];
                if (!anim) {
                    var eff = new KeyframeEffect(el, [], {
                        duration: item.duration,
                        delay: item.delay,
                        fill: 'both'
                    });
                    eff._duration = item.duration;
                    eff._delay = item.delay;
                    anim = new Animation(eff);
                    anim._isCssAnimation = true;
                    anim.animationName = item.name;
                    anim._duration = item.duration;
                    anim._delay = item.delay;
                    anim._currentTime = item.currentTime;
                    anim.playState = (item.playState === 'finished') ? 'finished' : 'running';
                    if (item.playState === 'finished' && typeof anim._resolveFinished === 'function') {
                        anim._resolveFinished(anim);
                    }
                    el._cssAnimMap[item.name] = anim;
                } else {
                    anim._duration = item.duration;
                    anim._delay = item.delay;
                    anim._currentTime = item.currentTime;
                    if (item.playState === 'finished' && anim.playState !== 'finished') {
                        anim.finish();
                    }
                }
            }
            return;
        }

        if (!info.synced && typeof globalThis.getComputedStyle === 'function') {
            var cs = globalThis.getComputedStyle(el);
            if (!cs) return;
            var namesStr = cs.getPropertyValue ? cs.getPropertyValue('animation-name') : '';
            if (!namesStr || namesStr === 'none') return;
            var names = namesStr.split(',').map(function(s) { return s.trim(); });
            var durs = (cs.getPropertyValue('animation-duration') || '0s').split(',').map(function(s) { return _parseCssTimeMs(s); });
            var delays = (cs.getPropertyValue('animation-delay') || '0s').split(',').map(function(s) { return _parseCssTimeMs(s); });
            var iters = (cs.getPropertyValue('animation-iteration-count') || '1').split(',').map(function(s) { return s.trim(); });
            var kfList = info.keyframes || [];
            for (var j = 0; j < names.length; j++) {
                var name = names[j];
                if (!name || name === 'none') continue;
                if (kfList.length > 0 && kfList.indexOf(name) === -1) continue;
                var dur = durs[j % durs.length] || 0;
                var delay = delays[j % delays.length] || 0;
                var iter = iters[j % iters.length] || '1';
                if (dur <= 0 && iter !== 'infinite') continue;
                _cssAnimationElements.add(el);
                if (!el._cssAnimMap[name]) {
                    var eff = new KeyframeEffect(el, [], {
                        duration: dur,
                        delay: delay,
                        fill: 'both'
                    });
                    eff._duration = dur;
                    eff._delay = delay;
                    var animObj = new Animation(eff);
                    animObj._isCssAnimation = true;
                    animObj.animationName = name;
                    animObj._duration = dur;
                    animObj._delay = delay;
                    animObj._currentTime = 0;
                    animObj.playState = 'running';
                    el._cssAnimMap[name] = animObj;
                }
            }
        }
    }

    globalThis.__mangoSyncCssAnimations = function() {
        _cssAnimationElements.forEach(function(el) {
            _syncCssAnimationsForElement(el);
        });
    };

    function _getElementAnimations(el) {
        if (!el) return [];
        _syncCssAnimationsForElement(el);
        return (el._animations || []).filter(function(a) { return a && a.playState !== 'idle'; });
    }
    globalThis._getElementAnimations = _getElementAnimations;

    globalThis.Element.prototype.animate               = function(keyframes, options) {
        return _elementAnimate(this, keyframes, options);
    };
    globalThis.Element.prototype.getAnimations         = function() {
        return _getElementAnimations(this);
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
                        var anims = _getElementAnimations(el);
                        for (var j = 0; j < anims.length; j++) {
                            var anim = anims[j];
                            if (anim && anim.playState !== 'idle' && results.indexOf(anim) === -1) {
                                results.push(anim);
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

