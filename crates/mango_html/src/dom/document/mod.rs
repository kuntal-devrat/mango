//! DOM Document root, arena management, node factory, and shadow root registry.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};

use mango_core::{Arena, Atom};

use super::node::{ElementData, Node, NodeData, NodeDirtyFlags, NodeId, QuirksMode};

static NEXT_DOCUMENT_ID: AtomicU64 = AtomicU64::new(1);

/// A complete DOM document containing all allocated nodes.
#[derive(Debug, Clone)]
pub struct Document {
    /// Process-unique identity. Clones share it because they are snapshots of
    /// the same logical document; independently parsed documents get new ids.
    /// It namespaces document-owned side tables such as canvas backing stores.
    id: u64,
    pub(crate) arena: Arena<Node>,
    pub(crate) root: NodeId,
    pub quirks_mode: QuirksMode,
    /// Set of DOM nodes marked dirty due to attribute/class/DOM mutations.
    pub dirty_nodes: HashSet<NodeId>,
    /// Index mapping element ID attribute values to node IDs in tree order.
    pub(crate) elements_by_id: HashMap<String, Vec<NodeId>>,
    /// The document's character encoding (canonical name e.g. "UTF-8", "windows-1252").
    pub character_set: String,
    /// The document's MIME type (e.g. "text/html").
    pub content_type: String,
    /// The document's active target fragment identifier for the :target selector.
    pub target_id: Option<String>,
    /// Mapping from shadow root fragment `NodeId` to host element `NodeId`.
    pub shadow_hosts: HashMap<NodeId, NodeId>,
    /// Monotonically increasing mutation version counter.
    pub version: u64,
    /// Monotonically increasing counter for structural mutations (appends, removals, insertions).
    pub structure_version: u64,
    /// Monotonically increasing counter for style-affecting DOM mutations (<style> and <link> elements).
    pub style_version: u64,
    /// Number of live JavaScript wrappers per node. A node that has been
    /// detached but still has a wrapper must remain usable (DOM semantics
    /// allow re-appending removed nodes), so it is only reclaimed after the
    /// last wrapper is finalized.
    pub(crate) js_wrapper_counts: HashMap<NodeId, u32>,
    /// Roots of subtrees that are currently detached from the document and
    /// therefore eligible for reclamation once no JS wrapper references them.
    pub(crate) detached_candidates: HashSet<NodeId>,
    /// Whether this document contains any `<map>` elements.
    pub has_image_maps: bool,
    /// Whether this document has created an `<svg>` element.
    /// This is a conservative fast-path hint: it may remain true after removals.
    pub has_svg_elements: bool,
    /// Element chains currently affected by pointer interaction state.
    pub hovered_elements: HashSet<NodeId>,
    pub active_elements: HashSet<NodeId>,
    last_hovered_target: Option<NodeId>,
    last_active_target: Option<NodeId>,
    /// Constructed stylesheets adopted by the document.
    pub adopted_stylesheets: Vec<String>,
    /// Constructed stylesheets adopted by shadow roots.
    pub shadow_adopted_stylesheets: HashMap<NodeId, Vec<String>>,
    /// Registered subframe documents (URL -> HTML string) for nested browsing contexts (iframes).
    pub subframe_htmls: HashMap<String, String>,
    /// Registered responsive-embedded-sizing policies per subframe URL (`None` = policy missing/denied).
    pub subframe_policies: HashMap<String, Option<String>>,
    /// Fetched external `@import` stylesheet texts (resolved URL -> CSS text).
    pub imported_stylesheet_texts: HashMap<String, String>,
    /// Dynamically fetched `<link rel="stylesheet">` texts keyed by DOM node id.
    pub dynamic_link_stylesheets: HashMap<NodeId, String>,
    /// URL of this document (if loaded from navigation).
    pub document_url: Option<String>,
}

