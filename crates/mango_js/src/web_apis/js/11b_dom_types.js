    // ── 24. Other DOM types ───────────────────────────────────────────────────
    globalThis.DocumentFragment = function DocumentFragment() {
        if (!new.target) throw new TypeError("Failed to construct 'DocumentFragment': Please use the 'new' operator.");
        if (new.target === globalThis.DocumentFragment && typeof document !== 'undefined' && typeof document.createDocumentFragment === 'function') {
            return document.createDocumentFragment();
        }
    };
    globalThis.DocumentFragment.prototype = Object.create(globalThis.Node.prototype);
    globalThis.DocumentFragment.prototype.append = globalThis.Element.prototype.append;
    globalThis.DocumentFragment.prototype.prepend = globalThis.Element.prototype.prepend;
    globalThis.DocumentFragment.prototype.replaceChildren = globalThis.Element.prototype.replaceChildren;
    globalThis.DocumentFragment.prototype.querySelector = globalThis.Element.prototype.querySelector;
    globalThis.DocumentFragment.prototype.querySelectorAll = globalThis.Element.prototype.querySelectorAll;
    globalThis.DocumentFragment.prototype.getElementsByTagName = function(t) {
        return (typeof _defaultGetElementsByTagName === 'function') ? _defaultGetElementsByTagName(this, t) : [];
    };
    globalThis.DocumentFragment.prototype.getElementsByClassName = function(c) {
        return (typeof _defaultGetElementsByClassName === 'function') ? _defaultGetElementsByClassName(this, c) : [];
    };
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

    if (typeof globalThis._moveBefore === 'function') {
        globalThis.Document.prototype.moveBefore = globalThis._moveBefore;
        if (globalThis.DocumentFragment && globalThis.DocumentFragment.prototype) {
            globalThis.DocumentFragment.prototype.moveBefore = globalThis._moveBefore;
        }
    }
    globalThis.Document.prototype.append = globalThis.Element.prototype.append;
    globalThis.Document.prototype.prepend = globalThis.Element.prototype.prepend;
    globalThis.Document.prototype.querySelector = globalThis.Element.prototype.querySelector;
    globalThis.Document.prototype.querySelectorAll = globalThis.Element.prototype.querySelectorAll;
    globalThis.Document.prototype.getElementsByTagName = globalThis.Element.prototype.getElementsByTagName;
    globalThis.Document.prototype.getElementsByTagNameNS = globalThis.Element.prototype.getElementsByTagNameNS;
    globalThis.Document.prototype.getElementsByClassName = globalThis.Element.prototype.getElementsByClassName;
    globalThis.Document.prototype.closest = function(sel) {
        if (arguments.length === 0 || sel === undefined) {
            throw new TypeError("Failed to execute 'closest': 1 argument required, but only 0 present.");
        }
        return null;
    };
    if (globalThis.DocumentFragment && globalThis.DocumentFragment.prototype) {
        globalThis.DocumentFragment.prototype.closest = function(sel) {
            if (arguments.length === 0 || sel === undefined) {
                throw new TypeError("Failed to execute 'closest': 1 argument required, but only 0 present.");
            }
            return null;
        };
    }
    if (typeof globalThis.Window !== 'undefined' && globalThis.Window.prototype) {
        globalThis.Window.prototype.closest = function(sel) {
            if (arguments.length === 0 || sel === undefined) {
                throw new TypeError("Failed to execute 'closest': 1 argument required, but only 0 present.");
            }
            return null;
        };
    }
    globalThis.Document.prototype.replaceChildren = function() {
        if (typeof _doReplaceChildren === 'function') {
            return _doReplaceChildren(this, arguments, true);
        } else if (typeof globalThis !== 'undefined' && globalThis._doReplaceChildren) {
            return globalThis._doReplaceChildren(this, arguments, true);
        }
    };

    var _shadowRootCtor = function ShadowRoot() {};
    _shadowRootCtor.prototype = Object.create(globalThis.DocumentFragment.prototype);
    _shadowRootCtor.prototype.setHTMLUnsafe = function(html) {
        if (arguments.length === 0) throw new TypeError("Failed to execute 'setHTMLUnsafe' on 'ShadowRoot': 1 argument required, but only 0 present.");
        this.innerHTML = String(html);
    };
    Object.defineProperty(_shadowRootCtor.prototype, 'adoptedStyleSheets', {
        get: function() {
            if (!this._adoptedStyleSheets) this._adoptedStyleSheets = [];
            return this._adoptedStyleSheets;
        },
        set: function(sheets) {
            if (typeof globalThis._setAdoptedForTarget === 'function') {
                globalThis._setAdoptedForTarget(this, sheets);
            } else {
                this._adoptedStyleSheets = Array.isArray(sheets) ? sheets.slice() : [];
            }
        },
        configurable: true,
        enumerable: true
    });

    Object.defineProperty(globalThis, 'ShadowRoot', {
        get: function() { return _shadowRootCtor; },
        set: function(c) {
            _shadowRootCtor = c;
        },
        configurable: true
    });
    if (!globalThis.DOMImplementation) globalThis.DOMImplementation = function() {};
    globalThis.CharacterData = function() { throw new TypeError("Illegal constructor"); };
    globalThis.CharacterData.prototype = Object.create(globalThis.Node.prototype);
    globalThis.CharacterData.prototype.constructor = globalThis.CharacterData;
    Object.defineProperty(globalThis.CharacterData.prototype, 'data', {
        get: function() {
            if (this === globalThis.CharacterData.prototype || (globalThis.Comment && this === globalThis.Comment.prototype) || (globalThis.Text && this === globalThis.Text.prototype)) {
                throw new TypeError("Illegal invocation: 'get data' called on prototype");
            }
            if (this._data !== undefined) return this._data;
            if (this._nodeId !== undefined && typeof _getNodeValue === 'function') {
                var v = _getNodeValue(this._nodeId);
                if (v !== null && v !== undefined) return v;
            }
            return (this._nodeValue !== undefined && this._nodeValue !== null) ? this._nodeValue : '';
        },
        set: function(val) {
            var oldVal = this.data;
            var str = val === null ? '' : String(val);
            this._data = str;
            this._nodeValue = str;
            if (this._nodeId !== undefined && typeof _setNodeValue === 'function') _setNodeValue(this._nodeId, str);
            if (this.parentNode && this.parentNode._sheet) {
                this.parentNode._sheet._hasManualRules = false;
            }
            if (typeof globalThis !== 'undefined' && globalThis._reportDOMMutation) {
                globalThis._reportDOMMutation({ type: 'characterData', target: this, oldValue: oldVal });
            }
        },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(globalThis.CharacterData.prototype, 'nodeValue', {
        get: function() { return this.data; },
        set: function(val) { this.data = val; },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(globalThis.CharacterData.prototype, 'textContent', {
        get: function() { return (typeof _defaultGetTextContent === 'function') ? _defaultGetTextContent(this) : this.data; },
        set: function(val) {
            if (typeof _defaultSetTextContent === 'function') {
                _defaultSetTextContent(this, val);
            } else {
                this.data = (val === null || val === undefined) ? '' : String(val);
            }
        },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(globalThis.CharacterData.prototype, 'length', {
        get: function() { return (this.data || '').length; },
        configurable: true
    });
    globalThis.CharacterData.prototype.substringData = function(offset, count) {
        if (arguments.length < 2) throw new TypeError("Failed to execute 'substringData': 2 arguments required");
        var str = this.data || '', uOffset = offset >>> 0, uCount = count >>> 0;
        if (uOffset > str.length) throw new ((globalThis && globalThis.DOMException) ? globalThis.DOMException : (typeof DOMException !== 'undefined' ? DOMException : Error))("The index is not in the allowed range.", "IndexSizeError");
        return str.substring(uOffset, uOffset + uCount);
    };
    globalThis.CharacterData.prototype.appendData = function(data) {
        if (arguments.length < 1) throw new TypeError("Failed to execute 'appendData': 1 argument required");
        this.data = (this.data || '') + String(data);
    };
    globalThis.CharacterData.prototype.insertData = function(offset, data) {
        if (arguments.length < 2) throw new TypeError("Failed to execute 'insertData': 2 arguments required");
        this.replaceData(offset, 0, data);
    };
    globalThis.CharacterData.prototype.deleteData = function(offset, count) {
        if (arguments.length < 2) throw new TypeError("Failed to execute 'deleteData': 2 arguments required");
        this.replaceData(offset, count, '');
    };
    globalThis.CharacterData.prototype.replaceData = function(offset, count, data) {
        if (arguments.length < 3) throw new TypeError("Failed to execute 'replaceData': 3 arguments required");
        var str = this.data || '', uOffset = offset >>> 0, uCount = count >>> 0;
        if (uOffset > str.length) throw new ((globalThis && globalThis.DOMException) ? globalThis.DOMException : (typeof DOMException !== 'undefined' ? DOMException : Error))("The index is not in the allowed range.", "IndexSizeError");
        if (uOffset + uCount > str.length) uCount = str.length - uOffset;
        if (typeof _adjustRangesForReplaceData === 'function') {
            _adjustRangesForReplaceData(this, uOffset, uCount);
        }
        this.data = str.substring(0, uOffset) + String(data) + str.substring(uOffset + uCount);
    };
    globalThis.Text = function(data) {
        var str = (data === undefined) ? "" : String(data);
        if (typeof globalThis._origCTN === 'function' && typeof _wrapElement === 'function') {
            var nid = globalThis._origCTN(str);
            if (nid > 0) {
                return _wrapElement(nid);
            }
        }
        var t = Object.create(globalThis.Text.prototype);
        t.nodeType = 3;
        t.nodeName = "#text";
        t.ownerDocument = (typeof document !== 'undefined') ? document : null;
        t.data = str;
        return t;
    };
    globalThis.Text.prototype = Object.create(globalThis.CharacterData.prototype);
    globalThis.Text.prototype.constructor = globalThis.Text;
    globalThis.Text.prototype.splitText = function(offset) {
        if (arguments.length < 1) throw new TypeError("Failed to execute 'splitText' on 'Text': 1 argument required");
        var str = this.data || '';
        var uOffset = offset >>> 0;
        if (uOffset > str.length) {
            var DomEx = (globalThis && globalThis.DOMException) ? globalThis.DOMException : (typeof DOMException !== 'undefined' ? DOMException : Error);
            throw new DomEx("The index is not in the allowed range.", "IndexSizeError");
        }
        var head = str.substring(0, uOffset);
        var tail = str.substring(uOffset);
        this.data = head;
        var doc = this.ownerDocument || (typeof document !== 'undefined' ? document : null);
        var newNode;
        if (this.nodeType === 4 && doc) {
            newNode = (typeof _makeCDATASectionNode === 'function')
                ? _makeCDATASectionNode(doc, tail)
                : doc.createCDATASection(tail);
        } else {
            newNode = (doc && typeof doc.createTextNode === 'function')
                ? doc.createTextNode(tail)
                : new globalThis.Text(tail);
        }
        var parent = this.parentNode || this._parentNode;
        if (parent && typeof parent.insertBefore === 'function') {
            parent.insertBefore(newNode, this.nextSibling);
        }
        if (typeof globalThis !== 'undefined' && typeof globalThis._notifyRangeSplitText === 'function') {
            globalThis._notifyRangeSplitText(this, newNode, uOffset);
        }
        return newNode;
    };
    Object.defineProperty(globalThis.Text.prototype, 'wholeText', {
        get: function() {
            var start = this;
            while (start.previousSibling && start.previousSibling.nodeType === 3) {
                start = start.previousSibling;
            }
            var text = "";
            var cur = start;
            while (cur && cur.nodeType === 3) {
                text += cur.data || "";
                cur = cur.nextSibling;
            }
            return text;
        },
        configurable: true,
        enumerable: true
    });

    globalThis.Comment = function(data) {
        var str = (data === undefined) ? "" : String(data);
        if (typeof globalThis._origCC === 'function' && typeof _wrapElement === 'function') {
            var nid = globalThis._origCC(str);
            if (nid > 0) {
                return _wrapElement(nid);
            }
        }
        var c = Object.create(globalThis.Comment.prototype);
        c.nodeType = 8;
        c.nodeName = "#comment";
        c.ownerDocument = (typeof document !== 'undefined') ? document : null;
        c.data = str;
        return c;
    };
    globalThis.Comment.prototype = Object.create(globalThis.CharacterData.prototype);
    globalThis.Comment.prototype.constructor = globalThis.Comment;

    globalThis.CDATASection = function() {};
    globalThis.CDATASection.prototype = Object.create(globalThis.Text.prototype);

    globalThis.ProcessingInstruction = function() { throw new TypeError("Illegal constructor"); };
    globalThis.ProcessingInstruction.prototype = Object.create(globalThis.CharacterData.prototype);
    globalThis.ProcessingInstruction.prototype.constructor = globalThis.ProcessingInstruction;
    Object.defineProperty(globalThis.ProcessingInstruction.prototype, 'target', {
        get: function() {
            if (this === globalThis.ProcessingInstruction.prototype) throw new TypeError("Illegal invocation: 'get target' called on prototype");
            return this._target || '';
        },
        configurable: true,
        enumerable: true
    });

    function _escapePiAttrVal(v) {
        return String(v)
            .replace(/&/g, '&amp;')
            .replace(/"/g, '&quot;')
            .replace(/</g, '&lt;')
            .replace(/>/g, '&gt;');
    }

    function _unescapePiAttrVal(v) {
        return String(v)
            .replace(/&#x([0-9a-fA-F]+);/g, function(_, hex) {
                return String.fromCodePoint(parseInt(hex, 16));
            })
            .replace(/&#([0-9]+);/g, function(_, dec) {
                return String.fromCodePoint(parseInt(dec, 10));
            })
            .replace(/&quot;/g, '"')
            .replace(/&apos;/g, "'")
            .replace(/&lt;/g, '<')
            .replace(/&gt;/g, '>')
            .replace(/&amp;/g, '&');
    }

    Object.defineProperty(globalThis.ProcessingInstruction.prototype, 'sheet', {
        get: function() {
            if (this === globalThis.ProcessingInstruction.prototype) throw new TypeError("Illegal invocation: 'get sheet' called on prototype");
            if (this.target !== 'xml-stylesheet') return null;
            if (this._sheet) return this._sheet;
            var href = this.getAttribute ? this.getAttribute('href') : null;
            var type = this.getAttribute ? this.getAttribute('type') : null;
            var title = this.getAttribute ? this.getAttribute('title') : null;
            var media = this.getAttribute ? this.getAttribute('media') : null;
            var sheet = {
                ownerNode: this,
                href: href || null,
                type: type || 'text/css',
                title: title || null,
                media: { mediaText: media || '' },
                disabled: false,
                cssRules: [],
                insertRule: function() { return 0; },
                deleteRule: function() {}
            };
            if (globalThis.CSSStyleSheet) Object.setPrototypeOf(sheet, globalThis.CSSStyleSheet.prototype);
            this._sheet = sheet;
            return sheet;
        },
        configurable: true,
        enumerable: true
    });

    function _parsePiAttrs(dataStr) {
        if (typeof dataStr !== 'string') return null;
        var str = dataStr.trim();
        if (!str) return [];
        var res = [];
        var i = 0;
        var len = str.length;
        while (i < len) {
            while (i < len && str.charCodeAt(i) <= 0x20) i++;
            if (i >= len) break;
            var startName = i;
            while (i < len && str[i] !== '=' && str[i] !== '>' && str[i] !== '/' && str.charCodeAt(i) > 0x20) {
                i++;
            }
            var name = str.substring(startName, i);
            if (!name || i >= len || str[i] !== '=') return null;
            i++;
            if (i >= len) return null;
            var quote = str[i];
            if (quote !== '"' && quote !== "'") return null;
            i++;
            var startVal = i;
            while (i < len && str[i] !== quote) {
                i++;
            }
            if (i >= len) return null;
            var rawVal = str.substring(startVal, i);
            i++;
            if (i < len && str.charCodeAt(i) > 0x20) {
                return null;
            }
            res.push({ name: name, value: _unescapePiAttrVal(rawVal) });
        }
        return res;
    }

    function _validatePiAttrName(name) {
        var DomEx = (globalThis && globalThis.DOMException) ? globalThis.DOMException : (typeof DOMException !== 'undefined' ? DOMException : Error);
        if (!name || typeof name !== 'string') {
            throw new DomEx("The attribute name provided is invalid.", "InvalidCharacterError");
        }
        for (var i = 0; i < name.length; i++) {
            var cp = name.charCodeAt(i);
            if (cp === 0 || cp === 0x3D || cp === 0x3E || cp === 0x2F || cp <= 0x20 || cp === 0x7F) {
                throw new DomEx("The attribute name provided contains invalid characters: " + name, "InvalidCharacterError");
            }
        }
    }

    globalThis.ProcessingInstruction.prototype.hasAttributes = function() {
        if (this === globalThis.ProcessingInstruction.prototype) throw new TypeError("Illegal invocation");
        var list = _parsePiAttrs(this.data);
        return list !== null && list.length > 0;
    };

    globalThis.ProcessingInstruction.prototype.getAttributeNames = function() {
        if (this === globalThis.ProcessingInstruction.prototype) throw new TypeError("Illegal invocation");
        var list = _parsePiAttrs(this.data);
        if (!list) return [];
        var seen = {};
        var names = [];
        for (var i = 0; i < list.length; i++) {
            if (!seen[list[i].name]) {
                seen[list[i].name] = true;
                names.push(list[i].name);
            }
        }
        return names;
    };

    globalThis.ProcessingInstruction.prototype.getAttribute = function(name) {
        if (this === globalThis.ProcessingInstruction.prototype) throw new TypeError("Illegal invocation");
        var list = _parsePiAttrs(this.data);
        if (!list) return null;
        var n = String(name);
        for (var i = 0; i < list.length; i++) {
            if (list[i].name === n) return list[i].value;
        }
        return null;
    };

    globalThis.ProcessingInstruction.prototype.hasAttribute = function(name) {
        if (this === globalThis.ProcessingInstruction.prototype) throw new TypeError("Illegal invocation");
        return this.getAttribute(name) !== null;
    };

    globalThis.ProcessingInstruction.prototype.setAttribute = function(name, value) {
        if (this === globalThis.ProcessingInstruction.prototype) throw new TypeError("Illegal invocation");
        var n = String(name);
        _validatePiAttrName(n);
        var v = String(value);
        var list = _parsePiAttrs(this.data);
        if (!list) list = [];
        var found = false;
        var newList = [];
        for (var i = 0; i < list.length; i++) {
            if (list[i].name === n) {
                if (!found) {
                    newList.push({ name: n, value: v });
                    found = true;
                }
            } else {
                newList.push(list[i]);
            }
        }
        if (!found) {
            newList.push({ name: n, value: v });
        }
        var serialized = newList.map(function(a) {
            return a.name + '="' + _escapePiAttrVal(a.value) + '"';
        }).join(' ');
        this.data = serialized;
    };

    globalThis.ProcessingInstruction.prototype.removeAttribute = function(name) {
        if (this === globalThis.ProcessingInstruction.prototype) throw new TypeError("Illegal invocation");
        var n = String(name);
        var list = _parsePiAttrs(this.data);
        if (!list) return;
        var filtered = list.filter(function(a) { return a.name !== n; });
        var serialized = filtered.map(function(a) {
            return a.name + '="' + _escapePiAttrVal(a.value) + '"';
        }).join(' ');
        this.data = serialized;
    };

    globalThis.ProcessingInstruction.prototype.toggleAttribute = function(name, force) {
        if (this === globalThis.ProcessingInstruction.prototype) throw new TypeError("Illegal invocation");
        var n = String(name);
        _validatePiAttrName(n);
        if (force === undefined) {
            if (this.hasAttribute(n)) {
                this.removeAttribute(n);
                return false;
            } else {
                this.setAttribute(n, "");
                return true;
            }
        } else if (force) {
            if (!this.hasAttribute(n)) {
                this.setAttribute(n, "");
            }
            return true;
        } else {
            if (this.hasAttribute(n)) {
                this.removeAttribute(n);
            }
            return false;
        }
    };
    globalThis.DocumentType = function() { throw new TypeError("Illegal constructor"); };
    globalThis.DocumentType.prototype = Object.create(globalThis.Node.prototype);
    globalThis.DocumentType.prototype.constructor = globalThis.DocumentType;
    Object.defineProperty(globalThis.DocumentType.prototype, 'name', { get: function() { return (this._name !== undefined) ? this._name : ((this._nodeId !== undefined && typeof _getNodeName === 'function') ? _getNodeName(this._nodeId) : ''); }, configurable: true, enumerable: true });
    Object.defineProperty(globalThis.DocumentType.prototype, 'publicId', { get: function() { return (this._publicId !== undefined) ? this._publicId : ((this._nodeId !== undefined && typeof _getDoctypePublicId === 'function') ? _getDoctypePublicId(this._nodeId) : ''); }, configurable: true, enumerable: true });
    Object.defineProperty(globalThis.DocumentType.prototype, 'systemId', { get: function() { return (this._systemId !== undefined) ? this._systemId : ((this._nodeId !== undefined && typeof _getDoctypeSystemId === 'function') ? _getDoctypeSystemId(this._nodeId) : ''); }, configurable: true, enumerable: true });
    Object.defineProperty(globalThis.DocumentType.prototype, 'nodeName', { get: function() { return this.name; }, configurable: true, enumerable: true });
    Object.defineProperty(globalThis.DocumentType.prototype, 'nodeType', { get: function() { if (this === globalThis.DocumentType.prototype) throw new TypeError("Illegal invocation: 'get nodeType' called on prototype"); return 10; }, configurable: true, enumerable: true });
    globalThis.XMLDocument = function() {};
    globalThis.XMLDocument.prototype = Object.create(globalThis.Document.prototype);
    globalThis.XMLDocument.prototype.constructor = globalThis.XMLDocument;

    if (globalThis.Document && globalThis.Document.prototype) {
        if (globalThis._docCreateAttribute) globalThis.Document.prototype.createAttribute = globalThis._docCreateAttribute;
        if (globalThis._docCreateAttributeNS) globalThis.Document.prototype.createAttributeNS = globalThis._docCreateAttributeNS;
        if (globalThis._createElementNS) {
            globalThis.Document.prototype.createElementNS = function(ns, tag) {
                return globalThis._createElementNS(this, ns, tag);
            };
        }
        if (globalThis._createElementXML) {
            globalThis.Document.prototype.createElement = function(tag) {
                var isXmlDoc = this._isXml || (this.contentType && this.contentType !== 'text/html');
                if (isXmlDoc) return globalThis._createElementXML(this, tag);
                var el = (typeof document !== 'undefined' && document.createElement) ? document.createElement(tag) : null;
                if (el) { el._ownerDocument = this; el.ownerDocument = this; }
                return el;
            };
        }
    }

    function _findViablePreviousSibling(node, args) {
        var cur = node.previousSibling;
        while (cur) {
            var inArgs = false;
            for (var i = 0; i < args.length; i++) {
                if (args[i] === cur || (cur._nodeId !== undefined && args[i] && args[i]._nodeId === cur._nodeId)) {
                    inArgs = true;
                    break;
                }
            }
            if (!inArgs) return cur;
            cur = cur.previousSibling;
        }
        return null;
    }

    function _findViableNextSibling(node, args) {
        var cur = node.nextSibling;
        while (cur) {
            var inArgs = false;
            for (var i = 0; i < args.length; i++) {
                if (args[i] === cur || (cur._nodeId !== undefined && args[i] && args[i]._nodeId === cur._nodeId)) {
                    inArgs = true;
                    break;
                }
            }
            if (!inArgs) return cur;
            cur = cur.nextSibling;
        }
        return null;
    }

    ['before', 'after', 'replaceWith', 'remove'].forEach(function(m) {
        var fn = function() {
            var parent = this.parentElement || this.parentNode;
            if (!parent) return;
            if (m === 'remove') {
                parent.removeChild(this);
                return;
            }
            var viablePrev = (m === 'before') ? _findViablePreviousSibling(this, arguments) : null;
            var viableNext = (m === 'after' || m === 'replaceWith') ? _findViableNextSibling(this, arguments) : null;
            var insertNode;
            if (arguments.length === 1 && arguments[0] && typeof arguments[0] === 'object' && (arguments[0]._nodeId !== undefined || arguments[0].nodeType !== undefined)) {
                insertNode = arguments[0];
            } else {
                var frag = document.createDocumentFragment();
                for (var i = 0; i < arguments.length; i++) {
                    var arg = arguments[i];
                    var n = (arg && (arg.nodeType !== undefined || arg._nodeId !== undefined))
                        ? arg
                        : document.createTextNode(String(arg));
                    frag.appendChild(n);
                }
                insertNode = frag;
            }
            if (m === 'before') {
                if (this.parentNode === parent) {
                    parent.insertBefore(insertNode, this);
                } else {
                    var ref = viablePrev ? viablePrev.nextSibling : parent.firstChild;
                    parent.insertBefore(insertNode, ref);
                }
            } else if (m === 'after') {
                parent.insertBefore(insertNode, viableNext);
            } else if (m === 'replaceWith') {
                if (this.parentNode === parent) {
                    parent.insertBefore(insertNode, this);
                    if (this.parentNode === parent) {
                        parent.removeChild(this);
                    }
                } else {
                    parent.insertBefore(insertNode, viableNext);
                }
            }
        };
        globalThis.CharacterData.prototype[m] = fn;
        globalThis.DocumentType.prototype[m] = fn;
    });
    globalThis.HTMLCollection = function HTMLCollection() {
        throw new TypeError("Illegal constructor");
    };
    globalThis.HTMLCollection.prototype = Object.create(Object.prototype);
    globalThis.HTMLCollection.prototype.constructor = globalThis.HTMLCollection;
    Object.defineProperty(globalThis.HTMLCollection.prototype, 'length', {
        get: function() {
            if (!globalThis._htmlCollectionInstances || !globalThis._htmlCollectionInstances.has(this)) {
                throw new TypeError("Failed to read the 'length' property from 'HTMLCollection': Illegal invocation");
            }
            return this.length;
        },
        enumerable: true,
        configurable: true
    });
    Object.defineProperty(globalThis.HTMLCollection.prototype, 'item', {
        value: function(index) {
            var i = index >>> 0;
            return (i < this.length) ? this[i] : null;
        },
        writable: true,
        enumerable: false,
        configurable: true
    });
    Object.defineProperty(globalThis.HTMLCollection.prototype, 'namedItem', {
        value: function(name) {
            var str = String(name);
            if (str === '') return null;
            for (var i = 0; i < this.length; i++) {
                var el = this[i];
                if (el) {
                    var elId = (el.getAttribute && typeof el.getAttribute === 'function') ? el.getAttribute('id') : el.id;
                    if (elId === str) return el;
                    var elNs = (el.namespaceURI !== undefined) ? el.namespaceURI : 'http://www.w3.org/1999/xhtml';
                    if (elNs === 'http://www.w3.org/1999/xhtml' && el.getAttribute && typeof el.getAttribute === 'function' && el.getAttribute('name') === str) {
                        return el;
                    }
                }
            }
            return null;
        },
        writable: true,
        enumerable: false,
        configurable: true
    });
    globalThis.HTMLCollection.prototype[Symbol.iterator] = function() {
        var i = 0;
        var self = this;
        return {
            next: function() {
                if (i < self.length) {
                    return { value: self[i++], done: false };
                }
                return { value: undefined, done: true };
            }
        };
    };
    globalThis.HTMLCollection.prototype[Symbol.toStringTag] = 'HTMLCollection';

    globalThis.NodeList = function() {};
    globalThis.NodeList.prototype = Object.create(Object.prototype);
    globalThis.NodeList.prototype.item = function(index) {
        var i = Number(index);
        return (i >= 0 && i < this.length) ? this[i] : null;
    };
    globalThis.NodeList.prototype.forEach = Array.prototype.forEach;
    globalThis.NodeList.prototype.entries = Array.prototype.entries;
    globalThis.NodeList.prototype.keys = Array.prototype.keys;
    globalThis.NodeList.prototype.values = Array.prototype.values;
    globalThis.NodeList.prototype[Symbol.iterator] = Array.prototype[Symbol.iterator];
    globalThis.NodeList.prototype[Symbol.toStringTag] = 'NodeList';
    if (typeof globalThis.NodeFilter === 'undefined') {
        globalThis.NodeFilter = {
            FILTER_ACCEPT:1, FILTER_REJECT:2, FILTER_SKIP:3,
            SHOW_ALL:4294967295, SHOW_ELEMENT:1, SHOW_ATTRIBUTE:2, SHOW_TEXT:4,
            SHOW_COMMENT:128, SHOW_DOCUMENT:256, SHOW_DOCUMENT_FRAGMENT:1024
        };
    }
    function DOMRectReadOnly(x, y, width, height) {
        this.x = Number(x) || 0;
        this.y = Number(y) || 0;
        this.width = Number(width) || 0;
        this.height = Number(height) || 0;
    }
    Object.defineProperties(DOMRectReadOnly.prototype, {
        top:    { get: function() { return this.y; }, enumerable: true },
        left:   { get: function() { return this.x; }, enumerable: true },
        right:  { get: function() { return this.x + this.width; }, enumerable: true },
        bottom: { get: function() { return this.y + this.height; }, enumerable: true }
    });
    DOMRectReadOnly.prototype.toJSON = function() {
        return { x: this.x, y: this.y, width: this.width, height: this.height, top: this.top, left: this.left, right: this.right, bottom: this.bottom };
    };
    DOMRectReadOnly.fromRect = function(other) {
        return new DOMRectReadOnly(other ? other.x : 0, other ? other.y : 0, other ? other.width : 0, other ? other.height : 0);
    };
    DOMRectReadOnly.prototype[Symbol.toStringTag] = 'DOMRectReadOnly';
    globalThis.DOMRectReadOnly = DOMRectReadOnly;

    function DOMRect(x, y, width, height) {
        this.x = Number(x) || 0;
        this.y = Number(y) || 0;
        this.width = Number(width) || 0;
        this.height = Number(height) || 0;
    }
    DOMRect.prototype = Object.create(DOMRectReadOnly.prototype);
    DOMRect.prototype.constructor = DOMRect;
    DOMRect.fromRect = function(other) {
        return new DOMRect(other ? other.x : 0, other ? other.y : 0, other ? other.width : 0, other ? other.height : 0);
    };
    DOMRect.prototype[Symbol.toStringTag] = 'DOMRect';
    globalThis.DOMRect = DOMRect;

    function DOMRectList(rects) {
        var arr = rects || [];
        this.length = arr.length;
        for (var i = 0; i < arr.length; i++) {
            this[i] = arr[i];
        }
    }
    DOMRectList.prototype.item = function(index) {
        var i = Number(index);
        return (i >= 0 && i < this.length) ? this[i] : null;
    };
    DOMRectList.prototype[Symbol.iterator] = function() {
        var self = this;
        var idx = 0;
        return {
            next: function() {
                if (idx < self.length) {
                    return { value: self[idx++], done: false };
                } else {
                    return { value: undefined, done: true };
                }
            }
        };
    };
    DOMRectList.prototype[Symbol.toStringTag] = 'DOMRectList';
    globalThis.DOMRectList = DOMRectList;
    globalThis.DOMPoint = function(x,y,z,w) { this.x=x||0; this.y=y||0; this.z=z||0; this.w=w!==undefined?w:1; };
    globalThis.DOMMatrix = function() {
        this.a=1; this.b=0; this.c=0; this.d=1; this.e=0; this.f=0;
        this.is2D=true; this.isIdentity=true;
        this.transformPoint=function(p){ return p; };
        this.multiply=function(){ return this; };
        this.inverse=function(){ return this; };
    };

    if (typeof globalThis._bindElementPrototype === 'function') {
        if (globalThis.Element && globalThis.Element.prototype) globalThis._bindElementPrototype(globalThis.Element.prototype);
        if (globalThis.HTMLElement && globalThis.HTMLElement.prototype) globalThis._bindElementPrototype(globalThis.HTMLElement.prototype);
        if (globalThis.SVGElement && globalThis.SVGElement.prototype) globalThis._bindElementPrototype(globalThis.SVGElement.prototype);
    }
