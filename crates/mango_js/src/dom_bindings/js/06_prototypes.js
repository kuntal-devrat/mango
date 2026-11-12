    if (typeof globalThis !== 'undefined') {
        if (typeof globalThis.DOMTokenList === 'undefined') {
            globalThis.DOMTokenList = function DOMTokenList() {
                throw new TypeError("Illegal constructor");
            };
        }

        function _hasSurrogate(str) {
            if (!str) return false;
            for (var i = 0; i < str.length; i++) {
                var code = str.charCodeAt(i);
                if (code >= 0xD800 && code <= 0xDFFF) return true;
            }
            return false;
        }

        function _hasSurrogateEscape(sel) {
            return /\\0*[dD][89a-fA-F][0-9a-fA-F]{2}/.test(sel);
        }

        function _defaultQuerySelector(node, sel) {
            if (!node) return null;
            if (arguments.length < 2) {
                throw new TypeError("Failed to execute 'querySelector': 1 argument required, but only 0 present.");
            }
            var s = String(sel);
            if (s === ':target' && !node.isConnected && node.nodeType !== 9) {
                return null;
            }
            var scopeId = node._nodeId !== undefined ? node._nodeId : (node === (typeof document !== 'undefined' ? document : null) ? 0 : null);
            if (scopeId !== null && typeof _querySelector === 'function') {
                var id = _querySelector(scopeId, s);
                if (id !== null) {
                    var el = _wrapElement(id);
                    if (el && _hasSurrogateEscape(s)) {
                        var elId = (el.id !== undefined && el.id !== null) ? String(el.id) : (el._id || '');
                        if (_hasSurrogate(elId)) return null;
                    }
                    return el;
                }
                return null;
            }
            if (typeof _querySelector === 'function') {
                _querySelector(0, s);
            }
            var found = null;
            function _search(n) {
                if (found) return;
                var kids = n.childNodes || n.children || [];
                if (n.nodeType === 9 && (!kids || kids.length === 0) && n.documentElement) {
                    kids = [n.documentElement];
                }
                for (var i = 0; i < kids.length; i++) {
                    var k = kids[i];
                    if (k && k.nodeType === 1) {
                        if (typeof k.matches === 'function' ? k.matches(s) : false) {
                            found = k;
                            return;
                        }
                        _search(k);
                        if (found) return;
                    }
                }
            }
            _search(node);
            return found;
        }

        function _defaultQuerySelectorAll(node, sel) {
            if (!node) return _createNodeList(function() { return []; });
            if (arguments.length < 2) {
                throw new TypeError("Failed to execute 'querySelectorAll': 1 argument required, but only 0 present.");
            }
            var s = String(sel);
            if (s === ':target' && !node.isConnected && node.nodeType !== 9) {
                return _createNodeList(function() { return []; });
            }
            var scopeId = node._nodeId !== undefined ? node._nodeId : (node === (typeof document !== 'undefined' ? document : null) ? 0 : null);
            var list = [];
            if (scopeId !== null && typeof _querySelectorAll === 'function') {
                var ids = _querySelectorAll(scopeId, s) || [];
                var checkSurrogate = _hasSurrogateEscape(s);
                for (var i = 0; i < ids.length; i++) {
                    var el = _wrapElement(ids[i]);
                    if (el && checkSurrogate) {
                        var elId = (el.id !== undefined && el.id !== null) ? String(el.id) : (el._id || '');
                        if (_hasSurrogate(elId)) continue;
                    }
                    if (el) list.push(el);
                }
                return _createNodeList(function() { return list; });
            }
            if (typeof _querySelectorAll === 'function') {
                _querySelectorAll(0, s);
            }
            function _searchAll(n) {
                var kids = n.childNodes || n.children || [];
                if (n.nodeType === 9 && (!kids || kids.length === 0) && n.documentElement) {
                    kids = [n.documentElement];
                }
                for (var i = 0; i < kids.length; i++) {
                    var k = kids[i];
                    if (k && k.nodeType === 1) {
                        if (typeof k.matches === 'function' ? k.matches(s) : false) {
                            list.push(k);
                        }
                        _searchAll(k);
                    }
                }
            }
            _searchAll(node);
            return _createNodeList(function() { return list; });
        }

        function _defaultGetElementsByTagName(node, tag) {
            if (!node) return _createHTMLCollection(function() { return []; });
            var t = String(tag);
            var isWild = (t === '*');
            var doc = (node.nodeType === 9) ? node : (node.ownerDocument || (typeof document !== 'undefined' ? document : null));
            var isHtmlDoc = !doc || (!doc._isXml && doc.contentType !== 'application/xml' && doc.contentType !== 'application/xhtml+xml');
            var tLower = (typeof _toAsciiLower === 'function') ? _toAsciiLower(t) : t.toLowerCase();

            return _createHTMLCollection(function() {
                var list = [];
                function _searchTag(n) {
                    var kids = n.childNodes || n.children || [];
                    if (n.nodeType === 9 && (!kids || kids.length === 0) && n.documentElement) {
                        kids = [n.documentElement];
                    }
                    for (var i = 0; i < kids.length; i++) {
                        var k = kids[i];
                        if (k && k.nodeType === 1) {
                            if (isWild) {
                                list.push(k);
                            } else {
                                var kNs = (k.namespaceURI !== undefined) ? k.namespaceURI : (k._namespaceURI !== undefined ? k._namespaceURI : 'http://www.w3.org/1999/xhtml');
                                var isHtmlNs = (kNs === 'http://www.w3.org/1999/xhtml');
                                var matched = false;
                                if (isHtmlNs && isHtmlDoc) {
                                    var loc = k.localName || k._localName || '';
                                    var hasAsciiUpper = false;
                                    for (var c = 0; c < loc.length; c++) {
                                        var code = loc.charCodeAt(c);
                                        if (code >= 65 && code <= 90) { hasAsciiUpper = true; break; }
                                    }
                                    if (!hasAsciiUpper) {
                                        var kTag = k.tagName || k._tagName || '';
                                        var kTagLower = (typeof _toAsciiLower === 'function') ? _toAsciiLower(kTag) : kTag.toLowerCase();
                                        if (kTagLower === tLower) matched = true;
                                    }
                                } else {
                                    var exactTag = k.tagName || k._tagName || '';
                                    if (exactTag === t) matched = true;
                                }
                                if (matched) list.push(k);
                            }
                            _searchTag(k);
                        }
                    }
                }
                _searchTag(node);
                return list;
            });
        }

        function _defaultGetElementsByClassName(node, cls) {
            if (!node) return _createHTMLCollection(function() { return []; });
            var raw = String(cls).replace(/^[ \t\r\n\f]+|[ \t\r\n\f]+$/g, '');
            var classes = raw ? raw.split(/[ \t\r\n\f]+/).filter(Boolean) : [];
            return _createHTMLCollection(function() {
                if (classes.length === 0) return [];
                var doc = node.ownerDocument || (node.nodeType === 9 ? node : (typeof document !== 'undefined' ? document : null));
                var isQuirks = doc && (doc.compatMode === 'BackCompat' || doc._compatMode === 'BackCompat');
                function _asciiLower(s) {
                    return String(s).replace(/[A-Z]/g, function(ch) { return String.fromCharCode(ch.charCodeAt(0) + 32); });
                }
                var lowerClasses = isQuirks ? classes.map(_asciiLower) : null;
                var list = [];
                function _searchCls(n) {
                    var kids = n.childNodes || n.children || [];
                    if (n.nodeType === 9 && (!kids || kids.length === 0) && n.documentElement) {
                        kids = [n.documentElement];
                    }
                    for (var i = 0; i < kids.length; i++) {
                        var k = kids[i];
                        if (k && k.nodeType === 1) {
                            var hasAll = true;
                            if (isQuirks) {
                                var rawClass = (typeof k.getAttribute === 'function' ? k.getAttribute('class') : (k.className || '')) || '';
                                var kClasses = rawClass ? rawClass.split(/[ \t\r\n\f]+/).filter(Boolean).map(_asciiLower) : [];
                                for (var c = 0; c < lowerClasses.length; c++) {
                                    if (kClasses.indexOf(lowerClasses[c]) === -1) { hasAll = false; break; }
                                }
                            } else {
                                for (var c = 0; c < classes.length; c++) {
                                    if (!k.classList || !k.classList.contains(classes[c])) { hasAll = false; break; }
                                }
                            }
                            if (hasAll) list.push(k);
                            _searchCls(k);
                        }
                    }
                }
                _searchCls(node);
                return list;
            });
        }
        function _defaultGetElementsByTagNameNS(node, namespace, localName) {
            if (!node) return _createHTMLCollection(function() { return []; });
            var ns = (namespace === "" || namespace === undefined) ? null : (namespace === null ? null : String(namespace));
            var loc = String(localName);
            var anyNs = (ns === '*');
            var anyLoc = (loc === '*');
            return _createHTMLCollection(function() {
                var list = [];
                function _searchNS(n) {
                    var kids = n.childNodes || n.children || [];
                    if (n.nodeType === 9 && (!kids || kids.length === 0) && n.documentElement) {
                        kids = [n.documentElement];
                    }
                    for (var i = 0; i < kids.length; i++) {
                        var k = kids[i];
                        if (k && k.nodeType === 1) {
                            var kNs = k.namespaceURI !== undefined ? k.namespaceURI : (k._namespaceURI !== undefined ? k._namespaceURI : null);
                            var kLoc = k.localName !== undefined ? k.localName : (k._localName !== undefined ? k._localName : null);
                            var nsMatch = anyNs || (kNs === ns);
                            var locMatch = anyLoc || (kLoc === loc);
                            if (nsMatch && locMatch) list.push(k);
                            _searchNS(k);
                        }
                    }
                }
                _searchNS(node);
                return list;
            });
        }

        try {
            globalThis._defaultGetElementsByTagName = _defaultGetElementsByTagName;
            globalThis._defaultGetElementsByTagNameNS = _defaultGetElementsByTagNameNS;
            globalThis._defaultGetElementsByClassName = _defaultGetElementsByClassName;
            globalThis._defaultQuerySelector = _defaultQuerySelector;
            globalThis._defaultQuerySelectorAll = _defaultQuerySelectorAll;
        } catch (e) {}

        function _htmlUppercasedQualifiedName(el) {
            if (!el) return '';
            var prefix = el._prefix !== undefined ? el._prefix : (el.prefix || null);
            var local = el._localName !== undefined ? el._localName : null;
            if (!local && el._nodeId !== undefined && typeof _getLocalName === 'function') {
                local = _getLocalName(el._nodeId);
            }
            if (!local && el._nodeId !== undefined && typeof _getTagName === 'function') {
                local = _getTagName(el._nodeId);
            }
            var qname = el._qualifiedName || (prefix ? (prefix + ':' + (local || '')) : (local || ''));
            if (!qname && el._tagName) {
                qname = el._tagName;
            }
            var ns = el.namespaceURI !== undefined ? el.namespaceURI : el._namespaceURI;
            var doc = el.ownerDocument || el._ownerDocument || (typeof document !== 'undefined' ? document : null);
            var isHtmlDoc = false;
            if (doc) {
                if (doc.type === 'html') isHtmlDoc = true;
                else if (doc.type === 'xml' || doc._isXml) isHtmlDoc = false;
                else if (doc.contentType === 'text/html') isHtmlDoc = true;
                else if (doc.contentType === 'application/xhtml+xml' || doc.contentType === 'application/xml' || doc.contentType === 'text/xml' || doc.contentType === 'image/svg+xml') isHtmlDoc = false;
                else isHtmlDoc = true;
            }
            var isHtmlNs = (ns === 'http://www.w3.org/1999/xhtml');
            if (isHtmlDoc && isHtmlNs) {
                return (typeof _toAsciiUpper === 'function') ? _toAsciiUpper(qname) : qname.toUpperCase();
            }
            return qname;
        }
        try { globalThis._htmlUppercasedQualifiedName = _htmlUppercasedQualifiedName; } catch (e) {}

        function _bindElementPrototype(proto) {
            if (!proto) return;
            Object.defineProperty(proto, 'tagName', {
                get: function() {
                    return _htmlUppercasedQualifiedName(this);
                },
                configurable: true,
                enumerable: true
            });
            Object.defineProperty(proto, 'nodeName', {
                get: function() {
                    return _htmlUppercasedQualifiedName(this);
                },
                configurable: true,
                enumerable: true
            });
            Object.defineProperty(proto, 'classList', {
                get: function() {
                    if (!this._classList) this._classList = _createClassList(this._nodeId, this);
                    return this._classList;
                },
                set: function(_val) {
                    // Lenient no-op setter per WebIDL [LegacyLenientSetter]
                },
                configurable: true
            });
            Object.defineProperty(proto, 'style', {
                get: function() {
                    if (!this._style) this._style = (typeof _createStyleObject === 'function') ? _createStyleObject(this._nodeId, this) : {};
                    return this._style;
                },
                set: function(val) {
                    if (typeof val === 'string') {
                        if (typeof this.setAttribute === 'function') this.setAttribute('style', val);
                        this._style = (typeof _createStyleObject === 'function') ? _createStyleObject(this._nodeId, this) : {};
                    }
                },
                configurable: true,
                enumerable: true
            });
            proto.querySelector = function(s) {
                if (arguments.length === 0) {
                    throw new TypeError("Failed to execute 'querySelector': 1 argument required, but only 0 present.");
                }
                return _defaultQuerySelector(this, s);
            };
            proto.querySelectorAll = function(s) {
                if (arguments.length === 0) {
                    throw new TypeError("Failed to execute 'querySelectorAll': 1 argument required, but only 0 present.");
                }
                return _defaultQuerySelectorAll(this, s);
            };
            proto.matches = function(s) {
                if (arguments.length === 0) {
                    throw new TypeError("Failed to execute 'matches': 1 argument required, but only 0 present.");
                }
                var selStr = String(s);
                if (_hasSurrogateEscape(selStr)) {
                    var elId = (this.id !== undefined && this.id !== null) ? String(this.id) : (this._id || '');
                    if (_hasSurrogate(elId)) return false;
                }
                if (selStr === ':target') {
                    if (!this.isConnected) return false;
                    if (this.getAttribute && this.getAttribute('data-mango-target') === 'true') return true;
                    var curDoc = this.ownerDocument || (typeof document !== 'undefined' ? document : null);
                    var hash = (curDoc && curDoc._targetId) || '';
                    if (!hash) {
                        var loc = (curDoc && curDoc.defaultView && curDoc.defaultView.location) || (curDoc && curDoc.location) || (typeof location !== 'undefined' ? location : null);
                        hash = (loc && loc.hash) ? loc.hash.replace(/^#/, '') : '';
                    }
                    if (!hash && curDoc && curDoc.URL) {
                        var hIdx = curDoc.URL.indexOf('#');
                        if (hIdx !== -1) hash = curDoc.URL.substring(hIdx + 1);
                    }
                    var myId = (this.id !== undefined && this.id !== null && this.id !== '') ? String(this.id) : (this.getAttribute ? this.getAttribute('id') : null);
                    if (hash && myId === hash) return true;
                    return false;
                }
                if (this._nodeId !== undefined && typeof _elementMatches === 'function') {
                    return Boolean(_elementMatches(this._nodeId, selStr));
                }
                if (typeof _elementMatches === 'function') {
                    _elementMatches(0, selStr);
                }
                var tag = (this.localName || this.tagName || '').toLowerCase();
                if (selStr === '*' || selStr.toLowerCase() === tag) return true;
                if (selStr.charAt(0) === '#') {
                    var expId = selStr.substring(1);
                    return (this.id === expId || (this.getAttribute && this.getAttribute('id') === expId));
                }
                if (selStr.charAt(0) === '.') {
                    var expCls = selStr.substring(1);
                    return this.classList ? this.classList.contains(expCls) : (this.className || '').split(/\s+/).indexOf(expCls) !== -1;
                }
                return false;
            };
            proto.webkitMatchesSelector = proto.matches;
            proto.mozMatchesSelector = proto.matches;
            proto.msMatchesSelector = proto.matches;
            proto.oMatchesSelector = proto.matches;
            proto.closest = function(sel) {
                if (arguments.length === 0 || sel === undefined) {
                    throw new TypeError("Failed to execute 'closest': 1 argument required, but only 0 present.");
                }
                if (this._nodeId !== undefined && typeof _elementClosest === 'function') {
                    var id = _elementClosest(this._nodeId, String(sel));
                    return id !== null ? _wrapElement(id) : null;
                }
                return null;
            };
            if (typeof globalThis._moveBefore === 'function') {
                proto.moveBefore = globalThis._moveBefore;
            }
            Object.defineProperty(proto, 'polymerController', {
                get: function() { return this._polymerController; },
                set: function(val) {
                    this._polymerController = val;
                },
                configurable: true,
                enumerable: true
            });
            proto.getElementsByTagName = function(t) { return _defaultGetElementsByTagName(this, t); };
            proto.getElementsByTagNameNS = function(ns, t) { return _defaultGetElementsByTagNameNS(this, ns, t); };
            proto.getElementsByClassName = function(c) { return _defaultGetElementsByClassName(this, c); };
            if (!proto.getPlayer) {
                proto.getPlayer = function() {
                    return this.playerElement || this.ytdPlayer || (globalThis._dummyPlayer || null);
                };
            }
            if (!proto.getPlayerPromise) {
                proto.getPlayerPromise = function() {
                    var p = (typeof this.getPlayer === 'function') ? this.getPlayer() : null;
                    return (p && typeof p.getPlayerPromise === 'function')
                        ? p.getPlayerPromise()
                        : (globalThis._dummyPlayerPromise || Promise.resolve(p));
                };
            }
            if (!proto.getMainAppPlayerPromise) {
                proto.getMainAppPlayerPromise = function() {
                    var p = (typeof this.getPlayer === 'function') ? this.getPlayer() : null;
                    return (p && typeof p.getMainAppPlayerPromise === 'function')
                        ? p.getMainAppPlayerPromise()
                        : (globalThis._dummyPlayerPromise || Promise.resolve(p));
                };
            }
            if (!proto.preparePlayer) {
                proto.preparePlayer = function() {};
            }
        }
        globalThis._bindElementPrototype = _bindElementPrototype;

        if (globalThis.Element && globalThis.Element.prototype) {
            _bindElementPrototype(globalThis.Element.prototype);
            if (typeof Symbol !== 'undefined' && Symbol.unscopables) {
                var _unscopables = Object.create(null);
                _unscopables.before = true;
                _unscopables.after = true;
                _unscopables.replaceWith = true;
                _unscopables.remove = true;
                _unscopables.prepend = true;
                _unscopables.append = true;
                Object.defineProperty(globalThis.Element.prototype, Symbol.unscopables, {
                    value: _unscopables,
                    writable: true,
                    configurable: true
                });
            }
        }
        if (typeof Symbol !== 'undefined' && Symbol.unscopables) {
            if (globalThis.Document && globalThis.Document.prototype) {
                var _docUnscopables = Object.create(null);
                _docUnscopables.prepend = true;
                _docUnscopables.append = true;
                Object.defineProperty(globalThis.Document.prototype, Symbol.unscopables, {
                    value: _docUnscopables,
                    writable: true,
                    configurable: true
                });
                if (typeof document !== 'undefined') {
                    try {
                        Object.defineProperty(document, Symbol.unscopables, {
                            value: _docUnscopables,
                            writable: true,
                            configurable: true
                        });
                    } catch (e) {}
                }
            }
            if (globalThis.DocumentFragment && globalThis.DocumentFragment.prototype) {
                var _fragUnscopables = Object.create(null);
                _fragUnscopables.prepend = true;
                _fragUnscopables.append = true;
                Object.defineProperty(globalThis.DocumentFragment.prototype, Symbol.unscopables, {
                    value: _fragUnscopables,
                    writable: true,
                    configurable: true
                });
            }
        }
        if (globalThis.HTMLElement && globalThis.HTMLElement.prototype) {
            _bindElementPrototype(globalThis.HTMLElement.prototype);
        }
        if (globalThis.SVGElement && globalThis.SVGElement.prototype) {
            _bindElementPrototype(globalThis.SVGElement.prototype);
        }
        if (globalThis.HTMLTemplateElement && globalThis.HTMLTemplateElement.prototype) {
            Object.defineProperty(globalThis.HTMLTemplateElement.prototype, 'content', {
                get: function() {
                    if (this._nodeId !== undefined && typeof _getTemplateContent === 'function') {
                        var fragId = _getTemplateContent(this._nodeId);
                        if (fragId !== null && fragId !== undefined) {
                            return _wrapElement(fragId);
                        }
                    }
                    return this._content || (this._content = document.createDocumentFragment());
                },
                configurable: true
            });
        }
        if (globalThis.DocumentFragment && globalThis.DocumentFragment.prototype) {
            globalThis.DocumentFragment.prototype.querySelector = function(s) {
                if (arguments.length === 0) throw new TypeError("Failed to execute 'querySelector': 1 argument required, but only 0 present.");
                return _defaultQuerySelector(this, s);
            };
            globalThis.DocumentFragment.prototype.querySelectorAll = function(s) {
                if (arguments.length === 0) throw new TypeError("Failed to execute 'querySelectorAll': 1 argument required, but only 0 present.");
                return _defaultQuerySelectorAll(this, s);
            };
            globalThis.DocumentFragment.prototype.getElementsByTagName = function(t) { return _defaultGetElementsByTagName(this, t); };
            globalThis.DocumentFragment.prototype.getElementsByTagNameNS = function(ns, t) { return _defaultGetElementsByTagNameNS(this, ns, t); };
            globalThis.DocumentFragment.prototype.getElementsByClassName = function(c) { return _defaultGetElementsByClassName(this, c); };
            globalThis.DocumentFragment.prototype.getElementById = function(id) {
                if (arguments.length === 0) return null;
                var sid = String(id);
                if (sid === "") return null;
                function findId(n) {
                    if (!n) return null;
                    if (n.nodeType === 1 && ((n.getAttribute && n.getAttribute('id')) || n.id) === sid) return n;
                    var kids = n.childNodes || n._childNodes || [];
                    for (var k = 0; k < kids.length; k++) { var found = findId(kids[k]); if (found) return found; }
                    return null;
                }
                return findId(this);
            };
        }

        function _getImageDimension(img, dim) {
            if (!img) return 0;
            if (img.style && img.style[dim]) {
                var v = parseFloat(img.style[dim]);
                if (!isNaN(v)) return Math.round(v);
            }
            var doc = null;
            var cur = img;
            while (cur) {
                if (cur.nodeType === 9) { doc = cur; break; }
                if (cur._ownerDocument && cur._ownerDocument !== (typeof document !== 'undefined' ? document : null)) {
                    doc = cur._ownerDocument;
                    break;
                }
                cur = cur.parentNode || cur._parentNode;
            }
            if (!doc) doc = img.ownerDocument || (typeof document !== 'undefined' ? document : null);
            if (doc) {
                var sheets = doc.styleSheets || [];
                var matched = null;
                for (var s = 0; s < sheets.length; s++) {
                    var sheet = sheets[s];
                    var rules = sheet ? (sheet.cssRules || sheet.rules || []) : [];
                    for (var r = 0; r < rules.length; r++) {
                        var rule = rules[r];
                        if (rule && rule.selectorText && rule.selectorText.indexOf('img') !== -1) {
                            if (rule.style) {
                                var valStr = (typeof rule.style.getPropertyValue === 'function' ? rule.style.getPropertyValue(dim) : null)
                                    || (rule.style._props ? rule.style._props[dim] : null)
                                    || rule.style[dim];
                                if (valStr) {
                                    var rv = parseFloat(valStr);
                                    if (!isNaN(rv)) matched = Math.round(rv);
                                }
                            }
                        }
                    }
                }
                if (matched !== null) return matched;
            }
            var attr = img.getAttribute ? img.getAttribute(dim) : null;
            if (attr !== null && attr !== '') {
                var av = parseInt(attr, 10);
                if (!isNaN(av)) return av;
            }
            if (dim === 'height' && typeof img.naturalHeight === 'number' && img.naturalHeight > 0) return img.naturalHeight;
            if (dim === 'width' && typeof img.naturalWidth === 'number' && img.naturalWidth > 0) return img.naturalWidth;
            return 0;
        }
        globalThis._getImageDimension = _getImageDimension;
    }

