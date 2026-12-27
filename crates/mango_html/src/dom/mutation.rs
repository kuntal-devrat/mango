//! DOM tree mutation algorithms conforming to WHATWG DOM: insertion, removal, replacement, and recycling.

use std::collections::HashSet;

use super::document::Document;
use super::node::{DomError, NodeData, NodeId};

/// Hard ceiling on DOM tree depth.
///
/// Every downstream algorithm (style tree construction, box tree construction,
/// serialization, cloning) currently recurses over the DOM. Bounding the tree
/// at insertion time keeps all of those algorithms within the native stack
/// budget and makes pathological nesting harmless instead of aborting the
/// process. Real documents rarely exceed 30–50 levels.
pub const MAX_DOM_DEPTH: usize = 128;

impl Document {
    /// Returns the number of ancestor edges between `node` and the document root.
    pub fn depth_of(&self, node: NodeId) -> usize {
        let mut depth = 0usize;
        let mut current = self.arena.get(node).and_then(|n| n.parent);
        while let Some(parent) = current {
            depth += 1;
            if depth > MAX_DOM_DEPTH {
                return depth;
            }
            current = self.arena.get(parent).and_then(|n| n.parent);
        }
        depth
    }

    /// Returns the height of the subtree rooted at `node`, stopping early once
    /// the measured height is large enough to prove the insertion must fail.
    fn subtree_height(&self, node: NodeId, limit: usize) -> usize {
        let mut max_height = 0usize;
        let mut stack = vec![(node, 1usize)];
        while let Some((current, height)) = stack.pop() {
            if height > max_height {
                max_height = height;
            }
            if max_height > limit {
                return max_height;
            }
            let mut child = self.arena.get(current).and_then(|n| n.first_child);
            while let Some(child_id) = child {
                stack.push((child_id, height + 1));
                child = self.arena.get(child_id).and_then(|n| n.next_sibling);
            }
        }
        max_height
    }

    /// Returns true when attaching `child` under `parent` would keep the
    /// document within [`MAX_DOM_DEPTH`].
    fn can_attach_without_exceeding_depth(&self, parent: NodeId, child: NodeId) -> bool {
        let parent_depth = self.depth_of(parent);
        let remaining = MAX_DOM_DEPTH.saturating_sub(parent_depth);
        if remaining == 0 {
            return false;
        }
        self.subtree_height(child, remaining) <= remaining
    }

    /// Returns `true` if `ancestor` is an ancestor of `descendant` (or if they are identical).
    pub fn is_ancestor(&self, ancestor: NodeId, descendant: NodeId) -> bool {
        if ancestor.matches(descendant) {
            return true;
        }
        let mut cur = self.arena.get(descendant).and_then(|n| n.parent);
        while let Some(p) = cur {
            if p.matches(ancestor) {
                return true;
            }
            cur = self.arena.get(p).and_then(|n| n.parent);
        }
        false
    }

    pub const DOCUMENT_POSITION_DISCONNECTED: u16 = 0x01;
    pub const DOCUMENT_POSITION_PRECEDING: u16 = 0x02;
    pub const DOCUMENT_POSITION_FOLLOWING: u16 = 0x04;
    pub const DOCUMENT_POSITION_CONTAINS: u16 = 0x08;
    pub const DOCUMENT_POSITION_CONTAINED_BY: u16 = 0x10;
    pub const DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC: u16 = 0x20;

