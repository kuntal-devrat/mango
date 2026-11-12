    function _setupHyperlinkUtils(proto) {
        function _getURL(el) {
            var raw = el.getAttribute ? (el.getAttribute('href') || '') : (el._href || '');
            var base = (el && el.ownerDocument && el.ownerDocument.baseURI) || ((typeof window !== 'undefined' && window.location && window.location.href) ? window.location.href : 'about:blank');
            try {
                return new URL(raw, base);
            } catch(e) {
                return { href: raw, pathname: raw.charAt(0) === '/' ? raw : '/' + raw, search: '', hash: '', host: '', hostname: '', port: '', protocol: 'https:', origin: '' };
            }
        }

        Object.defineProperties(proto, {
            href: {
                get: function() { return _getURL(this).href; },
                set: function(v) { if (this.setAttribute) this.setAttribute('href', String(v)); else this._href = String(v); },
                configurable: true,
                enumerable: true
            },
            pathname: {
                get: function() { return _getURL(this).pathname; },
                set: function(v) {
                    var u = _getURL(this);
                    u.pathname = String(v);
                    this.href = u.href;
                },
                configurable: true,
                enumerable: true
            },
            search: {
                get: function() { return _getURL(this).search; },
                set: function(v) {
                    var u = _getURL(this);
                    u.search = String(v);
                    this.href = u.href;
                },
                configurable: true,
                enumerable: true
            },
            hash: {
                get: function() { return _getURL(this).hash; },
                set: function(v) {
                    var u = _getURL(this);
                    u.hash = String(v);
                    this.href = u.href;
                },
                configurable: true,
                enumerable: true
            },
            host: {
                get: function() { return _getURL(this).host; },
                configurable: true,
                enumerable: true
            },
            hostname: {
                get: function() { return _getURL(this).hostname; },
                configurable: true,
                enumerable: true
            },
            port: {
                get: function() { return _getURL(this).port; },
                configurable: true,
                enumerable: true
            },
            protocol: {
                get: function() { return _getURL(this).protocol; },
                configurable: true,
                enumerable: true
            },
            origin: {
                get: function() { return _getURL(this).origin; },
                configurable: true,
                enumerable: true
            }
        });
    }

    globalThis.Element.prototype.setAttributeNode = function(attr) {
        if (!attr || attr.nodeType !== 2) throw new TypeError("parameter 1 is not of type 'Attr'");
        if (attr.ownerElement && attr.ownerElement !== this) {
            var DomEx = (globalThis && globalThis.DOMException) ? globalThis.DOMException : (typeof DOMException !== 'undefined' ? DOMException : Error);
            throw new DomEx("The attribute is in use by another element.", "InUseAttributeError");
        }
        var list = (typeof _ensureAttrList === 'function') ? _ensureAttrList(this) : (this._attrList || []);
        var oldAttr = null;
        for (var i = 0; i < list.length; i++) {
            if (list[i].name === attr.name) {
                oldAttr = list[i];
                list[i] = attr;
                break;
            }
        }
        if (!oldAttr) {
            list.push(attr);
        } else {
            oldAttr.ownerElement = null;
        }
        attr.ownerElement = this;
        attr.ownerDocument = this.ownerDocument || document;
        if (attr.namespaceURI === null) {
            var s = attr.name.toLowerCase();
            if (s === 'style' || s === 'class' || s === 'id') {
                this._styleVersion = (this._styleVersion || 0) + 1;
            }
            if (s === 'style') {
                this._style = null;
            }
            if (this._nodeId !== undefined && typeof _setAttribute === 'function') {
                _setAttribute(this._nodeId, attr.name, attr.value || '');
            }
        }
        return oldAttr;
    };

    globalThis.Element.prototype.setAttributeNodeNS = function(attr) {
        if (!attr || attr.nodeType !== 2) throw new TypeError("parameter 1 is not of type 'Attr'");
        if (attr.ownerElement && attr.ownerElement !== this) {
            var DomEx = (globalThis && globalThis.DOMException) ? globalThis.DOMException : (typeof DOMException !== 'undefined' ? DOMException : Error);
            throw new DomEx("The attribute is in use by another element.", "InUseAttributeError");
        }
        var list = (typeof _ensureAttrList === 'function') ? _ensureAttrList(this) : (this._attrList || []);
        var oldAttr = null;
        for (var i = 0; i < list.length; i++) {
            if (list[i].namespaceURI === attr.namespaceURI && list[i].localName === attr.localName) {
                oldAttr = list[i];
                list[i] = attr;
                break;
            }
        }
        if (!oldAttr) {
            list.push(attr);
        } else {
            oldAttr.ownerElement = null;
        }
        attr.ownerElement = this;
        attr.ownerDocument = this.ownerDocument || document;
        if (attr.namespaceURI === null) {
            var s = attr.name.toLowerCase();
            if (s === 'style' || s === 'class' || s === 'id') {
                this._styleVersion = (this._styleVersion || 0) + 1;
            }
            if (s === 'style') {
                this._style = null;
            }
            if (this._nodeId !== undefined && typeof _setAttribute === 'function') {
                _setAttribute(this._nodeId, attr.name, attr.value || '');
            }
        }
        return oldAttr;
    };

    globalThis.Element.prototype.removeAttributeNode = function(attr) {
        if (!attr || attr.nodeType !== 2) throw new TypeError("parameter 1 is not of type 'Attr'");
        if (attr.ownerElement !== this) {
            var DomEx = (globalThis && globalThis.DOMException) ? globalThis.DOMException : (typeof DOMException !== 'undefined' ? DOMException : Error);
            throw new DomEx("The attribute is not associated with this element.", "NotFoundError");
        }
        var list = (typeof _ensureAttrList === 'function') ? _ensureAttrList(this) : (this._attrList || []);
        var idx = list.indexOf(attr);
        if (idx !== -1) {
            list.splice(idx, 1);
        }
        attr.ownerElement = null;
        if (this._nodeId !== undefined && typeof _removeAttribute === 'function') {
            _removeAttribute(this._nodeId, attr.name);
        }
        return attr;
    };
