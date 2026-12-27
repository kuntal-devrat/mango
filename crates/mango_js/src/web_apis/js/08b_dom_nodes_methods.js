    globalThis.Element.prototype.setAttribute = function(n, v) {
        var sn = String(n);
        if (sn.length === 0 || /[\0\t\n\f\r />=]/.test(sn)) {
            var DomEx = (globalThis && globalThis.DOMException) ? globalThis.DOMException : (typeof DOMException !== 'undefined' ? DOMException : Error);
            throw new DomEx("The attribute name is invalid.", "InvalidCharacterError");
        }
        var sv = String(v);
        var doc = this.ownerDocument || (typeof document !== 'undefined' ? document : null);
        var isHtmlDoc = !doc || (!doc._isXml && doc.contentType !== 'application/xml' && doc.contentType !== 'application/xhtml+xml');
        var isHtmlNs = this.namespaceURI === 'http://www.w3.org/1999/xhtml';
        var targetName = (isHtmlDoc && isHtmlNs) ? _toAsciiLower(sn) : sn;
        var s = targetName.toLowerCase();
        if (s === 'style' || s === 'class' || s === 'id') {
            this._styleVersion = (this._styleVersion || 0) + 1;
        }
        if (s === 'class') {
            var checkFn = (typeof _checkClassChangeTransitions === 'function') ? _checkClassChangeTransitions : globalThis._checkClassChangeTransitions;
            if (checkFn) checkFn(this);
        }
        if (s === 'style') {
            this._style = null;
            if (this._style && !this._style._syncing) {
                this._style._syncing = true;
                try { this._style.cssText = sv; } finally { this._style._syncing = false; }
            }
        }
        if (s === 'id') {
            this._id = sv;
            if (sv && !(sv in globalThis)) {
                (function(targetId) {
                    try {
                        Object.defineProperty(globalThis, targetId, {
                            get: function() {
                                if (typeof document !== 'undefined' && typeof document.getElementById === 'function') {
                                    var found = document.getElementById(targetId);
                                    return found ? found : undefined;
                                }
                                return undefined;
                            },
                            configurable: true,
                            enumerable: false
                        });
                    } catch (e) {}
                })(sv);
            }
        }
        if (this.tagName && this.tagName.toLowerCase() === 'canvas') {
            if ((s === 'width' || s === 'height') && typeof _canvasResize === 'function' && this._nodeId !== undefined) {
                _canvasResize(this._nodeId, this.width, this.height);
            }
        }
        if (s.indexOf('on') === 0 && s.length > 2) {
            try {
                this[s] = new Function("event", "with (this) { " + sv + "\n}");
            } catch (e) {}
        }
        var oldVal = (typeof this.getAttribute === 'function') ? this.getAttribute(targetName) : null;
        var list = _ensureAttrList(this);
        var existing = null;
        for (var i = 0; i < list.length; i++) {
            if (list[i].name === targetName) {
                existing = list[i];
                break;
            }
        }
        if (existing) {
            existing._value = sv;
        } else {
            var attrNode = {
                name: targetName, _value: sv, specified: true, ownerElement: this, nodeName: targetName, nodeType: 2,
                namespaceURI: null, prefix: null, localName: targetName
            };
            if (globalThis.Attr) Object.setPrototypeOf(attrNode, globalThis.Attr.prototype);
            list.push(attrNode);
        }
        if (this._nodeId !== undefined && typeof _setAttribute === 'function') {
            _setAttribute(this._nodeId, targetName, sv);
        } else {
            if (!this._attributes) this._attributes = {};
            this._attributes[targetName] = sv;
        }
        if (typeof _invokeAttributeChangedCallback === 'function') {
            _invokeAttributeChangedCallback(this, targetName, oldVal, sv);
        }
        if (typeof globalThis !== 'undefined' && globalThis._reportDOMMutation) {
            globalThis._reportDOMMutation({
                type: 'attributes',
                target: this,
                attributeName: targetName,
                oldValue: oldVal
            });
        }
    };

    globalThis.Element.prototype.removeAttribute = function(n) {
        var sn = String(n);
        var doc = this.ownerDocument || (typeof document !== 'undefined' ? document : null);
        var isHtmlDoc = !doc || (!doc._isXml && doc.contentType !== 'application/xml' && doc.contentType !== 'application/xhtml+xml');
        var isHtmlNs = this.namespaceURI === 'http://www.w3.org/1999/xhtml';
        var targetName = (isHtmlDoc && isHtmlNs) ? _toAsciiLower(sn) : sn;
        var s = targetName.toLowerCase();
        if (s === 'style' || s === 'class' || s === 'id') {
            this._styleVersion = (this._styleVersion || 0) + 1;
        }
        if (s === 'class') {
            var checkFn = (typeof _checkClassChangeTransitions === 'function') ? _checkClassChangeTransitions : globalThis._checkClassChangeTransitions;
            if (checkFn) checkFn(this);
        }
        if (s === 'style') {
            this._style = null;
        }
        if (s === 'class') this._className = null;
        if (s === 'id') this._id = null;
        var oldVal = (typeof this.getAttribute === 'function') ? this.getAttribute(targetName) : null;
        var list = _ensureAttrList(this);
        for (var i = 0; i < list.length; i++) {
            if (list[i].name === targetName) {
                var removed = list.splice(i, 1)[0];
                removed.ownerElement = null;
                break;
            }
        }
        if (this._nodeId !== undefined && typeof _removeAttribute === 'function') {
            _removeAttribute(this._nodeId, targetName);
        }
        if (this._attributes) delete this._attributes[targetName];
        if (oldVal !== null && typeof _invokeAttributeChangedCallback === 'function') {
            _invokeAttributeChangedCallback(this, targetName, oldVal, null);
        }
        if (typeof globalThis !== 'undefined' && globalThis._reportDOMMutation) {
            globalThis._reportDOMMutation({
                type: 'attributes',
                target: this,
                attributeName: targetName,
                oldValue: oldVal
            });
        }
    };

    globalThis.Element.prototype.hasAttribute = function(n) {
        return this.getAttribute(n) !== null;
    };

    globalThis.Element.prototype.getAttributeNames = function() {
        var list = _ensureAttrList(this);
        return list.map(function(a) { return a.name; });
    };

    globalThis.Element.prototype.getAttributeNS = function(ns, localName) {
        var targetNs = (ns === "" || ns === undefined) ? null : (ns === null ? null : String(ns));
        var targetLocal = String(localName);
        var list = _ensureAttrList(this);
        for (var i = 0; i < list.length; i++) {
            var a = list[i];
            if (a.namespaceURI === targetNs && a.localName === targetLocal) {
                return a.value;
            }
        }
        return null;
    };

    globalThis.Element.prototype.hasAttributeNS = function(ns, localName) {
        return this.getAttributeNS(ns, localName) !== null;
    };

    globalThis.Element.prototype.setAttributeNS = function(ns, name, value) {
        if (arguments.length < 3) throw new TypeError("Failed to execute 'setAttributeNS': 3 arguments required");
        var info = (typeof _validateAndExtractNamespace === 'function')
            ? _validateAndExtractNamespace(ns, name, true)
            : {
                namespaceURI: (ns === "" || ns === undefined) ? null : (ns === null ? null : String(ns)),
                prefix: (String(name).indexOf(':') !== -1 ? String(name).split(':')[0] : null),
                localName: (String(name).indexOf(':') !== -1 ? String(name).split(':')[1] : String(name)),
                qualifiedName: String(name)
            };
        var sv = String(value);
        var list = _ensureAttrList(this);
        var existing = null;
        for (var i = 0; i < list.length; i++) {
            if (list[i].namespaceURI === info.namespaceURI && list[i].localName === info.localName) {
                existing = list[i];
                break;
            }
        }
        if (existing) {
            existing._value = sv;
        } else {
            var attrNode = {
                name: info.qualifiedName, _value: sv, specified: true, ownerElement: this, nodeName: info.qualifiedName, nodeType: 2,
                namespaceURI: info.namespaceURI, prefix: info.prefix, localName: info.localName
            };
            if (globalThis.Attr) Object.setPrototypeOf(attrNode, globalThis.Attr.prototype);
            list.push(attrNode);
        }
        // Keep the native DOM in sync even for namespaced attributes. Mango's
        // selector engine does not track attribute namespaces, and without this
        // `setAttributeNS(..., 'title', ...)` is invisible to selectors.
        var nativeName = info.namespaceURI === null ? info.qualifiedName : info.localName;
        var s = nativeName.toLowerCase();
        if (s === 'style' || s === 'class' || s === 'id') {
            this._styleVersion = (this._styleVersion || 0) + 1;
        }
        if (s === 'class') {
            var checkFn = (typeof _checkClassChangeTransitions === 'function') ? _checkClassChangeTransitions : globalThis._checkClassChangeTransitions;
            if (checkFn) checkFn(this);
        }
        if (s === 'style') {
            this._style = null;
        }
        if (this._nodeId !== undefined && typeof _setAttribute === 'function') {
            _setAttribute(this._nodeId, nativeName, sv);
        }
        if (!this._attributes) this._attributes = {};
        this._attributes[info.qualifiedName] = sv;
    };

    globalThis.Element.prototype.removeAttributeNS = function(ns, localName) {
        var targetNs = (ns === "" || ns === undefined) ? null : (ns === null ? null : String(ns));
        var targetLocal = String(localName);
        var list = _ensureAttrList(this);
        for (var i = 0; i < list.length; i++) {
            var a = list[i];
            if (a.namespaceURI === targetNs && a.localName === targetLocal) {
                var removed = list.splice(i, 1)[0];
                removed.ownerElement = null;
                var nativeName = targetNs === null ? removed.name : removed.localName;
                var s = nativeName.toLowerCase();
                if (s === 'style' || s === 'class' || s === 'id') {
                    this._styleVersion = (this._styleVersion || 0) + 1;
                }
                if (s === 'style') {
                    this._style = null;
                }
                if (this._nodeId !== undefined && typeof _removeAttribute === 'function') {
                    _removeAttribute(this._nodeId, nativeName);
                }
                if (this._attributes) delete this._attributes[removed.name];
                break;
            }
        }
    };

    globalThis.Element.prototype.toggleAttribute = function(n, f) {
        var sn = String(n);
        if (sn.length === 0 || /[\0\t\n\f\r />=]/.test(sn)) {
            var DomEx = (globalThis && globalThis.DOMException) ? globalThis.DOMException : (typeof DOMException !== 'undefined' ? DOMException : Error);
            throw new DomEx("The attribute name is invalid.", "InvalidCharacterError");
        }
        var doc = this.ownerDocument || (typeof document !== 'undefined' ? document : null);
        var isHtmlDoc = !doc || (!doc._isXml && doc.contentType !== 'application/xml' && doc.contentType !== 'application/xhtml+xml');
        var isHtmlNs = this.namespaceURI === 'http://www.w3.org/1999/xhtml';
        var targetName = (isHtmlDoc && isHtmlNs) ? _toAsciiLower(sn) : sn;
        var list = _ensureAttrList(this);
        var existingIdx = -1;
        for (var i = 0; i < list.length; i++) {
            if (list[i].name === targetName) {
                existingIdx = i;
                break;
            }
        }
        if (existingIdx !== -1) {
            if (f === true) return true;
            var removed = list.splice(existingIdx, 1)[0];
            removed.ownerElement = null;
            if (this._nodeId !== undefined && typeof _removeAttribute === 'function') {
                _removeAttribute(this._nodeId, targetName);
            }
            if (this._attributes) delete this._attributes[targetName];
            return false;
        } else {
            if (f === false) return false;
            this.setAttribute(targetName, '');
            return true;
        }
    };

    globalThis.Element.prototype.hasAttributes = function() {
        var list = _ensureAttrList(this);
        return list.length > 0;
    };

    globalThis.Element.prototype.getAttributeNode = function(name) {
        var target = String(name);
        var doc = this.ownerDocument || (typeof document !== 'undefined' ? document : null);
        var isHtmlDoc = !doc || (!doc._isXml && doc.contentType !== 'application/xml' && doc.contentType !== 'application/xhtml+xml');
        var isHtmlNs = this.namespaceURI === 'http://www.w3.org/1999/xhtml';
        var targetName = (isHtmlDoc && isHtmlNs) ? _toAsciiLower(target) : target;
        var list = _ensureAttrList(this);
        for (var i = 0; i < list.length; i++) {
            if (list[i].name === targetName) return list[i];
        }
        return null;
    };

    globalThis.Element.prototype.getAttributeNodeNS = function(ns, localName) {
        var targetNs = (ns === "" || ns === undefined) ? null : (ns === null ? null : String(ns));
        var targetLocal = String(localName);
        var list = _ensureAttrList(this);
        for (var i = 0; i < list.length; i++) {
            var a = list[i];
            if (a.namespaceURI === targetNs && a.localName === targetLocal) {
                return a;
            }
        }
        return null;
    };

    var _mapOwnerElements = new WeakMap();
    if (!globalThis.NamedNodeMap) globalThis.NamedNodeMap = function NamedNodeMap() { throw new TypeError("Illegal constructor"); };
    Object.defineProperty(NamedNodeMap.prototype, 'length', {
        get: function() {
            var el = _mapOwnerElements.get(this);
            if (!el) return 0;
            var list = _ensureAttrList(el);
            return list ? list.length : 0;
        },
        configurable: true,
        enumerable: false
    });
    NamedNodeMap.prototype.item = function(index) {
        var el = _mapOwnerElements.get(this);
        if (!el) return null;
        var list = _ensureAttrList(el);
        var idx = Number(index);
        if (isNaN(idx) || idx < 0 || idx >= list.length) return null;
        return list[idx];
    };
    NamedNodeMap.prototype.getNamedItem = function(name) {
        var el = _mapOwnerElements.get(this);
        if (!el) return null;
        var list = _ensureAttrList(el);
        var target = String(name);
        var doc = el.ownerDocument || (typeof document !== 'undefined' ? document : null);
        var isHtmlDoc = !doc || (!doc._isXml && doc.contentType !== 'application/xml' && doc.contentType !== 'application/xhtml+xml');
        var isHtmlNs = el.namespaceURI === 'http://www.w3.org/1999/xhtml';
        var lower = (isHtmlDoc && isHtmlNs) ? target.toLowerCase() : target;
        for (var i = 0; i < list.length; i++) {
            if (list[i].name === target || (isHtmlDoc && isHtmlNs && list[i].name.toLowerCase() === lower)) {
                return list[i];
            }
        }
        return null;
    };
    NamedNodeMap.prototype.getNamedItemNS = function(ns, localName) {
        var el = _mapOwnerElements.get(this);
        if (!el) return null;
        var list = _ensureAttrList(el);
        var targetNs = (ns === "" || ns === undefined) ? null : (ns === null ? null : String(ns));
        var targetLocal = String(localName);
        for (var i = 0; i < list.length; i++) {
            var aNs = list[i].namespaceURI || null;
            if (aNs === targetNs && list[i].localName === targetLocal) return list[i];
        }
        return null;
    };
    NamedNodeMap.prototype.setNamedItem = function(attr) {
        var el = _mapOwnerElements.get(this);
        if (!el) return null;
        return el.setAttributeNode(attr);
    };
    NamedNodeMap.prototype.setNamedItemNS = function(attr) {
        var el = _mapOwnerElements.get(this);
        if (!el) return null;
        return el.setAttributeNodeNS(attr);
    };
    NamedNodeMap.prototype.removeNamedItem = function(name) {
        var el = _mapOwnerElements.get(this);
        if (!el) return null;
        var a = this.getNamedItem(name);
        if (!a) {
            var DomEx = (globalThis && globalThis.DOMException) ? globalThis.DOMException : (typeof DOMException !== 'undefined' ? DOMException : Error);
            throw new DomEx("Attribute not found", "NotFoundError");
        }
        return el.removeAttributeNode(a);
    };
    NamedNodeMap.prototype.removeNamedItemNS = function(ns, localName) {
        var el = _mapOwnerElements.get(this);
        if (!el) return null;
        var a = this.getNamedItemNS(ns, localName);
        if (!a) {
            var DomEx = (globalThis && globalThis.DOMException) ? globalThis.DOMException : (typeof DOMException !== 'undefined' ? DOMException : Error);
            throw new DomEx("Attribute not found", "NotFoundError");
        }
        return el.removeAttributeNode(a);
    };
    NamedNodeMap.prototype[Symbol.iterator] = function() {
        var self = this;
        var i = 0;
        return {
            next: function() {
                var it = self.item(i++);
                if (it) return { value: it, done: false };
                return { value: undefined, done: true };
            }
        };
    };

    function _createNamedNodeMapProxy(map, element) {
        function _isHtmlInHtmlDoc() {
            if (!element) return false;
            var doc = element.ownerDocument || (typeof document !== 'undefined' ? document : null);
            var isHtmlDoc = doc && !doc._isXml && doc.contentType === 'text/html';
            var elemNs = element.namespaceURI !== undefined ? element.namespaceURI : element._namespaceURI;
            var isHtmlElem = elemNs === 'http://www.w3.org/1999/xhtml';
            return !!(isHtmlDoc && isHtmlElem);
        }

        return new Proxy(map, {
            get: function(target, prop, receiver) {
                if (typeof prop === 'symbol') return Reflect.get(target, prop, receiver);
                if (prop in NamedNodeMap.prototype || prop in Object.prototype) {
                    return Reflect.get(target, prop, target);
                }
                if (/^\d+$/.test(prop)) {
                    var idx = parseInt(prop, 10);
                    return target.item(idx);
                }
                var item = target.getNamedItem(prop);
                if (item !== null && item !== undefined) return item;
                return Reflect.get(target, prop, receiver);
            },
            has: function(target, prop) {
                if (typeof prop === 'string') {
                    if (prop in NamedNodeMap.prototype || prop in Object.prototype) return true;
                    if (/^\d+$/.test(prop)) {
                        return target.item(parseInt(prop, 10)) !== null;
                    }
                    if (_isHtmlInHtmlDoc() && /[A-Z]/.test(prop)) {
                        return false;
                    }
                    if (target.getNamedItem(prop) !== null) return true;
                }
                return Reflect.has(target, prop);
            },
            ownKeys: function(target) {
                var keys = [];
                var len = target.length;
                for (var i = 0; i < len; i++) {
                    keys.push(String(i));
                }
                var filterUpper = _isHtmlInHtmlDoc();
                for (var i = 0; i < len; i++) {
                    var it = target.item(i);
                    if (it && it.name && !keys.includes(it.name) && !(it.name in NamedNodeMap.prototype) && !(it.name in Object.prototype)) {
                        if (filterUpper && /[A-Z]/.test(it.name)) {
                            continue;
                        }
                        keys.push(it.name);
                    }
                }
                return keys;
            },
            getOwnPropertyDescriptor: function(target, prop) {
                if (typeof prop === 'string') {
                    if (prop === 'length') {
                        return Reflect.getOwnPropertyDescriptor(NamedNodeMap.prototype, 'length');
                    }
                    if (/^\d+$/.test(prop)) {
                        var it = target.item(parseInt(prop, 10));
                        if (it) {
                            return { value: it, writable: false, enumerable: true, configurable: true };
                        }
                    }
                    if (!(prop in NamedNodeMap.prototype) && !(prop in Object.prototype)) {
                        if (_isHtmlInHtmlDoc() && /[A-Z]/.test(prop)) {
                            return undefined;
                        }
                        var attr = target.getNamedItem(prop);
                        if (attr) {
                            return { value: attr, writable: false, enumerable: false, configurable: true };
                        }
                    }
                }
                return Reflect.getOwnPropertyDescriptor(target, prop);
            }
        });
    }

    if (!globalThis.Attr) {
        globalThis.Attr = function Attr() { throw new TypeError("Illegal constructor"); };
    }
    Object.defineProperties(globalThis.Attr.prototype, {
        value: {
            get: function() { return this._value !== undefined ? this._value : ''; },
            set: function(v) {
                var strVal = String(v);
                if (this.ownerElement && this.ownerElement.setAttribute) {
                    if (this.namespaceURI && this.ownerElement.setAttributeNS) {
                        this.ownerElement.setAttributeNS(this.namespaceURI, this.name, strVal);
                    } else {
                        this.ownerElement.setAttribute(this.name, strVal);
                    }
                }
                this._value = strVal;
            },
            configurable: true, enumerable: true
        },
        nodeValue: {
            get: function() { return this.value; },
            set: function(v) { this.value = v; },
            configurable: true, enumerable: true
        },
        textContent: {
            get: function() { return this.value; },
            set: function(v) { this.value = v; },
            configurable: true, enumerable: true
        }
    });
    if (!globalThis.DOMTokenList) {
        globalThis.DOMTokenList = function DOMTokenList() {
            throw new TypeError("Illegal constructor");
        };
    }
    Object.defineProperty(globalThis.Element.prototype, 'classList', {
        get: function() {
            if (!this._classList) {
                if (typeof _createClassList === 'function') {
                    this._classList = _createClassList(this._nodeId, this);
                    return this._classList;
                }
                var self = this;
                var proto = (typeof globalThis.DOMTokenList !== 'undefined') ? globalThis.DOMTokenList.prototype : Object.prototype;
                var base = Object.create(proto);
                function getTokens() {
                    var s = (typeof self.getAttribute === 'function') ? (self.getAttribute('class') || '') : (self._className || '');
                    if (!s) return [];
                    var raw = s.replace(/^[ \t\r\n\f]+|[ \t\r\n\f]+$/g, '').split(/[ \t\r\n\f]+/).filter(Boolean);
                    var res = [];
                    for (var i = 0; i < raw.length; i++) {
                        if (res.indexOf(raw[i]) === -1) res.push(raw[i]);
                    }
                    return res;
                }
                function setTokens(tokens) {
                    var s = tokens.join(' ');
                    if (typeof self.setAttribute === 'function') self.setAttribute('class', s);
                    self._className = s;
                }
                function validateToken(token) {
                    var t = String(token);
                    if (t === "") throw new (globalThis.DOMException || Error)("The token provided must not be empty.", "SyntaxError");
                    if (/[\t\n\f\r ]/.test(t)) throw new (globalThis.DOMException || Error)("The token provided contains HTML space characters, which are not valid in tokens.", "InvalidCharacterError");
                    return t;
                }
                base.item = function(index) {
                    var tokens = getTokens();
                    var i = Number(index);
                    return (isNaN(i) || i < 0 || i >= tokens.length) ? null : tokens[i];
                };
                base.contains = function(cls) {
                    var t = String(cls);
                    if (t === "" || /[\t\n\f\r ]/.test(t)) return false;
                    return getTokens().indexOf(t) !== -1;
                };
                base.add = function() {
                    var toAdd = [];
                    for (var i = 0; i < arguments.length; i++) toAdd.push(validateToken(arguments[i]));
                    var tokens = getTokens(), changed = false;
                    for (var i = 0; i < toAdd.length; i++) {
                        var t = toAdd[i];
                        if (tokens.indexOf(t) === -1) { tokens.push(t); changed = true; }
                    }
                    if (changed) setTokens(tokens);
                };
                base.remove = function() {
                    var toRemove = [];
                    for (var i = 0; i < arguments.length; i++) toRemove.push(validateToken(arguments[i]));
                    var tokens = getTokens(), changed = false;
                    for (var i = 0; i < toRemove.length; i++) {
                        var t = toRemove[i], idx = tokens.indexOf(t);
                        if (idx !== -1) { tokens.splice(idx, 1); changed = true; }
                    }
                    if (changed) setTokens(tokens);
                };
                base.toggle = function(cls, force) {
                    var token = validateToken(cls);
                    var exists = this.contains(token);
                    if (force === undefined) {
                        if (exists) { this.remove(token); return false; }
                        else { this.add(token); return true; }
                    } else if (force) {
                        if (!exists) this.add(token);
                        return true;
                    } else {
                        if (exists) this.remove(token);
                        return false;
                    }
                };
                base.replace = function(oldToken, newToken) {
                    var oldT = validateToken(oldToken);
                    var newT = validateToken(newToken);
                    var tokens = getTokens(), idx = tokens.indexOf(oldT);
                    if (idx === -1) return false;
                    tokens[idx] = newT;
                    setTokens(tokens);
                    return true;
                };
                base.supports = function() {
                    throw new TypeError("DOMTokenList has no supported tokens");
                };
                base.toString = function() {
                    return (typeof self.getAttribute === 'function') ? (self.getAttribute('class') || '') : (self._className || '');
                };
                base[Symbol.toStringTag] = 'DOMTokenList';

                self._classList = new Proxy(base, {
                    get: function(target, prop, receiver) {
                        if (prop === 'length') return getTokens().length;
                        if (prop === 'value') return base.toString();
                        if (typeof prop === 'string') {
                            var idx = Number(prop);
                            if (Number.isInteger(idx) && idx >= 0 && String(idx) === prop) {
                                var tokens = getTokens();
                                return tokens[idx];
                            }
                        }
                        if (prop in target) return target[prop];
                        return undefined;
                    },
                    set: function(target, prop, value) {
                        if (prop === 'value') {
                            if (typeof self.setAttribute === 'function') self.setAttribute('class', String(value));
                            self._className = String(value);
                            return true;
                        }
                        target[prop] = value;
                        return true;
                    },
                    has: function(target, prop) {
                        if (prop === 'length' || prop === 'value') return true;
                        if (typeof prop === 'string') {
                            var idx = Number(prop);
                            if (Number.isInteger(idx) && idx >= 0 && String(idx) === prop) {
                                return idx < getTokens().length;
                            }
                        }
                        return prop in target;
                    },
                    ownKeys: function(target) {
                        var tokens = getTokens(), keys = [];
                        for (var i = 0; i < tokens.length; i++) keys.push(String(i));
                        keys.push('length');
                        keys.push('value');
                        return keys;
                    },
                    getOwnPropertyDescriptor: function(target, prop) {
                        if (prop === 'length') return { value: getTokens().length, writable: false, enumerable: false, configurable: true };
                        if (prop === 'value') return { value: base.toString(), writable: true, enumerable: true, configurable: true };
                        if (typeof prop === 'string') {
                            var idx = Number(prop);
                            if (Number.isInteger(idx) && idx >= 0 && String(idx) === prop) {
                                var tokens = getTokens();
                                if (idx < tokens.length) return { value: tokens[idx], writable: false, enumerable: true, configurable: true };
                            }
                        }
                        return Object.getOwnPropertyDescriptor(target, prop);
                    }
                });
            }
            return this._classList;
        },
        set: function(_val) {
            // Lenient no-op setter per WebIDL [LegacyLenientSetter]
        },
        configurable: true
    });
    Object.defineProperty(globalThis.Element.prototype, 'attributes', {
        get: function() {
            if (!this._namedNodeMap) {
                var map = Object.create(globalThis.NamedNodeMap.prototype);
                _mapOwnerElements.set(map, this);
                var proxy = _createNamedNodeMapProxy(map, this);
                _mapOwnerElements.set(proxy, this);
                this._namedNodeMap = proxy;
            }
            return this._namedNodeMap;
        },
        configurable: true
    });
    globalThis.Element.prototype.querySelector        = function(s) {
        if (arguments.length === 0) throw new TypeError("Failed to execute 'querySelector': 1 argument required, but only 0 present.");
        return (typeof _defaultQuerySelector === 'function') ? _defaultQuerySelector(this, s) : null;
    };
    globalThis.Element.prototype.querySelectorAll     = function(s) {
        if (arguments.length === 0) throw new TypeError("Failed to execute 'querySelectorAll': 1 argument required, but only 0 present.");
        return (typeof _defaultQuerySelectorAll === 'function') ? _defaultQuerySelectorAll(this, s) : [];
    };
    globalThis.Element.prototype.setHTMLUnsafe      = function(html) {
        if (arguments.length === 0) throw new TypeError("Failed to execute 'setHTMLUnsafe': 1 argument required, but only 0 present.");
        this.innerHTML = String(html);
    };
    globalThis.Element.prototype.getElementsByTagName = function(t) { return (typeof _defaultGetElementsByTagName === 'function') ? _defaultGetElementsByTagName(this, t) : []; };
    globalThis.Element.prototype.getElementsByTagNameNS = function(ns, t) { return (typeof _defaultGetElementsByTagNameNS === 'function') ? _defaultGetElementsByTagNameNS(this, ns, t) : []; };
    globalThis.Element.prototype.getElementsByClassName = function(c) { return (typeof _defaultGetElementsByClassName === 'function') ? _defaultGetElementsByClassName(this, c) : []; };
    globalThis.Element.prototype.attachShadow = function(init) {
        if (!init || typeof init !== 'object') throw new TypeError("Failed to execute 'attachShadow' on 'Element': 1 argument required.");
        var mode = init.mode;
        if (mode !== 'open' && mode !== 'closed') throw new TypeError("Failed to execute 'attachShadow': Invalid shadow root mode.");
        if (this._shadowRootInstance) return this._shadowRootInstance;
        var srId = (this._nodeId !== undefined && typeof _attachShadow === 'function') ? _attachShadow(this._nodeId, mode) : null;
        var sr = (srId !== null && srId !== undefined && typeof _wrapElement === 'function')
            ? _wrapElement(srId)
            : ((typeof _createFragment === 'function' && typeof _wrapElement === 'function') ? _wrapElement(_createFragment()) : (typeof document !== 'undefined' && document.createDocumentFragment ? document.createDocumentFragment() : {}));
        if (typeof globalThis.ShadowRoot === 'function' && globalThis.ShadowRoot.prototype && !(sr instanceof globalThis.ShadowRoot)) {
            Object.setPrototypeOf(sr, globalThis.ShadowRoot.prototype);
        }
        sr.mode = mode; sr.host = this;
        this._shadowRoot = sr; this._shadowRootInstance = sr;
        Object.defineProperty(this, 'shadowRoot', { get: function() { return (mode === 'open') ? sr : null; }, configurable: true });
        if (!sr._adoptedStyleSheets) sr._adoptedStyleSheets = [];
        return sr;
    };
    globalThis.Element.prototype.getBoundingClientRect = function() {
        var r = (typeof _getElementRect === 'function' && this._nodeId !== undefined) ? _getElementRect(this._nodeId) : null;
        var x = (r && typeof r[0] === 'number') ? r[0] : 0;
        var y = (r && typeof r[1] === 'number') ? r[1] : 0;
        if (this._activeTransitions) {
            var solveFn = (typeof _solveEasing === 'function') ? _solveEasing : globalThis._solveEasing;
            if (this._activeTransitions.left) {
                var tr = this._activeTransitions.left;
                var rawFrom = parseFloat(tr.from) || 0;
                var rawTo = parseFloat(tr.to) || 0;
                var rawT = (tr.duration > 0) ? (tr.elapsed - tr.delay) / tr.duration : 1.0;
                var easedT = solveFn ? solveFn(tr.timing, rawT) : rawT;
                var curLeft = rawFrom + (rawTo - rawFrom) * easedT;
                x = x - rawTo + curLeft;
            }
            if (this._activeTransitions.top) {
                var tr = this._activeTransitions.top;
                var rawFrom = parseFloat(tr.from) || 0;
                var rawTo = parseFloat(tr.to) || 0;
                var rawT = (tr.duration > 0) ? (tr.elapsed - tr.delay) / tr.duration : 1.0;
                var easedT = solveFn ? solveFn(tr.timing, rawT) : rawT;
                var curTop = rawFrom + (rawTo - rawFrom) * easedT;
                y = y - rawTo + curTop;
            }
            if (this._activeTransitions.transform) {
                var tr = this._activeTransitions.transform;
                var rawT = (tr.duration > 0) ? (tr.elapsed - tr.delay) / tr.duration : 1.0;
                var easedT = solveFn ? solveFn(tr.timing, rawT) : rawT;
                var mA = /translateX\(\s*(-?[\d.]+)\s*px\s*\)/i.exec(tr.from || '');
                var mB = /translateX\(\s*(-?[\d.]+)\s*px\s*\)/i.exec(tr.to || '');
                var pxA = mA ? parseFloat(mA[1]) : 0;
                var pxB = mB ? parseFloat(mB[1]) : 0;
                var curTx = pxA + (pxB - pxA) * easedT;
                x += curTx;
            }
        }
        var w = (r && typeof r[2] === 'number' && r[2] > 0) ? r[2] : 0;
        var h = (r && typeof r[3] === 'number' && r[3] > 0) ? r[3] : 0;
        if (w === 0 && h === 0 && !(r && r.length >= 5 && r[4] === 1)) {
            var isNone = (this.style && (this.style.display === 'none' || this.style.display === 'None'));
            if (isNone) {
                w = 0;
                h = 0;
            } else if (this.isConnected) {
                w = (this.style && this.style.width && parseFloat(this.style.width)) || (this.children && this.children.length > 0 ? 100 : 50);
                h = (this.style && this.style.height && parseFloat(this.style.height)) || 20;
            }
        }
        if (globalThis.DOMRect) return new globalThis.DOMRect(x, y, w, h);
        return {
            x: x, y: y, left: x, top: y, width: w, height: h, right: x + w, bottom: y + h,
            toJSON: function() { return this; }
        };
    };
    globalThis.Element.prototype.getClientRects = function() {
        var r = this.getBoundingClientRect();
        if (globalThis.DOMRectList) return new globalThis.DOMRectList([r]);
        return [r];
    };
    var _matchFn = function(sel) {
        if (!this) return false;
        if (arguments.length === 0) {
            throw new TypeError("Failed to execute 'matches': 1 argument required, but only 0 present.");
        }
        if (this._nodeId !== undefined && typeof globalThis._elementMatches === 'function') {
            return Boolean(globalThis._elementMatches(this._nodeId, String(sel)));
        }
        return false;
    };

    globalThis.Element.prototype.matches               = _matchFn;
    globalThis.Element.prototype.webkitMatchesSelector = _matchFn;
    globalThis.Element.prototype.mozMatchesSelector    = _matchFn;
    globalThis.Element.prototype.msMatchesSelector     = _matchFn;
    globalThis.Element.prototype.oMatchesSelector      = _matchFn;