    /// Compares the document position of two nodes in tree order per W3C DOM spec.
    pub fn compare_document_position(&self, a: NodeId, b: NodeId) -> u16 {
        if a.matches(b) {
            return 0;
        }

        if self.arena.get(a).is_none() || self.arena.get(b).is_none() {
            let order = if a.raw() < b.raw() {
                Self::DOCUMENT_POSITION_FOLLOWING
            } else {
                Self::DOCUMENT_POSITION_PRECEDING
            };
            return Self::DOCUMENT_POSITION_DISCONNECTED
                | Self::DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC
                | order;
        }

        // Check if b is descendant of a (a contains b)
        if self.is_ancestor(a, b) {
            return Self::DOCUMENT_POSITION_CONTAINED_BY | Self::DOCUMENT_POSITION_FOLLOWING;
        }

        // Check if a is descendant of b (b contains a)
        if self.is_ancestor(b, a) {
            return Self::DOCUMENT_POSITION_CONTAINS | Self::DOCUMENT_POSITION_PRECEDING;
        }

        // Build ancestor chains from root to a and from root to b
        let mut path_a = Vec::new();
        let mut cur = Some(a);
        while let Some(n) = cur {
            path_a.push(n);
            cur = self.arena.get(n).and_then(|node| node.parent);
        }
        path_a.reverse();

        let mut path_b = Vec::new();
        let mut cur = Some(b);
        while let Some(n) = cur {
            path_b.push(n);
            cur = self.arena.get(n).and_then(|node| node.parent);
        }
        path_b.reverse();

        // Disconnected subtrees
        if path_a.is_empty() || path_b.is_empty() || !path_a[0].matches(path_b[0]) {
            let order = if a.raw() < b.raw() {
                Self::DOCUMENT_POSITION_FOLLOWING
            } else {
                Self::DOCUMENT_POSITION_PRECEDING
            };
            return Self::DOCUMENT_POSITION_DISCONNECTED
                | Self::DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC
                | order;
        }

        // Find lowest common ancestor
        let min_len = path_a.len().min(path_b.len());
        let mut diff_idx = min_len;
        for i in 0..min_len {
            if !path_a[i].matches(path_b[i]) {
                diff_idx = i;
                break;
            }
        }

        if diff_idx == 0 {
            let order = if a.raw() < b.raw() {
                Self::DOCUMENT_POSITION_FOLLOWING
            } else {
                Self::DOCUMENT_POSITION_PRECEDING
            };
            return Self::DOCUMENT_POSITION_DISCONNECTED
                | Self::DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC
                | order;
        }

        let lca = path_a[diff_idx - 1];
        let branch_a = path_a[diff_idx];
        let branch_b = path_b[diff_idx];

        // Traverse children of lca to see whether branch_a or branch_b appears first
        for child in self.children(lca) {
            if child.id.matches(branch_b) {
                // b comes before a
                return Self::DOCUMENT_POSITION_PRECEDING;
            }
            if child.id.matches(branch_a) {
                // a comes before b, so b follows a
                return Self::DOCUMENT_POSITION_FOLLOWING;
            }
        }

        Self::DOCUMENT_POSITION_FOLLOWING
    }

    /// Fast-path append for freshly created nodes during HTML/XML tree construction.
    /// Skips ancestor-cycle walks, subtree-height `Vec` allocations, and dirty-node
    /// tracking (which the parser clears immediately after finishing). Falls back to
    /// [`Self::append_child`] if `child` already has a parent.
    pub(crate) fn append_fresh_child(&mut self, parent: NodeId, child: NodeId) {
        if self.arena.get(child).and_then(|n| n.parent).is_some()
            || self.is_document_fragment(child)
        {
            self.append_child(parent, child);
            return;
        }
        let prev_last = {
            let Some(p) = self.arena.get_mut(parent) else {
                return;
            };
            let old_last = p.last_child;
            p.last_child = Some(child);
            if p.first_child.is_none() {
                p.first_child = Some(child);
            }
            old_last
        };
        if let Some(old_last) = prev_last
            && let Some(prev) = self.arena.get_mut(old_last)
        {
            prev.next_sibling = Some(child);
        }
        if let Some(c) = self.arena.get_mut(child) {
            c.parent = Some(parent);
            c.prev_sibling = prev_last;
            c.next_sibling = None;
        }
        if self.is_style_node(child) {
            self.style_version = self.style_version.wrapping_add(1);
        }
    }