impl Document {
    /// Creates a new empty document with a root `Document` node and pre-populated string interner.
    pub fn new() -> Self {
        let mut arena = Arena::new();
        // Allocate root placeholder
        let root = arena.alloc_with(|id| Node {
            id,
            parent: None,
            first_child: None,
            last_child: None,
            prev_sibling: None,
            next_sibling: None,
            data: NodeData::Document,
            dirty_flags: NodeDirtyFlags::CLEAN,
        });

        Self {
            id: NEXT_DOCUMENT_ID.fetch_add(1, Ordering::Relaxed),
            arena,
            root,
            quirks_mode: QuirksMode::NoQuirks,
            dirty_nodes: HashSet::new(),
            elements_by_id: HashMap::new(),
            character_set: "UTF-8".to_string(),
            content_type: "text/html".to_string(),
            target_id: None,
            shadow_hosts: HashMap::new(),
            version: 0,
            structure_version: 0,
            style_version: 0,
            js_wrapper_counts: HashMap::new(),
            detached_candidates: HashSet::new(),
            has_image_maps: false,
            has_svg_elements: false,
            hovered_elements: HashSet::new(),
            active_elements: HashSet::new(),
            last_hovered_target: None,
            last_active_target: None,
            adopted_stylesheets: Vec::new(),
            shadow_adopted_stylesheets: HashMap::new(),
            subframe_htmls: HashMap::new(),
            subframe_policies: HashMap::new(),
            imported_stylesheet_texts: HashMap::new(),
            dynamic_link_stylesheets: HashMap::new(),
            document_url: None,
        }
    }

    /// Registers an HTML document to be used when rendering an iframe with the matching URL.
    pub fn register_subframe_html(&mut self, url: impl Into<String>, html: impl Into<String>) {
        let u = url.into();
        let h = html.into();
        self.subframe_htmls.insert(u.clone(), h.clone());
        let clean = u.split(['?', '#']).next().unwrap_or(&u);
        if clean != u {
            self.subframe_htmls.insert(clean.to_string(), h);
        }
    }

    /// Registers the evaluated `<meta name="responsive-embedded-sizing">` policy for a subframe URL.
    pub fn register_subframe_policy(&mut self, url: impl Into<String>, policy: Option<String>) {
        let u = url.into();
        self.subframe_policies.insert(u.clone(), policy.clone());
        let clean = u.split(['?', '#']).next().unwrap_or(&u);
        if clean != u {
            self.subframe_policies.insert(clean.to_string(), policy);
        }
    }

    /// Retrieves registered subframe HTML by URL.
    pub fn get_subframe_html(&self, url: &str) -> Option<&str> {
        let clean = url.split(['?', '#']).next().unwrap_or(url);
        self.subframe_htmls
            .get(url)
            .or_else(|| self.subframe_htmls.get(clean))
            .map(|s| s.as_str())
    }

    /// Process-unique document identity.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Returns a process-unique key for a `<canvas>` element's backing store.
    ///
    /// Canvas stores are global in `mango_render`, so keying only by the arena
    /// index would alias canvases in different tabs. The high 32 bits carry the
    /// document identity.
    pub fn canvas_key(&self, node: NodeId) -> Option<u64> {
        let n = self.arena.get(node)?;
        if let NodeData::Element(el) = &n.data
            && el.tag_name.eq_ignore_ascii_case("canvas")
        {
            return Some((self.id << 32) | u64::from(node.raw()));
        }
        None
    }

    /// Sets or clears the active target fragment identifier for the `:target` CSS pseudo-class.
    pub fn set_target_id(&mut self, target: Option<String>) {
        self.target_id = target;
    }

    /// Returns whether the node is a `<style>` or stylesheet `<link>` element or text inside `<style>`.
    pub fn is_style_node(&self, node_id: NodeId) -> bool {
        if let Some(node) = self.arena.get(node_id) {
            match &node.data {
                NodeData::Element(el) => {
                    el.tag_name.eq_ignore_ascii_case("style")
                        || (el.tag_name.eq_ignore_ascii_case("link")
                            && el
                                .get_attribute("rel")
                                .map(|r| r.contains("stylesheet"))
                                .unwrap_or(false))
                }
                NodeData::Text(_) => {
                    if let Some(pid) = node.parent {
                        if let Some(pnode) = self.arena.get(pid) {
                            if let NodeData::Element(pe) = &pnode.data {
                                return pe.tag_name.eq_ignore_ascii_case("style");
                            }
                        }
                    }
                    false
                }
                _ => false,
            }
        } else {
            false
        }
    }

