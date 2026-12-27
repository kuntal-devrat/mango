    // ── 25. Observable / Subscriber ───────────────────────────────────────────
    // https://wicg.github.io/observable/
    (function() {
        'use strict';

        var hasOwn = Object.prototype.hasOwnProperty;

        function isObject(v) {
            return v !== null && (typeof v === 'object' || typeof v === 'function');
        }

        function reportException(e) {
            if (typeof globalThis._reportException === 'function') {
                globalThis._reportException(e);
                return;
            }
            if (typeof globalThis.dispatchEvent === 'function' && typeof globalThis.ErrorEvent === 'function') {
                try {
                    var evt = new globalThis.ErrorEvent('error', {
                        message: (e && e.message !== undefined) ? String(e.message) : String(e),
                        error: e,
                        cancelable: true,
                    });
                    evt._skipOnError = true;
                    globalThis.dispatchEvent(evt);
                } catch (err) {}
            }
        }

        // Invoke a script callback in a context where a throwable completion
        // must be "reported" rather than propagated.
        function invokeReport(fn, args) {
            try {
                fn.apply(undefined, args);
            } catch (e) {
                reportException(e);
            }
        }

        // ── Internal observer ────────────────────────────────────────────────
        function InternalObserver(next, error, complete) {
            this.next = next || null;
            this.error = error || null;
            this.complete = complete || null;
        }

        function runNext(observer, value) {
            if (observer.next === null) return;
            try { observer.next(value); } catch (e) { reportException(e); }
        }

        function runError(observer, error) {
            if (observer.error === null) {
                reportException(error);
                return;
            }
            try { observer.error(error); } catch (e) { reportException(e); }
        }

        function runComplete(observer) {
            if (observer.complete === null) return;
            try { observer.complete(); } catch (e) { reportException(e); }
        }

        // ── Relevant global object / "fully active" document ─────────────────
        // A Window is not fully active once its container is no longer in a
        // document tree. Everything Observable does past that point is a no-op.
        function currentRelevantWindow() {
            var win = globalThis._currentActiveWindow;
            return (win !== null && typeof win === 'object') ? win : null;
        }

        function isFullyActive(win) {
            if (win === null) return true;
            if (win === win.top) return true;
            var frameElement = win.frameElement;
            if (frameElement === null || frameElement === undefined) return false;
            return frameElement.isConnected !== false;
        }

        // ── Subscriber ───────────────────────────────────────────────────────
        function Subscriber() {
            throw new TypeError("Illegal constructor");
        }

        function isSubscriber(v) {
            return v !== null && typeof v === 'object' && v._isSubscriber === true;
        }

        function assertSubscriber(v) {
            if (!isSubscriber(v)) {
                throw new TypeError("Illegal invocation");
            }
        }

        function createSubscriber() {
            var subscriber = Object.create(Subscriber.prototype);
            subscriber._isSubscriber = true;
            subscriber._observers = [];
            subscriber._teardowns = [];
            subscriber._controller = new AbortController();
            subscriber._active = true;
            subscriber._relevantWindow = currentRelevantWindow();
            return subscriber;
        }

        Object.defineProperty(Subscriber.prototype, 'active', {
            get: function() {
                assertSubscriber(this);
                return this._active;
            },
            enumerable: true,
            configurable: true,
        });

        Object.defineProperty(Subscriber.prototype, 'signal', {
            get: function() {
                assertSubscriber(this);
                return this._controller.signal;
            },
            enumerable: true,
            configurable: true,
        });

        Subscriber.prototype.next = function(value) {
            assertSubscriber(this);
            if (arguments.length === 0) {
                throw new TypeError("Failed to execute 'next' on 'Subscriber': 1 argument required, but only 0 present.");
            }
            if (!this._active) return;
            if (!isFullyActive(this._relevantWindow)) return;
            var observers = this._observers.slice();
            for (var i = 0; i < observers.length; i++) {
                runNext(observers[i], value);
            }
        };

        Subscriber.prototype.error = function(error) {
            assertSubscriber(this);
            if (arguments.length === 0) {
                throw new TypeError("Failed to execute 'error' on 'Subscriber': 1 argument required, but only 0 present.");
            }
            if (!this._active) {
                reportException(error);
                return;
            }
            if (!isFullyActive(this._relevantWindow)) return;
            closeSubscription(this, error);
            var observers = this._observers.slice();
            for (var i = 0; i < observers.length; i++) {
                runError(observers[i], error);
            }
        };

        Subscriber.prototype.complete = function() {
            assertSubscriber(this);
            if (arguments.length !== 0) {
                throw new TypeError("Failed to execute 'complete' on 'Subscriber': 0 arguments required, but " + arguments.length + " present.");
            }
            if (!this._active) return;
            if (!isFullyActive(this._relevantWindow)) return;
            closeSubscription(this);
            var observers = this._observers.slice();
            for (var i = 0; i < observers.length; i++) {
                runComplete(observers[i]);
            }
        };

        Subscriber.prototype.addTeardown = function(teardown) {
            assertSubscriber(this);
            if (arguments.length === 0 || typeof teardown !== 'function') {
                throw new TypeError("Failed to execute 'addTeardown' on 'Subscriber': The callback provided as parameter 1 is not a function.");
            }
            if (!isFullyActive(this._relevantWindow)) return;
            if (this._active) {
                this._teardowns.push(teardown);
            } else {
                invokeReport(teardown, []);
            }
        };

        // "Close a subscription": deactivate, signal abort (which runs the
        // abort algorithms registered on the Subscriber's own signal), then run
        // the teardown callbacks in reverse insertion order.
        function closeSubscription(subscriber, reason) {
            if (!subscriber._active) return;
            subscriber._active = false;
            subscriber._controller.abort(reason);
            var teardowns = subscriber._teardowns;
            subscriber._teardowns = [];
            for (var i = teardowns.length - 1; i >= 0; i--) {
                invokeReport(teardowns[i], []);
            }
        }

        // ── Observable ───────────────────────────────────────────────────────
        function Observable(callback) {
            if (!(this instanceof Observable)) {
                throw new TypeError("Illegal constructor");
            }
            if (arguments.length === 0 || typeof callback !== 'function') {
                throw new TypeError("Failed to construct 'Observable': The callback provided as parameter 1 is not a function.");
            }
            this._subscribeCallback = callback;
            this._weakSubscriber = null;
        }

        Observable.prototype.constructor = Observable;

        function isObservable(v) {
            return v instanceof Observable;
        }

        function toInternalObserver(observer) {
            if (observer instanceof InternalObserver) return observer;
            if (typeof observer === 'function') {
                return new InternalObserver(function(value) {
                    invokeReport(observer, [value]);
                });
            }
            if (observer === null || typeof observer !== 'object') {
                throw new TypeError("Failed to execute 'subscribe' on 'Observable': The provided value is not of type '(function or object)'.");
            }
            var next = observer.next;
            var error = observer.error;
            var complete = observer.complete;
            return new InternalObserver(
                typeof next === 'function' ? function(value) { invokeReport(next, [value]); } : null,
                typeof error === 'function' ? function(reason) { invokeReport(error, [reason]); } : null,
                typeof complete === 'function' ? function() { invokeReport(complete, []); } : null
            );
        }

        function removeObserver(subscriber, observer) {
            var ix = subscriber._observers.indexOf(observer);
            if (ix !== -1) subscriber._observers.splice(ix, 1);
        }

        function normalizeSubscribeOptions(options) {
            if (options === undefined || options === null) return null;
            if (typeof options !== 'object' && typeof options !== 'function') {
                throw new TypeError("Failed to execute 'subscribe' on 'Observable': The provided value is not of type 'SubscribeOptions'.");
            }
            var signal = options.signal;
            if (signal === undefined || signal === null) return null;
            if (typeof signal !== 'object' || typeof signal.addEventListener !== 'function') {
                throw new TypeError("Failed to execute 'subscribe' on 'Observable': Failed to read the 'signal' property from 'SubscribeOptions': Failed to convert value to 'AbortSignal'.");
            }
            return signal;
        }

        function subscribeTo(observable, observer, options) {
            if (!isFullyActive(currentRelevantWindow())) return;
            var signal = normalizeSubscribeOptions(options);
            var internal = toInternalObserver(observer);

            var weak = observable._weakSubscriber;
            if (weak !== null && weak._active) {
                weak._observers.push(internal);
                if (signal !== null) {
                    if (signal.aborted) {
                        removeObserver(weak, internal);
                        return;
                    }
                    signal._addAbortAlgorithm(function(reason) {
                        if (!weak._active) return;
                        removeObserver(weak, internal);
                        if (weak._observers.length === 0) closeSubscription(weak, reason);
                    });
                }
                return;
            }

            var subscriber = createSubscriber();
            subscriber._observers.push(internal);
            observable._weakSubscriber = subscriber;

            if (signal !== null) {
                if (signal.aborted) {
                    closeSubscription(subscriber, signal.reason);
                } else {
                    signal._addAbortAlgorithm(function(reason) {
                        if (!subscriber._active) return;
                        removeObserver(subscriber, internal);
                        if (subscriber._observers.length === 0) closeSubscription(subscriber, reason);
                    });
                }
            }

            try {
                observable._subscribeCallback(subscriber);
            } catch (e) {
                subscriber.error(e);
            }
        }

        // WebIDL: both parameters are optional, so the operation's `length` is 0.
        Observable.prototype.subscribe = function(observer, options) {
            if (!isObservable(this)) {
                throw new TypeError("Illegal invocation");
            }
            if (arguments.length === 0 || observer === undefined) observer = {};
            subscribeTo(this, observer, arguments.length < 2 ? null : options);
        };

        Observable.prototype.takeUntil = function(value) {
            var sourceObservable = this;
            var notifier = toObservable(value);
            return new Observable(function(subscriber) {
                var options = { signal: subscriber.signal };
                subscribeTo(notifier, new InternalObserver(
                    function() { subscriber.complete(); },
                    function() { subscriber.complete(); },
                    null
                ), options);
                if (!subscriber._active) return;
                subscribeTo(sourceObservable, passThrough(subscriber), options);
            });
        };

        // ── Converting values to Observables ─────────────────────────────────
        function getMethod(obj, key) {
            var value = obj[key];
            if (value === undefined || value === null) return null;
            if (typeof value !== 'function') {
                throw new TypeError("Failed to execute 'from' on 'Observable': The provided value's '" + String(key) + "' property is not a function.");
            }
            return value;
        }

        function getIterator(value, isAsync) {
            if (isAsync) {
                var asyncMethod = value[Symbol.asyncIterator];
                if (asyncMethod === undefined || asyncMethod === null) {
                    var syncMethod = value[Symbol.iterator];
                    if (syncMethod === undefined || syncMethod === null) {
                        throw new TypeError("The provided value is not async iterable.");
                    }
                    if (typeof syncMethod !== 'function') {
                        throw new TypeError("The provided value's 'Symbol.iterator' property is not a function.");
                    }
                    var syncIterator = syncMethod.call(value);
                    if (!isObject(syncIterator)) {
                        throw new TypeError("The 'Symbol.iterator' method returned a non-object value.");
                    }
                    return syncIterator;
                }
                if (typeof asyncMethod !== 'function') {
                    throw new TypeError("The provided value's 'Symbol.asyncIterator' property is not a function.");
                }
                var iterator = asyncMethod.call(value);
                if (!isObject(iterator)) {
                    throw new TypeError("The 'Symbol.asyncIterator' method returned a non-object value.");
                }
                return iterator;
            }

            var method = value[Symbol.iterator];
            if (method === undefined || method === null) {
                throw new TypeError("The provided value is not iterable.");
            }
            if (typeof method !== 'function') {
                throw new TypeError("The provided value's 'Symbol.iterator' property is not a function.");
            }
            var it = method.call(value);
            if (!isObject(it)) {
                throw new TypeError("The 'Symbol.iterator' method returned a non-object value.");
            }
            return it;
        }

        // IteratorClose(iterator, NormalCompletion(reason)). Exceptions are
        // deliberately allowed to propagate: a consumer-initiated abort whose
        // iterator misbehaves re-throws out of `AbortController#abort()`.
        function iteratorClose(iterator, reason) {
            var returnMethod = iterator.return;
            if (returnMethod === undefined || returnMethod === null) return;
            if (typeof returnMethod !== 'function') {
                throw new TypeError("Iterator's return property is not callable.");
            }
            var innerResult = returnMethod.call(iterator, reason);
            if (!isObject(innerResult)) {
                throw new TypeError("Iterator's return() must return an Object, but it returned " + String(innerResult) + ".");
            }
        }

        // AsyncIteratorClose: the call to `return()` is synchronous, but its
        // result is awaited, so failures surface as unhandled rejections.
        function asyncIteratorClose(iterator, reason) {
            var result;
            try {
                var returnMethod = iterator.return;
                if (returnMethod === undefined || returnMethod === null) return;
                if (typeof returnMethod !== 'function') {
                    throw new TypeError("Iterator's return property is not callable.");
                }
                result = returnMethod.call(iterator, reason);
            } catch (e) {
                Promise.reject(e);
                return;
            }
            Promise.resolve(result).then(function(innerResult) {
                if (!isObject(innerResult)) {
                    throw new TypeError("Iterator's return() must return an Object, but it returned " + String(innerResult) + ".");
                }
            });
        }

        function fromSyncIterable(value) {
            return new Observable(function(subscriber) {
                if (subscriber.signal.aborted) return;
                var iterator;
                try {
                    iterator = getIterator(value, false);
                } catch (e) {
                    subscriber.error(e);
                    return;
                }
                if (subscriber.signal.aborted) return;

                var finished = false;
                subscriber.signal._addAbortAlgorithm(function(reason) {
                    if (finished) return;
                    finished = true;
                    iteratorClose(iterator, reason);
                });

                for (;;) {
                    var result;
                    try {
                        result = iterator.next();
                    } catch (e) {
                        finished = true;
                        subscriber.error(e);
                        return;
                    }
                    if (!isObject(result)) {
                        finished = true;
                        subscriber.error(new TypeError("Iterator result " + String(result) + " is not an object."));
                        return;
                    }
                    var done;
                    try {
                        done = result.done;
                    } catch (e) {
                        finished = true;
                        subscriber.error(e);
                        return;
                    }
                    if (done) {
                        // Natural completion: the iterator is exhausted, so the
                        // close algorithm must not call `return()`.
                        finished = true;
                        subscriber.complete();
                        return;
                    }
                    var item;
                    try {
                        item = result.value;
                    } catch (e) {
                        finished = true;
                        subscriber.error(e);
                        return;
                    }
                    subscriber.next(item);
                    if (subscriber.signal.aborted) return;
                }
            });
        }

        function fromAsyncIterable(value) {
            return new Observable(function(subscriber) {
                if (subscriber.signal.aborted) return;
                var iterator;
                try {
                    iterator = getIterator(value, true);
                } catch (e) {
                    subscriber.error(e);
                    return;
                }
                if (subscriber.signal.aborted) return;

                var finished = false;
                subscriber.signal._addAbortAlgorithm(function(reason) {
                    if (finished) return;
                    finished = true;
                    asyncIteratorClose(iterator, reason);
                });

                function nextAlgorithm() {
                    if (subscriber.signal.aborted) return;
                    var nextPromise;
                    try {
                        var nextMethod = iterator.next;
                        if (typeof nextMethod !== 'function') {
                            throw new TypeError("Iterator's next property is not callable.");
                        }
                        nextPromise = Promise.resolve(nextMethod.call(iterator));
                    } catch (e) {
                        nextPromise = Promise.reject(e);
                    }
                    nextPromise.then(function(result) {
                        if (!isObject(result)) {
                            subscriber.error(new TypeError("Iterator result " + String(result) + " is not an object."));
                            return;
                        }
                        var done;
                        try {
                            done = result.done;
                        } catch (e) {
                            subscriber.error(e);
                            return;
                        }
                        if (done) {
                            finished = true;
                            subscriber.complete();
                            return;
                        }
                        var item;
                        try {
                            item = result.value;
                        } catch (e) {
                            subscriber.error(e);
                            return;
                        }
                        subscriber.next(item);
                        nextAlgorithm();
                    }, function(error) {
                        subscriber.error(error);
                    });
                }
                nextAlgorithm();
            });
        }

        function fromPromise(promise) {
            return new Observable(function(subscriber) {
                promise.then(function(value) {
                    subscriber.next(value);
                    subscriber.complete();
                }, function(error) {
                    subscriber.error(error);
                });
            });
        }

        function toObservable(value) {
            if (!isObject(value)) {
                throw new TypeError("Failed to execute 'from' on 'Observable': The provided value cannot be converted to a sequence.");
            }
            if (isObservable(value)) return value;

            var asyncMethod = getMethod(value, Symbol.asyncIterator);
            if (asyncMethod !== null) return fromAsyncIterable(value);

            var iterMethod = getMethod(value, Symbol.iterator);
            if (iterMethod !== null) return fromSyncIterable(value);

            if (value instanceof Promise) return fromPromise(value);

            throw new TypeError("Failed to execute 'from' on 'Observable': The provided value is not an Observable, an iterable, or a Promise.");
        }

        Observable.from = function(value) {
            if (arguments.length === 0) {
                throw new TypeError("Failed to execute 'from' on 'Observable': 1 argument required, but only 0 present.");
            }
            return toObservable(value);
        };