    /// Appends a child node to a parent node.
    ///
    /// Per the DOM spec, appending a `DocumentFragment` moves all of its children
    /// rather than inserting the fragment itself.
    pub fn append_child(&mut self, parent: NodeId, child: NodeId) {
        let parent = match self.arena.get(parent) {
            Some(n) => n.id,
            None => return,
        };
        let child = match self.arena.get(child) {
            Some(n) => n.id,
            None => return,
        };
        if parent == child || self.is_ancestor(child, parent) {
            return;
        }

        // Validate that parent can have children and child can be appended
        if let Some(p_node) = self.arena.get(parent) {
            if matches!(
                p_node.data,
                NodeData::Text(_) | NodeData::Comment(_) | NodeData::DocumentType { .. }
            ) {
                return;
            }
        } else {
            return;
        }

        if let Some(c_node) = self.arena.get(child) {
            if matches!(c_node.data, NodeData::Document) {
                return;
            }
            if matches!(c_node.data, NodeData::DocumentType { .. })
                && !matches!(
                    self.arena.get(parent).map(|p| &p.data),
                    Some(NodeData::Document)
                )
            {
                return;
            }
        } else {
            return;
        }

        if self.is_document_fragment(child) {
            let children: Vec<NodeId> = self.children(child).map(|n| n.id).collect();
            for grandchild in children {
                self.append_child(parent, grandchild);
            }
            return;
        }

        if !self.can_attach_without_exceeding_depth(parent, child) {
            return;
        }

        // Disconnect child from any previous parent/siblings first
        self.detach(child);
        self.detached_candidates.remove(&child);

        let prev_last = {
            let Some(p) = self.arena.get_mut(parent) else {
                return;
            };
            let old_last = p.last_child;
            p.last_child = Some(child);
            if p.first_child.is_none() {
                p.first_child = Some(child);
            }
            old_last
        };

        if let Some(old_last) = prev_last
            && let Some(prev) = self.arena.get_mut(old_last)
        {
            prev.next_sibling = Some(child);
        }

        if let Some(c) = self.arena.get_mut(child) {
            c.parent = Some(parent);
            c.prev_sibling = prev_last;
            c.next_sibling = None;
        }

        self.mark_structure_dirty(parent);
        if self.is_style_node(child) {
            self.style_version = self.style_version.wrapping_add(1);
        }
    }

    /// Inserts a child node immediately before an existing reference child.
    ///
    /// Per the DOM spec, inserting a `DocumentFragment` moves all of its children
    /// rather than inserting the fragment itself.
    ///
    /// Returns `Err(NotFoundError)` when `before` is unknown or not a child of
    /// `parent`; `Err(HierarchyRequestError)` for ancestor cycles or invalid
    /// parent/child node types. Never falls back to append.
    pub fn insert_before(
        &mut self,
        parent: NodeId,
        child: NodeId,
        before: NodeId,
    ) -> Result<(), DomError> {
        let parent = match self.arena.get(parent) {
            None => return Err(DomError::NotFoundError),
            Some(n) => n.id,
        };
        let child = match self.arena.get(child) {
            None => return Err(DomError::NotFoundError),
            Some(n) => n.id,
        };
        let before = match self.arena.get(before) {
            None => return Err(DomError::NotFoundError),
            Some(n) => n.id,
        };
        if child == before || parent == child || self.is_ancestor(child, parent) {
            return Err(DomError::HierarchyRequestError);
        }

        match self.arena.get(parent) {
            None => return Err(DomError::NotFoundError),
            Some(p_node) => {
                if matches!(
                    p_node.data,
                    NodeData::Text(_) | NodeData::Comment(_) | NodeData::DocumentType { .. }
                ) {
                    return Err(DomError::HierarchyRequestError);
                }
            }
        }

        match self.arena.get(child) {
            None => return Err(DomError::NotFoundError),
            Some(c_node) => {
                if matches!(c_node.data, NodeData::Document) {
                    return Err(DomError::HierarchyRequestError);
                }
                if matches!(c_node.data, NodeData::DocumentType { .. })
                    && !matches!(
                        self.arena.get(parent).map(|p| &p.data),
                        Some(NodeData::Document)
                    )
                {
                    return Err(DomError::HierarchyRequestError);
                }
            }
        }

        if self.is_document_fragment(child) {
            let children: Vec<NodeId> = self.children(child).map(|n| n.id).collect();
            for grandchild in children {
                self.insert_before(parent, grandchild, before)?;
            }
            return Ok(());
        }

        let b_parent = match self.arena.get(before) {
            None => return Err(DomError::NotFoundError),
            Some(b_node) => b_node.parent,
        };
        if b_parent != Some(parent) {
            return Err(DomError::NotFoundError);
        }

        if !self.can_attach_without_exceeding_depth(parent, child) {
            return Err(DomError::HierarchyRequestError);
        }

        self.detach(child);
        self.detached_candidates.remove(&child);

        let prev_sibling = self.arena.get(before).and_then(|b| b.prev_sibling);

        if let Some(prev) = prev_sibling {
            if let Some(p_node) = self.arena.get_mut(prev) {
                p_node.next_sibling = Some(child);
            }
        } else {
            // Inserting before the first child
            if let Some(p) = self.arena.get_mut(parent) {
                p.first_child = Some(child);
            }
        }

        if let Some(b_node) = self.arena.get_mut(before) {
            b_node.prev_sibling = Some(child);
        }

        if let Some(c) = self.arena.get_mut(child) {
            c.parent = Some(parent);
            c.prev_sibling = prev_sibling;
            c.next_sibling = Some(before);
        }

        self.mark_structure_dirty(parent);
        if self.is_style_node(child) {
            self.style_version = self.style_version.wrapping_add(1);
        }
        Ok(())
    }

