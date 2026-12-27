    // ── Dedicated worker platform APIs ────────────────────────────────────────
    // The window shim (02_environment.js / 04_encoding_crypto_data.js /
    // 12_observers_events.js) is built around `document`, so workers get this
    // self-contained version of the platform primitives instead: DOMException,
    // Event/EventTarget, MessageEvent/ErrorEvent, AbortController/AbortSignal
    // and queueMicrotask. Everything here is realm-agnostic.
    (function() {
        'use strict';

        function isObject(value) {
            return value !== null && (typeof value === 'object' || typeof value === 'function');
        }

        // ── DOMException ─────────────────────────────────────────────────────
        var _domExceptionCodes = {
            IndexSizeError: 1, HierarchyRequestError: 3, WrongDocumentError: 4,
            InvalidCharacterError: 5, NoModificationAllowedError: 7, NotFoundError: 8,
            NotSupportedError: 9, InvalidStateError: 11, SyntaxError: 12,
            InvalidModificationError: 13, NamespaceError: 14, InvalidAccessError: 15,
            TypeMismatchError: 17, SecurityError: 18, NetworkError: 19,
            AbortError: 20, URLMismatchError: 21, QuotaExceededError: 22,
            TimeoutError: 23, InvalidNodeTypeError: 24, DataCloneError: 25,
        };

        function DOMException(message, name) {
            if (!(this instanceof DOMException)) return new DOMException(message, name);
            this.name = name === undefined ? 'Error' : String(name);
            this.message = message === undefined ? '' : String(message);
            this.code = _domExceptionCodes[this.name] || 0;
        }
        DOMException.prototype = Object.create(Error.prototype);
        DOMException.prototype.constructor = DOMException;
        DOMException.prototype.toString = function() {
            return this.name + ': ' + this.message;
        };
        globalThis.DOMException = DOMException;

        // ── Event ────────────────────────────────────────────────────────────
        var NONE = 0, CAPTURING_PHASE = 1, AT_TARGET = 2, BUBBLING_PHASE = 3;

        function isTrustedGetter() {
            return !!this._isTrusted;
        }

        function Event(type, init) {
            if (!(this instanceof Event)) {
                throw new TypeError("Failed to construct 'Event': Please use the 'new' operator.");
            }
            if (arguments.length === 0) {
                throw new TypeError("Failed to construct 'Event': 1 argument required, but only 0 present.");
            }
            this.type = String(type);
            if (init !== undefined && init !== null && !isObject(init)) {
                throw new TypeError("Failed to construct 'Event': parameter 2 ('eventInitDict') is not an object.");
            }
            var dict = init || {};
            this.bubbles = !!dict.bubbles;
            this._cancelable = !!dict.cancelable;
            this.composed = !!dict.composed;
            this.defaultPrevented = false;
            this.target = null;
            this.currentTarget = null;
            this.eventPhase = NONE;
            this.timeStamp = (typeof performance !== 'undefined' && performance.now) ? performance.now() : Date.now();
            this._isTrusted = false;
            this._initialized = true;
            this._dispatchFlag = false;
            this._stopped = false;
            this._stopImmediate = false;
            this._currentPassive = false;
            Object.defineProperty(this, 'isTrusted', {
                get: isTrustedGetter,
                enumerable: true,
                configurable: false,
            });
        }
        Object.defineProperty(Event.prototype, 'isTrusted', {
            get: isTrustedGetter,
            enumerable: true,
            configurable: false,
        });
        Object.defineProperty(Event.prototype, 'cancelable', {
            get: function() { return !!this._cancelable; },
            set: function(v) { this._cancelable = !!v; },
            configurable: true,
            enumerable: true,
        });
        Object.defineProperty(Event.prototype, 'returnValue', {
            get: function() { return !this.defaultPrevented; },
            set: function(v) { if (!v) this.preventDefault(); },
            configurable: true,
            enumerable: true,
        });
        Object.defineProperty(Event.prototype, 'cancelBubble', {
            get: function() { return !!this._stopped; },
            set: function(v) { if (v) this._stopped = true; },
            configurable: true,
            enumerable: true,
        });
        Object.defineProperty(Event.prototype, 'srcElement', {
            get: function() { return this.target; },
            configurable: true,
            enumerable: true,
        });
        Event.NONE = NONE;
        Event.CAPTURING_PHASE = CAPTURING_PHASE;
        Event.AT_TARGET = AT_TARGET;
        Event.BUBBLING_PHASE = BUBBLING_PHASE;
        Event.prototype.NONE = NONE;
        Event.prototype.CAPTURING_PHASE = CAPTURING_PHASE;
        Event.prototype.AT_TARGET = AT_TARGET;
        Event.prototype.BUBBLING_PHASE = BUBBLING_PHASE;
        Event.prototype.preventDefault = function() {
            if (this._currentPassive) return;
            if (this.cancelable) this.defaultPrevented = true;
        };
        Event.prototype.stopPropagation = function() { this._stopped = true; };
        Event.prototype.stopImmediatePropagation = function() {
            this._stopped = true;
            this._stopImmediate = true;
        };
        Event.prototype.composedPath = function() {
            return this.currentTarget ? [this.currentTarget] : [];
        };
        Event.prototype.initEvent = function(type, bubbles, cancelable) {
            if (this._dispatchFlag) return;
            this.type = String(type);
            this.bubbles = !!bubbles;
            this._cancelable = !!cancelable;
        };
        globalThis.Event = Event;

        function CustomEvent(type, init) {
            Event.call(this, type, init);
            this.detail = (init && init.detail !== undefined) ? init.detail : null;
        }
        CustomEvent.prototype = Object.create(Event.prototype);
        CustomEvent.prototype.constructor = CustomEvent;
        globalThis.CustomEvent = CustomEvent;

        function MessageEvent(type, init) {
            Event.call(this, type, init);
            init = init || {};
            this.data = init.data !== undefined ? init.data : null;
            this.origin = init.origin || '';
            this.lastEventId = init.lastEventId || '';
            this.source = init.source || null;
            this.ports = init.ports || [];
        }
        MessageEvent.prototype = Object.create(Event.prototype);
        MessageEvent.prototype.constructor = MessageEvent;
        globalThis.MessageEvent = MessageEvent;

        function ErrorEvent(type, init) {
            Event.call(this, type, init);
            init = init || {};
            this.message = init.message || '';
            this.filename = init.filename || '';
            this.lineno = init.lineno || 0;
            this.colno = init.colno || 0;
            this.error = init.error !== undefined ? init.error : null;
        }
        ErrorEvent.prototype = Object.create(Event.prototype);
        ErrorEvent.prototype.constructor = ErrorEvent;
        globalThis.ErrorEvent = ErrorEvent;

        function PromiseRejectionEvent(type, init) {
            if (!init || !('promise' in init)) {
                throw new TypeError("Failed to construct 'PromiseRejectionEvent': Required member 'promise' is undefined.");
            }
            Event.call(this, type, init);
            this.promise = init.promise;
            this.reason = init.reason;
        }
        PromiseRejectionEvent.prototype = Object.create(Event.prototype);
        PromiseRejectionEvent.prototype.constructor = PromiseRejectionEvent;
        globalThis.PromiseRejectionEvent = PromiseRejectionEvent;

        // ── EventTarget ──────────────────────────────────────────────────────
        function EventTarget() {
            this._listeners = Object.create(null);
        }

        function normalizeRemoveOptions(options) {
            var capture = false;
            if (isObject(options)) {
                capture = !!options.capture;
            } else if (options !== undefined && options !== null) {
                capture = Boolean(options);
            }
            return { capture: capture };
        }

        function normalizeListenerOptions(options) {
            var capture = false, once = false, passive = false, signal = null;
            if (isObject(options)) {
                capture = !!options.capture;
                once = !!options.once;
                passive = !!options.passive;
                if ('signal' in options && options.signal !== undefined) {
                    if (!isObject(options.signal) || typeof options.signal.addEventListener !== 'function') {
                        throw new TypeError("Failed to execute 'addEventListener': Failed to read the 'signal' property from 'AddEventListenerOptions': Failed to convert value to 'AbortSignal'.");
                    }
                    signal = options.signal;
                }
            } else if (options !== undefined && options !== null) {
                capture = Boolean(options);
            }
            return { capture: capture, once: once, passive: passive, signal: signal };
        }

        function removeListener(target, type, listener, capture) {
            var list = target._listeners[type];
            if (!list) return;
            for (var i = 0; i < list.length; i++) {
                if (list[i].fn === listener && list[i].capture === capture) {
                    list[i].removed = true;
                    list.splice(i, 1);
                    return;
                }
            }
        }

        EventTarget.prototype.addEventListener = function(type, listener, options) {
            var opts = normalizeListenerOptions(options);
            if (listener === null || listener === undefined) return;
            if (typeof listener !== 'function' && !isObject(listener)) {
                throw new TypeError("Failed to execute 'addEventListener': parameter 2 is not of type 'EventListener'.");
            }
            var name = String(type);
            var self = this;
            if (!self._listeners) self._listeners = Object.create(null);
            var list = self._listeners[name];
            if (!list) list = self._listeners[name] = [];
            if (opts.signal && opts.signal.aborted) return;
            for (var i = 0; i < list.length; i++) {
                if (list[i].fn === listener && list[i].capture === opts.capture) return;
            }
            var entry = { fn: listener, capture: opts.capture, once: opts.once, passive: opts.passive, removed: false };
            list.push(entry);
            if (opts.signal) {
                if (typeof opts.signal._addAbortAlgorithm === 'function') {
                    opts.signal._addAbortAlgorithm(function() {
                        removeListener(self, name, listener, opts.capture);
                    });
                } else {
                    opts.signal.addEventListener('abort', function() {
                        removeListener(self, name, listener, opts.capture);
                    }, { once: true });
                }
            }
        };

        EventTarget.prototype.removeEventListener = function(type, listener, options) {
            var opts = normalizeRemoveOptions(options);
            removeListener(this, String(type), listener, opts.capture);
        };

        EventTarget.prototype.dispatchEvent = function(event) {
            if (!isObject(event)) {
                throw new TypeError("Failed to execute 'dispatchEvent' on 'EventTarget': parameter 1 is not of type 'Event'.");
            }
            if (event._dispatchFlag) {
                throw new DOMException("The event is already being dispatched.", "InvalidStateError");
            }
            var target = this;
            // A platform-dispatched event carries its trust flag in `_trusted`;
            // script dispatch always yields isTrusted === false.
            event._isTrusted = event._trusted === true;
            event._dispatchFlag = true;
            event.target = target;
            try {
                var handler = target['on' + event.type];
                if (typeof handler === 'function') {
                    event.currentTarget = target;
                    event.eventPhase = AT_TARGET;
                    try { handler.call(target, event); } catch (e) { reportUncaught(e); }
                }
                var list = (target._listeners && target._listeners[event.type]) ? target._listeners[event.type].slice() : [];
                for (var i = 0; i < list.length; i++) {
                    if (event._stopImmediate) break;
                    var entry = list[i];
                    if (entry.removed) continue;
                    if (entry.once) removeListener(target, event.type, entry.fn, entry.capture);
                    event.currentTarget = target;
                    event.eventPhase = AT_TARGET;
                    event._currentPassive = !!entry.passive;
                    try {
                        if (typeof entry.fn === 'function') entry.fn.call(target, event);
                        else if (entry.fn && typeof entry.fn.handleEvent === 'function') entry.fn.handleEvent(event);
                    } catch (e) {
                        reportUncaught(e);
                    } finally {
                        event._currentPassive = false;
                    }
                }
            } finally {
                event._currentPassive = false;
                event._dispatchFlag = false;
                event._stopped = false;
                event._stopImmediate = false;
                event.eventPhase = NONE;
                event.currentTarget = null;
            }
            return !event.defaultPrevented;
        };
        globalThis.EventTarget = EventTarget;

        // ── Reporting ────────────────────────────────────────────────────────
        function reportUncaught(error) {
            if (typeof console !== 'undefined' && console.error) console.error(error);
            var message = (error && error.message !== undefined) ? String(error.message) : String(error);
            var lineno = 0, colno = 0, filename = '';
            try {
                var source = isObject(error) ? error : new Error();
                var stack = String((source && source.stack) || '');
                var lines = stack.split('\n');
                for (var i = 0; i < lines.length; i++) {
                    var line = lines[i];
                    if (line.indexOf('at ') === -1) continue;
                    if (line.indexOf('<worker_platform>') !== -1 || line.indexOf('<web_apis>') !== -1 || line.indexOf('<dom_shim>') !== -1) continue;
                    var match = /(?:.*\(|^\s*at\s+)(.+?):(\d+):(\d+)\)?$/.exec(line.trim());
                    if (match) {
                        filename = match[1];
                        lineno = parseInt(match[2], 10);
                        colno = parseInt(match[3], 10);
                        break;
                    }
                }
            } catch (e) {}
            try {
                var event = new ErrorEvent('error', {
                    message: message,
                    filename: filename,
                    lineno: lineno,
                    colno: colno,
                    error: error,
                    cancelable: true,
                });
                event._trusted = true;
                globalThis.dispatchEvent(event);
            } catch (e) {}
        }
        globalThis._reportException = reportUncaught;

        // ── AbortController / AbortSignal ────────────────────────────────────
        function fireAbortEvent(signal) {
            var event = new Event('abort');
            event._trusted = true;
            signal.dispatchEvent(event);
        }

        function runAbortAlgorithms(signal) {
            var algorithms = signal._abortAlgorithms;
            if (!algorithms || !algorithms.length) return;
            signal._abortAlgorithms = [];
            for (var i = 0; i < algorithms.length; i++) {
                algorithms[i](signal.reason);
            }
        }

        function markDependentsAborted(signal, out) {
            var dependents = signal._dependentSignals;
            if (!dependents) return;
            for (var i = 0; i < dependents.length; i++) {
                var dependent = dependents[i];
                if (dependent.aborted) continue;
                dependent.aborted = true;
                dependent.reason = signal.reason;
                out.push(dependent);
                markDependentsAborted(dependent, out);
            }
        }

        function signalAbort(signal, reason) {
            if (signal.aborted) return;
            signal.aborted = true;
            signal.reason = reason !== undefined ? reason : new DOMException('This operation was aborted', 'AbortError');

            runAbortAlgorithms(signal);

            var dependents = [];
            markDependentsAborted(signal, dependents);

            fireAbortEvent(signal);

            for (var i = 0; i < dependents.length; i++) {
                runAbortAlgorithms(dependents[i]);
                fireAbortEvent(dependents[i]);
            }
        }

        function AbortSignal() {
            EventTarget.call(this);
            this.aborted = false;
            this.reason = undefined;
            this.onabort = null;
            this._abortAlgorithms = [];
            this._dependentSignals = [];
        }
        AbortSignal.prototype = Object.create(EventTarget.prototype);
        AbortSignal.prototype.constructor = AbortSignal;
        AbortSignal.prototype.throwIfAborted = function() {
            if (this.aborted) throw this.reason;
        };
        Object.defineProperty(AbortSignal.prototype, '_addAbortAlgorithm', {
            value: function(fn) {
                if (this.aborted) {
                    fn(this.reason);
                    return;
                }
                this._abortAlgorithms.push(fn);
            },
            writable: true,
            configurable: true,
        });
        Object.defineProperty(AbortSignal.prototype, '_removeAbortAlgorithm', {
            value: function(fn) {
                var index = this._abortAlgorithms.indexOf(fn);
                if (index !== -1) this._abortAlgorithms.splice(index, 1);
            },
            writable: true,
            configurable: true,
        });
        AbortSignal.abort = function(reason) {
            var signal = new AbortSignal();
            signal.aborted = true;
            signal.reason = reason !== undefined ? reason : new DOMException('This operation was aborted', 'AbortError');
            return signal;
        };
        AbortSignal.timeout = function(ms) {
            var controller = new AbortController();
            setTimeout(function() {
                controller.abort(new DOMException('The operation timed out.', 'TimeoutError'));
            }, Number(ms) || 0);
            return controller.signal;
        };
        AbortSignal.any = function(signals) {
            if (!signals || typeof signals[Symbol.iterator] !== 'function') {
                throw new TypeError("Failed to execute 'any' on 'AbortSignal': parameter 1 is not iterable.");
            }
            var result = new AbortSignal();
            var sources = [];
            for (var signal of signals) {
                if (!isObject(signal) || typeof signal.addEventListener !== 'function') {
                    throw new TypeError("Failed to execute 'any' on 'AbortSignal': The provided value is not of type 'AbortSignal'.");
                }
                var list = signal._sourceSignals || [signal];
                for (var i = 0; i < list.length; i++) {
                    if (sources.indexOf(list[i]) === -1) sources.push(list[i]);
                }
            }
            result._sourceSignals = sources;
            for (var s = 0; s < sources.length; s++) {
                if (sources[s].aborted) {
                    result.aborted = true;
                    result.reason = sources[s].reason;
                    return result;
                }
            }
            result._isDependent = true;
            for (var d = 0; d < sources.length; d++) {
                if (!sources[d]._dependentSignals) sources[d]._dependentSignals = [];
                sources[d]._dependentSignals.push(result);
            }
            return result;
        };
        globalThis.AbortSignal = AbortSignal;

        function AbortController() {
            this.signal = new AbortSignal();
        }
        AbortController.prototype.abort = function(reason) {
            signalAbort(this.signal, reason);
        };
        globalThis.AbortController = AbortController;

        // ── queueMicrotask ───────────────────────────────────────────────────
        globalThis.queueMicrotask = function(callback) {
            if (typeof callback !== 'function') {
                throw new TypeError("Failed to execute 'queueMicrotask': The callback provided as parameter 1 is not a function.");
            }
            Promise.resolve().then(function() {
                try {
                    callback();
                } catch (e) {
                    reportUncaught(e);
                }
            });
        };

        // Per HTML, WorkerGlobalScope inherits from EventTarget. Threading it
        // into the prototype chain gives the global object the listener API
        // (including Observable's EventTarget.prototype.when).
        if (globalThis.WorkerGlobalScope && globalThis.WorkerGlobalScope.prototype) {
            try {
                Object.setPrototypeOf(globalThis.WorkerGlobalScope.prototype, EventTarget.prototype);
            } catch (e) {}
        }

        // ── Install the listener API on the worker global object ─────────────
        globalThis.addEventListener = function(type, listener, options) {
            EventTarget.prototype.addEventListener.call(globalThis, type, listener, options);
        };
        globalThis.removeEventListener = function(type, listener, options) {
            EventTarget.prototype.removeEventListener.call(globalThis, type, listener, options);
        };
        globalThis.dispatchEvent = function(event) {
            return EventTarget.prototype.dispatchEvent.call(globalThis, event);
        };

        // ── Base64 (atob / btoa) ─────────────────────────────────────────────
        var _b64Chars = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';
        if (typeof globalThis.btoa !== 'function') {
            globalThis.btoa = function(input) {
                var str = String(input);
                var out = '';
                for (var i = 0; i < str.length; i += 3) {
                    var c1 = str.charCodeAt(i);
                    var has2 = i + 1 < str.length;
                    var has3 = i + 2 < str.length;
                    var c2 = has2 ? str.charCodeAt(i + 1) : 0;
                    var c3 = has3 ? str.charCodeAt(i + 2) : 0;
                    if (c1 > 255 || (has2 && c2 > 255) || (has3 && c3 > 255)) {
                        throw new DOMException("The string to be encoded contains characters outside of the Latin1 range.", "InvalidCharacterError");
                    }
                    var n = (c1 << 16) | (c2 << 8) | c3;
                    out += _b64Chars[(n >> 18) & 63];
                    out += _b64Chars[(n >> 12) & 63];
                    out += has2 ? _b64Chars[(n >> 6) & 63] : '=';
                    out += has3 ? _b64Chars[n & 63] : '=';
                }
                return out;
            };
        }
        if (typeof globalThis.atob !== 'function') {
            globalThis.atob = function(input) {
                var str = String(input).replace(/[\t\n\f\r ]+/g, '');
                if (str.length % 4 === 1 || /[^A-Za-z0-9+/=]/.test(str)) {
                    throw new DOMException("The string to be decoded is not correctly encoded.", "InvalidCharacterError");
                }
                var out = '';
                for (var i = 0; i < str.length; i += 4) {
                    var a = _b64Chars.indexOf(str[i]);
                    var b = _b64Chars.indexOf(str[i + 1]);
                    var c = str[i + 2] === '=' ? -1 : _b64Chars.indexOf(str[i + 2]);
                    var d = str[i + 3] === '=' ? -1 : _b64Chars.indexOf(str[i + 3]);
                    if (a < 0 || b < 0 || (str[i + 2] !== '=' && c < 0) || (str[i + 3] !== '=' && d < 0)) {
                        throw new DOMException("The string to be decoded is not correctly encoded.", "InvalidCharacterError");
                    }
                    var n = (a << 18) | (b << 12) | ((c < 0 ? 0 : c) << 6) | (d < 0 ? 0 : d);
                    out += String.fromCharCode((n >> 16) & 255);
                    if (c >= 0) out += String.fromCharCode((n >> 8) & 255);
                    if (d >= 0) out += String.fromCharCode(n & 255);
                }
                return out;
            };
        }

        // ── TextEncoder / TextDecoder (UTF-8) ────────────────────────────────
        if (typeof globalThis.TextEncoder !== 'function') {
            function TextEncoder() { this.encoding = 'utf-8'; }
            TextEncoder.prototype.encode = function(input) {
                var str = input === undefined ? '' : String(input);
                var bytes = [];
                for (var i = 0; i < str.length; i++) {
                    var cp = str.charCodeAt(i);
                    if (cp >= 0xD800 && cp <= 0xDBFF && i + 1 < str.length) {
                        var low = str.charCodeAt(i + 1);
                        if (low >= 0xDC00 && low <= 0xDFFF) {
                            cp = 0x10000 + ((cp - 0xD800) << 10) + (low - 0xDC00);
                            i++;
                        }
                    }
                    if (cp < 0x80) {
                        bytes.push(cp);
                    } else if (cp < 0x800) {
                        bytes.push(0xC0 | (cp >> 6), 0x80 | (cp & 0x3F));
                    } else if (cp < 0x10000) {
                        bytes.push(0xE0 | (cp >> 12), 0x80 | ((cp >> 6) & 0x3F), 0x80 | (cp & 0x3F));
                    } else {
                        bytes.push(
                            0xF0 | (cp >> 18),
                            0x80 | ((cp >> 12) & 0x3F),
                            0x80 | ((cp >> 6) & 0x3F),
                            0x80 | (cp & 0x3F)
                        );
                    }
                }
                return new Uint8Array(bytes);
            };
            TextEncoder.prototype.encodeInto = function(source, dest) {
                var encoded = this.encode(source);
                var len = Math.min(encoded.length, dest.length);
                dest.set(encoded.subarray(0, len));
                return { read: len, written: len };
            };
            globalThis.TextEncoder = TextEncoder;
        }
        if (typeof globalThis.TextDecoder !== 'function') {
            function TextDecoder(label) {
                this.encoding = label ? String(label).toLowerCase() : 'utf-8';
                this.fatal = false;
                this.ignoreBOM = false;
            }
            TextDecoder.prototype.decode = function(input) {
                if (input === undefined || input === null) return '';
                var bytes = input instanceof Uint8Array
                    ? input
                    : (input instanceof ArrayBuffer ? new Uint8Array(input) : new Uint8Array(input.buffer, input.byteOffset || 0, input.byteLength || 0));
                var out = '';
                for (var i = 0; i < bytes.length; ) {
                    var b0 = bytes[i++];
                    if (b0 < 0x80) {
                        out += String.fromCharCode(b0);
                    } else if ((b0 & 0xE0) === 0xC0 && i < bytes.length) {
                        var b1 = bytes[i++];
                        out += String.fromCharCode(((b0 & 0x1F) << 6) | (b1 & 0x3F));
                    } else if ((b0 & 0xF0) === 0xE0 && i + 1 < bytes.length) {
                        var b1e = bytes[i++], b2e = bytes[i++];
                        out += String.fromCharCode(((b0 & 0x0F) << 12) | ((b1e & 0x3F) << 6) | (b2e & 0x3F));
                    } else if ((b0 & 0xF8) === 0xF0 && i + 2 < bytes.length) {
                        var b1f = bytes[i++], b2f = bytes[i++], b3f = bytes[i++];
                        var cp = ((b0 & 0x07) << 18) | ((b1f & 0x3F) << 12) | ((b2f & 0x3F) << 6) | (b3f & 0x3F);
                        if (cp > 0xFFFF) {
                            cp -= 0x10000;
                            out += String.fromCharCode(0xD800 + (cp >> 10), 0xDC00 + (cp & 0x3FF));
                        } else {
                            out += String.fromCharCode(cp);
                        }
                    } else {
                        out += '\uFFFD';
                    }
                }
                return out;
            };
            globalThis.TextDecoder = TextDecoder;
        }

        // ── URL / URLSearchParams ────────────────────────────────────────────
        if (typeof globalThis.URLSearchParams !== 'function') {
            function URLSearchParams(init) {
                this._entries = [];
                if (typeof init === 'string') {
                    var s = init.charAt(0) === '?' ? init.slice(1) : init;
                    if (s) {
                        var parts = s.split('&');
                        for (var i = 0; i < parts.length; i++) {
                            if (!parts[i]) continue;
                            var eq = parts[i].indexOf('=');
                            var k = eq >= 0 ? parts[i].slice(0, eq) : parts[i];
                            var v = eq >= 0 ? parts[i].slice(eq + 1) : '';
                            this._entries.push([decodeURIComponent(k.replace(/\+/g, ' ')), decodeURIComponent(v.replace(/\+/g, ' '))]);
                        }
                    }
                } else if (Array.isArray(init)) {
                    for (var j = 0; j < init.length; j++) {
                        this._entries.push([String(init[j][0]), String(init[j][1])]);
                    }
                } else if (init && typeof init === 'object') {
                    var keys = Object.keys(init);
                    for (var m = 0; m < keys.length; m++) {
                        this._entries.push([keys[m], String(init[keys[m]])]);
                    }
                }
            }
            URLSearchParams.prototype.append = function(k, v) { this._entries.push([String(k), String(v)]); };
            URLSearchParams.prototype.get = function(k) {
                k = String(k);
                for (var i = 0; i < this._entries.length; i++) if (this._entries[i][0] === k) return this._entries[i][1];
                return null;
            };
            URLSearchParams.prototype.getAll = function(k) {
                k = String(k);
                var out = [];
                for (var i = 0; i < this._entries.length; i++) if (this._entries[i][0] === k) out.push(this._entries[i][1]);
                return out;
            };
            URLSearchParams.prototype.has = function(k) { return this.get(k) !== null; };
            URLSearchParams.prototype.set = function(k, v) {
                k = String(k); v = String(v);
                var replaced = false;
                var next = [];
                for (var i = 0; i < this._entries.length; i++) {
                    if (this._entries[i][0] === k) {
                        if (!replaced) { next.push([k, v]); replaced = true; }
                    } else {
                        next.push(this._entries[i]);
                    }
                }
                if (!replaced) next.push([k, v]);
                this._entries = next;
            };
            URLSearchParams.prototype.delete = function(k) {
                k = String(k);
                this._entries = this._entries.filter(function(e) { return e[0] !== k; });
            };
            URLSearchParams.prototype.toString = function() {
                return this._entries.map(function(e) {
                    return encodeURIComponent(e[0]) + '=' + encodeURIComponent(e[1]);
                }).join('&');
            };
            globalThis.URLSearchParams = URLSearchParams;
        }
        if (typeof globalThis.URL !== 'function') {
            function _parseUrl(raw, base) {
                var s = String(raw);
                var m = /^([a-zA-Z][a-zA-Z0-9+.-]*:)(?:\/\/([^/?#]*))?([^?#]*)(\?[^#]*)?(#.*)?$/.exec(s);
                if (!m && base !== undefined) {
                    var b = _parseUrl(String(base));
                    if (!b) throw new TypeError("Invalid base URL: " + base);
                    if (s.indexOf('//') === 0) return _parseUrl(b.protocol + s);
                    if (s.charAt(0) === '/') {
                        return _parseUrl(b.protocol + '//' + b.host + s);
                    }
                    var dir = b.pathname.slice(0, b.pathname.lastIndexOf('/') + 1) || '/';
                    return _parseUrl(b.protocol + '//' + b.host + dir + s);
                }
                if (!m) throw new TypeError("Invalid URL: " + s);
                var host = m[2] || '';
                var portMatch = /:(\d+)$/.exec(host);
                var pathname = m[3] || (host ? '/' : '');
                var search = m[4] || '';
                var hash = m[5] || '';
                var protocol = m[1].toLowerCase();
                var origin = (protocol === 'http:' || protocol === 'https:' || protocol === 'ws:' || protocol === 'wss:')
                    ? (protocol + '//' + host) : 'null';
                return {
                    href: protocol + (m[2] !== undefined ? '//' + host : '') + pathname + search + hash,
                    origin: origin,
                    protocol: protocol,
                    host: host,
                    hostname: portMatch ? host.slice(0, portMatch.index) : host,
                    port: portMatch ? portMatch[1] : '',
                    pathname: pathname,
                    search: search,
                    hash: hash
                };
            }
            function URL(url, base) {
                var p = _parseUrl(url, base);
                this.href = p.href;
                this.origin = p.origin;
                this.protocol = p.protocol;
                this.host = p.host;
                this.hostname = p.hostname;
                this.port = p.port;
                this.pathname = p.pathname;
                this.search = p.search;
                this.hash = p.hash;
                this.searchParams = new URLSearchParams(p.search);
            }
            URL.prototype.toString = function() { return this.href; };
            URL.prototype.toJSON = function() { return this.href; };
            globalThis.URL = URL;
        }

        // ── MessageChannel / MessagePort ─────────────────────────────────────
        if (typeof globalThis.MessagePort !== 'function') {
            function MessagePort() {
                EventTarget.call(this);
                this._other = null;
                this._closed = false;
                this._started = false;
                this._queue = [];
                this._onmessage = null;
            }
            MessagePort.prototype = Object.create(EventTarget.prototype);
            MessagePort.prototype.constructor = MessagePort;
            Object.defineProperty(MessagePort.prototype, 'onmessage', {
                get: function() { return this._onmessage; },
                set: function(fn) {
                    this._onmessage = typeof fn === 'function' ? fn : null;
                    if (this._onmessage) this.start();
                },
                configurable: true,
                enumerable: true
            });
            MessagePort.prototype.start = function() {
                if (this._started || this._closed) return;
                this._started = true;
                var self = this;
                while (this._queue.length > 0) {
                    var ev = this._queue.shift();
                    queueMicrotask(function(e) { return function() { if (!self._closed) self.dispatchEvent(e); }; }(ev));
                }
            };
            MessagePort.prototype.close = function() { this._closed = true; this._queue = []; };
            MessagePort.prototype.postMessage = function(data) {
                if (this._closed || !this._other || this._other._closed) return;
                var target = this._other;
                var cloned = typeof globalThis.structuredClone === 'function' ? globalThis.structuredClone(data) : data;
                var ev = new MessageEvent('message', { data: cloned });
                ev._trusted = true;
                if (target._started) {
                    queueMicrotask(function() { if (!target._closed) target.dispatchEvent(ev); });
                } else {
                    target._queue.push(ev);
                }
            };
            globalThis.MessagePort = MessagePort;
            globalThis.MessageChannel = function MessageChannel() {
                var p1 = new MessagePort();
                var p2 = new MessagePort();
                p1._other = p2;
                p2._other = p1;
                this.port1 = p1;
                this.port2 = p2;
            };
        }

        // ── structuredClone ──────────────────────────────────────────────────
        if (typeof globalThis.structuredClone !== 'function') {
            function _cloneValue(val, seen) {
                if (val === null || typeof val !== 'object') {
                    if (typeof val === 'function' || typeof val === 'symbol') {
                        throw new DOMException("Failed to execute 'structuredClone': Value could not be cloned.", "DataCloneError");
                    }
                    return val;
                }
                if (seen.has(val)) return seen.get(val);
                if (val instanceof Date) return new Date(val.getTime());
                if (val instanceof RegExp) return new RegExp(val.source, val.flags);
                if (val instanceof ArrayBuffer) return val.slice(0);
                if (ArrayBuffer.isView(val)) {
                    var bufCopy = val.buffer.slice(val.byteOffset, val.byteOffset + val.byteLength);
                    if (val instanceof DataView) return new DataView(bufCopy);
                    return new val.constructor(bufCopy);
                }
                if (val instanceof Map) {
                    var m = new Map();
                    seen.set(val, m);
                    val.forEach(function(v, k) { m.set(_cloneValue(k, seen), _cloneValue(v, seen)); });
                    return m;
                }
                if (val instanceof Set) {
                    var s = new Set();
                    seen.set(val, s);
                    val.forEach(function(v) { s.add(_cloneValue(v, seen)); });
                    return s;
                }
                if (Array.isArray(val)) {
                    var arr = new Array(val.length);
                    seen.set(val, arr);
                    for (var i = 0; i < val.length; i++) arr[i] = _cloneValue(val[i], seen);
                    return arr;
                }
                var out = {};
                seen.set(val, out);
                var keys = Object.keys(val);
                for (var j = 0; j < keys.length; j++) {
                    out[keys[j]] = _cloneValue(val[keys[j]], seen);
                }
                return out;
            }
            globalThis.structuredClone = function(value) {
                return _cloneValue(value, new WeakMap());
            };
        }
    })();
