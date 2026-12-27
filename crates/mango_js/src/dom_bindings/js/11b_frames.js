    // ── XML Parsing into Document ──────────────────────────────────────────────
    function _parseXmlToDoc(str, doc, isXhtml) {
        if (str.indexOf('\uFFFD') !== -1 || str.indexOf('\uFFFE') !== -1) {
            var badIdx = str.indexOf('\uFFFD');
            if (badIdx === -1) badIdx = str.indexOf('\uFFFE');
            str = str.substring(0, badIdx);
            if (doc) doc._hasWellFormednessError = true;
        }
        var re = /<!--[\s\S]*?-->|<!\[CDATA\[[\s\S]*?\]\]>|<!DOCTYPE[^>]*>|<\?[\s\S]*?\?>|<(\/)?([a-zA-Z0-9_\-:]+)((?:\s+[^=>\/\s]+(?:\s*=\s*(?:"[^"]*"|'[^']*'|[^\s>]+))?)*)\s*(\/?)>|([^<]+)/g;
        var stack = [doc];
        var match;
        var htmlNs = "http://www.w3.org/1999/xhtml";
        while ((match = re.exec(str)) !== null) {
            var token = match[0];
            if (token.indexOf('<!--') === 0) {
                var cText = token.substring(4, token.length - 3);
                var comment = doc.createComment ? doc.createComment(cText) : null;
                if (comment && stack.length > 0) stack[stack.length - 1].appendChild(comment);
            } else if (token.indexOf('<![CDATA[') === 0) {
                var cdText = token.substring(9, token.length - 3);
                var cdata = doc.createTextNode ? doc.createTextNode(cdText) : null;
                if (cdata && stack.length > 0) stack[stack.length - 1].appendChild(cdata);
            } else if (token.indexOf('<?') === 0) {
                var piContent = token.substring(2, token.length - 2).trim();
                var spaceIdx = piContent.indexOf(' ');
                var piTarget = spaceIdx !== -1 ? piContent.substring(0, spaceIdx) : piContent;
                var piData = spaceIdx !== -1 ? piContent.substring(spaceIdx + 1) : '';
                if (piTarget.toLowerCase() !== 'xml') {
                    var pi = (doc && doc.createProcessingInstruction)
                        ? doc.createProcessingInstruction(piTarget, piData)
                        : null;
                    if (pi && stack.length > 0) stack[stack.length - 1].appendChild(pi);
                }
            } else if (match[2]) {
                var isClose = !!match[1];
                var tagName = match[2];
                var attrsStr = match[3];
                var isSelfClose = !!match[4];
                if (isClose) {
                    var foundIdx = -1;
                    for (var s = stack.length - 1; s >= 1; s--) {
                        if (stack[s].tagName && stack[s].tagName.toLowerCase() === tagName.toLowerCase()) {
                            foundIdx = s;
                            break;
                        }
                    }
                    if (foundIdx === -1) {
                        if (doc) doc._hasWellFormednessError = true;
                        break;
                    }
                    stack.splice(foundIdx, stack.length - foundIdx);
                } else {
                    var currentNs = null;
                    if (attrsStr && attrsStr.indexOf('xmlns') !== -1) {
                        var nsMatch = /xmlns(?::[a-zA-Z0-9_\-]+)?\s*=\s*(?:"([^"]*)"|'([^']*)')/.exec(attrsStr);
                        if (nsMatch) currentNs = nsMatch[1] !== undefined ? nsMatch[1] : nsMatch[2];
                    }
                    if (!currentNs && stack.length > 1 && stack[stack.length - 1].namespaceURI) {
                        currentNs = stack[stack.length - 1].namespaceURI;
                    }
                    if (!currentNs && (doc && (doc.contentType === 'image/svg+xml' || (doc.documentElement && doc.documentElement.namespaceURI === 'http://www.w3.org/2000/svg')))) {
                        currentNs = "http://www.w3.org/2000/svg";
                    }
                    var el;
                    if (currentNs && doc && doc.createElementNS) {
                        el = doc.createElementNS(currentNs, tagName);
                    } else if (isXhtml || (doc && doc.contentType === 'application/xhtml+xml')) {
                        el = (doc && doc.createElementNS) ? doc.createElementNS(htmlNs, tagName) : doc.createElement(tagName);
                    } else {
                        el = doc.createElement(tagName);
                    }
                    if (attrsStr) {
                        var attrRe = /([^\s=]+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+)))?/g;
                        var am;
                        while ((am = attrRe.exec(attrsStr)) !== null) {
                            var aname = am[1];
                            var aval = am[2] !== undefined ? am[2] : (am[3] !== undefined ? am[3] : (am[4] || ""));
                            try { el.setAttribute(aname, aval); } catch (e) {}
                        }
                    }
                    if (stack.length > 0) {
                        stack[stack.length - 1].appendChild(el);
                    }
                    if (!doc.documentElement) {
                        doc.documentElement = el;
                    }
                    var tagLower = tagName.toLowerCase();
                    if (tagLower === 'head' && !doc.head) doc.head = el;
                    if (tagLower === 'body' && !doc.body) doc.body = el;
                    if (!isSelfClose) {
                        stack.push(el);
                    }
                }
            } else if (match[5]) {
                var text = match[5];
                if (stack.length > 1) {
                    var tn = doc.createTextNode ? doc.createTextNode(text) : null;
                    if (tn) stack[stack.length - 1].appendChild(tn);
                }
            }
        }
        return doc;
    }
    globalThis._parseXmlToDoc = _parseXmlToDoc;

    // ── Cross-Origin Messaging (W3C / WHATWG postMessage) ─────────────────────
    function _dispatchPostMessage(senderWin, recipientWin, message, targetOriginOrOptions, transfer) {
        if (!recipientWin) return;

        var targetOrigin = '*';
        var transferList = [];
        if (typeof targetOriginOrOptions === 'object' && targetOriginOrOptions !== null) {
            if (targetOriginOrOptions.targetOrigin !== undefined) {
                targetOrigin = String(targetOriginOrOptions.targetOrigin);
            } else {
                targetOrigin = '/';
            }
            if (Array.isArray(targetOriginOrOptions.transfer)) {
                transferList = targetOriginOrOptions.transfer;
            }
        } else if (targetOriginOrOptions !== undefined) {
            targetOrigin = String(targetOriginOrOptions);
        } else {
            targetOrigin = '/';
        }

        if (transfer && Array.isArray(transfer)) {
            transferList = transfer;
        }

        // Validate targetOrigin syntax
        if (targetOrigin !== '*' && targetOrigin !== '/') {
            var isValidOrigin = false;
            if (/^[a-zA-Z][a-zA-Z0-9+.-]*:\/\//.test(targetOrigin) || /^[a-zA-Z][a-zA-Z0-9+.-]*:/.test(targetOrigin)) {
                try {
                    var parsed = new URL(targetOrigin);
                    if (parsed.protocol && parsed.protocol !== '') {
                        isValidOrigin = true;
                    }
                } catch(e) {}
            }
            if (!isValidOrigin) {
                var DomEx = (globalThis && globalThis.DOMException) ? globalThis.DOMException : (typeof DOMException !== 'undefined' ? DOMException : Error);
                throw new DomEx("Failed to execute 'postMessage' on 'Window': Invalid target origin '" + targetOrigin + "'.", "SyntaxError");
            }
        }

        // Structured clone message payload
        var clonedData;
        try {
            if (typeof structuredClone === 'function') {
                clonedData = structuredClone(message);
            } else {
                clonedData = JSON.parse(JSON.stringify(message));
            }
        } catch (e) {
            var DomEx = (globalThis && globalThis.DOMException) ? globalThis.DOMException : (typeof DOMException !== 'undefined' ? DOMException : Error);
            throw new DomEx("Failed to execute 'postMessage' on 'Window': Object could not be cloned.", "DataCloneError");
        }

        // Determine sender origin
        var senderOrigin = 'null';
        if (senderWin && senderWin.location && senderWin.location.origin && senderWin.location.origin !== 'null') {
            senderOrigin = senderWin.location.origin;
        } else if (typeof location !== 'undefined' && location.origin && location.origin !== 'null') {
            senderOrigin = location.origin;
        }

        // Determine recipient origin
        var recipientOrigin = 'null';
        if (recipientWin.location && recipientWin.location.origin) {
            recipientOrigin = recipientWin.location.origin;
        } else if (recipientWin.document && recipientWin.document._url) {
            try {
                recipientOrigin = new URL(recipientWin.document._url).origin;
            } catch (e) {
                recipientOrigin = 'null';
            }
        }

        // TargetOrigin filtering
        if (targetOrigin === '/') {
            if (recipientOrigin !== senderOrigin) {
                return; // Silently drop per W3C specification
            }
        } else if (targetOrigin !== '*') {
            var normTargetOrigin;
            try {
                normTargetOrigin = new URL(targetOrigin).origin;
            } catch (e) {
                normTargetOrigin = targetOrigin;
            }
            if (normTargetOrigin !== recipientOrigin) {
                return; // Silently drop per W3C specification
            }
        }

        // Construct MessageEvent
        var ev;
        var eventInit = {
            data: clonedData,
            origin: senderOrigin,
            source: senderWin || globalThis.window,
            lastEventId: '',
            ports: transferList || []
        };
        if (typeof globalThis.MessageEvent === 'function') {
            ev = new globalThis.MessageEvent('message', eventInit);
        } else {
            ev = {
                type: 'message',
                data: clonedData,
                origin: senderOrigin,
                source: senderWin || globalThis.window,
                lastEventId: '',
                ports: transferList || [],
                defaultPrevented: false
            };
        }

        var defer = (typeof queueMicrotask === 'function') ? queueMicrotask : function(cb) { setTimeout(cb, 0); };
        defer(function() {
            var prev = globalThis._currentActiveWindow;
            globalThis._currentActiveWindow = recipientWin;
            try {
                if (typeof recipientWin.dispatchEvent === 'function') {
                    try { recipientWin.dispatchEvent(ev); } catch (e) {}
                }
                if (typeof recipientWin.onmessage === 'function') {
                    try { recipientWin.onmessage(ev); } catch (e) {}
                }
            } finally {
                globalThis._currentActiveWindow = prev;
            }
        });
    }
    globalThis._dispatchPostMessage = _dispatchPostMessage;

    function _createSubframeLocation(iframe, win) {
        function getSubframeUrl() {
            var base = (globalThis.location && globalThis.location.href) ? globalThis.location.href : 'about:blank';
            var doc = (iframe && iframe._contentDocument) ? iframe._contentDocument : null;
            if (doc && doc._url) {
                try { return new URL(doc._url, base).href; } catch(e) { return doc._url; }
            }
            var src = (iframe && iframe.getAttribute) ? (iframe.getAttribute('src') || '') : '';
            if (src) {
                try {
                    return new URL(src, base).href;
                } catch(e) {
                    return src;
                }
            }
            return 'about:blank';
        }

        function parseSubUrl(u) {
            try {
                var base = (globalThis.location && globalThis.location.href) ? globalThis.location.href : 'http://localhost';
                return new URL(u, base);
            } catch(e) {
                return {
                    href: u,
                    protocol: '',
                    host: '',
                    hostname: '',
                    port: '',
                    pathname: '',
                    search: '',
                    hash: '',
                    origin: 'null',
                    toString: function() { return u; }
                };
            }
        }

        function navigateSubframe(url) {
            var curUrl = getSubframeUrl();
            var resolved = String(url || '');
            try {
                if (curUrl && curUrl !== 'about:blank' && curUrl !== 'about:srcdoc') {
                    resolved = new URL(resolved, curUrl).href;
                }
            } catch(e) {}
            if (iframe.setAttribute) iframe.setAttribute('src', resolved);
            var parentHref = (typeof globalThis.location !== 'undefined' && globalThis.location.href) ? globalThis.location.href : '';
            var parentOrg = (typeof globalThis._mangoOriginOfUrl === 'function') ? globalThis._mangoOriginOfUrl(parentHref) : null;
            var newOrg = (typeof globalThis._mangoOriginOfUrl === 'function') ? globalThis._mangoOriginOfUrl(resolved) : null;
            var sameOrig = !!(parentOrg && newOrg && typeof globalThis._mangoOriginsEqual === 'function' && globalThis._mangoOriginsEqual(parentOrg, newOrg));
            if (sameOrig && iframe._lastSubframeHtml && typeof globalThis._mangoRegisterSubframeHtml === 'function') {
                globalThis._mangoRegisterSubframeHtml(resolved, iframe._lastSubframeHtml);
                if (typeof globalThis._mangoRegisterSubframePolicy === 'function') {
                    globalThis._mangoRegisterSubframePolicy(resolved, iframe._lastSubframePolicy !== undefined ? iframe._lastSubframePolicy : null);
                }
            } else {
                iframe._lastSubframeHtml = null;
                iframe._lastSubframePolicy = null;
                if (resolved && typeof globalThis._mangoRegisterSubframePolicy === 'function') {
                    globalThis._mangoRegisterSubframePolicy(resolved, null);
                }
                if (resolved && typeof globalThis._mangoRegisterSubframeHtml === 'function') {
                    globalThis._mangoRegisterSubframeHtml(resolved, '<!doctype html><html><head></head><body></body></html>');
                }
                if (typeof globalThis._mangoMarkDomDirty === 'function') {
                    globalThis._mangoMarkDomDirty();
                }
                if (typeof globalThis._mangoNotifyObservers === 'function') {
                    globalThis._mangoNotifyObservers();
                }
            }
            if (typeof globalThis._rotateSubframeRealm === 'function') {
                globalThis._rotateSubframeRealm(iframe);
            } else {
                if (iframe._contentDocument) iframe._contentDocument._isActiveInFrame = false;
                iframe._contentDocument = null;
            }
            setTimeout(function() {
                if (typeof _triggerFrameLoad === 'function') _triggerFrameLoad(iframe);
            }, sameOrig ? 0 : 16);
        }

        var loc = {
            get href() { return getSubframeUrl(); },
            set href(val) { if (val != null) navigateSubframe(String(val)); },
            assign: function(u) { if (u != null) navigateSubframe(String(u)); },
            replace: function(u) { if (u != null) navigateSubframe(String(u)); },
            reload: function() { navigateSubframe(getSubframeUrl()); },
            get protocol() { return parseSubUrl(this.href).protocol; },
            get host() { return parseSubUrl(this.href).host; },
            get hostname() { return parseSubUrl(this.href).hostname; },
            get port() { return parseSubUrl(this.href).port; },
            get pathname() { return parseSubUrl(this.href).pathname; },
            get search() { return parseSubUrl(this.href).search; },
            get hash() { return parseSubUrl(this.href).hash; },
            get origin() {
                var u = this.href;
                if (!u || u === 'about:blank' || u === 'about:srcdoc' || u.indexOf('data:') === 0) {
                    return (globalThis.location && globalThis.location.origin) ? globalThis.location.origin : 'null';
                }
                return parseSubUrl(u).origin;
            },
            toString: function() { return this.href; }
        };
        return loc;
    }

    // ── Frame and Object subresource documents & Window environments ────────────
    var _realmsById = Object.create(null);
    var _proxyRealmMap = new WeakMap();

    function _unwrapWin(w) {
        if (!w || typeof w !== 'object') return w;
        return w._rawWin || w;
    }

    globalThis._getRealmWindow = function(val) {
        if (!val || (typeof val !== 'object' && typeof val !== 'function')) return null;
        if (val._creationRealm) return _unwrapWin(val._creationRealm);
        if (_proxyRealmMap.has(val)) return _proxyRealmMap.get(val);
        if (typeof globalThis._mangoGetValueRealmId === 'function') {
            var rid = globalThis._mangoGetValueRealmId(val);
            if (rid > 0 && _realmsById[rid]) return _realmsById[rid];
        }
        return null;
    };

    globalThis._isDocumentFullyActive = function(doc) {
        if (!doc) return false;
        if (typeof document !== 'undefined' && doc === document) return true;
        if (doc._isActiveInFrame === false) return false;
        if (doc._hostFrame) {
            var f = doc._hostFrame;
            if (!f.isConnected || f._contentDocument !== doc) return false;
            return globalThis._isDocumentFullyActive(f.ownerDocument || (typeof document !== 'undefined' ? document : null));
        }
        if (doc._creationRealm) {
            return globalThis._isWindowFullyActive(doc._creationRealm);
        }
        return true;
    };

    globalThis._isWindowFullyActive = function(win) {
        var w = _unwrapWin(win);
        if (!w || w === globalThis || (typeof window !== 'undefined' && w === window)) return true;
        if (w._isInactiveSnapshot) return false;
        if (w._document && !globalThis._isDocumentFullyActive(w._document)) return false;
        if (w._frameElement) {
            if (!w._frameElement.isConnected) return false;
            return globalThis._isDocumentFullyActive(w._frameElement.ownerDocument || (typeof document !== 'undefined' ? document : null));
        }
        return true;
    };

    function _copyProtoDescs(dst, src) {
        if (!dst || !src) return;
        var descs = Object.getOwnPropertyDescriptors(src);
        var keys = Object.keys(descs);
        for (var i = 0; i < keys.length; i++) {
            var k = keys[i];
            if (k === 'constructor') continue;
            try { Object.defineProperty(dst, k, descs[k]); } catch (e) {}
        }
    }

    function _installRealmBuiltinsAndDOM(win, iframe) {
        var r = (typeof globalThis._mangoCreateRealm === 'function') ? globalThis._mangoCreateRealm() : null;
        if (r && r.realmId) {
            win._realmId = r.realmId;
            _realmsById[r.realmId] = win;
            var builtinKeys = [
                'Object', 'Function', 'Array', 'Error', 'TypeError', 'RangeError', 'SyntaxError',
                'ReferenceError', 'URIError', 'EvalError', 'Reflect', 'Promise', 'Map', 'Set',
                'WeakMap', 'WeakSet', 'RegExp', 'Date', 'JSON', 'Symbol', 'Number', 'String',
                'Boolean', 'Math', 'parseInt', 'parseFloat', 'isNaN', 'isFinite',
                'encodeURIComponent', 'decodeURIComponent', 'encodeURI', 'decodeURI', 'escape', 'unescape'
            ];
            for (var bi = 0; bi < builtinKeys.length; bi++) {
                var bk = builtinKeys[bi];
                if (r[bk] !== undefined) win[bk] = r[bk];
            }
            if (r.Proxy) {
                var RawProxy = r.Proxy;
                var rawRevocable = RawProxy.revocable;
                var ProxyWrapper = function Proxy(target, handler) {
                    var p = new RawProxy(target, handler);
                    _proxyRealmMap.set(p, win);
                    return p;
                };
                ProxyWrapper.revocable = function(target, handler) {
                    var res = rawRevocable.call(RawProxy, target, handler);
                    if (res && res.proxy) _proxyRealmMap.set(res.proxy, win);
                    return res;
                };
                win.Proxy = ProxyWrapper;
            }
        } else {
            win._realmId = 0;
        }

        // Per-realm DOM interface prototypes so `instanceof` and creation-realm checks distinguish realms
        if (globalThis.EventTarget) {
            win.EventTarget = function EventTarget() {
                this._listeners = {};
                this._creationRealm = win;
                this._creationDoc = win._document || (iframe && iframe._contentDocument) || null;
            };
            win.EventTarget.prototype = Object.create(globalThis.EventTarget.prototype);
            win.EventTarget.prototype.constructor = win.EventTarget;
        }
        if (globalThis.Event) {
            win.Event = function Event(type, dict) {
                if (!new.target) throw new TypeError("Failed to construct 'Event': Please use 'new' operator.");
                var e = new globalThis.Event(type, dict);
                Object.setPrototypeOf(e, win.Event.prototype);
                e._creationRealm = win;
                return e;
            };
            win.Event.prototype = Object.create(globalThis.Event.prototype);
            win.Event.prototype.constructor = win.Event;
        }
        if (globalThis.CustomEvent && win.Event) {
            win.CustomEvent = function CustomEvent(type, dict) {
                if (!new.target) throw new TypeError("Failed to construct 'CustomEvent': Please use the 'new' operator.");
                var e = new globalThis.CustomEvent(type, dict);
                Object.setPrototypeOf(e, win.CustomEvent.prototype);
                e._creationRealm = win;
                return e;
            };
            win.CustomEvent.prototype = Object.create(win.Event.prototype);
            win.CustomEvent.prototype.constructor = win.CustomEvent;
        }
        if (globalThis.Node) {
            var baseNodeProto = (win.EventTarget && win.EventTarget.prototype) || globalThis.Node.prototype;
            win.Node = function Node() { throw new (win.TypeError || TypeError)("Illegal constructor"); };
            win.Node.prototype = Object.create(baseNodeProto);
            _copyProtoDescs(win.Node.prototype, globalThis.Node.prototype);
            win.Node.prototype.constructor = win.Node;
        }
        if (globalThis.Element && win.Node) {
            win.Element = function Element() { throw new (win.TypeError || TypeError)("Illegal constructor"); };
            win.Element.prototype = Object.create(win.Node.prototype);
            _copyProtoDescs(win.Element.prototype, globalThis.Element.prototype);
            win.Element.prototype.constructor = win.Element;
        }
        if (globalThis.HTMLElement && win.Element) {
            win.HTMLElement = function HTMLElement() { throw new (win.TypeError || TypeError)("Illegal constructor"); };
            win.HTMLElement.prototype = Object.create(win.Element.prototype);
            _copyProtoDescs(win.HTMLElement.prototype, globalThis.HTMLElement.prototype);
            win.HTMLElement.prototype.constructor = win.HTMLElement;
        }
        if (globalThis.CharacterData && win.Node) {
            win.CharacterData = function CharacterData() { throw new (win.TypeError || TypeError)("Illegal constructor"); };
            win.CharacterData.prototype = Object.create(win.Node.prototype);
            _copyProtoDescs(win.CharacterData.prototype, globalThis.CharacterData.prototype);
            win.CharacterData.prototype.constructor = win.CharacterData;
        }
        if (globalThis.Document && win.Node) {
            win.Document = function Document() { throw new (win.TypeError || TypeError)("Illegal constructor"); };
            win.Document.prototype = Object.create(win.Node.prototype);
            _copyProtoDescs(win.Document.prototype, globalThis.Document.prototype);
            win.Document.prototype.constructor = win.Document;
        }
        if (globalThis.HTMLDocument && win.Document) {
            win.HTMLDocument = function HTMLDocument() { throw new (win.TypeError || TypeError)("Illegal constructor"); };
            win.HTMLDocument.prototype = Object.create(win.Document.prototype);
            _copyProtoDescs(win.HTMLDocument.prototype, globalThis.HTMLDocument.prototype);
            win.HTMLDocument.prototype.constructor = win.HTMLDocument;
        }
        if (globalThis.XMLDocument && win.Document) {
            win.XMLDocument = function XMLDocument() { throw new (win.TypeError || TypeError)("Illegal constructor"); };
            win.XMLDocument.prototype = Object.create(win.Document.prototype);
            win.XMLDocument.prototype.constructor = win.XMLDocument;
        }
        if (globalThis.DocumentFragment && win.Node) {
            win.DocumentFragment = function DocumentFragment() { throw new (win.TypeError || TypeError)("Illegal constructor"); };
            win.DocumentFragment.prototype = Object.create(win.Node.prototype);
            _copyProtoDescs(win.DocumentFragment.prototype, globalThis.DocumentFragment.prototype);
            win.DocumentFragment.prototype.constructor = win.DocumentFragment;
        }
        if (globalThis.DocumentType && win.Node) {
            win.DocumentType = function DocumentType() { throw new (win.TypeError || TypeError)("Illegal constructor"); };
            win.DocumentType.prototype = Object.create(win.Node.prototype);
            _copyProtoDescs(win.DocumentType.prototype, globalThis.DocumentType.prototype);
            win.DocumentType.prototype.constructor = win.DocumentType;
        }
        if (globalThis.ProcessingInstruction && win.CharacterData) {
            win.ProcessingInstruction = function ProcessingInstruction() { throw new (win.TypeError || TypeError)("Illegal constructor"); };
            win.ProcessingInstruction.prototype = Object.create(win.CharacterData.prototype);
            _copyProtoDescs(win.ProcessingInstruction.prototype, globalThis.ProcessingInstruction.prototype);
            win.ProcessingInstruction.prototype.constructor = win.ProcessingInstruction;
        }
        if (win.HTMLElement) {
            var _htmlNames = [
                'HTMLHtmlElement','HTMLHeadElement','HTMLBodyElement','HTMLTitleElement','HTMLBaseElement',
                'HTMLLinkElement','HTMLMetaElement','HTMLStyleElement','HTMLScriptElement','HTMLDivElement',
                'HTMLSpanElement','HTMLParagraphElement','HTMLHeadingElement','HTMLPreElement','HTMLQuoteElement',
                'HTMLOListElement','HTMLUListElement','HTMLLIElement','HTMLDListElement','HTMLAnchorElement',
                'HTMLDataElement','HTMLTimeElement','HTMLModElement','HTMLImageElement','HTMLIFrameElement',
                'HTMLEmbedElement','HTMLObjectElement','HTMLVideoElement','HTMLAudioElement','HTMLSourceElement',
                'HTMLTrackElement','HTMLMapElement','HTMLAreaElement','HTMLTableElement','HTMLTableCaptionElement',
                'HTMLTableColElement','HTMLTableSectionElement','HTMLTableRowElement','HTMLTableCellElement',
                'HTMLFormElement','HTMLLabelElement','HTMLInputElement','HTMLButtonElement','HTMLSelectElement',
                'HTMLDataListElement','HTMLOptGroupElement','HTMLOptionElement','HTMLTextAreaElement',
                'HTMLOutputElement','HTMLProgressElement','HTMLMeterElement','HTMLFieldSetElement','HTMLLegendElement',
                'HTMLDetailsElement','HTMLSummaryElement','HTMLDialogElement','HTMLCanvasElement','HTMLTemplateElement',
                'HTMLSlotElement','HTMLUnknownElement','HTMLRubyElement'
            ];
            for (var hi = 0; hi < _htmlNames.length; hi++) {
                var hn = _htmlNames[hi];
                var gCtor = globalThis[hn];
                var rCtor = (function(name) {
                    return function() { throw new (win.TypeError || TypeError)("Illegal constructor"); };
                })(hn);
                rCtor.prototype = Object.create(win.HTMLElement.prototype);
                if (gCtor && gCtor.prototype) _copyProtoDescs(rCtor.prototype, gCtor.prototype);
                rCtor.prototype.constructor = rCtor;
                win[hn] = rCtor;
            }
        }
        win._invokeEventListener = null;
        win._invokeNodeFilter = null;
        win._getAcceptNode = null;
    }

    globalThis._rotateSubframeRealm = function(iframe) {
        if (!iframe) return;
        var oldDoc = iframe._contentDocument;
        if (oldDoc) oldDoc._isActiveInFrame = false;
        var win = iframe._rawContentWin;
        if (win && win._realmId > 0) {
            _realmsById[win._realmId] = {
                _isInactiveSnapshot: true,
                _document: oldDoc,
                _frameElement: iframe,
                _realmId: win._realmId
            };
            _installRealmBuiltinsAndDOM(win, iframe);
        }
        iframe._contentDocument = null;
    };

    function _getIframeContentWindow(iframe) {
        var tag = (iframe && iframe.tagName) ? iframe.tagName.toLowerCase() : '';
        if (!iframe || (tag !== 'iframe' && tag !== 'object')) return null;
        var owner = iframe.ownerDocument || (typeof document !== 'undefined' ? document : null);
        if (!owner || !owner.defaultView) return null;
        if (iframe.isConnected) iframe._wasConnected = true;
        if (iframe._wasConnected && !iframe.isConnected) return null;
        if (!iframe._contentWindow) {
            var win = Object.create(globalThis);
            win._isSubframeWindow = true;
            win._rawWin = win;
            win.frameElement = iframe;
            win.window = win;
            win.self = win;

            var parentWin = (owner && owner.defaultView) ? owner.defaultView : ((typeof globalThis.window !== 'undefined') ? globalThis.window : globalThis);
            var topWin = (parentWin && parentWin.top) ? parentWin.top : parentWin;

            win.parent = parentWin;
            win.top = topWin;

            win.frames = win;
            win.location = _createSubframeLocation(iframe, win);
            win.customElements = (typeof globalThis.CustomElementRegistry === 'function') ? new globalThis.CustomElementRegistry() : null;
            _installRealmBuiltinsAndDOM(win, iframe);
            iframe._rawContentWin = win;

            win._listeners = {};
            win.addEventListener = function(type, listener, options) {
                if (typeof _addDOMEventListener === 'function') {
                    _addDOMEventListener(win, type, listener, options);
                }
            };
            win.removeEventListener = function(type, listener, options) {
                if (typeof _removeDOMEventListener === 'function') {
                    _removeDOMEventListener(win, type, listener, options);
                }
            };
            win.dispatchEvent = function(evt) {
                if (typeof _dispatchDOMEvent === 'function') {
                    return _dispatchDOMEvent(win, evt);
                }
                return true;
            };

            Object.defineProperty(win, 'onmessage', {
                get: function() { return this._onmessage || null; },
                set: function(fn) {
                    if (this._onmessage) this.removeEventListener('message', this._onmessage);
                    this._onmessage = (typeof fn === 'function') ? fn : null;
                    if (this._onmessage) this.addEventListener('message', this._onmessage);
                },
                configurable: true,
                enumerable: true
            });

            win.postMessage = function(msg, targetOrigin, transfer) {
                _dispatchPostMessage(parentWin || globalThis.window, win, msg, targetOrigin, transfer);
            };
            Object.defineProperty(win, 'innerWidth', {
                get: function() {
                    var d = iframe._contentDocument;
                    if (d && d._mangoViewportW) return d._mangoViewportW;
                    return (iframe && iframe.clientWidth > 0) ? iframe.clientWidth : 300;
                },
                configurable: true,
                enumerable: true
            });
            Object.defineProperty(win, 'innerHeight', {
                get: function() {
                    var d = iframe._contentDocument;
                    if (d && d._mangoViewportH) return d._mangoViewportH;
                    return (iframe && iframe.clientHeight > 0) ? iframe.clientHeight : 150;
                },
                configurable: true,
                enumerable: true
            });
            win.requestResize = function requestResize() {
                var d = _getIframeContentDocument(iframe);
                var pol = (d && d._responsivePolicy !== undefined) ? d._responsivePolicy : null;
                var parentUrl = (parentWin && parentWin.location && parentWin.location.href)
                    ? parentWin.location.href
                    : ((typeof globalThis.location !== 'undefined' && globalThis.location.href) ? globalThis.location.href : '');
                var childUrl = (d && (d._url || d.URL)) || (win.location && win.location.href) || '';
                var isSrcdoc = (childUrl === 'about:srcdoc');
                var allowed = (typeof globalThis._mangoPolicyAllowsOrigin === 'function')
                    && globalThis._mangoPolicyAllowsOrigin(pol, parentUrl, childUrl, isSrcdoc);
                if (!allowed) {
                    var ErrCtor = (typeof globalThis.DOMException === 'function') ? globalThis.DOMException : Error;
                    throw new ErrCtor("Failed to execute 'requestResize' on 'Window': Document is not eligible for responsive sizing.", "NotAllowedError");
                }
                if (typeof globalThis._mangoSyncSubframeToLayout === 'function') {
                    globalThis._mangoSyncSubframeToLayout(iframe, d);
                }
                if (typeof globalThis._mangoMarkDomDirty === 'function') {
                    globalThis._mangoMarkDomDirty();
                }
                if (typeof globalThis._mangoNotifyObservers === 'function') {
                    globalThis._mangoNotifyObservers();
                }
            };

            var scopeProxy = new Proxy(win, {
                has: function(target, prop) {
                    if (prop === Symbol.unscopables) return false;
                    if (prop === 'setup' || prop === 'test' || prop === 'async_test' || prop === 'promise_test') {
                        return Object.prototype.hasOwnProperty.call(target, prop);
                    }
                    if (prop in target) return true;
                    return true;
                },
                get: function(target, prop) {
                    if (prop === 'window' || prop === 'self' || prop === 'globalThis') return scopeProxy;
                    if (Object.prototype.hasOwnProperty.call(target, prop)) return target[prop];
                    if (prop === 'setup' || prop === 'test' || prop === 'async_test' || prop === 'promise_test') return undefined;
                    if (prop in target) return target[prop];
                    if (typeof prop === 'string' && prop && prop !== 'document' && iframe._contentDocument && iframe._contentDocument.getElementById) {
                        var byId = iframe._contentDocument.getElementById(prop);
                        if (byId) return byId;
                    }
                    return globalThis[prop];
                },
                set: function(target, prop, value) {
                    target[prop] = value;
                    return true;
                }
            });
            win._scopeProxy = scopeProxy;

            var _fnCache = Object.create(null);
            win.eval = function(expr) {
                var cleanExpr = String(expr).replace(/("|')use strict\1;?/g, '/* use strict */');
                var prevActive = globalThis._currentActiveWindow;
                globalThis._currentActiveWindow = win;
                try {
                    if (win._realmId > 0 && typeof globalThis._mangoEvalInRealm === 'function') {
                        var exprBody = "with (window) {\nreturn (" + cleanExpr + ");\n}";
                        var r1 = globalThis._mangoEvalInRealm(win._realmId, exprBody, win._scopeProxy, win._scopeProxy, win.parent, win.top, win.document, win.location);
                        if (r1[0]) return r1[1];
                        if (r1[1] && (r1[1] instanceof (win.SyntaxError || SyntaxError) || (win.SyntaxError && r1[1].constructor === win.SyntaxError))) {
                            var stmtBody = (typeof globalThis._mangoRewriteSubframeScript === 'function')
                                ? globalThis._mangoRewriteSubframeScript(cleanExpr)
                                : ("with (window) {\n" + cleanExpr + "\n}");
                            var r2 = globalThis._mangoEvalInRealm(win._realmId, stmtBody, win._scopeProxy, win._scopeProxy, win.parent, win.top, win.document, win.location);
                            if (r2[0]) return r2[1];
                            throw r2[1];
                        }
                        throw r1[1];
                    }
                    var fn = _fnCache[cleanExpr];
                    if (!fn) {
                        try {
                            fn = new Function('window', 'self', 'parent', 'top', 'document', 'location', 'globalThis',
                                "with (window) {\nreturn (" + cleanExpr + ");\n}"
                            );
                        } catch (e) {
                            var fallbackBody = (typeof globalThis._mangoRewriteSubframeScript === 'function')
                                ? globalThis._mangoRewriteSubframeScript(cleanExpr)
                                : ("with (window) {\n" + cleanExpr + "\n}");
                            fn = new Function('window', 'self', 'parent', 'top', 'document', 'location', 'globalThis', fallbackBody);
                        }
                        _fnCache[cleanExpr] = fn;
                    }
                    return fn.call(win._scopeProxy, win._scopeProxy, win._scopeProxy, win.parent, win.top, win.document, win.location, win._scopeProxy);
                } finally {
                    globalThis._currentActiveWindow = prevActive;
                }
            };

            Object.defineProperty(win, 'length', {
                get: function() {
                    var d = _getIframeContentDocument(iframe);
                    return (d && d.querySelectorAll) ? d.querySelectorAll('iframe, frame').length : 0;
                },
                configurable: true,
                enumerable: true
            });

            win.notify = function(id) {
                if (typeof globalThis.notify === 'function') {
                    try { globalThis.notify(id); } catch(e) {}
                }
                if (globalThis.notifications) {
                    globalThis.notifications[id] = true;
                }
            };
            Object.defineProperty(win, 'document', {
                get: function() { return _getIframeContentDocument(iframe); },
                configurable: true,
                enumerable: true
            });
            if (globalThis.Text && globalThis.CharacterData) {
                win.Text = function(data) {
                    var t = Object.create(win.Text.prototype);
                    t.nodeType = 3;
                    t.nodeName = "#text";
                    t.ownerDocument = win.document;
                    t._creationRealm = win;
                    t.data = data === undefined ? "" : String(data);
                    return t;
                };
                win.Text.prototype = Object.create((win.CharacterData || globalThis.CharacterData).prototype);
                win.Text.prototype.constructor = win.Text;
                win.Text.prototype.splitText = globalThis.Text.prototype.splitText;
                var wtDesc = Object.getOwnPropertyDescriptor(globalThis.Text.prototype, 'wholeText');
                if (wtDesc) Object.defineProperty(win.Text.prototype, 'wholeText', wtDesc);
            }
            if (globalThis.Comment && globalThis.CharacterData) {
                win.Comment = function(data) {
                    var c = Object.create(win.Comment.prototype);
                    c.nodeType = 8;
                    c.nodeName = "#comment";
                    c.ownerDocument = win.document;
                    c._creationRealm = win;
                    c.data = data === undefined ? "" : String(data);
                    return c;
                };
                win.Comment.prototype = Object.create((win.CharacterData || globalThis.CharacterData).prototype);
                win.Comment.prototype.constructor = win.Comment;
            }
            if (globalThis.DOMException) {
                win.DOMException = globalThis.DOMException;
            }
            if (globalThis.AbortSignal) {
                win.AbortSignal = function() {
                    var sig = new globalThis.AbortSignal();
                    Object.setPrototypeOf(sig, win.AbortSignal.prototype);
                    sig._creationRealm = win;
                    sig._creationDoc = win._document || (iframe && iframe._contentDocument) || null;
                    return sig;
                };
                win.AbortSignal.prototype = Object.create(globalThis.AbortSignal.prototype);
                win.AbortSignal.prototype.constructor = win.AbortSignal;
                win.AbortSignal.abort = function(reason) {
                    var sig = new win.AbortSignal();
                    sig.aborted = true;
                    var DOMEx = (win && win.DOMException) || globalThis.DOMException || Error;
                    sig.reason = reason !== undefined ? reason : new DOMEx('This operation was aborted', 'AbortError');
                    return sig;
                };
                win.AbortSignal.timeout = function(ms) {
                    var c = new win.AbortController();
                    setTimeout(function() {
                        if (win && win.frameElement && !win.frameElement.isConnected) return;
                        var DOMEx = (win && win.DOMException) || globalThis.DOMException || Error;
                        c.abort(new DOMEx('The operation timed out.', 'TimeoutError'));
                    }, ms);
                    return c.signal;
                };
                win.AbortSignal.any = globalThis.AbortSignal.any;
            }
            if (globalThis.AbortController) {
                win.AbortController = function() {
                    this.signal = new win.AbortSignal();
                    this._creationRealm = win;
                    this._creationDoc = win._document || (iframe && iframe._contentDocument) || null;
                };
                win.AbortController.prototype = Object.create(globalThis.AbortController.prototype);
                win.AbortController.prototype.constructor = win.AbortController;
                win.AbortController.prototype.abort = function(reason) {
                    if (!this.signal.aborted) {
                        this.signal.aborted = true;
                        var DOMEx = (win && win.DOMException) || globalThis.DOMException || Error;
                        this.signal.reason = reason !== undefined ? reason : new DOMEx('This operation was aborted', 'AbortError');
                        var algs = this.signal._abortAlgorithms;
                        if (algs && algs.length) {
                            this.signal._abortAlgorithms = [];
                            for (var ai = 0; ai < algs.length; ai++) {
                                algs[ai](this.signal.reason);
                            }
                        }
                        var evt = (typeof win.Event === 'function')
                            ? new win.Event('abort', { bubbles: false, cancelable: false })
                            : { type: 'abort', bubbles: false, cancelable: false, target: this.signal, currentTarget: this.signal };
                        evt._trusted = true;
                        this.signal.dispatchEvent(evt);
                    }
                };
            }
            iframe._contentWindow = win._scopeProxy || win;
            // Eagerly initialize subframe document and execute its scripts
            _getIframeContentDocument(iframe);
        }
        return iframe._contentWindow;
    }
    globalThis._getIframeContentWindow = _getIframeContentWindow;