    /// Atomically moves `child` into `parent` immediately before `before` (or at the
    /// end when `before` is `None`) without disconnecting `child` or triggering detach
    /// candidate tracking.
    pub fn move_before(
        &mut self,
        parent: NodeId,
        child: NodeId,
        before: Option<NodeId>,
    ) -> Result<(), DomError> {
        let parent = self.arena.get(parent).ok_or(DomError::NotFoundError)?.id;
        let child = self.arena.get(child).ok_or(DomError::NotFoundError)?.id;
        let before = match before {
            Some(b) => Some(self.arena.get(b).ok_or(DomError::NotFoundError)?.id),
            None => None,
        };

        if parent == child || self.is_ancestor(child, parent) {
            return Err(DomError::HierarchyRequestError);
        }

        let p_data = &self.arena.get(parent).ok_or(DomError::NotFoundError)?.data;
        if !matches!(
            p_data,
            NodeData::Element(_) | NodeData::Document | NodeData::DocumentFragment
        ) {
            return Err(DomError::HierarchyRequestError);
        }
        let c_data = &self.arena.get(child).ok_or(DomError::NotFoundError)?.data;
        if matches!(c_data, NodeData::Document | NodeData::DocumentType { .. }) {
            return Err(DomError::HierarchyRequestError);
        }
        if matches!(c_data, NodeData::Text(_)) && matches!(p_data, NodeData::Document) {
            return Err(DomError::HierarchyRequestError);
        }

        if let Some(b) = before {
            let b_parent = self.arena.get(b).and_then(|n| n.parent);
            if b_parent != Some(parent) {
                return Err(DomError::NotFoundError);
            }
            if b == child {
                return Ok(());
            }
        }

        if !self.can_attach_without_exceeding_depth(parent, child) {
            return Err(DomError::HierarchyRequestError);
        }

        let (old_parent, old_prev, old_next) = match self.arena.get(child) {
            Some(n) => (n.parent, n.prev_sibling, n.next_sibling),
            None => return Err(DomError::NotFoundError),
        };

        if old_parent == Some(parent) && old_next == before {
            return Ok(());
        }

        // Unlink child from old parent without marking as detached candidate
        if let Some(op) = old_parent
            && let Some(op_node) = self.arena.get_mut(op)
        {
            if op_node.first_child == Some(child) {
                op_node.first_child = old_next;
            }
            if op_node.last_child == Some(child) {
                op_node.last_child = old_prev;
            }
        }
        if let Some(prev_id) = old_prev
            && let Some(prev_node) = self.arena.get_mut(prev_id)
        {
            prev_node.next_sibling = old_next;
        }
        if let Some(next_id) = old_next
            && let Some(next_node) = self.arena.get_mut(next_id)
        {
            next_node.prev_sibling = old_prev;
        }

        // Link child into new parent before `before` (or at tail)
        let new_prev = match before {
            Some(b) => self.arena.get(b).and_then(|n| n.prev_sibling),
            None => self.arena.get(parent).and_then(|p| p.last_child),
        };
        if let Some(np) = new_prev
            && let Some(np_node) = self.arena.get_mut(np)
        {
            np_node.next_sibling = Some(child);
        } else if let Some(p_node) = self.arena.get_mut(parent) {
            p_node.first_child = Some(child);
        }
        if let Some(b) = before {
            if let Some(b_node) = self.arena.get_mut(b) {
                b_node.prev_sibling = Some(child);
            }
        } else if let Some(p_node) = self.arena.get_mut(parent) {
            p_node.last_child = Some(child);
        }
        if let Some(c_node) = self.arena.get_mut(child) {
            c_node.parent = Some(parent);
            c_node.prev_sibling = new_prev;
            c_node.next_sibling = before;
        }
        self.detached_candidates.remove(&child);

        if let Some(op) = old_parent {
            self.mark_structure_dirty(op);
        }
        self.mark_structure_dirty(parent);
        if self.is_style_node(child) {
            self.style_version = self.style_version.wrapping_add(1);
        }
        Ok(())
    }