    /// Marks a DOM node as dirty for incremental style recalculation.
    pub fn mark_dirty(&mut self, node_id: NodeId) {
        self.mark_node_dirty(
            node_id,
            NodeDirtyFlags::STYLE_DIRTY
                | NodeDirtyFlags::LAYOUT_DIRTY
                | NodeDirtyFlags::PAINT_DIRTY,
        );
        self.version = self.version.wrapping_add(1);
        if self.is_style_node(node_id) {
            self.style_version = self.style_version.wrapping_add(1);
        }
    }

    /// Marks a DOM node as structurally dirty (children added/removed) and bumps versions.
    pub fn mark_structure_dirty(&mut self, node_id: NodeId) {
        self.structure_version = self.structure_version.wrapping_add(1);
        self.mark_node_dirty(
            node_id,
            NodeDirtyFlags::STYLE_DIRTY
                | NodeDirtyFlags::LAYOUT_DIRTY
                | NodeDirtyFlags::PAINT_DIRTY
                | NodeDirtyFlags::STRUCTURE_DIRTY,
        );
        self.version = self.version.wrapping_add(1);
        if self.is_style_node(node_id) {
            self.style_version = self.style_version.wrapping_add(1);
        }
    }

    /// Marks a node with specific fine-grained dirty flags and propagates `CHILD_DIRTY` up the parent chain.
    pub fn mark_node_dirty(&mut self, node_id: NodeId, flags: NodeDirtyFlags) {
        self.dirty_nodes.insert(node_id);
        if let Some(node) = self.arena.get_mut(node_id) {
            node.dirty_flags |= flags;
        }
        let mut curr_parent = self.arena.get(node_id).and_then(|n| n.parent);
        while let Some(pid) = curr_parent {
            if let Some(pnode) = self.arena.get_mut(pid) {
                if pnode.dirty_flags.contains(NodeDirtyFlags::CHILD_DIRTY) {
                    break;
                }
                pnode.dirty_flags |= NodeDirtyFlags::CHILD_DIRTY;
                curr_parent = pnode.parent;
            } else {
                break;
            }
        }
    }

    /// Returns a reference to the set of dirty nodes.
    pub fn dirty_nodes(&self) -> &HashSet<NodeId> {
        &self.dirty_nodes
    }

    /// Returns `true` if any nodes are currently marked dirty.
    pub fn has_dirty_nodes(&self) -> bool {
        !self.dirty_nodes.is_empty()
    }

    /// Takes the set of dirty nodes, clearing the internal tracker.
    pub fn take_dirty_nodes(&mut self) -> HashSet<NodeId> {
        std::mem::take(&mut self.dirty_nodes)
    }

    /// Clears all dirty flags across the document.
    pub fn clear_dirty(&mut self) {
        if self.dirty_nodes.len() <= 256 {
            for &nid in &self.dirty_nodes {
                if let Some(node) = self.arena.get_mut(nid) {
                    node.dirty_flags = NodeDirtyFlags::CLEAN;
                }
                let mut curr = self.arena.get(nid).and_then(|n| n.parent);
                while let Some(pid) = curr {
                    if let Some(pnode) = self.arena.get_mut(pid) {
                        if pnode.dirty_flags.is_empty() {
                            break;
                        }
                        pnode.dirty_flags = NodeDirtyFlags::CLEAN;
                        curr = pnode.parent;
                    } else {
                        break;
                    }
                }
            }
        } else {
            for node in self.arena.values_mut() {
                node.dirty_flags = NodeDirtyFlags::CLEAN;
            }
        }
        self.dirty_nodes.clear();
    }

