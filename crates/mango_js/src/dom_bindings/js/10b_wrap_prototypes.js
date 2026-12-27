    // Element wrappers are built from one ~3k-line object literal, so every
    // instance used to allocate its own copy of several hundred accessors
    // (~35 KB per node). Wrappers of the same namespace+tag differ only in
    // `_nodeId` and `_listeners`, so keep one descriptor bag per tag and build
    // later wrappers as thin objects inheriting from it. Without this, pages
    // touching tens of thousands of nodes reach the V8 heap limit.
    var _sharedWrapperProtos = Object.create(null);
    var _nodeCreationRealms = Object.create(null);

    globalThis._setNodeCreationRealm = function(nodeId, realm) {
        if (nodeId !== undefined && nodeId !== null && nodeId > 0 && realm && realm !== globalThis && realm !== globalThis.window) {
            _nodeCreationRealms[nodeId] = realm;
        }
    };
    globalThis._getNodeCreationRealm = function(nodeId) {
        return (nodeId !== undefined && nodeId !== null) ? (_nodeCreationRealms[nodeId] || null) : null;
    };

    function _sharedWrapperKey(nodeId) {
        if (typeof _getNodeType !== 'function') return null;
        var r = _nodeCreationRealms[nodeId];
        var rPrefix = (r && r._realmId) ? ('r' + r._realmId + '|') : '';
        var nt = _getNodeType(nodeId);
        if (nt === 1) {
            var tag = (typeof _getTagName === 'function' ? _getTagName(nodeId) : '') || '';
            tag = tag.toLowerCase();
            if (!tag) return null;
            // Custom element instances carry their own prototype; never share those.
            if (globalThis.customElements && globalThis.customElements.get && globalThis.customElements.get(tag)) return null;
            var ns = (typeof _getElementNamespace === 'function' ? _getElementNamespace(nodeId) : '') || '';
            return rPrefix + ns + '|1|' + tag;
        }
        // Text, Document and DocumentFragment wrappers only differ by node id,
        // so they can share one bag per node type too. Comments and doctypes are
        // excluded: their wrappers carry per-instance PI/doctype data.
        if (nt === 11) {
            if (typeof _getShadowHost === 'function' && _getShadowHost(nodeId)) {
                return rPrefix + 'nt:11:shadow';
            }
            return rPrefix + 'nt:11';
        }
        if (nt === 3 || nt === 9) return rPrefix + 'nt:' + nt;
        return null;
    }

    function _sharedElementWrapperProto(nodeId) {
        var key = _sharedWrapperKey(nodeId);
        return key ? (_sharedWrapperProtos[key] || null) : null;
    }

    function _registerWrapperProto(nodeId, el) {
        var key = _sharedWrapperKey(nodeId);
        if (!key || _sharedWrapperProtos[key]) return;
        var descs = Object.getOwnPropertyDescriptors(el);
        // Per-instance state must never leak into the shared bag.
        delete descs._nodeId;
        delete descs._listeners;
        delete descs._creationRealm;
        delete descs._ownerDocument;
        delete descs._isPI;
        delete descs._target;
        delete descs._data;
        var proto = Object.create(Object.getPrototypeOf(el));
        Object.defineProperties(proto, descs);
        Object.defineProperty(proto, '_isSharedWrapperProto', {
            value: true,
            enumerable: false,
            configurable: true,
            writable: false
        });
        _sharedWrapperProtos[key] = proto;
    }

    function _rebindWrapperRealm(targetEl, realm) {
        if (!targetEl || typeof targetEl !== 'object' || !realm) return;
        targetEl._creationRealm = realm;
        if (targetEl._nodeId !== undefined && typeof globalThis._setNodeCreationRealm === 'function') {
            globalThis._setNodeCreationRealm(targetEl._nodeId, realm);
        }
        var curProto = Object.getPrototypeOf(targetEl);
        if (curProto && curProto._isSharedWrapperProto) {
            var key = (targetEl._nodeId !== undefined) ? _sharedWrapperKey(targetEl._nodeId) : null;
            var existing = key ? _sharedWrapperProtos[key] : null;
            if (existing) {
                Object.setPrototypeOf(targetEl, existing);
                return;
            }
            // Compute the interface prototype in the target realm using a lightweight probe,
            // then clone the shared accessor bag on top so getters like `innerHTML` stay intact.
            var probe = {
                _nodeId: targetEl._nodeId,
                _creationRealm: realm,
                _ownerDocument: targetEl._ownerDocument,
                _namespaceURI: targetEl._namespaceURI,
                localName: targetEl.localName,
                tagName: targetEl.tagName,
                nodeType: targetEl.nodeType
            };
            _ensureWrapperPrototype(probe);
            var ifaceProto = Object.getPrototypeOf(probe);
            var bag = Object.create(ifaceProto || Object.prototype);
            Object.defineProperties(bag, Object.getOwnPropertyDescriptors(curProto));
            if (key) {
                _sharedWrapperProtos[key] = bag;
            }
            Object.setPrototypeOf(targetEl, bag);
            return;
        }
        try {
            Object.setPrototypeOf(targetEl, Object.prototype);
            _ensureWrapperPrototype(targetEl);
        } catch(e) {}
    }
    globalThis._rebindWrapperRealm = _rebindWrapperRealm;

    function _ensureWrapperPrototype(targetEl) {
        if (!targetEl || typeof targetEl !== 'object') return;
        var curProto = Object.getPrototypeOf(targetEl);
        if (curProto && curProto !== Object.prototype) return;
        var tag = targetEl.localName ? targetEl.localName.toLowerCase() : (targetEl.tagName ? targetEl.tagName.toLowerCase() : '');
        if (tag.indexOf(':') !== -1) tag = tag.split(':')[1];
        var nt = targetEl.nodeType;
        var pId = (typeof _getParentNode === 'function' && targetEl._nodeId !== undefined) ? _getParentNode(targetEl._nodeId) : null;
        var pNode = (pId !== null && typeof _getCachedWrapper === 'function') ? _getCachedWrapper(pId) : (targetEl._parentNode || null);
        var pDoc = targetEl._ownerDocument || targetEl.ownerDocument || (pNode ? (pNode._ownerDocument || pNode.ownerDocument) : null) || (typeof document !== 'undefined' ? document : null);
        if (!targetEl._creationRealm) {
            var explicitRealm = (targetEl._nodeId !== undefined) ? _nodeCreationRealms[targetEl._nodeId] : null;
            targetEl._creationRealm = explicitRealm
                || (pNode && pNode._lastInnerHTMLRealm)
                || (targetEl._ownerDocument && (targetEl._ownerDocument._creationRealm || targetEl._ownerDocument.defaultView))
                || (pDoc && (pDoc._creationRealm || pDoc.defaultView))
                || (typeof globalThis !== 'undefined' ? globalThis : null);
        }
        var realm = targetEl._creationRealm || (typeof globalThis !== 'undefined' ? globalThis : null);
        if (realm) {
            if (nt === 11) {
                var isShadow = (typeof _getShadowHost === 'function' && targetEl._nodeId !== undefined && _getShadowHost(targetEl._nodeId));
                var srCtor = isShadow ? (realm.ShadowRoot || globalThis.ShadowRoot) : null;
                var dfCtor = realm.DocumentFragment || globalThis.DocumentFragment;
                var fragProto = (srCtor && srCtor.prototype) || (dfCtor && dfCtor.prototype);
                if (fragProto) Object.setPrototypeOf(targetEl, fragProto);
            } else if (nt === 9 && (realm.Document || globalThis.Document)) {
                Object.setPrototypeOf(targetEl, (realm.Document || globalThis.Document).prototype);
            } else if (nt === 3 && (realm.Text || globalThis.Text)) {
                Object.setPrototypeOf(targetEl, (realm.Text || globalThis.Text).prototype);
            } else if (nt === 8 && (realm.Comment || globalThis.Comment)) {
                var isXmlDoc = !!(pDoc && (pDoc._isXml || pDoc.contentType === 'application/xhtml+xml' || pDoc.contentType === 'application/xml' || pDoc.contentType === 'image/svg+xml'));
                var commentText = (typeof _getNodeValue === 'function' && targetEl._nodeId !== undefined) ? (_getNodeValue(targetEl._nodeId) || '') : (targetEl._nodeValue || '');
                var isPI = targetEl._isPI || (isXmlDoc && commentText.length >= 2 && commentText.charAt(0) === '?' && commentText.charAt(commentText.length - 1) === '?');
                if (isPI && (realm.ProcessingInstruction || globalThis.ProcessingInstruction)) {
                    targetEl._isPI = true;
                    if (!targetEl._target) {
                        var inner = commentText.substring(1, commentText.length - 1).trim();
                        var spaceIdx = inner.indexOf(' ');
                        if (spaceIdx !== -1) {
                            targetEl._target = inner.substring(0, spaceIdx);
                            targetEl._data = inner.substring(spaceIdx + 1);
                        } else {
                            targetEl._target = inner;
                            targetEl._data = '';
                        }
                    }
                    Object.setPrototypeOf(targetEl, (realm.ProcessingInstruction || globalThis.ProcessingInstruction).prototype);
                } else {
                    Object.setPrototypeOf(targetEl, (realm.Comment || globalThis.Comment).prototype);
                }
            } else if (nt === 7 && (realm.ProcessingInstruction || globalThis.ProcessingInstruction)) {
                Object.setPrototypeOf(targetEl, (realm.ProcessingInstruction || globalThis.ProcessingInstruction).prototype);
            } else if (nt === 10 && (realm.DocumentType || globalThis.DocumentType)) {
                delete targetEl.name;
                Object.setPrototypeOf(targetEl, (realm.DocumentType || globalThis.DocumentType).prototype);
            } else {
                var elNs = targetEl._namespaceURI || targetEl.namespaceURI || (typeof _getElementNamespace === 'function' && targetEl._nodeId !== undefined ? _getElementNamespace(targetEl._nodeId) : '') || '';
                if (elNs === 'http://www.w3.org/2000/svg') {
                    var _svgToCtor = { 'a': 'SVGAElement', 'svg': 'SVGSVGElement', 'use': 'SVGUseElement', 'g': 'SVGGElement', 'path': 'SVGPathElement', 'circle': 'SVGCircleElement', 'rect': 'SVGRectElement', 'text': 'SVGTextElement', 'tspan': 'SVGTextContentElement' };
                    var svgName = _svgToCtor[tag] || 'SVGElement';
                    var svgCtor = (realm[svgName] || globalThis[svgName] || globalThis.SVGElement || globalThis.Element);
                    if (svgCtor && svgCtor.prototype) Object.setPrototypeOf(targetEl, svgCtor.prototype);
                } else if (elNs === 'http://www.w3.org/1998/Math/MathML') {
                    var mathCtor = (realm.MathMLElement || globalThis.MathMLElement || realm.Element || globalThis.Element);
                    if (mathCtor && mathCtor.prototype) Object.setPrototypeOf(targetEl, mathCtor.prototype);
                } else if (elNs && elNs !== 'http://www.w3.org/1999/xhtml') {
                    var baseElCtor = (realm.Element || globalThis.Element);
                    if (baseElCtor && baseElCtor.prototype) Object.setPrototypeOf(targetEl, baseElCtor.prototype);
                } else {
                    var customCtor = (globalThis.customElements && globalThis.customElements.get) ? globalThis.customElements.get(tag) : null;
                    if (customCtor && customCtor.prototype) {
                        Object.setPrototypeOf(targetEl, customCtor.prototype);
                        if (!customCtor.prototype.hasOwnProperty('constructor')) {
                            try { customCtor.prototype.constructor = customCtor; } catch(e) {}
                        }
                    } else {
                        var _tagToCtorName = {
                            'template': 'HTMLTemplateElement', 'slot': 'HTMLSlotElement', 'dialog': 'HTMLDialogElement',
                            'progress': 'HTMLProgressElement', 'meter': 'HTMLMeterElement', 'output': 'HTMLOutputElement',
                            'datalist': 'HTMLDataListElement', 'map': 'HTMLMapElement', 'area': 'HTMLAreaElement',
                            'object': 'HTMLObjectElement', 'embed': 'HTMLEmbedElement', 'ruby': 'HTMLRubyElement',
                            'img': 'HTMLImageElement', 'iframe': 'HTMLIFrameElement', 'canvas': 'HTMLCanvasElement',
                            'video': 'HTMLVideoElement', 'audio': 'HTMLAudioElement', 'input': 'HTMLInputElement',
                            'select': 'HTMLSelectElement', 'option': 'HTMLOptionElement', 'optgroup': 'HTMLOptGroupElement',
                            'form': 'HTMLFormElement', 'fieldset': 'HTMLFieldSetElement', 'legend': 'HTMLLegendElement',
                            'textarea': 'HTMLTextAreaElement', 'button': 'HTMLButtonElement', 'a': 'HTMLAnchorElement',
                            'div': 'HTMLDivElement', 'span': 'HTMLSpanElement', 'p': 'HTMLParagraphElement',
                            'h1': 'HTMLHeadingElement', 'h2': 'HTMLHeadingElement', 'h3': 'HTMLHeadingElement',
                            'h4': 'HTMLHeadingElement', 'h5': 'HTMLHeadingElement', 'h6': 'HTMLHeadingElement',
                            'ul': 'HTMLUListElement', 'ol': 'HTMLOListElement', 'li': 'HTMLLIElement',
                            'dl': 'HTMLDListElement', 'table': 'HTMLTableElement', 'tr': 'HTMLTableRowElement',
                            'td': 'HTMLTableCellElement', 'th': 'HTMLTableCellElement',
                            'tbody': 'HTMLTableSectionElement', 'thead': 'HTMLTableSectionElement', 'tfoot': 'HTMLTableSectionElement',
                            'col': 'HTMLTableColElement', 'colgroup': 'HTMLTableColElement', 'caption': 'HTMLTableCaptionElement',
                            'body': 'HTMLBodyElement', 'head': 'HTMLHeadElement', 'html': 'HTMLHtmlElement',
                            'script': 'HTMLScriptElement', 'style': 'HTMLStyleElement', 'link': 'HTMLLinkElement',
                            'meta': 'HTMLMetaElement', 'title': 'HTMLTitleElement', 'label': 'HTMLLabelElement',
                            'br': 'HTMLBRElement', 'hr': 'HTMLHRElement', 'pre': 'HTMLPreElement',
                            'details': 'HTMLDetailsElement', 'summary': 'HTMLSummaryElement', 'time': 'HTMLTimeElement',
                            'data': 'HTMLDataElement', 'source': 'HTMLSourceElement', 'picture': 'HTMLPictureElement',
                            'track': 'HTMLTrackElement', 'base': 'HTMLBaseElement', 'blockquote': 'HTMLQuoteElement',
                            'q': 'HTMLQuoteElement', 'del': 'HTMLModElement', 'ins': 'HTMLModElement',
                            'dir': 'HTMLDirectoryElement', 'font': 'HTMLFontElement', 'frame': 'HTMLFrameElement',
                            'frameset': 'HTMLFrameSetElement', 'param': 'HTMLParamElement'
                        };
                        var ctorName = _tagToCtorName[tag];
                        var ctor = ctorName ? (realm[ctorName] || globalThis[ctorName]) : null;
                        if (ctor && ctor.prototype) {
                            if (tag === 'script') {
                                delete targetEl.src;
                            }
                            Object.setPrototypeOf(targetEl, ctor.prototype);
                        } else {
                            var customCtor2 = (globalThis.customElements && globalThis.customElements.get) ? globalThis.customElements.get(tag) : null;
                            if (customCtor2 && typeof customCtor2 === 'function') {
                                if (globalThis._upgradeCustomElement && !targetEl._isCustomConstructed) {
                                    globalThis._upgradeCustomElement(targetEl, customCtor2);
                                } else if (customCtor2.prototype) {
                                    Object.setPrototypeOf(targetEl, customCtor2.prototype);
                                }
                            } else if (tag.indexOf('-') === -1 && (realm.HTMLUnknownElement || globalThis.HTMLUnknownElement)) {
                                Object.setPrototypeOf(targetEl, (realm.HTMLUnknownElement || globalThis.HTMLUnknownElement).prototype);
                            } else if (realm.HTMLElement || globalThis.HTMLElement) {
                                Object.setPrototypeOf(targetEl, (realm.HTMLElement || globalThis.HTMLElement).prototype);
                            }
                        }
                    }
                }
            }
        }
    }
    globalThis._ensureWrapperPrototype = _ensureWrapperPrototype;

    function _upgradeAllCachedWrappers() {
        if (typeof _wrapperCache === 'object' && _wrapperCache) {
            for (var k in _wrapperCache) {
                var entry = _wrapperCache[k];
                if (!entry) continue;
                var item = entry.ref ? (entry.ref.deref ? entry.ref.deref() : null) : entry.value;
                if (item) {
                    _ensureWrapperPrototype(item);
                }
            }
        }
    }
    globalThis._upgradeAllCachedWrappers = _upgradeAllCachedWrappers;