    /// Replaces an existing child node with a new child node in `parent`.
    ///
    /// Per the DOM spec, if `new_child` is a `DocumentFragment`, its children are inserted
    /// in place of `old_child`. Returns `old_child`.
    pub fn replace_child(
        &mut self,
        parent: NodeId,
        new_child: NodeId,
        old_child: NodeId,
    ) -> Result<NodeId, DomError> {
        let parent = match self.arena.get(parent) {
            Some(n) => n.id,
            None => return Err(DomError::NotFoundError),
        };
        let new_child = match self.arena.get(new_child) {
            Some(n) => n.id,
            None => return Err(DomError::NotFoundError),
        };
        let old_child = match self.arena.get(old_child) {
            Some(n) => n.id,
            None => return Err(DomError::NotFoundError),
        };
        if new_child == old_child {
            return Ok(old_child);
        }
        if let Some(old) = self.arena.get(old_child) {
            if old.parent != Some(parent) {
                return Err(DomError::NotFoundError);
            }
        } else {
            return Err(DomError::NotFoundError);
        }

        self.insert_before(parent, new_child, old_child)?;
        self.detach(old_child);
        Ok(old_child)
    }

    /// Inserts a child node immediately after an existing reference child.
    ///
    /// Returns `Err(NotFoundError)` when `after` is unknown or not a child of
    /// `parent`; `Err(HierarchyRequestError)` for ancestor cycles or invalid
    /// node types. Never falls back to append on error.
    pub fn insert_after(
        &mut self,
        parent: NodeId,
        child: NodeId,
        after: NodeId,
    ) -> Result<(), DomError> {
        let parent = match self.arena.get(parent) {
            None => return Err(DomError::NotFoundError),
            Some(n) => n.id,
        };
        let child = match self.arena.get(child) {
            None => return Err(DomError::NotFoundError),
            Some(n) => n.id,
        };
        let after = match self.arena.get(after) {
            None => return Err(DomError::NotFoundError),
            Some(n) => n.id,
        };
        if child == after {
            return Ok(());
        }
        // Validate parent/child.
        if parent == child || self.is_ancestor(child, parent) {
            return Err(DomError::HierarchyRequestError);
        }
        match self.arena.get(parent) {
            None => return Err(DomError::NotFoundError),
            Some(p) => {
                if matches!(
                    p.data,
                    NodeData::Text(_) | NodeData::Comment(_) | NodeData::DocumentType { .. }
                ) {
                    return Err(DomError::HierarchyRequestError);
                }
            }
        }
        match self.arena.get(child) {
            None => return Err(DomError::NotFoundError),
            Some(c) => {
                if matches!(c.data, NodeData::Document | NodeData::DocumentType { .. }) {
                    return Err(DomError::HierarchyRequestError);
                }
            }
        }
        let (after_parent, next_sibling) = match self.arena.get(after) {
            None => return Err(DomError::NotFoundError),
            Some(a) => (a.parent, a.next_sibling),
        };
        if after_parent != Some(parent) {
            return Err(DomError::NotFoundError);
        }
        if let Some(next) = next_sibling {
            self.insert_before(parent, child, next)
        } else {
            self.append_child(parent, child);
            Ok(())
        }
    }