    /// Resets the document to an empty state, dropping all nodes and purging
    /// allocated arena capacity to free memory back to the OS.
    pub fn purge(&mut self) {
        self.arena.purge();
        self.root = self.arena.alloc_with(|id| Node {
            id,
            parent: None,
            first_child: None,
            last_child: None,
            prev_sibling: None,
            next_sibling: None,
            data: NodeData::Document,
            dirty_flags: NodeDirtyFlags::CLEAN,
        });
        self.id = NEXT_DOCUMENT_ID.fetch_add(1, Ordering::Relaxed);
        self.quirks_mode = QuirksMode::NoQuirks;
        self.dirty_nodes.clear();
        self.target_id = None;
        self.shadow_hosts.clear();
        self.version = 0;
        self.structure_version = 0;
        self.style_version = 0;
        self.js_wrapper_counts.clear();
        self.detached_candidates.clear();
        self.has_image_maps = false;
        self.has_svg_elements = false;
        self.hovered_elements.clear();
        self.active_elements.clear();
        self.last_hovered_target = None;
        self.last_active_target = None;
        self.adopted_stylesheets.clear();
        self.shadow_adopted_stylesheets.clear();
        self.imported_stylesheet_texts.clear();
        self.dynamic_link_stylesheets.clear();
        self.elements_by_id.clear();
    }

    /// Sets an attribute on an element, automatically marking the node dirty.
    pub fn set_attribute(&mut self, node_id: NodeId, name: &str, value: &str) {
        if let Some(node) = self.arena.get_mut(node_id)
            && let NodeData::Element(elem) = &mut node.data
        {
            let is_id = name.eq_ignore_ascii_case("id");
            let old_id = if is_id {
                elem.id().map(|s| s.to_string())
            } else {
                None
            };

            if let Some(pos) = elem
                .attributes
                .iter()
                .position(|(k, _)| k.eq_ignore_ascii_case(name))
            {
                elem.attributes[pos].1 = value.to_string();
            } else {
                elem.attributes.push((Atom::from(name), value.to_string()));
            }

            if is_id {
                if let Some(old) = old_id {
                    if let Some(vec) = self.elements_by_id.get_mut(&old) {
                        vec.retain(|&id| id != node_id);
                        if vec.is_empty() {
                            self.elements_by_id.remove(&old);
                        }
                    }
                }
                self.elements_by_id
                    .entry(value.to_string())
                    .or_default()
                    .push(node_id);
            }

            elem.refresh_selector_hashes();
            self.mark_dirty(node_id);
        }
    }

    /// Removes an attribute from an element, marking the node dirty.
    pub fn remove_attribute(&mut self, node_id: NodeId, name: &str) {
        if let Some(node) = self.arena.get_mut(node_id)
            && let NodeData::Element(elem) = &mut node.data
        {
            let is_id = name.eq_ignore_ascii_case("id");
            let old_id = if is_id {
                elem.id().map(|s| s.to_string())
            } else {
                None
            };

            elem.attributes
                .retain(|(k, _)| !k.eq_ignore_ascii_case(name));

            if is_id {
                if let Some(old) = old_id {
                    if let Some(vec) = self.elements_by_id.get_mut(&old) {
                        vec.retain(|&id| id != node_id);
                        if vec.is_empty() {
                            self.elements_by_id.remove(&old);
                        }
                    }
                }
            }

            elem.refresh_selector_hashes();
            self.mark_dirty(node_id);
        }
    }

    /// Adds a CSS class to an element if not already present, marking the node dirty.
    pub fn add_class(&mut self, node_id: NodeId, class_name: &str) {
        if let Some(node) = self.arena.get_mut(node_id)
            && let NodeData::Element(elem) = &mut node.data
        {
            let existing = elem.get_attribute("class").unwrap_or("").to_string();
            let classes: Vec<&str> = existing.split_ascii_whitespace().collect();
            if !classes.contains(&class_name) {
                let new_class = if existing.is_empty() {
                    class_name.to_string()
                } else {
                    format!("{existing} {class_name}")
                };
                if let Some(pos) = elem
                    .attributes
                    .iter()
                    .position(|(k, _)| k.eq_ignore_ascii_case("class"))
                {
                    elem.attributes[pos].1 = new_class;
                } else {
                    elem.attributes.push((Atom::from("class"), new_class));
                }
                elem.refresh_selector_hashes();
                self.mark_dirty(node_id);
            }
        }
    }

