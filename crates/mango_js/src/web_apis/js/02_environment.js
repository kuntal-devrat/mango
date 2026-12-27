    function ClipboardItem(items, options) {
        this._items = items || {};
        this.types = Object.keys(this._items);
        this.presentationStyle = (options && options.presentationStyle) || 'unspecified';
    }
    ClipboardItem.prototype.getType = function(type) {
        var item = this._items[type];
        if (item) {
            return Promise.resolve(item);
        }
        if (typeof DOMException !== 'undefined') {
            return Promise.reject(new DOMException('Type not found', 'NotFoundError'));
        }
        return Promise.reject(new Error('Type not found'));
    };
    globalThis.ClipboardItem = ClipboardItem;
    if (globalThis.window) globalThis.window.ClipboardItem = ClipboardItem;

    var _clipText = "";
    var _clipItems = [];

    // ── 3. navigator ─────────────────────────────────────────────────────────
    globalThis.navigator = {
        userAgent:          "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
        appName:            "Netscape",
        appVersion:         "5.0 (Windows NT 10.0; Win64; x64)",
        platform:           "Win32",
        language:           "en-US",
        languages:          ["en-US", "en"],
        onLine:             true,
        cookieEnabled:      true,
        vendor:             "Google Inc.",
        vendorSub:          "",
        product:            "Gecko",
        productSub:         "20030107",
        webdriver:          false,
        pdfViewerEnabled:   true,
        deviceMemory:       8,
        hardwareConcurrency: 4,
        maxTouchPoints:     0,
        sendBeacon:         function(url, data) {
            if (arguments.length === 0) {
                throw new TypeError("Failed to execute 'sendBeacon' on 'Navigator': 1 argument required, but only 0 present.");
            }
            var resolvedUrl;
            try {
                var base = (typeof location !== 'undefined' && location.href) ? location.href : undefined;
                var parsed = base ? new URL(String(url), base) : new URL(String(url));
                if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') {
                    throw new TypeError("Failed to execute 'sendBeacon' on 'Navigator': Beacons are only supported over HTTP(S).");
                }
                resolvedUrl = parsed.href;
            } catch (e) {
                if (e instanceof TypeError) throw e;
                throw new TypeError("Failed to execute 'sendBeacon' on 'Navigator': Invalid URL.");
            }
            var body = null;
            var contentType = null;
            var byteLen = 0;
            if (data !== undefined && data !== null) {
                if (typeof data === 'string') {
                    body = data;
                    contentType = 'text/plain;charset=UTF-8';
                    byteLen = data.length;
                } else if (typeof URLSearchParams === 'function' && data instanceof URLSearchParams) {
                    body = data.toString();
                    contentType = 'application/x-www-form-urlencoded;charset=UTF-8';
                    byteLen = body.length;
                } else if (typeof Blob === 'function' && data instanceof Blob) {
                    body = (data._text !== undefined) ? String(data._text) : '';
                    contentType = data.type || 'application/octet-stream';
                    byteLen = (typeof data.size === 'number') ? data.size : body.length;
                } else if (typeof FormData === 'function' && data instanceof FormData) {
                    var pairs = [];
                    if (typeof data.forEach === 'function') {
                        data.forEach(function(v, k) {
                            pairs.push(encodeURIComponent(String(k)) + '=' + encodeURIComponent(String(v)));
                        });
                    }
                    body = pairs.join('&');
                    contentType = 'application/x-www-form-urlencoded;charset=UTF-8';
                    byteLen = body.length;
                } else if (typeof ArrayBuffer !== 'undefined' && (data instanceof ArrayBuffer || ArrayBuffer.isView(data))) {
                    byteLen = data.byteLength || 0;
                    if (byteLen <= 65536 && typeof TextDecoder === 'function') {
                        try { body = new TextDecoder().decode(data); } catch (e) { body = ''; }
                    } else {
                        body = '';
                    }
                    contentType = 'application/octet-stream';
                } else {
                    body = String(data);
                    contentType = 'text/plain;charset=UTF-8';
                    byteLen = body.length;
                }
            }
            // W3C Beacon spec: enforce 64 KiB transmit quota.
            if (byteLen > 65536) {
                return false;
            }
            var headers = contentType ? { 'Content-Type': contentType } : {};
            if (typeof globalThis.setTimeout === 'function' && typeof globalThis.fetch === 'function') {
                globalThis.setTimeout(function() {
                    try {
                        var p = globalThis.fetch(resolvedUrl, {
                            method: 'POST',
                            body: body,
                            headers: headers,
                            keepalive: true,
                            mode: 'no-cors'
                        });
                        if (p && typeof p.catch === 'function') {
                            p.catch(function() {});
                        }
                    } catch (e) {}
                }, 0);
            }
            return true;
        },
        clipboard: {
            readText: function() {
                return Promise.resolve(_clipText);
            },
            writeText: function(text) {
                _clipText = String(text != null ? text : "");
                return Promise.resolve();
            },
            read: function() {
                return Promise.resolve(_clipItems.slice());
            },
            write: function(items) {
                if (Array.isArray(items)) {
                    _clipItems = items.slice();
                    for (var i = 0; i < items.length; i++) {
                        if (items[i] && items[i].types && items[i].types.indexOf('text/plain') !== -1) {
                            items[i].getType('text/plain').then(function(blob) {
                                if (blob && typeof blob.text === 'function') {
                                    blob.text().then(function(t) { _clipText = t; });
                                }
                            });
                        }
                    }
                }
                return Promise.resolve();
            }
        },
        userAgentData: {
            brands: [
                { brand: "Google Chrome", version: "131" },
                { brand: "Chromium", version: "131" },
                { brand: "Not_A Brand", version: "24" }
            ],
            mobile: false,
            platform: "Windows",
            getHighEntropyValues: function(hints) {
                return Promise.resolve({
                    architecture: "x86",
                    bitness: "64",
                    brands: this.brands,
                    mobile: false,
                    model: "",
                    platform: "Windows",
                    platformVersion: "15.0.0",
                    uaFullVersion: "131.0.0.0"
                });
            },
            toJSON: function() {
                return { brands: this.brands, mobile: this.mobile, platform: this.platform };
            }
        },
        plugins: (function() {
            var pList = [
                { name: "PDF Viewer", filename: "internal-pdf-viewer", description: "Portable Document Format" },
                { name: "Chrome PDF Viewer", filename: "internal-pdf-viewer", description: "Portable Document Format" },
                { name: "Chromium PDF Viewer", filename: "internal-pdf-viewer", description: "Portable Document Format" },
                { name: "Microsoft Edge PDF Viewer", filename: "internal-pdf-viewer", description: "Portable Document Format" },
                { name: "WebKit built-in PDF", filename: "internal-pdf-viewer", description: "Portable Document Format" }
            ];
            for (var i = 0; i < pList.length; i++) {
                pList[pList[i].name] = pList[i];
            }
            pList.item = function(index) { return this[index] || null; };
            pList.namedItem = function(name) { return this[name] || null; };
            pList.refresh = function() {};
            return pList;
        })(),
        mimeTypes: (function() {
            var mList = [
                { type: "application/pdf", suffixes: "pdf", description: "Portable Document Format" },
                { type: "text/pdf", suffixes: "pdf", description: "Portable Document Format" }
            ];
            for (var i = 0; i < mList.length; i++) {
                mList[mList[i].type] = mList[i];
            }
            mList.item = function(index) { return this[index] || null; };
            mList.namedItem = function(name) { return this[name] || null; };
            return mList;
        })(),
        connection: {
            effectiveType: "4g",
            rtt: 50,
            downlink: 10,
            saveData: false,
            addEventListener: function() {},
            removeEventListener: function() {}
        },
        permissions: {
            query: function(desc) {
                return Promise.resolve({ state: "granted", addEventListener: function() {}, removeEventListener: function() {} });
            }
        },
        mediaCapabilities: {
            decodingInfo: function() { return Promise.resolve({ supported: true, smooth: true, powerEfficient: true }); },
            encodingInfo: function() { return Promise.resolve({ supported: true, smooth: true, powerEfficient: true }); }
        },
        mediaDevices: {
            getUserMedia: function() { return Promise.reject(new Error("NotSupportedError")); },
            enumerateDevices: function() { return Promise.resolve([]); },
            getDisplayMedia: function() { return Promise.reject(new Error("NotSupportedError")); },
            addEventListener: function() {},
            removeEventListener: function() {},
            dispatchEvent: function() { return true; }
        },
        storage: {
            estimate: function() { return Promise.resolve({ quota: 1000000000, usage: 0 }); },
            persist:  function() { return Promise.resolve(true); }
        }
    };

    // ── 3b. chrome ────────────────────────────────────────────────────────────
    globalThis.chrome = {
        app: {
            isInstalled: false,
            InstallState: { DISABLED: "disabled", INSTALLED: "installed", NOT_INSTALLED: "not_installed" },
            RunningState: { CANNOT_RUN: "cannot_run", READY_TO_RUN: "ready_to_run", RUNNING: "running" },
            getDetails: function() { return null; },
            getIsInstalled: function() { return false; },
            installState: function(cb) { if (cb) cb("not_installed"); }
        },
        runtime: {
            OnInstalledReason: { CHROME_UPDATE: "chrome_update", INSTALL: "install", SHARED_MODULE_UPDATE: "shared_module_update", UPDATE: "update" },
            OnRestartRequiredReason: { APP_UPDATE: "app_update", OS_UPDATE: "os_update", PERIODIC: "periodic" },
            PlatformArch: { ARM: "arm", ARM64: "arm64", MIPS: "mips", MIPS64: "mips64", X86_32: "x86-32", X86_64: "x86-64" },
            PlatformNaclArch: { ARM: "arm", MIPS: "mips", MIPS64: "mips64", X86_32: "x86-32", X86_64: "x86-64" },
            PlatformOs: { ANDROID: "android", CROS: "cros", LINUX: "linux", MAC: "mac", OPENBSD: "openbsd", WIN: "win" },
            RequestUpdateCheckStatus: { NO_UPDATE: "no_update", THROTTLED: "throttled", UPDATE_AVAILABLE: "update_available" },
            connect: function() { return { disconnect: function() {}, onDisconnect: { addListener: function() {} }, onMessage: { addListener: function() {} }, postMessage: function() {} }; },
            sendMessage: function() {}
        },
        csi: function() {
            return {
                startE: Date.now(),
                onloadT: Date.now(),
                pageT: 0,
                tran: 15
            };
        },
        loadTimes: function() {
            return {
                requestTime: Date.now() / 1000,
                startLoadTime: Date.now() / 1000,
                commitLoadTime: Date.now() / 1000,
                finishDocumentLoadTime: Date.now() / 1000,
                finishLoadTime: Date.now() / 1000,
                firstPaintTime: Date.now() / 1000,
                firstPaintAfterLoadTime: 0,
                navigationType: "Other",
                wasFetchedViaSpdy: true,
                wasNpnNegotiated: true,
                npnNegotiatedProtocol: "h2",
                wasAlternateProtocolAvailable: false,
                connectionInfo: "h2"
            };
        }
    };
    if (globalThis.window) {
        globalThis.window.chrome = globalThis.chrome;
    }

    // ── 4. screen ────────────────────────────────────────────────────────────
    globalThis.screen = {
        width:       1920,
        height:      1080,
        availWidth:  1920,
        availHeight: 1040,
        colorDepth:  24,
        pixelDepth:  24
    };

    // ── 5. history ───────────────────────────────────────────────────────────
    function History() {}
    History.prototype = {
        constructor: History,
        get length() { return _historyStack.length; },
        get state() { return _historyStack[_historyIdx] ? _historyStack[_historyIdx].state : null; },
        get scrollRestoration() { return this._scrollRestoration || 'auto'; },
        set scrollRestoration(v) { this._scrollRestoration = (v === 'manual') ? 'manual' : 'auto'; },
        back: function() { this.go(-1); },
        forward: function() { this.go(1); },
        go: function(n) {
            var delta = parseInt(n, 10) || 0;
            if (delta === 0) {
                location.reload();
                return;
            }
            var targetIdx = _historyIdx + delta;
            if (targetIdx >= 0 && targetIdx < _historyStack.length && targetIdx !== _historyIdx) {
                var oldHref = _curHref;
                var oldHash = _locParsed ? _locParsed.hash : '';
                _historyIdx = targetIdx;
                var entry = _historyStack[_historyIdx];
                _updateLocationHref(entry.url, false, false);
                var win = typeof window !== 'undefined' ? window : globalThis;
                if (win) {
                    var popEvt = (typeof PopStateEvent === 'function')
                        ? new PopStateEvent('popstate', { state: entry.state })
                        : { type: 'popstate', state: entry.state };
                    if (typeof win.onpopstate === 'function') {
                        try { win.onpopstate.call(win, popEvt); } catch(e) {}
                    }
                    if (typeof win.dispatchEvent === 'function') {
                        try { win.dispatchEvent(popEvt); } catch(e) {}
                    }
                    if (_locParsed && _locParsed.hash !== oldHash) {
                        var hashEvt = (typeof HashChangeEvent === 'function')
                            ? new HashChangeEvent('hashchange', { oldURL: oldHref, newURL: _curHref })
                            : { type: 'hashchange', oldURL: oldHref, newURL: _curHref };
                        if (typeof win.dispatchEvent === 'function') {
                            try { win.dispatchEvent(hashEvt); } catch(e) {}
                        } else if (typeof win.onhashchange === 'function') {
                            try { win.onhashchange.call(win, hashEvt); } catch(e) {}
                        }
                    }
                }
            }
        },
        pushState: function(state, title, url) {
            var newUrl = _curHref;
            if (url !== undefined && url !== null && url !== '' && url !== 'null' && url !== 'undefined') {
                var resolved = _parseUrlComponents(url, _curHref);
                if (_locParsed.origin !== 'null' && resolved.origin !== 'null' && resolved.origin !== _locParsed.origin) {
                    var err = typeof DOMException !== 'undefined' 
                        ? new DOMException("Failed to execute 'pushState' on 'History': A history state object cannot be added with URL of different origin.", "SecurityError")
                        : new Error("SecurityError: Failed to execute 'pushState' on 'History': A history state object cannot be added with URL of different origin.");
                    err.name = "SecurityError";
                    throw err;
                }
                newUrl = resolved.href;
            }
            var clonedState = null;
            if (state !== undefined && state !== null) {
                if (typeof structuredClone === 'function') {
                    try {
                        clonedState = structuredClone(state);
                    } catch(e) {
                        try { clonedState = JSON.parse(JSON.stringify(state)); } catch(e2) { clonedState = state; }
                    }
                } else {
                    try {
                        clonedState = JSON.parse(JSON.stringify(state));
                    } catch(e) {
                        clonedState = state;
                    }
                }
            }
            _historyStack.splice(_historyIdx + 1);
            _historyStack.push({ url: newUrl, state: clonedState });
            _historyIdx = _historyStack.length - 1;
            _updateLocationHref(newUrl, false, false);
            if (title && typeof document !== 'undefined' && typeof title === 'string' && title.trim()) {
                document.title = title;
            }
        },
        replaceState: function(state, title, url) {
            var newUrl = _curHref;
            if (url !== undefined && url !== null && url !== '' && url !== 'null' && url !== 'undefined') {
                var resolved = _parseUrlComponents(url, _curHref);
                if (_locParsed.origin !== 'null' && resolved.origin !== 'null' && resolved.origin !== _locParsed.origin) {
                    var err = typeof DOMException !== 'undefined' 
                        ? new DOMException("Failed to execute 'replaceState' on 'History': A history state object cannot be added with URL of different origin.", "SecurityError")
                        : new Error("SecurityError: Failed to execute 'replaceState' on 'History': A history state object cannot be added with URL of different origin.");
                    err.name = "SecurityError";
                    throw err;
                }
                newUrl = resolved.href;
            }
            var clonedState = null;
            if (state !== undefined && state !== null) {
                if (typeof structuredClone === 'function') {
                    try {
                        clonedState = structuredClone(state);
                    } catch(e) {
                        try { clonedState = JSON.parse(JSON.stringify(state)); } catch(e2) { clonedState = state; }
                    }
                } else {
                    try {
                        clonedState = JSON.parse(JSON.stringify(state));
                    } catch(e) {
                        clonedState = state;
                    }
                }
            }
            _historyStack[_historyIdx] = { url: newUrl, state: clonedState };
            _updateLocationHref(newUrl, false, false);
            if (title && typeof document !== 'undefined' && typeof title === 'string' && title.trim()) {
                document.title = title;
            }
        }
    };

    var _hist = Object.create(History.prototype);
    _hist._scrollRestoration = 'auto';
    globalThis.History = History;
    globalThis.history = _hist;

    // ── 6. performance ───────────────────────────────────────────────────────
    var _p0 = Date.now();
    var _perfEntries = [];
    var _maxPerfEntries = 250;
    function _addPerfEntry(entry) {
        if (_perfEntries.length >= _maxPerfEntries) {
            _perfEntries.shift();
        }
        _perfEntries.push(entry);
    }
    globalThis._addPerfEntry = _addPerfEntry;
    function PerformanceEntry(name, entryType, startTime, duration) {
        this.name = String(name || '');
        this.entryType = String(entryType || '');
        this.startTime = Number(startTime || 0);
        this.duration = Number(duration || 0);
    }
    PerformanceEntry.prototype.toJSON = function() {
        return {
            name: this.name,
            entryType: this.entryType,
            startTime: this.startTime,
            duration: this.duration
        };
    };
    globalThis.PerformanceEntry = PerformanceEntry;

    function PerformanceResourceTiming(name, initiatorType, startTime, duration, responseStatus) {
        PerformanceEntry.call(this, name, 'resource', startTime, duration);
        this.initiatorType = initiatorType || 'fetch';
        this.responseStatus = responseStatus || 200;
        this.transferSize = 0;
        this.encodedBodySize = 0;
        this.decodedBodySize = 0;
        this.fetchStart = startTime;
        this.responseEnd = startTime + duration;
    }
    PerformanceResourceTiming.prototype = Object.create(PerformanceEntry.prototype);
    PerformanceResourceTiming.prototype.constructor = PerformanceResourceTiming;
    globalThis.PerformanceResourceTiming = PerformanceResourceTiming;

    globalThis.performance = {
        now:         function() { return Date.now() - _p0; },
        timeOrigin:  _p0,
        timing:      { navigationStart: _p0, loadEventEnd: _p0 + 50 },
        mark:        function(name) {
            var entry = new PerformanceEntry(name, 'mark', Date.now() - _p0, 0);
            _addPerfEntry(entry);
            return entry;
        },
        measure:     function(name, startMark, endMark) {
            var start = 0;
            var end = Date.now() - _p0;
            if (startMark) {
                for (var i = _perfEntries.length - 1; i >= 0; i--) {
                    if (_perfEntries[i].name === startMark) { start = _perfEntries[i].startTime; break; }
                }
            }
            if (endMark) {
                for (var i = _perfEntries.length - 1; i >= 0; i--) {
                    if (_perfEntries[i].name === endMark) { end = _perfEntries[i].startTime; break; }
                }
            }
            var entry = new PerformanceEntry(name, 'measure', start, Math.max(0, end - start));
            _addPerfEntry(entry);
            return entry;
        },
        clearMarks:  function(name) {
            _perfEntries = _perfEntries.filter(function(e) {
                return e.entryType !== 'mark' || (name && e.name !== name);
            });
        },
        clearMeasures: function(name) {
            _perfEntries = _perfEntries.filter(function(e) {
                return e.entryType !== 'measure' || (name && e.name !== name);
            });
        },
        clearResourceTimings: function() {
            _perfEntries = _perfEntries.filter(function(e) { return e.entryType !== 'resource'; });
        },
        getEntries:  function() { return _perfEntries.slice(); },
        getEntriesByName: function(name, type) {
            return _perfEntries.filter(function(e) {
                return e.name === name && (!type || e.entryType === type);
            });
        },
        getEntriesByType: function(type) {
            return _perfEntries.filter(function(e) { return e.entryType === type; });
        },
        setResourceTimingBufferSize: function(maxSize) {
            _maxPerfEntries = Math.max(1, Number(maxSize) || 250);
        }
    };

    // ── 7. localStorage (backed by native Rust HashMap) ───────────────────────
    //
    // Reads/writes go through _mangoLs* native functions so the browser can
    // persist the map to disk across page loads.
    function Storage() {}
    var _storageProto = {
        getItem: function(k) { return _mangoLsGet(String(k)); },
        setItem: function(k, v) {
            var old = _mangoLsGet(String(k));
            _mangoLsSet(String(k), String(v));
            if (typeof StorageEvent === 'function' && typeof window !== 'undefined' && window.dispatchEvent) {
                window.dispatchEvent(new StorageEvent('storage', {
                    key: String(k),
                    oldValue: old,
                    newValue: String(v),
                    url: window.location ? window.location.href : '',
                    storageArea: globalThis.localStorage
                }));
            }
        },
        removeItem: function(k) {
            var old = _mangoLsGet(String(k));
            _mangoLsRemove(String(k));
            if (typeof StorageEvent === 'function' && typeof window !== 'undefined' && window.dispatchEvent) {
                window.dispatchEvent(new StorageEvent('storage', {
                    key: String(k),
                    oldValue: old,
                    newValue: null,
                    url: window.location ? window.location.href : '',
                    storageArea: globalThis.localStorage
                }));
            }
        },
        clear: function() {
            _mangoLsClear();
            if (typeof StorageEvent === 'function' && typeof window !== 'undefined' && window.dispatchEvent) {
                window.dispatchEvent(new StorageEvent('storage', {
                    key: null,
                    oldValue: null,
                    newValue: null,
                    url: window.location ? window.location.href : '',
                    storageArea: globalThis.localStorage
                }));
            }
        },
        get length() {
            var keys = _mangoLsKeys();
            return keys ? keys.length : 0;
        },
        key: function(i) {
            var keys = _mangoLsKeys();
            return (keys && i >= 0 && i < keys.length) ? keys[i] : null;
        }
    };
    Storage.prototype = _storageProto;
    Storage.prototype[Symbol.toStringTag] = 'Storage';
    globalThis.Storage = Storage;

    var _lsBase = Object.create(Storage.prototype);
    if (typeof Proxy !== 'undefined') {
        globalThis.localStorage = new Proxy(_lsBase, {
            get: function(target, prop) {
                if (prop in target || typeof prop === 'symbol') {
                    return target[prop];
                }
                var val = target.getItem(String(prop));
                return val !== null ? val : undefined;
            },
            set: function(target, prop, value) {
                if (typeof prop === 'symbol' || prop in Storage.prototype) {
                    target[prop] = value;
                } else {
                    target.setItem(String(prop), String(value));
                }
                return true;
            },
            deleteProperty: function(target, prop) {
                if (typeof prop === 'symbol' || prop in Storage.prototype) {
                    delete target[prop];
                } else {
                    target.removeItem(String(prop));
                }
                return true;
            },
            has: function(target, prop) {
                if (prop in target) {
                    return true;
                }
                return target.getItem(String(prop)) !== null;
            },
            ownKeys: function(target) {
                var keys = Reflect.ownKeys(target);
                var len = 0;
                try { len = target.length; } catch (e) {}
                for (var i = 0; i < len; i++) {
                    var k = target.key(i);
                    if (k !== null && keys.indexOf(k) === -1) keys.push(k);
                }
                return keys;
            },
            getOwnPropertyDescriptor: function(target, prop) {
                if (prop in target || typeof prop === 'symbol') {
                    return Object.getOwnPropertyDescriptor(target, prop) || {
                        value: target[prop],
                        writable: true,
                        enumerable: false,
                        configurable: true
                    };
                }
                var val = target.getItem(String(prop));
                if (val !== null) {
                    return {
                        value: val,
                        writable: true,
                        enumerable: true,
                        configurable: true
                    };
                }
                return undefined;
            }
        });
    } else {
        globalThis.localStorage = _lsBase;
    }

    // sessionStorage: tab-scoped in-memory, partitioned per origin.
    var _ssBase = Object.create(Storage.prototype);
    _ssBase.getItem = function(k) { return _mangoSsGet(String(k)); };
    _ssBase.setItem = function(k, v) {
        var old = _mangoSsGet(String(k));
        _mangoSsSet(String(k), String(v));
        if (typeof StorageEvent === 'function' && typeof window !== 'undefined' && window.dispatchEvent) {
            window.dispatchEvent(new StorageEvent('storage', {
                key: String(k),
                oldValue: old,
                newValue: String(v),
                url: window.location ? window.location.href : '',
                storageArea: globalThis.sessionStorage
            }));
        }
    };
    _ssBase.removeItem = function(k) {
        var old = _mangoSsGet(String(k));
        _mangoSsRemove(String(k));
        if (typeof StorageEvent === 'function' && typeof window !== 'undefined' && window.dispatchEvent) {
            window.dispatchEvent(new StorageEvent('storage', {
                key: String(k),
                oldValue: old,
                newValue: null,
                url: window.location ? window.location.href : '',
                storageArea: globalThis.sessionStorage
            }));
        }
    };
    _ssBase.clear = function() {
        _mangoSsClear();
        if (typeof StorageEvent === 'function' && typeof window !== 'undefined' && window.dispatchEvent) {
            window.dispatchEvent(new StorageEvent('storage', {
                key: null,
                oldValue: null,
                newValue: null,
                url: window.location ? window.location.href : '',
                storageArea: globalThis.sessionStorage
            }));
        }
    };
    Object.defineProperty(_ssBase, 'length', {
        get: function() {
            var keys = _mangoSsKeys();
            return keys ? keys.length : 0;
        },
        configurable: true
    });
    _ssBase.key = function(i) {
        var keys = _mangoSsKeys();
        return (keys && i >= 0 && i < keys.length) ? keys[i] : null;
    };

    if (typeof Proxy !== 'undefined') {
        globalThis.sessionStorage = new Proxy(_ssBase, {
            get: function(target, prop) {
                if (prop in target || typeof prop === 'symbol') {
                    return target[prop];
                }
                var val = target.getItem(String(prop));
                return val !== null ? val : undefined;
            },
            set: function(target, prop, value) {
                if (typeof prop === 'symbol' || prop in Storage.prototype) {
                    target[prop] = value;
                } else {
                    target.setItem(String(prop), String(value));
                }
                return true;
            },
            deleteProperty: function(target, prop) {
                if (typeof prop === 'symbol' || prop in Storage.prototype) {
                    delete target[prop];
                } else {
                    target.removeItem(String(prop));
                }
                return true;
            },
            has: function(target, prop) {
                if (prop in target) {
                    return true;
                }
                return target.getItem(String(prop)) !== null;
            },
            ownKeys: function(target) {
                var keys = Reflect.ownKeys(target);
                var len = 0;
                try { len = target.length; } catch (e) {}
                for (var i = 0; i < len; i++) {
                    var k = target.key(i);
                    if (k !== null && keys.indexOf(k) === -1) keys.push(k);
                }
                return keys;
            },
            getOwnPropertyDescriptor: function(target, prop) {
                if (prop in target || typeof prop === 'symbol') {
                    return Object.getOwnPropertyDescriptor(target, prop) || {
                        value: target[prop],
                        writable: true,
                        enumerable: false,
                        configurable: true
                    };
                }
                var val = target.getItem(String(prop));
                if (val !== null) {
                    return {
                        value: val,
                        writable: true,
                        enumerable: true,
                        configurable: true
                    };
                }
                return undefined;
            }
        });
    } else {
        globalThis.sessionStorage = _ssBase;
    }

    // ── 7b. EventTarget base class ───────────────────────────────────────────
    function EventTarget() {
        this._listeners = {};
    }
    EventTarget.prototype.addEventListener = function(type, listener, opts) {
        var target = (this === null || this === undefined) ? globalThis : this;
        if (typeof globalThis._addDOMEventListener === 'function') {
            globalThis._addDOMEventListener(target, type, listener, opts);
        } else {
            var cap = false, onc = false, pas = false;
            if (typeof opts === 'boolean') cap = opts;
            else if (opts && typeof opts === 'object') { cap = !!opts.capture; onc = !!opts.once; pas = !!opts.passive; }
            if (!listener) return;
            var t = String(type);
            if (!target._listeners) target._listeners = {};
            if (!target._listeners[t]) target._listeners[t] = [];
            for (var i = 0; i < target._listeners[t].length; i++) {
                if (target._listeners[t][i].fn === listener && target._listeners[t][i].capture === cap) return;
            }
            target._listeners[t].push({ fn: listener, capture: cap, once: onc, passive: pas });
        }
    };
    EventTarget.prototype.removeEventListener = function(type, listener, opts) {
        var target = (this === null || this === undefined) ? globalThis : this;
        if (typeof globalThis._removeDOMEventListener === 'function') {
            globalThis._removeDOMEventListener(target, type, listener, opts);
        } else {
            if (!target || !target._listeners) return;
            var t = String(type);
            if (!target._listeners[t]) return;
            var cap = false;
            if (typeof opts === 'boolean') cap = opts;
            else if (opts && typeof opts === 'object') cap = !!opts.capture;
            target._listeners[t] = target._listeners[t].filter(function(item) {
                return !(item.fn === listener && item.capture === cap);
            });
        }
    };
    EventTarget.prototype.dispatchEvent = function(evt) {
        var target = (this === null || this === undefined) ? globalThis : this;
        if (arguments.length === 0 || !evt || typeof evt !== 'object') {
            throw new TypeError("Failed to execute 'dispatchEvent' on 'EventTarget': 1 argument required, but only 0 present.");
        }
        if (evt._dispatchFlag || evt._initialized === false) {
            var DOMEx = (typeof globalThis !== 'undefined' && globalThis.DOMException) || Error;
            throw new DOMEx("The event is already being dispatched or is uninitialized.", "InvalidStateError");
        }
        // Script dispatch clears trust, but an event fired by the platform
        // (an AbortSignal abort, a timer callback) arrives with `_trusted`
        // already set.
        evt._isTrusted = evt._trusted === true;
        if (typeof globalThis._dispatchDOMEvent === 'function') {
            return globalThis._dispatchDOMEvent(target, evt);
        } else {
            if (!evt) return true;
            var t = String(evt.type || evt);
            var handler = 'on' + t;
            if (typeof target[handler] === 'function') {
                try { target[handler].call(target, evt); } catch(e) {}
            }
            if (!target._listeners || !target._listeners[t]) return true;
            var list = target._listeners[t].slice();
            for (var i = 0; i < list.length; i++) {
                var item = list[i];
                if (item.once) target.removeEventListener(t, item.fn, { capture: item.capture });
                try {
                    if (typeof item.fn === 'function') item.fn.call(target, evt);
                    else if (item.fn && typeof item.fn.handleEvent === 'function') item.fn.handleEvent(evt);
                } catch(e) {}
            }
            return true;
        }
    };
    EventTarget.prototype.constructor = EventTarget;
    if (!EventTarget.prototype.closest) {
        Object.defineProperty(EventTarget.prototype, 'closest', {
            value: function(sel) {
                if (arguments.length === 0 || sel === undefined) {
                    throw new TypeError("Failed to execute 'closest': 1 argument required, but only 0 present.");
                }
                if (typeof this.matches === 'function' && this.matches(sel)) {
                    return this;
                }
                if (this.parentElement && typeof this.parentElement.closest === 'function') {
                    return this.parentElement.closest(sel);
                }
                return null;
            },
            writable: true,
            configurable: true,
            enumerable: false,
        });
    }
    globalThis.EventTarget = EventTarget;

    function Window() {
        throw new TypeError("Illegal constructor");
    }
    Window.prototype = Object.create(EventTarget.prototype);
    Window.prototype.constructor = Window;
    globalThis.Window = Window;
    try {
        Object.setPrototypeOf(globalThis, Window.prototype);
    } catch(e) {}
    if (globalThis.VisualViewport && globalThis.VisualViewport.prototype) {
        try {
            Object.setPrototypeOf(globalThis.VisualViewport.prototype, EventTarget.prototype);
        } catch(e) {}
    }

    // ── 7c. W3C Trusted Types API (Google Search / Closure / Wiz parity) ─────
    (function() {
        var _ttSecret = Symbol('TrustedTypeSecret');

        function TrustedHTML(secret, value) {
            if (secret !== _ttSecret) throw new TypeError("Illegal constructor");
            this._value = String(value);
        }
        TrustedHTML.prototype.toString = function() { return this._value; };
        TrustedHTML.prototype.toJSON = function() { return this._value; };
        TrustedHTML.prototype[Symbol.toStringTag] = 'TrustedHTML';

        function TrustedScript(secret, value) {
            if (secret !== _ttSecret) throw new TypeError("Illegal constructor");
            this._value = String(value);
        }
        TrustedScript.prototype.toString = function() { return this._value; };
        TrustedScript.prototype.toJSON = function() { return this._value; };
        TrustedScript.prototype[Symbol.toStringTag] = 'TrustedScript';

        function TrustedScriptURL(secret, value) {
            if (secret !== _ttSecret) throw new TypeError("Illegal constructor");
            this._value = String(value);
        }
        TrustedScriptURL.prototype.toString = function() { return this._value; };
        TrustedScriptURL.prototype.toJSON = function() { return this._value; };
        TrustedScriptURL.prototype[Symbol.toStringTag] = 'TrustedScriptURL';

        function TrustedTypePolicy(secret, name, rules) {
            if (secret !== _ttSecret) throw new TypeError("Illegal constructor");
            Object.defineProperty(this, 'name', {
                value: String(name),
                writable: false,
                enumerable: true,
                configurable: false
            });
            this._rules = rules || {};
        }
        TrustedTypePolicy.prototype.createHTML = function(input) {
            if (typeof this._rules.createHTML !== 'function') {
                throw new TypeError("Policy '" + this.name + "' does not implement createHTML.");
            }
            var args = Array.prototype.slice.call(arguments);
            args[0] = String(input);
            var out = this._rules.createHTML.apply(null, args);
            return new TrustedHTML(_ttSecret, out == null ? '' : String(out));
        };
        TrustedTypePolicy.prototype.createScript = function(input) {
            if (typeof this._rules.createScript !== 'function') {
                throw new TypeError("Policy '" + this.name + "' does not implement createScript.");
            }
            var args = Array.prototype.slice.call(arguments);
            args[0] = String(input);
            var out = this._rules.createScript.apply(null, args);
            return new TrustedScript(_ttSecret, out == null ? '' : String(out));
        };
        TrustedTypePolicy.prototype.createScriptURL = function(input) {
            if (typeof this._rules.createScriptURL !== 'function') {
                throw new TypeError("Policy '" + this.name + "' does not implement createScriptURL.");
            }
            var args = Array.prototype.slice.call(arguments);
            args[0] = String(input);
            var out = this._rules.createScriptURL.apply(null, args);
            return new TrustedScriptURL(_ttSecret, out == null ? '' : String(out));
        };
        TrustedTypePolicy.prototype[Symbol.toStringTag] = 'TrustedTypePolicy';

        var _emptyHTML = new TrustedHTML(_ttSecret, '');
        var _emptyScript = new TrustedScript(_ttSecret, '');
        var _defaultPolicy = null;

        function TrustedTypePolicyFactory(secret) {
            if (secret !== _ttSecret) throw new TypeError("Illegal constructor");
        }
        TrustedTypePolicyFactory.prototype.createPolicy = function(policyName, policyOptions) {
            if (arguments.length === 0) {
                throw new TypeError("Failed to execute 'createPolicy' on 'TrustedTypePolicyFactory': 1 argument required.");
            }
            var name = String(policyName);
            if (name === 'default' && _defaultPolicy !== null) {
                throw new TypeError("Policy with name 'default' already exists.");
            }
            var opts = (policyOptions && typeof policyOptions === 'object') ? {
                createHTML: typeof policyOptions.createHTML === 'function' ? policyOptions.createHTML : undefined,
                createScript: typeof policyOptions.createScript === 'function' ? policyOptions.createScript : undefined,
                createScriptURL: typeof policyOptions.createScriptURL === 'function' ? policyOptions.createScriptURL : undefined
            } : {};
            var policy = new TrustedTypePolicy(_ttSecret, name, opts);
            if (name === 'default') {
                _defaultPolicy = policy;
            }
            return policy;
        };
        TrustedTypePolicyFactory.prototype.isHTML = function(value) { return value instanceof TrustedHTML; };
        TrustedTypePolicyFactory.prototype.isScript = function(value) { return value instanceof TrustedScript; };
        TrustedTypePolicyFactory.prototype.isScriptURL = function(value) { return value instanceof TrustedScriptURL; };
        Object.defineProperty(TrustedTypePolicyFactory.prototype, 'emptyHTML', {
            get: function() { return _emptyHTML; },
            enumerable: true,
            configurable: true
        });
        Object.defineProperty(TrustedTypePolicyFactory.prototype, 'emptyScript', {
            get: function() { return _emptyScript; },
            enumerable: true,
            configurable: true
        });
        Object.defineProperty(TrustedTypePolicyFactory.prototype, 'defaultPolicy', {
            get: function() { return _defaultPolicy; },
            enumerable: true,
            configurable: true
        });
        TrustedTypePolicyFactory.prototype.getAttributeType = function(tagName, attribute, elementNs, attrNs) {
            if (attrNs) return null;
            var tag = String(tagName || '').toLowerCase();
            var attr = String(attribute || '').toLowerCase();
            if (attr.indexOf('on') === 0) return 'TrustedScript';
            if (tag === 'iframe' && attr === 'srcdoc') return 'TrustedHTML';
            if (tag === 'script' && attr === 'src') return 'TrustedScriptURL';
            if ((tag === 'embed' && attr === 'src') || (tag === 'object' && (attr === 'data' || attr === 'codebase'))) {
                return 'TrustedScriptURL';
            }
            return null;
        };
        TrustedTypePolicyFactory.prototype.getPropertyType = function(tagName, property, elementNs) {
            var tag = String(tagName || '').toLowerCase();
            var prop = String(property || '');
            if (prop === 'innerHTML' || prop === 'outerHTML') return 'TrustedHTML';
            if (tag === 'iframe' && prop === 'srcdoc') return 'TrustedHTML';
            if (tag === 'script') {
                if (prop === 'src') return 'TrustedScriptURL';
                if (prop === 'text' || prop === 'textContent' || prop === 'innerText') return 'TrustedScript';
            }
            if ((tag === 'embed' && prop === 'src') || (tag === 'object' && (prop === 'data' || prop === 'codeBase'))) {
                return 'TrustedScriptURL';
            }
            return null;
        };
        TrustedTypePolicyFactory.prototype[Symbol.toStringTag] = 'TrustedTypePolicyFactory';

        var _factory = new TrustedTypePolicyFactory(_ttSecret);
        globalThis.TrustedHTML = TrustedHTML;
        globalThis.TrustedScript = TrustedScript;
        globalThis.TrustedScriptURL = TrustedScriptURL;
        globalThis.TrustedTypePolicy = TrustedTypePolicy;
        globalThis.TrustedTypePolicyFactory = TrustedTypePolicyFactory;
        globalThis.trustedTypes = _factory;
        if (globalThis.window) {
            globalThis.window.TrustedHTML = TrustedHTML;
            globalThis.window.TrustedScript = TrustedScript;
            globalThis.window.TrustedScriptURL = TrustedScriptURL;
            globalThis.window.TrustedTypePolicy = TrustedTypePolicy;
            globalThis.window.TrustedTypePolicyFactory = TrustedTypePolicyFactory;
            globalThis.window.trustedTypes = _factory;
        }
    })();

    // ── 7d. Prioritized Task Scheduling API (scheduler.postTask / yield) ─────
    (function() {
        var VALID_PRIORITIES = { 'user-blocking': 0, 'user-visible': 1, 'background': 4 };

        function TaskPriorityChangeEvent(type, init) {
            if (!init || !init.previousPriority) {
                throw new TypeError("Failed to construct 'TaskPriorityChangeEvent': previousPriority is required.");
            }
            if (typeof globalThis._initEventCore === 'function') {
                globalThis._initEventCore(this, type, init);
            } else {
                this.type = String(type);
                this.bubbles = !!(init && init.bubbles);
                this.cancelable = !!(init && init.cancelable);
                this.composed = !!(init && init.composed);
                this.defaultPrevented = false;
                this.target = null;
                this.currentTarget = null;
            }
            this.previousPriority = String(init.previousPriority);
        }
        if (typeof globalThis.Event === 'function' && globalThis.Event.prototype) {
            TaskPriorityChangeEvent.prototype = Object.create(globalThis.Event.prototype);
            TaskPriorityChangeEvent.prototype.constructor = TaskPriorityChangeEvent;
        }
        TaskPriorityChangeEvent.prototype[Symbol.toStringTag] = 'TaskPriorityChangeEvent';

        function TaskSignal(priority) {
            EventTarget.call(this);
            this._aborted = false;
            this._reason = undefined;
            this._priority = (priority && priority in VALID_PRIORITIES) ? priority : 'user-visible';
            this.onabort = null;
            this.onprioritychange = null;
        }
        TaskSignal.prototype = Object.create(EventTarget.prototype);
        TaskSignal.prototype.constructor = TaskSignal;
        Object.defineProperty(TaskSignal.prototype, 'aborted', {
            get: function() { return this._aborted; },
            enumerable: true,
            configurable: true
        });
        Object.defineProperty(TaskSignal.prototype, 'reason', {
            get: function() { return this._reason; },
            enumerable: true,
            configurable: true
        });
        Object.defineProperty(TaskSignal.prototype, 'priority', {
            get: function() { return this._priority; },
            enumerable: true,
            configurable: true
        });
        TaskSignal.prototype.throwIfAborted = function() {
            if (this._aborted) throw this._reason;
        };
        TaskSignal.any = function(signals, init) {
            var prio = (init && init.priority && init.priority in VALID_PRIORITIES) ? init.priority : 'user-visible';
            var out = new TaskSignal(prio);
            if (Array.isArray(signals)) {
                for (var i = 0; i < signals.length; i++) {
                    var s = signals[i];
                    if (s && s.aborted) {
                        out._aborted = true;
                        out._reason = s.reason;
                        break;
                    }
                    if (s && typeof s.addEventListener === 'function') {
                        (function(sig) {
                            sig.addEventListener('abort', function() {
                                if (!out._aborted) {
                                    out._aborted = true;
                                    out._reason = sig.reason;
                                    var ev = (typeof Event === 'function') ? new Event('abort') : { type: 'abort' };
                                    out.dispatchEvent(ev);
                                }
                            });
                        })(s);
                    }
                }
            }
            return out;
        };
        TaskSignal.prototype[Symbol.toStringTag] = 'TaskSignal';

        function TaskController(init) {
            var prio = (init && init.priority !== undefined) ? String(init.priority) : 'user-visible';
            if (!(prio in VALID_PRIORITIES)) {
                throw new TypeError("Failed to construct 'TaskController': Invalid priority '" + prio + "'.");
            }
            this.signal = new TaskSignal(prio);
        }
        TaskController.prototype.abort = function(reason) {
            if (this.signal._aborted) return;
            this.signal._aborted = true;
            this.signal._reason = reason !== undefined
                ? reason
                : (typeof DOMException !== 'undefined' ? new DOMException("The task was aborted.", "AbortError") : new Error("AbortError"));
            var ev = (typeof Event === 'function') ? new Event('abort') : { type: 'abort' };
            this.signal.dispatchEvent(ev);
        };
        TaskController.prototype.setPriority = function(priority) {
            var next = String(priority);
            if (!(next in VALID_PRIORITIES)) {
                throw new TypeError("Failed to execute 'setPriority' on 'TaskController': Invalid priority '" + next + "'.");
            }
            if (this.signal._priority === next) return;
            var prev = this.signal._priority;
            this.signal._priority = next;
            var ev = new TaskPriorityChangeEvent('prioritychange', { previousPriority: prev });
            this.signal.dispatchEvent(ev);
        };
        TaskController.prototype[Symbol.toStringTag] = 'TaskController';

        function Scheduler() {}
        Scheduler.prototype.postTask = function(callback, options) {
            if (typeof callback !== 'function') {
                return Promise.reject(new TypeError("Failed to execute 'postTask' on 'Scheduler': callback must be a function."));
            }
            var opts = (options && typeof options === 'object') ? options : {};
            var signal = opts.signal || null;
            var priority = opts.priority !== undefined
                ? String(opts.priority)
                : ((signal && signal.priority) ? String(signal.priority) : 'user-visible');
            if (!(priority in VALID_PRIORITIES)) {
                return Promise.reject(new TypeError("Failed to execute 'postTask' on 'Scheduler': Invalid priority '" + priority + "'."));
            }
            var delay = opts.delay !== undefined ? Number(opts.delay) : 0;
            if (!Number.isFinite(delay) || delay < 0) {
                return Promise.reject(new TypeError("Failed to execute 'postTask' on 'Scheduler': delay must be a non-negative number."));
            }
            if (signal && signal.aborted) {
                var abortReason = signal.reason !== undefined
                    ? signal.reason
                    : (typeof DOMException !== 'undefined' ? new DOMException("The task was aborted.", "AbortError") : new Error("AbortError"));
                return Promise.reject(abortReason);
            }
            var effectiveDelay = delay > 0 ? delay : VALID_PRIORITIES[priority];
            return new Promise(function(resolve, reject) {
                var settled = false;
                var timerId = null;
                var onAbort = null;
                if (signal && typeof signal.addEventListener === 'function') {
                    onAbort = function() {
                        if (settled) return;
                        settled = true;
                        if (timerId !== null && typeof globalThis.clearTimeout === 'function') {
                            globalThis.clearTimeout(timerId);
                        }
                        var reason = signal.reason !== undefined
                            ? signal.reason
                            : (typeof DOMException !== 'undefined' ? new DOMException("The task was aborted.", "AbortError") : new Error("AbortError"));
                        reject(reason);
                    };
                    signal.addEventListener('abort', onAbort, { once: true });
                }
                timerId = globalThis.setTimeout(function() {
                    if (settled) return;
                    if (signal && signal.aborted) {
                        settled = true;
                        reject(signal.reason);
                        return;
                    }
                    if (signal && onAbort && typeof signal.removeEventListener === 'function') {
                        signal.removeEventListener('abort', onAbort);
                    }
                    settled = true;
                    try {
                        resolve(callback());
                    } catch (e) {
                        reject(e);
                    }
                }, effectiveDelay);
            });
        };
        Scheduler.prototype.yield = function() {
            return new Promise(function(resolve) {
                globalThis.setTimeout(resolve, 0);
            });
        };
        Scheduler.prototype[Symbol.toStringTag] = 'Scheduler';

        var _scheduler = new Scheduler();
        globalThis.TaskPriorityChangeEvent = TaskPriorityChangeEvent;
        globalThis.TaskSignal = TaskSignal;
        globalThis.TaskController = TaskController;
        globalThis.Scheduler = Scheduler;
        globalThis.scheduler = _scheduler;
        if (globalThis.window) {
            globalThis.window.TaskPriorityChangeEvent = TaskPriorityChangeEvent;
            globalThis.window.TaskSignal = TaskSignal;
            globalThis.window.TaskController = TaskController;
            globalThis.window.Scheduler = Scheduler;
            globalThis.window.scheduler = _scheduler;
        }
    })();