    /// Detaches a node from its current parent and siblings.
    pub fn detach(&mut self, node: NodeId) {
        let node = match self.arena.get(node) {
            Some(n) => n.id,
            None => return,
        };
        let (parent, prev, next) = match self.arena.get(node) {
            Some(n) => (n.parent, n.prev_sibling, n.next_sibling),
            None => return,
        };

        if let Some(p) = parent
            && let Some(p_node) = self.arena.get_mut(p)
        {
            if p_node.first_child == Some(node) {
                p_node.first_child = next;
            }
            if p_node.last_child == Some(node) {
                p_node.last_child = prev;
            }
        }

        if let Some(prev_id) = prev
            && let Some(prev_node) = self.arena.get_mut(prev_id)
        {
            prev_node.next_sibling = next;
        }

        if let Some(next_id) = next
            && let Some(next_node) = self.arena.get_mut(next_id)
        {
            next_node.prev_sibling = prev;
        }

        if let Some(n) = self.arena.get_mut(node) {
            n.parent = None;
            n.prev_sibling = None;
            n.next_sibling = None;
        }

        if parent.is_some() {
            // The subtree is still a legal, re-attachable DOM fragment. It
            // becomes eligible for reclamation only after the last JS wrapper
            // is finalized.
            self.detached_candidates.insert(node);
        }

        let is_style = self.is_style_node(node);
        if let Some(p) = parent {
            self.mark_structure_dirty(p);
        }
        if is_style {
            self.style_version = self.style_version.wrapping_add(1);
        }
    }

    /// Records that JavaScript now holds another wrapper for `node`.
    pub fn retain_js_wrapper(&mut self, node: NodeId) {
        if self.arena.get(node).is_some() {
            *self.js_wrapper_counts.entry(node).or_insert(0) += 1;
        }
    }

    /// Records that a JavaScript wrapper for `node` was garbage collected.
    ///
    /// Returns the nodes whose arena slots were reclaimed as a direct result.
    /// A detached subtree is reclaimed only when every node in it (including
    /// shadow and template trees) has no live JS wrapper.
    pub fn release_js_wrapper(&mut self, node: NodeId) -> Vec<NodeId> {
        let Some(count) = self.js_wrapper_counts.get_mut(&node) else {
            return Vec::new();
        };
        *count = count.saturating_sub(1);
        if *count == 0 {
            self.js_wrapper_counts.remove(&node);
        }
        self.try_reclaim_detached_ancestor(node)
    }

    /// Walks up to the root of the detached fragment containing `node` and
    /// reclaims it if no live JS wrappers remain anywhere in the fragment.
    fn try_reclaim_detached_ancestor(&mut self, node: NodeId) -> Vec<NodeId> {
        let mut root = node;
        while let Some(parent) = self.arena.get(root).and_then(|n| n.parent) {
            root = parent;
        }
        if !self.detached_candidates.contains(&root) {
            return Vec::new();
        }
        if self.subtree_has_live_wrappers(root) {
            return Vec::new();
        }
        self.recycle_detached_root(root)
    }

