    function _getNodeIndex(node) {
        if (!node) return 0;
        var p = node.parentNode || node._parentNode;
        if (!p) return 0;
        if (p._nodeId !== undefined && node._nodeId !== undefined) {
            var getKids = (typeof _getChildNodeIds === 'function') ? _getChildNodeIds : (typeof globalThis !== 'undefined' ? globalThis._getChildNodeIds : null);
            if (typeof getKids === 'function') {
                var ids = getKids(p._nodeId) || [];
                var idx = ids.indexOf(node._nodeId);
                return idx !== -1 ? idx : 0;
            }
        }
        var siblings = p.childNodes || p._childNodes || [];
        for (var i = 0; i < siblings.length; i++) {
            if (siblings[i] === node || (siblings[i]._nodeId !== undefined && node._nodeId !== undefined && siblings[i]._nodeId === node._nodeId)) {
                return i;
            }
        }
        return 0;
    }

    function _isSameNode(a, b) {
        if (a === b) return true;
        if (!a || !b) return false;
        if (a._nodeId !== undefined && b._nodeId !== undefined && a._nodeId === b._nodeId) return true;
        return false;
    }

    function _getRoot(node) {
        if (!node) return null;
        if (typeof node.getRootNode === 'function') {
            return node.getRootNode();
        }
        var cur = node;
        while (cur.parentNode || cur._parentNode) {
            cur = cur.parentNode || cur._parentNode;
        }
        return cur;
    }

    function _getNodeLength(node) {
        if (!node) return 0;
        var nt = node.nodeType;
        if (nt === 10) { // DocumentType
            return 0;
        }
        if (nt === 3 || nt === 4 || nt === 7 || nt === 8) { // Text, CDATASection, ProcessingInstruction, Comment
            if (node.nodeValue !== null && node.nodeValue !== undefined) return String(node.nodeValue).length;
            if (node.data !== null && node.data !== undefined) return String(node.data).length;
            return (node.textContent || '').length;
        }
        var kids = node.childNodes || node._childNodes || [];
        return kids.length;
    }

    function _isPartiallyContained(node, range) {
        var isAncStart = _isInclusiveAncestor(node, range.startContainer);
        var isAncEnd = _isInclusiveAncestor(node, range.endContainer);
        return (isAncStart && !isAncEnd) || (!isAncStart && isAncEnd);
    }

    function _getCommonAncestor(a, b) {
        if (!a || !b) return a || b || document;
        if (a === b || (a._nodeId !== undefined && b._nodeId !== undefined && a._nodeId === b._nodeId)) return a;
        var aAncestors = [];
        var cur = a;
        while (cur) {
            aAncestors.push(cur);
            cur = cur.parentNode || cur._parentNode;
        }
        cur = b;
        while (cur) {
            for (var i = 0; i < aAncestors.length; i++) {
                if (aAncestors[i] === cur || (aAncestors[i]._nodeId !== undefined && cur._nodeId !== undefined && aAncestors[i]._nodeId === cur._nodeId)) {
                    return cur;
                }
            }
            cur = cur.parentNode || cur._parentNode;
        }
        return (typeof document !== 'undefined') ? document : a;
    }

    function _isDescendantOf(node, ancestor) {
        var cur = node ? (node.parentNode || node._parentNode) : null;
        while (cur) {
            if (cur === ancestor || (cur._nodeId !== undefined && ancestor && ancestor._nodeId !== undefined && cur._nodeId === ancestor._nodeId)) return true;
            cur = cur.parentNode || cur._parentNode;
        }
        return false;
    }

    function _isInclusiveAncestor(ancestor, node) {
        if (!ancestor || !node) return false;
        if (ancestor === node || (ancestor._nodeId !== undefined && node._nodeId !== undefined && ancestor._nodeId === node._nodeId)) return true;
        return _isDescendantOf(node, ancestor);
    }

    function _comparePoints(nodeA, offsetA, nodeB, offsetB) {
        if (!nodeA || !nodeB) return 0;
        if (nodeA === nodeB || (nodeA._nodeId !== undefined && nodeB._nodeId !== undefined && nodeA._nodeId === nodeB._nodeId)) {
            return offsetA < offsetB ? -1 : (offsetA > offsetB ? 1 : 0);
        }
        if (_isDescendantOf(nodeB, nodeA)) {
            var child = nodeB;
            while (child && (child.parentNode || child._parentNode) !== nodeA && !(child.parentNode && child.parentNode._nodeId !== undefined && nodeA._nodeId !== undefined && child.parentNode._nodeId === nodeA._nodeId)) {
                child = child.parentNode || child._parentNode;
            }
            var idx = _getNodeIndex(child);
            return offsetA <= idx ? -1 : 1;
        }
        if (_isDescendantOf(nodeA, nodeB)) {
            var child = nodeA;
            while (child && (child.parentNode || child._parentNode) !== nodeB && !(child.parentNode && child.parentNode._nodeId !== undefined && nodeB._nodeId !== undefined && child.parentNode._nodeId === nodeB._nodeId)) {
                child = child.parentNode || child._parentNode;
            }
            var idx = _getNodeIndex(child);
            return idx < offsetB ? -1 : 1;
        }
        var common = _getCommonAncestor(nodeA, nodeB);
        if (!common) return 0;
        var childA = nodeA;
        while (childA && (childA.parentNode || childA._parentNode) !== common && !(childA.parentNode && childA.parentNode._nodeId !== undefined && common._nodeId !== undefined && childA.parentNode._nodeId === common._nodeId)) {
            childA = childA.parentNode || childA._parentNode;
        }
        var childB = nodeB;
        while (childB && (childB.parentNode || childB._parentNode) !== common && !(childB.parentNode && childB.parentNode._nodeId !== undefined && common._nodeId !== undefined && childB.parentNode._nodeId === common._nodeId)) {
            childB = childB.parentNode || childB._parentNode;
        }
        var idxA = _getNodeIndex(childA);
        var idxB = _getNodeIndex(childB);
        return idxA < idxB ? -1 : 1;
    }

    var _docPositionUid = 1;
    function _compareDocumentPositionNodes(nodeA, nodeB) {
        if (nodeA === nodeB) return 0;
        if (!nodeB || typeof nodeB !== 'object') {
            throw new TypeError("Failed to execute 'compareDocumentPosition' on 'Node': parameter 1 is not of type 'Node'.");
        }
        var rootA = nodeA;
        while (rootA.parentNode) rootA = rootA.parentNode;
        var rootB = nodeB;
        while (rootB.parentNode) rootB = rootB.parentNode;

        if (rootA !== rootB) {
            if (!nodeA._docPosUid) nodeA._docPosUid = _docPositionUid++;
            if (!nodeB._docPosUid) nodeB._docPosUid = _docPositionUid++;
            var isFollowing = nodeA._docPosUid < nodeB._docPosUid;
            return 1 | 32 | (isFollowing ? 4 : 2);
        }

        if (_isDescendantOf(nodeA, nodeB)) {
            return 8 | 2;
        }
        if (_isDescendantOf(nodeB, nodeA)) {
            return 16 | 4;
        }

        var common = _getCommonAncestor(nodeA, nodeB);
        var childA = nodeA;
        while (childA.parentNode && childA.parentNode !== common && !(childA.parentNode._nodeId !== undefined && childA.parentNode._nodeId === common._nodeId)) {
            childA = childA.parentNode;
        }
        var childB = nodeB;
        while (childB.parentNode && childB.parentNode !== common && !(childB.parentNode._nodeId !== undefined && childB.parentNode._nodeId === common._nodeId)) {
            childB = childB.parentNode;
        }
        var idxA = _getNodeIndex(childA);
        var idxB = _getNodeIndex(childB);
        return idxB < idxA ? 2 : 4;
    }
    globalThis._compareDocumentPositionNodes = _compareDocumentPositionNodes;

    var _liveRangeRegistry = (typeof FinalizationRegistry !== 'undefined') ? new FinalizationRegistry(function(held) {
        var root = held.rangeRoot;
        if (root && root._liveRanges) {
            root._liveRanges.delete(held.ref);
        }
    }) : null;

    function _registerLiveRange(range) {
        var root = _getRoot(range.startContainer);
        range._root = root;
        var ref = (typeof WeakRef !== 'undefined') ? new WeakRef(range) : range;
        range._weakRef = ref;
        if (root) {
            if (!root._liveRanges) {
                root._liveRanges = new Set();
            }
            root._liveRanges.add(ref);
        }
        if (_liveRangeRegistry && typeof WeakRef !== 'undefined') {
            _liveRangeRegistry.register(range, { ref: ref, rangeRoot: root }, range);
        }
    }

    // "Replace data": boundaries that point inside the replaced span are
    // pulled back to its start. Both documents' test ranges rely on this, and
    // it is what collapses a range after deleteContents() on a text node.
    function _adjustRangesForReplaceData(node, offset, count) {
        if (!node || node._nodeId === undefined || !count) return;
        var root = _getRoot(node);
        if (!root || !root._liveRanges || root._liveRanges.size === 0) return;
        var end = offset + count;
        var refs = [];
        root._liveRanges.forEach(function(r) { refs.push(r); });
        for (var i = 0; i < refs.length; i++) {
            var ref = refs[i];
            var r = (ref && typeof ref.deref === 'function') ? ref.deref() : ref;
            if (!r) continue;
            var touchesStart = r.startContainer && r.startContainer._nodeId === node._nodeId;
            var touchesEnd = r.endContainer && r.endContainer._nodeId === node._nodeId;
            if (!touchesStart && !touchesEnd) continue;
            if (touchesStart && r._startOffset > offset && r._startOffset <= end) {
                r._startOffset = offset;
            }
            if (touchesEnd && r._endOffset > offset && r._endOffset <= end) {
                r._endOffset = offset;
            }
            if (r._updateState) r._updateState();
        }
    }
    globalThis._adjustRangesForReplaceData = _adjustRangesForReplaceData;

    function _updateRangeRoot(range) {
        var oldRoot = range._root;
        var newRoot = _getRoot(range.startContainer);
        if (oldRoot === newRoot) return;
        if (oldRoot && oldRoot._liveRanges) {
            oldRoot._liveRanges.delete(range._weakRef || range);
        }
        range._root = newRoot;
        if (newRoot) {
            if (!newRoot._liveRanges) {
                newRoot._liveRanges = new Set();
            }
            newRoot._liveRanges.add(range._weakRef || range);
        }
        if (_liveRangeRegistry && typeof WeakRef !== 'undefined') {
            try { _liveRangeRegistry.unregister(range); } catch(e) {}
            _liveRangeRegistry.register(range, { ref: range._weakRef, rangeRoot: newRoot }, range);
        }
    }
    globalThis._updateRangeRoot = _updateRangeRoot;

    function _unregisterLiveRange(range) {
        var root = range._root;
        if (root && root._liveRanges) {
            root._liveRanges.delete(range._weakRef || range);
        }
        if (_liveRangeRegistry) {
            try { _liveRangeRegistry.unregister(range); } catch(e) {}
        }
        range._root = null;
    }

    function AbstractRange() {
        throw new TypeError("Illegal constructor");
    }
    AbstractRange.prototype = Object.create(Object.prototype);
    AbstractRange.prototype.constructor = AbstractRange;
    Object.defineProperty(AbstractRange.prototype, 'startContainer', {
        get: function() {
            if (this === AbstractRange.prototype) throw new TypeError("Illegal invocation");
            return this._startContainer !== undefined ? this._startContainer : null;
        },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(AbstractRange.prototype, 'startOffset', {
        get: function() {
            if (this === AbstractRange.prototype) throw new TypeError("Illegal invocation");
            return this._startOffset !== undefined ? this._startOffset : 0;
        },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(AbstractRange.prototype, 'endContainer', {
        get: function() {
            if (this === AbstractRange.prototype) throw new TypeError("Illegal invocation");
            return this._endContainer !== undefined ? this._endContainer : null;
        },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(AbstractRange.prototype, 'endOffset', {
        get: function() {
            if (this === AbstractRange.prototype) throw new TypeError("Illegal invocation");
            return this._endOffset !== undefined ? this._endOffset : 0;
        },
        configurable: true,
        enumerable: true
    });
    Object.defineProperty(AbstractRange.prototype, 'collapsed', {
        get: function() {
            if (this === AbstractRange.prototype) throw new TypeError("Illegal invocation");
            var sc = this.startContainer;
            var ec = this.endContainer;
            var same = (sc === ec) || (sc && ec && sc._nodeId !== undefined && sc._nodeId === ec._nodeId);
            return Boolean(same && this.startOffset === this.endOffset);
        },
        configurable: true,
        enumerable: true
    });
    globalThis.AbstractRange = AbstractRange;

    function Range() {
        if (!(this instanceof Range)) {
            throw new TypeError("Failed to construct 'Range': Please use the 'new' operator, this DOM object constructor cannot be called as a function.");
        }
        var initDoc = (typeof document !== 'undefined') ? document : null;
        this._startContainer = initDoc;
        this._startOffset = 0;
        this._endContainer = initDoc;
        this._endOffset = 0;
        this.commonAncestorContainer = initDoc;
        _registerLiveRange(this);
    }
    Range.prototype = Object.create(AbstractRange.prototype);
    Range.prototype.constructor = Range;

    Range.START_TO_START = 0;
    Range.START_TO_END = 1;
    Range.END_TO_END = 2;
    Range.END_TO_START = 3;

    Range.prototype.START_TO_START = 0;
    Range.prototype.START_TO_END = 1;
    Range.prototype.END_TO_END = 2;
    Range.prototype.END_TO_START = 3;

    Range.prototype._updateState = function() {
        this.commonAncestorContainer = _getCommonAncestor(this._startContainer, this._endContainer);
        _updateRangeRoot(this);
    };

    Range.prototype.setStart = function(node, offset) {
        if (arguments.length < 2) {
            throw new TypeError("Failed to execute 'setStart' on 'Range': 2 arguments required, but only " + arguments.length + " present.");
        }
        if (!node || typeof node !== 'object') {
            throw new TypeError("Failed to execute 'setStart' on 'Range': parameter 1 is not of type 'Node'.");
        }
        if (node.nodeType === 10) {
            throw new DOMException("The node cannot be a doctype.", "InvalidNodeTypeError");
        }
        var numOffset = Number(offset);
        if (isNaN(numOffset) || numOffset < 0 || numOffset > _getNodeLength(node)) {
            throw new DOMException("The offset " + offset + " is not in the allowed range.", "IndexSizeError");
        }
        offset = Math.floor(numOffset);

        var nodeRoot = _getRoot(node);
        var currentRoot = _getRoot(this._startContainer);
        if (!_isSameNode(nodeRoot, currentRoot) || _comparePoints(node, offset, this._endContainer, this._endOffset) > 0) {
            this._endContainer = node;
            this._endOffset = offset;
        }
        this._startContainer = node;
        this._startOffset = offset;
        this._updateState();
    };

    Range.prototype.setEnd = function(node, offset) {
        if (arguments.length < 2) {
            throw new TypeError("Failed to execute 'setEnd' on 'Range': 2 arguments required, but only " + arguments.length + " present.");
        }
        if (!node || typeof node !== 'object') {
            throw new TypeError("Failed to execute 'setEnd' on 'Range': parameter 1 is not of type 'Node'.");
        }
        if (node.nodeType === 10) {
            throw new DOMException("The node cannot be a doctype.", "InvalidNodeTypeError");
        }
        var numOffset = Number(offset);
        if (isNaN(numOffset) || numOffset < 0 || numOffset > _getNodeLength(node)) {
            throw new DOMException("The offset " + offset + " is not in the allowed range.", "IndexSizeError");
        }
        offset = Math.floor(numOffset);

        var nodeRoot = _getRoot(node);
        var currentRoot = _getRoot(this._startContainer);
        if (!_isSameNode(nodeRoot, currentRoot) || _comparePoints(node, offset, this._startContainer, this._startOffset) < 0) {
            this._startContainer = node;
            this._startOffset = offset;
        }
        this._endContainer = node;
        this._endOffset = offset;
        this._updateState();
    };

    Range.prototype.setStartBefore = function(node) {
        if (arguments.length < 1) throw new TypeError("Failed to execute 'setStartBefore' on 'Range': 1 argument required.");
        if (!node || typeof node !== 'object') throw new TypeError("Failed to execute 'setStartBefore' on 'Range': parameter 1 is not of type 'Node'.");
        var p = node.parentNode || node._parentNode;
        if (!p) {
            throw new DOMException("The node provided does not have a parent.", "InvalidNodeTypeError");
        }
        this.setStart(p, _getNodeIndex(node));
    };

    Range.prototype.setStartAfter = function(node) {
        if (arguments.length < 1) throw new TypeError("Failed to execute 'setStartAfter' on 'Range': 1 argument required.");
        if (!node || typeof node !== 'object') throw new TypeError("Failed to execute 'setStartAfter' on 'Range': parameter 1 is not of type 'Node'.");
        var p = node.parentNode || node._parentNode;
        if (!p) {
            throw new DOMException("The node provided does not have a parent.", "InvalidNodeTypeError");
        }
        this.setStart(p, _getNodeIndex(node) + 1);
    };

    Range.prototype.setEndBefore = function(node) {
        if (arguments.length < 1) throw new TypeError("Failed to execute 'setEndBefore' on 'Range': 1 argument required.");
        if (!node || typeof node !== 'object') throw new TypeError("Failed to execute 'setEndBefore' on 'Range': parameter 1 is not of type 'Node'.");
        var p = node.parentNode || node._parentNode;
        if (!p) {
            throw new DOMException("The node provided does not have a parent.", "InvalidNodeTypeError");
        }
        this.setEnd(p, _getNodeIndex(node));
    };

    Range.prototype.setEndAfter = function(node) {
        if (arguments.length < 1) throw new TypeError("Failed to execute 'setEndAfter' on 'Range': 1 argument required.");
        if (!node || typeof node !== 'object') throw new TypeError("Failed to execute 'setEndAfter' on 'Range': parameter 1 is not of type 'Node'.");
        var p = node.parentNode || node._parentNode;
        if (!p) {
            throw new DOMException("The node provided does not have a parent.", "InvalidNodeTypeError");
        }
        this.setEnd(p, _getNodeIndex(node) + 1);
    };

    Range.prototype.collapse = function(toStart) {
        if (toStart) {
            this._endContainer = this._startContainer;
            this._endOffset = this._startOffset;
        } else {
            this._startContainer = this._endContainer;
            this._startOffset = this._endOffset;
        }
        this._updateState();
    };

    Range.prototype.selectNode = function(node) {
        if (arguments.length < 1) throw new TypeError("Failed to execute 'selectNode' on 'Range': 1 argument required.");
        if (!node || typeof node !== 'object') throw new TypeError("Failed to execute 'selectNode' on 'Range': parameter 1 is not of type 'Node'.");
        var p = node.parentNode || node._parentNode;
        if (!p) {
            throw new DOMException("The node provided does not have a parent.", "InvalidNodeTypeError");
        }
        var idx = _getNodeIndex(node);
        this.setStart(p, idx);
        this.setEnd(p, idx + 1);
    };

    Range.prototype.selectNodeContents = function(node) {
        if (arguments.length < 1) throw new TypeError("Failed to execute 'selectNodeContents' on 'Range': 1 argument required.");
        if (!node || typeof node !== 'object') throw new TypeError("Failed to execute 'selectNodeContents' on 'Range': parameter 1 is not of type 'Node'.");
        if (node.nodeType === 10) {
            throw new DOMException("The node cannot be a doctype.", "InvalidNodeTypeError");
        }
        this.setStart(node, 0);
        this.setEnd(node, _getNodeLength(node));
    };

    Range.prototype.compareBoundaryPoints = function(how, sourceRange) {
        if (arguments.length < 2) {
            throw new TypeError("Failed to execute 'compareBoundaryPoints' on 'Range': 2 arguments required, but only " + arguments.length + " present.");
        }
        if (!sourceRange || typeof sourceRange !== 'object' || !(sourceRange instanceof Range || sourceRange.startContainer !== undefined)) {
            throw new TypeError("Failed to execute 'compareBoundaryPoints' on 'Range': parameter 2 is not of type 'Range'.");
        }
        var n = Number(how);
        var u16;
        if (!isFinite(n) || n === 0) {
            u16 = 0;
        } else {
            var intVal = Math.trunc(n);
            u16 = intVal % 65536;
            if (u16 < 0) u16 += 65536;
        }
        if (u16 !== 0 && u16 !== 1 && u16 !== 2 && u16 !== 3) {
            throw new DOMException("The comparison method provided must be 0, 1, 2 or 3.", "NotSupportedError");
        }
        how = u16;
        var rootA = _getRoot(this.startContainer);
        var rootB = _getRoot(sourceRange.startContainer);
        if (!_isSameNode(rootA, rootB)) {
            throw new DOMException("The two ranges are in different documents or subtrees.", "WrongDocumentError");
        }
        var thisNode, thisOffset, otherNode, otherOffset;
        if (how === 0) { // START_TO_START
            thisNode = this.startContainer; thisOffset = this.startOffset;
            otherNode = sourceRange.startContainer; otherOffset = sourceRange.startOffset;
        } else if (how === 1) { // START_TO_END
            thisNode = this.endContainer; thisOffset = this.endOffset;
            otherNode = sourceRange.startContainer; otherOffset = sourceRange.startOffset;
        } else if (how === 2) { // END_TO_END
            thisNode = this.endContainer; thisOffset = this.endOffset;
            otherNode = sourceRange.endContainer; otherOffset = sourceRange.endOffset;
        } else { // END_TO_START (how === 3)
            thisNode = this.startContainer; thisOffset = this.startOffset;
            otherNode = sourceRange.endContainer; otherOffset = sourceRange.endOffset;
        }
        return _comparePoints(thisNode, thisOffset, otherNode, otherOffset);
    };

    Range.prototype.cloneRange = function() {
        var r = new Range();
        r._startContainer = this._startContainer;
        r._startOffset = this._startOffset;
        r._endContainer = this._endContainer;
        r._endOffset = this._endOffset;
        r.commonAncestorContainer = this.commonAncestorContainer;
        return r;
    };

    // Both "is after the start" and "is before the end" are strict, so a node
    // whose boundary coincides with the range boundary is not contained.
    function _isContained(node, range) {
        return _comparePoints(range.startContainer, range.startOffset, node, 0) < 0 &&
               _comparePoints(node, _getNodeLength(node), range.endContainer, range.endOffset) < 0;
    }

