    function _extractRangeContents(range, cloneOnly, forDelete) {
        var sc = range.startContainer, so = range.startOffset;
        var ec = range.endContainer, eo = range.endOffset;
        var ownerDoc = sc ? (sc.ownerDocument || sc._ownerDocument || (sc.nodeType === 9 ? sc : document)) : document;
        var frag = ownerDoc.createDocumentFragment ? ownerDoc.createDocumentFragment() : _wrapElement(_createFragment());
        if (range.collapsed) return frag;

        var isSame = (sc === ec || (sc && ec && sc._nodeId !== undefined && sc._nodeId === ec._nodeId));
        if (isSame && (sc.nodeType === 3 || sc.nodeType === 4 || sc.nodeType === 7 || sc.nodeType === 8)) {
            if (!forDelete) {
                var str = (sc.data || sc.nodeValue || '').substring(so, eo);
                var clone = sc.cloneNode(false);
                clone.nodeValue = str;
                frag.appendChild(clone);
            }
            if (!cloneOnly) {
                // deleteData() rather than a nodeValue assignment: the "replace
                // data" range clamping is what collapses the range here, and it
                // has to apply to every live range in the tree, not just this one.
                if (typeof sc.deleteData === 'function') {
                    sc.deleteData(so, eo - so);
                } else {
                    var full = sc.data || sc.nodeValue || '';
                    sc.nodeValue = full.substring(0, so) + full.substring(eo);
                    range.setStart(sc, so);
                    range.setEnd(sc, so);
                }
            }
            return frag;
        }

        var common = range.commonAncestorContainer || _getCommonAncestor(sc, ec);
        var firstPartiallyContained = null;
        if (!_isInclusiveAncestor(sc, ec)) {
            var cur = sc;
            while (cur && (cur.parentNode || cur._parentNode) !== common && !(cur.parentNode && cur.parentNode._nodeId !== undefined && common._nodeId !== undefined && cur.parentNode._nodeId === common._nodeId)) {
                cur = cur.parentNode || cur._parentNode;
            }
            firstPartiallyContained = cur;
        }

        var lastPartiallyContained = null;
        if (!_isInclusiveAncestor(ec, sc)) {
            var cur = ec;
            while (cur && (cur.parentNode || cur._parentNode) !== common && !(cur.parentNode && cur.parentNode._nodeId !== undefined && common._nodeId !== undefined && cur.parentNode._nodeId === common._nodeId)) {
                cur = cur.parentNode || cur._parentNode;
            }
            lastPartiallyContained = cur;
        }

        var commonKids = common.childNodes ? Array.prototype.slice.call(common.childNodes) : (common._childNodes ? Array.prototype.slice.call(common._childNodes) : []);
        var containedChildren = [];
        for (var i = 0; i < commonKids.length; i++) {
            var k = commonKids[i];
            if (k && _isContained(k, range)) {
                // deleteContents removes nodes in place, so a doctype is fine
                // there; only extraction/cloning has to move it into a fragment.
                if (k.nodeType === 10 && !forDelete) {
                    throw new DOMException("The extraction would move a doctype.", "HierarchyRequestError");
                }
                containedChildren.push(k);
            }
        }

        // Collapse target, derived from the tree as it stands before anything
        // moves: when the start node contains the end node the range stays at
        // the start offset, otherwise it goes just past the start node's
        // highest ancestor that does not contain the end node.
        var newNode, newOffset;
        if (_isInclusiveAncestor(sc, ec)) {
            newNode = sc;
            newOffset = so;
        } else {
            var refNode = sc;
            while ((refNode.parentNode || refNode._parentNode) &&
                   !_isInclusiveAncestor(refNode.parentNode || refNode._parentNode, ec)) {
                refNode = refNode.parentNode || refNode._parentNode;
            }
            newNode = refNode.parentNode || refNode._parentNode;
            newOffset = _getNodeIndex(refNode) + 1;
        }

        if (firstPartiallyContained) {
            if (firstPartiallyContained.nodeType === 3 || firstPartiallyContained.nodeType === 4 || firstPartiallyContained.nodeType === 7 || firstPartiallyContained.nodeType === 8) {
                var full = firstPartiallyContained.data || firstPartiallyContained.nodeValue || '';
                if (!forDelete) {
                    var clone = firstPartiallyContained.cloneNode(false);
                    clone.nodeValue = full.substring(so);
                    frag.appendChild(clone);
                }
                if (!cloneOnly) {
                    firstPartiallyContained.nodeValue = full.substring(0, so);
                }
            } else {
                if (forDelete) {
                    var subrange = new Range();
                    subrange.setStart(sc, so);
                    subrange.setEnd(firstPartiallyContained, _getNodeLength(firstPartiallyContained));
                    _extractRangeContents(subrange, false, true);
                } else {
                    var clone = firstPartiallyContained.cloneNode(false);
                    frag.appendChild(clone);
                    var subrange = new Range();
                    subrange.setStart(sc, so);
                    subrange.setEnd(firstPartiallyContained, _getNodeLength(firstPartiallyContained));
                    var subfrag = _extractRangeContents(subrange, cloneOnly, false);
                    clone.appendChild(subfrag);
                }
            }
        }

        for (var j = 0; j < containedChildren.length; j++) {
            var ck = containedChildren[j];
            if (forDelete) {
                var ckParent = ck.parentNode || ck._parentNode;
                if (ckParent) ckParent.removeChild(ck);
            } else if (cloneOnly) {
                frag.appendChild(ck.cloneNode(true));
            } else {
                frag.appendChild(ck);
            }
        }

        if (lastPartiallyContained) {
            if (lastPartiallyContained.nodeType === 3 || lastPartiallyContained.nodeType === 4 || lastPartiallyContained.nodeType === 7 || lastPartiallyContained.nodeType === 8) {
                var full = lastPartiallyContained.data || lastPartiallyContained.nodeValue || '';
                if (!forDelete) {
                    var clone = lastPartiallyContained.cloneNode(false);
                    clone.nodeValue = full.substring(0, eo);
                    frag.appendChild(clone);
                }
                if (!cloneOnly) {
                    lastPartiallyContained.nodeValue = full.substring(eo);
                }
            } else {
                if (forDelete) {
                    var subrange = new Range();
                    subrange.setStart(lastPartiallyContained, 0);
                    subrange.setEnd(ec, eo);
                    _extractRangeContents(subrange, false, true);
                } else {
                    var clone = lastPartiallyContained.cloneNode(false);
                    frag.appendChild(clone);
                    var subrange = new Range();
                    subrange.setStart(lastPartiallyContained, 0);
                    subrange.setEnd(ec, eo);
                    var subfrag = _extractRangeContents(subrange, cloneOnly, false);
                    clone.appendChild(subfrag);
                }
            }
        }

        if (!cloneOnly && newNode) {
            range.setStart(newNode, newOffset);
            range.collapse(true);
        }
        return frag;
    }

    Range.prototype.deleteContents = function() {
        _extractRangeContents(this, false, true);
    };

    Range.prototype.cloneContents = function() {
        return _extractRangeContents(this, true, false);
    };

    Range.prototype.extractContents = function() {
        return _extractRangeContents(this, false, false);
    };

    Range.prototype.insertNode = function(node) {
        if (!node || typeof node !== 'object') throw new TypeError("Failed to execute 'insertNode' on 'Range': parameter 1 is not of type 'Node'.");
        var sc = this.startContainer;
        if (sc.nodeType === 7 || sc.nodeType === 8 || sc.nodeType === 10 ||
            (sc.nodeType === 3 && !sc.parentNode && !sc._parentNode) ||
            sc === node ||
            _isInclusiveAncestor(node, sc)) {
            throw new DOMException("The node cannot be inserted at the specified point in the hierarchy.", "HierarchyRequestError");
        }
        var referenceNode = null;
        if (sc.nodeType === 3 || sc.nodeType === 4) {
            referenceNode = sc;
        } else {
            var scKids = sc.childNodes || sc._childNodes || [];
            referenceNode = (this.startOffset < scKids.length) ? scKids[this.startOffset] : null;
        }
        var parent = referenceNode === null ? sc : (referenceNode.parentNode || referenceNode._parentNode);
        if (!parent || (parent.nodeType !== 1 && parent.nodeType !== 9 && parent.nodeType !== 11)) {
            throw new DOMException("Invalid parent node for insertion.", "HierarchyRequestError");
        }
        if (typeof _ensurePreInsertionValidity === 'function') {
            _ensurePreInsertionValidity(parent, node, referenceNode);
        }
        if (sc.nodeType === 3 || sc.nodeType === 4) {
            referenceNode = sc.splitText(this.startOffset);
            parent = referenceNode.parentNode || referenceNode._parentNode;
        }
        if (node === referenceNode) {
            referenceNode = referenceNode.nextSibling;
        }
        if (node.parentNode && node.parentNode.removeChild) {
            node.parentNode.removeChild(node);
        }
        var newOffset = referenceNode === null ? _getNodeLength(parent) : _getNodeIndex(referenceNode);
        var isFrag = node.nodeType === 11;
        var nodeLen = isFrag ? (node.childNodes ? node.childNodes.length : (node._childNodes ? node._childNodes.length : 0)) : 1;
        newOffset += nodeLen;

        parent.insertBefore(node, referenceNode);
        if (this.startContainer === this.endContainer && this.startOffset === this.endOffset) {
            this.setEnd(parent, newOffset);
        }
    };

    Range.prototype.surroundContents = function(newParent) {
        if (!newParent) throw new TypeError("Failed to execute 'surroundContents' on 'Range': parameter 1 is not of type 'Node'.");
        // Spec order: partial containment is validated before the new parent's
        // node type, so a range that partially contains non-Text nodes reports
        // InvalidStateError even when newParent is also invalid.
        var sc = this.startContainer, ec = this.endContainer;
        var common = this.commonAncestorContainer || _getCommonAncestor(sc, ec);
        // A node is partially contained only when it is an ancestor of one
        // endpoint but not the other; ancestors shared by both contain the
        // range and do not trip this check.
        // CDATA sections count as Text here, like the spec's "is Text".
        var isTextish = function (node) { return node.nodeType === 3 || node.nodeType === 4; };
        for (var n = sc; n && n !== common; n = n.parentNode || n._parentNode) {
            if (!isTextish(n) && !(typeof _isInclusiveAncestor === 'function' && _isInclusiveAncestor(n, ec))) {
                throw new DOMException("The Range has partially contained non-Text nodes.", "InvalidStateError");
            }
        }
        for (var n = ec; n && n !== common; n = n.parentNode || n._parentNode) {
            if (!isTextish(n) && !(typeof _isInclusiveAncestor === 'function' && _isInclusiveAncestor(n, sc))) {
                throw new DOMException("The Range has partially contained non-Text nodes.", "InvalidStateError");
            }
        }
        var npType = newParent.nodeType;
        if (npType === 9 || npType === 10 || npType === 11) {
            throw new DOMException("The node provided is invalid.", "InvalidNodeTypeError");
        }
        var frag = this.extractContents();
        while (newParent.firstChild) newParent.removeChild(newParent.firstChild);
        this.insertNode(newParent);
        newParent.appendChild(frag);
        this.selectNode(newParent);
    };

    Range.prototype.createContextualFragment = function(html) {
        var frag = _wrapElement(_createFragment());
        frag.innerHTML = String(html);
        return frag;
    };

    Range.prototype.toString = function() {
        if (this.collapsed) return '';
        var sc = this.startContainer, so = this.startOffset;
        var ec = this.endContainer, eo = this.endOffset;
        var isSame = (sc === ec || (sc && ec && sc._nodeId !== undefined && sc._nodeId === ec._nodeId));
        if (isSame && (sc.nodeType === 3 || sc.nodeType === 4)) {
            return (sc.data || sc.nodeValue || '').substring(so, eo);
        }
        var s = '';
        if (sc.nodeType === 3 || sc.nodeType === 4) {
            s += (sc.data || sc.nodeValue || '').substring(so);
        }
        var root = this.commonAncestorContainer || sc;
        if (root) {
            function walkText(node) {
                if (!node) return;
                if (node.nodeType === 3 || node.nodeType === 4) {
                    var sameStart = (node === sc || (sc && node._nodeId !== undefined && node._nodeId === sc._nodeId));
                    var sameEnd = (node === ec || (ec && node._nodeId !== undefined && node._nodeId === ec._nodeId));
                    if (!sameStart && !sameEnd) {
                        var len = _getNodeLength(node);
                        var afterStart = _comparePoints(sc, so, node, 0) <= 0;
                        var beforeEnd = _comparePoints(node, len, ec, eo) <= 0;
                        if (afterStart && beforeEnd) {
                            s += (node.data || node.nodeValue || '');
                        }
                    }
                } else {
                    var kids = node.childNodes || node._childNodes || [];
                    for (var i = 0; i < kids.length; i++) {
                        walkText(kids[i]);
                    }
                }
            }
            var rootKids = root.childNodes || root._childNodes || [];
            for (var i = 0; i < rootKids.length; i++) {
                walkText(rootKids[i]);
            }
        }
        if ((ec.nodeType === 3 || ec.nodeType === 4) && !isSame) {
            s += (ec.data || ec.nodeValue || '').substring(0, eo);
        }
        return s;
    };

    Range.prototype.isPointInRange = function(node, offset) {
        if (arguments.length < 2) {
            throw new TypeError("Failed to execute 'isPointInRange' on 'Range': 2 arguments required, but only " + arguments.length + " present.");
        }
        if (!node || typeof node !== 'object') {
            throw new TypeError("Failed to execute 'isPointInRange' on 'Range': parameter 1 is not of type 'Node'.");
        }
        var rootA = _getRoot(this.startContainer);
        var rootB = _getRoot(node);
        if (!_isSameNode(rootA, rootB)) {
            return false;
        }
        if (node.nodeType === 10) {
            throw new DOMException("The node cannot be a doctype.", "InvalidNodeTypeError");
        }
        var numOffset = Number(offset);
        if (isNaN(numOffset) || numOffset < 0 || numOffset > _getNodeLength(node)) {
            throw new DOMException("The offset " + offset + " is not in the allowed range.", "IndexSizeError");
        }
        offset = Math.floor(numOffset);

        if (_comparePoints(node, offset, this.startContainer, this.startOffset) < 0) {
            return false;
        }
        if (_comparePoints(node, offset, this.endContainer, this.endOffset) > 0) {
            return false;
        }
        return true;
    };

    Range.prototype.comparePoint = function(node, offset) {
        if (arguments.length < 2) {
            throw new TypeError("Failed to execute 'comparePoint' on 'Range': 2 arguments required, but only " + arguments.length + " present.");
        }
        if (!node || typeof node !== 'object') {
            throw new TypeError("Failed to execute 'comparePoint' on 'Range': parameter 1 is not of type 'Node'.");
        }
        var rootA = _getRoot(this.startContainer);
        var rootB = _getRoot(node);
        if (!_isSameNode(rootA, rootB)) {
            throw new DOMException("The node and range are in different documents or subtrees.", "WrongDocumentError");
        }
        if (node.nodeType === 10) {
            throw new DOMException("The node cannot be a doctype.", "InvalidNodeTypeError");
        }
        var numOffset = Number(offset);
        if (isNaN(numOffset) || numOffset < 0 || numOffset > _getNodeLength(node)) {
            throw new DOMException("The offset " + offset + " is not in the allowed range.", "IndexSizeError");
        }
        offset = Math.floor(numOffset);

        if (_comparePoints(node, offset, this.startContainer, this.startOffset) < 0) {
            return -1;
        }
        if (_comparePoints(node, offset, this.endContainer, this.endOffset) > 0) {
            return 1;
        }
        return 0;
    };

    Range.prototype.intersectsNode = function(node) {
        if (arguments.length < 1) {
            throw new TypeError("Failed to execute 'intersectsNode' on 'Range': 1 argument required, but only 0 present.");
        }
        if (!node || typeof node !== 'object') {
            throw new TypeError("Failed to execute 'intersectsNode' on 'Range': parameter 1 is not of type 'Node'.");
        }
        var rootA = _getRoot(this.startContainer);
        var rootB = _getRoot(node);
        if (!_isSameNode(rootA, rootB)) {
            return false;
        }
        var p = node.parentNode || node._parentNode;
        if (!p) {
            return true;
        }
        var idx = _getNodeIndex(node);
        return _comparePoints(p, idx, this.endContainer, this.endOffset) < 0 &&
               _comparePoints(p, idx + 1, this.startContainer, this.startOffset) > 0;
    };

    Range.prototype.getBoundingClientRect = function() {
        var startNode = this.startContainer;
        while (startNode && startNode.nodeType !== 1) startNode = startNode.parentElement || startNode.parentNode;
        var endNode = this.endContainer;
        while (endNode && endNode.nodeType !== 1) endNode = endNode.parentElement || endNode.parentNode;

        var startRect = (startNode && typeof startNode.getBoundingClientRect === 'function') ? startNode.getBoundingClientRect() : null;
        var endRect = (endNode && typeof endNode.getBoundingClientRect === 'function') ? endNode.getBoundingClientRect() : null;

        if (startRect && endRect && startRect !== endRect) {
            var left = Math.min(startRect.left, endRect.left);
            var top = Math.min(startRect.top, endRect.top);
            var right = Math.max(startRect.right, endRect.right);
            var bottom = Math.max(startRect.bottom, endRect.bottom);
            var w = Math.max(0, right - left);
            var h = Math.max(0, bottom - top);
            return {
                x: left, y: top, left: left, top: top, right: right, bottom: bottom, width: w, height: h,
                toJSON: function() { return this; }
            };
        }
        if (startRect) return startRect;
        if (endRect) return endRect;
        return { x: 0, y: 0, top: 0, left: 0, right: 0, bottom: 0, width: 0, height: 0, toJSON: function() { return this; } };
    };

    Range.prototype.getClientRects = function() {
        var r = this.getBoundingClientRect();
        if (r && (r.width > 0 || r.height > 0)) return [r];
        return [];
    };

    Range.prototype.detach = function() {
        _unregisterLiveRange(this);
    };

    globalThis.Range = Range;

    function StaticRange(init) {
        if (!(this instanceof StaticRange)) {
            throw new TypeError("Failed to construct 'StaticRange': Please use the 'new' operator.");
        }
        if (!init || typeof init !== 'object') {
            throw new TypeError("Failed to construct 'StaticRange': 1 argument required and must be a dictionary.");
        }
        var sc = init.startContainer;
        var ec = init.endContainer;
        if (!sc || typeof sc !== 'object' || sc.nodeType === undefined) {
            throw new TypeError("Failed to construct 'StaticRange': Failed to read the 'startContainer' property from 'StaticRangeInit': Failed to convert value to 'Node'.");
        }
        if (!ec || typeof ec !== 'object' || ec.nodeType === undefined) {
            throw new TypeError("Failed to construct 'StaticRange': Failed to read the 'endContainer' property from 'StaticRangeInit': Failed to convert value to 'Node'.");
        }
        if (init.startOffset === undefined || init.endOffset === undefined) {
            throw new TypeError("Failed to construct 'StaticRange': Missing required 'startOffset' or 'endOffset'.");
        }
        var so = (Number(init.startOffset) >>> 0);
        var eo = (Number(init.endOffset) >>> 0);
        if (sc.nodeType === 10 || sc.nodeType === 2 || ec.nodeType === 10 || ec.nodeType === 2) {
            var DomEx = globalThis.DOMException || DOMException;
            throw new DomEx("Failed to construct 'StaticRange': The node provided contains an invalid node type (DocumentType or Attr).", "InvalidNodeTypeError");
        }
        this._startContainer = sc;
        this._startOffset = so;
        this._endContainer = ec;
        this._endOffset = eo;
    }
    if (globalThis.AbstractRange) {
        StaticRange.prototype = Object.create(globalThis.AbstractRange.prototype);
        StaticRange.prototype.constructor = StaticRange;
    }
    globalThis.StaticRange = StaticRange;

    function _notifyRangeNodeRemoved(parent, node, index) {
        var nodeRoot = _getRoot(node || parent);
        if (!nodeRoot || !nodeRoot._liveRanges || nodeRoot._liveRanges.size === 0) return;
        var dead = [];
        nodeRoot._liveRanges.forEach(function(item) {
            var range = (item && typeof item.deref === 'function') ? item.deref() : item;
            if (!range) {
                dead.push(item);
                return;
            }
            if (!range.startContainer || !range.endContainer) return;
            var updated = false;
            if (range.startContainer === node || _isDescendantOf(range.startContainer, node)) {
                range._startContainer = parent;
                range._startOffset = index;
                updated = true;
            } else if (range.startContainer === parent && range.startOffset > index) {
                range._startOffset--;
                updated = true;
            }
            if (range.endContainer === node || _isDescendantOf(range.endContainer, node)) {
                range._endContainer = parent;
                range._endOffset = index;
                updated = true;
            } else if (range.endContainer === parent && range.endOffset > index) {
                range._endOffset--;
                updated = true;
            }
            if (updated && range._updateState) range._updateState();
        });
        for (var i = 0; i < dead.length; i++) {
            nodeRoot._liveRanges.delete(dead[i]);
        }
    }
    globalThis._notifyRangeNodeRemoved = _notifyRangeNodeRemoved;

    function _notifyRangeSplitText(node, newNode, offset) {
        var nodeRoot = _getRoot(node);
        if (!nodeRoot || !nodeRoot._liveRanges || nodeRoot._liveRanges.size === 0) return;
        var parent = node.parentNode || node._parentNode;
        var nodeIndex = -1;
        if (parent && parent._childNodes) {
            nodeIndex = parent._childNodes.indexOf(node);
        }
        if (nodeIndex === -1 && typeof _getNodeIndex === 'function') {
            nodeIndex = _getNodeIndex(node);
        }
        var dead = [];
        nodeRoot._liveRanges.forEach(function(item) {
            var range = (item && typeof item.deref === 'function') ? item.deref() : item;
            if (!range) {
                dead.push(item);
                return;
            }
            if (!range.startContainer || !range.endContainer) return;
            var updated = false;
            if (range.startContainer === node && range.startOffset > offset) {
                range._startContainer = newNode;
                range._startOffset -= offset;
                updated = true;
            }
            if (range.endContainer === node && range.endOffset > offset) {
                range._endContainer = newNode;
                range._endOffset -= offset;
                updated = true;
            }
            if (parent && (range.startContainer === parent || (range.startContainer && parent && range.startContainer._nodeId !== undefined && range.startContainer._nodeId === parent._nodeId)) && range.startOffset === nodeIndex + 1) {
                range._startOffset++;
                updated = true;
            }
            if (parent && (range.endContainer === parent || (range.endContainer && parent && range.endContainer._nodeId !== undefined && range.endContainer._nodeId === parent._nodeId)) && range.endOffset === nodeIndex + 1) {
                range._endOffset++;
                updated = true;
            }
            if (updated && range._updateState) range._updateState();
        });
        for (var i = 0; i < dead.length; i++) {
            nodeRoot._liveRanges.delete(dead[i]);
        }
    }
    globalThis._notifyRangeSplitText = _notifyRangeSplitText;

    function _notifyRangeNormalizeMerge(node, prevLength, sibling) {
        var nodeRoot = _getRoot(node);
        if (!nodeRoot || !nodeRoot._liveRanges || nodeRoot._liveRanges.size === 0) return;
        var parent = sibling.parentNode || sibling._parentNode;
        var siblingIndex = -1;
        if (parent && parent._childNodes) {
            siblingIndex = parent._childNodes.indexOf(sibling);
        }
        if (siblingIndex === -1 && typeof _getNodeIndex === 'function') {
            siblingIndex = _getNodeIndex(sibling);
        }
        var dead = [];
        nodeRoot._liveRanges.forEach(function(item) {
            var range = (item && typeof item.deref === 'function') ? item.deref() : item;
            if (!range) {
                dead.push(item);
                return;
            }
            if (!range.startContainer || !range.endContainer) return;
            var updated = false;
            if (range.startContainer === sibling || (range.startContainer && sibling && range.startContainer._nodeId !== undefined && range.startContainer._nodeId === sibling._nodeId)) {
                range._startContainer = node;
                range._startOffset = prevLength + range.startOffset;
                updated = true;
            }
            if (range.endContainer === sibling || (range.endContainer && sibling && range.endContainer._nodeId !== undefined && range.endContainer._nodeId === sibling._nodeId)) {
                range._endContainer = node;
                range._endOffset = prevLength + range.endOffset;
                updated = true;
            }
            if (parent && (range.startContainer === parent || (range.startContainer && parent && range.startContainer._nodeId !== undefined && range.startContainer._nodeId === parent._nodeId)) && range.startOffset === siblingIndex) {
                range._startContainer = node;
                range._startOffset = prevLength;
                updated = true;
            }
            if (parent && (range.endContainer === parent || (range.endContainer && parent && range.endContainer._nodeId !== undefined && range.endContainer._nodeId === parent._nodeId)) && range.endOffset === siblingIndex) {
                range._endContainer = node;
                range._endOffset = prevLength;
                updated = true;
            }
            if (updated && range._updateState) range._updateState();
        });
        for (var i = 0; i < dead.length; i++) {
            nodeRoot._liveRanges.delete(dead[i]);
        }
    }
    globalThis._notifyRangeNormalizeMerge = _notifyRangeNormalizeMerge;

    function _isExclusiveTextNode(node) {
        if (!node) return false;
        if (node.nodeType !== 3) return false;
        if (node._isCDATA) return false;
        if (node.nodeName !== "#text") return false;
        if (typeof CDATASection !== 'undefined' && node instanceof CDATASection) return false;
        return true;
    }
    globalThis._isExclusiveTextNode = _isExclusiveTextNode;

    function _normalizeNode(root) {
        if (!root) return;
        var child = root.firstChild;
        while (child) {
            var next = child.nextSibling;
            if (_isExclusiveTextNode(child)) {
                var dataLen = (child.data !== undefined && child.data !== null) ? child.data.length : ((child.nodeValue !== undefined && child.nodeValue !== null) ? child.nodeValue.length : 0);
                if (dataLen === 0) {
                    root.removeChild(child);
                    child = next;
                    continue;
                }
                var sib = child.nextSibling;
                while (sib && _isExclusiveTextNode(sib)) {
                    var sibNext = sib.nextSibling;
                    var sibData = (sib.data !== undefined && sib.data !== null) ? sib.data : (sib.nodeValue || "");
                    var prevLen = (child.data !== undefined && child.data !== null) ? child.data.length : (child.nodeValue ? child.nodeValue.length : 0);
                    _notifyRangeNormalizeMerge(child, prevLen, sib);
                    child.data = (child.data || "") + sibData;
                    root.removeChild(sib);
                    sib = sibNext;
                }
                child = sib;
            } else {
                _normalizeNode(child);
                child = next;
            }
        }
    }
    globalThis._normalizeNode = _normalizeNode;

