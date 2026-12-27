    // ── CSSOM § 4 CSSRule & Subclasses ───────────────────────────────────────
    function CSSRule() {
        this.parentRule = null;
        this.parentStyleSheet = null;
    }

    CSSRule.STYLE_RULE = 1;
    CSSRule.CHARSET_RULE = 2;
    CSSRule.IMPORT_RULE = 3;
    CSSRule.MEDIA_RULE = 4;
    CSSRule.FONT_FACE_RULE = 5;
    CSSRule.PAGE_RULE = 6;
    CSSRule.KEYFRAMES_RULE = 7;
    CSSRule.KEYFRAME_RULE = 8;
    CSSRule.MARGIN_RULE = 9;
    CSSRule.NAMESPACE_RULE = 10;
    CSSRule.COUNTER_STYLE_RULE = 11;
    CSSRule.SUPPORTS_RULE = 12;
    CSSRule.DOCUMENT_RULE = 13;
    CSSRule.FONT_FEATURE_VALUES_RULE = 14;
    CSSRule.VIEWPORT_RULE = 15;
    CSSRule.REGION_STYLE_RULE = 16;

    for (var k in CSSRule) {
        if (typeof CSSRule[k] === 'number') {
            CSSRule.prototype[k] = CSSRule[k];
        }
    }
    CSSRule.prototype.type = 0;

    CSSRule.prototype._notifyMutate = function() {
        var cur = this;
        while (cur.parentRule) {
            cur = cur.parentRule;
        }
        var sheet = cur.parentStyleSheet || this.parentStyleSheet;
        if (sheet && typeof sheet._onMutate === 'function') {
            sheet._hasManualRules = true;
            sheet._onMutate();
        } else {
            globalThis._domMutationVersion = (globalThis._domMutationVersion || 0) + 1;
        }
    };

    // ── CSSRuleList ──────────────────────────────────────────────────────────
    function CSSRuleList() {
        var arr = [];
        Object.setPrototypeOf(arr, CSSRuleList.prototype);
        return arr;
    }
    CSSRuleList.prototype = Object.create(Array.prototype);
    CSSRuleList.prototype.constructor = CSSRuleList;
    CSSRuleList.prototype.item = function(index) {
        index = Number(index);
        return (index >= 0 && index < this.length) ? this[index] : null;
    };
    Object.defineProperty(CSSRuleList.prototype, Symbol.toStringTag, {
        value: 'CSSRuleList',
        configurable: true
    });

    // ── MediaList ────────────────────────────────────────────────────────────
    function _createMediaList(mediaText) {
        var raw = String(mediaText || '').trim();
        var list = raw ? raw.split(',').map(function(s) { return s.trim(); }).filter(Boolean) : [];
        return {
            length: list.length,
            mediaText: list.join(', '),
            item: function(i) { return list[i] || null; },
            appendMedium: function(m) {
                list.push(String(m).trim());
                this.length = list.length;
                this.mediaText = list.join(', ');
            },
            deleteMedium: function(m) {
                var idx = list.indexOf(String(m).trim());
                if (idx !== -1) {
                    list.splice(idx, 1);
                    this.length = list.length;
                    this.mediaText = list.join(', ');
                }
            },
            toString: function() { return this.mediaText; }
        };
    }

    // ── CSSGroupingRule ──────────────────────────────────────────────────────
    function CSSGroupingRule() {
        CSSRule.call(this);
        this._rules = new CSSRuleList();
    }
    CSSGroupingRule.prototype = Object.create(CSSRule.prototype);
    CSSGroupingRule.prototype.constructor = CSSGroupingRule;

    Object.defineProperty(CSSGroupingRule.prototype, 'cssRules', {
        get: function() { return this._rules; },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(CSSGroupingRule.prototype, 'rules', {
        get: function() { return this._rules; },
        configurable: true,
        enumerable: true
    });

    // ── CSSConditionRule ─────────────────────────────────────────────────────
    function CSSConditionRule(condition) {
        CSSGroupingRule.call(this);
        this._conditionText = String(condition || '').trim();
    }
    CSSConditionRule.prototype = Object.create(CSSGroupingRule.prototype);
    CSSConditionRule.prototype.constructor = CSSConditionRule;

    Object.defineProperty(CSSConditionRule.prototype, 'conditionText', {
        get: function() { return this._conditionText; },
        configurable: true,
        enumerable: true
    });

    // ── CSSMediaRule ─────────────────────────────────────────────────────────
    function CSSMediaRule(query) {
        CSSConditionRule.call(this, query);
        this.type = CSSRule.MEDIA_RULE;
        this.media = _createMediaList(query);
    }
    CSSMediaRule.prototype = Object.create(CSSConditionRule.prototype);
    CSSMediaRule.prototype.constructor = CSSMediaRule;

    CSSMediaRule.prototype._serialize = function() {
        var header = '@media ' + this.media.mediaText;
        if (!this._rules || this._rules.length === 0) return header + ' {\n}';
        var inner = this._rules.map(function(r) {
            var txt = (typeof r._serialize === 'function') ? r._serialize() : (r.cssText || '');
            return '  ' + txt.replace(/\n/g, '\n  ');
        }).join('\n');
        return header + ' {\n' + inner + '\n}';
    };

    Object.defineProperty(CSSMediaRule.prototype, 'cssText', {
        get: function() { return this._serialize(); },
        configurable: true,
        enumerable: true
    });

    // ── CSSSupportsRule ──────────────────────────────────────────────────────
    function CSSSupportsRule(condition) {
        CSSConditionRule.call(this, condition);
        this.type = CSSRule.SUPPORTS_RULE;
    }
    CSSSupportsRule.prototype = Object.create(CSSConditionRule.prototype);
    CSSSupportsRule.prototype.constructor = CSSSupportsRule;

    CSSSupportsRule.prototype._serialize = function() {
        var header = '@supports ' + this._conditionText;
        if (!this._rules || this._rules.length === 0) return header + ' {\n}';
        var inner = this._rules.map(function(r) {
            var txt = (typeof r._serialize === 'function') ? r._serialize() : (r.cssText || '');
            return '  ' + txt.replace(/\n/g, '\n  ');
        }).join('\n');
        return header + ' {\n' + inner + '\n}';
    };

    Object.defineProperty(CSSSupportsRule.prototype, 'cssText', {
        get: function() { return this._serialize(); },
        configurable: true,
        enumerable: true
    });

    Object.defineProperty(CSSSupportsRule.prototype, 'matches', {
        get: function() {
            if (typeof CSS !== 'undefined' && typeof CSS.supports === 'function') {
                return CSS.supports(this._conditionText);
            }
            return false;
        },
        configurable: true,
        enumerable: true
    });

    // ── CSSLayerBlockRule ────────────────────────────────────────────────────
    function CSSLayerBlockRule(name) {
        CSSGroupingRule.call(this);
        this.name = String(name || '').trim();
    }
    CSSLayerBlockRule.prototype = Object.create(CSSGroupingRule.prototype);
    CSSLayerBlockRule.prototype.constructor = CSSLayerBlockRule;

    CSSLayerBlockRule.prototype._serialize = function() {
        var header = this.name ? '@layer ' + this.name : '@layer';
        if (!this._rules || this._rules.length === 0) return header + ' {\n}';
        var inner = this._rules.map(function(r) {
            var txt = (typeof r._serialize === 'function') ? r._serialize() : (r.cssText || '');
            return '  ' + txt.replace(/\n/g, '\n  ');
        }).join('\n');
        return header + ' {\n' + inner + '\n}';
    };

    Object.defineProperty(CSSLayerBlockRule.prototype, 'cssText', {
        get: function() { return this._serialize(); },
        configurable: true,
        enumerable: true
    });

    // ── CSSLayerStatementRule ────────────────────────────────────────────────
    function CSSLayerStatementRule(names) {
        CSSRule.call(this);
        this.nameList = Array.isArray(names) ? names.slice() : [];
    }
    CSSLayerStatementRule.prototype = Object.create(CSSRule.prototype);
    CSSLayerStatementRule.prototype.constructor = CSSLayerStatementRule;

    CSSLayerStatementRule.prototype._serialize = function() {
        return '@layer ' + this.nameList.join(', ') + ';';
    };

    Object.defineProperty(CSSLayerStatementRule.prototype, 'cssText', {
        get: function() { return this._serialize(); },
        configurable: true,
        enumerable: true
    });

    // ── CSSScopeRule ─────────────────────────────────────────────────────────
    function CSSScopeRule(start, end) {
        CSSGroupingRule.call(this);
        this._start = start !== undefined ? start : null;
        this._end = end !== undefined ? end : null;
    }
    CSSScopeRule.prototype = Object.create(CSSGroupingRule.prototype);
    CSSScopeRule.prototype.constructor = CSSScopeRule;

    Object.defineProperty(CSSScopeRule.prototype, 'start', {
        get: function() { return this._start; },
        configurable: true,
        enumerable: true
    });

    Object.defineProperty(CSSScopeRule.prototype, 'end', {
        get: function() { return this._end; },
        configurable: true,
        enumerable: true
    });

    CSSScopeRule.prototype._serialize = function() {
        var p = "";
        if (this._start !== null) p += '(' + this._start + ')';
        if (this._end !== null) {
            if (p) p += ' ';
            p += 'to (' + this._end + ')';
        }
        var header = p ? '@scope ' + p : '@scope';
        if (!this._rules || this._rules.length === 0) {
            return header + ' {\n}';
        }
        var inner = [];
        for (var i = 0; i < this._rules.length; i++) {
            var r = this._rules[i];
            var txt = (typeof r._serialize === 'function') ? r._serialize() : (r.cssText || '');
            inner.push('  ' + txt.replace(/\n/g, '\n  '));
        }
        return header + ' {\n' + inner.join('\n') + '\n}';
    };

    Object.defineProperty(CSSScopeRule.prototype, 'cssText', {
        get: function() { return this._serialize(); },
        configurable: true,
        enumerable: true
    });

    // ── CSSNestedDeclarations ────────────────────────────────────────────────
    function CSSNestedDeclarations(rawText) {
        CSSRule.call(this);
        this._style = (typeof globalThis.CSSStyleDeclaration === 'function')
            ? new globalThis.CSSStyleDeclaration()
            : { _props: {}, setProperty: function(p, v) { this._props[p] = v; } };
        this._style._rule = this;
        if (rawText) {
            this._setRaw(rawText);
        }
    }
    CSSNestedDeclarations.prototype = Object.create(CSSRule.prototype);
    CSSNestedDeclarations.prototype.constructor = CSSNestedDeclarations;

    CSSNestedDeclarations.prototype._setRaw = function(raw) {
        this._style._props = {};
        var decls = String(raw).split(';');
        for (var i = 0; i < decls.length; i++) {
            var d = decls[i].trim();
            if (!d) continue;
            var colon = d.indexOf(':');
            if (colon !== -1) {
                var prop = d.slice(0, colon).trim();
                var val = d.slice(colon + 1).trim();
                if (typeof this._style.setProperty === 'function') {
                    this._style.setProperty(prop, val);
                } else {
                    this._style._props[prop] = val;
                }
            }
        }
    };

    CSSNestedDeclarations.prototype._serialize = function() {
        if (this._style && this._style.cssText !== undefined) {
            return this._style.cssText;
        }
        var parts = [];
        var props = this._style._props || {};
        for (var k in props) {
            if (Object.prototype.hasOwnProperty.call(props, k) && props[k] !== undefined && props[k] !== "") {
                parts.push(k + ': ' + props[k] + ';');
            }
        }
        return parts.join(' ');
    };

    Object.defineProperty(CSSNestedDeclarations.prototype, 'style', {
        get: function() { return this._style; },
        configurable: true,
        enumerable: true
    });

    Object.defineProperty(CSSNestedDeclarations.prototype, 'cssText', {
        get: function() { return this._serialize(); },
        set: function(val) {
            this._setRaw(val);
            this._notifyMutate();
        },
        configurable: true,
        enumerable: true
    });

    // ── CSSStyleRule ─────────────────────────────────────────────────────────
    function _normalizeNestedSelector(sel, parentRule) {
        sel = String(sel || '').trim();
        if (/^[>+~]/.test(sel)) {
            var cur = parentRule;
            while (cur) {
                if (cur instanceof CSSStyleRule) {
                    return '& ' + sel;
                }
                if (cur instanceof CSSScopeRule) {
                    return sel;
                }
                cur = cur.parentRule;
            }
        }
        return sel;
    }

    function CSSStyleRule(sel, bodyText) {
        CSSGroupingRule.call(this);
        this.type = CSSRule.STYLE_RULE;
        this._selectorText = String(sel || '').trim();
        this._style = (typeof globalThis.CSSStyleDeclaration === 'function')
            ? new globalThis.CSSStyleDeclaration()
            : { _props: {}, setProperty: function(p, v) { this._props[p] = v; } };
        this._style._rule = this;
        if (bodyText) {
            this._parseBody(bodyText);
        }
    }
    CSSStyleRule.prototype = Object.create(CSSGroupingRule.prototype);
    CSSStyleRule.prototype.constructor = CSSStyleRule;

    CSSStyleRule.prototype._serialize = function() {
        var sel = _normalizeNestedSelector(this._selectorText, this.parentRule);
        var declsText = "";
        if (this._style && typeof this._style === 'object' && this._style.cssText !== undefined) {
            declsText = this._style.cssText;
        } else {
            var parts = [];
            var props = this._style._props || {};
            for (var k in props) {
                if (Object.prototype.hasOwnProperty.call(props, k) && props[k] !== undefined && props[k] !== "") {
                    parts.push(k + ': ' + props[k] + ';');
                }
            }
            declsText = parts.join(' ');
        }
        var inner = [];
        if (declsText) inner.push(declsText);
        if (this._rules && this._rules.length > 0) {
            for (var i = 0; i < this._rules.length; i++) {
                var r = this._rules[i];
                var txt = (typeof r._serialize === 'function') ? r._serialize() : (r.cssText || '');
                inner.push(txt);
            }
        }
        if (inner.length === 0) {
            return sel + ' { }';
        }
        if (this._rules && this._rules.length > 0) {
            return sel + ' {\n  ' + inner.join('\n  ') + '\n}';
        }
        return sel + ' { ' + inner.join(' ') + ' }';
    };

    Object.defineProperty(CSSStyleRule.prototype, 'selectorText', {
        get: function() { return _normalizeNestedSelector(this._selectorText, this.parentRule); },
        set: function(val) {
            this._selectorText = _normalizeNestedSelector(val, this.parentRule);
            this._notifyMutate();
        },
        configurable: true,
        enumerable: true
    });

    Object.defineProperty(CSSStyleRule.prototype, 'style', {
        get: function() { return this._style; },
        configurable: true,
        enumerable: true
    });

    Object.defineProperty(CSSStyleRule.prototype, 'cssText', {
        get: function() { return this._serialize(); },
        set: function(val) {
            this._notifyMutate();
        },
        configurable: true,
        enumerable: true
    });

    // ── CSSCounterStyleRule (CSS Counter Styles § 5) ────────────────────────
    function _isValidCounterStyleName(name) {
        if (!name || typeof name !== 'string') return false;
        name = name.trim();
        if (!name) return false;
        var lower = name.toLowerCase();
        if (lower === 'none' || lower === 'decimal' || lower === 'disc' || lower === 'circle' || lower === 'square') {
            return false;
        }
        return /^([a-zA-Z_]|-[a-zA-Z_]|--)[a-zA-Z0-9_-]*$/.test(name);
    }

    function CSSCounterStyleRule(name, bodyText) {
        CSSRule.call(this);
        this.type = CSSRule.COUNTER_STYLE_RULE; // 11
        this._name = String(name || '').trim();
        this._descriptors = {};
        if (bodyText) {
            this._setDescriptors(bodyText);
        }
    }
    CSSCounterStyleRule.prototype = Object.create(CSSRule.prototype);
    CSSCounterStyleRule.prototype.constructor = CSSCounterStyleRule;

    Object.defineProperty(CSSCounterStyleRule.prototype, 'name', {
        get: function() { return this._name || ''; },
        set: function(val) {
            var n = String(val || '').trim();
            if (_isValidCounterStyleName(n)) {
                this._name = n;
                this._notifyMutate();
            }
        },
        configurable: true,
        enumerable: true
    });

    var COUNTER_STYLE_DESCS = [
        'system', 'symbols', 'additiveSymbols', 'negative',
        'prefix', 'suffix', 'range', 'pad', 'speakAs', 'fallback'
    ];
    COUNTER_STYLE_DESCS.forEach(function(desc) {
        var cssName = desc.replace(/[A-Z]/g, function(m) { return '-' + m.toLowerCase(); });
        Object.defineProperty(CSSCounterStyleRule.prototype, desc, {
            get: function() { return this._descriptors[cssName] || ''; },
            set: function(val) {
                var s = String(val || '').trim();
                // Basic validation for pad
                if (desc === 'pad') {
                    if (s.startsWith('-') || /^\d+$/.test(s) || /^\d+\s+"[^"]+"\s+"[^"]+"/.test(s)) {
                        return; // invalid pad, leave unchanged
                    }
                }
                this._descriptors[cssName] = s;
                this._notifyMutate();
            },
            configurable: true,
            enumerable: true
        });
    });

    CSSCounterStyleRule.prototype._setDescriptors = function(raw) {
        this._descriptors = {};
        var decls = String(raw).split(';');
        for (var i = 0; i < decls.length; i++) {
            var d = decls[i].trim();
            if (!d) continue;
            var colon = d.indexOf(':');
            if (colon !== -1) {
                var prop = d.slice(0, colon).trim().toLowerCase();
                var val = d.slice(colon + 1).trim();
                this._descriptors[prop] = val;
            }
        }
    };

    CSSCounterStyleRule.prototype._serialize = function() {
        var parts = [];
        for (var k in this._descriptors) {
            if (this._descriptors[k]) {
                parts.push(k + ': ' + this._descriptors[k] + ';');
            }
        }
        return '@counter-style ' + this._name + ' { ' + parts.join(' ') + ' }';
    };

    Object.defineProperty(CSSCounterStyleRule.prototype, 'cssText', {
        get: function() { return this._serialize(); },
        set: function(val) {
            var m = String(val || '').match(/@counter-style\s+([^{\s]+)\s*\{([^}]*)\}/i);
            if (m) {
                var newName = m[1].trim();
                if (_isValidCounterStyleName(newName)) {
                    this._name = newName;
                }
                this._setDescriptors(m[2]);
            }
            this._notifyMutate();
        },
        configurable: true,
        enumerable: true
    });

    Object.defineProperty(CSSCounterStyleRule.prototype, Symbol.toStringTag, {
        value: 'CSSCounterStyleRule',
        configurable: true
    });

    // ── CSSFontFaceRule (CSS Fonts § 6) ──────────────────────────────────────
    function CSSFontFaceRule(bodyText) {
        CSSRule.call(this);
        this.type = CSSRule.FONT_FACE_RULE; // 5
        this._style = (typeof globalThis.CSSStyleDeclaration === 'function')
            ? new globalThis.CSSStyleDeclaration()
            : { _props: {}, setProperty: function(p, v) { this._props[p] = v; }, getPropertyValue: function(p) { return this._props[p] || ''; } };
        this._style._rule = this;
        if (bodyText) {
            var decls = String(bodyText).split(';');
            for (var i = 0; i < decls.length; i++) {
                var d = decls[i].trim();
                if (!d) continue;
                var colon = d.indexOf(':');
                if (colon !== -1) {
                    this._style.setProperty(d.slice(0, colon).trim(), d.slice(colon + 1).trim());
                }
            }
        }
    }
    CSSFontFaceRule.prototype = Object.create(CSSRule.prototype);
    CSSFontFaceRule.prototype.constructor = CSSFontFaceRule;

    Object.defineProperty(CSSFontFaceRule.prototype, 'style', {
        get: function() { return this._style; },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(CSSFontFaceRule.prototype, 'cssText', {
        get: function() {
            var parts = [];
            var props = this._style._props || {};
            for (var k in props) {
                if (props[k]) parts.push(k + ': ' + props[k] + ';');
            }
            return '@font-face { ' + parts.join(' ') + ' }';
        },
        set: function(val) { this._notifyMutate(); },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(CSSFontFaceRule.prototype, Symbol.toStringTag, {
        value: 'CSSFontFaceRule',
        configurable: true
    });

    // ── CSSFontFeatureValuesRule (CSS Fonts § 7) ─────────────────────────────
    function CSSFontFeatureValuesRule(fontFamily, bodyText) {
        CSSRule.call(this);
        this.type = CSSRule.FONT_FEATURE_VALUES_RULE; // 14
        this.fontFamily = String(fontFamily || '').trim();
        this._bodyText = bodyText || '';
    }
    CSSFontFeatureValuesRule.prototype = Object.create(CSSRule.prototype);
    CSSFontFeatureValuesRule.prototype.constructor = CSSFontFeatureValuesRule;
    Object.defineProperty(CSSFontFeatureValuesRule.prototype, 'cssText', {
        get: function() { return '@font-feature-values ' + this.fontFamily + ' { ' + this._bodyText + ' }'; },
        set: function(v) { this._notifyMutate(); },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(CSSFontFeatureValuesRule.prototype, Symbol.toStringTag, {
        value: 'CSSFontFeatureValuesRule',
        configurable: true
    });

    // ── CSSPositionTryDescriptors (CSS Anchor Positioning § 5) ──────────────
    var POSITION_TRY_ALLOWED = {
        'top': 1, 'left': 1, 'right': 1, 'bottom': 1, 'inset': 1,
        'inset-block': 1, 'inset-inline': 1, 'inset-block-start': 1, 'inset-block-end': 1,
        'inset-inline-start': 1, 'inset-inline-end': 1,
        'width': 1, 'height': 1, 'min-width': 1, 'min-height': 1, 'max-width': 1, 'max-height': 1,
        'block-size': 1, 'inline-size': 1, 'min-block-size': 1, 'min-inline-size': 1, 'max-block-size': 1, 'max-inline-size': 1,
        'margin': 1, 'margin-top': 1, 'margin-left': 1, 'margin-right': 1, 'margin-bottom': 1,
        'margin-block': 1, 'margin-inline': 1, 'margin-block-start': 1, 'margin-block-end': 1,
        'margin-inline-start': 1, 'margin-inline-end': 1,
        'align-self': 1, 'justify-self': 1, 'place-self': 1,
        'position-anchor': 1, 'position-area': 1, 'position-try-order': 1
    };

    function CSSPositionTryDescriptors() {
        if (typeof globalThis.CSSStyleDeclaration === 'function') {
            globalThis.CSSStyleDeclaration.call(this);
        } else {
            this._props = {};
        }
    }
    if (typeof globalThis.CSSStyleDeclaration === 'function') {
        CSSPositionTryDescriptors.prototype = Object.create(globalThis.CSSStyleDeclaration.prototype);
    } else {
        CSSPositionTryDescriptors.prototype = Object.create(Object.prototype);
    }
    Object.defineProperty(CSSPositionTryDescriptors.prototype, 'constructor', {
        value: CSSPositionTryDescriptors,
        writable: true,
        enumerable: false,
        configurable: true
    });
    Object.defineProperty(CSSPositionTryDescriptors, 'length', {
        value: 0,
        writable: false,
        enumerable: false,
        configurable: true
    });
    try {
        Object.defineProperty(CSSPositionTryDescriptors, 'prototype', {
            writable: false,
            enumerable: false,
            configurable: false
        });
    } catch(e) {}
    Object.defineProperty(CSSPositionTryDescriptors.prototype, Symbol.toStringTag, {
        value: 'CSSPositionTryDescriptors',
        configurable: true
    });

    for (var ptry in POSITION_TRY_ALLOWED) {
        (function(kebab) {
            var camel = kebab.replace(/-([a-z])/g, function(g) { return g[1].toUpperCase(); });
            var getCamel = function() {
                if (!(this instanceof CSSPositionTryDescriptors)) throw new TypeError("Illegal invocation");
                return this.getPropertyValue ? this.getPropertyValue(kebab) : (this._props ? this._props[kebab] || '' : '');
            };
            Object.defineProperty(getCamel, 'name', { value: 'get ' + camel });
            var setCamel = function(val) {
                if (!(this instanceof CSSPositionTryDescriptors)) throw new TypeError("Illegal invocation");
                if (this.setProperty) this.setProperty(kebab, val);
                else if (this._props) this._props[kebab] = val;
            };
            Object.defineProperty(setCamel, 'name', { value: 'set ' + camel });
            Object.defineProperty(CSSPositionTryDescriptors.prototype, camel, {
                get: getCamel,
                set: setCamel,
                enumerable: true,
                configurable: true
            });
            if (camel !== kebab) {
                var getKebab = function() {
                    if (!(this instanceof CSSPositionTryDescriptors)) throw new TypeError("Illegal invocation");
                    return this.getPropertyValue ? this.getPropertyValue(kebab) : (this._props ? this._props[kebab] || '' : '');
                };
                Object.defineProperty(getKebab, 'name', { value: 'get ' + kebab });
                var setKebab = function(val) {
                    if (!(this instanceof CSSPositionTryDescriptors)) throw new TypeError("Illegal invocation");
                    if (this.setProperty) this.setProperty(kebab, val);
                    else if (this._props) this._props[kebab] = val;
                };
                Object.defineProperty(setKebab, 'name', { value: 'set ' + kebab });
                Object.defineProperty(CSSPositionTryDescriptors.prototype, kebab, {
                    get: getKebab,
                    set: setKebab,
                    enumerable: false,
                    configurable: true
                });
            }
        })(ptry);
    }

    // ── CSSPositionTryRule (CSS Anchor Positioning § 5) ─────────────────────
    function CSSPositionTryRule() {
        CSSRule.call(this);
        var name = arguments[0];
        this._name = String(name || '').trim();
        this._style = new CSSPositionTryDescriptors();
        this._style._rule = this;
        var origSet = this._style.setProperty ? this._style.setProperty.bind(this._style) : null;
        if (origSet) {
            this._style.setProperty = function(prop, val, prio) {
                var p = String(prop || '').trim().toLowerCase();
                if (!POSITION_TRY_ALLOWED[p]) return;
                origSet(prop, val, prio);
            };
        }
    }
    CSSPositionTryRule.prototype = Object.create(CSSRule.prototype);
    Object.defineProperty(CSSPositionTryRule.prototype, 'constructor', {
        value: CSSPositionTryRule,
        writable: true,
        enumerable: false,
        configurable: true
    });
    Object.defineProperty(CSSPositionTryRule, 'length', {
        value: 0,
        writable: false,
        enumerable: false,
        configurable: true
    });
    try {
        Object.defineProperty(CSSPositionTryRule, 'prototype', {
            writable: false,
            enumerable: false,
            configurable: false
        });
    } catch(e) {}

    var getTryName = function() {
        if (!(this instanceof CSSPositionTryRule)) throw new TypeError("Illegal invocation");
        return this._name || '';
    };
    Object.defineProperty(getTryName, 'name', { value: 'get name' });
    var setTryName = function(val) {
        if (!(this instanceof CSSPositionTryRule)) throw new TypeError("Illegal invocation");
        this._name = String(val || '').trim();
    };
    Object.defineProperty(setTryName, 'name', { value: 'set name' });
    Object.defineProperty(CSSPositionTryRule.prototype, 'name', {
        get: getTryName,
        set: setTryName,
        configurable: true,
        enumerable: true
    });

    var getTryStyle = function() {
        if (!(this instanceof CSSPositionTryRule)) throw new TypeError("Illegal invocation");
        return this._style;
    };
    Object.defineProperty(getTryStyle, 'name', { value: 'get style' });
    Object.defineProperty(CSSPositionTryRule.prototype, 'style', {
        get: getTryStyle,
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(CSSPositionTryRule.prototype, 'cssText', {
        get: function() {
            var parts = [];
            var props = this._style._props || {};
            for (var k in props) {
                if (Object.prototype.hasOwnProperty.call(props, k) && props[k] !== undefined && props[k] !== "") {
                    parts.push(k + ': ' + props[k] + ';');
                }
            }
            return '@position-try ' + this._name + ' { ' + parts.join(' ') + ' }';
        },
        set: function(val) {
            this._style._props = {};
            var str = String(val);
            var body = str.indexOf('{') !== -1 ? str.slice(str.indexOf('{') + 1, str.lastIndexOf('}')).trim() : str.trim();
            var decls = body.split(';');
            for (var d = 0; d < decls.length; d++) {
                var item = decls[d].trim();
                if (!item) continue;
                var colon = item.indexOf(':');
                if (colon !== -1) {
                    this._style.setProperty(item.slice(0, colon).trim(), item.slice(colon + 1).trim());
                }
            }
            this._notifyMutate();
        },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(CSSPositionTryRule.prototype, Symbol.toStringTag, {
        value: 'CSSPositionTryRule',
        configurable: true
    });

    // ── CSSPageRule (CSS Paged Media § 3) ────────────────────────────────────
    var PAGE_RULE_ALLOWED = {
        'size': 1, 'page': 1, 'margin': 1, 'margin-top': 1, 'margin-right': 1,
        'margin-bottom': 1, 'margin-left': 1, 'page-orientation': 1, 'marks': 1
    };

    function CSSPageRule(sel) {
        CSSGroupingRule.call(this);
        this.type = CSSRule.PAGE_RULE;
        this.selectorText = String(sel || '').trim();
        this._style = (typeof globalThis.CSSStyleDeclaration === 'function')
            ? new globalThis.CSSStyleDeclaration()
            : { _props: {}, setProperty: function(p, v) { this._props[p] = v; } };
        this._style._rule = this;
        var origSet = this._style.setProperty.bind(this._style);
        this._style.setProperty = function(prop, val, prio) {
            var p = String(prop || '').trim().toLowerCase();
            if (!PAGE_RULE_ALLOWED[p]) return;
            origSet(prop, val, prio);
        };
    }
    CSSPageRule.prototype = Object.create(CSSGroupingRule.prototype);
    CSSPageRule.prototype.constructor = CSSPageRule;

    Object.defineProperty(CSSPageRule.prototype, 'style', {
        get: function() { return this._style; },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(CSSPageRule.prototype, 'cssText', {
        get: function() {
            var parts = [];
            var props = this._style._props || {};
            for (var k in props) {
                if (Object.prototype.hasOwnProperty.call(props, k) && props[k] !== undefined && props[k] !== "") {
                    parts.push(k + ': ' + props[k] + ';');
                }
            }
            var header = this.selectorText ? '@page ' + this.selectorText : '@page';
            return header + ' { ' + parts.join(' ') + ' }';
        },
        set: function(val) {
            this._notifyMutate();
        },
        configurable: true,
        enumerable: true
    });

    // ── CSSKeyframesRule & CSSKeyframeRule ───────────────────────────────────
    function CSSKeyframeRule(keyText) {
        CSSRule.call(this);
        this.type = CSSRule.KEYFRAME_RULE;
        this.keyText = String(keyText || '').trim();
        this._style = (typeof globalThis.CSSStyleDeclaration === 'function')
            ? new globalThis.CSSStyleDeclaration()
            : { _props: {}, setProperty: function(p, v) { this._props[p] = v; } };
        this._style._rule = this;
        var origSet = this._style.setProperty.bind(this._style);
        this._style.setProperty = function(prop, val, prio) {
            var p = String(prop || '').trim().toLowerCase();
            if (p.startsWith('animation')) return;
            origSet(prop, val, prio);
        };
    }
    CSSKeyframeRule.prototype = Object.create(CSSRule.prototype);
    CSSKeyframeRule.prototype.constructor = CSSKeyframeRule;

    Object.defineProperty(CSSKeyframeRule.prototype, 'style', {
        get: function() { return this._style; },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(CSSKeyframeRule.prototype, 'cssText', {
        get: function() {
            var parts = [];
            var props = this._style._props || {};
            for (var k in props) {
                if (Object.prototype.hasOwnProperty.call(props, k) && props[k] !== undefined && props[k] !== "") {
                    parts.push(k + ': ' + props[k] + ';');
                }
            }
            return this.keyText + ' { ' + parts.join(' ') + ' }';
        },
        configurable: true,
        enumerable: true
    });

    function CSSKeyframesRule(name) {
        CSSGroupingRule.call(this);
        this.type = CSSRule.KEYFRAMES_RULE;
        this.name = String(name || '').trim();
    }
    CSSKeyframesRule.prototype = Object.create(CSSGroupingRule.prototype);
    CSSKeyframesRule.prototype.constructor = CSSKeyframesRule;

    CSSKeyframesRule.prototype._serialize = function() {
        var header = '@keyframes ' + this.name;
        if (!this._rules || this._rules.length === 0) return header + ' {\n}';
        var inner = this._rules.map(function(r) {
            var txt = (typeof r._serialize === 'function') ? r._serialize() : (r.cssText || '');
            return '  ' + txt.replace(/\n/g, '\n  ');
        }).join('\n');
        return header + ' {\n' + inner + '\n}';
    };

    Object.defineProperty(CSSKeyframesRule.prototype, 'cssText', {
        get: function() { return this._serialize(); },
        configurable: true,
        enumerable: true
    });

    // ── CSSImportRule ────────────────────────────────────────────────────────
    function CSSImportRule(href, media, layerName, supportsText, canonicalCss) {
        CSSRule.call(this);
        this.type = CSSRule.IMPORT_RULE;
        this.href = href || "";
        this.media = media || _createMediaList("");
        this.layerName = layerName !== undefined ? layerName : null;
        this.supportsText = supportsText || null;
        this.styleSheet = null;
        this.cssText = canonicalCss || "";
    }
    CSSImportRule.prototype = Object.create(CSSRule.prototype);
    CSSImportRule.prototype.constructor = CSSImportRule;

    // ── CSSStyleSheet (CSSOM § 2) ────────────────────────────────────────────
    function CSSStyleSheet(options) {
        this._rules = new CSSRuleList();
        this._disabled = !!(options && options.disabled);
        this._media = _createMediaList((options && options.media) || 'all');
        this._ownerNode = null;
    }

    CSSStyleSheet.prototype._syncFromOwnerNode = function() {
        if (!this._ownerNode) return;
        var text = (typeof globalThis._getChildTextContent === 'function') ? globalThis._getChildTextContent(this._ownerNode) : (this._ownerNode.textContent || '');
        this._lastParsedText = text;
        this._rules.length = 0;
        if (text && typeof _parseCssStatements === 'function') {
            var parsed = _parseCssStatements(text, null, this);
            for (var i = 0; i < parsed.length; i++) {
                parsed[i].parentStyleSheet = this;
                this._rules.push(parsed[i]);
            }
        }
    };

    Object.defineProperty(CSSStyleSheet.prototype, 'cssRules', {
        get: function() {
            if (this._ownerNode && !this._hasManualRules) {
                var curText = (typeof globalThis._getChildTextContent === 'function') ? globalThis._getChildTextContent(this._ownerNode) : (this._ownerNode.textContent || '');
                if (curText !== this._lastParsedText) {
                    this._syncFromOwnerNode();
                }
            }
            return this._rules;
        },
        enumerable: true
    });
    Object.defineProperty(CSSStyleSheet.prototype, 'rules', {
        get: function() { return this.cssRules; },
        enumerable: true
    });
    Object.defineProperty(CSSStyleSheet.prototype, 'disabled', {
        get: function() { return this._disabled; },
        set: function(v) { this._disabled = !!v; },
        enumerable: true
    });
    Object.defineProperty(CSSStyleSheet.prototype, 'media', {
        get: function() { return this._media; },
        enumerable: true
    });
    Object.defineProperty(CSSStyleSheet.prototype, 'ownerNode', {
        get: function() { return this._ownerNode || null; },
        enumerable: true
    });
    Object.defineProperty(CSSStyleSheet.prototype, 'href', {
        get: function() {
            if (this._ownerNode && this._ownerNode.tagName && this._ownerNode.tagName.toLowerCase() === 'link') {
                return (this._ownerNode.getAttribute && this._ownerNode.getAttribute('href')) || null;
            }
            return null;
        },
        enumerable: true
    });

    CSSStyleSheet.prototype._serialize = function() {
        if (!this._hasManualRules && this._rawText !== undefined) {
            return this._rawText;
        }
        var lines = [];
        for (var i = 0; i < this._rules.length; i++) {
            var r = this._rules[i];
            var txt = (typeof r._serialize === 'function') ? r._serialize() : (r.cssText || '');
            if (txt) lines.push(txt);
        }
        return lines.join('\n');
    };

    CSSStyleSheet.prototype._onMutate = function() {
        globalThis._domMutationVersion = (globalThis._domMutationVersion || 0) + 1;
        if (this._ownerNode) {
            var text = this._serialize();
            this._ownerNode._sheetText = text;
            var setTextFn = (typeof _setTextContent === 'function') ? _setTextContent : (typeof globalThis !== 'undefined' ? globalThis._setTextContent : null);
            if (this._ownerNode._nodeId !== undefined && typeof setTextFn === 'function') {
                try {
                    setTextFn(this._ownerNode._nodeId, text);
                } catch(e) {}
            }
        }
        if (this._adopters && this._adopters.length > 0 && typeof globalThis._syncAdoptedTarget === 'function') {
            for (var a = 0; a < this._adopters.length; a++) {
                try { globalThis._syncAdoptedTarget(this._adopters[a]); } catch(e) {}
            }
        }
    };
