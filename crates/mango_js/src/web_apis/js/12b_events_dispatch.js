    // ── 27. Event classes ─────────────────────────────────────────────────────
    function _isTrustedGetter() {
        return !!this._isTrusted;
    }

    function _initEventCore(self, type, dict) {
        self.type              = String(type);
        var _b = false, _c = false, _comp = false;
        if (dict !== undefined && dict !== null) {
            _b = !!dict.bubbles;
            _c = !!dict.cancelable;
            _comp = !!dict.composed;
        }
        self.bubbles           = _b;
        self._cancelable       = _c;
        self.composed          = _comp;
        self.defaultPrevented  = false;
        self.timeStamp         = (typeof performance !== 'undefined' && performance.now) ? performance.now() : Date.now();
        self.eventPhase        = 0;
        self._isTrusted        = false;
        self.target            = null;
        self.currentTarget     = null;
        self._stopped          = false;
        self._stopImmediate    = false;
        self._currentPassive   = false;
        self._dispatchFlag     = false;
        self._initialized      = true;
        Object.defineProperty(self, 'isTrusted', {
            get: _isTrustedGetter,
            enumerable: true,
            configurable: false
        });
    }
    globalThis._initEventCore = _initEventCore;

    globalThis.Event = function(type, dict) {
        if (!new.target && !(this instanceof globalThis.Event)) {
            throw new TypeError("Failed to construct 'Event': Please use the 'new' operator, this DOM object constructor cannot be called as a function.");
        }
        if (arguments.length === 0) {
            throw new TypeError("Failed to construct 'Event': 1 argument required, but only 0 present.");
        }
        _initEventCore(this, type, dict);
    };
    // Wire Event subclasses that were defined in earlier web_apis modules before Event existed.
    if (typeof globalThis.TaskPriorityChangeEvent === 'function' && globalThis.TaskPriorityChangeEvent.prototype) {
        Object.setPrototypeOf(globalThis.TaskPriorityChangeEvent.prototype, globalThis.Event.prototype);
    }
    if (typeof globalThis.MediaQueryListEvent === 'function' && globalThis.MediaQueryListEvent.prototype) {
        Object.setPrototypeOf(globalThis.MediaQueryListEvent.prototype, globalThis.Event.prototype);
    }
    Object.defineProperty(globalThis.Event.prototype, 'isTrusted', {
        get: _isTrustedGetter,
        enumerable: true,
        configurable: false
    });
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
    Object.defineProperty(globalThis.Event.prototype, 'returnValue', {
        get: function() {
            return !this.defaultPrevented;
        },
        set: function(v) {
            if (!v) {
                this.preventDefault();
            }
        },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(globalThis.Event.prototype, 'cancelBubble', {
        get: function() {
            return !!this._stopped;
        },
        set: function(v) {
            if (v) {
                this._stopped = true;
            }
        },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(globalThis.Event.prototype, 'srcElement', {
        get: function() {
            return this.target;
        },
        configurable: true,
        enumerable: true
    });
    globalThis.Event.NONE = 0;
    globalThis.Event.CAPTURING_PHASE = 1;
    globalThis.Event.AT_TARGET = 2;
    globalThis.Event.BUBBLING_PHASE = 3;
    globalThis.Event.prototype.NONE = 0;
    globalThis.Event.prototype.CAPTURING_PHASE = 1;
    globalThis.Event.prototype.AT_TARGET = 2;
    globalThis.Event.prototype.BUBBLING_PHASE = 3;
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
    };
    globalThis.Event.prototype.stopImmediatePropagation = function() {
        this._stopped = true;
        this._stopImmediate = true;
    };
    globalThis.Event.prototype.composedPath = function() { return []; };
    globalThis.Event.prototype.initEvent = function(type, bubbles, cancelable) {
        if (arguments.length === 0) {
            throw new TypeError("Failed to execute 'initEvent' on 'Event': 1 argument required, but only 0 present.");
        }
        if (this._dispatchFlag) return;
        this._initialized = true;
        this._stopped = false;
        this._stopImmediate = false;
        this.defaultPrevented = false;
        this._isTrusted = false;
        this.target = null;
        this.type = String(type);
        this.bubbles = !!bubbles;
        this.cancelable = !!cancelable;
    };
    globalThis.Event.prototype.constructor = globalThis.Event;

    globalThis.UIEvent = function(type, dict) {
        if (!new.target && !(this instanceof globalThis.UIEvent)) {
            throw new TypeError("Failed to construct 'UIEvent': Please use the 'new' operator, this DOM object constructor cannot be called as a function.");
        }
        if (arguments.length === 0) {
            throw new TypeError("Failed to construct 'UIEvent': 1 argument required, but only 0 present.");
        }
        globalThis.Event.call(this, type, dict);
        dict = dict || {};
        if (dict.view !== undefined && dict.view !== null) {
            if (typeof dict.view !== 'object' && typeof dict.view !== 'function') {
                throw new TypeError("Failed to construct 'UIEvent': member view is not of type Window.");
            }
            this.view = dict.view;
        } else {
            this.view = null;
        }
        this.detail = (dict && dict.detail !== undefined) ? Number(dict.detail) : 0;
    };
    globalThis.UIEvent.prototype = Object.create(globalThis.Event.prototype);
    globalThis.UIEvent.prototype.initUIEvent = function(type, bubbles, cancelable, view, detail) {
        this.initEvent(type, bubbles, cancelable);
        this.view = view || null;
        this.detail = (detail !== undefined) ? Number(detail) : 0;
    };
    globalThis.UIEvent.prototype.constructor = globalThis.UIEvent;

    globalThis.MouseEvent = function(type, dict) {
        if (!new.target && !(this instanceof globalThis.MouseEvent)) {
            throw new TypeError("Failed to construct 'MouseEvent': Please use the 'new' operator, this DOM object constructor cannot be called as a function.");
        }
        if (arguments.length === 0) {
            throw new TypeError("Failed to construct 'MouseEvent': 1 argument required, but only 0 present.");
        }
        globalThis.UIEvent.call(this, type, dict);
        dict = dict || {};
        this.clientX  = (dict.clientX !== undefined) ? Number(dict.clientX) : 0;
        this.clientY  = (dict.clientY !== undefined) ? Number(dict.clientY) : 0;
        this.screenX  = (dict.screenX !== undefined) ? Number(dict.screenX) : 0;
        this.screenY  = (dict.screenY !== undefined) ? Number(dict.screenY) : 0;
        this.pageX    = (dict.pageX !== undefined) ? Number(dict.pageX) : (this.clientX + ((typeof window !== 'undefined' && window.scrollX) || 0));
        this.pageY    = (dict.pageY !== undefined) ? Number(dict.pageY) : (this.clientY + ((typeof window !== 'undefined' && window.scrollY) || 0));
        this.offsetX  = (dict.offsetX !== undefined) ? Number(dict.offsetX) : 0;
        this.offsetY  = (dict.offsetY !== undefined) ? Number(dict.offsetY) : 0;
        this.button   = (dict.button !== undefined) ? Number(dict.button) : 0;
        this.buttons  = (dict.buttons !== undefined) ? Number(dict.buttons) : 0;
        this.ctrlKey  = !!dict.ctrlKey;
        this.shiftKey = !!dict.shiftKey;
        this.altKey   = !!dict.altKey;
        this.metaKey  = !!dict.metaKey;
        this.relatedTarget = (dict.relatedTarget !== undefined) ? dict.relatedTarget : null;
        this.pseudoTarget = (dict.pseudoTarget !== undefined) ? dict.pseudoTarget : null;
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
        if (!new.target && !(this instanceof globalThis.PointerEvent)) {
            throw new TypeError("Failed to construct 'PointerEvent': Please use the 'new' operator, this DOM object constructor cannot be called as a function.");
        }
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
        if (!new.target && !(this instanceof globalThis.KeyboardEvent)) {
            throw new TypeError("Failed to construct 'KeyboardEvent': Please use the 'new' operator, this DOM object constructor cannot be called as a function.");
        }
        if (arguments.length === 0) {
            throw new TypeError("Failed to construct 'KeyboardEvent': 1 argument required, but only 0 present.");
        }
        globalThis.UIEvent.call(this, type, dict);
        dict = dict || {};
        this.key         = (dict.key !== undefined) ? String(dict.key) : '';
        this.code        = (dict.code !== undefined) ? String(dict.code) : '';
        this.keyCode     = (dict.keyCode !== undefined) ? Number(dict.keyCode) : 0;
        this.charCode    = (dict.charCode !== undefined) ? Number(dict.charCode) : 0;
        this.which       = (dict.which !== undefined) ? Number(dict.which) : (this.keyCode || this.charCode || 0);
        this.location    = (dict.location !== undefined) ? Number(dict.location) : 0;
        this.repeat      = !!dict.repeat;
        this.isComposing = !!dict.isComposing;
        this.ctrlKey     = !!dict.ctrlKey;
        this.shiftKey    = !!dict.shiftKey;
        this.altKey      = !!dict.altKey;
        this.metaKey     = !!dict.metaKey;
        this.getModifierState = function(k) { return false; };
    };
    globalThis.KeyboardEvent.prototype = Object.create(globalThis.UIEvent.prototype);
    globalThis.KeyboardEvent.prototype.constructor = globalThis.KeyboardEvent;
    globalThis.KeyboardEvent.DOM_KEY_LOCATION_STANDARD = 0;
    globalThis.KeyboardEvent.DOM_KEY_LOCATION_LEFT     = 1;
    globalThis.KeyboardEvent.DOM_KEY_LOCATION_RIGHT    = 2;
    globalThis.KeyboardEvent.DOM_KEY_LOCATION_NUMPAD   = 3;

    globalThis.FocusEvent = function(type, dict) {
        if (!new.target && !(this instanceof globalThis.FocusEvent)) {
            throw new TypeError("Failed to construct 'FocusEvent': Please use the 'new' operator, this DOM object constructor cannot be called as a function.");
        }
        if (arguments.length === 0) {
            throw new TypeError("Failed to construct 'FocusEvent': 1 argument required, but only 0 present.");
        }
        globalThis.UIEvent.call(this, type, dict);
        this.relatedTarget = (dict && dict.relatedTarget !== undefined) ? dict.relatedTarget : null;
    };
    globalThis.FocusEvent.prototype = Object.create(globalThis.UIEvent.prototype);
    globalThis.FocusEvent.prototype.constructor = globalThis.FocusEvent;

    globalThis.InputEvent = function(type, dict) {
        if (!new.target && !(this instanceof globalThis.InputEvent)) {
            throw new TypeError("Failed to construct 'InputEvent': Please use the 'new' operator, this DOM object constructor cannot be called as a function.");
        }
        if (arguments.length === 0) {
            throw new TypeError("Failed to construct 'InputEvent': 1 argument required, but only 0 present.");
        }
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
        if (!new.target && !(this instanceof globalThis.WheelEvent)) {
            throw new TypeError("Failed to construct 'WheelEvent': Please use the 'new' operator, this DOM object constructor cannot be called as a function.");
        }
        if (arguments.length === 0) {
            throw new TypeError("Failed to construct 'WheelEvent': 1 argument required, but only 0 present.");
        }
        globalThis.MouseEvent.call(this, type, dict);
        dict = dict || {};
        this.deltaX    = (dict.deltaX !== undefined) ? Number(dict.deltaX) : 0.0;
        this.deltaY    = (dict.deltaY !== undefined) ? Number(dict.deltaY) : 0.0;
        this.deltaZ    = (dict.deltaZ !== undefined) ? Number(dict.deltaZ) : 0.0;
        this.deltaMode = (dict.deltaMode !== undefined) ? Number(dict.deltaMode) : 0;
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
        if (!new.target && !(this instanceof globalThis.CustomEvent)) {
            throw new TypeError("Failed to construct 'CustomEvent': Please use the 'new' operator, this DOM object constructor cannot be called as a function.");
        }
        if (arguments.length === 0) {
            throw new TypeError("Failed to construct 'CustomEvent': 1 argument required, but only 0 present.");
        }
        globalThis.Event.call(this, type, dict);
        this.detail = (dict && dict.detail !== undefined) ? dict.detail : null;
    };
    globalThis.CustomEvent.prototype = Object.create(globalThis.Event.prototype);
    globalThis.CustomEvent.prototype.constructor = globalThis.CustomEvent;
    globalThis.CustomEvent.prototype.initCustomEvent = function(t, b, c, d) {
        if (arguments.length === 0) {
            throw new TypeError("Failed to execute 'initCustomEvent' on 'CustomEvent': 1 argument required, but only 0 present.");
        }
        this.initEvent(t, b, c);
        this.detail = (d !== undefined) ? d : null;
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

    globalThis.PromiseRejectionEvent = function(type, dict) {
        if (!dict || !('promise' in dict)) {
            throw new TypeError("Failed to construct 'PromiseRejectionEvent': Failed to read the 'promise' property from 'PromiseRejectionEventInit': Required member is undefined.");
        }
        globalThis.Event.call(this, type, dict);
        this.promise = dict.promise;
        this.reason = dict.reason;
    };
    globalThis.PromiseRejectionEvent.prototype = Object.create(globalThis.Event.prototype);
    globalThis.PromiseRejectionEvent.prototype.constructor = globalThis.PromiseRejectionEvent;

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
        if (!new.target && !(this instanceof globalThis.CompositionEvent)) {
            throw new TypeError("Failed to construct 'CompositionEvent': Please use the 'new' operator, this DOM object constructor cannot be called as a function.");
        }
        if (arguments.length === 0) {
            throw new TypeError("Failed to construct 'CompositionEvent': 1 argument required, but only 0 present.");
        }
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

    if (globalThis.MediaQueryListEvent && globalThis.Event) {
        Object.setPrototypeOf(globalThis.MediaQueryListEvent.prototype, globalThis.Event.prototype);
    }

    if (globalThis.window) {
        var _allEvtTypes = [
            'Event', 'UIEvent', 'MouseEvent', 'PointerEvent', 'KeyboardEvent', 'FocusEvent',
            'InputEvent', 'WheelEvent', 'DragEvent', 'TouchEvent', 'CustomEvent', 'ToggleEvent',
            'HashChangeEvent', 'PopStateEvent', 'ErrorEvent', 'PromiseRejectionEvent', 'StorageEvent', 'TransitionEvent',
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

