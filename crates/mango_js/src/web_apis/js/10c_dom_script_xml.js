    // HTMLScriptElement prototype surface
    if (globalThis.HTMLScriptElement && globalThis.HTMLScriptElement.prototype) {
        Object.defineProperty(globalThis.HTMLScriptElement.prototype, 'src', {
            get: function() {
                var val = this.getAttribute ? this.getAttribute('src') : null;
                if (val === null || val === undefined || val === '') return '';
                try {
                    var base = (typeof document !== 'undefined' && document.baseURI) ? document.baseURI : ((globalThis.location && globalThis.location.href) ? globalThis.location.href : 'about:blank');
                    return new URL(val, base).href;
                } catch(e) {
                    return String(val);
                }
            },
            set: function(v) { if (this.setAttribute) this.setAttribute('src', String(v)); },
            configurable: true
        });
        Object.defineProperty(globalThis.HTMLScriptElement.prototype, 'type', {
            get: function() { return this.getAttribute ? (this.getAttribute('type') || '') : ''; },
            set: function(v) { if (this.setAttribute) this.setAttribute('type', String(v)); },
            configurable: true
        });
        Object.defineProperty(globalThis.HTMLScriptElement.prototype, 'async', {
            get: function() { return this.hasAttribute ? this.hasAttribute('async') : false; },
            set: function(v) {
                if (v) { if (this.setAttribute) this.setAttribute('async', ''); }
                else { if (this.removeAttribute) this.removeAttribute('async'); }
            },
            configurable: true
        });
        Object.defineProperty(globalThis.HTMLScriptElement.prototype, 'defer', {
            get: function() { return this.hasAttribute ? this.hasAttribute('defer') : false; },
            set: function(v) {
                if (v) { if (this.setAttribute) this.setAttribute('defer', ''); }
                else { if (this.removeAttribute) this.removeAttribute('defer'); }
            },
            configurable: true
        });
        Object.defineProperty(globalThis.HTMLScriptElement.prototype, 'noModule', {
            get: function() { return this.hasAttribute ? this.hasAttribute('nomodule') : false; },
            set: function(v) {
                if (v) { if (this.setAttribute) this.setAttribute('nomodule', ''); }
                else { if (this.removeAttribute) this.removeAttribute('nomodule'); }
            },
            configurable: true
        });
        Object.defineProperty(globalThis.HTMLScriptElement.prototype, 'crossOrigin', {
            get: function() { return this.getAttribute ? this.getAttribute('crossorigin') : null; },
            set: function(v) {
                if (v === null || v === undefined) { if (this.removeAttribute) this.removeAttribute('crossorigin'); }
                else if (this.setAttribute) { this.setAttribute('crossorigin', String(v)); }
            },
            configurable: true
        });
        Object.defineProperty(globalThis.HTMLScriptElement.prototype, 'text', {
            get: function() { return this.textContent || ''; },
            set: function(v) { this.textContent = String(v == null ? '' : v); },
            configurable: true
        });
    }

    globalThis.HTMLMediaElement = function() {};
    globalThis.HTMLMediaElement.prototype = Object.create(globalThis.HTMLElement.prototype);
    globalThis.HTMLMediaElement.NETWORK_EMPTY    = 0;
    globalThis.HTMLMediaElement.NETWORK_IDLE     = 1;
    globalThis.HTMLMediaElement.NETWORK_LOADING  = 2;
    globalThis.HTMLMediaElement.NETWORK_NO_SOURCE= 3;
    globalThis.HTMLMediaElement.HAVE_NOTHING     = 0;
    globalThis.HTMLMediaElement.HAVE_METADATA    = 1;
    globalThis.HTMLMediaElement.HAVE_CURRENT_DATA= 2;
    globalThis.HTMLMediaElement.HAVE_FUTURE_DATA = 3;
    globalThis.HTMLMediaElement.HAVE_ENOUGH_DATA = 4;
    Object.assign(globalThis.HTMLMediaElement.prototype, globalThis.HTMLMediaElement);
    globalThis.HTMLMediaElement.prototype.play = function() {
        this._playing = true; this._paused = false;
        if (this.setAttribute) this.setAttribute('data-mango-playing', 'true');
        var self = this;
        setTimeout(function() {
            if (self.dispatchEvent) { self.dispatchEvent({ type:'play' }); self.dispatchEvent({ type:'playing' }); }
        }, 0);
        return (typeof Promise !== 'undefined') ? Promise.resolve() : null;
    };
    globalThis.HTMLMediaElement.prototype.pause = function() {
        this._playing = false; this._paused = true;
        if (this.setAttribute) this.setAttribute('data-mango-playing', 'false');
        var self = this;
        setTimeout(function() { if (self.dispatchEvent) self.dispatchEvent({ type:'pause' }); }, 0);
    };
    globalThis.HTMLMediaElement.prototype.load = function() {
        var self = this;
        setTimeout(function() {
            if (self.dispatchEvent) {
                self.dispatchEvent({ type:'loadstart' });
                self.dispatchEvent({ type:'loadedmetadata' });
                self.dispatchEvent({ type:'canplay' });
            }
        }, 0);
    };
    globalThis.HTMLMediaElement.prototype.canPlayType = function(type) {
        if (!type) return '';
        var t = String(type).toLowerCase();
        if (t.indexOf('mp4') !== -1 || t.indexOf('webm') !== -1 || t.indexOf('ogg') !== -1 ||
            t.indexOf('audio/mpeg') !== -1 || t.indexOf('audio/mp3') !== -1 ||
            t.indexOf('audio/wav') !== -1 || t.indexOf('audio/ogg') !== -1 || t.indexOf('audio/aac') !== -1) {
            return 'probably';
        }
        return 'maybe';
    };
    Object.defineProperties(globalThis.HTMLMediaElement.prototype, {
        currentTime: {
            get: function() {
                var t = (this.getAttribute && this.getAttribute('data-mango-time')) || this._currentTime || 0;
                var num = parseFloat(t);
                return isNaN(num) ? 0 : num;
            },
            set: function(val) {
                var num = Math.max(0, parseFloat(val) || 0);
                this._currentTime = num;
                if (this.setAttribute) this.setAttribute('data-mango-time', String(num));
                if (this.dispatchEvent) this.dispatchEvent({ type: 'timeupdate' });
            },
            configurable: true
        },
        duration: {
            get: function() {
                var d = (this.getAttribute && this.getAttribute('data-mango-duration')) || this._duration || 100;
                var num = parseFloat(d);
                return isNaN(num) ? 100 : num;
            },
            configurable: true
        },
        paused: {
            get: function() {
                if (this._paused !== undefined) return this._paused;
                var p = this.getAttribute ? this.getAttribute('data-mango-playing') : null;
                if (p === 'true') return false;
                if (p === 'false') return true;
                return !this.autoplay;
            },
            configurable: true
        },
        volume: {
            get: function() { return this._volume !== undefined ? this._volume : 1.0; },
            set: function(val) {
                this._volume = Math.max(0, Math.min(1, parseFloat(val) || 0));
                if (this.dispatchEvent) this.dispatchEvent({ type: 'volumechange' });
            },
            configurable: true
        },
        muted: {
            get: function() {
                if (this._muted !== undefined) return this._muted;
                return (this.hasAttribute && this.hasAttribute('muted')) ||
                    (this.getAttribute && this.getAttribute('data-mango-muted') === 'true');
            },
            set: function(val) {
                this._muted = !!val;
                if (this.setAttribute) {
                    if (val) { this.setAttribute('muted', ''); this.setAttribute('data-mango-muted', 'true'); }
                    else { if (this.removeAttribute) this.removeAttribute('muted'); this.setAttribute('data-mango-muted', 'false'); }
                }
                if (this.dispatchEvent) this.dispatchEvent({ type: 'volumechange' });
            },
            configurable: true
        },
        playbackRate: {
            get: function() { return this._playbackRate !== undefined ? this._playbackRate : 1.0; },
            set: function(val) {
                this._playbackRate = parseFloat(val) || 1.0;
                if (this.dispatchEvent) this.dispatchEvent({ type: 'ratechange' });
            },
            configurable: true
        }
    });
    globalThis.HTMLVideoElement = function() {};
    globalThis.HTMLVideoElement.prototype = Object.create(globalThis.HTMLMediaElement.prototype);
    globalThis.HTMLAudioElement = function() {};
    globalThis.HTMLAudioElement.prototype = Object.create(globalThis.HTMLMediaElement.prototype);
    globalThis.HTMLCanvasElement = function() {};
    globalThis.HTMLCanvasElement.prototype = Object.create(globalThis.HTMLElement.prototype);
    globalThis.CanvasRenderingContext2D = function() {};
    globalThis.ImageData = function(dataOrWidth, widthOrHeight, heightOpt) {
        if (typeof dataOrWidth === 'number') {
            this.width  = Math.max(1, Math.floor(dataOrWidth));
            this.height = (typeof widthOrHeight === 'number') ? Math.max(1, Math.floor(widthOrHeight)) : 1;
            this.data   = new Uint8ClampedArray(this.width * this.height * 4);
        } else {
            this.data   = (dataOrWidth instanceof Uint8ClampedArray) ? dataOrWidth : new Uint8ClampedArray(dataOrWidth);
            this.width  = Math.max(1, Math.floor(widthOrHeight));
            this.height = heightOpt !== undefined ? Math.max(1, Math.floor(heightOpt)) : Math.floor(this.data.length / (this.width * 4));
        }
    };

    globalThis.Document = function() {
        this.nodeType = 9; this.nodeName = "#document"; this._isXml = true;
        this.contentType = "application/xml"; this._childNodes = []; this._documentElement = null;
        this.location = null; this._url = "about:blank"; this._baseURL = "about:blank";
        this.compatMode = "CSS1Compat"; this._compatMode = "CSS1Compat";
        this._characterSet = "UTF-8"; this.characterSet = "UTF-8";
        this.charset = "UTF-8"; this.inputEncoding = "UTF-8"; this.defaultView = null; this._defaultView = null;
    };
    globalThis.Document.prototype = Object.create(globalThis.Node.prototype);
    globalThis.Document.prototype.constructor = globalThis.Document;
    if (!globalThis.Document.prototype.closest) {
        Object.defineProperty(globalThis.Document.prototype, 'closest', {
            value: function(sel) {
                if (arguments.length === 0 || sel === undefined) {
                    throw new TypeError("Failed to execute 'closest': 1 argument required, but only 0 present.");
                }
                return null;
            },
            writable: true,
            configurable: true,
            enumerable: false,
        });
    }
    // Low-level CDATA node creation, shared with Text.splitText: splitting a
    // CDATA section creates one directly and is allowed even when its document
    // is HTML (where the createCDATASection() API itself must throw).
    function _makeCDATASectionNode(doc, str) {
        var s = (typeof _origCTN === 'function' && typeof _wrapElement === 'function')
            ? _wrapElement(_origCTN(str))
            : Object.create(globalThis.CDATASection ? globalThis.CDATASection.prototype : (globalThis.Text ? globalThis.Text.prototype : Object.prototype));
        if (s) {
            if (globalThis.CDATASection) Object.setPrototypeOf(s, globalThis.CDATASection.prototype);
            s._isCDATA = true;
            s._nodeType = 4;
            s.nodeType = 4;
            s._nodeName = "#cdata-section";
            s.nodeName = "#cdata-section";
            s.ownerDocument = doc;
            s._ownerDocument = doc;
            s.data = str;
            s._data = str;
        }
        return s;
    }
    globalThis._makeCDATASectionNode = _makeCDATASectionNode;

    globalThis.Document.prototype.createCDATASection = function(data) {
        var DomEx = (globalThis && globalThis.DOMException) ? globalThis.DOMException : (typeof DOMException !== 'undefined' ? DOMException : Error);
        if (!this._isXml && this.contentType === 'text/html') {
            throw new DomEx("The operation is not supported.", "NotSupportedError");
        }
        var str = String(data);
        if (str.indexOf("]]>") !== -1) {
            throw new DomEx("String contains invalid characters", "InvalidCharacterError");
        }
        return _makeCDATASectionNode(this, str);
    };
    Object.defineProperty(globalThis.Document.prototype, 'URL', {
        get: function() {
            return (this._url !== undefined) ? this._url : ((globalThis.location && globalThis.location.href) ? globalThis.location.href : 'about:blank');
        },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(globalThis.Document.prototype, 'documentURI', {
        get: function() { return this.URL; },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(globalThis.Document.prototype, 'baseURI', {
        get: function() {
            var isHtml = this.contentType === 'text/html' || this.contentType === 'application/xhtml+xml';
            var baseEl = (isHtml && typeof this.querySelector === 'function') ? this.querySelector('base[href]') : null;
            if (baseEl && typeof baseEl.getAttribute === 'function') {
                var href = baseEl.getAttribute('href');
                if (href) {
                    try {
                        return new URL(href, this.URL || 'about:blank').href;
                    } catch(e) {}
                }
            }
            if (this._baseURL !== undefined) return this._baseURL;
            return this.URL || 'about:blank';
        },
        configurable: true
    });
    Object.defineProperty(globalThis.Document.prototype, 'defaultView', {
        get: function() {
            if (this._defaultView !== undefined) return this._defaultView;
            if (typeof document !== 'undefined' && this === document && typeof window !== 'undefined') return window;
            return null;
        },
        set: function(v) { this._defaultView = v; },
        configurable: true,
        enumerable: true
    });
    var _bodyProxiedEvents = [
        "onafterprint", "onbeforeprint", "onbeforeunload", "onblur", "onerror", "onfocus",
        "onhashchange", "onload", "onmessage", "onoffline", "ononline", "onpagehide", "onpageshow",
        "onpopstate", "onresize", "onscroll", "onstorage", "onunload"
    ];
    _bodyProxiedEvents.forEach(function(evt) {
        var desc = {
            get: function() {
                var doc = this.ownerDocument || (typeof document !== 'undefined' ? document : null);
                var win = (doc && doc.defaultView) ? doc.defaultView : (typeof globalThis.window !== 'undefined' ? globalThis.window : globalThis);
                if (win && win[evt] !== undefined) {
                    return win[evt];
                }
                return null;
            },
            set: function(fn) {
                var doc = this.ownerDocument || (typeof document !== 'undefined' ? document : null);
                var win = (doc && doc.defaultView) ? doc.defaultView : (typeof globalThis.window !== 'undefined' ? globalThis.window : globalThis);
                var val = (typeof fn === 'function' || fn === null) ? fn : null;
                if (win) { win[evt] = val; }
            },
            configurable: true,
            enumerable: true
        };
        if (globalThis.HTMLBodyElement && globalThis.HTMLBodyElement.prototype) {
            Object.defineProperty(globalThis.HTMLBodyElement.prototype, evt, desc);
        }
        if (globalThis.HTMLFrameSetElement && globalThis.HTMLFrameSetElement.prototype) {
            Object.defineProperty(globalThis.HTMLFrameSetElement.prototype, evt, desc);
        }
    });
    if (globalThis.HTMLIFrameElement && globalThis.HTMLIFrameElement.prototype) {
        Object.defineProperty(globalThis.HTMLIFrameElement.prototype, 'src', {
            get: function() {
                var raw = (this.getAttributeNS ? this.getAttributeNS(null, 'src') : (this.getAttribute ? this.getAttribute('src') : '')) || '';
                if (!raw) return '';
                var base = (this.ownerDocument && this.ownerDocument.baseURI)
                    || (typeof document !== 'undefined' && document.baseURI)
                    || (typeof window !== 'undefined' && window.location && window.location.href ? window.location.href : 'about:blank');
                try { return (new URL(raw, base)).href; } catch(e) { return raw; }
            },
            set: function(val) {
                var prevRaw = this.getAttribute ? (this.getAttribute('src') || '') : '';
                var s = String(val);
                if (this.setAttribute) this.setAttribute('src', s);
                var base = (this.ownerDocument && this.ownerDocument.baseURI)
                    || (typeof window !== 'undefined' && window.location && window.location.href ? window.location.href : 'about:blank');
                var newRegKey = s;
                try { if (newRegKey && !/^[a-zA-Z]+:/.test(newRegKey)) newRegKey = new URL(newRegKey, base).href; } catch(e) {}
                var parentHref = (typeof globalThis.location !== 'undefined' && globalThis.location.href) ? globalThis.location.href : '';
                var parentOrg = (typeof globalThis._mangoOriginOfUrl === 'function') ? globalThis._mangoOriginOfUrl(parentHref) : null;
                var newOrg = (typeof globalThis._mangoOriginOfUrl === 'function') ? globalThis._mangoOriginOfUrl(newRegKey, base) : null;
                var sameOrig = !!(parentOrg && newOrg && typeof globalThis._mangoOriginsEqual === 'function' && globalThis._mangoOriginsEqual(parentOrg, newOrg));
                if (sameOrig && this._lastSubframeHtml && typeof globalThis._mangoRegisterSubframeHtml === 'function') {
                    globalThis._mangoRegisterSubframeHtml(newRegKey, this._lastSubframeHtml);
                    if (typeof globalThis._mangoRegisterSubframePolicy === 'function') {
                        globalThis._mangoRegisterSubframePolicy(newRegKey, this._lastSubframePolicy !== undefined ? this._lastSubframePolicy : null);
                    }
                } else {
                    this._lastSubframeHtml = null;
                    this._lastSubframePolicy = null;
                    if (newRegKey && typeof globalThis._mangoRegisterSubframePolicy === 'function') {
                        globalThis._mangoRegisterSubframePolicy(newRegKey, null);
                    }
                    if (newRegKey && typeof globalThis._mangoRegisterSubframeHtml === 'function') {
                        globalThis._mangoRegisterSubframeHtml(newRegKey, '<!doctype html><html><head></head><body></body></html>');
                    }
                    if (typeof globalThis._mangoMarkDomDirty === 'function') {
                        globalThis._mangoMarkDomDirty();
                    }
                    if (typeof globalThis._mangoNotifyObservers === 'function') {
                        globalThis._mangoNotifyObservers();
                    }
                }
                this._contentDocument = null;
                var self = this;
                if (self.isConnected && typeof _triggerFrameLoad === 'function') {
                    setTimeout(function() { _triggerFrameLoad(self); }, sameOrig ? 0 : 16);
                }
            },
            configurable: true,
            enumerable: true
        });
        Object.defineProperty(globalThis.HTMLIFrameElement.prototype, 'srcdoc', {
            get: function() { return this.getAttribute ? (this.getAttribute('srcdoc') || '') : ''; },
            set: function(val) {
                var s = String(val);
                if (this.setAttribute) this.setAttribute('srcdoc', s);
                this._contentDocument = null;
                var self = this;
                if (self.isConnected && typeof _triggerFrameLoad === 'function') {
                    setTimeout(function() { _triggerFrameLoad(self); }, 0);
                }
            },
            configurable: true,
            enumerable: true
        });
        Object.defineProperty(globalThis.HTMLIFrameElement.prototype, 'name', {
            get: function() { return this.getAttribute ? (this.getAttribute('name') || '') : ''; },
            set: function(val) { if (this.setAttribute) this.setAttribute('name', String(val)); },
            configurable: true,
            enumerable: true
        });
        Object.defineProperty(globalThis.HTMLIFrameElement.prototype, 'width', {
            get: function() { return this.getAttribute ? (this.getAttribute('width') || '') : ''; },
            set: function(val) { if (this.setAttribute) this.setAttribute('width', String(val)); },
            configurable: true,
            enumerable: true
        });
        Object.defineProperty(globalThis.HTMLIFrameElement.prototype, 'height', {
            get: function() { return this.getAttribute ? (this.getAttribute('height') || '') : ''; },
            set: function(val) { if (this.setAttribute) this.setAttribute('height', String(val)); },
            configurable: true,
            enumerable: true
        });
        Object.defineProperty(globalThis.HTMLIFrameElement.prototype, 'frameBorder', {
            get: function() { return this.getAttribute ? (this.getAttribute('frameborder') || '') : ''; },
            set: function(val) { if (this.setAttribute) this.setAttribute('frameborder', String(val)); },
            configurable: true,
            enumerable: true
        });
        Object.defineProperty(globalThis.HTMLIFrameElement.prototype, 'contentWindow', {
            get: function() { return (typeof _getIframeContentWindow === 'function') ? _getIframeContentWindow(this) : (this._contentWindow || null); },
            configurable: true,
            enumerable: true
        });
        Object.defineProperty(globalThis.HTMLIFrameElement.prototype, 'contentDocument', {
            get: function() { return (typeof _getIframeContentDocument === 'function') ? _getIframeContentDocument(this) : (this._contentDocument || null); },
            configurable: true,
            enumerable: true
        });
        globalThis.HTMLIFrameElement.prototype.getSVGDocument = function() {
            return this.contentDocument || null;
        };
        if (typeof globalThis._defineAttrTokenListProp === 'function') {
            globalThis._defineAttrTokenListProp(globalThis.HTMLIFrameElement.prototype, 'sandbox', 'sandbox', '_sandbox');
        }
    }
    if (globalThis.HTMLObjectElement && globalThis.HTMLObjectElement.prototype) {
        Object.defineProperty(globalThis.HTMLObjectElement.prototype, 'contentDocument', {
            get: function() { return (typeof _getIframeContentDocument === 'function') ? _getIframeContentDocument(this) : (this._contentDocument || null); },
            configurable: true,
            enumerable: true
        });
        globalThis.HTMLObjectElement.prototype.getSVGDocument = function() {
            return this.contentDocument || null;
        };
    }
    Object.defineProperty(globalThis.Document.prototype, 'scrollingElement', {
        get: function() {
            if (this.compatMode === 'BackCompat') {
                return this.body || null;
            }
            return this.documentElement || this.body || null;
        },
        configurable: true,
        enumerable: true
    });
    globalThis.Document.prototype.__shady_getRootNode = function(opts) { return this; };
    globalThis.Document.prototype.getRootNode = function(opts) { return this; };
    if (typeof document !== 'undefined') {
        try {
            Object.setPrototypeOf(document, globalThis.Document.prototype);
        } catch(e) {}
        document.__shady_getRootNode = function(opts) { return document; };
        document.getRootNode = function(opts) { return document; };
    }

    function _locateNamespacePrefix(el, ns) {
        if (!el || el.nodeType !== 1) return null;
        if (el.namespaceURI === ns && el.prefix !== null) return el.prefix;
        if (el.attributes) {
            for (var i = 0; i < el.attributes.length; i++) {
                var a = el.attributes[i];
                var aName = a.name || '';
                var aPrefix = a.prefix;
                var aLocal = a.localName;
                if ((aPrefix === 'xmlns' || aName.indexOf('xmlns:') === 0) && a.value === ns) {
                    return aPrefix === 'xmlns' ? aLocal : aName.substring(6);
                }
            }
        }
        var parent = el.parentElement;
        return parent ? _locateNamespacePrefix(parent, ns) : null;
    }

    function _locateNamespaceURI(el, prefix) {
        if (!el || el.nodeType !== 1) return null;
        var p = (prefix === "" || prefix === undefined) ? null : prefix;
        if (el.namespaceURI !== null && el.prefix === p) return el.namespaceURI;
        if (el.attributes) {
            for (var i = 0; i < el.attributes.length; i++) {
                var a = el.attributes[i];
                var aNs = a.namespaceURI;
                var aPrefix = a.prefix;
                var aLocal = a.localName;
                var aName = a.name || '';
                var isXmlns = (aNs === 'http://www.w3.org/2000/xmlns/' || aPrefix === 'xmlns' || (!aPrefix && aLocal === 'xmlns') || aName === 'xmlns' || aName.indexOf('xmlns:') === 0);
                if (isXmlns) {
                    var pref = aPrefix === 'xmlns' ? aLocal : (aName.indexOf('xmlns:') === 0 ? aName.substring(6) : null);
                    if (pref === p) {
                        return (a.value !== undefined && a.value !== null && a.value !== "") ? a.value : null;
                    }
                }
            }
        }
        var parent = el.parentElement;
        return parent ? _locateNamespaceURI(parent, p) : null;
    }

    if (globalThis.Node && globalThis.Node.prototype) {
        globalThis.Node.prototype.lookupPrefix = function(namespace) {
            if (!namespace) return null;
            var nt = this.nodeType;
            if (nt === 1) return _locateNamespacePrefix(this, namespace);
            if (nt === 9) return this.documentElement ? _locateNamespacePrefix(this.documentElement, namespace) : null;
            if (nt === 2) return this.ownerElement ? _locateNamespacePrefix(this.ownerElement, namespace) : null;
            if (nt === 10 || nt === 11) return null;
            return this.parentElement ? _locateNamespacePrefix(this.parentElement, namespace) : null;
        };

        globalThis.Node.prototype.lookupNamespaceURI = function(prefix) {
            var p = (prefix === "" || prefix === undefined) ? null : prefix;
            var nt = this.nodeType;
            if (nt === 1) {
                if (p === 'xml') return 'http://www.w3.org/XML/1998/namespace';
                if (p === 'xmlns') return 'http://www.w3.org/2000/xmlns/';
                return _locateNamespaceURI(this, p);
            }
            if (nt === 9) return this.documentElement ? this.documentElement.lookupNamespaceURI(p) : null;
            if (nt === 2) return this.ownerElement ? this.ownerElement.lookupNamespaceURI(p) : null;
            if (nt === 10 || nt === 11) return null;
            return this.parentElement ? this.parentElement.lookupNamespaceURI(p) : null;
        };

        globalThis.Node.prototype.isDefaultNamespace = function(namespace) {
            var ns = (namespace === "" || namespace === undefined) ? null : namespace;
            var defaultNS = this.lookupNamespaceURI(null);
            return defaultNS === ns;
        };
    }

    // W3C DOM Level 3 XPath & WHATWG DOM XPath evaluation interfaces
    function XPathResult() {
        this.resultType = 0;
        this.numberValue = 0;
        this.stringValue = '';
        this.booleanValue = false;
        this.singleNodeValue = null;
        this.invalidIteratorState = false;
        this.snapshotLength = 0;
        this._nodes = [];
        this._index = 0;
    }
    XPathResult.ANY_TYPE = 0;
    XPathResult.NUMBER_TYPE = 1;
    XPathResult.STRING_TYPE = 2;
    XPathResult.BOOLEAN_TYPE = 3;
    XPathResult.UNORDERED_NODE_ITERATOR_TYPE = 4;
    XPathResult.ORDERED_NODE_ITERATOR_TYPE = 5;
    XPathResult.UNORDERED_NODE_SNAPSHOT_TYPE = 6;
    XPathResult.ORDERED_NODE_SNAPSHOT_TYPE = 7;
    XPathResult.ANY_UNORDERED_NODE_TYPE = 8;
    XPathResult.FIRST_ORDERED_NODE_TYPE = 9;

    XPathResult.prototype.iterateNext = function() {
        if (this.resultType !== 4 && this.resultType !== 5 && this.resultType !== 0) {
            throw new TypeError("iterateNext called on non-iterator XPathResult");
        }
        if (this._index < this._nodes.length) {
            return this._nodes[this._index++];
        }
        return null;
    };
    XPathResult.prototype.snapshotItem = function(index) {
        if (this.resultType !== 6 && this.resultType !== 7) {
            throw new TypeError("snapshotItem called on non-snapshot XPathResult");
        }
        var i = Number(index);
        if (i >= 0 && i < this._nodes.length) {
            return this._nodes[i];
        }
        return null;
    };

    for (var k in XPathResult) {
        if (Object.prototype.hasOwnProperty.call(XPathResult, k)) {
            XPathResult.prototype[k] = XPathResult[k];
        }
    }
    globalThis.XPathResult = XPathResult;

    function _getNodeStringValue(node) {
        if (!node) return '';
        if (node.nodeType === 2) return String(node.value || '');
        if (node.nodeType === 3 || node.nodeType === 8) return String(node.nodeValue || '');
        return String(node.textContent || '');
    }

    function _evaluateSingleXPath(expr, contextNode) {
        expr = expr.trim();
        if (!expr) return [];
        var doc = contextNode.ownerDocument || (contextNode.nodeType === 9 ? contextNode : (typeof document !== 'undefined' ? document : null));

        // Predicate check [1], [last()]
        var pred = null;
        if (/\[\s*1\s*\]$/.test(expr)) {
            pred = 'first';
            expr = expr.replace(/\[\s*1\s*\]$/, '').trim();
        } else if (/\[\s*last\(\)\s*\]$/.test(expr)) {
            pred = 'last';
            expr = expr.replace(/\[\s*last\(\)\s*\]$/, '').trim();
        }

        var res = [];
        if (expr === '.') {
            res = [contextNode];
        } else if (/^id\((["'])(.*?)\1\)$/.test(expr)) {
            var m = /^id\((["'])(.*?)\1\)$/.exec(expr);
            var idStr = m[2].trim();
            var tokens = idStr.split(/\s+/);
            if (tokens.length > 200) {
                for (var t = 0; t < tokens.length; t++) {
                    if (tokens[t] && doc && typeof doc.getElementById === 'function') {
                        var el = doc.getElementById(tokens[t]);
                        if (el) res.push(el);
                    }
                }
            } else {
                for (var t = 0; t < tokens.length; t++) {
                    if (tokens[t] && doc && typeof doc.getElementById === 'function') {
                        var el = doc.getElementById(tokens[t]);
                        if (el && res.indexOf(el) === -1) res.push(el);
                    }
                }
            }
        } else if (expr === '@*') {
            if (contextNode.attributes) {
                for (var a = 0; a < contextNode.attributes.length; a++) {
                    var aObj = contextNode.attributes[a];
                    if (contextNode.getAttributeNode && aObj && aObj.name) {
                        res.push(contextNode.getAttributeNode(aObj.name));
                    } else {
                        res.push(aObj);
                    }
                }
            }
        } else if (expr.indexOf('@') === 0) {
            var aName = expr.substring(1);
            if (contextNode.getAttributeNode) {
                var attrNode = contextNode.getAttributeNode(aName);
                if (attrNode) res.push(attrNode);
            }
        } else if (expr === './*' || expr === '*') {
            if (contextNode.children) {
                for (var c = 0; c < contextNode.children.length; c++) {
                    res.push(contextNode.children[c]);
                }
            }
        } else if (expr === 'descendant-or-self::node()') {
            res.push(contextNode);
            if (contextNode.getElementsByTagName) {
                var all = contextNode.getElementsByTagName('*');
                for (var i = 0; i < all.length; i++) res.push(all[i]);
            }
        } else if (expr.indexOf('parent::') === 0 || expr.indexOf('ancestor::') === 0 ||
                   expr.indexOf('ancestor-or-self::') === 0 || expr.indexOf('following::') === 0 ||
                   expr.indexOf('preceding::') === 0) {
            if (contextNode.nodeType === 2) {
                res = [];
            } else if (expr.indexOf('parent::') === 0) {
                if (contextNode.parentNode) res.push(contextNode.parentNode);
            }
        } else if (expr.indexOf('.//') === 0 || expr.indexOf('//') === 0) {
            var tag = expr.indexOf('.//') === 0 ? expr.substring(3) : expr.substring(2);
            var root = expr.indexOf('.//') === 0 ? contextNode : (doc || contextNode);
            if (root && root.getElementsByTagName) {
                var found = root.getElementsByTagName(tag === '*' ? '*' : tag);
                for (var f = 0; f < found.length; f++) res.push(found[f]);
            }
        } else if (expr.indexOf('./') === 0) {
            var childTag = expr.substring(2);
            if (contextNode.children) {
                for (var ch = 0; ch < contextNode.children.length; ch++) {
                    var child = contextNode.children[ch];
                    if (childTag === '*' || (child.localName && child.localName.toLowerCase() === childTag.toLowerCase())) {
                        res.push(child);
                    }
                }
            }
        } else if (contextNode.children) {
            for (var ch2 = 0; ch2 < contextNode.children.length; ch2++) {
                var child2 = contextNode.children[ch2];
                if (child2.localName && child2.localName.toLowerCase() === expr.toLowerCase()) {
                    res.push(child2);
                }
            }
        }

        if (pred === 'first') {
            return res.length > 0 ? [res[0]] : [];
        } else if (pred === 'last') {
            return res.length > 0 ? [res[res.length - 1]] : [];
        }
        return res;
    }

    function _evaluateXPath(expression, contextNode, resolver, type, result) {
        var expr = String(expression).trim();
        var out = result instanceof XPathResult ? result : new XPathResult();
        var targetType = Number(type || 0);

        // Check for node-set equality comparison: `expr1 = expr2`
        var eqIndex = expr.indexOf(' = ');
        if (eqIndex !== -1) {
            var leftExpr = expr.substring(0, eqIndex).trim();
            var rightExpr = expr.substring(eqIndex + 3).trim();
            var leftRes = _evaluateXPath(leftExpr, contextNode, resolver, 7, null);
            var rightRes = _evaluateXPath(rightExpr, contextNode, resolver, 7, null);
            var isEqual = false;
            for (var l = 0; l < leftRes._nodes.length && !isEqual; l++) {
                var lVal = _getNodeStringValue(leftRes._nodes[l]);
                for (var r = 0; r < rightRes._nodes.length; r++) {
                    if (lVal === _getNodeStringValue(rightRes._nodes[r])) {
                        isEqual = true;
                        break;
                    }
                }
            }
            out.resultType = targetType || 3;
            out.booleanValue = isEqual;
            out.stringValue = String(isEqual);
            out.numberValue = isEqual ? 1 : 0;
            return out;
        }

        // Check wrappers: string(...), boolean(...), count(...), number(...)
        var isStringWrapper = /^string\((.*)\)$/.test(expr);
        var isBoolWrapper = /^boolean\((.*)\)$/.test(expr);
        var isCountWrapper = /^count\((.*)\)$/.test(expr);
        var isNumberWrapper = /^number\((.*)\)$/.test(expr);

        if (isStringWrapper || isBoolWrapper || isCountWrapper || isNumberWrapper) {
            var inner = expr.replace(/^(string|boolean|count|number)\((.*)\)$/, '$2').trim();
            var innerRes = _evaluateXPath(inner, contextNode, resolver, 7, null);
            if (isStringWrapper) {
                var sVal = innerRes._nodes.length > 0 ? _getNodeStringValue(innerRes._nodes[0]) : '';
                out.resultType = targetType || 2;
                out.stringValue = sVal;
                out.booleanValue = sVal.length > 0;
                out.numberValue = Number(sVal) || 0;
                return out;
            } else if (isBoolWrapper) {
                var bVal = innerRes._nodes.length > 0;
                out.resultType = targetType || 3;
                out.booleanValue = bVal;
                out.stringValue = String(bVal);
                out.numberValue = bVal ? 1 : 0;
                return out;
            } else {
                var nVal = innerRes._nodes.length;
                out.resultType = targetType || 1;
                out.numberValue = nVal;
                out.stringValue = String(nVal);
                out.booleanValue = nVal !== 0;
                return out;
            }
        }

        // Check for predicate on parenthesized expression: (expr)[1] or (expr)[last()]
        var unionPred = null;
        if (/^\(.*\)\s*\[\s*1\s*\]$/.test(expr)) {
            unionPred = 'first';
            expr = expr.replace(/^\((.*)\)\s*\[\s*1\s*\]$/, '$1').trim();
        } else if (/^\(.*\)\s*\[\s*last\(\)\s*\]$/.test(expr)) {
            unionPred = 'last';
            expr = expr.replace(/^\((.*)\)\s*\[\s*last\(\)\s*\]$/, '$1').trim();
        }

        // Strip outer parentheses if any: `(expr)`
        if (expr.charAt(0) === '(' && expr.charAt(expr.length - 1) === ')') {
            expr = expr.substring(1, expr.length - 1).trim();
        }

        // Split union `|`
        var unionParts = expr.split('|');
        var nodes = [];
        for (var u = 0; u < unionParts.length; u++) {
            var partNodes = _evaluateSingleXPath(unionParts[u], contextNode);
            if (nodes.length === 0) {
                nodes = partNodes;
            } else {
                for (var p = 0; p < partNodes.length; p++) {
                    if (nodes.indexOf(partNodes[p]) === -1) {
                        nodes.push(partNodes[p]);
                    }
                }
            }
        }

        if (unionPred === 'first') {
            nodes = nodes.length > 0 ? [nodes[0]] : [];
        } else if (unionPred === 'last') {
            nodes = nodes.length > 0 ? [nodes[nodes.length - 1]] : [];
        }

        out._nodes = nodes;
        out._index = 0;
        out.snapshotLength = nodes.length;
        out.singleNodeValue = nodes.length > 0 ? nodes[0] : null;

        if (targetType === 0) {
            out.resultType = 4;
        } else {
            out.resultType = targetType;
        }

        if (targetType === 1) {
            out.numberValue = nodes.length;
        } else if (targetType === 2) {
            out.stringValue = nodes.length > 0 ? _getNodeStringValue(nodes[0]) : '';
        } else if (targetType === 3) {
            out.booleanValue = nodes.length > 0;
        }

        return out;
    }

    function XPathEvaluator() {}
    XPathEvaluator.prototype.createExpression = function(expression, resolver) {
        return new XPathExpression(expression, resolver);
    };
    XPathEvaluator.prototype.createNSResolver = function(nodeResolver) {
        return function(prefix) {
            return nodeResolver ? nodeResolver.lookupNamespaceURI(prefix) : null;
        };
    };
    XPathEvaluator.prototype.evaluate = function(expression, contextNode, resolver, type, result) {
        return _evaluateXPath(expression, contextNode, resolver, type, result);
    };
    globalThis.XPathEvaluator = XPathEvaluator;

    function XPathExpression(expression, resolver) {
        this.expression = String(expression);
        this.resolver = resolver;
    }
    XPathExpression.prototype.evaluate = function(contextNode, type, result) {
        return _evaluateXPath(this.expression, contextNode, this.resolver, type, result);
    };
    globalThis.XPathExpression = XPathExpression;

    if (globalThis.Document && globalThis.Document.prototype) {
        globalThis.Document.prototype.evaluate = function(expression, contextNode, resolver, type, result) {
            return _evaluateXPath(expression, contextNode || this, resolver, type, result);
        };
        globalThis.Document.prototype.createExpression = XPathEvaluator.prototype.createExpression;
        globalThis.Document.prototype.createNSResolver = XPathEvaluator.prototype.createNSResolver;
    }