    /// Removes a CSS class from an element, marking the node dirty.
    pub fn remove_class(&mut self, node_id: NodeId, class_name: &str) {
        if let Some(node) = self.arena.get_mut(node_id)
            && let NodeData::Element(elem) = &mut node.data
            && let Some(class_val) = elem.get_attribute("class")
        {
            let updated: Vec<&str> = class_val
                .split_ascii_whitespace()
                .filter(|&c| c != class_name)
                .collect();
            let new_class = updated.join(" ");
            if let Some(pos) = elem
                .attributes
                .iter()
                .position(|(k, _)| k.eq_ignore_ascii_case("class"))
            {
                elem.attributes[pos].1 = new_class;
            }
            elem.refresh_selector_hashes();
            self.mark_dirty(node_id);
        }
    }

    /// Toggles a CSS class on an element, returning `true` if added, `false` if removed.
    pub fn toggle_class(&mut self, node_id: NodeId, class_name: &str) -> bool {
        let has = if let Some(node) = self.get(node_id) {
            if let NodeData::Element(elem) = &node.data {
                elem.has_class(class_name)
            } else {
                false
            }
        } else {
            false
        };

        if has {
            self.remove_class(node_id, class_name);
            false
        } else {
            self.add_class(node_id, class_name);
            true
        }
    }

    /// Interns a string into an Atom.
    pub fn intern(&mut self, s: &str) -> Atom {
        Atom::from(s)
    }

    /// Resolves an interned atom back to its string slice.
    pub fn resolve_atom<'a>(&'a self, atom: &'a Atom) -> &'a str {
        atom.as_str()
    }

    /// Returns the root document node ID.
    pub fn root(&self) -> NodeId {
        self.root
    }

    /// Returns the current active id occupying a raw arena index, if any.
    ///
    /// This is used only at the JS boundary where a legacy raw index (for
    /// example a layout-bounds key) must be upgraded to a generation-safe
    /// handle before being returned to JavaScript.
    pub fn node_id_at_raw(&self, index: u32) -> Option<NodeId> {
        self.arena.id_at(index)
    }

    /// Number of live DOM nodes currently owned by this document.
    pub fn live_node_count(&self) -> usize {
        self.arena.len()
    }

    /// Number of allocated arena slot positions (including retired slots).
    pub fn arena_slot_count(&self) -> usize {
        self.arena.total_slots()
    }

    /// Number of freed arena slots available for reuse.
    pub fn free_arena_slots(&self) -> usize {
        self.arena.free_slots()
    }

    /// Rough heap footprint of the DOM arena in bytes. This is intentionally
    /// conservative: it counts allocated slots and the common per-node payload
    /// so tab memory reporting does not omit the largest DOM-owned allocation.
    pub fn estimated_memory_usage(&self) -> usize {
        let slots = self.arena.total_slots();
        let mut bytes = slots * std::mem::size_of::<Node>();
        for (_, node) in self.arena.iter() {
            match &node.data {
                NodeData::Element(el) => {
                    bytes += el.attributes.capacity() * std::mem::size_of::<(Atom, String)>();
                    bytes += el
                        .attributes
                        .iter()
                        .map(|(_, value)| value.capacity())
                        .sum::<usize>();
                    bytes += el.shadow_root_mode.as_ref().map_or(0, String::capacity);
                }
                NodeData::Text(text) | NodeData::Comment(text) => bytes += text.capacity(),
                NodeData::DocumentType {
                    name,
                    public_id,
                    system_id,
                } => {
                    bytes += name.capacity() + public_id.capacity() + system_id.capacity();
                }
                NodeData::Document | NodeData::DocumentFragment => {}
            }
        }
        bytes += self.dirty_nodes.capacity() * std::mem::size_of::<NodeId>();
        bytes += self.shadow_hosts.capacity() * std::mem::size_of::<(NodeId, NodeId)>();
        bytes += self.js_wrapper_counts.capacity() * std::mem::size_of::<(NodeId, u32)>();
        bytes += self.detached_candidates.capacity() * std::mem::size_of::<NodeId>();
        bytes += self.hovered_elements.capacity() * std::mem::size_of::<NodeId>();
        bytes += self.active_elements.capacity() * std::mem::size_of::<NodeId>();
        bytes += self.elements_by_id.capacity() * std::mem::size_of::<(String, Vec<NodeId>)>();
        bytes += self.character_set.capacity() + self.content_type.capacity();
        bytes += self.target_id.as_ref().map_or(0, String::capacity);
        bytes
    }

