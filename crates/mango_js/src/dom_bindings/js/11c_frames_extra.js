    // O(N) slice-based subframe script rewriter:
    // - skips string literals, template literals, comments, AND regex literals
    // - only strips top-level `var ` for simple initialized identifiers (`var x = ...`),
    //   leaving destructuring (`var {a} = ...`, `var [a] = ...`) and `for (var i ...)` valid
    // - collects top-level `function` and kept `var` identifiers to mirror onto `window`
    function _rewriteSubframeScript(code) {
        var cleanCode = String(code).replace(/("|')use strict\1;?/g, '/* use strict */');
        var cLen = cleanCode.length;
        var chunks = [];
        var chunkStart = 0;
        var depth = 0;
        var parenDepth = 0;
        var inSingle = false, inDouble = false, inBacktick = false;
        var inLineComment = false, inBlockComment = false;
        var inRegex = false, inRegexClass = false;
        // Track whether a `/` can begin a regex literal rather than division.
        var expectRegex = true;
        var keptVarNames = [];

        function _isIdentStart(c) {
            var codePt = c.charCodeAt(0);
            return (codePt >= 65 && codePt <= 90) || (codePt >= 97 && codePt <= 122) || c === '_' || c === '$';
        }
        function _isIdentPart(c) {
            var codePt = c.charCodeAt(0);
            return _isIdentStart(c) || (codePt >= 48 && codePt <= 57);
        }
        function _isWs(c) {
            return c === ' ' || c === '\t' || c === '\n' || c === '\r' || c === '\f' || c === '\v';
        }
        function _prevWordIsRegexPrefix(src, pos) {
            var end = pos;
            while (end > 0 && _isWs(src[end - 1])) end--;
            if (end === 0) return true;
            var start = end;
            while (start > 0 && _isIdentPart(src[start - 1])) start--;
            if (start === end) return false;
            var word = src.slice(start, end);
            return word === 'return' || word === 'throw' || word === 'case' || word === 'typeof'
                || word === 'void' || word === 'delete' || word === 'in' || word === 'instanceof'
                || word === 'new' || word === 'of' || word === 'await' || word === 'yield'
                || word === 'else' || word === 'do';
        }

        for (var ci = 0; ci < cLen; ci++) {
            var ch = cleanCode[ci];
            var next = (ci + 1 < cLen) ? cleanCode[ci + 1] : '';
            if (inLineComment) {
                if (ch === '\n' || ch === '\r') inLineComment = false;
                continue;
            }
            if (inBlockComment) {
                if (ch === '*' && next === '/') {
                    inBlockComment = false;
                    ci++;
                }
                continue;
            }
            if (inSingle) {
                if (ch === '\\') { ci++; continue; }
                if (ch === '\'') { inSingle = false; expectRegex = false; }
                continue;
            }
            if (inDouble) {
                if (ch === '\\') { ci++; continue; }
                if (ch === '"') { inDouble = false; expectRegex = false; }
                continue;
            }
            if (inBacktick) {
                if (ch === '\\') { ci++; continue; }
                if (ch === '`') { inBacktick = false; expectRegex = false; }
                continue;
            }
            if (inRegex) {
                if (ch === '\\') { ci++; continue; }
                if (ch === '[') { inRegexClass = true; continue; }
                if (ch === ']') { inRegexClass = false; continue; }
                if (ch === '/' && !inRegexClass) {
                    inRegex = false;
                    expectRegex = false;
                } else if (ch === '\n' || ch === '\r') {
                    inRegex = false;
                    inRegexClass = false;
                }
                continue;
            }

            if (ch === '/' && next === '/') {
                inLineComment = true;
                ci++;
                continue;
            }
            if (ch === '/' && next === '*') {
                inBlockComment = true;
                ci++;
                continue;
            }
            if (ch === '/' && expectRegex) {
                inRegex = true;
                inRegexClass = false;
                continue;
            }
            if (ch === '\'') { inSingle = true; continue; }
            if (ch === '"') { inDouble = true; continue; }
            if (ch === '`') { inBacktick = true; continue; }
            if (ch === '{') { depth++; expectRegex = true; continue; }
            if (ch === '}') { if (depth > 0) depth--; expectRegex = true; continue; }
            if (ch === '(') { parenDepth++; expectRegex = true; continue; }
            if (ch === ')') { if (parenDepth > 0) parenDepth--; expectRegex = false; continue; }

            if (depth === 0 && parenDepth === 0
                && ch === 'v' && next === 'a' && ci + 3 < cLen
                && cleanCode[ci + 2] === 'r' && _isWs(cleanCode[ci + 3])
                && (ci === 0 || (!_isIdentPart(cleanCode[ci - 1]) && cleanCode[ci - 1] !== '.'))) {
                // Inspect the token following `var ` to ensure stripping is syntactically valid.
                var k = ci + 4;
                while (k < cLen && _isWs(cleanCode[k])) k++;
                if (k < cLen && _isIdentStart(cleanCode[k])) {
                    var idStart = k;
                    while (k < cLen && _isIdentPart(cleanCode[k])) k++;
                    var identName = cleanCode.slice(idStart, k);
                    var afterId = k;
                    while (afterId < cLen && _isWs(cleanCode[afterId])) afterId++;
                    // Only strip `var ` when it is a simple assignment `var ident = ...` (not `==`).
                    if (afterId < cLen && cleanCode[afterId] === '=' && cleanCode[afterId + 1] !== '=') {
                        chunks.push(cleanCode.slice(chunkStart, ci));
                        chunks.push('/* var */ ');
                        chunkStart = ci + 4;
                        ci += 3;
                        expectRegex = false;
                        continue;
                    } else if (keptVarNames.indexOf(identName) === -1) {
                        keptVarNames.push(identName);
                    }
                }
                expectRegex = true;
                ci += 3;
                continue;
            }

            if (!_isWs(ch)) {
                if (ch === ']' || ch === ')' || (ch >= '0' && ch <= '9')) {
                    expectRegex = false;
                } else if (_isIdentPart(ch)) {
                    // Check at end of identifier whether it is a keyword that precedes expressions.
                    if (ci + 1 >= cLen || !_isIdentPart(cleanCode[ci + 1])) {
                        expectRegex = _prevWordIsRegexPrefix(cleanCode, ci + 1);
                    }
                } else {
                    expectRegex = true;
                }
            }
        }
        if (chunkStart < cLen) {
            chunks.push(cleanCode.slice(chunkStart));
        }
        var rewritten = chunks.length === 1 ? chunks[0] : chunks.join('');

        var fnNames = [];
        var fnRe = /(?:^|[\r\n;}])\s*(?:async\s+)?function\s*\*?\s*([a-zA-Z0-9_$]+)\s*\(/g;
        var m;
        while ((m = fnRe.exec(rewritten)) !== null) {
            if (fnNames.indexOf(m[1]) === -1) {
                fnNames.push(m[1]);
            }
        }
        var allExports = fnNames.slice();
        for (var vi = 0; vi < keptVarNames.length; vi++) {
            if (allExports.indexOf(keptVarNames[vi]) === -1) {
                allExports.push(keptVarNames[vi]);
            }
        }
        var exportPrologue = fnNames.map(function(fnName) {
            return 'try { if (typeof ' + fnName + ' === "function") window.' + fnName + ' = ' + fnName + '; } catch(e) {}';
        }).join('\n');
        var exportEpilogue = allExports.map(function(name) {
            return 'try { if (typeof ' + name + ' !== "undefined") window.' + name + ' = ' + name + '; } catch(e) {}';
        }).join('\n');
        return "with (window) {\n" + exportPrologue + "\n" + rewritten + "\n" + exportEpilogue + "\n}";
    }
    globalThis._mangoRewriteSubframeScript = _rewriteSubframeScript;

    function _executeSubframeScripts(iframe, doc, win, lockHeadPolicy) {
        if (!doc || !win || doc._hasWellFormednessError) return;
        var scripts = doc.getElementsByTagName ? doc.getElementsByTagName('script') : [];
        var scriptList = [];
        for (var si = 0; si < scripts.length; si++) scriptList.push(scripts[si]);
        doc._isExecutingScripts = true;
        try {
            for (var sc = 0; sc < scriptList.length; sc++) {
                var scr = scriptList[sc];
                if (scr._mangoExecuted) continue;
                scr._mangoExecuted = true;
                if (typeof lockHeadPolicy === 'function') {
                    var inHeadOrBeforeBody = false;
                    var p = scr.parentNode;
                    while (p) {
                        if (p === doc.head) { inHeadOrBeforeBody = true; break; }
                        if (p === doc.body) { inHeadOrBeforeBody = false; break; }
                        p = p.parentNode;
                    }
                    if (!inHeadOrBeforeBody) {
                        lockHeadPolicy();
                    }
                }
                var scrType = ((scr.getAttribute ? scr.getAttribute('type') : '') || '').trim().toLowerCase();
                if (scrType && scrType !== 'text/javascript' && scrType !== 'application/javascript' && scrType !== 'text/ecmascript' && scrType !== 'application/ecmascript' && scrType !== 'module') {
                    continue;
                }
                var code = scr.textContent || '';
                var scrSrc = scr.getAttribute ? scr.getAttribute('src') : null;
                if (!code && scrSrc && typeof _mangoFetch === 'function') {
                    try {
                        var sUrl = (typeof URL === 'function' && doc.baseURI) ? new URL(scrSrc, doc.baseURI).href : scrSrc;
                        var sResp = JSON.parse(_mangoFetch(sUrl, 'GET', '{}', null, '', 'no-cors', false));
                        if (sResp && sResp.ok && sResp.body) code = sResp.body;
                    } catch(e) {}
                }
                if (code && typeof code === 'string') {
                    var prevActive = globalThis._currentActiveWindow;
                    globalThis._currentActiveWindow = win;
                    try {
                        var proxy = win._scopeProxy || win;
                        var wrappedCode = _rewriteSubframeScript(code);
                        if (win._realmId > 0 && typeof globalThis._mangoEvalInRealm === 'function') {
                            var evalRes = globalThis._mangoEvalInRealm(win._realmId, wrappedCode, proxy, proxy, win.parent, win.top, doc, win.location);
                            if (!evalRes[0]) throw evalRes[1];
                        } else {
                            var scriptFn = new Function('window', 'self', 'parent', 'top', 'document', 'location', 'globalThis', wrappedCode);
                            scriptFn.call(proxy, proxy, proxy, win.parent, win.top, doc, win.location, proxy);
                        }
                    } catch(e) {
                        if (typeof console !== 'undefined' && console.error) console.error("[Subframe Script Error]", e);
                    } finally {
                        globalThis._currentActiveWindow = prevActive;
                    }
                }
            }
        } finally {
            doc._isExecutingScripts = false;
        }
    }

    function _getIframeContentDocument(iframe) {
        var tag = (iframe && iframe.tagName) ? iframe.tagName.toLowerCase() : '';
        if (!iframe || (tag !== 'iframe' && tag !== 'object')) return null;
        var owner = iframe.ownerDocument || (typeof document !== 'undefined' ? document : null);
        if (!owner || !owner.defaultView) return null;
        if (iframe.isConnected) iframe._wasConnected = true;
        if (iframe._wasConnected && !iframe.isConnected) return null;

        if (!iframe._contentDocument) {
            var src = (iframe.getAttributeNS ? (iframe.getAttributeNS(null, 'src') || iframe.getAttributeNS(null, 'data')) : null) || (iframe.getAttribute ? (iframe.getAttribute('src') || iframe.getAttribute('data')) : null) || iframe.src || iframe.data || '';
            var srcdoc = (iframe.getAttribute ? iframe.getAttribute('srcdoc') : null);
            if (srcdoc === null || srcdoc === undefined) {
                srcdoc = iframe.srcdoc || null;
            }

            var doc = null;
            var mime = 'text/html';
            var text = null;

            var srcTrimmed = src ? String(src).trim() : '';
            var srcLower = srcTrimmed.toLowerCase();
            var isJsUri = (srcdoc === null || srcdoc === undefined) && srcLower.indexOf('javascript:') === 0;
            var jsRes = undefined;

            if (srcdoc !== null && srcdoc !== undefined) {
                text = String(srcdoc);
                mime = 'text/html';
            } else if (isJsUri) {
                mime = 'text/html';
                try { jsRes = (1, eval)(srcTrimmed.substring(11)); } catch(e) {}
                text = (typeof jsRes === 'string')
                    ? jsRes
                    : '<!DOCTYPE html><html><head></head><body></body></html>';
            } else if (srcLower.indexOf('data:') === 0) {
                var commaIdx = src.indexOf(',');
                if (commaIdx !== -1) {
                    var meta = src.substring(0, commaIdx).toLowerCase();
                    var rawData = src.substring(commaIdx + 1);
                    if (meta.indexOf('image/svg+xml') !== -1) mime = 'image/svg+xml';
                    else if (meta.indexOf('application/xml') !== -1) mime = 'application/xml';
                    else if (meta.indexOf('application/xhtml+xml') !== -1) mime = 'application/xhtml+xml';
                    else if (meta.indexOf('text/plain') !== -1) mime = 'text/plain';
                    else mime = 'text/html';

                    if (meta.indexOf(';base64') !== -1) {
                        try { text = atob(rawData); } catch(e) { text = decodeURIComponent(rawData); }
                    } else {
                        try { text = decodeURIComponent(rawData); } catch(e) { text = rawData; }
                    }
                }
            } else if (!srcTrimmed || srcLower === 'about:blank') {
                text = '<!DOCTYPE html><html><head></head><body></body></html>';
                mime = 'text/html';
            } else {
                var s = srcLower;
                var qMatch = /[?&]type=([^&]+)&subtype=([^&]+)/.exec(s);
                if (qMatch) {
                    mime = decodeURIComponent(qMatch[1]) + '/' + decodeURIComponent(qMatch[2]);
                } else if (s.indexOf('.bmp') !== -1) mime = 'image/bmp';
                else if (s.indexOf('.png') !== -1) mime = 'image/png';
                else if (s.indexOf('.gif') !== -1) mime = 'image/gif';
                else if (s.indexOf('.jpg') !== -1 || s.indexOf('.jpeg') !== -1) mime = 'image/jpeg';
                else if (s.indexOf('.webp') !== -1) mime = 'image/webp';
                else if (s.indexOf('.svg') !== -1) mime = 'image/svg+xml';
                else if (s.indexOf('.css') !== -1) mime = 'text/css';
                else if (s.indexOf('.txt') !== -1) mime = 'text/plain';
                else if (s.indexOf('.xhtml') !== -1 || /\bxhtml\.\d+/.test(s)) mime = 'application/xhtml+xml';
                else if (s.indexOf('.html') !== -1 || s.indexOf('.htm') !== -1) mime = 'text/html';
                else if (s.indexOf('.xml') !== -1) mime = 'application/xml';

                var cleanSrc = src ? String(src).split('#')[0] : '';
                if (src && globalThis.__subresourceMap) {
                    if (globalThis.__subresourceMap[src] !== undefined) {
                        text = globalThis.__subresourceMap[src];
                    } else if (cleanSrc && globalThis.__subresourceMap[cleanSrc] !== undefined) {
                        text = globalThis.__subresourceMap[cleanSrc];
                    } else if (cleanSrc) {
                        var slashIdx = cleanSrc.lastIndexOf('/');
                        if (slashIdx !== -1) {
                            var baseName = cleanSrc.substring(slashIdx + 1);
                            if (globalThis.__subresourceMap[baseName] !== undefined) {
                                text = globalThis.__subresourceMap[baseName];
                            }
                        }
                    }
                }
                if (text === null && src && typeof _mangoFetch === 'function') {
                    try {
                        var fullUrl = (typeof URL === 'function' && typeof location !== 'undefined' && location.href)
                            ? new URL(src, location.href).href
                            : src;
                        var origin = (typeof location !== 'undefined' && location.origin) ? location.origin : '';
                        var respStr = _mangoFetch(fullUrl, 'GET', '{}', null, origin, 'no-cors', false);
                        var resp = JSON.parse(respStr);
                        if (resp && resp.ok && resp.body !== undefined) {
                            text = resp.body;
                            if (globalThis.__subresourceMap) {
                                globalThis.__subresourceMap[src] = text;
                            }
                        }
                    } catch(e) {}
                }
            }

            if (mime === 'text/plain') {
                doc = (typeof document !== 'undefined' && document.implementation && typeof document.implementation.createHTMLDocument === 'function')
                    ? document.implementation.createHTMLDocument('')
                    : null;
                if (doc && doc.body) {
                    var pre = doc.createElement('pre');
                    pre.textContent = (text != null) ? text : '';
                    doc.body.appendChild(pre);
                }
            } else if (mime.indexOf('image/') === 0 && mime !== 'image/svg+xml') {
                doc = (typeof document !== 'undefined' && document.implementation && typeof document.implementation.createHTMLDocument === 'function')
                    ? document.implementation.createHTMLDocument('')
                    : null;
                if (doc && doc.body) {
                    var img = doc.createElement('img');
                    if (src) img.src = src;
                    doc.body.appendChild(img);
                }
            } else if (text !== null && typeof DOMParser !== 'undefined') {
                try {
                    doc = new DOMParser().parseFromString(text, mime);
                } catch(e) {}
            }

            if (!doc) {
                var isHtmlMime = (mime === 'text/html');
                if (isHtmlMime) {
                    doc = (typeof document !== 'undefined' && document.implementation && typeof document.implementation.createHTMLDocument === 'function')
                        ? document.implementation.createHTMLDocument('')
                        : null;
                    if (doc && text) {
                        _resetDocumentWithHtml(doc, text);
                    }
                } else {
                    doc = (typeof document !== 'undefined' && document.implementation && typeof document.implementation.createDocument === 'function')
                        ? document.implementation.createDocument(null, "")
                        : null;
                    if (doc) {
                        doc._isXml = true;
                        doc.contentType = mime;
                        doc._contentType = mime;
                    }
                }
            }

            // Register subframe HTML immediately only when scripting is disabled by sandbox
            // (otherwise `_mangoSyncSubframeToLayout` publishes after `<head>` scripts run so
            // pre-body scripts see the pre-navigation viewport).
            var regKey = (srcdoc !== null && srcdoc !== undefined) ? 'about:srcdoc' : src;
            var preSandbox = iframe.getAttribute ? iframe.getAttribute('sandbox') : null;
            var preAllowScripts = (preSandbox === null) || (preSandbox.indexOf('allow-scripts') !== -1);
            if (!preAllowScripts && typeof globalThis._mangoRegisterSubframeHtml === 'function' && text) {
                try {
                    if (regKey) {
                        globalThis._mangoRegisterSubframeHtml(regKey, text);
                    }
                } catch(e) {}
            }

            if (doc) {
                doc._regKey = regKey || '';
                if (srcdoc !== null && srcdoc !== undefined) {
                    doc._url = 'about:srcdoc';
                    doc.URL = 'about:srcdoc';
                    doc.documentURI = 'about:srcdoc';
                } else if (!srcTrimmed || srcLower === 'about:blank' || isJsUri) {
                    doc._url = 'about:blank';
                    doc.URL = 'about:blank';
                    doc.documentURI = 'about:blank';
                } else {
                    var resolvedSrc = String(src);
                    if (typeof fullUrl === 'string' && fullUrl) {
                        resolvedSrc = fullUrl;
                    } else {
                        try {
                            var ownerHref = (iframe.ownerDocument && iframe.ownerDocument.baseURI)
                                || (typeof location !== 'undefined' && location.href ? location.href : '');
                            if (ownerHref && !resolvedSrc.startsWith('data:')) {
                                resolvedSrc = new URL(resolvedSrc, ownerHref).href;
                            }
                        } catch(e) {}
                    }
                    doc._url = resolvedSrc;
                    doc.URL = resolvedSrc;
                    doc.documentURI = resolvedSrc;
                }

                if (doc._url && doc._url !== 'about:blank' && doc._url !== 'about:srcdoc' && !doc._url.startsWith('data:')) {
                    doc._baseURL = doc._url;
                    doc.baseURI = doc._url;
                } else if (typeof document !== 'undefined' && document.baseURI) {
                    doc._baseURL = document.baseURI;
                    doc.baseURI = document.baseURI;
                }
                if (typeof document !== 'undefined' && document.URL) {
                    doc.referrer = document.URL;
                }

                doc.readyState = 'loading';

                if (src) {
                    var hashIdx = String(src).indexOf('#');
                    if (hashIdx !== -1) {
                        var hash = String(src).substring(hashIdx + 1);
                        if (hash) {
                            doc._targetId = hash;
                            var targetEl = doc.getElementById ? doc.getElementById(hash) : null;
                            if (targetEl && targetEl.setAttribute) {
                                targetEl.setAttribute('data-mango-target', 'true');
                            }
                        }
                    }
                }

                var win = _getIframeContentWindow(iframe);
                doc.defaultView = win;
                doc._creationRealm = win;
                doc._hostFrame = iframe;
                doc._isActiveInFrame = true;
                if (win) {
                    var rawW = win._rawWin || win;
                    rawW._document = doc;
                }
                if (doc.implementation) doc.implementation._ownerDocument = doc;
                doc.contentType = mime;
                doc._contentType = mime;
                var docProto = (win && win.Document && win.Document.prototype) || (typeof globalThis.Document !== 'undefined' ? globalThis.Document.prototype : null);
                if (docProto) {
                    try { Object.setPrototypeOf(doc, docProto); } catch(e) {}
                }
                if (win && typeof globalThis._rebindWrapperRealm === 'function') {
                    var _initStack = [doc];
                    while (_initStack.length > 0) {
                        var _n = _initStack.pop();
                        if (!_n || typeof _n !== 'object') continue;
                        if (_n !== doc) {
                            try {
                                globalThis._rebindWrapperRealm(_n, win);
                            } catch(e) {}
                        }
                        var _kids = _n.childNodes || _n._childNodes;
                        if (_kids) {
                            for (var _ki = 0; _ki < _kids.length; _ki++) {
                                _initStack.push(_kids[_ki]);
                            }
                        }
                    }
                }
                if (typeof _canonicalCharset === 'function') {
                    var m = null;
                    if (text) {
                        m = /<meta\s+[^>]*?charset\s*=\s*["']?([^"'\s>/]+)/i.exec(text);
                        if (!m) m = /<meta\s+[^>]*?content\s*=\s*["'][^"']*?charset\s*=\s*([^"'\s;>]+)/i.exec(text);
                    }
                    if (!m && src) {
                        var qLabel = /[?&]label=([^&]+)/i.exec(src);
                        if (qLabel) m = [null, decodeURIComponent(qLabel[1])];
                    }
                    if (m && m[1]) {
                        var canon = _canonicalCharset(m[1]);
                        if (canon) {
                            doc._characterSet = canon;
                            doc.characterSet = canon;
                        }
                    }
                }
                iframe._contentDocument = doc;
                doc._headPolicyLocked = false;
                doc._responsivePolicy = null;
                doc._mangoEvalHeadPolicy = function() {
                    if (doc._headPolicyLocked) return doc._responsivePolicy;
                    var candidates = [];
                    if (doc.head && doc.head.children) {
                        for (var ci = 0; ci < doc.head.children.length; ci++) candidates.push(doc.head.children[ci]);
                    }
                    if (doc.documentElement && doc.documentElement.children) {
                        for (var di = 0; di < doc.documentElement.children.length; di++) candidates.push(doc.documentElement.children[di]);
                    }
                    for (var mi = 0; mi < candidates.length; mi++) {
                        var el = candidates[mi];
                        if (el && el.tagName && el.tagName.toLowerCase() === 'meta') {
                            var nm = el.getAttribute ? (el.getAttribute('name') || '') : '';
                            if (nm.trim().toLowerCase() === 'responsive-embedded-sizing') {
                                return el.hasAttribute && el.hasAttribute('content') ? (el.getAttribute('content') || '') : null;
                            }
                        }
                    }
                    return null;
                };
                // Latch initial `<meta name="responsive-embedded-sizing">` parsed in `<head>`
                // immediately so removing it in a `<head>` script does not revoke it.
                var initialMetaPol = doc._mangoEvalHeadPolicy();
                if (initialMetaPol !== null) {
                    doc._responsivePolicy = initialMetaPol;
                }
                // Execute scripts in subframe context (if not sandboxed without allow-scripts)
                var sandboxAttr = iframe.getAttribute ? iframe.getAttribute('sandbox') : null;
                var allowScripts = (sandboxAttr === null) || (sandboxAttr.indexOf('allow-scripts') !== -1);
                var lockHeadPolicy = function() {
                    if (!doc._headPolicyLocked) {
                        if (doc._responsivePolicy === null || doc._responsivePolicy === undefined) {
                            doc._responsivePolicy = doc._mangoEvalHeadPolicy();
                        }
                        doc._headPolicyLocked = true;
                        doc._mangoViewportW = null;
                        doc._mangoViewportH = null;
                    }
                };
                doc.open = function() {
                    doc._opened = true;
                    doc._writeBuffer = '';
                    doc.readyState = 'loading';
                    return doc;
                };
                doc.write = function() {
                    var str = Array.prototype.join.call(arguments, '');
                    if (doc._opened) {
                        doc._writeBuffer = (doc._writeBuffer || '') + str;
                        return;
                    }
                    var frag = doc.createElement('div');
                    frag.innerHTML = str;
                    var targetContainer = (!doc._headPolicyLocked && doc.head) ? doc.head : (doc.body || doc.documentElement);
                    while (frag.firstChild) {
                        var ch = frag.firstChild;
                        frag.removeChild(ch);
                        if (targetContainer && targetContainer.appendChild) {
                            ch._ownerDocument = doc;
                            ch.ownerDocument = doc;
                            targetContainer.appendChild(ch);
                        }
                    }
                    if (!doc._isExecutingScripts && typeof _mangoSyncSubframeToLayout === 'function') {
                        _mangoSyncSubframeToLayout(iframe, doc);
                    }
                };
                doc.writeln = function() {
                    doc.write(Array.prototype.join.call(arguments, '') + '\n');
                };
                doc.close = function() {
                    if (!doc._opened) return doc;
                    doc._opened = false;
                    var written = doc._writeBuffer || '';
                    doc._writeBuffer = '';
                    _resetDocumentWithHtml(doc, written);
                    if (win && typeof globalThis._rebindWrapperRealm === 'function') {
                        var _reStack = [doc];
                        while (_reStack.length > 0) {
                            var _rn = _reStack.pop();
                            if (!_rn || typeof _rn !== 'object') continue;
                            if (_rn !== doc) {
                                try {
                                    globalThis._rebindWrapperRealm(_rn, win);
                                } catch(e) {}
                            }
                            var _rkids = _rn.childNodes || _rn._childNodes;
                            if (_rkids) {
                                for (var _rki = 0; _rki < _rkids.length; _rki++) {
                                    _reStack.push(_rkids[_rki]);
                                }
                            }
                        }
                    }
                    if (allowScripts) {
                        _executeSubframeScripts(iframe, doc, win, null);
                    }
                    doc.readyState = 'complete';
                    if (typeof _mangoSyncSubframeToLayout === 'function') {
                        _mangoSyncSubframeToLayout(iframe, doc);
                    }
                    if (allowScripts) {
                        var prevActive = globalThis._currentActiveWindow;
                        globalThis._currentActiveWindow = win;
                        try {
                            var dclEvt = (typeof Event === 'function') ? new Event('DOMContentLoaded', { bubbles: true }) : { type: 'DOMContentLoaded', bubbles: true };
                            if (typeof doc.dispatchEvent === 'function') doc.dispatchEvent(dclEvt);
                            var loadEvt = (typeof Event === 'function') ? new Event('load') : { type: 'load' };
                            if (win && typeof win.dispatchEvent === 'function') win.dispatchEvent(loadEvt);
                        } catch(e) {} finally {
                            globalThis._currentActiveWindow = prevActive;
                        }
                        if (typeof _mangoSyncSubframeToLayout === 'function') {
                            _mangoSyncSubframeToLayout(iframe, doc);
                        }
                    }
                    return doc;
                };
                doc._mangoViewportW = (iframe.clientWidth > 0) ? iframe.clientWidth : 300;
                doc._mangoViewportH = (iframe.clientHeight > 0) ? iframe.clientHeight : 150;

                if (allowScripts && !doc._hasWellFormednessError) {
                    _executeSubframeScripts(iframe, doc, win, lockHeadPolicy);
                }
                lockHeadPolicy();
                doc.readyState = 'interactive';
                if (typeof _mangoSyncSubframeToLayout === 'function') {
                    _mangoSyncSubframeToLayout(iframe, doc);
                }
                if (allowScripts && !doc._hasWellFormednessError) {
                    var prevDclActive = globalThis._currentActiveWindow;
                    globalThis._currentActiveWindow = win;
                    try {
                        var dclEvt = (typeof Event === 'function') ? new Event('DOMContentLoaded', { bubbles: true }) : { type: 'DOMContentLoaded', bubbles: true };
                        if (typeof doc.dispatchEvent === 'function') doc.dispatchEvent(dclEvt);
                    } catch(e) {} finally {
                        globalThis._currentActiveWindow = prevDclActive;
                    }
                    if (typeof _mangoSyncSubframeToLayout === 'function') {
                        _mangoSyncSubframeToLayout(iframe, doc);
                    }
                }
            }
        }
        return iframe._contentDocument || null;
    }
    globalThis._getIframeContentDocument = _getIframeContentDocument;

    function _mangoSyncSubframeToLayout(iframe, doc) {
        if (!iframe || !doc) return;
        var regKey = doc._regKey || (iframe.getAttribute ? iframe.getAttribute('src') : '') || '';
        var headHtml = (doc.head && doc.head.innerHTML !== undefined) ? doc.head.innerHTML : '';
        var bodyHtml = (doc.body && doc.body.innerHTML !== undefined) ? doc.body.innerHTML : '';
        var htmlStyle = (doc.documentElement && doc.documentElement.getAttribute) ? (doc.documentElement.getAttribute('style') || '') : '';
        var bodyStyle = (doc.body && doc.body.getAttribute) ? (doc.body.getAttribute('style') || '') : '';
        var htmlAttr = htmlStyle ? (' style="' + htmlStyle.replace(/"/g, '&quot;') + '"') : '';
        var bodyAttr = bodyStyle ? (' style="' + bodyStyle.replace(/"/g, '&quot;') + '"') : '';
        var fullHtml = '<!doctype html><html' + htmlAttr + '><head>' + headHtml + '</head><body' + bodyAttr + '>' + bodyHtml + '</body></html>';
        iframe._lastSubframeHtml = fullHtml;
        var pol = (doc._responsivePolicy !== undefined) ? doc._responsivePolicy : null;
        iframe._lastSubframePolicy = pol;
        if (regKey && typeof globalThis._mangoRegisterSubframeHtml === 'function') {
            globalThis._mangoRegisterSubframeHtml(regKey, fullHtml);
            var rawSrc = iframe.getAttribute ? iframe.getAttribute('src') : '';
            if (rawSrc && rawSrc !== regKey) {
                globalThis._mangoRegisterSubframeHtml(rawSrc, fullHtml);
            }
        }
        if (regKey && typeof globalThis._mangoRegisterSubframePolicy === 'function') {
            globalThis._mangoRegisterSubframePolicy(regKey, pol);
            var rawSrc2 = iframe.getAttribute ? iframe.getAttribute('src') : '';
            if (rawSrc2 && rawSrc2 !== regKey) {
                globalThis._mangoRegisterSubframePolicy(rawSrc2, pol);
            }
        }
        if (typeof globalThis._mangoMarkDomDirty === 'function') {
            globalThis._mangoMarkDomDirty();
        }
    }
    globalThis._mangoSyncSubframeToLayout = _mangoSyncSubframeToLayout;

    globalThis._mangoTriggerStaticFrames = function() {
        if (typeof document === 'undefined' || !document.querySelectorAll) return;
        var frames = document.querySelectorAll('iframe');
        for (var i = 0; i < frames.length; i++) {
            (function(f) {
                if (f && !f._contentDocument && !f._mangoStaticScheduled) {
                    f._mangoStaticScheduled = true;
                    setTimeout(function() {
                        if (typeof _triggerFrameLoad === 'function') _triggerFrameLoad(f);
                    }, 0);
                }
            })(frames[i]);
        }
    };

    function _triggerFrameLoad(self) {
        if (!self || self._isTriggeringLoad) return;
        self._isTriggeringLoad = true;
        var finishLoad = function() {
            var doc = self._contentDocument;
            var win = self._contentWindow;
            if (doc) {
                doc.readyState = 'complete';
            }
            if (win && typeof win.dispatchEvent === 'function') {
                var prevActive = globalThis._currentActiveWindow;
                globalThis._currentActiveWindow = win;
                try {
                    var wLoadEvt = (typeof Event === 'function') ? new Event('load') : { type: 'load' };
                    win.dispatchEvent(wLoadEvt);
                } catch(e) {} finally {
                    globalThis._currentActiveWindow = prevActive;
                }
            }
            if (doc && typeof _mangoSyncSubframeToLayout === 'function') {
                _mangoSyncSubframeToLayout(self, doc);
            }
            var evt = (typeof Event === 'function') ? new Event('load') : { type: 'load', target: self, currentTarget: self };
            try { evt._trusted = true; } catch(e) {}
            try {
                Object.defineProperty(evt, 'target', { value: self, writable: true, configurable: true });
                Object.defineProperty(evt, 'currentTarget', { value: self, writable: true, configurable: true });
            } catch(e) {}

            if (typeof self.dispatchEvent === 'function') {
                try { self.dispatchEvent(evt); } catch(e) {}
            } else if (typeof self.onload === 'function') {
                try { self.onload.call(self, evt); } catch(e) {}
            }
            if (typeof globalThis._mangoMarkDomDirty === 'function') {
                globalThis._mangoMarkDomDirty();
            }
        };
        try {
            if (typeof _getIframeContentDocument === 'function') {
                _getIframeContentDocument(self);
            }
            var doc = self._contentDocument;
            var imgPromises = [];
            if (doc && doc.getElementsByTagName && typeof fetch === 'function') {
                var imgs = doc.getElementsByTagName('img');
                for (var ii = 0; ii < imgs.length; ii++) {
                    var im = imgs[ii];
                    var imSrc = im && im.getAttribute ? im.getAttribute('src') : null;
                    if (imSrc) {
                        try {
                            var absImg = (typeof URL === 'function' && (doc.baseURI || doc._url))
                                ? new URL(imSrc, doc.baseURI || doc._url).href
                                : imSrc;
                            if (absImg.indexOf('http') === 0) {
                                imgPromises.push(fetch(absImg).catch(function() { return null; }));
                            }
                        } catch(e) {}
                    }
                }
            }
            if (imgPromises.length > 0 && typeof Promise !== 'undefined') {
                Promise.all(imgPromises).then(function() {
                    finishLoad();
                });
            } else {
                setTimeout(finishLoad, 0);
            }
        } finally {
            self._isTriggeringLoad = false;
        }
    }
    globalThis._triggerFrameLoad = _triggerFrameLoad;

    // Standard HTMLIFrameElement prototype bindings
    if (globalThis.HTMLIFrameElement && globalThis.HTMLIFrameElement.prototype) {
        Object.defineProperty(globalThis.HTMLIFrameElement.prototype, 'src', {
            get: function() { return (this.getAttributeNS ? (this.getAttributeNS(null, 'src') || '') : (this.getAttribute ? (this.getAttribute('src') || '') : '')); },
            set: function(val) {
                var s = String(val);
                if (this.setAttribute) this.setAttribute('src', s);
                if (typeof globalThis._rotateSubframeRealm === 'function') {
                    globalThis._rotateSubframeRealm(this);
                } else {
                    if (this._contentDocument) this._contentDocument._isActiveInFrame = false;
                    this._contentDocument = null;
                }
                var self = this;
                if (self.isConnected) {
                    if (typeof queueMicrotask === 'function') {
                        queueMicrotask(function() { _triggerFrameLoad(self); });
                    } else {
                        setTimeout(function() { _triggerFrameLoad(self); }, 0);
                    }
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
                if (typeof globalThis._rotateSubframeRealm === 'function') {
                    globalThis._rotateSubframeRealm(this);
                } else {
                    if (this._contentDocument) this._contentDocument._isActiveInFrame = false;
                    this._contentDocument = null;
                }
                var self = this;
                if (self.isConnected) {
                    if (typeof queueMicrotask === 'function') {
                        queueMicrotask(function() { _triggerFrameLoad(self); });
                    } else {
                        setTimeout(function() { _triggerFrameLoad(self); }, 0);
                    }
                }
            },
            configurable: true,
            enumerable: true
        });

        Object.defineProperty(globalThis.HTMLIFrameElement.prototype, 'contentWindow', {
            get: function() { return _getIframeContentWindow(this); },
            configurable: true,
            enumerable: true
        });

        Object.defineProperty(globalThis.HTMLIFrameElement.prototype, 'contentDocument', {
            get: function() { return _getIframeContentDocument(this); },
            configurable: true,
            enumerable: true
        });

        globalThis.HTMLIFrameElement.prototype.getSVGDocument = function() {
            return this.contentDocument || null;
        };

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
    }

    // ── Document open/write/close full tree rebuild ─────────────────────────────
    function _resetDocumentWithHtml(doc, text) {
        if (!doc) return;
        while (doc.firstChild) {
            doc.removeChild(doc.firstChild);
        }

        var markup = String(text || '');
        var dtMatch = /<!DOCTYPE\s+([^\s>]+)(?:\s+(PUBLIC|SYSTEM)\s+(?:"([^"]*)"|'([^']*)'))?(?:\s+(?:"([^"]*)"|'([^']*)'))?[^>]*>/i.exec(markup);
        if (dtMatch) {
            var dtName = dtMatch[1] || 'html';
            var pubId = '';
            var sysId = '';
            if (dtMatch[2] && dtMatch[2].toUpperCase() === 'PUBLIC') {
                pubId = dtMatch[3] !== undefined ? dtMatch[3] : (dtMatch[4] || '');
                sysId = dtMatch[5] !== undefined ? dtMatch[5] : (dtMatch[6] || '');
            } else if (dtMatch[2] && dtMatch[2].toUpperCase() === 'SYSTEM') {
                sysId = dtMatch[3] !== undefined ? dtMatch[3] : (dtMatch[4] || '');
            }
            var dt = (doc.implementation && typeof doc.implementation.createDocumentType === 'function')
                ? doc.implementation.createDocumentType(dtName, pubId, sysId)
                : null;
            if (dt) {
                dt._ownerDocument = doc;
                dt.ownerDocument = doc;
                dt._parentNode = doc;
                dt.parentNode = doc;
                doc._doctype = dt;
                try { delete doc.doctype; } catch(e) {}
                doc.appendChild(dt);
            }
        }

        function _setAttrsFromTag(el, attrString) {
            if (!el || !attrString) return;
            var re = /([a-zA-Z0-9_\-:]+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+)))?/g;
            var m;
            while ((m = re.exec(attrString)) !== null) {
                var name = m[1];
                if (!name || name === '/' || name === '!') continue;
                var val = m[2] !== undefined ? m[2] : (m[3] !== undefined ? m[3] : (m[4] !== undefined ? m[4] : ""));
                try { el.setAttribute(name, val); } catch(e) {}
            }
        }

        var htmlEl = doc.createElement('html');
        doc.appendChild(htmlEl);
        doc._documentElement = htmlEl;
        try { delete doc.documentElement; } catch(e) {}

        var headEl = doc.createElement('head');
        var bodyEl = doc.createElement('body');
        htmlEl.appendChild(headEl);
        htmlEl.appendChild(bodyEl);
        doc.head = headEl;
        doc.body = bodyEl;

        var cleaned = markup.replace(/<!DOCTYPE[^>]*>/i, '').trim();
        var htmlTagMatch = /<html([^>]*)>/i.exec(cleaned);
        if (htmlTagMatch && htmlTagMatch[1]) {
            _setAttrsFromTag(htmlEl, htmlTagMatch[1]);
        }
        var headTagMatch = /<head([^>]*)>/i.exec(cleaned);
        if (headTagMatch && headTagMatch[1]) {
            _setAttrsFromTag(headEl, headTagMatch[1]);
        }
        var bodyTagMatch = /<body([^>]*)>/i.exec(cleaned);
        if (bodyTagMatch && bodyTagMatch[1]) {
            _setAttrsFromTag(bodyEl, bodyTagMatch[1]);
        }
        var headMatch = /<head[^>]*>([\s\S]*?)<\/head>/i.exec(cleaned);
        var bodyMatch = /<body[^>]*>([\s\S]*?)<\/body>/i.exec(cleaned);

        var bIdx = cleaned.search(/<body[^>]*>/i);
        if (bIdx !== -1) {
            var beforeBody = cleaned.substring(0, bIdx);
            var afterBody = cleaned.substring(bIdx).replace(/^<body[^>]*>/i, '').replace(/<\/body>[\s\S]*$/i, '');
            var hMatch = /<head[^>]*>([\s\S]*?)<\/head>/i.exec(beforeBody);
            var headContent = hMatch ? hMatch[1] : beforeBody.replace(/^<head[^>]*>/i, '');
            if (hMatch) {
                var afterHeadEnd = beforeBody.slice(hMatch.index + hMatch[0].length);
                if (afterHeadEnd && afterHeadEnd.trim()) {
                    var metaTags = [];
                    var leftover = afterHeadEnd.replace(/<(?:meta|link|base)\b[^>]*\/?>|<(?:style|title|noscript)\b[^>]*>[\s\S]*?<\/(?:style|title|noscript)>/gi, function(m) {
                        metaTags.push(m);
                        return '';
                    });
                    if (metaTags.length > 0) headContent += metaTags.join('');
                    if (leftover && leftover.trim()) afterBody = leftover + afterBody;
                }
            }
            headEl.innerHTML = headContent;
            bodyEl.innerHTML = afterBody;
        } else if (headMatch) {
            var afterH = cleaned.substring(cleaned.indexOf('</head>') + 7);
            var extraHead = '';
            while (true) {
                var mLead = afterH.match(/^\s*(<(?:meta|link|base)\b[^>]*\/?>|<(?:style|title|noscript)\b[^>]*>[\s\S]*?<\/(?:style|title|noscript)>|<!--[\s\S]*?-->)/i);
                if (!mLead) break;
                extraHead += mLead[0];
                afterH = afterH.slice(mLead[0].length);
            }
            headEl.innerHTML = headMatch[1] + extraHead;
            bodyEl.innerHTML = afterH.replace(/<\/?body[^>]*>/gi, '');
        } else {
            var temp = doc.createElement('div');
            temp.innerHTML = cleaned;
            var headTags = { 'title': true, 'style': true, 'meta': true, 'link': true, 'base': true };
            while (temp.firstChild) {
                var child = temp.firstChild;
                temp.removeChild(child);
                var tname = (child.tagName || '').toLowerCase();
                if (headTags[tname]) {
                    headEl.appendChild(child);
                } else {
                    bodyEl.appendChild(child);
                }
            }
        }

        function setDocOnSubtree(n) {
            if (!n) return;
            n._ownerDocument = doc;
            n.ownerDocument = doc;
            if (n._cachedChildNodes) delete n._cachedChildNodes;
            var kids = n.childNodes || n._childNodes || [];
            for (var k = 0; k < kids.length; k++) {
                var c = kids[k];
                if (c) {
                    c._parentNode = n;
                    setDocOnSubtree(c);
                }
            }
        }
        setDocOnSubtree(htmlEl);
    }
    globalThis._resetDocumentWithHtml = _resetDocumentWithHtml;
