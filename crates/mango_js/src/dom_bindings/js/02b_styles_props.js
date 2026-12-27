        Object.defineProperty(base, 'cssText', {
            get: function() {
                var str = "";
                if (base._props) {
                    for (var k in base._props) {
                        if (base._props.hasOwnProperty(k) && base._props[k] !== undefined && base._props[k] !== null && base._props[k] !== "") {
                            var prioSuffix = (base._priorities && base._priorities[k] === 'important') ? " !important" : "";
                            str += k + ": " + base._props[k] + prioSuffix + "; ";
                        }
                    }
                }
                return str.trim();
            },
            set: function(val) {
                base._props = {};
                base._priorities = {};
                var s = (val === null || val === undefined) ? "" : String(val);
                loadFromRawStyle(s);
                syncToDom();
            },
            configurable: true,
            enumerable: true
        });

        Object.defineProperty(base, 'length', {
            get: function() {
                return base._props ? Object.keys(base._props).length : 0;
            },
            configurable: true,
            enumerable: false
        });

        Object.defineProperty(base, 'cssFloat', {
            get: function() { return base.getPropertyValue('float'); },
            set: function(v) { base.setProperty('float', v); },
            configurable: true,
            enumerable: true
        });

        var origGetPropVal = base.getPropertyValue;
        var origGetPropPrio = base.getPropertyPriority;
        var origSetProp = base.setProperty;

        function loadFromRawStyle(raw) {
            base._props = {};
            base._priorities = {};
            base._lastRawStyle = raw;
            if (!raw) return;
            var decls = String(raw).split(';');
            for (var i = 0; i < decls.length; i++) {
                var d = decls[i].trim();
                if (!d) continue;
                var colon = d.indexOf(':');
                if (colon !== -1) {
                    var prop = d.slice(0, colon).trim().toLowerCase();
                    var val = d.slice(colon + 1).trim();
                    if (!val) continue;
                    var impMatch = /\s*!\s*important\s*$/i.exec(val);
                    var prio = impMatch ? 'important' : '';
                    if (impMatch) {
                        val = val.slice(0, impMatch.index).trim();
                    }
                    if (!val) continue;
                    base._syncing = true;
                    try {
                        origSetProp.call(base, prop, val, prio);
                    } finally {
                        base._syncing = false;
                    }
                }
            }
        }
        function ensureStyleAttrSynced() {
            if (base._syncing) return;
            var curRaw = null;
            if (el && typeof el.getAttribute === 'function') {
                curRaw = el.getAttribute("style");
            }
            if ((curRaw === null || curRaw === undefined)
                && nodeId !== undefined && typeof _getAttribute === 'function') {
                curRaw = _getAttribute(nodeId, "style");
            }
            if (curRaw !== base._lastRawStyle) {
                loadFromRawStyle(curRaw);
            }
        }
        base._ensureSynced = ensureStyleAttrSynced;
        base.getPropertyValue = function(p) {
            ensureStyleAttrSynced();
            return origGetPropVal.call(this, p);
        };
        base.getPropertyPriority = function(p) {
            ensureStyleAttrSynced();
            return origGetPropPrio ? origGetPropPrio.call(this, p) : "";
        };
        base.setProperty = function(p, v, prio) {
            ensureStyleAttrSynced();
            return origSetProp.call(this, p, v, prio);
        };

        var rawStyle = null;
        if (el && typeof el.getAttribute === 'function') {
            rawStyle = el.getAttribute("style");
        }
        if ((rawStyle === null || rawStyle === undefined)
            && nodeId !== undefined && typeof _getAttribute === 'function') {
            rawStyle = _getAttribute(nodeId, "style");
        }
        loadFromRawStyle(rawStyle);

        return new Proxy(base, {
            get: function(target, prop, receiver) {
                if (typeof prop === 'string') {
                    if (prop.startsWith('_')) {
                        return target[prop];
                    }
                    if (target._ensureSynced) target._ensureSynced();
                    if (prop === 'cssFloat') {
                        return target.getPropertyValue('float');
                    }
                    if (prop in target && typeof target[prop] === 'function') return target[prop];
                    var kebab = prop.replace(/([A-Z])/g, '-$1').toLowerCase();
                    if (kebab === 'css-float') kebab = 'float';
                    var val = target.getPropertyValue(kebab);
                    if (val !== "") return val;
                    if (target._props && target._props[prop] !== undefined) return target._props[prop];
                    if (target._props && target._props[kebab] !== undefined) return target._props[kebab];
                    if (prop in target) return target[prop];
                    var idx = Number(prop);
                    if (Number.isInteger(idx) && idx >= 0 && String(idx) === prop) {
                        var keys = target._props ? Object.keys(target._props) : [];
                        return keys[idx] || "";
                    }
                    if (_isCssProperty(kebab) || _isCssProperty(prop)) {
                        return "";
                    }
                }
                if (prop === Symbol.iterator) {
                    if (target._ensureSynced) target._ensureSynced();
                    return function*() {
                        var keys = target._props ? Object.keys(target._props) : [];
                        for (var i = 0; i < keys.length; i++) {
                            yield keys[i];
                        }
                    };
                }
                return target[prop];
            },
            set: function(target, prop, value, receiver) {
                if (prop === 'cssText') {
                    target.cssText = value;
                    return true;
                }
                if (prop === 'cssFloat') {
                    target.setProperty('float', value);
                    return true;
                }
                if (typeof prop === 'string') {
                    if (prop.startsWith('_') || typeof target[prop] === 'function') {
                        target[prop] = value;
                        return true;
                    }
                    target.setProperty(prop, value);
                    return true;
                }
                target[prop] = value;
                return true;
            },
            has: function(target, prop) {
                if (typeof prop === 'string') {
                    if (prop.startsWith('_')) return prop in target;
                    if (prop in target) return true;
                    var kebab = prop.replace(/([A-Z])/g, '-$1').toLowerCase();
                    if (kebab === 'css-float') kebab = 'float';
                    return _isCssProperty(kebab) || _isCssProperty(prop);
                }
                return prop in target;
            }
        });
    }

    function _createClassList(nodeId, el) {
        var proto = (typeof globalThis.DOMTokenList !== 'undefined') ? globalThis.DOMTokenList.prototype : Object.prototype;
        var base = Object.create(proto);

        function getClassStr() {
            if (nodeId !== undefined && nodeId !== null && typeof _getAttribute === 'function') {
                var s = _getAttribute(nodeId, "class");
                return (s !== null && s !== undefined) ? s : "";
            }
            if (el && typeof el.getAttribute === 'function' && el._nodeId !== undefined) {
                var s = el.getAttribute("class");
                return (s !== null && s !== undefined) ? s : "";
            }
            return (el && el._className) || "";
        }
        function hasClassAttr() {
            if (nodeId !== undefined && nodeId !== null && typeof _getAttribute === 'function') {
                return _getAttribute(nodeId, "class") !== null;
            }
            if (el && typeof el.hasAttribute === 'function' && el._nodeId !== undefined) {
                return el.hasAttribute("class");
            }
            return !!(el && el._className !== undefined && el._className !== null);
        }
        function setClassStr(val) {
            if (nodeId !== undefined && nodeId !== null && typeof _setAttribute === 'function') {
                _setAttribute(nodeId, "class", val);
            }
            if (el && typeof el.setAttribute === 'function') {
                el.setAttribute("class", val);
            }
            if (el) el._className = val;
        }
        function getTokens() {
            var cur = getClassStr();
            if (!cur) return [];
            var raw = cur.replace(/^[ \t\r\n\f]+|[ \t\r\n\f]+$/g, '').split(/[ \t\r\n\f]+/).filter(Boolean);
            var res = [];
            for (var i = 0; i < raw.length; i++) {
                if (res.indexOf(raw[i]) === -1) res.push(raw[i]);
            }
            return res;
        }
        return _buildDOMTokenList(
            getTokens,
            getClassStr,
            hasClassAttr,
            setClassStr,
            function() { if (el) _checkClassChangeTransitions(el); }
        );
    }

    function _buildDOMTokenList(getTokens, getStr, hasAttr, setStr, onChange) {
        var proto = (typeof globalThis.DOMTokenList !== 'undefined') ? globalThis.DOMTokenList.prototype : Object.prototype;
        var base = Object.create(proto);
        function setTokens(tokens) {
            if (tokens.length === 0 && !hasAttr()) {
                return;
            }
            setStr(tokens.join(" "));
            if (onChange) onChange();
        }
        function validateTokensAll(args) {
            var list = [];
            for (var i = 0; i < args.length; i++) {
                var t = String(args[i]);
                if (t === "") throw new (globalThis.DOMException || Error)("The token provided must not be empty.", "SyntaxError");
                list.push(t);
            }
            for (var i = 0; i < list.length; i++) {
                if (/[\t\n\f\r ]/.test(list[i])) throw new (globalThis.DOMException || Error)("The token provided contains HTML space characters, which are not valid in tokens.", "InvalidCharacterError");
            }
            return list;
        }
        base.item = function(index) {
            var tokens = getTokens();
            var i = Number(index);
            if (isNaN(i) || i < 0 || i >= tokens.length) return null;
            return tokens[i];
        };
        base.contains = function(cls) {
            var t = String(cls);
            if (t === "" || /[\t\n\f\r ]/.test(t)) return false;
            var tokens = getTokens();
            return tokens.indexOf(t) !== -1;
        };
        base.add = function() {
            var toAdd = validateTokensAll(arguments);
            var tokens = getTokens();
            for (var i = 0; i < toAdd.length; i++) {
                var token = toAdd[i];
                if (tokens.indexOf(token) === -1) {
                    tokens.push(token);
                }
            }
            setTokens(tokens);
        };
        base.remove = function() {
            var toRemove = validateTokensAll(arguments);
            var tokens = getTokens();
            for (var i = 0; i < toRemove.length; i++) {
                var token = toRemove[i];
                var idx = tokens.indexOf(token);
                while (idx !== -1) {
                    tokens.splice(idx, 1);
                    idx = tokens.indexOf(token);
                }
            }
            setTokens(tokens);
        };
        base.toggle = function(cls, force) {
            var token = validateTokensAll([cls])[0];
            var tokens = getTokens();
            var idx = tokens.indexOf(token);
            if (force === undefined) {
                if (idx !== -1) {
                    tokens.splice(idx, 1);
                    setTokens(tokens);
                    return false;
                } else {
                    tokens.push(token);
                    setTokens(tokens);
                    return true;
                }
            } else if (force) {
                if (idx === -1) {
                    tokens.push(token);
                    setTokens(tokens);
                }
                return true;
            } else {
                if (idx !== -1) {
                    tokens.splice(idx, 1);
                    setTokens(tokens);
                }
                return false;
            }
        };
        base.replace = function(oldToken, newToken) {
            var tokensValidated = validateTokensAll([oldToken, newToken]);
            var oldT = tokensValidated[0];
            var newT = tokensValidated[1];
            var tokens = getTokens();
            var idx = tokens.indexOf(oldT);
            if (idx === -1) return false;
            var existingNew = tokens.indexOf(newT);
            if (existingNew !== -1 && existingNew !== idx) {
                if (existingNew < idx) {
                    tokens.splice(idx, 1);
                } else {
                    tokens[idx] = newT;
                    tokens.splice(existingNew, 1);
                }
            } else {
                tokens[idx] = newT;
            }
            setTokens(tokens);
            return true;
        };
        base.supports = function() {
            throw new TypeError("DOMTokenList has no supported tokens");
        };
        base.toString = function() { return getStr(); };
        return new Proxy(base, {
            get: function(target, prop, receiver) {
                if (prop === 'length') {
                    return getTokens().length;
                }
                if (prop === 'value') {
                    return getStr();
                }
                if (typeof prop === 'string') {
                    var idx = Number(prop);
                    if (Number.isInteger(idx) && idx >= 0 && String(idx) === prop) {
                        var tokens = getTokens();
                        return tokens[idx];
                    }
                }
                if (prop in target) {
                    return target[prop];
                }
                return undefined;
            },
            set: function(target, prop, value) {
                if (prop === 'value') {
                    setStr(String(value));
                    if (onChange) onChange();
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
                var keys = Reflect.ownKeys(target);
                var tokens = getTokens();
                for (var i = 0; i < tokens.length; i++) {
                    var s = String(i);
                    if (keys.indexOf(s) === -1) keys.push(s);
                }
                if (keys.indexOf('length') === -1) keys.push('length');
                if (keys.indexOf('value') === -1) keys.push('value');
                return keys;
            },
            getOwnPropertyDescriptor: function(target, prop) {
                if (prop === 'length') {
                    return { value: getTokens().length, writable: false, enumerable: false, configurable: true };
                }
                if (prop === 'value') {
                    return { value: getStr(), writable: true, enumerable: true, configurable: true };
                }
                if (typeof prop === 'string') {
                    var idx = Number(prop);
                    if (Number.isInteger(idx) && idx >= 0 && String(idx) === prop) {
                        var tokens = getTokens();
                        if (idx < tokens.length) {
                            return { value: tokens[idx], writable: false, enumerable: true, configurable: true };
                        }
                    }
                }
                return Object.getOwnPropertyDescriptor(target, prop);
            }
        });
    }

    globalThis._createAttrDOMTokenList = function(el, attrName) {
        function getStr() {
            return (el && el.getAttribute) ? (el.getAttribute(attrName) || '') : '';
        }
        function hasAttr() {
            return !!(el && el.hasAttribute && el.hasAttribute(attrName));
        }
        function setStr(val) {
            if (el && el.setAttribute) el.setAttribute(attrName, String(val));
        }
        function getTokens() {
            var s = getStr();
            if (!s) return [];
            var raw = s.replace(/^[ \t\r\n\f]+|[ \t\r\n\f]+$/g, '').split(/[ \t\r\n\f]+/).filter(Boolean);
            var res = [];
            for (var i = 0; i < raw.length; i++) {
                if (res.indexOf(raw[i]) === -1) res.push(raw[i]);
            }
            return res;
        }
        return _buildDOMTokenList(getTokens, getStr, hasAttr, setStr, null);
    };

    function _getTransitionSpec(el, propName) {
        if (!el) return null;
        var t = (el.style && el.style.transition) || '';
        if (t === 'none') t = '';
        if (!t && typeof window !== 'undefined' && window.getComputedStyle) {
            try {
                var cs = window.getComputedStyle(el);
                var cand = (cs && (cs.transition || cs.transitionProperty)) || '';
                if (cand && cand !== 'none') t = cand;
            } catch(e) {}
        }
        if (!t || t === 'none') {
            return null;
        }
        if (t.indexOf(propName) !== -1) {
            var isAllowDiscrete = t.indexOf('allow-discrete') !== -1;
            var isStepEnd = t.indexOf('step-end') !== -1;
            var matchDur = /(\d+(?:\.\d+)?)\s*(s|ms)/.exec(t);
            var durationMs = 0;
            if (matchDur) {
                durationMs = parseFloat(matchDur[1]) * (matchDur[2] === 's' ? 1000 : 1);
            }
            return {
                hasTransition: true,
                allowDiscrete: isAllowDiscrete || isStepEnd,
                stepEnd: isStepEnd,
                durationMs: durationMs
            };
        }
        return null;
    }
    try { globalThis._getTransitionSpec = _getTransitionSpec; } catch(e) {}
