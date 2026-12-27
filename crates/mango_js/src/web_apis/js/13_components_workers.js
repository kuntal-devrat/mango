    // ── 27b. MessagePort & MessageChannel (React Scheduler / WHATWG) ───────────
    function MessagePort() {
        if (typeof globalThis.EventTarget === 'function') {
            globalThis.EventTarget.call(this);
        }
        this._listeners = {};
        this._entangled = null;
        this._closed = false;
        this._started = false;
        this._queue = [];
        this._onmessage = null;
        this._onmessageerror = null;
    }
    if (typeof globalThis.EventTarget === 'function') {
        MessagePort.prototype = Object.create(globalThis.EventTarget.prototype);
    } else {
        MessagePort.prototype = {};
    }
    MessagePort.prototype.constructor = MessagePort;

    if (!MessagePort.prototype.addEventListener) {
        MessagePort.prototype.addEventListener = function(type, listener, opts) {
            var t = String(type);
            if (!this._listeners[t]) this._listeners[t] = [];
            this._listeners[t].push(listener);
        };
        MessagePort.prototype.removeEventListener = function(type, listener, opts) {
            var t = String(type);
            if (!this._listeners[t]) return;
            this._listeners[t] = this._listeners[t].filter(function(l) { return l !== listener; });
        };
        MessagePort.prototype.dispatchEvent = function(evt) {
            var t = String(evt.type || evt);
            if (this._listeners[t]) {
                var list = this._listeners[t].slice();
                for (var i = 0; i < list.length; i++) {
                    try {
                        if (typeof list[i] === 'function') list[i].call(this, evt);
                        else if (list[i] && typeof list[i].handleEvent === 'function') list[i].handleEvent(evt);
                    } catch(e) {}
                }
            }
            return true;
        };
    }

    Object.defineProperty(MessagePort.prototype, 'onmessage', {
        get: function() { return this._onmessage; },
        set: function(fn) {
            this._onmessage = fn;
            if (fn) {
                this.start();
            }
        },
        configurable: true,
        enumerable: true
    });

    Object.defineProperty(MessagePort.prototype, 'onmessageerror', {
        get: function() { return this._onmessageerror; },
        set: function(fn) { this._onmessageerror = fn; },
        configurable: true,
        enumerable: true
    });

    MessagePort.prototype.start = function() {
        if (this._started) return;
        this._started = true;
        this._drain();
    };

    MessagePort.prototype.close = function() {
        this._closed = true;
        this._queue = [];
    };

    MessagePort.prototype._drain = function() {
        if (!this._started || this._closed) return;
        while (this._queue.length > 0) {
            var msg = this._queue.shift();
            this._dispatch(msg);
        }
    };

    MessagePort.prototype._dispatch = function(msg) {
        if (this._closed) return;
        var ev = (typeof globalThis.MessageEvent === 'function')
            ? new globalThis.MessageEvent('message', { data: msg.data, ports: msg.ports || [] })
            : { type: 'message', data: msg.data, ports: msg.ports || [] };
        if (typeof this._onmessage === 'function') {
            try { this._onmessage.call(this, ev); } catch(e) {
                if (typeof console !== 'undefined' && console.error) console.error(e);
            }
        }
        if (typeof this.dispatchEvent === 'function') {
            this.dispatchEvent(ev);
        }
    };

    MessagePort.prototype.postMessage = function(data, transfer) {
        if (this._closed || !this._entangled || this._entangled._closed) return;
        var target = this._entangled;
        var clonedData = data;
        try {
            if (typeof structuredClone === 'function') {
                clonedData = structuredClone(data);
            }
        } catch(e) {
            clonedData = data;
        }

        var msg = {
            data: clonedData,
            ports: Array.isArray(transfer) ? transfer : []
        };

        // Per WHATWG HTML spec, MessagePort.postMessage queues a macrotask (not a
        // microtask) so React's MessageChannel scheduler yields for rAF and paint.
        var defer = (typeof setTimeout === 'function')
            ? function(cb) { setTimeout(cb, 0); }
            : queueMicrotask;
        defer(function() {
            if (target._closed) return;
            if (target._started) {
                target._dispatch(msg);
            } else {
                target._queue.push(msg);
            }
        });
    };

    function MessageChannel() {
        var p1 = new MessagePort();
        var p2 = new MessagePort();
        p1._entangled = p2;
        p2._entangled = p1;
        this.port1 = p1;
        this.port2 = p2;
    }
    globalThis.MessagePort = MessagePort;
    globalThis.MessageChannel = MessageChannel;
    if (typeof window !== 'undefined') {
        window.MessagePort = MessagePort;
        window.MessageChannel = MessageChannel;
    }


    globalThis.CloseEvent = function(type, dict) {
        globalThis.Event.call(this, type, dict);
        dict = dict || {};
        this.code = dict.code !== undefined ? dict.code : 1000;
        this.reason = dict.reason || '';
        this.wasClean = !!dict.wasClean;
    };
    globalThis.CloseEvent.prototype = Object.create(globalThis.Event.prototype);
    globalThis.CloseEvent.prototype.constructor = globalThis.CloseEvent;

    // ── 28. Web Components V1 Custom Elements Engine ──────────────────────────
    globalThis.WebComponents = { ready: true };

    function _upgradeCustomElement(el, ctor) {
        if (!el || typeof el !== 'object' || el._isCustomConstructed) return;
        if (!ctor || typeof ctor !== 'function') return;

        el._isCustomConstructed = true;
        if (ctor.prototype) {
            Object.setPrototypeOf(el, ctor.prototype);
        }

        var prevCandidate = globalThis._customElementsUpgradeCandidate;
        globalThis._customElementsUpgradeCandidate = el;
        var constructed = null;
        try {
            constructed = Reflect.construct(ctor, [], ctor);
        } catch (e) {
            if (typeof console !== 'undefined' && console.warn) {
                console.warn("[_upgradeCustomElement construct error on " + (el.tagName||"") + "]: " + (e.stack || e));
            }
            try {
                ctor.call(el);
            } catch (e2) {
                if (typeof console !== 'undefined' && console.warn) {
                    console.warn("[_upgradeCustomElement ctor.call error on " + (el.tagName||"") + "]: " + (e2.stack || e2));
                }
            }
        } finally {
            globalThis._customElementsUpgradeCandidate = prevCandidate;
        }

        if (constructed && constructed !== el) {
            var props = Object.getOwnPropertyNames(constructed);
            for (var i = 0; i < props.length; i++) {
                var p = props[i];
                if (p !== 'constructor') {
                    try { el[p] = constructed[p]; } catch(e) {}
                }
            }
        }

        // Trigger initial observedAttributes
        var obs = (ctor && ctor.observedAttributes) || el.observedAttributes;
        if (Array.isArray(obs) && typeof el.attributeChangedCallback === 'function' && typeof el.getAttribute === 'function') {
            for (var a = 0; a < obs.length; a++) {
                var attrName = obs[a];
                if (el.hasAttribute && el.hasAttribute(attrName)) {
                    var val = el.getAttribute(attrName);
                    try {
                        el.attributeChangedCallback(attrName, null, val, null);
                    } catch(e) {}
                }
            }
        }

        // Trigger created, connectedCallback, and attached if element is attached to document
        if (typeof el.created === 'function' && !el._isCreatedCalled) {
            el._isCreatedCalled = true;
            try { el.created(); } catch(e) {
                if (typeof console !== 'undefined' && console.warn) {
                    console.warn("[_upgradeCustomElement created error on " + (el.tagName||"") + "]: " + (e.stack || e));
                }
            }
        }
        if (el.isConnected && !el._isCustomConnected) {
            if (typeof el.connectedCallback === 'function') {
                el._isCustomConnected = true;
                try {
                    el.connectedCallback();
                } catch(e) {
                    if (typeof console !== 'undefined' && console.warn) {
                        console.warn("[_upgradeCustomElement connectedCallback error on " + (el.tagName||"") + "]: " + (e.stack || e));
                    }
                }
            }
            if (typeof el.attached === 'function' && !el._isAttachedCalled) {
                el._isAttachedCalled = true;
                try { el.attached(); } catch(e) {
                    if (typeof console !== 'undefined' && console.warn) {
                        console.warn("[_upgradeCustomElement attached error on " + (el.tagName||"") + "]: " + (e.stack || e));
                    }
                }
            }
            if (el.polymerController && typeof el.polymerController.attached === 'function' && !el.polymerController._isAttachedCalled) {
                el.polymerController._isAttachedCalled = true;
                try { el.polymerController.attached(); } catch(e) {
                    if (typeof console !== 'undefined' && console.warn) {
                        console.warn("[_upgradeCustomElement polymerController.attached error on " + (el.tagName||"") + "]: " + (e.stack || e));
                    }
                }
            }
        }
    }
    globalThis._upgradeCustomElement = _upgradeCustomElement;

    function _upgradeTree(node, targetName, targetCtor, visited) {
        if (!node) return;
        var hasRegistry = (typeof globalThis !== 'undefined' && globalThis.customElements && globalThis.customElements._registry && Object.keys(globalThis.customElements._registry).length > 0);
        if (!hasRegistry && !targetName) return;
        if (!visited) visited = new Set();
        if (visited.has(node)) return;
        visited.add(node);
        if (node.nodeType === 1) { // Element
            var tag = (node.tagName || '').toLowerCase();
            var isVal = (node.getAttribute && node.getAttribute('is')) ? String(node.getAttribute('is')).toLowerCase() : null;
            var match = false;
            var ctor = null;
            if (targetName) {
                if (tag === targetName || isVal === targetName) {
                    match = true;
                    ctor = targetCtor || (globalThis.customElements && globalThis.customElements.get(targetName));
                }
            } else {
                ctor = (globalThis.customElements && isVal && globalThis.customElements.get(isVal)) ||
                       (globalThis.customElements && globalThis.customElements.get(tag));
                if (ctor) match = true;
            }
            if (match && ctor && globalThis._upgradeCustomElement) {
                globalThis._upgradeCustomElement(node, ctor);
            }
            var sr = node._shadowRoot || node.shadowRoot;
            if (sr) {
                _upgradeTree(sr, targetName, targetCtor, visited);
            }
        } else if (node.nodeType === 9) { // Document
            if (node.documentElement) {
                _upgradeTree(node.documentElement, targetName, targetCtor, visited);
            }
        }
        var kids = node.childNodes;
        if (kids) {
            for (var k = 0; k < kids.length; k++) {
                _upgradeTree(kids[k], targetName, targetCtor, visited);
            }
        }
    }
    globalThis._upgradeTree = _upgradeTree;

    globalThis.CustomElementRegistry = function() {
        this._registry = {};
        this._definitions = {};
        this._whenDefinedPromises = {};
    };
    globalThis.CustomElementRegistry.prototype.define = function(name, ctor, opts) {
        name = String(name).toLowerCase();
        if (!/^[a-z][a-z0-9._-]*-[a-z0-9._-]*$/.test(name)) {
            throw new TypeError("Failed to execute 'define' on 'CustomElementRegistry': '" + name + "' is not a valid custom element name.");
        }
        var reserved = [
            'annotation-xml', 'color-profile', 'font-face', 'font-face-src',
            'font-face-uri', 'font-face-format', 'font-face-name', 'missing-glyph'
        ];
        if (reserved.indexOf(name) !== -1) {
            throw new TypeError("Failed to execute 'define' on 'CustomElementRegistry': '" + name + "' is a reserved custom element name.");
        }
        if (typeof ctor !== 'function') {
            throw new TypeError("Failed to execute 'define' on 'CustomElementRegistry': The constructor must be a function.");
        }
        var DomEx = globalThis.DOMException || DOMException;
        if (this._registry[name]) {
            throw new DomEx("Failed to execute 'define' on 'CustomElementRegistry': the name '" + name + "' has already been used with this registry", "NotSupportedError");
        }
        for (var k in this._registry) {
            if (this._registry[k] === ctor) {
                throw new DomEx("Failed to execute 'define' on 'CustomElementRegistry': this constructor has already been used with this registry", "NotSupportedError");
            }
        }
        this._registry[name] = ctor;
        if (ctor && ctor.prototype) {
            if (typeof ctor.prototype.attached === 'function') {
                var origAtt = ctor.prototype.attached;
                ctor.prototype.attached = function() {
                    try {
                        return origAtt.apply(this, arguments);
                    } catch(e) {
                        try { console.warn('[CustomElement attached exception guarded]:', e && e.message); } catch(_) {}
                    }
                };
            }
            if (typeof ctor.prototype.connectedCallback === 'function') {
                var origConn = ctor.prototype.connectedCallback;
                ctor.prototype.connectedCallback = function() {
                    try {
                        return origConn.apply(this, arguments);
                    } catch(e) {
                        try { console.warn('[CustomElement connectedCallback exception guarded on ' + (this.tagName || '') + ']:', e && e.message); } catch(_) {}
                    }
                };
            }
        }
        var ext = (opts && opts.extends) ? String(opts.extends).toLowerCase() : null;
        var disabledFeatures = [];
        try {
            var rawDf = ctor && ctor.disabledFeatures;
            if (rawDf !== undefined && rawDf !== null) {
                if (typeof rawDf === 'string') {
                    throw new TypeError("disabledFeatures must be iterable");
                }
                if (typeof rawDf[Symbol.iterator] === 'function') {
                    var iter = rawDf[Symbol.iterator]();
                    var step;
                    while (!(step = iter.next()).done) {
                        disabledFeatures.push(String(step.value));
                    }
                }
            }
        } catch (e) {
            throw e;
        }
        if (!this._definitions) this._definitions = {};
        this._definitions[name] = { constructor: ctor, extends: ext, disabledFeatures: disabledFeatures };

        // Upgrade in document tree
        if (typeof document !== 'undefined') {
            try {
                var root = document.documentElement || document.body || document;
                _upgradeTree(root, name, ctor);
            } catch(e) {}
        }

        if (this._whenDefinedPromises && this._whenDefinedPromises[name]) {
            var cbs = this._whenDefinedPromises[name];
            delete this._whenDefinedPromises[name];
            for (var j = 0; j < cbs.length; j++) {
                try { cbs[j](ctor); } catch(e) {}
            }
        }
    };
    globalThis.CustomElementRegistry.prototype.get = function(n) {
        return this._registry[String(n).toLowerCase()];
    };
    globalThis.CustomElementRegistry.prototype.getName = function(ctor) {
        for (var k in this._registry) {
            if (this._registry[k] === ctor) return k;
        }
        return null;
    };
    globalThis.CustomElementRegistry.prototype.upgrade = function(root) {
        if (!root) return;
        _upgradeTree(root, null, null);
    };
    globalThis.CustomElementRegistry.prototype.whenDefined = function(n) {
        var name = String(n).toLowerCase();
        if (!/^[a-z][a-z0-9._-]*-[a-z0-9._-]*$/.test(name)) {
            return Promise.reject(new SyntaxError("Failed to execute 'whenDefined' on 'CustomElementRegistry': '" + name + "' is not a valid custom element name."));
        }
        if (this._registry[name]) {
            return Promise.resolve(this._registry[name]);
        }
        var self = this;
        return new Promise(function(resolve) {
            if (!self._whenDefinedPromises) self._whenDefinedPromises = {};
            if (!self._whenDefinedPromises[name]) self._whenDefinedPromises[name] = [];
            self._whenDefinedPromises[name].push(resolve);
        });
    };
    if (!globalThis.customElements) {
        globalThis.customElements = new globalThis.CustomElementRegistry();
    }

    // ── 28.1 ElementInternals & HTMLElement.prototype.attachInternals ──────
    function ElementInternals() {
        throw new TypeError("Illegal constructor");
    }
    Object.defineProperty(ElementInternals.prototype, 'shadowRoot', {
        get: function() {
            if (!this || !this._host) throw new TypeError("Illegal invocation");
            var host = this._host;
            if (host._shadowRootInstance !== undefined) return host._shadowRootInstance;
            if (host._nodeId !== undefined && typeof _getShadowRoot === 'function') {
                var srId = _getShadowRoot(host._nodeId);
                if (srId && typeof _wrapElement === 'function') {
                    var sr = _wrapElement(srId);
                    sr.host = host;
                    sr.mode = (typeof _getShadowRootMode === 'function') ? _getShadowRootMode(host._nodeId) : 'open';
                    sr._isShadowRoot = true;
                    host._shadowRootInstance = sr;
                    return sr;
                }
            }
            return null;
        },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(ElementInternals.prototype, 'form', {
        get: function() { return this._host && this._host.closest ? this._host.closest('form') : null; },
        configurable: true, enumerable: true
    });
    Object.defineProperty(ElementInternals.prototype, 'willValidate', {
        get: function() { return Boolean(this._formAssociated); },
        configurable: true, enumerable: true
    });
    Object.defineProperty(ElementInternals.prototype, 'validity', {
        get: function() {
            return this._validity || {
                valueMissing: false, typeMismatch: false, patternMismatch: false,
                tooLong: false, tooShort: false, rangeUnderflow: false, rangeOverflow: false,
                stepMismatch: false, badInput: false, customError: false, valid: true
            };
        },
        configurable: true, enumerable: true
    });
    Object.defineProperty(ElementInternals.prototype, 'validationMessage', {
        get: function() { return this._validationMessage || ''; },
        configurable: true, enumerable: true
    });
    Object.defineProperty(ElementInternals.prototype, 'labels', {
        get: function() { return []; },
        configurable: true, enumerable: true
    });
    ElementInternals.prototype.setFormValue = function(value, state) {
        this._formValue = value === undefined ? null : value;
        this._formState = state === undefined ? value : state;
    };
    ElementInternals.prototype.setValidity = function(flags, message, anchor) {
        var f = flags || {};
        var hasErr = Boolean(
            f.valueMissing || f.typeMismatch || f.patternMismatch || f.tooLong ||
            f.tooShort || f.rangeUnderflow || f.rangeOverflow || f.stepMismatch ||
            f.badInput || f.customError
        );
        if (hasErr && (message === undefined || message === null || message === '')) {
            throw new TypeError("Failed to execute 'setValidity' on 'ElementInternals': message must be provided when flags are true.");
        }
        this._validity = {
            valueMissing: !!f.valueMissing, typeMismatch: !!f.typeMismatch,
            patternMismatch: !!f.patternMismatch, tooLong: !!f.tooLong,
            tooShort: !!f.tooShort, rangeUnderflow: !!f.rangeUnderflow,
            rangeOverflow: !!f.rangeOverflow, stepMismatch: !!f.stepMismatch,
            badInput: !!f.badInput, customError: !!f.customError,
            valid: !hasErr
        };
        this._validationMessage = hasErr ? String(message) : '';
        this._validityAnchor = anchor || null;
    };
    ElementInternals.prototype.checkValidity = function() {
        return !this._validity || this._validity.valid !== false;
    };
    ElementInternals.prototype.reportValidity = function() {
        return this.checkValidity();
    };

    var _internalsAriaProps = [
        "role", "ariaActiveDescendantElement", "ariaAtomic", "ariaAutoComplete",
        "ariaBrailleLabel", "ariaBrailleRoleDescription", "ariaBusy", "ariaChecked",
        "ariaColCount", "ariaColIndex", "ariaColSpan", "ariaControlsElements",
        "ariaCurrent", "ariaDescribedByElements", "ariaDetailsElements", "ariaDisabled",
        "ariaErrorMessageElements", "ariaExpanded", "ariaFlowToElements", "ariaHasPopup",
        "ariaHidden", "ariaInvalid", "ariaKeyShortcuts", "ariaLabel",
        "ariaLabelledByElements", "ariaLevel", "ariaLive", "ariaModal",
        "ariaMultiLine", "ariaMultiSelectable", "ariaOrientation", "ariaOwnsElements",
        "ariaPlaceholder", "ariaPosInSet", "ariaPressed", "ariaReadOnly",
        "ariaRelevant", "ariaRequired", "ariaRoleDescription", "ariaRowCount",
        "ariaRowIndex", "ariaRowSpan", "ariaSelected", "ariaSetSize",
        "ariaSort", "ariaValueMax", "ariaValueMin", "ariaValueNow", "ariaValueText"
    ];
    for (var _apIdx = 0; _apIdx < _internalsAriaProps.length; _apIdx++) {
        (function(prop) {
            Object.defineProperty(ElementInternals.prototype, prop, {
                get: function() {
                    if (this === ElementInternals.prototype) throw new TypeError("Illegal invocation");
                    if (!this._aria) return null;
                    return this._aria[prop] !== undefined ? this._aria[prop] : null;
                },
                set: function(val) {
                    if (this === ElementInternals.prototype) throw new TypeError("Illegal invocation");
                    if (!this._aria) this._aria = {};
                    this._aria[prop] = (val === null || val === undefined) ? null : val;
                    if (this._host) {
                        if (!this._host._internalsAria) this._host._internalsAria = {};
                        this._host._internalsAria[prop] = this._aria[prop];
                    }
                },
                configurable: true,
                enumerable: true
            });
        })(_internalsAriaProps[_apIdx]);
    }
    globalThis.ElementInternals = ElementInternals;

    if (globalThis.HTMLElement && globalThis.HTMLElement.prototype) {
        globalThis.HTMLElement.prototype.attachInternals = function() {
            var DomEx = globalThis.DOMException || DOMException;
            if (!this || !(this instanceof globalThis.HTMLElement)) {
                throw new TypeError("Illegal invocation");
            }
            var ns = this.namespaceURI;
            if (ns !== undefined && ns !== null && ns !== 'http://www.w3.org/1999/xhtml') {
                throw new DomEx("Failed to execute 'attachInternals' on 'HTMLElement': The target element is not an HTML element.", "NotSupportedError");
            }
            if (this.getAttribute && this.getAttribute('is') !== null) {
                throw new DomEx("Failed to execute 'attachInternals' on 'HTMLElement': Unable to attach ElementInternals to a customized built-in element.", "NotSupportedError");
            }
            var tag = (this.localName || this.tagName || '').toLowerCase();
            var reg = globalThis.customElements;
            var def = reg && reg._definitions ? reg._definitions[tag] : null;
            if (!def || def.extends) {
                throw new DomEx("Failed to execute 'attachInternals' on 'HTMLElement': The target element is not a custom element.", "NotSupportedError");
            }
            if (def.disabledFeatures && def.disabledFeatures.indexOf('internals') !== -1) {
                throw new DomEx("Failed to execute 'attachInternals' on 'HTMLElement': ElementInternals are disabled for this custom element.", "NotSupportedError");
            }
            if (this._internalsAttached) {
                throw new DomEx("Failed to execute 'attachInternals' on 'HTMLElement': ElementInternals for the specified element was already attached.", "NotSupportedError");
            }
            this._internalsAttached = true;
            var internals = Object.create(ElementInternals.prototype);
            internals._host = this;
            internals._aria = this._internalsAria || {};
            this._internalsAria = internals._aria;
            internals._formAssociated = Boolean(def.constructor && def.constructor.formAssociated);
            internals._validity = null;
            internals._validationMessage = '';
            this._internals = internals;
            return internals;
        };
    }

    // ── 28.5 Constructable Stylesheets (CSSOM §2) moved to 22_cssom_rules.js & 23_cssom_parser.js

    // ── 29. Blob / File / FileReader ──────────────────────────────────────────
    // (Full standard implementations of Blob, File, and FileReader are defined above in section 19)

    // ── 30. Promise (ensure standard existence) ──────────────────────────────
    if (typeof Promise === 'undefined') {
        // Minimal synchronous Promise polyfill as last-resort fallback
        globalThis.Promise = function(executor) {
            this._state = 'pending'; this._val = undefined; this._cb = [];
            var self = this;
            function resolve(v) { if (self._state !== 'pending') return; self._state = 'fulfilled'; self._val = v; self._cb.forEach(function(c) { if (c.onFulfilled) try { c.onFulfilled(v); } catch(e) {} }); }
            function reject(r)  { if (self._state !== 'pending') return; self._state = 'rejected';  self._val = r; self._cb.forEach(function(c) { if (c.onRejected)  try { c.onRejected(r);  } catch(e) {} }); }
            try { executor(resolve, reject); } catch(e) { reject(e); }
        };
        globalThis.Promise.prototype.then = function(onF, onR) {
            var self = this;
            return new Promise(function(res, rej) {
                self._cb.push({ onFulfilled: onF ? function(v) { try { res(onF(v)); } catch(e) { rej(e); } } : res, onRejected: onR ? function(r) { try { res(onR(r)); } catch(e) { rej(e); } } : rej });
                if (self._state === 'fulfilled' && onF) try { res(onF(self._val)); } catch(e) { rej(e); }
                if (self._state === 'rejected'  && onR) try { res(onR(self._val)); } catch(e) { rej(e); }
            });
        };
        globalThis.Promise.prototype.catch  = function(fn) { return this.then(undefined, fn); };
        globalThis.Promise.prototype.finally= function(fn) { return this.then(function(v){ fn(); return v; }, function(r){ fn(); throw r; }); };
        globalThis.Promise.resolve = function(v) { return new Promise(function(res) { res(v); }); };
        globalThis.Promise.reject  = function(r) { return new Promise(function(_, rej) { rej(r); }); };
        globalThis.Promise.all     = function(ps) { return new Promise(function(res, rej) { if (!ps.length) { res([]); return; } var out=[],done=0; ps.forEach(function(p,i){ Promise.resolve(p).then(function(v){ out[i]=v; if(++done===ps.length) res(out); },rej); }); }); };
        globalThis.Promise.allSettled = function(ps) { return new Promise(function(res) { if (!ps.length) { res([]); return; } var out=[],done=0; ps.forEach(function(p,i){ Promise.resolve(p).then(function(v){ out[i]={status:'fulfilled',value:v};  if(++done===ps.length) res(out); },function(r){ out[i]={status:'rejected',reason:r}; if(++done===ps.length) res(out); }); }); }); };
        globalThis.Promise.race    = function(ps) { return new Promise(function(res,rej) { ps.forEach(function(p){ Promise.resolve(p).then(res,rej); }); }); };
        globalThis.Promise.any     = function(ps) { return new Promise(function(res,rej) { var errs=[],done=0; ps.forEach(function(p,i){ Promise.resolve(p).then(res,function(r){ errs[i]=r; if(++done===ps.length) rej(new Error('All promises rejected')); }); }); }); };
    }

    // ── 31. queueMicrotask ────────────────────────────────────────────────────
    globalThis.queueMicrotask = function(fn) {
        if (typeof fn !== 'function') {
            throw new TypeError("Failed to execute 'queueMicrotask': The callback provided as parameter 1 is not a function.");
        }
        Promise.resolve().then(function() {
            try {
                fn();
            } catch(e) {
                if (typeof globalThis.reportError === 'function') {
                    globalThis.reportError(e);
                } else if (typeof console !== 'undefined' && console.error) {
                    console.error(e);
                }
            }
        });
    };
    if (globalThis.window) globalThis.window.queueMicrotask = globalThis.queueMicrotask;

    // ── 32. Web Worker & Service Worker ──────────────────────────
    var _nextWorkerId = 1;
    var _activeWorkers = {};

    globalThis._mangoDispatchWorkerMessage = function(id, dataStr) {
        var w = _activeWorkers[id];
        if (!w || w._terminated) return;
        var data;
        try { data = JSON.parse(dataStr); } catch(e) { data = dataStr; }
        var evt = (typeof globalThis.MessageEvent === 'function')
            ? new globalThis.MessageEvent('message', { data: data, source: w })
            : { type: 'message', data: data, source: w, target: w };
        w.dispatchEvent(evt);
    };

    globalThis._mangoDispatchWorkerError = function(id, errMsg) {
        var w = _activeWorkers[id];
        if (!w || w._terminated) return;
        var evt = (typeof globalThis.ErrorEvent === 'function')
            ? new globalThis.ErrorEvent('error', { message: errMsg })
            : { type: 'error', message: errMsg, target: w };
        w.dispatchEvent(evt);
    };

    function Worker(scriptURL, options) {
        EventTarget.call(this);
        this.scriptURL = String(scriptURL || '');
        this.options = options || {};
        this.onmessage = null;
        this.onerror = null;
        this.onmessageerror = null;
        this._listeners = {};
        this._terminated = false;

        var id = _nextWorkerId++;
        this._workerId = id;
        _activeWorkers[id] = this;

        var self = this;
        this.addEventListener = function(type, fn) {
            if (!self._listeners[type]) self._listeners[type] = [];
            self._listeners[type].push(fn);
        };
        this.removeEventListener = function(type, fn) {
            if (!self._listeners[type]) return;
            self._listeners[type] = self._listeners[type].filter(function(f) { return f !== fn; });
        };
        this.dispatchEvent = function(evt) {
            var type = evt.type;
            if (type === 'message' && typeof self.onmessage === 'function') {
                try { self.onmessage(evt); } catch(e) {}
            }
            if (type === 'error' && typeof self.onerror === 'function') {
                try { self.onerror(evt); } catch(e) {}
            }
            var list = self._listeners[type] || [];
            for (var i = 0; i < list.length; i++) {
                try { list[i].call(self, evt); } catch(e) {}
            }
            return !evt.defaultPrevented;
        };
        this.postMessage = function(message, transfer) {
            if (self._terminated) return;
            var json = JSON.stringify(message);
            if (typeof _mangoWorkerPostMessage === 'function') {
                _mangoWorkerPostMessage(self._workerId, json);
            }
        };
        this.terminate = function() {
            self._terminated = true;
            if (typeof _mangoWorkerTerminate === 'function') {
                _mangoWorkerTerminate(self._workerId);
            }
            delete _activeWorkers[self._workerId];
        };

        if (typeof _mangoWorkerCreate === 'function') {
            _mangoWorkerCreate(id, this.scriptURL, JSON.stringify(this.options));
        }
    }
    Worker.prototype = Object.create(EventTarget.prototype);
    globalThis.Worker = Worker;

