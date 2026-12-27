    // ── 24. DOM constructor hierarchy ─────────────────────────────────────────

    globalThis.Node = function() {};
    globalThis.Node.prototype = Object.create(EventTarget.prototype);
    globalThis.Node.prototype.constructor = globalThis.Node;
    // Node type constants and Document Position bitmasks
    var _nodeConsts = {
        ELEMENT_NODE:1, ATTRIBUTE_NODE:2, TEXT_NODE:3, CDATA_SECTION_NODE:4, ENTITY_REFERENCE_NODE:5, ENTITY_NODE:6,
        PROCESSING_INSTRUCTION_NODE:7, COMMENT_NODE:8, DOCUMENT_NODE:9, DOCUMENT_TYPE_NODE:10, DOCUMENT_FRAGMENT_NODE:11, NOTATION_NODE:12,
        DOCUMENT_POSITION_DISCONNECTED:1, DOCUMENT_POSITION_PRECEDING:2, DOCUMENT_POSITION_FOLLOWING:4, DOCUMENT_POSITION_CONTAINS:8,
        DOCUMENT_POSITION_CONTAINED_BY:16, DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC:32
    };
    Object.assign(globalThis.Node, _nodeConsts);
    Object.assign(globalThis.Node.prototype, _nodeConsts);

    function _getChildTextContent(node) {
        if (!node) return "";
        var kids = node.childNodes;
        if (!kids || kids.length === 0) {
            var rawKids = node._childNodes;
            if (rawKids && rawKids.length > 0) {
                var res = "";
                for (var i = 0; i < rawKids.length; i++) {
                    var k = rawKids[i];
                    if (k && (k.nodeType === 3 || k.nodeType === 4)) {
                        res += (k.data !== undefined ? k.data : (k.nodeValue || ""));
                    }
                }
                return res;
            }
            return "";
        }
        var text = "";
        for (var i = 0; i < kids.length; i++) {
            var k = kids[i];
            if (k && (k.nodeType === 3 || k.nodeType === 4)) {
                text += (k.data !== undefined ? k.data : (k.nodeValue || ""));
            }
        }
        return text;
    }
    globalThis._getChildTextContent = _getChildTextContent;
    if (globalThis.Attr && globalThis.Attr.prototype) Object.setPrototypeOf(globalThis.Attr.prototype, globalThis.Node.prototype);
    globalThis.Node.prototype.closest = function(sel) {
        if (arguments.length === 0 || sel === undefined) {
            throw new TypeError("Failed to execute 'closest': 1 argument required, but only 0 present.");
        }
        var cur = this;
        while (cur) {
            if (cur.nodeType === 1 && typeof cur.matches === 'function' && cur.matches(sel)) {
                return cur;
            }
            cur = cur.parentElement || cur.parentNode || cur.host;
        }
        return null;
    };
    globalThis.Node.prototype.appendChild  = function(c) {
        if (arguments.length < 1) throw new TypeError("Failed to execute 'appendChild' on 'Node': 1 argument required");
        return (typeof _defaultAppendChild === 'function') ? _defaultAppendChild(this, c) : c;
    };
    globalThis.Node.prototype.removeChild  = function(c) { return (typeof _defaultRemoveChild === 'function') ? _defaultRemoveChild(this, c) : c; };
    globalThis.Node.prototype.insertBefore = function(n, r) {
        if (arguments.length < 2) throw new TypeError("Failed to execute 'insertBefore' on 'Node': 2 arguments required");
        return (typeof _defaultInsertBefore === 'function') ? _defaultInsertBefore(this, n, r) : n;
    };
    globalThis.Node.prototype.replaceChild = function(n, o) {
        if (arguments.length < 2) throw new TypeError("Failed to execute 'replaceChild' on 'Node': 2 arguments required");
        return (typeof _defaultReplaceChild === 'function') ? _defaultReplaceChild(this, n, o) : o;
    };
    globalThis.Node.prototype.cloneNode    = function(deep) {
        var markClonedScripts = function(root) {
            if (!root) return;
            var tag = (root.tagName || '').toLowerCase();
            if (tag === 'script') {
                root._dynamicallyInserted = true;
                root._parserInserted = false;
                root._alreadyStarted = false;
            }
            if (root.querySelectorAll) {
                var scs = root.querySelectorAll('script');
                for (var i = 0; i < scs.length; i++) {
                    scs[i]._dynamicallyInserted = true;
                    scs[i]._parserInserted = false;
                    scs[i]._alreadyStarted = false;
                }
            }
        };
        if (this && this._nodeId !== undefined && typeof _cloneNode === 'function') {
            var cloneId = _cloneNode(this._nodeId, !!deep);
            var clObj = (cloneId && typeof _wrapElement === 'function') ? _wrapElement(cloneId) : null;
            if (clObj) {
                markClonedScripts(clObj);
                if (this._prefix !== undefined) { clObj._prefix = this._prefix; clObj.prefix = this._prefix; }
                var curNs = this.namespaceURI || this._namespaceURI; if (curNs) { clObj._namespaceURI = curNs; clObj.namespaceURI = curNs; }
                if (this._localName !== undefined) { clObj._localName = this._localName; clObj.localName = this._localName; }
                if (this._qualifiedName !== undefined) clObj._qualifiedName = this._qualifiedName;
                delete clObj.tagName;
                delete clObj.nodeName;
                if (this._isPI) {
                    clObj._isPI = true;
                    clObj._target = this._target || this.target;
                    clObj.target = clObj._target;
                    clObj._nodeType = 7;
                    clObj.nodeType = 7;
                    if (globalThis.ProcessingInstruction && globalThis.ProcessingInstruction.prototype) {
                        Object.setPrototypeOf(clObj, globalThis.ProcessingInstruction.prototype);
                    }
                }
            }
            return clObj;
        }
        if (this && this.nodeType === 10) {
            var impl = (this.ownerDocument && this.ownerDocument.implementation) || (typeof document !== 'undefined' && document.implementation);
            if (impl && impl.createDocumentType) {
                var c = impl.createDocumentType(this.name || '', this.publicId || '', this.systemId || '');
                c._ownerDocument = this._ownerDocument || this.ownerDocument;
                return c;
            }
        }
        var copy = Object.create(Object.getPrototypeOf(this));
        var descs = Object.getOwnPropertyDescriptors(this);
        for (var name in descs) {
            Object.defineProperty(copy, name, descs[name]);
        }
        copy._parentNode = null; copy.parentNode = null;
        if (copy.nodeType === 9) {
            copy._url = this.URL;
            copy._baseURL = this.baseURI;
        }
        markClonedScripts(copy);
        if (copy._childNodes) {
            copy._childNodes = deep ? (this._childNodes || []).map(function(c) {
                var cl = c && c.cloneNode ? c.cloneNode(true) : c;
                if (cl) {
                    markClonedScripts(cl);
                    cl._parentNode = copy;
                    cl.parentNode = copy;
                    var cloneDoc = (copy.nodeType === 9) ? copy : (copy.ownerDocument || copy._ownerDocument || (typeof document !== 'undefined' ? document : null));
                    cl._ownerDocument = cloneDoc;
                    cl.ownerDocument = cloneDoc;
                }
                return cl;
            }) : [];
            if (!deep && copy.nodeType === 9) {
                copy._documentElement = null; copy.documentElement = null;
                copy._doctype = null; copy.doctype = null;
                copy.title = ""; copy._title = "";
            } else if (deep && copy.nodeType === 9) {
                for (var ci = 0; ci < copy._childNodes.length; ci++) {
                    var ch = copy._childNodes[ci];
                    if (ch.nodeType === 1 && !copy._documentElement) { copy._documentElement = ch; copy.documentElement = ch; }
                    else if (ch.nodeType === 10 && !copy._doctype) { copy._doctype = ch; copy.doctype = ch; }
                }
            }
        }
        return copy;
    };
    globalThis.Node.prototype.contains     = function(o) {
        if (!o) return false;
        if (o === this) return true;
        if (this._nodeId !== undefined && o._nodeId !== undefined && typeof _elementContains === 'function') {
            return _elementContains(this._nodeId, o._nodeId);
        }
        var p = o.parentNode;
        while (p) {
            if (p === this) return true;
            p = p.parentNode;
        }
        return false;
    };
    globalThis.Node.prototype.hasChildNodes = function() { return (this.children && this.children.length > 0) || (this.childNodes && this.childNodes.length > 0) || false; };
    globalThis.Node.prototype.normalize    = function() { if (typeof _normalizeNode === 'function') return _normalizeNode(this); };
    Object.defineProperties(globalThis.Node.prototype, {
        parentNode: {
            get: function() {
                if (this._nodeId !== undefined && typeof _getParentNode === 'function') {
                    var p = _getParentNode(this._nodeId);
                    if (p === -1) return this._parentNode || null;
                    if (p === 0) return document;
                    return (typeof _wrapElement === 'function') ? _wrapElement(p) : null;
                }
                return this._parentNode || null;
            },
            set: function(val) { this._parentNode = val; },
            configurable: true, enumerable: true
        },
        parentElement: {
            get: function() { var p = this.parentNode; return (p && p.nodeType === 1) ? p : null; },
            configurable: true, enumerable: true
        },
        firstChild: {
            get: function() {
                if (this._nodeId !== undefined && typeof _getFirstChild === 'function') {
                    var fid = _getFirstChild(this._nodeId);
                    return (fid !== null && fid !== undefined && typeof _wrapElement === 'function') ? _wrapElement(fid) : null;
                }
                var kids = this.childNodes; return (kids && kids.length > 0) ? kids[0] : null;
            },
            configurable: true, enumerable: true
        },
        lastChild: {
            get: function() {
                if (this._nodeId !== undefined && typeof _getLastChild === 'function') {
                    var lid = _getLastChild(this._nodeId);
                    return (lid !== null && lid !== undefined && typeof _wrapElement === 'function') ? _wrapElement(lid) : null;
                }
                var kids = this.childNodes; return (kids && kids.length > 0) ? kids[kids.length - 1] : null;
            },
            configurable: true, enumerable: true
        },
        previousSibling: {
            get: function() {
                if (this._nodeId !== undefined && typeof _getPreviousSibling === 'function') {
                    var sid = _getPreviousSibling(this._nodeId);
                    return (sid !== null && sid !== undefined && sid !== -1 && typeof _wrapElement === 'function') ? _wrapElement(sid) : null;
                }
                var p = this.parentNode || this._parentNode;
                if (p) {
                    var k = p.childNodes || p._childNodes;
                    if (k) {
                        for (var i = 0; i < k.length; i++) {
                            if (k[i] === this || (k[i] && k[i]._nodeId !== undefined && k[i]._nodeId === this._nodeId)) return i > 0 ? k[i - 1] : null;
                        }
                    }
                }
                return null;
            },
            configurable: true, enumerable: true
        },
        nextSibling: {
            get: function() {
                if (this._nodeId !== undefined && typeof _getNextSibling === 'function') {
                    var sid = _getNextSibling(this._nodeId);
                    return (sid !== null && sid !== undefined && sid !== -1 && typeof _wrapElement === 'function') ? _wrapElement(sid) : null;
                }
                var p = this.parentNode || this._parentNode;
                if (p) {
                    var k = p.childNodes || p._childNodes;
                    if (k) {
                        for (var i = 0; i < k.length; i++) {
                            if (k[i] === this || (k[i] && k[i]._nodeId !== undefined && k[i]._nodeId === this._nodeId)) return i + 1 < k.length ? k[i + 1] : null;
                        }
                    }
                }
                return null;
            },
            configurable: true, enumerable: true
        },
        childNodes: {
            get: function() {
                if (this._cachedChildNodes) return this._cachedChildNodes;
                var self = this;
                if (typeof _createNodeList === 'function' && typeof _getChildNodeIds === 'function' && self._nodeId !== undefined) {
                    this._cachedChildNodes = _createNodeList(function() {
                        var arr = _getChildNodeIds(self._nodeId) || [];
                        return arr.map(function(id) { return (typeof _wrapElement === 'function') ? _wrapElement(id) : id; });
                    });
                    return this._cachedChildNodes;
                }
                if (typeof _createNodeList === 'function') {
                    this._cachedChildNodes = _createNodeList(function() { return self._childNodes || []; });
                    return this._cachedChildNodes;
                }
                return self._childNodes || [];
            },
            configurable: true,
            enumerable: true
        },
        isConnected: {
            get: function() {
                var cur = this, depth = 0;
                while (cur && depth++ < 1000) {
                    if (cur === document || cur.nodeType === 9) return true;
                    if (cur.nodeType === 11 && cur.host) { cur = cur.host; continue; }
                    var p = cur.parentNode || cur.parentElement || cur.host;
                    if (!p || p === cur) break;
                    cur = p;
                }
                return false;
            },
            configurable: true,
            enumerable: true
        },
        nodeType: {
            get: function() {
                if (this === globalThis.Node.prototype ||
                    (globalThis.CharacterData && this === globalThis.CharacterData.prototype) ||
                    (globalThis.Comment && this === globalThis.Comment.prototype) ||
                    (globalThis.Text && this === globalThis.Text.prototype) ||
                    (globalThis.Element && this === globalThis.Element.prototype) ||
                    (globalThis.Document && this === globalThis.Document.prototype) ||
                    (globalThis.XMLDocument && this === globalThis.XMLDocument.prototype) ||
                    (globalThis.DocumentFragment && this === globalThis.DocumentFragment.prototype) ||
                    (globalThis.DocumentType && this === globalThis.DocumentType.prototype) ||
                    (globalThis.Attr && this === globalThis.Attr.prototype) ||
                    (this.constructor && this.constructor.prototype === this)) {
                    throw new TypeError("Illegal invocation: 'get nodeType' called on prototype");
                }
                if (this._nodeType !== undefined) return this._nodeType;
                if (this._isPI) return 7;
                return (this._nodeId !== undefined && typeof _getNodeType === 'function')
                    ? _getNodeType(this._nodeId)
                    : 1;
            },
            set: function(val) { this._nodeType = val; }, configurable: true, enumerable: true
        },
        nodeName: {
            get: function() {
                if (this._isPI) return this._target || this.target || '';
                if (this.nodeType === 1) return this.tagName;
                if (this._nodeName !== undefined) return this._nodeName;
                return (this._nodeId !== undefined && typeof _getNodeName === 'function') ? _getNodeName(this._nodeId) : (this.tagName || '#node');
            },
            set: function(v) { this._nodeName = v; }, configurable: true, enumerable: true
        },
        nodeValue: {
            get: function() {
                var nt = this.nodeType;
                if (nt === 2) return this.value;
                if (nt === 3 || nt === 4 || nt === 7 || nt === 8) {
                    if (this._data !== undefined) return this._data;
                    if (this._nodeId !== undefined && typeof _getNodeValue === 'function') {
                        var v = _getNodeValue(this._nodeId);
                        if (v !== null && v !== undefined) return v;
                    }
                    return (this._nodeValue !== undefined) ? this._nodeValue : '';
                }
                return null;
            },
            set: function(v) {
                var nt = this.nodeType;
                if (nt === 2) {
                    this.value = v;
                    return;
                }
                if (nt === 3 || nt === 4 || nt === 7 || nt === 8) {
                    var str = (v === null || v === undefined) ? '' : String(v);
                    this.data = str;
                    return;
                }
            },
            configurable: true,
            enumerable: true
        },
        textContent: {
            get: function() {
                return (typeof _defaultGetTextContent === 'function') ? _defaultGetTextContent(this) : null;
            },
            set: function(val) {
                if (typeof _defaultSetTextContent === 'function') {
                    _defaultSetTextContent(this, val);
                }
            },
            configurable: true,
            enumerable: true
        }
    });
    globalThis.Node.prototype.isEqualNode = function(other) {
        if (this === other) return true;
        if (!other || typeof other !== 'object' || this.nodeType !== other.nodeType) return false;
        var nt = this.nodeType;
        if (nt === 10) {
            if (this.name !== other.name || this.publicId !== other.publicId || this.systemId !== other.systemId) return false;
        } else if (nt === 1) {
            if (this.namespaceURI !== other.namespaceURI || this.prefix !== other.prefix || this.localName !== other.localName) return false;
            var aList = this.attributes ? Array.from(this.attributes) : [], bList = other.attributes ? Array.from(other.attributes) : [];
            if (aList.length !== bList.length) return false;
            for (var i = 0; i < aList.length; i++) {
                var a = aList[i], found = false;
                for (var j = 0; j < bList.length; j++) {
                    var b = bList[j];
                    if (a.namespaceURI === b.namespaceURI && a.localName === b.localName && a.value === b.value) { found = true; break; }
                }
                if (!found) return false;
            }
        } else if (nt === 2) {
            if (this.namespaceURI !== other.namespaceURI || this.localName !== other.localName || this.value !== other.value) return false;
        } else if (nt === 7) {
            if (this.target !== other.target || this.data !== other.data) return false;
        } else if (nt === 3 || nt === 8) {
            if (this.data !== other.data) return false;
        }
        var aKids = this.childNodes || [], bKids = other.childNodes || [];
        if (aKids.length !== bKids.length) return false;
        for (var k = 0; k < aKids.length; k++) {
            if (!aKids[k].isEqualNode(bKids[k])) return false;
        }
        return true;
    };
    globalThis.Node.prototype.isSameNode = function(o) { return this === o; };
    Object.defineProperty(globalThis.Node.prototype, 'ownerDocument', {
        get: function() {
            if (this.nodeType === 9 || (typeof document !== 'undefined' && this === document)) return null;
            if (this.nodeType === 2 && this.ownerElement && this.ownerElement.ownerDocument) {
                return this.ownerElement.ownerDocument;
            }
            return (this._ownerDocument !== undefined) ? this._ownerDocument : (typeof document !== 'undefined' ? document : null);
        },
        set: function(val) { this._ownerDocument = val; }, configurable: true, enumerable: true
    });
    Object.defineProperty(globalThis.Node.prototype, 'baseURI', {
        get: function() {
            if (this.nodeType === 2 && this.ownerElement && this.ownerElement.baseURI) {
                return this.ownerElement.baseURI;
            }
            var doc = (this.nodeType === 9) ? this : (this.ownerDocument || (typeof document !== 'undefined' ? document : null));
            return (doc && doc.baseURI) || (typeof location !== 'undefined' ? location.href : 'about:blank');
        },
        configurable: true,
        enumerable: true
    });
    globalThis.Node.prototype.getRootNode     = function(options) {
        var cur = this;
        var composed = !!(options && options.composed);
        var guard = 0;
        while (cur && guard++ < 1000) {
            var parent = cur.parentNode || cur.parentElement;
            if (!parent && composed && cur.host) {
                parent = cur.host;
            }
            if (!parent) break;
            cur = parent;
        }
        return cur;
    };
    globalThis.Node.prototype.compareDocumentPosition = function(other) {
        if (typeof _compareDocumentPositionNodes === 'function') {
            return _compareDocumentPositionNodes(this, other);
        }
        if (this === other) return 0;
        return 1 | 32 | 4;
    };

    globalThis.Element = function() {};
    globalThis.Element.prototype = Object.create(globalThis.Node.prototype);
    globalThis.Element.prototype.constructor = globalThis.Element;
    Object.defineProperties(globalThis.Element.prototype, {
        prefix: {
            get: function() {
                return (this._prefix !== undefined) ? this._prefix : null;
            },
            configurable: true,
            enumerable: true
        },
        localName: {
            get: function() {
                if (this._localName !== undefined && this._localName !== null) return this._localName;
                if (this._nodeId !== undefined && typeof _getLocalName === 'function') {
                    var l = _getLocalName(this._nodeId);
                    if (l) return l;
                }
                var p = this._prefix || null;
                var q = this._qualifiedName || (this._nodeId !== undefined && typeof _getTagName === 'function' ? _getTagName(this._nodeId) : '') || this._tagName || '';
                if (p && q.indexOf(p + ':') === 0) return q.substring(p.length + 1);
                return q ? q.toLowerCase() : '';
            },
            configurable: true,
            enumerable: true
        },
        namespaceURI: {
            get: function() {
                if (this._namespaceURI !== undefined) return this._namespaceURI;
                var cur = this;
                while (cur && cur.nodeType === 1) {
                    var t = (cur._tagName || (cur._nodeId !== undefined && typeof _getTagName === 'function' ? _getTagName(cur._nodeId) : '') || '').toLowerCase();
                    if (t === 'svg' || t === 'use' || t === 'g' || t === 'path' || t === 'circle' || t === 'rect') return 'http://www.w3.org/2000/svg';
                    cur = cur._parentNode || cur.parentNode;
                }
                var doc = this.ownerDocument || (typeof document !== 'undefined' ? document : null);
                if (doc && doc._isXml && doc.contentType !== 'application/xhtml+xml') return null;
                return 'http://www.w3.org/1999/xhtml';
            },
            configurable: true,
            enumerable: true
        },
        tagName: {
            get: function() {
                if (typeof _htmlUppercasedQualifiedName === 'function') {
                    return _htmlUppercasedQualifiedName(this);
                }
                if (typeof globalThis !== 'undefined' && typeof globalThis._htmlUppercasedQualifiedName === 'function') {
                    return globalThis._htmlUppercasedQualifiedName(this);
                }
                var prefix = this._prefix !== undefined ? this._prefix : (this.prefix || null);
                var local = this._localName !== undefined ? this._localName : null;
                if (!local && this._nodeId !== undefined && typeof _getLocalName === 'function') {
                    local = _getLocalName(this._nodeId);
                }
                if (!local && this._nodeId !== undefined && typeof _getTagName === 'function') {
                    local = _getTagName(this._nodeId);
                }
                var qname = this._qualifiedName || (prefix ? (prefix + ':' + (local || '')) : (local || ''));
                if (!qname && this._tagName) {
                    qname = this._tagName;
                }
                var ns = this.namespaceURI !== undefined ? this.namespaceURI : this._namespaceURI;
                var doc = this.ownerDocument || this._ownerDocument || (typeof document !== 'undefined' ? document : null);
                var isHtmlDoc = false;
                if (doc) {
                    if (doc.type === 'html') isHtmlDoc = true;
                    else if (doc.type === 'xml' || doc._isXml) isHtmlDoc = false;
                    else if (doc.contentType === 'text/html') isHtmlDoc = true;
                    else if (doc.contentType === 'application/xhtml+xml' || doc.contentType === 'application/xml' || doc.contentType === 'text/xml' || doc.contentType === 'image/svg+xml') isHtmlDoc = false;
                    else isHtmlDoc = true;
                }
                var isHtmlNs = (!ns || ns === 'http://www.w3.org/1999/xhtml');
                if (isHtmlDoc && isHtmlNs) {
                    return (typeof _toAsciiUpper === 'function') ? _toAsciiUpper(qname) : qname.toUpperCase();
                }
                return qname;
            },
            configurable: true,
            enumerable: true
        },
        id: {
            get: function() { return this.getAttribute ? (this.getAttribute('id') || '') : ''; },
            set: function(v) { if (this.setAttribute) this.setAttribute('id', v); },
            configurable: true,
            enumerable: true
        },
        className: {
            get: function() { return this.getAttribute ? (this.getAttribute('class') || '') : ''; },
            set: function(v) { if (this.setAttribute) this.setAttribute('class', v); },
            configurable: true,
            enumerable: true
        },
        slot: {
            get: function() { return (this.getAttributeNS ? (this.getAttributeNS(null, 'slot') || '') : (this.getAttribute ? (this.getAttribute('slot') || '') : '')); },
            set: function(v) { if (this.setAttribute) this.setAttribute('slot', v); },
            configurable: true,
            enumerable: true
        },
        style: {
            get: function() {
                if (!this._style) {
                    var creator = (typeof _createStyleObject === 'function')
                        ? _createStyleObject
                        : (typeof globalThis._createStyleObject === 'function')
                            ? globalThis._createStyleObject
                            : null;
                    if (creator) {
                        this._style = creator(this._nodeId, this);
                    } else {
                        this._style = {
                            _props: {},
                            getPropertyValue: function(p) {
                                if (!this._props) this._props = {};
                                return this._props[p] || '';
                            },
                            setProperty: function(p, v) {
                                if (!this._props) this._props = {};
                                this._props[p] = String(v);
                            },
                            removeProperty: function(p) {
                                if (!this._props) this._props = {};
                                var r = this._props[p];
                                delete this._props[p];
                                return r || '';
                            }
                        };
                    }
                }
                return this._style;
            },
            set: function(val) {
                if (typeof val === 'string' && this.setAttribute) {
                    this.setAttribute('style', val);
                }
            },
            configurable: true,
            enumerable: true
        },
        firstElementChild: {
            get: function() {
                if (this._nodeId !== undefined && typeof _getFirstElementChild === 'function') {
                    var eid = _getFirstElementChild(this._nodeId);
                    return (eid !== null && eid !== undefined && typeof _wrapElement === 'function') ? _wrapElement(eid) : null;
                }
                var kids = this.children;
                return (kids && kids.length > 0) ? kids[0] : null;
            },
            configurable: true,
            enumerable: true
        },
        lastElementChild: {
            get: function() {
                if (this._nodeId !== undefined && typeof _getLastElementChild === 'function') {
                    var eid = _getLastElementChild(this._nodeId);
                    return (eid !== null && eid !== undefined && typeof _wrapElement === 'function') ? _wrapElement(eid) : null;
                }
                var kids = this.children;
                return (kids && kids.length > 0) ? kids[kids.length - 1] : null;
            },
            configurable: true,
            enumerable: true
        },
        previousElementSibling: {
            get: function() {
                if (this._nodeId !== undefined && typeof _getPreviousElementSibling === 'function') {
                    var eid = _getPreviousElementSibling(this._nodeId);
                    return (eid !== null && eid !== undefined && typeof _wrapElement === 'function') ? _wrapElement(eid) : null;
                }
                var cur = this.previousSibling;
                while (cur) {
                    if (cur.nodeType === 1) return cur;
                    cur = cur.previousSibling;
                }
                return null;
            },
            configurable: true,
            enumerable: true
        },
        nextElementSibling: {
            get: function() {
                if (this._nodeId !== undefined && typeof _getNextElementSibling === 'function') {
                    var eid = _getNextElementSibling(this._nodeId);
                    return (eid !== null && eid !== undefined && typeof _wrapElement === 'function') ? _wrapElement(eid) : null;
                }
                var cur = this.nextSibling;
                while (cur) {
                    if (cur.nodeType === 1) return cur;
                    cur = cur.nextSibling;
                }
                return null;
            },
            configurable: true,
            enumerable: true
        },
        childElementCount: {
            get: function() {
                var kids = this.children;
                return kids ? kids.length : 0;
            },
            configurable: true,
            enumerable: true
        },
        children: {
            get: function() {
                var self = this;
                if (typeof _createHTMLCollection === 'function' && typeof _getChildren === 'function' && self._nodeId !== undefined) {
                    return _createHTMLCollection(function() {
                        var arr = _getChildren(self._nodeId) || [];
                        return arr.map(function(id) { return (typeof _wrapElement === 'function') ? _wrapElement(id) : id; });
                    });
                }
                return self._children || [];
            },
            configurable: true,
            enumerable: true
        }
    });
    if (typeof globalThis._bindElementPrototype === 'function') {
        globalThis._bindElementPrototype(globalThis.Element.prototype);
    }
    if (typeof globalThis._moveBefore === 'function') {
        globalThis.Element.prototype.moveBefore = globalThis._moveBefore;
    }
    function _toAsciiLower(s) {
        return String(s).replace(/[A-Z]/g, function(c) {
            return String.fromCharCode(c.charCodeAt(0) + 32);
        });
    }

    function _calcAttrProperties(el, n) {
        var name = String(n);
        if (name === 'xmlns') {
            return { namespaceURI: 'http://www.w3.org/2000/xmlns/', prefix: null, localName: 'xmlns' };
        }
        var colon = name.indexOf(':');
        if (colon === -1) {
            return { namespaceURI: null, prefix: null, localName: name };
        }

        if (name.indexOf('xmlns:') === 0) {
            return { namespaceURI: 'http://www.w3.org/2000/xmlns/', prefix: 'xmlns', localName: name.substring(6) };
        }

        var doc = el.ownerDocument || (typeof document !== 'undefined' ? document : null);
        var isHtmlDoc = !doc || (!doc._isXml && doc.contentType !== 'application/xml' && doc.contentType !== 'application/xhtml+xml');
        var isForeign = el.namespaceURI === 'http://www.w3.org/2000/svg' || el.namespaceURI === 'http://www.w3.org/1998/Math/MathML' || (el.tagName && (el.tagName.toLowerCase() === 'svg' || el.tagName.toLowerCase() === 'math'));

        if (isForeign) {
            if (name.indexOf('xlink:') === 0) {
                return { namespaceURI: 'http://www.w3.org/1999/xlink', prefix: 'xlink', localName: name.substring(6) };
            }
            if (name === 'xml:lang' || name === 'xml:space') {
                return { namespaceURI: 'http://www.w3.org/XML/1998/namespace', prefix: 'xml', localName: name.substring(4) };
            }
            return { namespaceURI: null, prefix: null, localName: name };
        }
        if (!isHtmlDoc) {
            var prefix = name.substring(0, colon);
            var localName = name.substring(colon + 1);
            var ns = null;
            if (prefix === 'xml') {
                ns = 'http://www.w3.org/XML/1998/namespace';
            } else if (typeof el.lookupNamespaceURI === 'function') {
                ns = el.lookupNamespaceURI(prefix);
            } else if (typeof _locateNamespaceURI === 'function') {
                ns = _locateNamespaceURI(el, prefix);
            }
            return { namespaceURI: ns, prefix: prefix, localName: localName };
        }
        // Regular HTML element in HTML document
        return { namespaceURI: null, prefix: null, localName: name };
    }

    function _ensureAttrList(el) {
        if (!el._attrList) {
            el._attrList = [];
            if (el._nodeId !== undefined && typeof _getAttributeNames === 'function') {
                var names = _getAttributeNames(el._nodeId) || [];
                for (var i = 0; i < names.length; i++) {
                    var n = names[i];
                    var v = (typeof _getAttribute === 'function') ? (_getAttribute(el._nodeId, n) || '') : '';
                    var props = _calcAttrProperties(el, n);
                    var a = {
                        name: n, _value: v, specified: true, ownerElement: el, nodeName: n, nodeType: 2,
                        namespaceURI: props.namespaceURI, prefix: props.prefix, localName: props.localName
                    };
                    if (globalThis.Attr) Object.setPrototypeOf(a, globalThis.Attr.prototype);
                    el._attrList.push(a);
                }
            } else if (el._attributes) {
                var keys = Object.keys(el._attributes);
                for (var i = 0; i < keys.length; i++) {
                    var n = keys[i];
                    var v = el._attributes[n] || '';
                    var props = _calcAttrProperties(el, n);
                    var a = {
                        name: n, _value: v, specified: true, ownerElement: el, nodeName: n, nodeType: 2,
                        namespaceURI: props.namespaceURI, prefix: props.prefix, localName: props.localName
                    };
                    if (globalThis.Attr) Object.setPrototypeOf(a, globalThis.Attr.prototype);
                    el._attrList.push(a);
                }
            }
        }
        return el._attrList;
    }

    globalThis.Element.prototype.getAttribute = function(n) {
        var sn = String(n);
        var doc = this.ownerDocument || (typeof document !== 'undefined' ? document : null);
        var isHtmlDoc = !doc || (!doc._isXml && doc.contentType !== 'application/xml' && doc.contentType !== 'application/xhtml+xml');
        var isHtmlNs = this.namespaceURI === 'http://www.w3.org/1999/xhtml';
        var targetName = (isHtmlDoc && isHtmlNs) ? _toAsciiLower(sn) : sn;
        if (this._attrList) {
            for (var i = 0; i < this._attrList.length; i++) {
                if (this._attrList[i].name === targetName) return this._attrList[i].value;
            }
            return null;
        }
        if (this._nodeId !== undefined && typeof _getAttribute === 'function') {
            return _getAttribute(this._nodeId, targetName);
        }
        return (this._attributes && this._attributes[targetName] !== undefined) ? this._attributes[targetName] : null;
    };

