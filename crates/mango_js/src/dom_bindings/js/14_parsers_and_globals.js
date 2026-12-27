    (function() {
        function XMLSerializer() {}
        XMLSerializer.prototype.serializeToString = function(node) {
            if (!node) return "";
            if (node.nodeType === 3) {
                var val = (node.nodeValue !== null && node.nodeValue !== undefined) ? String(node.nodeValue) : (node.textContent || "");
                return val.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
            }
            if (node.nodeType === 8) {
                return "<!--" + (node.nodeValue || "") + "-->";
            }
            if (node.nodeType === 11) {
                var s = "";
                if (node.childNodes) {
                    for (var i = 0; i < node.childNodes.length; i++) {
                        s += this.serializeToString(node.childNodes[i]);
                    }
                }
                return s;
            }
            if (node.nodeType === 9) {
                return (node.documentElement ? this.serializeToString(node.documentElement) : "");
            }
            if (node.nodeType === 1) {
                var tag = (node.tagName || node.nodeName || "").toLowerCase();
                var res = "<" + tag;
                if (node.attributes) {
                    for (var j = 0; j < node.attributes.length; j++) {
                        var attr = node.attributes[j];
                        if (attr && attr.name) {
                            var attrVal = String(attr.value || "").replace(/&/g, "&amp;").replace(/"/g, "&quot;");
                            res += " " + attr.name + '="' + attrVal + '"';
                        }
                    }
                }
                var voidTags = /^(area|base|br|col|embed|hr|img|input|link|meta|param|source|track|wbr)$/i;
                if (voidTags.test(tag) && (!node.childNodes || node.childNodes.length === 0)) {
                    return res + ">";
                }
                res += ">";
                if (node.childNodes && node.childNodes.length > 0) {
                    for (var k = 0; k < node.childNodes.length; k++) {
                        res += this.serializeToString(node.childNodes[k]);
                    }
                } else if (node.innerHTML !== undefined && node.innerHTML !== "") {
                    res += node.innerHTML;
                }
                res += "</" + tag + ">";
                return res;
            }
            if (node.outerHTML !== undefined) {
                return node.outerHTML;
            }
            return "";
        };
        Object.defineProperty(globalThis, 'XMLSerializer', {
            value: XMLSerializer,
            writable: true,
            enumerable: false,
            configurable: true
        });
    })();

    (function() {
        function DOMParser() {}
        DOMParser.prototype.parseFromString = function(str, type) {
            var t = String(type || 'text/html').toLowerCase();
            if (t === 'text/xml' || t === 'application/xml' || t === 'application/xhtml+xml' || t === 'image/svg+xml') {
                var doc = document.implementation.createDocument(null, "");
                doc._contentType = t;
                doc.contentType = t;
                doc._isXml = true;
                if (typeof _parseXmlToDoc === 'function') {
                    return _parseXmlToDoc(String(str), doc, t === 'application/xhtml+xml');
                }
                return doc;
            }
            var doc = document.implementation.createHTMLDocument("");
            doc._url = document.URL;
            doc._baseURL = document.baseURI;
            if (typeof _resetDocumentWithHtml === 'function') {
                _resetDocumentWithHtml(doc, String(str));
            } else if (doc && doc.body) {
                doc.body.innerHTML = String(str);
            }
            if (typeof _canonicalCharset === 'function') {
                var m = /<meta\s+[^>]*?charset\s*=\s*["']?([^"'\s>/]+)/i.exec(str);
                if (!m) m = /<meta\s+[^>]*?content\s*=\s*["'][^"']*?charset\s*=\s*([^"'\s;>]+)/i.exec(str);
                if (m && m[1]) {
                    var canon = _canonicalCharset(m[1]);
                    if (canon) {
                        doc._characterSet = canon;
                        doc.characterSet = canon;
                    }
                }
            }
            return doc;
        };
        Object.defineProperty(globalThis, 'DOMParser', {
            value: DOMParser,
            writable: true,
            enumerable: false,
            configurable: true
        });
        function _parseHTMLUnsafe(html) {
            if (arguments.length === 0) throw new TypeError("Failed to execute 'parseHTMLUnsafe' on 'Document': 1 argument required, but only 0 present.");
            return new DOMParser().parseFromString(String(html), 'text/html');
        }
        globalThis.__mangoParseHTMLUnsafe = _parseHTMLUnsafe;
        if (typeof globalThis.Document === 'function') {
            globalThis.Document.parseHTMLUnsafe = _parseHTMLUnsafe;
        }
        if (typeof document !== 'undefined' && document && typeof document.constructor === 'function' && document.constructor !== Object && document.constructor !== globalThis.Document) {
            document.constructor.parseHTMLUnsafe = _parseHTMLUnsafe;
        }
    })();

    document.createRange = function() {
        var r = new Range();
        r._startContainer = this;
        r._startOffset = 0;
        r._endContainer = this;
        r._endOffset = 0;
        r.commonAncestorContainer = this;
        if (typeof _updateRangeRoot === 'function') _updateRangeRoot(r);
        return r;
    };
    document.getSelection = function() {
        if (!document._selection) {
            document._selection = new Selection();
        }
        return document._selection;
    };
    if (typeof window !== 'undefined') {
        window.getSelection = function() {
            return document.getSelection();
        };
    }
    document.createComment = function(text) {
        return _wrapElement(_origCC(arguments.length === 0 ? '' : String(text)));
    };
    var _createEventTable = {
        "beforeunloadevent": function() { return globalThis.BeforeUnloadEvent; },
        "compositionevent": function() { return globalThis.CompositionEvent; },
        "customevent": function() { return globalThis.CustomEvent; },
        "devicemotionevent": function() { return globalThis.DeviceMotionEvent; },
        "deviceorientationevent": function() { return globalThis.DeviceOrientationEvent; },
        "dragevent": function() { return globalThis.DragEvent; },
        "event": function() { return globalThis.Event; },
        "events": function() { return globalThis.Event; },
        "focusevent": function() { return globalThis.FocusEvent; },
        "hashchangeevent": function() { return globalThis.HashChangeEvent; },
        "htmlevents": function() { return globalThis.Event; },
        "keyboardevent": function() { return globalThis.KeyboardEvent; },
        "messageevent": function() { return globalThis.MessageEvent; },
        "mouseevent": function() { return globalThis.MouseEvent; },
        "mouseevents": function() { return globalThis.MouseEvent; },
        "storageevent": function() { return globalThis.StorageEvent; },
        "svgevents": function() { return globalThis.Event; },
        "textevent": function() { return globalThis.TextEvent; },
        "touchevent": function() { return (typeof globalThis.TouchEvent === 'function' ? globalThis.TouchEvent : null); },
        "uievent": function() { return globalThis.UIEvent; },
        "uievents": function() { return globalThis.UIEvent; }
    };
    function _domCreateEvent(type) {
        var lower = String(type || "").toLowerCase();
        var getter = Object.prototype.hasOwnProperty.call(_createEventTable, lower) ? _createEventTable[lower] : null;
        var ctor = getter ? getter() : null;
        if (!ctor) {
            var DomEx = (typeof globalThis !== 'undefined' && globalThis.DOMException) || (typeof DOMException !== 'undefined' ? DOMException : Error);
            throw new DomEx("The provided event type ('" + type + "') is not supported.", "NotSupportedError");
        }
        var evt = new ctor("");
        evt._isTrusted = false;
        evt._initialized = false;
        return evt;
    }
    document.createEvent = _domCreateEvent;
    if (globalThis.Document && globalThis.Document.prototype) {
        globalThis.Document.prototype.createEvent = _domCreateEvent;
    }
    document.importNode = function(node, deep) {
        if (!node) return null;
        if (node.nodeType === 9 || (node.nodeType === 11 && node.host)) {
            var DomEx = (globalThis && globalThis.DOMException) ? globalThis.DOMException : (typeof DOMException !== 'undefined' ? DOMException : Error);
            throw new DomEx("Document or ShadowRoot nodes cannot be imported.", "NotSupportedError");
        }
        var cloned = (node.cloneNode) ? node.cloneNode(deep) : node;
        if (cloned) {
            if (typeof _adoptSubtree === 'function') {
                _adoptSubtree(cloned, this);
            } else {
                cloned._ownerDocument = this; cloned.ownerDocument = this;
            }
        }
        if (cloned && typeof globalThis !== 'undefined' && globalThis._upgradeTree) {
            globalThis._upgradeTree(cloned, null, null);
        }
        return cloned;
    };
    if (globalThis.Document && globalThis.Document.prototype) {
        globalThis.Document.prototype.importNode = document.importNode;
    }
    document.adoptNode = function(node) {
        return (typeof _adoptNodeInternal === 'function') ? _adoptNodeInternal(this, node) : node;
    };
    document.defaultView = globalThis;
    document.hasFocus = function() { return true; };



    // (DOMImplementation, createDocument & XML/NS element creation modularized in 14b_dom_implementation.js)

    function _docCreateAttribute(localName) {
        if (arguments.length < 1) throw new TypeError("Failed to execute 'createAttribute': 1 argument required");
        var name = String(localName);
        if (name.length === 0 || /[\0\t\n\f\r />=]/.test(name)) {
            var DomEx = (globalThis && globalThis.DOMException) ? globalThis.DOMException : (typeof DOMException !== 'undefined' ? DOMException : Error);
            throw new DomEx("The attribute name is invalid.", "InvalidCharacterError");
        }
        var isHtml = !(this && (this.contentType === 'application/xml' || this.contentType === 'application/xhtml+xml' || this.contentType === 'image/svg+xml' || this._isXml));
        var finalName = isHtml ? (typeof _toAsciiLower === 'function' ? _toAsciiLower(name) : name.toLowerCase()) : name;
        var attr = Object.create(globalThis.Attr.prototype);
        attr.nodeType = 2;
        attr.name = finalName;
        attr.localName = finalName;
        attr.nodeName = finalName;
        attr._value = "";
        attr.value = "";
        attr.nodeValue = "";
        attr.textContent = "";
        attr.specified = true;
        attr.ownerElement = null;
        attr.namespaceURI = null;
        attr.prefix = null;
        attr.ownerDocument = this;
        return attr;
    }

    function _docCreateAttributeNS(namespace, qualifiedName) {
        if (arguments.length < 2) throw new TypeError("Failed to execute 'createAttributeNS': 2 arguments required");
        var info = _validateAndExtractNamespace(namespace, qualifiedName, true);
        var attr = Object.create(globalThis.Attr.prototype);
        attr.nodeType = 2;
        attr.name = info.qualifiedName;
        attr.localName = info.localName;
        attr.nodeName = info.qualifiedName;
        attr._value = "";
        attr.value = "";
        attr.nodeValue = "";
        attr.textContent = "";
        attr.specified = true;
        attr.ownerElement = null;
        attr.namespaceURI = info.namespaceURI;
        attr.prefix = info.prefix;
        attr.ownerDocument = this;
        return attr;
    }

    document.createAttribute = _docCreateAttribute;
    document.createAttributeNS = _docCreateAttributeNS;
    globalThis._docCreateAttribute = _docCreateAttribute;
    globalThis._docCreateAttributeNS = _docCreateAttributeNS;
    document.createElementNS = function(ns, tag) { return _createElementNS(document, ns, tag); };
    if (globalThis.Document && globalThis.Document.prototype) {
        globalThis.Document.prototype.createAttribute = _docCreateAttribute;
        globalThis.Document.prototype.createAttributeNS = _docCreateAttributeNS;
        globalThis.Document.prototype.createElementNS = function(ns, tag) {
            return _createElementNS(this, ns, tag);
        };
        globalThis.Document.prototype.createElement = function(tag) {
            var isXmlDoc = this._isXml || (this.contentType && this.contentType !== 'text/html' && this.contentType !== 'application/xhtml+xml');
            if (isXmlDoc) return _createElementXML(this, tag);
            var el = (typeof document !== 'undefined' && document.createElement) ? document.createElement(tag) : (typeof _origCE === 'function' ? _wrapElement(_origCE(tag)) : null);
            if (el) {
                el._ownerDocument = this; el.ownerDocument = this;
                var realm = this._creationRealm || this.defaultView || null;
                if (realm && realm !== globalThis && realm !== globalThis.window) {
                    el._creationRealm = realm;
                    if (typeof globalThis._setNodeCreationRealm === 'function') globalThis._setNodeCreationRealm(el._nodeId, realm);
                    if (typeof globalThis._ensureWrapperPrototype === 'function') {
                        try { Object.setPrototypeOf(el, Object.prototype); globalThis._ensureWrapperPrototype(el); } catch(e) {}
                    }
                }
            }
            return el;
        };
    }

    if (globalThis.Element && globalThis.Element.prototype) {
        globalThis.Element.prototype.getAttributeNode = function(name) {
            var val = this.getAttribute(name);
            if (val === null) return null;
            var doc = this.ownerDocument || (typeof document !== 'undefined' ? document : null);
            var attr = (doc && typeof doc.createAttribute === 'function') ? doc.createAttribute(name) : ((typeof document !== 'undefined' && document.createAttribute) ? document.createAttribute(name) : { name: name, value: val, nodeType: 2 });
            attr.value = val;
            attr.ownerElement = this;
            attr.ownerDocument = doc;
            attr._ownerDocument = doc;
            return attr;
        };
        globalThis.Element.prototype.getAttributeNodeNS = function(ns, localName) {
            var targetNs = (ns === "" || ns === undefined) ? null : (ns === null ? null : String(ns));
            var targetLocal = String(localName);
            var attrs = this.attributes;
            if (attrs) {
                for (var i = 0; i < attrs.length; i++) {
                    var a = attrs[i];
                    if (a && a.namespaceURI === targetNs && a.localName === targetLocal) {
                        return a;
                    }
                }
            }
            return null;
        };
        globalThis.Element.prototype.setAttributeNode = function(attr) {
            if (!attr || attr.nodeType !== 2) throw new TypeError("parameter 1 is not of type 'Attr'");
            var old = this.getAttributeNode(attr.name);
            this.setAttribute(attr.name, attr.value);
            attr.ownerElement = this;
            return old;
        };
        globalThis.Element.prototype.setAttributeNodeNS = function(attr) {
            if (!attr || attr.nodeType !== 2) throw new TypeError("parameter 1 is not of type 'Attr'");
            var old = this.getAttributeNodeNS(attr.namespaceURI, attr.localName);
            if (this.setAttributeNS) {
                this.setAttributeNS(attr.namespaceURI, attr.name, attr.value);
            } else {
                this.setAttribute(attr.name, attr.value);
            }
            attr.ownerElement = this;
            return old;
        };
        globalThis.Element.prototype.removeAttributeNode = function(attr) {
            if (!attr || attr.nodeType !== 2) throw new TypeError("parameter 1 is not of type 'Attr'");
            if (attr.ownerElement !== this) {
                var err = typeof DOMException !== 'undefined' ? new DOMException("The attribute is not associated with this element", "NotFoundError") : new Error("NotFoundError");
                throw err;
            }
            this.removeAttribute(attr.name);
            attr.ownerElement = null;
            return attr;
        };
    }

    // body, head, documentElement are defined on Document.prototype (in 11_document.js)
    if (globalThis.Document && globalThis.Document.prototype) {
        Object.defineProperty(globalThis.Document.prototype, 'title', {
            get: function() {
                var titles = this.getElementsByTagName ? this.getElementsByTagName('title') : [];
                if (titles && titles.length > 0) {
                    return titles[0].textContent || "";
                }
                if (this === document && this.querySelector) {
                    var t = this.querySelector('title');
                    if (t) return t.textContent || "";
                }
                return this._title || "";
            },
            set: function(val) {
                var strVal = String(val != null ? val : "");
                var titles = this.getElementsByTagName ? this.getElementsByTagName('title') : [];
                if (titles && titles.length > 0) {
                    titles[0].textContent = strVal;
                } else {
                    var head = this.head || (this.getElementsByTagName ? this.getElementsByTagName('head')[0] : null);
                    if (head && this.createElement) {
                        var titleEl = (this.createElementNS && this.documentElement && this.documentElement.namespaceURI)
                            ? this.createElementNS(this.documentElement.namespaceURI, 'title')
                            : this.createElement('title');
                        titleEl.textContent = strVal;
                        head.appendChild(titleEl);
                    }
                }
                this._title = strVal;
            },
            configurable: true,
            enumerable: true
        });
    } else {
        Object.defineProperty(document, 'title', {
            get: function() {
                var titles = document.getElementsByTagName ? document.getElementsByTagName('title') : [];
                if (titles && titles.length > 0) return titles[0].textContent || "";
                var t = document.querySelector('title');
                return t ? t.textContent : (this._title || "");
            },
            set: function(val) {
                var strVal = String(val != null ? val : "");
                var titles = document.getElementsByTagName ? document.getElementsByTagName('title') : [];
                if (titles && titles.length > 0) {
                    titles[0].textContent = strVal;
                } else {
                    var head = document.head || document.querySelector('head');
                    if (head && document.createElement) {
                        var titleEl = document.createElement('title');
                        titleEl.textContent = strVal;
                        head.appendChild(titleEl);
                    }
                }
                this._title = strVal;
            },
            configurable: true,
            enumerable: true
        });
    }
    var _currentScriptNode = null;
    globalThis.__setCurrentScript = function(nodeOrId) {
        _currentScriptNode = (nodeOrId && typeof nodeOrId === 'number') ? _wrapElement(nodeOrId) : (nodeOrId || null);
        if (_currentScriptNode) {
            _currentScriptNode._alreadyStarted = true;
            _currentScriptNode._parserInserted = true;
        }
    };
    globalThis.__setCurrentScriptUrl = function(url) {
        if (!url) {
            _currentScriptNode = null;
            return;
        }
        if (typeof document !== 'undefined' && document.querySelectorAll) {
            var scripts = document.querySelectorAll('script');
            for (var i = 0; i < scripts.length; i++) {
                var s = scripts[i];
                if (s.src === url || (s.getAttribute && s.getAttribute('src') === url)) {
                    _currentScriptNode = s;
                    s._alreadyStarted = true;
                    s._parserInserted = true;
                    return;
                }
            }
        }
        var fallback = (typeof document !== 'undefined' && document.createElement) ? document.createElement('script') : {};
        if (fallback.setAttribute) fallback.setAttribute('src', url);
        fallback.src = url;
        _currentScriptNode = fallback;
    };
    Object.defineProperty(document, 'currentScript', {
        get: function() { return _currentScriptNode; },
        configurable: true
    });
    Object.defineProperty(document, 'baseURI', {
        get: function() {
            var baseEl = (document.contentType === 'text/html' || document.contentType === 'application/xhtml+xml')
                ? document.querySelector('base[href]') : null;
            if (baseEl) {
                var href = baseEl.getAttribute('href');
                if (href) {
                    try {
                        return new URL(href, (globalThis.location && globalThis.location.href) ? globalThis.location.href : 'about:blank').href;
                    } catch(e) {}
                }
            }
            if (document._baseURL !== undefined) return document._baseURL;
            return (globalThis.location && globalThis.location.href) ? globalThis.location.href : 'about:blank';
        },
        configurable: true
    });

    // ── FontFace & FontFaceSet (CSS Font Loading Level 3) ────────────────────
    if (typeof globalThis.FontFace !== 'function') {
        function FontFace(family, source, descriptors) {
            if (arguments.length < 2) {
                throw new TypeError("Failed to construct 'FontFace': 2 arguments required.");
            }
            descriptors = descriptors || {};
            this.family = String(family || '').trim();
            this._source = source;
            this.style = descriptors.style || 'normal';
            this.weight = descriptors.weight || 'normal';
            this.stretch = descriptors.stretch || 'normal';
            this.unicodeRange = descriptors.unicodeRange || 'U+0-10ffff';
            this.featureSettings = descriptors.featureSettings || 'normal';
            this.variationSettings = descriptors.variationSettings || 'normal';
            this.display = descriptors.display || 'auto';
            this.ascentOverride = descriptors.ascentOverride || 'normal';
            this.descentOverride = descriptors.descentOverride || 'normal';
            this.lineGapOverride = descriptors.lineGapOverride || 'normal';
            this.status = 'unloaded';
            var self = this;
            this._loadedPromise = new Promise(function(resolve) { self._resolveLoaded = resolve; });
        }
        FontFace.prototype.load = function() {
            this.status = 'loaded';
            if (this._resolveLoaded) this._resolveLoaded(this);
            return Promise.resolve(this);
        };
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
        globalThis.FontFace = FontFace;
        if (typeof window !== 'undefined') window.FontFace = FontFace;
    }

    function FontFaceSet() {
        this._fonts = new Set();
        this.status = 'loaded';
        this.onloading = null;
        this.onloadingdone = null;
        this.onloadingerror = null;
    }
    FontFaceSet.prototype.add = function(font) {
        if (!(font instanceof globalThis.FontFace)) {
            throw new TypeError("Parameter 1 is not of type 'FontFace'.");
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
    FontFaceSet.prototype._getAllFonts = function() {
        var list = Array.from(this._fonts);
        if (typeof document !== 'undefined' && document.styleSheets) {
            for (var i = 0; i < document.styleSheets.length; i++) {
                var s = document.styleSheets[i];
                if (s && s.ownerNode && !s.ownerNode.isConnected && s.ownerNode.parentNode === null) {
                    continue; // Skip detached stylesheets
                }
                if (s && s.cssRules) {
                    for (var j = 0; j < s.cssRules.length; j++) {
                        var r = s.cssRules[j];
                        if (r && (r.type === 5 || (r.constructor && r.constructor.name === 'CSSFontFaceRule'))) {
                            if (!r._fontFace) {
                                var fam = (r.style && r.style.fontFamily) || (r.style && r.style.getPropertyValue && r.style.getPropertyValue('font-family')) || '';
                                fam = fam.replace(/^["']|["']$/g, '');
                                var src = (r.style && r.style.getPropertyValue && r.style.getPropertyValue('src')) || '';
                                r._fontFace = new globalThis.FontFace(fam, src, {
                                    style: (r.style && r.style.fontStyle) || 'normal',
                                    weight: (r.style && r.style.fontWeight) || 'normal'
                                });
                                r._fontFace.status = 'loaded';
                                r._fontFace._isCssConnected = true;
                                r._fontFace._rule = r;
                            }
                            if (list.indexOf(r._fontFace) === -1) {
                                list.push(r._fontFace);
                            }
                        }
                    }
                }
            }
        }
        return list;
    };
    FontFaceSet.prototype.has = function(font) {
        if (this._fonts.has(font)) return true;
        var all = this._getAllFonts();
        return all.indexOf(font) !== -1;
    };
    FontFaceSet.prototype.keys = function() {
        return this._getAllFonts().values();
    };
    FontFaceSet.prototype.values = function() {
        return this._getAllFonts().values();
    };
    FontFaceSet.prototype.entries = function() {
        var all = this._getAllFonts();
        return all.map(function(f) { return [f, f]; }).values();
    };
    if (typeof Symbol !== 'undefined' && Symbol.iterator) {
        FontFaceSet.prototype[Symbol.iterator] = function() {
            return this.values();
        };
    }
    Object.defineProperty(FontFaceSet.prototype, 'size', {
        get: function() { return this._getAllFonts().length; },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(FontFaceSet.prototype, 'ready', {
        get: function() { return Promise.resolve(this); },
        configurable: true,
        enumerable: true
    });
    FontFaceSet.prototype.check = function() { return true; };
    FontFaceSet.prototype.load = function() { return Promise.resolve(this._getAllFonts()); };
    FontFaceSet.prototype.addEventListener = function() {};
    FontFaceSet.prototype.removeEventListener = function() {};
    FontFaceSet.prototype.dispatchEvent = function() { return true; };
    Object.defineProperty(FontFaceSet.prototype, Symbol.toStringTag, {
        value: 'FontFaceSet',
        configurable: true
    });
    globalThis.FontFaceSet = FontFaceSet;
    if (typeof window !== 'undefined') window.FontFaceSet = FontFaceSet;

    var _docFonts = new FontFaceSet();
    document.fonts = _docFonts;
    if (globalThis.Document && globalThis.Document.prototype) {
        Object.defineProperty(globalThis.Document.prototype, 'fonts', {
            get: function() { return (this === document) ? _docFonts : (this._fonts || _docFonts); },
            configurable: true,
            enumerable: true
        });
    }

    var _docAdopted = [];
    globalThis._syncAdoptedTarget = function(target) {
        if (!target) return;
        var sheets = (target === document) ? _docAdopted : (target._adoptedStyleSheets || []);
        var texts = [];
        for (var i = 0; i < sheets.length; i++) {
            var s = sheets[i];
            var txt = (typeof s._serialize === 'function') ? s._serialize() : (s._lastParsedText || '');
            texts.push(txt);
        }
        var nid = (target === document) ? 0 : (target._nodeId || 0);
        if (typeof _mangoSetAdoptedStylesheets === 'function') {
            _mangoSetAdoptedStylesheets(nid, texts);
        }
    };

    globalThis._setAdoptedForTarget = function(target, sheets) {
        if (!Array.isArray(sheets)) throw new TypeError("adoptedStyleSheets must be an Array");
        for (var i = 0; i < sheets.length; i++) {
            if (!(sheets[i] instanceof globalThis.CSSStyleSheet)) {
                throw new TypeError("Items in adoptedStyleSheets must be CSSStyleSheet instances");
            }
        }
        var oldSheets = (target === document) ? _docAdopted : (target._adoptedStyleSheets || []);
        for (var i = 0; i < oldSheets.length; i++) {
            if (oldSheets[i] && oldSheets[i]._adopters) {
                var idx = oldSheets[i]._adopters.indexOf(target);
                if (idx !== -1) oldSheets[i]._adopters.splice(idx, 1);
            }
        }
        var copy = sheets.slice();
        for (var i = 0; i < copy.length; i++) {
            if (!copy[i]._adopters) copy[i]._adopters = [];
            if (copy[i]._adopters.indexOf(target) === -1) copy[i]._adopters.push(target);
        }
        if (target === document) {
            _docAdopted = copy;
            document._adoptedStyleSheets = copy;
        } else {
            target._adoptedStyleSheets = copy;
        }
        globalThis._syncAdoptedTarget(target);
    };

    Object.defineProperty(document, 'adoptedStyleSheets', {
        get: function() { return _docAdopted; },
        set: function(sheets) {
            globalThis._setAdoptedForTarget(document, sheets);
        },
        configurable: true,
        enumerable: true
    });

    document._nodeId = 0;
    document.nodeType = 9;
    document.nodeName = '#document';
    if (typeof globalThis !== 'undefined' && globalThis.Document && globalThis.Document.prototype) {
        Object.defineProperty(globalThis.Document.prototype, 'adoptedStyleSheets', {
            get: function() { return this === document ? _docAdopted : (this._adoptedStyleSheets || []); },
            set: function(sheets) {
                globalThis._setAdoptedForTarget(this, sheets);
            },
            configurable: true,
            enumerable: true
        });
        try { Object.setPrototypeOf(document, globalThis.Document.prototype); } catch(e) {}
    }
    globalThis._createStyleObject = _createStyleObject; globalThis._addDOMEventListener = _addDOMEventListener;
    globalThis._reportException = _reportException;
    globalThis._removeDOMEventListener = _removeDOMEventListener; globalThis._dispatchDOMEvent = _dispatchDOMEvent;
    globalThis._createElementXML = _createElementXML; globalThis._createElementNS = _createElementNS;
    globalThis._dispatchInternalEvent = function(nodeId, type, dict) {
        dict = dict || {};
        var target;
        if (dict.pointerId !== undefined && globalThis._pointerCaptures) {
            var captured = globalThis._pointerCaptures.get(Number(dict.pointerId));
            if (captured && captured.isConnected) {
                target = captured;
            }
        }
        if (!target) {
            if (nodeId === -1 || nodeId === 'window') {
                target = (typeof globalThis !== 'undefined' && globalThis.window) ? globalThis.window : document;
            } else if (nodeId === null || nodeId === undefined || nodeId === 0) {
                if (dict.eventType === 'keyboard' || type === 'keydown' || type === 'keyup' || type === 'keypress') {
                    target = (typeof document !== 'undefined' && (document.activeElement || document.body || document.documentElement)) || document;
                } else if (dict.eventType === 'mouse' || dict.eventType === 'pointer' || type === 'click' || type === 'mousedown' || type === 'mouseup' || type === 'pointerdown' || type === 'pointerup') {
                    if (dict.clientX !== undefined && dict.clientY !== undefined && typeof document !== 'undefined' && document.elementFromPoint) {
                        try { target = document.elementFromPoint(dict.clientX, dict.clientY); } catch(e) {}
                    }
                    if (!target) {
                        target = (typeof document !== 'undefined' && (document.body || document.documentElement)) || document;
                    }
                } else {
                    target = document;
                }
            } else if (nodeId === 'document') {
                target = document;
            } else {
                target = _wrapElement(nodeId);
            }
        }
        if (dict.eventType === 'mouse' || dict.eventType === 'pointer' || type === 'click' || type === 'mousedown' || type === 'mouseup' || type === 'pointerdown' || type === 'pointerup') {
            if (target === document) {
                target = (typeof document !== 'undefined' && (document.body || document.documentElement)) || document;
            }
        }
        if (!target) target = document;

        // Auto-focus interactive elements on mousedown / pointerdown
        if (type === 'mousedown' || type === 'pointerdown') {
            var focusCandidate = target;
            var fGuard = 0;
            while (focusCandidate && focusCandidate !== document && focusCandidate !== document.body && fGuard++ < 32) {
                var fTag = (focusCandidate.tagName || '').toLowerCase();
                var isFocusable = (fTag === 'button' || fTag === 'input' || fTag === 'select' || fTag === 'textarea' || (fTag === 'a' && focusCandidate.href) || (focusCandidate.hasAttribute && focusCandidate.hasAttribute('tabindex')));
                if (isFocusable) {
                    if (typeof focusCandidate.focus === 'function' && !focusCandidate.disabled) {
                        try { focusCandidate.focus(); } catch(e) {}
                    }
                    break;
                }
                focusCandidate = focusCandidate.parentElement || focusCandidate.parentNode;
            }
        }

        if (dict.composed === undefined) {
            var isComposedType = (dict.eventType === 'pointer' || dict.eventType === 'mouse' || dict.eventType === 'keyboard' || dict.eventType === 'focus' || dict.eventType === 'input' || type === 'click' || type.startsWith('pointer') || type.startsWith('mouse') || type.startsWith('key'));
            if (isComposedType) {
                dict.composed = true;
            }
        }

        var ctor = (typeof globalThis.Event === 'function') ? globalThis.Event : function(t, d) {
            this.type = t;
            this.bubbles = !!(d && d.bubbles);
            this.cancelable = !!(d && d.cancelable);
        };
        if ((dict.eventType === 'pointer' || (typeof type === 'string' && type.startsWith('pointer'))) && typeof globalThis.PointerEvent === 'function') {
            ctor = globalThis.PointerEvent;
        } else if (dict.eventType === 'mouse' && typeof globalThis.MouseEvent === 'function') {
            ctor = globalThis.MouseEvent;
        } else if (dict.eventType === 'keyboard' && typeof globalThis.KeyboardEvent === 'function') {
            ctor = globalThis.KeyboardEvent;
        } else if (dict.eventType === 'focus' && typeof globalThis.FocusEvent === 'function') {
            ctor = globalThis.FocusEvent;
        } else if (dict.eventType === 'input' && typeof globalThis.InputEvent === 'function') {
            ctor = globalThis.InputEvent;
        } else if (dict.eventType === 'custom' && typeof globalThis.CustomEvent === 'function') {
            ctor = globalThis.CustomEvent;
        } else if (dict.eventType === 'wheel' && typeof globalThis.WheelEvent === 'function') {
            ctor = globalThis.WheelEvent;
        } else if (dict.eventType === 'touch' && typeof globalThis.TouchEvent === 'function') {
            ctor = globalThis.TouchEvent;
        } else if (dict.eventType === 'ui' && typeof globalThis.UIEvent === 'function') {
            ctor = globalThis.UIEvent;
        } else if (dict.eventType === 'submit' && typeof globalThis.SubmitEvent === 'function') {
            ctor = globalThis.SubmitEvent;
        }
        var evt = new ctor(type, dict);
        evt._isTrusted = true;
        return _dispatchDOMEvent(target, evt);
    };
