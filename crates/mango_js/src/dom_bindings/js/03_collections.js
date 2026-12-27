    function _getNamedMap(items) {
        var map = {};
        var names = [];
        for (var i = 0; i < items.length; i++) {
            var it = items[i];
            if (!it) continue;
            var id = (it.getAttribute && typeof it.getAttribute === 'function') ? it.getAttribute('id') : it.id;
            if (id && !map.hasOwnProperty(id)) {
                map[id] = it;
                names.push(id);
            }
            var itNs = it.namespaceURI !== undefined ? it.namespaceURI : 'http://www.w3.org/1999/xhtml';
            if (itNs === 'http://www.w3.org/1999/xhtml' && it.getAttribute && typeof it.getAttribute === 'function') {
                var nm = it.getAttribute('name');
                if (nm && !map.hasOwnProperty(nm)) {
                    map[nm] = it;
                    names.push(nm);
                }
            }
        }
        return { map: map, names: names };
    }

    function _bumpDOMVersion() {
        if (typeof globalThis !== 'undefined') {
            globalThis._domMutationVersion = (globalThis._domMutationVersion || 0) + 1;
        }
    }
    try { globalThis._bumpDOMVersion = _bumpDOMVersion; } catch(e) {}

    if (typeof globalThis._htmlCollectionInstances === 'undefined') {
        globalThis._htmlCollectionInstances = (typeof WeakSet !== 'undefined') ? new WeakSet() : null;
    }

    function _isArrayIndex(prop) {
        if (typeof prop === 'number') {
            return Number.isInteger(prop) && prop >= 0 && prop < 4294967295;
        }
        if (typeof prop !== 'string') return false;
        var idx = Number(prop);
        return Number.isInteger(idx) && idx >= 0 && idx < 4294967295 && String(idx) === prop;
    }

    function _createHTMLCollection(getItemsFn) {
        var proto = (typeof globalThis.HTMLCollection !== 'undefined') ? globalThis.HTMLCollection.prototype : Object.prototype;
        var base = Object.create(proto);
        var cachedItems = null;
        var cachedVersion = -1;
        var cachedNamed = null;

        function getItems() {
            var curVer = (typeof globalThis !== 'undefined' && globalThis._domMutationVersion) || 0;
            if (cachedItems !== null && cachedVersion === curVer) {
                return cachedItems;
            }
            cachedItems = getItemsFn() || [];
            cachedVersion = curVer;
            cachedNamed = null;
            return cachedItems;
        }

        base[Symbol.iterator] = function() {
            var items = getItems();
            var i = 0;
            return {
                next: function() {
                    if (i < items.length) {
                        return { value: items[i++], done: false };
                    }
                    return { value: undefined, done: true };
                }
            };
        };
        base[Symbol.toStringTag] = 'HTMLCollection';

        var proxy = new Proxy(base, {
            get: function(target, prop, receiver) {
                if (prop === 'length') {
                    if (receiver !== proxy) {
                        throw new TypeError("Failed to read the 'length' property from 'HTMLCollection': Illegal invocation");
                    }
                    return getItems().length;
                }
                var desc = Object.getOwnPropertyDescriptor(target, prop);
                if (desc) {
                    if (desc.get) return desc.get.call(receiver);
                    if ('value' in desc) return desc.value;
                }
                var items = getItems();
                if (_isArrayIndex(prop)) {
                    var idx = Number(prop);
                    return items[idx];
                }
                if (prop in target) {
                    return target[prop];
                }
                if (typeof prop === 'string') {
                    if (!cachedNamed) cachedNamed = _getNamedMap(items);
                    if (cachedNamed.map.hasOwnProperty(prop)) return cachedNamed.map[prop];
                }
                return undefined;
            },
            set: function(target, prop, value, receiver) {
                if (receiver !== proxy) {
                    Object.defineProperty(receiver, prop, {
                        value: value,
                        writable: true,
                        enumerable: true,
                        configurable: true
                    });
                    return true;
                }
                if (_isArrayIndex(prop)) {
                    return false;
                }
                var items = getItems();
                if (!cachedNamed) cachedNamed = _getNamedMap(items);
                if (typeof prop === 'string' && cachedNamed.map.hasOwnProperty(prop) && !Object.prototype.hasOwnProperty.call(target, prop)) {
                    return false;
                }
                target[prop] = value;
                return true;
            },
            defineProperty: function(target, prop, desc) {
                if (_isArrayIndex(prop)) {
                    return false;
                }
                var items = getItems();
                if (!cachedNamed) cachedNamed = _getNamedMap(items);
                if (typeof prop === 'string' && cachedNamed.map.hasOwnProperty(prop) && !Object.prototype.hasOwnProperty.call(target, prop)) {
                    return false;
                }
                return Reflect.defineProperty(target, prop, desc);
            },
            deleteProperty: function(target, prop) {
                var items = getItems();
                if (_isArrayIndex(prop)) {
                    var idx = Number(prop);
                    if (idx < items.length) {
                        return false;
                    }
                    return true;
                }
                if (Object.prototype.hasOwnProperty.call(target, prop)) {
                    return delete target[prop];
                }
                if (!cachedNamed) cachedNamed = _getNamedMap(items);
                if (typeof prop === 'string' && cachedNamed.map.hasOwnProperty(prop)) {
                    return false;
                }
                return true;
            },
            has: function(target, prop) {
                var items = getItems();
                if (prop === 'length') return true;
                if (_isArrayIndex(prop)) {
                    var idx = Number(prop);
                    return idx < items.length;
                }
                if (Object.prototype.hasOwnProperty.call(target, prop)) return true;
                if (typeof prop === 'string') {
                    if (!cachedNamed) cachedNamed = _getNamedMap(items);
                    if (cachedNamed.map.hasOwnProperty(prop)) return true;
                }
                return prop in target;
            },
            ownKeys: function(target) {
                var items = getItems();
                var keys = [];
                for (var i = 0; i < items.length; i++) {
                    keys.push(String(i));
                }
                if (!cachedNamed) cachedNamed = _getNamedMap(items);
                for (var n = 0; n < cachedNamed.names.length; n++) {
                    if (keys.indexOf(cachedNamed.names[n]) === -1) keys.push(cachedNamed.names[n]);
                }
                var targetKeys = Object.getOwnPropertyNames(target);
                for (var t = 0; t < targetKeys.length; t++) {
                    if (keys.indexOf(targetKeys[t]) === -1) keys.push(targetKeys[t]);
                }
                return keys;
            },
            getOwnPropertyDescriptor: function(target, prop) {
                var own = Object.getOwnPropertyDescriptor(target, prop);
                if (own) return own;
                var items = getItems();
                if (prop === 'length') {
                    return { value: items.length, writable: false, enumerable: false, configurable: true };
                }
                if (_isArrayIndex(prop)) {
                    var idx = Number(prop);
                    if (idx < items.length) {
                        return { value: items[idx], writable: false, enumerable: true, configurable: true };
                    }
                    return undefined;
                }
                if (typeof prop === 'string') {
                    if (!cachedNamed) cachedNamed = _getNamedMap(items);
                    if (cachedNamed.map.hasOwnProperty(prop)) {
                        return { value: cachedNamed.map[prop], writable: false, enumerable: false, configurable: true };
                    }
                }
                return undefined;
            }
        });

        if (globalThis._htmlCollectionInstances) {
            globalThis._htmlCollectionInstances.add(proxy);
            globalThis._htmlCollectionInstances.add(base);
        }
        return proxy;
    }
    try { globalThis._createHTMLCollection = _createHTMLCollection; } catch(e) {}

    function _createNodeList(getItemsFn) {
        var proto = (typeof globalThis.NodeList !== 'undefined') ? globalThis.NodeList.prototype : Object.prototype;
        var base = Object.create(proto);
        var cachedItems = null;
        var cachedVersion = -1;

        function getItems() {
            var curVer = (typeof globalThis !== 'undefined' && globalThis._domMutationVersion) || 0;
            if (cachedItems !== null && cachedVersion === curVer) {
                return cachedItems;
            }
            cachedItems = getItemsFn() || [];
            cachedVersion = curVer;
            return cachedItems;
        }

        return new Proxy(base, {
            get: function(target, prop, receiver) {
                var desc = Object.getOwnPropertyDescriptor(target, prop);
                if (desc) {
                    if (desc.get) return desc.get.call(receiver);
                    if ('value' in desc) return desc.value;
                }
                if (prop === 'length') {
                    // `length` is an accessor on NodeList.prototype in the spec, so a
                    // tampered prototype (or a replaced one) must win over our default.
                    var owner = Object.getPrototypeOf(target);
                    while (owner) {
                        var lengthDesc = Object.getOwnPropertyDescriptor(owner, 'length');
                        if (lengthDesc) {
                            if (typeof lengthDesc.get === 'function') return lengthDesc.get.call(receiver);
                            if ('value' in lengthDesc) return lengthDesc.value;
                        }
                        owner = Object.getPrototypeOf(owner);
                    }
                    return getItems().length;
                }
                var items = getItems();
                if (typeof prop === 'string') {
                    var idx = Number(prop);
                    if (Number.isInteger(idx) && idx >= 0 && String(idx) === prop) {
                        return items[idx];
                    }
                }
                if (prop in target) {
                    return target[prop];
                }
                return undefined;
            },
            has: function(target, prop) {
                if (prop === 'length') return true;
                if (typeof prop === 'string') {
                    var idx = Number(prop);
                    if (Number.isInteger(idx) && idx >= 0 && String(idx) === prop) {
                        return idx < getItems().length;
                    }
                }
                return prop in target;
            },
            ownKeys: function(target) {
                var items = getItems();
                var keys = [];
                for (var i = 0; i < items.length; i++) {
                    keys.push(String(i));
                }
                keys.push('length');
                return keys;
            },
            getOwnPropertyDescriptor: function(target, prop) {
                var own = Object.getOwnPropertyDescriptor(target, prop);
                if (own) return own;
                var items = getItems();
                if (prop === 'length') {
                    return { value: items.length, writable: false, enumerable: false, configurable: true };
                }
                var idx = Number(prop);
                if (Number.isInteger(idx) && idx >= 0 && String(idx) === prop) {
                    if (idx < items.length) {
                        return { value: items[idx], writable: false, enumerable: true, configurable: true };
                    }
                }
                return Object.getOwnPropertyDescriptor(target, prop);
            }
        });
    }
    try { globalThis._createNodeList = _createNodeList; } catch(e) {}

