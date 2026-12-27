    function _clearSubtreeWrapperCache(node) {
        if (!node) return;
        if (node._nodeId !== undefined) {
            delete _wrapperCache[node._nodeId];
        }
        var k = node.childNodes;
        if (k) {
            for (var i = 0; i < k.length; i++) {
                _clearSubtreeWrapperCache(k[i]);
            }
        }
    }

    function _scheduleFrameLoads(target) {
        if (!target) return;
        var tag = target.tagName ? target.tagName.toLowerCase() : '';
        if (tag === 'iframe' || tag === 'object') {
            // An `iframe` with no `src`/`srcdoc` still gets an about:blank
            // document and fires `load` once it is inserted; an `object`
            // without `data` does not load anything.
            var hasSrc = target.hasAttribute ? (target.hasAttribute('src') || target.hasAttribute('srcdoc') || target.hasAttribute('data')) : (target.src || target.srcdoc || target.data);
            if (tag !== 'iframe' && !hasSrc) return;
            setTimeout(function() {
                if (typeof _triggerFrameLoad === 'function') {
                    _triggerFrameLoad(target);
                } else if (typeof globalThis._triggerFrameLoad === 'function') {
                    globalThis._triggerFrameLoad(target);
                } else if (typeof target.dispatchEvent === 'function') {
                    target.dispatchEvent(new Event('load'));
                }
            }, 0);
            return;
        }
        if (target.getElementsByTagName) {
            var frames = target.getElementsByTagName('iframe');
            for (var fi = 0; fi < frames.length; fi++) {
                _scheduleFrameLoads(frames[fi]);
            }
            var objs = target.getElementsByTagName('object');
            for (var oi = 0; oi < objs.length; oi++) {
                _scheduleFrameLoads(objs[oi]);
            }
        }
    }

    function _isHostInclusiveAncestor(node, parent) {
        if (!node || !parent) return false;
        if (node === parent) return true;
        if (node._nodeId !== undefined && parent._nodeId !== undefined && node._nodeId === parent._nodeId) return true;
        var cur = parent;
        var depth = 0;
        while (cur && depth++ < 1000) {
            if (cur === node) return true;
            if (cur._nodeId !== undefined && node._nodeId !== undefined && cur._nodeId === node._nodeId) return true;
            cur = cur.parentElement || cur.parentNode || cur.host;
        }
        return false;
    }
    globalThis._isHostInclusiveAncestor = _isHostInclusiveAncestor;

    function _isNodeLike(obj) {
        if (!obj || (typeof obj !== 'object' && typeof obj !== 'function')) return false;
        if (typeof Node !== 'undefined' && obj instanceof Node) return true;
        return obj.nodeType !== undefined || obj._nodeId !== undefined;
    }
    globalThis._isNodeLike = _isNodeLike;

    function _isChildOf(parent, child) {
        if (!parent || !child) return false;
        if (child.parentNode === parent || child._parentNode === parent) return true;
        if (parent._childNodes && parent._childNodes.indexOf(child) !== -1) return true;
        if (parent.childNodes) {
            for (var i = 0; i < parent.childNodes.length; i++) {
                if (parent.childNodes[i] === child) return true;
                if (parent.childNodes[i] && child && parent.childNodes[i]._nodeId !== undefined && child._nodeId !== undefined && parent.childNodes[i]._nodeId === child._nodeId) return true;
            }
        }
        if (parent._nodeId !== undefined && child._nodeId !== undefined && typeof _getParentNode === 'function') {
            var pId = _getParentNode(child._nodeId);
            if (pId !== -1 && pId === parent._nodeId) return true;
        }
        return false;
    }
    globalThis._isChildOf = _isChildOf;

    function _ensurePreInsertionValidity(parent, node, child) {
        if (!parent || typeof parent !== 'object') throw new DOMException("Parent is not a node.", "HierarchyRequestError");
        var pNt = parent.nodeType;
        if (pNt !== 1 && pNt !== 9 && pNt !== 11) throw new DOMException("Node cannot have children.", "HierarchyRequestError");
        if (!node || typeof node !== 'object') throw new DOMException("Invalid child node.", "HierarchyRequestError");
        var cNt = node.nodeType;
        if (cNt === undefined && node._nodeId !== undefined && typeof _getNodeType === 'function') {
            cNt = _getNodeType(node._nodeId);
        }
        if (_isHostInclusiveAncestor(node, parent)) throw new DOMException("New child is an ancestor of parent.", "HierarchyRequestError");
        if (cNt === 11) {
            var fKids = node.childNodes || node._childNodes || [];
            for (var i = 0; i < fKids.length; i++) {
                if (_isHostInclusiveAncestor(fKids[i], parent)) throw new DOMException("Fragment child is an ancestor of parent.", "HierarchyRequestError");
            }
        }
        if (child !== null && child !== undefined) {
            if (!_isChildOf(parent, child)) {
                throw new DOMException("The node before which the new node is to be inserted is not a child of this node.", "NotFoundError");
            }
        }
        if (cNt !== 1 && cNt !== 3 && cNt !== 4 && cNt !== 7 && cNt !== 8 && cNt !== 10 && cNt !== 11) {
            throw new DOMException("Invalid child node type.", "HierarchyRequestError");
        }
        if ((cNt === 3 || cNt === 4) && pNt === 9) throw new DOMException("Text nodes cannot be children of a Document.", "HierarchyRequestError");
        if (cNt === 10 && pNt !== 9) throw new DOMException("DocumentType cannot be child of non-Document.", "HierarchyRequestError");
        if (pNt === 9) {
            var docKids = parent.childNodes ? Array.prototype.slice.call(parent.childNodes) : (parent._childNodes ? Array.prototype.slice.call(parent._childNodes) : []);
            var hasDocElement = false, hasDocType = false;
            for (var di = 0; di < docKids.length; di++) {
                var dk = docKids[di];
                if (dk.nodeType === 1) hasDocElement = true;
                if (dk.nodeType === 10) hasDocType = true;
            }
            if (cNt === 11) {
                var elemCount = 0, hasText = false;
                var fc = node.childNodes || node._childNodes || [];
                for (var j = 0; j < fc.length; j++) {
                    if (fc[j].nodeType === 1) elemCount++;
                    if (fc[j].nodeType === 3 || fc[j].nodeType === 4) hasText = true;
                }
                if (hasText || elemCount > 1) throw new DOMException("Invalid DocumentFragment for Document.", "HierarchyRequestError");
                if (elemCount === 1) {
                    if (hasDocElement || (child && child.nodeType === 10)) {
                        throw new DOMException("Document cannot have more than one element.", "HierarchyRequestError");
                    }
                    if (child) {
                        var foundC = false;
                        for (var k = 0; k < docKids.length; k++) {
                            if (docKids[k] === child || (docKids[k]._nodeId !== undefined && child._nodeId !== undefined && docKids[k]._nodeId === child._nodeId)) foundC = true;
                            else if (foundC && docKids[k].nodeType === 10) throw new DOMException("Element cannot precede doctype.", "HierarchyRequestError");
                        }
                    }
                }
            } else if (cNt === 1) {
                if (hasDocElement || (child && child.nodeType === 10)) {
                    throw new DOMException("Document cannot have more than one element.", "HierarchyRequestError");
                }
                if (child) {
                    var foundC2 = false;
                    for (var k = 0; k < docKids.length; k++) {
                        if (docKids[k] === child || (docKids[k]._nodeId !== undefined && child._nodeId !== undefined && docKids[k]._nodeId === child._nodeId)) foundC2 = true;
                        else if (foundC2 && docKids[k].nodeType === 10) throw new DOMException("Element cannot precede doctype.", "HierarchyRequestError");
                    }
                }
            } else if (cNt === 10) {
                if (hasDocType) throw new DOMException("Document cannot have more than one doctype.", "HierarchyRequestError");
                if (child) {
                    for (var k = 0; k < docKids.length; k++) {
                        if (docKids[k] === child || (docKids[k]._nodeId !== undefined && child._nodeId !== undefined && docKids[k]._nodeId === child._nodeId)) break;
                        if (docKids[k].nodeType === 1) throw new DOMException("Doctype cannot follow element.", "HierarchyRequestError");
                    }
                } else if (hasDocElement) {
                    throw new DOMException("Doctype cannot follow element.", "HierarchyRequestError");
                }
            }
        }
    }
    globalThis._ensurePreInsertionValidity = _ensurePreInsertionValidity;

    function _defaultAppendChild(node, child) {
        if (!_isNodeLike(child)) throw new TypeError("Failed to execute 'appendChild' on 'Node': parameter 1 is not of type 'Node'.");
        if (!node) return child;
        _ensurePreInsertionValidity(node, child, null);
        var hasId = typeof child === 'object' && child !== null && child._nodeId !== undefined;
        var childId = hasId ? child._nodeId : child;
        var childObj = hasId ? _wrapElement(childId) : child;
        var isFrag = childObj && childObj.nodeType === 11;
        var fragChildren = isFrag ? (childObj.childNodes ? Array.prototype.slice.call(childObj.childNodes) : (childObj._childNodes ? Array.prototype.slice.call(childObj._childNodes) : [])) : null;
        var insertList = isFrag && fragChildren ? fragChildren : [childObj];
        for (var k = 0; k < insertList.length; k++) {
            var item = insertList[k];
            if (item && typeof item === 'object') {
                if (item.parentNode && item.parentNode !== childObj && item.parentNode.removeChild) {
                    try { item.parentNode.removeChild(item); } catch(e) {}
                }
                item._parentNode = node;
                item.parentNode = node;
                var owner = (node.nodeType === 9) ? node : (node.ownerDocument || (typeof document !== 'undefined' ? document : null));
                if (owner && item.ownerDocument !== owner) {
                    if (typeof _adoptSubtree === 'function') _adoptSubtree(item, owner);
                    else { item.ownerDocument = owner; item._ownerDocument = owner; }
                }
            }
        }
        if (node._nodeId === undefined) {
            if (!node._childNodes) node._childNodes = [];
            for (var k = 0; k < insertList.length; k++) {
                node._childNodes.push(insertList[k]);
                if (node.nodeType === 9) {
                    if (insertList[k].nodeType === 1) {
                        if (!node._documentElement) node._documentElement = insertList[k];
                        try { delete node.documentElement; } catch(e) {}
                    }
                    if (insertList[k].nodeType === 10) {
                        if (!node._doctype) node._doctype = insertList[k];
                        try { delete node.doctype; } catch(e) {}
                    }
                }
            }
            if (isFrag && childObj._childNodes) childObj._childNodes = [];
            return child;
        }
        if (hasId) {
            _appendChild(node._nodeId, childId);
        } else if (node._childNodes) {
            for (var k = 0; k < insertList.length; k++) node._childNodes.push(insertList[k]);
        }
        if (isFrag && fragChildren) {
            for (var i = 0; i < fragChildren.length; i++) {
                var fc = fragChildren[i];
                if (fc && fc.isConnected) {
                    if (typeof globalThis !== 'undefined' && globalThis._upgradeTree) {
                        globalThis._upgradeTree(fc, null, null);
                    }
                    _invokeConnectedCallback(fc);
                    _scheduleFrameLoads(fc);
                }
            }
        } else if (childObj && childObj.isConnected) {
            if (typeof globalThis !== 'undefined' && globalThis._upgradeTree) {
                globalThis._upgradeTree(childObj, null, null);
            }
            _invokeConnectedCallback(childObj);
            _scheduleFrameLoads(childObj);
        }
        if (node && node._sheet) {
            node._sheet._hasManualRules = false;
        }
        if (typeof globalThis !== 'undefined' && globalThis._reportDOMMutation) {
            globalThis._reportDOMMutation({
                type: 'childList',
                target: node,
                addedNodes: isFrag && fragChildren ? fragChildren : [childObj],
                removedNodes: []
            });
        }
        return child;
    }

    function _defaultRemoveChild(node, child) {
        if (!child || typeof child !== 'object' || (child.nodeType === undefined && child._nodeId === undefined)) {
            throw new TypeError("Failed to execute 'removeChild' on 'Node': parameter 1 is not of type 'Node'.");
        }
        if (!node || typeof node !== 'object') {
            throw new DOMException("Node cannot have children.", "NotFoundError");
        }
        var isChild = false;
        var hasId = child._nodeId !== undefined;
        var childId = hasId ? child._nodeId : child;
        var childObj = hasId ? _wrapElement(childId) : child;
        if (node._nodeId !== undefined && hasId && typeof _getParentNode === 'function') {
            var pId = _getParentNode(childId);
            if (pId !== -1 && pId === node._nodeId) isChild = true;
        }
        if (!isChild && node._childNodes && node._childNodes.indexOf(child) !== -1) isChild = true;
        if (!isChild && (child.parentNode === node || child._parentNode === node)) isChild = true;
        if (!isChild) {
            throw new DOMException("The node to be removed is not a child of this node.", "NotFoundError");
        }
        var removeIdx = -1;
        if (node._childNodes) {
            removeIdx = node._childNodes.indexOf(child);
        }
        var nodeRoot = (typeof _getRoot === 'function') ? _getRoot(node) : null;
        var hasActiveRanges = !!(nodeRoot && nodeRoot._liveRanges && nodeRoot._liveRanges.size > 0);
        if (removeIdx === -1 && hasActiveRanges && typeof _getNodeIndex === 'function') {
            removeIdx = _getNodeIndex(child);
        }
        if (typeof globalThis !== 'undefined' && typeof globalThis._notifyNodeIteratorsPreRemove === 'function') {
            globalThis._notifyNodeIteratorsPreRemove(childObj || child);
        }
        child._parentNode = null;
        child.parentNode = null;
        if (hasId && typeof _removeChild === 'function') {
            try { _removeChild(node._nodeId !== undefined ? node._nodeId : 0, childId); } catch(e) {}
        }
        if (node._childNodes && removeIdx !== -1) {
            node._childNodes.splice(removeIdx, 1);
        }
        if (node._nodeId === undefined && node.nodeType === 9) {
            if (node._documentElement === child || node.documentElement === child) {
                node._documentElement = null;
                try { delete node.documentElement; } catch(e) {}
            }
            if (node._doctype === child || node.doctype === child) {
                node._doctype = null;
                try { delete node.doctype; } catch(e) {}
            }
        }
        if (removeIdx !== -1 && typeof globalThis !== 'undefined' && typeof globalThis._notifyRangeNodeRemoved === 'function') {
            globalThis._notifyRangeNodeRemoved(node, child, removeIdx);
        }
        _cleanupRemovedSubtreeState(childObj || child);
        if (typeof document !== 'undefined' && document.activeElement) {
            var activeAfterRm = document.activeElement;
            if (activeAfterRm === (childObj || child) || ((childObj || child).contains && (childObj || child).contains(activeAfterRm))) {
                if (globalThis._setFocusState && activeAfterRm._nodeId !== undefined) {
                    try { globalThis._setFocusState(activeAfterRm._nodeId, false); } catch(e) {}
                }
                document.activeElement = document.body || document.documentElement || null;
            }
        }
        if (childObj) _invokeDisconnectedCallback(childObj);
        _scheduleSlotChangeForContainer(node);
        if (node && node._sheet) {
            node._sheet._hasManualRules = false;
        }
        if (typeof globalThis !== 'undefined' && globalThis._reportDOMMutation) {
            globalThis._reportDOMMutation({
                type: 'childList',
                target: node,
                addedNodes: [],
                removedNodes: [childObj || child]
            });
        }
        return child;
    }

    function _defaultInsertBefore(node, newChild, refChild) {
        if (arguments.length < 3) throw new TypeError("Failed to execute 'insertBefore' on 'Node': 2 arguments required, but only " + (arguments.length - 1) + " present.");
        if (!_isNodeLike(newChild)) throw new TypeError("Failed to execute 'insertBefore' on 'Node': parameter 1 is not of type 'Node'.");
        if (refChild !== null && refChild !== undefined && !_isNodeLike(refChild)) throw new TypeError("Failed to execute 'insertBefore' on 'Node': parameter 2 is not of type 'Node'.");
        if (!node) return newChild;
        _ensurePreInsertionValidity(node, newChild, refChild);
        if (newChild === refChild || (newChild && refChild && newChild._nodeId !== undefined && newChild._nodeId === refChild._nodeId)) return newChild;
        var hasId = typeof newChild === 'object' && newChild !== null && newChild._nodeId !== undefined;
        var childId = hasId ? newChild._nodeId : newChild;
        var refId = (typeof refChild === 'object' && refChild !== null && refChild._nodeId !== undefined) ? refChild._nodeId : refChild;
        var newObj = hasId ? _wrapElement(childId) : newChild;
        var isFrag = newObj && newObj.nodeType === 11;
        var fragChildren = isFrag ? (newObj.childNodes ? Array.prototype.slice.call(newObj.childNodes) : (newObj._childNodes ? Array.prototype.slice.call(newObj._childNodes) : [])) : null;
        var insertList = isFrag && fragChildren ? fragChildren : [newObj];
        for (var k = 0; k < insertList.length; k++) {
            var item = insertList[k];
            if (item && typeof item === 'object') {
                if (item.parentNode && item.parentNode !== newObj && item.parentNode.removeChild) {
                    try { item.parentNode.removeChild(item); } catch(e) {}
                }
                item._parentNode = node; item.parentNode = node;
                var owner = (node.nodeType === 9) ? node : (node.ownerDocument || (typeof document !== 'undefined' ? document : null));
                if (owner && item.ownerDocument !== owner) {
                    if (typeof _adoptSubtree === 'function') _adoptSubtree(item, owner);
                    else { item.ownerDocument = owner; item._ownerDocument = owner; }
                }
            }
        }
        if (node._nodeId === undefined) {
            if (!node._childNodes) node._childNodes = [];
            var refIdx = refChild ? node._childNodes.indexOf(refChild) : -1;
            if (refIdx === -1) {
                for (var k = 0; k < insertList.length; k++) {
                    node._childNodes.push(insertList[k]);
                    if (node.nodeType === 9) {
                        if (insertList[k].nodeType === 1) {
                            if (!node._documentElement) node._documentElement = insertList[k];
                            try { delete node.documentElement; } catch(e) {}
                        }
                        if (insertList[k].nodeType === 10) {
                            if (!node._doctype) node._doctype = insertList[k];
                            try { delete node.doctype; } catch(e) {}
                        }
                    }
                }
            } else {
                for (var k = 0; k < insertList.length; k++) {
                    node._childNodes.splice(refIdx + k, 0, insertList[k]);
                    if (node.nodeType === 9) {
                        if (insertList[k].nodeType === 1) {
                            if (!node._documentElement) node._documentElement = insertList[k];
                            try { delete node.documentElement; } catch(e) {}
                        }
                        if (insertList[k].nodeType === 10) {
                            if (!node._doctype) node._doctype = insertList[k];
                            try { delete node.doctype; } catch(e) {}
                        }
                    }
                }
            }
            if (isFrag && newObj._childNodes) newObj._childNodes = [];
            return newChild;
        }
        _insertBefore(node._nodeId, childId, (refId === undefined || refId === null) ? 0 : refId);
        var refObj = (refId && refId !== 0) ? _wrapElement(refId) : null;
        if (isFrag && fragChildren) {
            for (var i = 0; i < fragChildren.length; i++) {
                var fc = fragChildren[i];
                if (fc && fc.isConnected) {
                    if (typeof globalThis !== 'undefined' && globalThis._upgradeTree) globalThis._upgradeTree(fc, null, null);
                    _invokeConnectedCallback(fc);
                }
            }
        } else if (newObj && newObj.isConnected) {
            if (typeof globalThis !== 'undefined' && globalThis._upgradeTree) globalThis._upgradeTree(newObj, null, null);
            _invokeConnectedCallback(newObj);
        }
        _scheduleSlotChangeForContainer(node);
        if (node && node._sheet) {
            node._sheet._hasManualRules = false;
        }
        if (typeof globalThis !== 'undefined' && globalThis._reportDOMMutation) {
            globalThis._reportDOMMutation({
                type: 'childList',
                target: node,
                addedNodes: isFrag && fragChildren ? fragChildren : [newObj],
                removedNodes: [],
                nextSibling: refObj
            });
        }
        return newChild;
    }

    function _defaultReplaceChild(node, newChild, oldChild) {
        if (arguments.length < 3) throw new TypeError("Failed to execute 'replaceChild' on 'Node': 2 arguments required, but only " + (arguments.length - 1) + " present.");
        if (!_isNodeLike(newChild)) throw new TypeError("Failed to execute 'replaceChild' on 'Node': parameter 1 is not of type 'Node'.");
        if (!_isNodeLike(oldChild)) throw new TypeError("Failed to execute 'replaceChild' on 'Node': parameter 2 is not of type 'Node'.");
        if (!node || typeof node !== 'object') throw new DOMException("Parent is not a node.", "HierarchyRequestError");
        var pNt = node.nodeType;
        if (pNt !== 1 && pNt !== 9 && pNt !== 11) throw new DOMException("Node cannot have children.", "HierarchyRequestError");
        var cNt = newChild.nodeType;
        if (cNt === undefined && newChild._nodeId !== undefined && typeof _getNodeType === 'function') {
            cNt = _getNodeType(newChild._nodeId);
        }
        if (_isHostInclusiveAncestor(newChild, node)) throw new DOMException("New child is an ancestor of parent.", "HierarchyRequestError");
        if (cNt === 11) {
            var fKids = newChild.childNodes || newChild._childNodes || [];
            for (var i = 0; i < fKids.length; i++) {
                if (_isHostInclusiveAncestor(fKids[i], node)) throw new DOMException("Fragment child is an ancestor of parent.", "HierarchyRequestError");
            }
        }
        if (!_isChildOf(node, oldChild)) throw new DOMException("The node to be replaced is not a child of this node.", "NotFoundError");
        if (cNt !== 1 && cNt !== 3 && cNt !== 4 && cNt !== 7 && cNt !== 8 && cNt !== 10 && cNt !== 11) {
            throw new DOMException("Invalid child node type.", "HierarchyRequestError");
        }
        if ((cNt === 3 || cNt === 4) && pNt === 9) throw new DOMException("Text nodes cannot be children of a Document.", "HierarchyRequestError");
        if (cNt === 10 && pNt !== 9) throw new DOMException("DocumentType cannot be child of non-Document.", "HierarchyRequestError");
        if (pNt === 9) {
            var docKids = node.childNodes ? Array.prototype.slice.call(node.childNodes) : (node._childNodes ? Array.prototype.slice.call(node._childNodes) : []);
            var hasOtherElement = false, hasOtherDoctype = false;
            for (var di = 0; di < docKids.length; di++) {
                if (docKids[di] !== oldChild && docKids[di] !== newChild) {
                    if (docKids[di].nodeType === 1) hasOtherElement = true;
                    if (docKids[di].nodeType === 10) hasOtherDoctype = true;
                }
            }
            if (cNt === 11) {
                var elemCount = 0, hasText = false;
                var fc = newChild.childNodes || newChild._childNodes || [];
                for (var j = 0; j < fc.length; j++) {
                    if (fc[j].nodeType === 1) elemCount++;
                    if (fc[j].nodeType === 3 || fc[j].nodeType === 4) hasText = true;
                }
                if (hasText || elemCount > 1) throw new DOMException("Invalid DocumentFragment for Document.", "HierarchyRequestError");
                if (elemCount === 1) {
                    if (hasOtherElement) throw new DOMException("Document cannot have more than one element.", "HierarchyRequestError");
                    var foundOld = false;
                    for (var k = 0; k < docKids.length; k++) {
                        if (docKids[k] === oldChild || (docKids[k]._nodeId !== undefined && oldChild._nodeId !== undefined && docKids[k]._nodeId === oldChild._nodeId)) foundOld = true;
                        else if (foundOld && docKids[k].nodeType === 10) throw new DOMException("Element cannot precede doctype.", "HierarchyRequestError");
                    }
                }
            } else if (cNt === 1) {
                if (hasOtherElement) throw new DOMException("Document cannot have more than one element.", "HierarchyRequestError");
                var foundOld2 = false;
                for (var k = 0; k < docKids.length; k++) {
                    if (docKids[k] === oldChild || (docKids[k]._nodeId !== undefined && oldChild._nodeId !== undefined && docKids[k]._nodeId === oldChild._nodeId)) foundOld2 = true;
                    else if (foundOld2 && docKids[k].nodeType === 10) throw new DOMException("Element cannot precede doctype.", "HierarchyRequestError");
                }
            } else if (cNt === 10) {
                if (hasOtherDoctype) throw new DOMException("Document cannot have more than one doctype.", "HierarchyRequestError");
                for (var k = 0; k < docKids.length; k++) {
                    if (docKids[k] === oldChild || (docKids[k]._nodeId !== undefined && oldChild._nodeId !== undefined && docKids[k]._nodeId === oldChild._nodeId)) break;
                    if (docKids[k].nodeType === 1) throw new DOMException("Doctype cannot follow element.", "HierarchyRequestError");
                }
            }
        }
        if (newChild === oldChild) return oldChild;
        var hasNewId = typeof newChild === 'object' && newChild !== null && newChild._nodeId !== undefined;
        var hasOldId = typeof oldChild === 'object' && oldChild !== null && oldChild._nodeId !== undefined;
        var newId = hasNewId ? newChild._nodeId : newChild;
        var oldId = hasOldId ? oldChild._nodeId : oldChild;
        var oldObj = hasOldId ? _wrapElement(oldId) : oldChild;
        var newObj = hasNewId ? _wrapElement(newId) : newChild;
        var isFrag = newObj && newObj.nodeType === 11;
        var fragChildren = isFrag ? (newObj.childNodes ? Array.prototype.slice.call(newObj.childNodes) : (newObj._childNodes ? Array.prototype.slice.call(newObj._childNodes) : [])) : null;
        var insertList = isFrag && fragChildren ? fragChildren : [newObj];
        for (var k = 0; k < insertList.length; k++) {
            var item = insertList[k];
            if (item && typeof item === 'object') {
                if (item.parentNode && item.parentNode !== newObj && item.parentNode.removeChild) {
                    try { item.parentNode.removeChild(item); } catch(e) {}
                }
                item._parentNode = node; item.parentNode = node;
                var owner = (node.nodeType === 9) ? node : (node.ownerDocument || (typeof document !== 'undefined' ? document : null));
                if (owner) { item.ownerDocument = owner; item._ownerDocument = owner; }
            }
        }
        if (node._nodeId === undefined) {
            if (!node._childNodes) node._childNodes = [];
            var idx = node._childNodes.indexOf(oldChild);
            if (idx !== -1) {
                node._childNodes.splice(idx, 1);
                for (var k = 0; k < insertList.length; k++) {
                    node._childNodes.splice(idx + k, 0, insertList[k]);
                }
            } else {
                for (var k = 0; k < insertList.length; k++) node._childNodes.push(insertList[k]);
            }
            if (node.nodeType === 9) {
                if (node._documentElement === oldChild || node.documentElement === oldChild) {
                    node._documentElement = (newObj.nodeType === 1) ? newObj : null;
                    try { delete node.documentElement; } catch(e) {}
                }
                if (node._doctype === oldChild || node.doctype === oldChild) {
                    node._doctype = (newObj.nodeType === 10) ? newObj : null;
                    try { delete node.doctype; } catch(e) {}
                }
            }
            oldChild.parentNode = null; oldChild._parentNode = null;
            if (isFrag && newObj._childNodes) newObj._childNodes = [];
            return oldChild;
        }
        _replaceChild(node._nodeId, newId, oldId);
        if (oldChild) { oldChild.parentNode = null; oldChild._parentNode = null; }
        if (oldObj) _invokeDisconnectedCallback(oldObj);
        if (isFrag && fragChildren) {
            for (var i = 0; i < fragChildren.length; i++) {
                var fc = fragChildren[i];
                if (fc && fc.isConnected) {
                    if (typeof globalThis !== 'undefined' && globalThis._upgradeTree) globalThis._upgradeTree(fc, null, null);
                    _invokeConnectedCallback(fc);
                }
            }
        } else if (newObj && newObj.isConnected) {
            if (typeof globalThis !== 'undefined' && globalThis._upgradeTree) globalThis._upgradeTree(newObj, null, null);
            _invokeConnectedCallback(newObj);
        }
        _scheduleSlotChangeForContainer(node);
        if (node && node._sheet) {
            node._sheet._hasManualRules = false;
        }
        if (typeof globalThis !== 'undefined' && globalThis._reportDOMMutation) {
            globalThis._reportDOMMutation({
                type: 'childList',
                target: node,
                addedNodes: isFrag && fragChildren ? fragChildren : [newObj],
                removedNodes: [oldObj || oldChild]
            });
        }
        return oldChild;
    }

    function _defaultGetTextContent(node) {
        if (!node || typeof node !== 'object') return null;
        var nt = node.nodeType;
        if (nt === undefined && node._nodeId !== undefined && typeof _getNodeType === 'function') nt = _getNodeType(node._nodeId);
        if (nt === 9 || nt === 10) return null;
        if (nt === 3 || nt === 4 || nt === 7 || nt === 8) {
            if (node.data !== undefined && node.data !== null) return node.data;
            if (node._data !== undefined && node._data !== null) return node._data;
            if (node._nodeValue !== undefined && node._nodeValue !== null) return node._nodeValue;
            if (node._nodeId !== undefined && typeof _getNodeValue === 'function') {
                var v = _getNodeValue(node._nodeId);
                if (v !== null && v !== undefined) return v;
            }
            return "";
        }
        if (nt === 2) return (node.value !== undefined && node.value !== null) ? node.value : "";
        if (nt === 1 || nt === 11) {
            if (node.tagName && node.tagName.toLowerCase() === 'template') return "";
            var kids = node.childNodes || node._childNodes;
            if (kids && kids.length > 0) {
                var out = "";
                for (var i = 0; i < kids.length; i++) {
                    var k = kids[i];
                    if (!k) continue;
                    var knt = k.nodeType !== undefined ? k.nodeType : (k._nodeId !== undefined && typeof _getNodeType === 'function' ? _getNodeType(k._nodeId) : undefined);
                    if (knt === 3 || knt === 4) {
                        if (k.data !== undefined && k.data !== null) out += k.data;
                        else if (k._data !== undefined && k._data !== null) out += k._data;
                        else if (k._nodeValue !== undefined && k._nodeValue !== null) out += k._nodeValue;
                        else if (k._nodeId !== undefined && typeof _getNodeValue === 'function') {
                            var kv = _getNodeValue(k._nodeId);
                            if (kv !== null && kv !== undefined) out += kv;
                        }
                    } else if (knt === 1) {
                        out += _defaultGetTextContent(k);
                    }
                }
                return out;
            }
            if (node._nodeId !== undefined && typeof _getTextContent === 'function') {
                var txt = _getTextContent(node._nodeId);
                return (txt !== null && txt !== undefined) ? txt : "";
            }
            return "";
        }
        return null;
    }

    function _defaultSetTextContent(node, val) {
        if (!node || typeof node !== 'object') return;
        var nt = node.nodeType;
        if (nt === undefined && node._nodeId !== undefined && typeof _getNodeType === 'function') nt = _getNodeType(node._nodeId);
        if (nt === 9 || nt === 10) return;
        if (nt === 3 || nt === 4 || nt === 7 || nt === 8) {
            var strVal = (val === null || val === undefined) ? "" : String(val);
            var oldVal = _defaultGetTextContent(node);
            node.data = strVal; node._data = strVal; node._nodeValue = strVal;
            var setNodeValFn = (typeof _setNodeValue === 'function') ? _setNodeValue : (typeof globalThis !== 'undefined' ? globalThis._setNodeValue : null);
            if (node._nodeId !== undefined && typeof setNodeValFn === 'function') setNodeValFn(node._nodeId, strVal);
            if (node && node._sheet) {
            node._sheet._hasManualRules = false;
        }
        if (typeof globalThis !== 'undefined' && globalThis._reportDOMMutation) {
                globalThis._reportDOMMutation({ type: 'characterData', target: node, oldValue: oldVal });
            }
            return;
        }
        if (nt === 2) {
            node.value = (val === null || val === undefined) ? "" : String(val);
            return;
        }
        if (nt === 1 || nt === 11) {
            var strVal = (val === null || val === undefined) ? "" : String(val);
            var oldKids = node.childNodes ? Array.prototype.slice.call(node.childNodes) : (node._childNodes ? Array.prototype.slice.call(node._childNodes) : []);
            for (var i = 0; i < oldKids.length; i++) {
                var k = oldKids[i];
                if (k) {
                    k.parentNode = null; k._parentNode = null;
                    _invokeDisconnectedCallback(k); _clearSubtreeWrapperCache(k);
                }
            }
            if (node._childNodes) node._childNodes = [];
            var setTextFn = (typeof _setTextContent === 'function') ? _setTextContent : (typeof globalThis !== 'undefined' ? globalThis._setTextContent : null);
            if (node._nodeId !== undefined && typeof setTextFn === 'function') setTextFn(node._nodeId, strVal);
            if (strVal !== "" && node._nodeId === undefined) {
                var textNode = (typeof document !== 'undefined' && document.createTextNode)
                    ? document.createTextNode(strVal)
                    : { nodeType: 3, data: strVal, nodeValue: strVal, textContent: strVal, parentNode: node, _parentNode: node };
                textNode.parentNode = node; textNode._parentNode = node;
                if (!node._childNodes) node._childNodes = [];
                node._childNodes.push(textNode);
            }
            if (node && node._sheet) {
            node._sheet._hasManualRules = false;
        }
        if (typeof globalThis !== 'undefined' && globalThis._reportDOMMutation) {
                globalThis._reportDOMMutation({
                    type: 'childList',
                    target: node,
                    addedNodes: (strVal !== "" && node.firstChild) ? [node.firstChild] : [],
                    removedNodes: oldKids
                });
            }
            return;
        }
    }

    globalThis._defaultAppendChild = _defaultAppendChild; globalThis._defaultRemoveChild = _defaultRemoveChild;
    globalThis._defaultInsertBefore = _defaultInsertBefore; globalThis._defaultReplaceChild = _defaultReplaceChild;
    globalThis._defaultGetTextContent = _defaultGetTextContent; globalThis._defaultSetTextContent = _defaultSetTextContent;
    function _cleanupRemovedSubtreeState(root) {
        if (!root || typeof root !== 'object') return;
        if (globalThis._pointerCaptures && typeof globalThis._releasePointerCapture === 'function') {
            var caps = [];
            globalThis._pointerCaptures.forEach(function(el, pid) {
                if (el === root || (root.contains && root.contains(el))) caps.push([el, pid]);
            });
            for (var i = 0; i < caps.length; i++) {
                try { globalThis._releasePointerCapture(caps[i][0], caps[i][1]); } catch(e) {}
            }
        }
        if (root.nodeType === 1 && root.tagName && root.tagName.toLowerCase() === 'dialog' && root.hasAttribute && root.hasAttribute('data-mango-modal')) {
            try { root.removeAttribute('data-mango-modal'); } catch(e) {}
            try { root.removeAttribute('open'); } catch(e) {}
        }
        if (root.querySelectorAll && root.nodeType === 1) {
            try {
                var dlgs = root.querySelectorAll('dialog[data-mango-modal]');
                for (var j = 0; j < dlgs.length; j++) {
                    dlgs[j].removeAttribute('data-mango-modal');
                    dlgs[j].removeAttribute('open');
                }
            } catch(e) {}
        }
    }

    var _pendingSlotChanges = [];
    var _slotChangeFlushScheduled = false;
    function _flushSlotChanges() {
        _slotChangeFlushScheduled = false;
        var list = _pendingSlotChanges.slice();
        _pendingSlotChanges.length = 0;
        for (var i = 0; i < list.length; i++) {
            var s = list[i];
            if (!s || typeof s.dispatchEvent !== 'function') continue;
            try {
                var ev = new Event('slotchange', { bubbles: true, cancelable: false });
                ev._isTrusted = true;
                s.dispatchEvent(ev);
            } catch(e) {}
        }
    }
    function _queueSlotChange(slot) {
        if (!slot) return;
        if (_pendingSlotChanges.indexOf(slot) === -1) {
            _pendingSlotChanges.push(slot);
        }
        if (!_slotChangeFlushScheduled && typeof queueMicrotask === 'function') {
            _slotChangeFlushScheduled = true;
            queueMicrotask(_flushSlotChanges);
        }
    }
    function _scheduleSlotChangeForContainer(container, movedNode) {
        if (movedNode && movedNode.nodeType === 1 && movedNode.tagName && movedNode.tagName.toLowerCase() === 'slot') {
            _queueSlotChange(movedNode);
        }
        if (!container || typeof container !== 'object') return;
        var sr = container._shadowRootInstance || container.shadowRoot;
        if (sr && sr.querySelectorAll) {
            try {
                var slots = sr.querySelectorAll('slot');
                for (var i = 0; i < slots.length; i++) _queueSlotChange(slots[i]);
            } catch(e) {}
        }
        var cur = container;
        while (cur && cur.nodeType === 1) {
            if (cur.tagName && cur.tagName.toLowerCase() === 'slot') {
                _queueSlotChange(cur);
            }
            cur = cur.parentNode || cur._parentNode;
        }
    }

    function _isFocusableInTree(el) {
        if (!el || !el.isConnected) return false;
        var cur = el;
        while (cur && cur.nodeType === 1) {
            if (cur.inert || cur.hidden || (cur.hasAttribute && (cur.hasAttribute('inert') || cur.hasAttribute('hidden') || cur.hasAttribute('disabled')))) return false;
            if (cur.disabled) return false;
            if (cur.style && (cur.style.display === 'none' || cur.style.visibility === 'hidden')) return false;
            if (typeof window !== 'undefined' && typeof window.getComputedStyle === 'function') {
                try {
                    var cs = window.getComputedStyle(cur);
                    if (cs && (cs.display === 'none' || cs.visibility === 'hidden')) return false;
                } catch(e) {}
            }
            cur = cur.parentNode || cur._parentNode || cur.host;
        }
        return true;
    }

    function _moveBefore(node, child) {
        if (arguments.length < 2) {
            throw new TypeError("Failed to execute 'moveBefore': 2 arguments required, but only " + arguments.length + " present.");
        }
        if (!_isNodeLike(node)) {
            throw new TypeError("Failed to execute 'moveBefore': parameter 1 is not of type 'Node'.");
        }
        if (child !== null && child !== undefined && !_isNodeLike(child)) {
            throw new TypeError("Failed to execute 'moveBefore': parameter 2 is not of type 'Node'.");
        }
        if (child === undefined) child = null;

        var parent = this;
        var pNt = parent.nodeType;
        if (pNt !== 1 && pNt !== 9 && pNt !== 11) {
            throw new DOMException("Parent is not a Document, DocumentFragment, or Element node.", "HierarchyRequestError");
        }

        var cNt = node.nodeType;
        if (cNt === undefined && node._nodeId !== undefined && typeof _getNodeType === 'function') {
            cNt = _getNodeType(node._nodeId);
        }
        if (cNt !== 1 && cNt !== 3 && cNt !== 4 && cNt !== 7 && cNt !== 8) {
            throw new DOMException("The node to be moved is not an Element or CharacterData.", "HierarchyRequestError");
        }

        var parentRoot = (typeof parent.getRootNode === 'function') ? parent.getRootNode({ composed: true }) : parent;
        var nodeRoot = (typeof node.getRootNode === 'function') ? node.getRootNode({ composed: true }) : node;
        if (parentRoot !== nodeRoot) {
            throw new DOMException("The new parent and the node to be moved must share the same root node.", "HierarchyRequestError");
        }

        if (_isHostInclusiveAncestor(node, parent)) {
            throw new DOMException("The new child element contains the parent.", "HierarchyRequestError");
        }

        if (child !== null && !_isChildOf(parent, child)) {
            throw new DOMException("The node before which the new node is to be inserted is not a child of this node.", "NotFoundError");
        }

        if (pNt === 9) {
            if (cNt === 1 && parent.documentElement && parent.documentElement !== node) {
                throw new DOMException("Document cannot have more than one element.", "HierarchyRequestError");
            }
            if (cNt === 3 || cNt === 4) {
                throw new DOMException("Text nodes cannot be children of a Document.", "HierarchyRequestError");
            }
        }

        var oldParent = node.parentNode || node._parentNode || null;
        if (child === node) {
            return;
        }
        if (oldParent === parent && ((child === null && !node.nextSibling) || (child !== null && node.nextSibling === child))) {
            return;
        }

        var oldIdx = (oldParent && typeof _getNodeIndex === 'function') ? _getNodeIndex(node) : -1;
        var wasConnected = Boolean(node.isConnected);
        var preservedAnimations = node._animations;
        var preservedTransitions = node._activeTransitions;
        var preservedPseudo = node._pseudoActiveTransitions;

        if (typeof globalThis !== 'undefined' && typeof globalThis._notifyNodeIteratorsPreRemove === 'function') {
            globalThis._notifyNodeIteratorsPreRemove(node);
        }
        if (oldParent && oldIdx !== -1 && typeof globalThis !== 'undefined' && typeof globalThis._notifyRangeNodeRemoved === 'function') {
            globalThis._notifyRangeNodeRemoved(oldParent, node, oldIdx);
        }

        node._parentNode = parent;
        node.parentNode = parent;
        var owner = (pNt === 9) ? parent : (parent.ownerDocument || (typeof document !== 'undefined' ? document : null));
        if (owner && node.ownerDocument !== owner) {
            if (typeof _adoptSubtree === 'function') _adoptSubtree(node, owner);
            else { node.ownerDocument = owner; node._ownerDocument = owner; }
        }

        var childId = (child && child._nodeId !== undefined) ? child._nodeId : 0;
        if (parent._nodeId !== undefined && node._nodeId !== undefined && typeof globalThis._moveBeforeOp === 'function') {
            globalThis._moveBeforeOp(parent._nodeId, node._nodeId, childId);
        } else {
            if (oldParent && oldParent._nodeId !== undefined && node._nodeId !== undefined && typeof _removeChild === 'function') {
                try { _removeChild(oldParent._nodeId, node._nodeId); } catch(e) {}
            }
            if (oldParent && oldParent._childNodes) {
                var oi = oldParent._childNodes.indexOf(node);
                if (oi !== -1) oldParent._childNodes.splice(oi, 1);
            }
            if (!parent._childNodes) parent._childNodes = [];
            var ni = child ? parent._childNodes.indexOf(child) : -1;
            if (ni === -1) parent._childNodes.push(node);
            else parent._childNodes.splice(ni, 0, node);
        }

        if (preservedAnimations) node._animations = preservedAnimations;
        if (preservedTransitions) node._activeTransitions = preservedTransitions;
        if (preservedPseudo) node._pseudoActiveTransitions = preservedPseudo;

        if (typeof document !== 'undefined') {
            var _runFocusFixup = function() {
                var active = document.activeElement;
                if (active && active !== document.body && active !== document.documentElement && !_isFocusableInTree(active)) {
                    if (typeof active.blur === 'function') {
                        try { active.blur(); } catch(e) {}
                    } else {
                        if (globalThis._setFocusState && active._nodeId !== undefined) {
                            try { globalThis._setFocusState(active._nodeId, false); } catch(e) {}
                        }
                        document.activeElement = document.body || document.documentElement || null;
                    }
                }
            };
            if (typeof globalThis.requestAnimationFrame === 'function') {
                globalThis.requestAnimationFrame(_runFocusFixup);
            } else if (typeof setTimeout === 'function') {
                setTimeout(_runFocusFixup, 0);
            }
            if (globalThis._lastPointerPos && typeof document.elementFromPoint === 'function' && typeof globalThis._setHoverState === 'function') {
                try {
                    var hit = document.elementFromPoint(globalThis._lastPointerPos.x, globalThis._lastPointerPos.y);
                    globalThis._setHoverState(hit && hit._nodeId !== undefined ? hit._nodeId : 0, Boolean(hit && hit._nodeId !== undefined));
                } catch(e) {}
            }
            if (typeof globalThis._syncWindowNamedProperties === 'function') {
                globalThis._syncWindowNamedProperties();
            }
        }

        if (typeof globalThis._invokeMoveCallback === 'function') {
            globalThis._invokeMoveCallback(node, wasConnected);
        }

        if (oldParent && oldParent !== parent) _scheduleSlotChangeForContainer(oldParent, node);
        _scheduleSlotChangeForContainer(parent, node);

        if (parent && parent._sheet) parent._sheet._hasManualRules = false;
        if (typeof globalThis !== 'undefined' && globalThis._reportDOMMutation) {
            var refObj = (child && child._nodeId !== undefined) ? _wrapElement(child._nodeId) : child;
            if (oldParent && oldParent !== parent) {
                globalThis._reportDOMMutation({
                    type: 'childList',
                    target: oldParent,
                    addedNodes: [],
                    removedNodes: [node]
                });
            }
            globalThis._reportDOMMutation({
                type: 'childList',
                target: parent,
                addedNodes: [node],
                removedNodes: (oldParent === parent) ? [node] : [],
                nextSibling: refObj || null
            });
        }
        return;
    }
    globalThis._moveBefore = _moveBefore;

    if (typeof globalThis !== 'undefined' && globalThis.Node && globalThis.Node.prototype) {
        globalThis.Node.prototype.appendChild = function(child) {
            if (arguments.length < 1) throw new TypeError("Failed to execute 'appendChild' on 'Node': 1 argument required");
            return _defaultAppendChild(this, child);
        };
        globalThis.Node.prototype.removeChild = function(child) { return _defaultRemoveChild(this, child); };
        globalThis.Node.prototype.insertBefore = function(newChild, refChild) {
            if (arguments.length < 2) throw new TypeError("Failed to execute 'insertBefore' on 'Node': 2 arguments required");
            return _defaultInsertBefore(this, newChild, refChild);
        };
        globalThis.Node.prototype.replaceChild = function(newChild, oldChild) {
            if (arguments.length < 2) throw new TypeError("Failed to execute 'replaceChild' on 'Node': 2 arguments required");
            return _defaultReplaceChild(this, newChild, oldChild);
        };
        globalThis.Node.prototype.cloneNode = function(deep) {
            if (this && this.nodeType === 4 && typeof globalThis._makeCDATASectionNode === 'function') {
                var cdataDoc = this.ownerDocument || (typeof document !== 'undefined' ? document : null);
                if (cdataDoc) {
                    return globalThis._makeCDATASectionNode(cdataDoc, (this.data !== undefined ? this.data : this.nodeValue) || '');
                }
            }
            var markClonedScripts = function(root) {
                if (!root) return;
                var tag = (root.tagName || '').toLowerCase();
                if (tag === 'script') {
                    root._dynamicallyInserted = true;
                    root._parserInserted = false;
                    root._alreadyStarted = false;
                }
            };
            if (this && this._nodeId !== undefined && this._nodeId > 0 && typeof _cloneNode === 'function') {
                var cloneId = _cloneNode(this._nodeId, !!deep);
                var wrapper = cloneId ? _wrapElement(cloneId) : null;
                if (wrapper) {
                    markClonedScripts(wrapper);
                    if (deep && wrapper.querySelector && wrapper.querySelector('script')) {
                        var scs = wrapper.querySelectorAll('script');
                        for (var i = 0; i < scs.length; i++) {
                            markClonedScripts(scs[i]);
                        }
                    }
                    if (this._prefix !== undefined) { wrapper._prefix = this._prefix; wrapper.prefix = this._prefix; }
                    var curNs = this.namespaceURI || this._namespaceURI;
                    if (curNs) { wrapper._namespaceURI = curNs; wrapper.namespaceURI = curNs; }
                    if (this._localName !== undefined) { wrapper._localName = this._localName; wrapper.localName = this._localName; }
                    if (this._qualifiedName !== undefined) wrapper._qualifiedName = this._qualifiedName;
                    delete wrapper.tagName;
                    delete wrapper.nodeName;
                }
                return wrapper;
            }
            if (this && this.nodeType === 10) {
                var impl = (this.ownerDocument && this.ownerDocument.implementation) || (typeof document !== 'undefined' && document.implementation);
                if (impl && impl.createDocumentType) {
                    var c = impl.createDocumentType(this.name || '', this.publicId || '', this.systemId || '');
                    c._ownerDocument = this._ownerDocument || this.ownerDocument;
                    return c;
                }
            }
            var copy = Object.create(Object.getPrototypeOf(this));
            var descs = Object.getOwnPropertyDescriptors(this);
            for (var name in descs) {
                if (name === '_childNodes' || name === '_parentNode' || name === 'parentNode' ||
                    name === '_previousSibling' || name === '_nextSibling' ||
                    name === 'previousSibling' || name === 'nextSibling' ||
                    name === '_cachedChildNodes' || name === '_listeners') {
                    continue;
                }
                Object.defineProperty(copy, name, descs[name]);
            }
            copy._parentNode = null; copy.parentNode = null;
            markClonedScripts(copy);
            if (copy._childNodes) {
                copy._childNodes = deep ? (this._childNodes || []).map(function(c) {
                    var cl = c && c.cloneNode ? c.cloneNode(true) : c;
                    if (cl) {
                        cl._parentNode = copy;
                        cl.parentNode = copy;
                        var cloneDoc = (copy.nodeType === 9) ? copy : (copy.ownerDocument || copy._ownerDocument || (typeof document !== 'undefined' ? document : null));
                        cl._ownerDocument = cloneDoc;
                        cl.ownerDocument = cloneDoc;
                    }
                    return cl;
                }) : [];
                if (!deep && copy.nodeType === 9) {
                    copy._documentElement = null;
                    copy._doctype = null;
                    try { delete copy.documentElement; } catch(e) {}
                    try { delete copy.doctype; } catch(e) {}
                    copy.title = ""; copy._title = "";
                } else if (deep && copy.nodeType === 9) {
                    try { delete copy.documentElement; } catch(e) {}
                    try { delete copy.doctype; } catch(e) {}
                    for (var ci = 0; ci < copy._childNodes.length; ci++) {
                        var ch = copy._childNodes[ci];
                        if (ch.nodeType === 1 && !copy._documentElement) { copy._documentElement = ch; }
                        else if (ch.nodeType === 10 && !copy._doctype) { copy._doctype = ch; }
                    }
                }
            }
            return copy;
        };
        ['appendChild', 'insertBefore', 'removeChild', 'replaceChild', 'cloneNode', 'contains'].forEach(function(m) {
            var np = '__shady_native_' + m;
            [globalThis.Node, globalThis.Element, globalThis.Document, globalThis.DocumentFragment].forEach(function(cls) {
                if (cls && cls.prototype && !cls.prototype[np]) {
                    Object.defineProperty(cls.prototype, np, { value: function() { return this[m].apply(this, arguments); }, writable: true, configurable: true });
                }
            });
        });
        [globalThis.Element, globalThis.Document, globalThis.DocumentFragment].forEach(function(cls) {
            if (cls && cls.prototype && !cls.prototype['__shady_native_moveBefore']) {
                Object.defineProperty(cls.prototype, '__shady_native_moveBefore', { value: function() { return this.moveBefore.apply(this, arguments); }, writable: true, configurable: true });
            }
        });
    }


