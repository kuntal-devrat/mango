    // ── 12.1 CSS Namespace (supports & escape) ────────────────────────────────
    if (typeof globalThis.CSS === 'undefined') {
        globalThis.CSS = {};
    }
    if (!globalThis.CSS.supports) {
        globalThis.CSS.supports = function(propOrCondition, value) {
            if (typeof _cssSupports === 'function') {
                if (arguments.length >= 2) {
                    return _cssSupports(propOrCondition, value);
                }
                if (arguments.length === 1) {
                    return _cssSupports(propOrCondition, null);
                }
            }
            return false;
        };
    }
    if (!globalThis.CSS.escape) {
        globalThis.CSS.escape = function(ident) {
            return String(ident).replace(/([\x00-\x1f\x7f]|^-?\d|^-[-\d]|[^a-zA-Z0-9_\-\u0080-\uFFFF])/g, function(ch) {
                return '\\' + ch;
            });
        };
    }
    if (typeof window !== 'undefined') {
        window.CSS = globalThis.CSS;
    }

    // ── 13. URL & URLSearchParams ─────────────────────────────────────────────
    function safeDecode(val) {
        try {
            return decodeURIComponent(val.replace(/\+/g, ' '));
        } catch (_) {
            return val.replace(/\+/g, ' ');
        }
    }

    function URLSearchParams(init) {
        this._entries = [];
        if (init) {
            if (typeof init === 'string') {
                var s = init.replace(/^\?/, '');
                if (s.length > 0) {
                    var pairs = s.split('&');
                    for (var i = 0; i < pairs.length; i++) {
                        var pair = pairs[i];
                        var idx = pair.indexOf('=');
                        if (idx !== -1) {
                            var k = safeDecode(pair.substring(0, idx));
                            var v = safeDecode(pair.substring(idx + 1));
                            this._entries.push([k, v]);
                        } else if (pair.length > 0) {
                            var k = safeDecode(pair);
                            this._entries.push([k, '']);
                        }
                    }
                }
            } else if (typeof init[Symbol.iterator] === 'function') {
                for (var pair of init) {
                    if (!pair || typeof pair[Symbol.iterator] !== 'function') {
                        throw new TypeError("Each pair in iterable must be an iterable");
                    }
                    var item = Array.from(pair);
                    if (item.length !== 2) {
                        throw new TypeError("Each pair must contain exactly 2 elements, found " + item.length);
                    }
                    this._entries.push([String(item[0]), String(item[1])]);
                }
            } else if (typeof init === 'object') {
                var keys = Object.keys(init);
                for (var i = 0; i < keys.length; i++) {
                    var k = keys[i];
                    this._entries.push([String(k), String(init[k])]);
                }
            }
        }
    }
    URLSearchParams.prototype = {
        constructor: URLSearchParams,
        append: function(name, value) {
            this._entries.push([String(name), String(value)]);
            if (this._url) this._url._syncFromSearchParams();
        },
        delete: function(name, value) {
            var strName = String(name);
            if (value !== undefined) {
                var strVal = String(value);
                this._entries = this._entries.filter(function(e) { return !(e[0] === strName && e[1] === strVal); });
            } else {
                this._entries = this._entries.filter(function(e) { return e[0] !== strName; });
            }
            if (this._url) this._url._syncFromSearchParams();
        },
        get: function(name) {
            var strName = String(name);
            for (var i = 0; i < this._entries.length; i++) {
                if (this._entries[i][0] === strName) return this._entries[i][1];
            }
            return null;
        },
        getAll: function(name) {
            var strName = String(name);
            var res = [];
            for (var i = 0; i < this._entries.length; i++) {
                if (this._entries[i][0] === strName) res.push(this._entries[i][1]);
            }
            return res;
        },
        has: function(name, value) {
            var strName = String(name);
            if (value !== undefined) {
                var strVal = String(value);
                for (var i = 0; i < this._entries.length; i++) {
                    if (this._entries[i][0] === strName && this._entries[i][1] === strVal) return true;
                }
                return false;
            }
            for (var i = 0; i < this._entries.length; i++) {
                if (this._entries[i][0] === strName) return true;
            }
            return false;
        },
        set: function(name, value) {
            var strName = String(name);
            var strVal = String(value);
            var found = false;
            var newEntries = [];
            for (var i = 0; i < this._entries.length; i++) {
                if (this._entries[i][0] === strName) {
                    if (!found) {
                        newEntries.push([strName, strVal]);
                        found = true;
                    }
                } else {
                    newEntries.push(this._entries[i]);
                }
            }
            if (!found) newEntries.push([strName, strVal]);
            this._entries = newEntries;
            if (this._url) this._url._syncFromSearchParams();
        },
        sort: function() {
            this._entries.sort(function(a, b) {
                if (a[0] < b[0]) return -1;
                if (a[0] > b[0]) return 1;
                return 0;
            });
            if (this._url) this._url._syncFromSearchParams();
        },
        forEach: function(cb, thisArg) {
            for (var i = 0; i < this._entries.length; i++) {
                var e = this._entries[i];
                cb.call(thisArg, e[1], e[0], this);
            }
        },
        *keys() {
            for (var i = 0; i < this._entries.length; i++) {
                yield this._entries[i][0];
            }
        },
        *values() {
            for (var i = 0; i < this._entries.length; i++) {
                yield this._entries[i][1];
            }
        },
        *entries() {
            for (var i = 0; i < this._entries.length; i++) {
                var e = this._entries[i];
                yield [e[0], e[1]];
            }
        },
        toString: function() {
            var parts = [];
            for (var i = 0; i < this._entries.length; i++) {
                var e = this._entries[i];
                parts.push(encodeURIComponent(e[0]).replace(/%20/g, '+') + '=' + encodeURIComponent(e[1]).replace(/%20/g, '+'));
            }
            return parts.join('&');
        }
    };
    URLSearchParams.prototype[Symbol.iterator] = URLSearchParams.prototype.entries;
    URLSearchParams.prototype[Symbol.toStringTag] = 'URLSearchParams';
    Object.defineProperty(URLSearchParams.prototype, 'size', {
        get: function() { return this._entries.length; }
    });
    globalThis.URLSearchParams = URLSearchParams;

    function URL(url, base) {
        if (!url && url !== '') throw new TypeError('Invalid URL: url is required');
        var rawUrl = String(url);
        var full;
        if (base === undefined || base === null || base === '') {
            if (!/^[a-zA-Z][a-zA-Z0-9+.-]*:/.test(rawUrl)) {
                base = (typeof document !== 'undefined' && document.baseURI)
                    || (typeof location !== 'undefined' && location.href)
                    || (typeof globalThis !== 'undefined' && globalThis.location && globalThis.location.href);
            }
        }
        if (base !== undefined && base !== null && base !== '') {
            var baseStr = (typeof base === 'object' && base && base.href) ? String(base.href) : String(base);
            if (/^[a-zA-Z][a-zA-Z0-9+.-]*:/.test(rawUrl)) {
                full = rawUrl;
            } else {
                var bSi = baseStr.indexOf('://');
                if (bSi === -1) throw new TypeError('Invalid base URL: ' + baseStr);
                var bScheme = baseStr.substring(0, bSi + 3);
                var bRest = baseStr.substring(bSi + 3);
                var bSlash = bRest.indexOf('/');
                var bHost = bSlash !== -1 ? bRest.substring(0, bSlash) : bRest;
                var bPath = bSlash !== -1 ? bRest.substring(bSlash).split('?')[0].split('#')[0] : '/';
                if (rawUrl.indexOf('//') === 0) {
                    full = baseStr.substring(0, bSi + 1) + rawUrl;
                } else if (rawUrl.charAt(0) === '/') {
                    full = bScheme + bHost + rawUrl;
                } else if (rawUrl.charAt(0) === '?') {
                    full = bScheme + bHost + bPath + rawUrl;
                } else if (rawUrl.charAt(0) === '#') {
                    var bQuery = bRest.indexOf('?') !== -1 ? '?' + bRest.substring(bRest.indexOf('?') + 1).split('#')[0] : '';
                    full = bScheme + bHost + bPath + bQuery + rawUrl;
                } else {
                    var lastSlash = bPath.lastIndexOf('/');
                    var dir = lastSlash !== -1 ? bPath.substring(0, lastSlash + 1) : '/';
                    full = bScheme + bHost + dir + rawUrl;
                }
            }
        } else {
            if (!/^[a-zA-Z][a-zA-Z0-9+.-]*:/.test(rawUrl)) {
                throw new TypeError('Invalid URL: ' + rawUrl);
            }
            full = rawUrl;
        }
        
        this._searchParams = null;
        this._parse(full);
    }
    URL.prototype = {
        _parse: function(full) {
            var si = full.indexOf('://');
            if (si === -1) {
                var col = full.indexOf(':');
                if (col !== -1) {
                    this.protocol = full.substring(0, col + 1).toLowerCase();
                    this.pathname = full.substring(col + 1);
                    this.host = '';
                    this.hostname = '';
                    this.port = '';
                    this.search = '';
                    this.hash = '';
                    this.origin = 'null';
                    this.href = full;
                    return;
                }
                throw new TypeError('Invalid URL: ' + full);
            }
            this.protocol = full.substring(0, si + 1).toLowerCase();
            var rest = full.substring(si + 3);
            var slash = rest.indexOf('/');
            var qm = rest.indexOf('?');
            var hash = rest.indexOf('#');
            var firstSep = Math.min(slash === -1 ? 99999 : slash, qm === -1 ? 99999 : qm, hash === -1 ? 99999 : hash);
            var authority = firstSep < 99999 ? rest.substring(0, firstSep) : rest;
            var pathAndRest = firstSep < 99999 ? rest.substring(firstSep) : '/';
            
            this.host = authority;
            var at = authority.indexOf('@');
            var hostPort = at !== -1 ? authority.substring(at + 1) : authority;
            var colon = hostPort.lastIndexOf(':');
            if (colon !== -1 && hostPort.indexOf(']') === -1) {
                this.hostname = hostPort.substring(0, colon);
                this.port = hostPort.substring(colon + 1);
            } else {
                this.hostname = hostPort;
                this.port = '';
            }
            
            var qIdx = pathAndRest.indexOf('?');
            var hIdx = pathAndRest.indexOf('#');
            if (qIdx !== -1) {
                this.pathname = pathAndRest.substring(0, qIdx) || '/';
                if (hIdx !== -1 && hIdx > qIdx) {
                    this.search = pathAndRest.substring(qIdx, hIdx);
                    this.hash = pathAndRest.substring(hIdx);
                } else {
                    this.search = pathAndRest.substring(qIdx);
                    this.hash = '';
                }
            } else if (hIdx !== -1) {
                this.pathname = pathAndRest.substring(0, hIdx) || '/';
                this.search = '';
                this.hash = pathAndRest.substring(hIdx);
            } else {
                this.pathname = pathAndRest || '/';
                this.search = '';
                this.hash = '';
            }
            var segments = this.pathname.split('/');
            var normalized = [];
            for (var si_idx = 0; si_idx < segments.length; si_idx++) {
                var seg = segments[si_idx];
                if (seg === '' && si_idx > 0 && si_idx < segments.length - 1) continue;
                if (seg === '.') continue;
                if (seg === '..') {
                    if (normalized.length > 1) {
                        normalized.pop();
                    }
                } else {
                    normalized.push(seg);
                }
            }
            this.pathname = (normalized.join('/') || '/').replace(/[^\x00-\x7F]/g, encodeURIComponent);
            if (!this.pathname.startsWith('/')) this.pathname = '/' + this.pathname;
            if (this.search) this.search = this.search.replace(/[^\x00-\x7F]/g, encodeURIComponent);
            if (this.hash) this.hash = this.hash.replace(/[^\x00-\x7F]/g, encodeURIComponent);
            this.origin = this.protocol + '//' + this.host;
            this._updateHref();
        },
        _updateHref: function() {
            this.href = this.origin + this.pathname + this.search + this.hash;
        },
        _syncFromSearchParams: function() {
            if (!this._searchParams) return;
            var s = this._searchParams.toString();
            this.search = s.length > 0 ? '?' + s : '';
            this._updateHref();
        },
        get searchParams() {
            if (!this._searchParams) {
                this._searchParams = new URLSearchParams(this.search);
                this._searchParams._url = this;
            }
            return this._searchParams;
        },
        toJSON: function() {
            return this.href;
        },
        toString: function() {
            return this.href;
        }
    };
    URL.canParse = function(url, base) {
        try {
            new URL(url, base);
            return true;
        } catch(e) {
            return false;
        }
    };
    URL.createObjectURL = function(blob) {
        var url = 'blob:mango-' + Math.random().toString(36).substring(2);
        if (blob && typeof blob._getBytes === 'function') {
            var bytes = blob._getBytes();
            if (typeof _mangoBlobRegisterBytes === 'function') {
                _mangoBlobRegisterBytes(url, bytes, blob.type || 'application/octet-stream');
            } else if (typeof _mangoBlobRegister === 'function') {
                var str = (typeof TextDecoder !== 'undefined') ? new TextDecoder().decode(bytes) : '';
                _mangoBlobRegister(url, str);
            }
        } else if (blob && blob._bytes && typeof _mangoBlobRegisterBytes === 'function') {
            _mangoBlobRegisterBytes(url, blob._bytes, blob.type || 'application/octet-stream');
        } else if (blob && typeof blob.text === 'function') {
            try {
                blob.text().then(function(t) {
                    if (typeof _mangoBlobRegister === 'function') _mangoBlobRegister(url, t);
                });
            } catch(e) {}
        }
        return url;
    };
    URL.revokeObjectURL = function(url) {
        if (typeof _mangoBlobRevoke === 'function' && url) {
            _mangoBlobRevoke(String(url));
        }
    };
    globalThis.URL = URL;

    // ── CSS Font Loading Module Level 3 (§ 2 FontFace & FontFaceSet) ─────────
    function FontFace(family, source, descriptors) {
        if (arguments.length < 2) {
            throw new TypeError("Failed to construct 'FontFace': 2 arguments required, but only " + arguments.length + " present.");
        }
        descriptors = descriptors || {};
        this._family = String(family).trim();
        this._source = source;
        this._style = descriptors.style || 'normal';
        this._weight = descriptors.weight || 'normal';
        this._stretch = descriptors.stretch || 'normal';
        this._unicodeRange = descriptors.unicodeRange || 'U+0-10ffff';
        this._featureSettings = descriptors.featureSettings || 'normal';
        this._variationSettings = descriptors.variationSettings || 'normal';
        this._display = descriptors.display || 'auto';
        this._ascentOverride = descriptors.ascentOverride || 'normal';
        this._descentOverride = descriptors.descentOverride || 'normal';
        this._lineGapOverride = descriptors.lineGapOverride || 'normal';

        this.status = 'unloaded';
        var self = this;
        this._loadedPromise = new Promise(function(resolve) {
            self._resolveLoaded = resolve;
        });
    }

    FontFace.prototype.load = function() {
        this.status = 'loaded';
        if (this._resolveLoaded) {
            this._resolveLoaded(this);
        }
        return Promise.resolve(this);
    };

    Object.defineProperty(FontFace.prototype, 'family', {
        get: function() { return this._family; },
        set: function(v) { this._family = String(v).trim(); },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(FontFace.prototype, 'style', {
        get: function() { return this._style; },
        set: function(v) { this._style = String(v); },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(FontFace.prototype, 'weight', {
        get: function() { return this._weight; },
        set: function(v) { this._weight = String(v); },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(FontFace.prototype, 'stretch', {
        get: function() { return this._stretch; },
        set: function(v) { this._stretch = String(v); },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(FontFace.prototype, 'unicodeRange', {
        get: function() { return this._unicodeRange; },
        set: function(v) { this._unicodeRange = String(v); },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(FontFace.prototype, 'featureSettings', {
        get: function() { return this._featureSettings; },
        set: function(v) { this._featureSettings = String(v); },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(FontFace.prototype, 'variationSettings', {
        get: function() { return this._variationSettings; },
        set: function(v) { this._variationSettings = String(v); },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(FontFace.prototype, 'display', {
        get: function() { return this._display; },
        set: function(v) { this._display = String(v); },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(FontFace.prototype, 'ascentOverride', {
        get: function() { return this._ascentOverride; },
        set: function(v) { this._ascentOverride = String(v); },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(FontFace.prototype, 'descentOverride', {
        get: function() { return this._descentOverride; },
        set: function(v) { this._descentOverride = String(v); },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(FontFace.prototype, 'lineGapOverride', {
        get: function() { return this._lineGapOverride; },
        set: function(v) { this._lineGapOverride = String(v); },
        configurable: true,
        enumerable: true
    });

    Object.defineProperty(FontFace.prototype, 'loaded', {
        get: function() {
            if (this.status === 'loaded') return Promise.resolve(this);
            return this._loadedPromise;
        },
        configurable: true,
        enumerable: true
    });

    Object.defineProperty(FontFace.prototype, Symbol.toStringTag, {
        value: 'FontFace',
        configurable: true
    });

    function FontFaceSet() {
        this._fonts = new Set();
        this.status = 'loaded';
        this.onloading = null;
        this.onloadingdone = null;
        this.onloadingerror = null;
    }

    FontFaceSet.prototype.add = function(font) {
        if (!(font instanceof FontFace)) {
            throw new TypeError("Failed to execute 'add' on 'FontFaceSet': parameter 1 is not of type 'FontFace'.");
        }
        this._fonts.add(font);
        return this;
    };
    FontFaceSet.prototype.delete = function(font) {
        return this._fonts.delete(font);
    };
    FontFaceSet.prototype.clear = function() {
        this._fonts.clear();
    };
    FontFaceSet.prototype.has = function(font) {
        return this._fonts.has(font);
    };
    FontFaceSet.prototype.forEach = function(cb, thisArg) {
        var self = this;
        this._fonts.forEach(function(val) {
            cb.call(thisArg, val, val, self);
        });
    };
    FontFaceSet.prototype.entries = function() {
        return this._fonts.entries();
    };
    FontFaceSet.prototype.keys = function() {
        return this._fonts.keys();
    };
    FontFaceSet.prototype.values = function() {
        return this._fonts.values();
    };
    if (typeof Symbol !== 'undefined' && Symbol.iterator) {
        FontFaceSet.prototype[Symbol.iterator] = function() {
            return this._fonts[Symbol.iterator]();
        };
    }
    Object.defineProperty(FontFaceSet.prototype, 'size', {
        get: function() { return this._fonts.size; },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(FontFaceSet.prototype, 'ready', {
        get: function() { return Promise.resolve(this); },
        configurable: true,
        enumerable: true
    });

    FontFaceSet.prototype.check = function(font, text) {
        return true;
    };
    FontFaceSet.prototype.load = function(font, text) {
        return Promise.resolve(Array.from(this._fonts));
    };

    FontFaceSet.prototype.addEventListener = function(type, listener) {};
    FontFaceSet.prototype.removeEventListener = function(type, listener) {};
    FontFaceSet.prototype.dispatchEvent = function(evt) { return true; };

    Object.defineProperty(FontFaceSet.prototype, Symbol.toStringTag, {
        value: 'FontFaceSet',
        configurable: true
    });

    globalThis.FontFace = FontFace;
    globalThis.FontFaceSet = FontFaceSet;
    if (typeof window !== 'undefined') {
        window.FontFace = FontFace;
        window.FontFaceSet = FontFaceSet;
    }