    /// Gets a reference to a node by its ID.
    pub fn get(&self, id: NodeId) -> Option<&Node> {
        self.arena.get(id)
    }

    /// Returns true if the given node is connected to the document root.
    pub fn is_connected(&self, node_id: NodeId) -> bool {
        let mut curr = Some(node_id);
        while let Some(id) = curr {
            if id == self.root {
                return true;
            }
            curr = self.arena.get(id).and_then(|n| n.parent);
        }
        false
    }

    /// Returns the first connected element in tree order with the specified ID attribute.
    pub fn get_element_by_id(&self, id: &str) -> Option<NodeId> {
        let candidates = self.elements_by_id.get(id)?;
        let mut best: Option<NodeId> = None;
        for &cand in candidates {
            if !self.is_connected(cand) {
                continue;
            }
            best = Some(match best {
                None => cand,
                Some(prev) => {
                    if (self.compare_document_position(prev, cand)
                        & Self::DOCUMENT_POSITION_PRECEDING)
                        != 0
                    {
                        cand
                    } else {
                        prev
                    }
                }
            });
        }
        best
    }

    /// Returns the element ancestors of a node, including the node itself when
    /// it is an element. Text and document nodes are omitted. Bounded by MAX_DOM_DEPTH
    /// to prevent cycles with zero allocations.
    pub fn element_ancestor_chain(&self, id: NodeId) -> Vec<NodeId> {
        let mut chain = Vec::with_capacity(16);
        let mut current = Some(id);
        let mut depth = 0;
        while let Some(node_id) = current {
            depth += 1;
            if depth > crate::dom::MAX_DOM_DEPTH {
                break;
            }
            let Some(node) = self.get(node_id) else {
                break;
            };
            if matches!(node.data, NodeData::Element(_)) {
                chain.push(node_id);
            }
            current = node.parent;
        }
        chain
    }

    /// Applies `:hover` to an element and its element ancestors. Returns true
    /// only when the effective element chain changes.
    pub fn set_hovered_node(&mut self, target: Option<NodeId>) -> bool {
        if self.last_hovered_target == target {
            return false;
        }
        self.last_hovered_target = target;
        let next: HashSet<NodeId> = target
            .map(|id| self.element_ancestor_chain(id).into_iter().collect())
            .unwrap_or_default();
        Self::replace_interaction_chain(
            &mut self.arena,
            &mut self.hovered_elements,
            next,
            |element, value| element.is_hovered = value,
        )
    }

    /// Applies `:active` to an element and its element ancestors. Returns true
    /// only when the effective element chain changes.
    pub fn set_active_node(&mut self, target: Option<NodeId>) -> bool {
        if self.last_active_target == target {
            return false;
        }
        self.last_active_target = target;
        let next: HashSet<NodeId> = target
            .map(|id| self.element_ancestor_chain(id).into_iter().collect())
            .unwrap_or_default();
        Self::replace_interaction_chain(
            &mut self.arena,
            &mut self.active_elements,
            next,
            |element, value| element.is_active = value,
        )
    }

    pub fn hovered_elements(&self) -> &HashSet<NodeId> {
        &self.hovered_elements
    }

    pub fn active_elements(&self) -> &HashSet<NodeId> {
        &self.active_elements
    }

    fn replace_interaction_chain(
        arena: &mut Arena<Node>,
        current: &mut HashSet<NodeId>,
        next: HashSet<NodeId>,
        mut set_state: impl FnMut(&mut ElementData, bool),
    ) -> bool {
        if *current == next {
            return false;
        }
        for id in current.difference(&next) {
            if let Some(node) = arena.get_mut(*id)
                && let NodeData::Element(element) = &mut node.data
            {
                set_state(element, false);
            }
        }
        for id in next.difference(current) {
            if let Some(node) = arena.get_mut(*id)
                && let NodeData::Element(element) = &mut node.data
            {
                set_state(element, true);
            }
        }
        *current = next;
        true
    }

    /// Gets a mutable reference to a node by its ID.
    pub fn get_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        self.arena.get_mut(id)
    }
}

mod nodes;

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}
