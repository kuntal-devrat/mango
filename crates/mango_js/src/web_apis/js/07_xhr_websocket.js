    // ── 22. XMLHttpRequest (legacy compatibility) ─────────────────────────────
    function XMLHttpRequestUpload() {
        EventTarget.call(this);
        this.onloadstart = null;
        this.onprogress  = null;
        this.onabort     = null;
        this.onerror     = null;
        this.onload      = null;
        this.ontimeout   = null;
        this.onloadend   = null;
    }
    XMLHttpRequestUpload.prototype = Object.create(EventTarget.prototype);
    globalThis.XMLHttpRequestUpload = XMLHttpRequestUpload;

    function XMLHttpRequest() {
        EventTarget.call(this);
        this.readyState    = 0; // UNSENT
        this.status        = 0;
        this.statusText    = '';
        this.responseText  = '';
        this.response      = '';
        this.responseType  = '';
        this.responseURL   = '';
        this.responseXML   = null;
        this.timeout       = 0;
        this.withCredentials = false;
        this.upload        = new XMLHttpRequestUpload();
        this.onreadystatechange = null;
        this.onloadstart   = null;
        this.onprogress    = null;
        this.onabort       = null;
        this.onerror       = null;
        this.onload        = null;
        this.ontimeout     = null;
        this.onloadend     = null;
        this._method       = 'GET';
        this._url          = '';
        this._async        = true;
        this._headers      = {};
        this._responseHeaders = {};
        this._aborted      = false;
    }
    XMLHttpRequest.prototype = Object.create(EventTarget.prototype);
    var _xhrConsts = { UNSENT: 0, OPENED: 1, HEADERS_RECEIVED: 2, LOADING: 3, DONE: 4 };
    Object.assign(XMLHttpRequest, _xhrConsts);
    Object.assign(XMLHttpRequest.prototype, _xhrConsts);

    XMLHttpRequest.prototype.open = function(method, url, async, user, password) {
        this._method = String(method || 'GET').toUpperCase();
        this._url    = String(url || '');
        this._async  = async !== false;
        this._aborted = false;
        this._setReadyState(1 /* OPENED */);
    };
    XMLHttpRequest.prototype.setRequestHeader = function(k, v) {
        var lk = String(k).toLowerCase();
        this._headers[lk] = this._headers[lk] ? this._headers[lk] + ', ' + String(v) : String(v);
    };
    XMLHttpRequest.prototype.getResponseHeader = function(k) {
        if (this.readyState < 2) return null;
        var lk = String(k).toLowerCase();
        return this._responseHeaders[lk] !== undefined ? this._responseHeaders[lk] : null;
    };
    XMLHttpRequest.prototype.getAllResponseHeaders = function() {
        if (this.readyState < 2) return '';
        var lines = [];
        for (var k in this._responseHeaders) {
            lines.push(k + ': ' + this._responseHeaders[k]);
        }
        return lines.join('\r\n') + (lines.length > 0 ? '\r\n' : '');
    };
    XMLHttpRequest.prototype.overrideMimeType = function(m) {
        this._overrideMime = m;
    };
    XMLHttpRequest.prototype._makeXhrEvent = function(type, extra) {
        var evt;
        if (typeof globalThis.Event === 'function') {
            evt = new globalThis.Event(type);
        } else {
            evt = { type: type };
        }
        if (extra) {
            for (var k in extra) {
                try { evt[k] = extra[k]; } catch(e) {}
            }
        }
        return evt;
    };
    XMLHttpRequest.prototype.abort = function() {
        if (this.readyState > 0 && this.readyState < 4) {
            this._aborted = true;
            this._setReadyState(4);
            this.dispatchEvent(this._makeXhrEvent('abort'));
            this.dispatchEvent(this._makeXhrEvent('loadend'));
        }
    };
    XMLHttpRequest.prototype._applyResponse = function(url, result) {
        if (this._aborted) return;
        if (!result || result.error || !result.status) {
            this.status = 0;
            this.statusText = '';
            this._setReadyState(4 /* DONE */);
            this.dispatchEvent(this._makeXhrEvent('error', { message: (result && result.error) || 'Network error' }));
            this.dispatchEvent(this._makeXhrEvent('loadend'));
            return;
        }
        this._responseHeaders = {};
        if (result.headers && typeof result.headers === 'object') {
            for (var hk in result.headers) {
                this._responseHeaders[String(hk).toLowerCase()] = String(result.headers[hk]);
            }
        }
        if (result.contentType && !this._responseHeaders['content-type']) {
            this._responseHeaders['content-type'] = result.contentType;
        }
        this.status      = result.status;
        this.statusText  = result.statusText || (result.status === 200 ? 'OK' : String(result.status));
        this.responseURL = result.url || url;
        this._setReadyState(2 /* HEADERS_RECEIVED */);

        this._setReadyState(3 /* LOADING */);
        var bodyText = result.body || '';
        this.responseText = bodyText;
        var decodedBytes = null;
        if (result.bodyBase64 && typeof atob === 'function') {
            try {
                var bin = atob(result.bodyBase64);
                decodedBytes = new Uint8Array(bin.length);
                for (var bi = 0; bi < bin.length; bi++) decodedBytes[bi] = bin.charCodeAt(bi);
            } catch(e) { decodedBytes = null; }
        }
        if (this.responseType === 'json') {
            try { this.response = JSON.parse(bodyText); } catch(_) { this.response = null; }
        } else if (this.responseType === 'arraybuffer') {
            this.response = decodedBytes ? decodedBytes.buffer : new TextEncoder().encode(bodyText).buffer;
        } else if (this.responseType === 'blob') {
            this.response = new Blob([decodedBytes || bodyText], { type: result.contentType || 'text/plain' });
        } else {
            this.response = bodyText;
        }

        var loadedLen = decodedBytes ? decodedBytes.byteLength : bodyText.length;
        this._setReadyState(4 /* DONE */);
        this.dispatchEvent(this._makeXhrEvent('progress', { lengthComputable: true, loaded: loadedLen, total: loadedLen }));
        // WHATWG XHR: any received HTTP response (including 4xx/5xx) fires 'load', not 'error'.
        this.dispatchEvent(this._makeXhrEvent('load'));
        this.dispatchEvent(this._makeXhrEvent('loadend'));
    };
    XMLHttpRequest.prototype.send = function(body) {
        var self = this;
        if (this._aborted) return;
        this.dispatchEvent(this._makeXhrEvent('loadstart'));
        this.upload.dispatchEvent(this._makeXhrEvent('loadstart'));

        var hdrs = JSON.stringify(this._headers);
        var b    = (body !== undefined && body !== null) ? String(body) : '';
        var url  = this._url;
        if (url && !/^[a-zA-Z][a-zA-Z0-9+.-]*:/.test(url)) {
            try {
                var base = (globalThis.location && globalThis.location.href && globalThis.location.href !== 'about:blank')
                    ? globalThis.location.href
                    : 'http://localhost/';
                url = new URL(url, base).href;
            } catch(e) {}
        }
        var pageOrigin = (globalThis.location && globalThis.location.origin) ? globalThis.location.origin : '';
        var creds = !!this.withCredentials;

        if (!this._async) {
            try {
                self.upload.dispatchEvent(self._makeXhrEvent('progress', { lengthComputable: true, loaded: b.length, total: b.length }));
                self.upload.dispatchEvent(self._makeXhrEvent('load'));
                self.upload.dispatchEvent(self._makeXhrEvent('loadend'));
                var syncResult = JSON.parse(_mangoFetch(url, self._method, hdrs, b, pageOrigin, 'cors', creds));
                self._applyResponse(url, syncResult);
            } catch(e) {
                self._applyResponse(url, { error: e && e.message ? e.message : String(e) });
            }
            return;
        }

        if (typeof globalThis._mangoStartRawFetch === 'function') {
            self.upload.dispatchEvent(self._makeXhrEvent('progress', { lengthComputable: true, loaded: b.length, total: b.length }));
            self.upload.dispatchEvent(self._makeXhrEvent('load'));
            self.upload.dispatchEvent(self._makeXhrEvent('loadend'));
            globalThis._mangoStartRawFetch(url, self._method, hdrs, b, pageOrigin, 'cors', creds, function(res) {
                self._applyResponse(url, res);
            });
            return;
        }

        setTimeout(function() {
            if (self._aborted) return;
            try {
                self.upload.dispatchEvent(self._makeXhrEvent('progress', { lengthComputable: true, loaded: b.length, total: b.length }));
                self.upload.dispatchEvent(self._makeXhrEvent('load'));
                self.upload.dispatchEvent(self._makeXhrEvent('loadend'));
                var result = JSON.parse(_mangoFetch(url, self._method, hdrs, b, pageOrigin, 'cors', creds));
                self._applyResponse(url, result);
            } catch(e) {
                self._applyResponse(url, { error: e && e.message ? e.message : String(e) });
            }
        }, 0);
    };
    XMLHttpRequest.prototype._setReadyState = function(rs) {
        this.readyState = rs;
        this.dispatchEvent(this._makeXhrEvent('readystatechange'));
    };
    globalThis.XMLHttpRequest = XMLHttpRequest;

    // ── 23. WebSocket ─────────────────────────────────────────────────────────
    var _nextWsId = 1;
    var _activeWebSockets = {};

    globalThis._mangoDispatchWsOpen = function(id, protocol) {
        var ws = _activeWebSockets[id];
        if (!ws) return;
        ws.readyState = 1; // OPEN
        ws.protocol = protocol || '';
        var evt = (typeof globalThis.Event === 'function')
            ? new globalThis.Event('open')
            : { type: 'open', target: ws };
        if (typeof ws.onopen === 'function') try { ws.onopen(evt); } catch(e) {}
        ws.dispatchEvent(evt);
    };

    globalThis._mangoDispatchWsMessage = function(id, data) {
        var ws = _activeWebSockets[id];
        if (!ws) return;
        var evt = (typeof globalThis.MessageEvent === 'function')
            ? new globalThis.MessageEvent('message', { data: data, origin: ws.url, source: ws })
            : { type: 'message', data: data, origin: ws.url, target: ws };
        if (typeof ws.onmessage === 'function') try { ws.onmessage(evt); } catch(e) {}
        ws.dispatchEvent(evt);
    };

    globalThis._mangoDispatchWsError = function(id, msg) {
        var ws = _activeWebSockets[id];
        if (!ws) return;
        var evt = (typeof globalThis.ErrorEvent === 'function')
            ? new globalThis.ErrorEvent('error', { message: msg })
            : { type: 'error', message: msg, target: ws };
        if (typeof ws.onerror === 'function') try { ws.onerror(evt); } catch(e) {}
        ws.dispatchEvent(evt);
    };

    globalThis._mangoDispatchWsClose = function(id, code, reason, wasClean) {
        var ws = _activeWebSockets[id];
        if (!ws) return;
        ws.readyState = 3; // CLOSED
        var evt = (typeof globalThis.CloseEvent === 'function')
            ? new globalThis.CloseEvent('close', { code: code, reason: reason, wasClean: wasClean })
            : { type: 'close', code: code, reason: reason, wasClean: wasClean, target: ws };
        if (typeof ws.onclose === 'function') try { ws.onclose(evt); } catch(e) {}
        ws.dispatchEvent(evt);
        delete _activeWebSockets[id];
    };

    function WebSocket(url, protocols) {
        EventTarget.call(this);
        this.url           = String(url || '');
        this.protocol      = '';
        this.extensions    = '';
        this.bufferedAmount = 0;
        this.readyState    = 0; // CONNECTING
        this.binaryType    = 'blob';
        this.onopen        = null;
        this.onclose       = null;
        this.onmessage     = null;
        this.onerror       = null;

        var id = _nextWsId++;
        this._wsId = id;
        _activeWebSockets[id] = this;

        if (typeof _mangoWsConnect === 'function') {
            _mangoWsConnect(id, this.url, String(protocols || ''));
        }
    }
    WebSocket.CONNECTING = 0;
    WebSocket.OPEN       = 1;
    WebSocket.CLOSING    = 2;
    WebSocket.CLOSED     = 3;
    WebSocket.prototype = Object.create(EventTarget.prototype);
    Object.assign(WebSocket.prototype, {
        CONNECTING: 0, OPEN: 1, CLOSING: 2, CLOSED: 3,
        send: function(data) {
            if (this.readyState !== 1) {
                throw new Error("InvalidStateError: The WebSocket connection is not in the OPEN state.");
            }
            if (typeof _mangoWsSend === 'function') {
                _mangoWsSend(this._wsId, String(data));
            }
        },
        close: function(code, reason) {
            if (this.readyState === 2 || this.readyState === 3) return;
            this.readyState = 2; // CLOSING
            if (typeof _mangoWsClose === 'function') {
                _mangoWsClose(this._wsId, code !== undefined ? code : 1000, String(reason || ''));
            }
        }
    });
    globalThis.WebSocket = WebSocket;
    if (typeof window !== 'undefined') {
        window.WebSocket = WebSocket;
    }

    // ── 24. EventSource ───────────────────────────────────────────────────────
    function EventSource(url, eventSourceInitDict) {
        EventTarget.call(this);
        this.url = String(url || '');
        this.withCredentials = !!(eventSourceInitDict && eventSourceInitDict.withCredentials);
        this.readyState = 0; // CONNECTING
        this.onopen = null;
        this.onmessage = null;
        this.onerror = null;

        var self = this;
        setTimeout(function() {
            if (self.readyState === 0) {
                self.readyState = 1; // OPEN
                var openEvt = { type: 'open', target: self };
                if (typeof self.onopen === 'function') try { self.onopen(openEvt); } catch(e) {}
                self.dispatchEvent(openEvt);
            }
        }, 0);
    }
    EventSource.CONNECTING = 0;
    EventSource.OPEN       = 1;
    EventSource.CLOSED     = 2;
    EventSource.prototype = Object.create(EventTarget.prototype);
    Object.assign(EventSource.prototype, {
        CONNECTING: 0, OPEN: 1, CLOSED: 2,
        close: function() {
            this.readyState = 2; // CLOSED
        }
    });
    globalThis.EventSource = EventSource;
    if (typeof window !== 'undefined') {
        window.EventSource = EventSource;
    }

