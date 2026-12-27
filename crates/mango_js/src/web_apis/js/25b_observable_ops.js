        // ── Operator plumbing ────────────────────────────────────────────────
        function requireCallable(fn, name) {
            if (typeof fn !== 'function') {
                throw new TypeError("Failed to execute '" + name + "' on 'Observable': The callback provided as parameter 1 is not a function.");
            }
            return fn;
        }

        // WebIDL `unsigned long long` conversion.
        function toUnsignedLongLong(value) {
            var number = Number(value);
            if (number !== number || number === Infinity || number === -Infinity) return 0;
            number = Math.floor(Math.abs(number)) * (number < 0 ? -1 : 1);
            number = number % 18446744073709551616;
            if (number < 0) number += 18446744073709551616;
            return number + 0;
        }

        function passThrough(subscriber) {
            return new InternalObserver(
                function(value) { subscriber.next(value); },
                function(error) { subscriber.error(error); },
                function() { subscriber.complete(); }
            );
        }

        Observable.prototype.map = function(mapper) {
            requireCallable(mapper, 'map');
            var source = this;
            return new Observable(function(subscriber) {
                var idx = 0;
                subscribeTo(source, new InternalObserver(
                    function(value) {
                        var mapped;
                        try {
                            mapped = mapper(value, idx);
                        } catch (e) {
                            subscriber.error(e);
                            return;
                        }
                        idx += 1;
                        subscriber.next(mapped);
                    },
                    function(error) { subscriber.error(error); },
                    function() { subscriber.complete(); }
                ), { signal: subscriber.signal });
            });
        };

        Observable.prototype.filter = function(predicate) {
            requireCallable(predicate, 'filter');
            var source = this;
            return new Observable(function(subscriber) {
                var idx = 0;
                subscribeTo(source, new InternalObserver(
                    function(value) {
                        var matches;
                        try {
                            matches = predicate(value, idx);
                        } catch (e) {
                            subscriber.error(e);
                            return;
                        }
                        idx += 1;
                        if (matches) subscriber.next(value);
                    },
                    function(error) { subscriber.error(error); },
                    function() { subscriber.complete(); }
                ), { signal: subscriber.signal });
            });
        };

        Observable.prototype.take = function(amount) {
            var count = toUnsignedLongLong(amount);
            var source = this;
            return new Observable(function(subscriber) {
                var remaining = count;
                if (remaining === 0) {
                    subscriber.complete();
                    return;
                }
                subscribeTo(source, new InternalObserver(
                    function(value) {
                        subscriber.next(value);
                        remaining -= 1;
                        if (remaining === 0) subscriber.complete();
                    },
                    function(error) { subscriber.error(error); },
                    function() { subscriber.complete(); }
                ), { signal: subscriber.signal });
            });
        };

        Observable.prototype.drop = function(amount) {
            var count = toUnsignedLongLong(amount);
            var source = this;
            return new Observable(function(subscriber) {
                var remaining = count;
                subscribeTo(source, new InternalObserver(
                    function(value) {
                        if (remaining > 0) {
                            remaining -= 1;
                            return;
                        }
                        subscriber.next(value);
                    },
                    function(error) { subscriber.error(error); },
                    function() { subscriber.complete(); }
                ), { signal: subscriber.signal });
            });
        };

        Observable.prototype.flatMap = function(mapper) {
            requireCallable(mapper, 'flatMap');
            var source = this;
            return new Observable(function(subscriber) {
                var idx = 0;
                var outerCompleted = false;
                var queue = [];
                var activeInner = false;

                function processNextValue(value) {
                    var mapped;
                    try {
                        mapped = mapper(value, idx);
                    } catch (e) {
                        subscriber.error(e);
                        return;
                    }
                    idx += 1;
                    var innerObservable;
                    try {
                        innerObservable = toObservable(mapped);
                    } catch (e) {
                        subscriber.error(e);
                        return;
                    }
                    subscribeTo(innerObservable, new InternalObserver(
                        function(innerValue) { subscriber.next(innerValue); },
                        function(error) { subscriber.error(error); },
                        function() {
                            if (queue.length > 0) {
                                var nextValue = queue.shift();
                                processNextValue(nextValue);
                            } else {
                                activeInner = false;
                                if (outerCompleted) subscriber.complete();
                            }
                        }
                    ), { signal: subscriber.signal });
                }

                subscribeTo(source, new InternalObserver(
                    function(value) {
                        if (activeInner) {
                            queue.push(value);
                            return;
                        }
                        activeInner = true;
                        processNextValue(value);
                    },
                    function(error) { subscriber.error(error); },
                    function() {
                        outerCompleted = true;
                        if (!activeInner && queue.length === 0) subscriber.complete();
                    }
                ), { signal: subscriber.signal });
            });
        };

        Observable.prototype.switchMap = function(mapper) {
            requireCallable(mapper, 'switchMap');
            var source = this;
            return new Observable(function(subscriber) {
                var idx = 0;
                var outerCompleted = false;
                var activeInnerController = null;

                function processNextValue(value) {
                    var mapped;
                    try {
                        mapped = mapper(value, idx);
                    } catch (e) {
                        subscriber.error(e);
                        return;
                    }
                    idx += 1;
                    var innerObservable;
                    try {
                        innerObservable = toObservable(mapped);
                    } catch (e) {
                        subscriber.error(e);
                        return;
                    }
                    var innerObserver = new InternalObserver(
                        function(innerValue) { subscriber.next(innerValue); },
                        function(error) { subscriber.error(error); },
                        function() {
                            if (outerCompleted) subscriber.complete();
                            else activeInnerController = null;
                        }
                    );
                    subscribeTo(innerObservable, innerObserver, {
                        signal: AbortSignal.any([activeInnerController.signal, subscriber.signal])
                    });
                }

                subscribeTo(source, new InternalObserver(
                    function(value) {
                        if (activeInnerController !== null) activeInnerController.abort();
                        activeInnerController = new AbortController();
                        processNextValue(value);
                    },
                    function(error) { subscriber.error(error); },
                    function() {
                        outerCompleted = true;
                        if (activeInnerController === null) subscriber.complete();
                    }
                ), { signal: subscriber.signal });
            });
        };

        Observable.prototype.inspect = function(inspectorUnion) {
            var subscribeCallback = null;
            var nextCallback = null;
            var errorCallback = null;
            var completeCallback = null;
            var abortCallback = null;

            if (inspectorUnion === undefined || inspectorUnion === null) {
                // Empty dictionary.
            } else if (typeof inspectorUnion === 'function') {
                nextCallback = inspectorUnion;
            } else if (typeof inspectorUnion === 'object') {
                if ('subscribe' in inspectorUnion && inspectorUnion.subscribe !== undefined) {
                    subscribeCallback = requireCallable(inspectorUnion.subscribe, 'inspect');
                }
                if ('next' in inspectorUnion && inspectorUnion.next !== undefined) {
                    nextCallback = requireCallable(inspectorUnion.next, 'inspect');
                }
                if ('error' in inspectorUnion && inspectorUnion.error !== undefined) {
                    errorCallback = requireCallable(inspectorUnion.error, 'inspect');
                }
                if ('complete' in inspectorUnion && inspectorUnion.complete !== undefined) {
                    completeCallback = requireCallable(inspectorUnion.complete, 'inspect');
                }
                if ('abort' in inspectorUnion && inspectorUnion.abort !== undefined) {
                    abortCallback = requireCallable(inspectorUnion.abort, 'inspect');
                }
            } else {
                throw new TypeError("Failed to execute 'inspect' on 'Observable': The provided value is not of type '(function or ObservableInspector)'.");
            }

            var source = this;
            return new Observable(function(subscriber) {
                if (subscribeCallback !== null) {
                    try {
                        subscribeCallback();
                    } catch (e) {
                        subscriber.error(e);
                        return;
                    }
                }

                var abortAlgorithm = null;
                function removeAbort() {
                    if (abortAlgorithm === null) return;
                    subscriber.signal._removeAbortAlgorithm(abortAlgorithm);
                    abortAlgorithm = null;
                }
                if (abortCallback !== null) {
                    abortAlgorithm = function(reason) {
                        try {
                            abortCallback(reason);
                        } catch (e) {
                            reportException(e);
                        }
                    };
                    subscriber.signal._addAbortAlgorithm(abortAlgorithm);
                }

                subscribeTo(source, new InternalObserver(
                    function(value) {
                        if (nextCallback !== null) {
                            try {
                                nextCallback(value);
                            } catch (e) {
                                removeAbort();
                                subscriber.error(e);
                                return;
                            }
                        }
                        subscriber.next(value);
                    },
                    function(error) {
                        removeAbort();
                        if (errorCallback !== null) {
                            try {
                                errorCallback(error);
                            } catch (e) {
                                subscriber.error(e);
                                return;
                            }
                        }
                        subscriber.error(error);
                    },
                    function() {
                        removeAbort();
                        if (completeCallback !== null) {
                            try {
                                completeCallback();
                            } catch (e) {
                                subscriber.error(e);
                                return;
                            }
                        }
                        subscriber.complete();
                    }
                ), { signal: subscriber.signal });
            });
        };

        Observable.prototype['catch'] = function(callback) {
            requireCallable(callback, 'catch');
            var source = this;
            return new Observable(function(subscriber) {
                subscribeTo(source, new InternalObserver(
                    function(value) { subscriber.next(value); },
                    function(error) {
                        var result;
                        try {
                            result = callback(error);
                        } catch (e) {
                            subscriber.error(e);
                            return;
                        }
                        var innerObservable;
                        try {
                            innerObservable = toObservable(result);
                        } catch (e) {
                            subscriber.error(e);
                            return;
                        }
                        subscribeTo(innerObservable, passThrough(subscriber), { signal: subscriber.signal });
                    },
                    function() { subscriber.complete(); }
                ), { signal: subscriber.signal });
            });
        };

        Observable.prototype['finally'] = function(callback) {
            requireCallable(callback, 'finally');
            var source = this;
            return new Observable(function(subscriber) {
                subscriber.addTeardown(callback);
                subscribeTo(source, passThrough(subscriber), { signal: subscriber.signal });
            });
        };

        // ── Promise-returning operators ──────────────────────────────────────
        function normalizeOperatorOptions(options) {
            if (options === undefined || options === null) return null;
            if (typeof options !== 'object' && typeof options !== 'function') {
                throw new TypeError("Failed to convert value to 'SubscribeOptions'.");
            }
            var signal = options.signal;
            if (signal === undefined || signal === null) return null;
            if (typeof signal !== 'object' || typeof signal.addEventListener !== 'function') {
                throw new TypeError("Failed to read the 'signal' property from 'SubscribeOptions': Failed to convert value to 'AbortSignal'.");
            }
            return signal;
        }

        function dependentSignal(controller, signal) {
            return signal === null ? AbortSignal.any([controller.signal]) : AbortSignal.any([controller.signal, signal]);
        }

        Observable.prototype.toArray = function(options) {
            var source = this;
            var signal = normalizeOperatorOptions(options);
            return new Promise(function(resolve, reject) {
                if (signal !== null) {
                    if (signal.aborted) {
                        reject(signal.reason);
                        return;
                    }
                    signal._addAbortAlgorithm(function(reason) { reject(reason); });
                }
                var values = [];
                subscribeTo(source, new InternalObserver(
                    function(value) { values.push(value); },
                    function(error) { reject(error); },
                    function() { resolve(values); }
                ), signal !== null ? { signal: signal } : null);
            });
        };

        Observable.prototype.forEach = function(callback, options) {
            requireCallable(callback, 'forEach');
            var source = this;
            var signal = normalizeOperatorOptions(options);
            return new Promise(function(resolve, reject) {
                var controller = new AbortController();
                var internalSignal = dependentSignal(controller, signal);
                if (internalSignal.aborted) {
                    reject(internalSignal.reason);
                    return;
                }
                internalSignal._addAbortAlgorithm(function(reason) { reject(reason); });
                var idx = 0;
                subscribeTo(source, new InternalObserver(
                    function(value) {
                        try {
                            callback(value, idx);
                        } catch (e) {
                            idx += 1;
                            reject(e);
                            controller.abort(e);
                            return;
                        }
                        idx += 1;
                    },
                    function(error) { reject(error); },
                    function() { resolve(undefined); }
                ), { signal: internalSignal });
            });
        };

        Observable.prototype.every = function(predicate, options) {
            requireCallable(predicate, 'every');
            var source = this;
            var signal = normalizeOperatorOptions(options);
            return new Promise(function(resolve, reject) {
                var controller = new AbortController();
                var internalSignal = dependentSignal(controller, signal);
                if (internalSignal.aborted) {
                    reject(internalSignal.reason);
                    return;
                }
                internalSignal._addAbortAlgorithm(function(reason) { reject(reason); });
                var idx = 0;
                subscribeTo(source, new InternalObserver(
                    function(value) {
                        var passed;
                        try {
                            passed = predicate(value, idx);
                        } catch (e) {
                            idx += 1;
                            reject(e);
                            controller.abort(e);
                            return;
                        }
                        idx += 1;
                        if (!passed) {
                            resolve(false);
                            controller.abort();
                        }
                    },
                    function(error) { reject(error); },
                    function() { resolve(true); }
                ), { signal: internalSignal });
            });
        };

        Observable.prototype.first = function(options) {
            var source = this;
            var signal = normalizeOperatorOptions(options);
            return new Promise(function(resolve, reject) {
                var controller = new AbortController();
                var internalSignal = dependentSignal(controller, signal);
                if (internalSignal.aborted) {
                    reject(internalSignal.reason);
                    return;
                }
                internalSignal._addAbortAlgorithm(function(reason) { reject(reason); });
                subscribeTo(source, new InternalObserver(
                    function(value) {
                        resolve(value);
                        controller.abort();
                    },
                    function(error) { reject(error); },
                    function() { reject(new RangeError("Cannot get the first value of an empty Observable.")); }
                ), { signal: internalSignal });
            });
        };

        Observable.prototype.last = function(options) {
            var source = this;
            var signal = normalizeOperatorOptions(options);
            return new Promise(function(resolve, reject) {
                if (signal !== null) {
                    if (signal.aborted) {
                        reject(signal.reason);
                        return;
                    }
                    signal._addAbortAlgorithm(function(reason) { reject(reason); });
                }
                var hasValue = false;
                var lastValue = undefined;
                subscribeTo(source, new InternalObserver(
                    function(value) {
                        hasValue = true;
                        lastValue = value;
                    },
                    function(error) { reject(error); },
                    function() {
                        if (hasValue) resolve(lastValue);
                        else reject(new RangeError("Cannot get the last value of an empty Observable."));
                    }
                ), signal !== null ? { signal: signal } : null);
            });
        };

        Observable.prototype.find = function(predicate, options) {
            requireCallable(predicate, 'find');
            var source = this;
            var signal = normalizeOperatorOptions(options);
            return new Promise(function(resolve, reject) {
                var controller = new AbortController();
                var internalSignal = dependentSignal(controller, signal);
                if (internalSignal.aborted) {
                    reject(internalSignal.reason);
                    return;
                }
                internalSignal._addAbortAlgorithm(function(reason) { reject(reason); });
                var idx = 0;
                subscribeTo(source, new InternalObserver(
                    function(value) {
                        var passed;
                        try {
                            passed = predicate(value, idx);
                        } catch (e) {
                            idx += 1;
                            reject(e);
                            controller.abort(e);
                            return;
                        }
                        idx += 1;
                        if (passed) {
                            resolve(value);
                            controller.abort();
                        }
                    },
                    function(error) { reject(error); },
                    function() { resolve(undefined); }
                ), { signal: internalSignal });
            });
        };

        Observable.prototype.some = function(predicate, options) {
            requireCallable(predicate, 'some');
            var source = this;
            var signal = normalizeOperatorOptions(options);
            return new Promise(function(resolve, reject) {
                var controller = new AbortController();
                var internalSignal = dependentSignal(controller, signal);
                if (internalSignal.aborted) {
                    reject(internalSignal.reason);
                    return;
                }
                internalSignal._addAbortAlgorithm(function(reason) { reject(reason); });
                var idx = 0;
                subscribeTo(source, new InternalObserver(
                    function(value) {
                        var passed;
                        try {
                            passed = predicate(value, idx);
                        } catch (e) {
                            idx += 1;
                            reject(e);
                            controller.abort(e);
                            return;
                        }
                        idx += 1;
                        if (passed) {
                            resolve(true);
                            controller.abort();
                        }
                    },
                    function(error) { reject(error); },
                    function() { resolve(false); }
                ), { signal: internalSignal });
            });
        };

        Observable.prototype.reduce = function(reducer, initialValue, options) {
            requireCallable(reducer, 'reduce');
            var hasInitialValue = arguments.length >= 2;
            var source = this;
            var signal = normalizeOperatorOptions(arguments.length < 3 ? undefined : options);
            return new Promise(function(resolve, reject) {
                var controller = new AbortController();
                var internalSignal = dependentSignal(controller, signal);
                if (internalSignal.aborted) {
                    reject(internalSignal.reason);
                    return;
                }
                internalSignal._addAbortAlgorithm(function(reason) { reject(reason); });
                var accumulator = initialValue;
                var hasAccumulator = hasInitialValue;
                var idx = 0;
                subscribeTo(source, new InternalObserver(
                    function(value) {
                        if (!hasAccumulator) {
                            accumulator = value;
                            hasAccumulator = true;
                            idx += 1;
                            return;
                        }
                        try {
                            accumulator = reducer(accumulator, value, idx);
                        } catch (e) {
                            idx += 1;
                            reject(e);
                            controller.abort(e);
                            return;
                        }
                        idx += 1;
                    },
                    function(error) { reject(error); },
                    function() {
                        if (!hasAccumulator) {
                            reject(new TypeError("Cannot reduce an empty Observable without an initial value."));
                            return;
                        }
                        resolve(accumulator);
                    }
                ), { signal: internalSignal });
            });
        };

        // WebIDL operation `length` is the number of required arguments, and
        // every operation/attribute must expose its unqualified name.
        function setFunctionLength(fn, length) {
            Object.defineProperty(fn, 'length', {
                value: length,
                writable: false,
                enumerable: false,
                configurable: true,
            });
        }

        function setFunctionName(fn, name) {
            Object.defineProperty(fn, 'name', {
                value: name,
                writable: false,
                enumerable: false,
                configurable: true,
            });
        }

        [
            [Observable.prototype.subscribe, 0],
            [Observable.prototype.inspect, 0],
            [Observable.prototype.toArray, 0],
            [Observable.prototype.first, 0],
            [Observable.prototype.last, 0],
        ].forEach(function(entry) {
            setFunctionLength(entry[0], entry[1]);
        });

        setFunctionName(Subscriber.prototype.next, 'next');
        setFunctionName(Subscriber.prototype.error, 'error');
        setFunctionName(Subscriber.prototype.complete, 'complete');
        setFunctionName(Subscriber.prototype.addTeardown, 'addTeardown');
        setFunctionName(Observable.prototype.subscribe, 'subscribe');
        setFunctionLength(Subscriber.prototype.next, 1);
        setFunctionLength(Subscriber.prototype.error, 1);
        setFunctionLength(Subscriber.prototype.complete, 0);
        setFunctionLength(Subscriber.prototype.addTeardown, 1);

        setFunctionName(Object.getOwnPropertyDescriptor(Subscriber.prototype, 'active').get, 'get active');
        setFunctionName(Object.getOwnPropertyDescriptor(Subscriber.prototype, 'signal').get, 'get signal');

        // WebIDL: an interface object's `prototype` property is not writable.
        Object.defineProperty(Subscriber, 'prototype', { writable: false });
        Object.defineProperty(Observable, 'prototype', { writable: false });

        // ── EventTarget.when() ───────────────────────────────────────────────
        if (typeof EventTarget === 'function' && !hasOwn.call(EventTarget.prototype, 'when')) {
            Object.defineProperty(EventTarget.prototype, 'when', {
                value: function when(type, options) {
                    // Duck-typed rather than `instanceof`: the global object's
                    // prototype chain does not necessarily expose
                    // `EventTarget.prototype`, but it still has the listener
                    // machinery this operator needs.
                    if (this === null || this === undefined || typeof this.addEventListener !== 'function') {
                        throw new TypeError("Illegal invocation");
                    }
                    if (arguments.length === 0) {
                        throw new TypeError("Failed to execute 'when' on 'EventTarget': 1 argument required, but only 0 present.");
                    }
                    var target = this;
                    var eventType = String(type);
                    var capture = false;
                    var passive = false;
                    if (options !== undefined && options !== null) {
                        if (typeof options === 'object' || typeof options === 'function') {
                            capture = !!options.capture;
                            passive = !!options.passive;
                        } else {
                            capture = !!options;
                        }
                    }
                    return new Observable(function(subscriber) {
                        var listener = function(event) {
                            subscriber.next(event);
                        };
                        var listenerOptions = { capture: capture };
                        if (passive) listenerOptions.passive = true;
                        target.addEventListener(eventType, listener, listenerOptions);
                        subscriber.addTeardown(function() {
                            target.removeEventListener(eventType, listener, { capture: capture });
                        });
                    });
                },
                writable: true,
                enumerable: true,
                configurable: true,
            });
        }

        Object.defineProperty(Observable.prototype, Symbol.toStringTag, {
            value: 'Observable',
            writable: false,
            enumerable: false,
            configurable: true,
        });
        Object.defineProperty(Subscriber.prototype, Symbol.toStringTag, {
            value: 'Subscriber',
            writable: false,
            enumerable: false,
            configurable: true,
        });

        // WebIDL interfaces are enumerable: false on the global object.
        Object.defineProperty(globalThis, 'Subscriber', {
            value: Subscriber,
            writable: true,
            enumerable: false,
            configurable: true,
        });
        Object.defineProperty(globalThis, 'Observable', {
            value: Observable,
            writable: true,
            enumerable: false,
            configurable: true,
        });
    })();