    fn subtree_has_live_wrappers(&self, root: NodeId) -> bool {
        let mut stack = vec![root];
        let mut seen = HashSet::new();
        while let Some(current) = stack.pop() {
            if !seen.insert(current) {
                continue;
            }
            if self.js_wrapper_counts.get(&current).is_some_and(|n| *n > 0) {
                return true;
            }
            if let Some(node) = self.arena.get(current) {
                let mut child = node.first_child;
                while let Some(child_id) = child {
                    stack.push(child_id);
                    child = self.arena.get(child_id).and_then(|n| n.next_sibling);
                }
                if let NodeData::Element(el) = &node.data {
                    if let Some(sr) = el.shadow_root {
                        stack.push(sr);
                    }
                    if let Some(tc) = el.template_contents {
                        stack.push(tc);
                    }
                }
            }
        }
        false
    }

    /// Reclaims a detached root whose entire fragment is JS-unreachable.
    fn recycle_detached_root(&mut self, root: NodeId) -> Vec<NodeId> {
        self.detached_candidates.remove(&root);
        let freed = self.recycle_subtree(root);
        // Reclaiming a shadow host also invalidates its shadow root; any
        // detached candidates inside the fragment are gone now.
        for id in &freed {
            self.detached_candidates.remove(id);
        }
        freed
    }

    /// Detaches a node and, if no JavaScript wrapper anywhere in its subtree is
    /// still alive, immediately recycles it. Used by APIs such as
    /// `textContent`/`innerHTML` that discard children without returning them.
    pub fn detach_and_recycle_if_unreferenced(&mut self, node: NodeId) -> Vec<NodeId> {
        self.detach(node);
        if self.subtree_has_live_wrappers(node) {
            Vec::new()
        } else {
            self.detached_candidates.remove(&node);
            self.recycle_subtree(node)
        }
    }

    /// Detaches a node from its parent and recycles the arena slots for this node
    /// and all its descendants back into the arena free-list.
    pub fn remove_child_and_recycle(&mut self, node: NodeId) -> Vec<NodeId> {
        self.detach(node);
        self.recycle_subtree(node)
    }

    /// Iteratively frees a node, its descendants, shadow trees, and template
    /// contents, recycling their arena slots. Returns the freed node ids.
    ///
    /// Slots whose generation has reached the packed-handle limit are retired
    /// rather than reused, so a stale JavaScript handle can never alias a new
    /// node.
    pub fn recycle_subtree(&mut self, root: NodeId) -> Vec<NodeId> {
        let mut to_free = Vec::new();
        let mut stack = vec![root];
        let mut seen = HashSet::new();
        while let Some(curr) = stack.pop() {
            if !seen.insert(curr) {
                continue;
            }
            to_free.push(curr);
            if let Some(node) = self.arena.get(curr) {
                let mut next_child = node.first_child;
                while let Some(c) = next_child {
                    stack.push(c);
                    next_child = self.arena.get(c).and_then(|n| n.next_sibling);
                }
                if let NodeData::Element(el) = &node.data {
                    if let Some(sr) = el.shadow_root {
                        stack.push(sr);
                    }
                    if let Some(tc) = el.template_contents {
                        stack.push(tc);
                    }
                }
            }
        }
        let freed_set: std::collections::HashSet<NodeId> = to_free.iter().copied().collect();
        for nid in &to_free {
            if let Some(node) = self.arena.get(*nid) {
                if let NodeData::Element(el) = &node.data {
                    if let Some(id) = el.id() {
                        if let Some(vec) = self.elements_by_id.get_mut(id) {
                            vec.retain(|x| x != nid);
                            if vec.is_empty() {
                                self.elements_by_id.remove(id);
                            }
                        }
                    }
                }
            } else {
                // Skip stale NodeIds whose generation no longer matches a live slot.
                continue;
            }
            self.dirty_nodes.remove(nid);
            self.js_wrapper_counts.remove(nid);
            self.detached_candidates.remove(nid);
            self.shadow_hosts.remove(nid);
            let _ = self.arena.free(*nid);
        }
        self.shadow_hosts.retain(|_, host| !freed_set.contains(host));
        to_free
    }
}
