//! DOM Document root, arena management, node factory, and shadow root registry.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};

use mango_core::{Arena, Atom};

use super::node::{DomError, ElementData, Node, NodeData, NodeDirtyFlags, NodeId, QuirksMode};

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
        }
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

    /// Returns the first connected element with the specified ID attribute.
    pub fn get_element_by_id(&self, id: &str) -> Option<NodeId> {
        self.elements_by_id
            .get(id)?
            .iter()
            .copied()
            .find(|&cand| self.is_connected(cand))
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

    /// Creates an Element node in the document arena, automatically interning
    /// its tag name and attribute keys into the document's interner.
    ///
    /// Tag names and attribute keys are stored lowercased per HTML spec
    /// (foreign SVG/MathML case adjustments are re-applied so `viewBox`,
    /// `linearGradient`, etc. keep their canonical casing).
    pub fn create_element(&mut self, tag_name: &str, attributes: Vec<(Atom, String)>) -> NodeId {
        let default_ns =
            if self.content_type == "text/html" || self.content_type == "application/xhtml+xml" {
                Some("http://www.w3.org/1999/xhtml")
            } else {
                None
            };
        let tag = if self.content_type.is_empty() || self.content_type == "text/html" {
            tag_name.to_ascii_lowercase()
        } else {
            tag_name.to_string()
        };
        self.create_element_ns(default_ns, &tag, attributes)
    }

    /// Creates an Element node with an explicit namespace in the document arena.
    pub fn create_element_ns(
        &mut self,
        namespace: Option<&str>,
        tag_name: &str,
        attributes: Vec<(Atom, String)>,
    ) -> NodeId {
        let lower_tag = tag_name.to_ascii_lowercase();
        if lower_tag == "map" {
            self.has_image_maps = true;
        }
        if lower_tag == "svg" {
            self.has_svg_elements = true;
        }
        // Re-apply SVG tag-name adjustment so foreign elements keep canonical case.
        let stored_tag: Atom = Atom::from(match lower_tag.as_str() {
            "altglyph" => "altGlyph",
            "altglyphdef" => "altGlyphDef",
            "altglyphitem" => "altGlyphItem",
            "animatecolor" => "animateColor",
            "animatemotion" => "animateMotion",
            "animatetransform" => "animateTransform",
            "clippath" => "clipPath",
            "feblend" => "feBlend",
            "fecolormatrix" => "feColorMatrix",
            "fecomponenttransfer" => "feComponentTransfer",
            "fecomposite" => "feComposite",
            "feconvolvematrix" => "feConvolveMatrix",
            "fediffuselighting" => "feDiffuseLighting",
            "fedisplacementmap" => "feDisplacementMap",
            "fedistantlight" => "feDistantLight",
            "fedropshadow" => "feDropShadow",
            "feflood" => "feFlood",
            "fefunca" => "feFuncA",
            "fefuncb" => "feFuncB",
            "fefuncg" => "feFuncG",
            "fefuncr" => "feFuncR",
            "fegaussianblur" => "feGaussianBlur",
            "feimage" => "feImage",
            "femerge" => "feMerge",
            "femergenode" => "feMergeNode",
            "femorphology" => "feMorphology",
            "feoffset" => "feOffset",
            "fepointlight" => "fePointLight",
            "fespecularlighting" => "feSpecularLighting",
            "fespotlight" => "feSpotLight",
            "fetile" => "feTile",
            "feturbulence" => "feTurbulence",
            "foreignobject" => "foreignObject",
            "glyphref" => "glyphRef",
            "lineargradient" => "linearGradient",
            "radialgradient" => "radialGradient",
            "textpath" => "textPath",
            _ => tag_name,
        });
        // Lowercase attribute keys, re-applying SVG attribute adjustments.
        let mut lowered_attrs: Vec<(Atom, String)> = Vec::with_capacity(attributes.len());
        for (k, v) in attributes {
            let lk = k.to_ascii_lowercase();
            let stored_k: Atom = match lk.as_str() {
                "attributename" => Atom::from("attributeName"),
                "attributetype" => Atom::from("attributeType"),
                "basefrequency" => Atom::from("baseFrequency"),
                "baseprofile" => Atom::from("baseProfile"),
                "calcmode" => Atom::from("calcMode"),
                "clippathunits" => Atom::from("clipPathUnits"),
                "diffuseconstant" => Atom::from("diffuseConstant"),
                "edgemode" => Atom::from("edgeMode"),
                "filterunits" => Atom::from("filterUnits"),
                "glyphref" => Atom::from("glyphRef"),
                "gradienttransform" => Atom::from("gradientTransform"),
                "gradientunits" => Atom::from("gradientUnits"),
                "kernelmatrix" => Atom::from("kernelMatrix"),
                "kernelunitlength" => Atom::from("kernelUnitLength"),
                "keypoints" => Atom::from("keyPoints"),
                "keysplines" => Atom::from("keySplines"),
                "keytimes" => Atom::from("keyTimes"),
                "lengthadjust" => Atom::from("lengthAdjust"),
                "limitingconeangle" => Atom::from("limitingConeAngle"),
                "markerheight" => Atom::from("markerHeight"),
                "markerunits" => Atom::from("markerUnits"),
                "markerwidth" => Atom::from("markerWidth"),
                "maskcontentunits" => Atom::from("maskContentUnits"),
                "maskunits" => Atom::from("maskUnits"),
                "numoctaves" => Atom::from("numOctaves"),
                "pathlength" => Atom::from("pathLength"),
                "patterncontentunits" => Atom::from("patternContentUnits"),
                "patterntransform" => Atom::from("patternTransform"),
                "patternunits" => Atom::from("patternUnits"),
                "pointsatx" => Atom::from("pointsAtX"),
                "pointsaty" => Atom::from("pointsAtY"),
                "pointsatz" => Atom::from("pointsAtZ"),
                "preservealpha" => Atom::from("preserveAlpha"),
                "preserveaspectratio" => Atom::from("preserveAspectRatio"),
                "primitiveunits" => Atom::from("primitiveUnits"),
                "refx" => Atom::from("refX"),
                "refy" => Atom::from("refY"),
                "repeatcount" => Atom::from("repeatCount"),
                "repeatdur" => Atom::from("repeatDur"),
                "requiredextensions" => Atom::from("requiredExtensions"),
                "requiredfeatures" => Atom::from("requiredFeatures"),
                "specularconstant" => Atom::from("specularConstant"),
                "specularexponent" => Atom::from("specularExponent"),
                "spreadmethod" => Atom::from("spreadMethod"),
                "startoffset" => Atom::from("startOffset"),
                "stddeviation" => Atom::from("stdDeviation"),
                "stitchtiles" => Atom::from("stitchTiles"),
                "surfacescale" => Atom::from("surfaceScale"),
                "systemlanguage" => Atom::from("systemLanguage"),
                "tablevalues" => Atom::from("tableValues"),
                "targetx" => Atom::from("targetX"),
                "targety" => Atom::from("targetY"),
                "textlength" => Atom::from("textLength"),
                "viewbox" => Atom::from("viewBox"),
                "viewtarget" => Atom::from("viewTarget"),
                "xchannelselector" => Atom::from("xChannelSelector"),
                "ychannelselector" => Atom::from("yChannelSelector"),
                "zoomandpan" => Atom::from("zoomAndPan"),
                _ if lk == *k => k,
                _ => Atom::from(lk.as_str()),
            };
            lowered_attrs.push((stored_k, v));
        }
        let id_val = lowered_attrs.iter().find_map(|(k, v)| {
            if k.eq_ignore_ascii_case("id") {
                Some(v.clone())
            } else {
                None
            }
        });
        let template_contents = if stored_tag.to_ascii_lowercase() == "template" {
            Some(self.create_fragment())
        } else {
            None
        };
        let mut elem_data = ElementData {
            tag_name: stored_tag,
            attributes: lowered_attrs,
            namespace: namespace.filter(|s| !s.is_empty()).map(Atom::from),
            shadow_root: None,
            shadow_root_mode: None,
            shadow_root_clonable: false,
            shadow_root_delegates_focus: false,
            template_contents,
            is_hovered: false,
            is_active: false,
            id_hash: None,
            class_hashes: smallvec::SmallVec::new(),
        };
        elem_data.refresh_selector_hashes();

        let node_id = self.arena.alloc_with(|id| Node {
            id,
            parent: None,
            first_child: None,
            last_child: None,
            prev_sibling: None,
            next_sibling: None,
            data: NodeData::Element(elem_data),
            dirty_flags: NodeDirtyFlags::CLEAN,
        });

        if let Some(id_str) = id_val {
            self.elements_by_id
                .entry(id_str)
                .or_default()
                .push(node_id);
        }

        node_id
    }

    /// Creates a `DocumentFragment` node in the document arena.
    pub fn create_fragment(&mut self) -> NodeId {
        self.arena.alloc_with(|id| Node {
            id,
            parent: None,
            first_child: None,
            last_child: None,
            prev_sibling: None,
            next_sibling: None,
            data: NodeData::DocumentFragment,
            dirty_flags: NodeDirtyFlags::CLEAN,
        })
    }

    /// Returns the template content `DocumentFragment` for a `<template>` node, if any.
    pub fn template_contents(&self, node_id: NodeId) -> Option<NodeId> {
        if let Some(node) = self.get(node_id)
            && let NodeData::Element(el) = &node.data
        {
            return el.template_contents;
        }
        None
    }

    /// Gets or creates a template content `DocumentFragment` for a `<template>` element.
    pub fn get_or_create_template_contents(&mut self, node_id: NodeId) -> NodeId {
        if let Some(contents) = self.template_contents(node_id) {
            return contents;
        }
        let frag = self.create_fragment();
        if let Some(node) = self.get_mut(node_id)
            && let NodeData::Element(el) = &mut node.data
        {
            el.template_contents = Some(frag);
        }
        frag
    }

    /// Sets the template content `DocumentFragment` for a `<template>` element.
    pub fn set_template_contents(&mut self, node_id: NodeId, contents: NodeId) {
        if let Some(node) = self.get_mut(node_id)
            && let NodeData::Element(el) = &mut node.data
        {
            el.template_contents = Some(contents);
        }
    }

    /// Returns `true` when the node is a `DocumentFragment`.
    pub fn is_document_fragment(&self, node_id: NodeId) -> bool {
        matches!(
            self.get(node_id).map(|n| &n.data),
            Some(NodeData::DocumentFragment)
        )
    }

    /// Attaches a shadow root (as a DocumentFragment) to an element node.
    ///
    /// Returns `None` (error) if the host already has a shadow root,
    /// is not an element, or is unknown — it never overwrites an existing root.
    pub fn attach_shadow(&mut self, host_id: NodeId) -> Option<NodeId> {
        self.attach_shadow_with_options(host_id, "open", false, false)
    }

    /// Attaches a shadow root with mode ("open" | "closed") and options flags.
    pub fn attach_shadow_with_options(
        &mut self,
        host_id: NodeId,
        mode: &str,
        clonable: bool,
        delegates_focus: bool,
    ) -> Option<NodeId> {
        // Check host exists and is an element without an existing shadow root.
        match self.get(host_id) {
            None => return None,
            Some(n) => match &n.data {
                NodeData::Element(el) => {
                    if el.shadow_root.is_some() {
                        return None;
                    }
                }
                _ => return None,
            },
        }
        let shadow_fragment = self.create_fragment();
        if let Some(host_node) = self.get_mut(host_id)
            && let NodeData::Element(el) = &mut host_node.data
        {
            // Re-check under mutable borrow (no overwrite on race).
            if el.shadow_root.is_some() {
                return None;
            }
            let actual_host_id = host_node.id;
            el.shadow_root = Some(shadow_fragment);
            el.shadow_root_mode = Some(mode.to_ascii_lowercase());
            el.shadow_root_clonable = clonable;
            el.shadow_root_delegates_focus = delegates_focus;
            self.shadow_hosts.insert(shadow_fragment, actual_host_id);
            self.mark_structure_dirty(actual_host_id);
            return Some(shadow_fragment);
        }
        None
    }

    /// Result-based variant returning [`DomError`] on failure.
    pub fn try_attach_shadow(&mut self, host_id: NodeId) -> Result<NodeId, DomError> {
        match self.get(host_id) {
            None => Err(DomError::NotFoundError),
            Some(n) => match &n.data {
                NodeData::Element(el) if el.shadow_root.is_some() => {
                    Err(DomError::HierarchyRequestError)
                }
                NodeData::Element(_) => Ok(self
                    .attach_shadow(host_id)
                    .ok_or(DomError::HierarchyRequestError)?),
                _ => Err(DomError::HierarchyRequestError),
            },
        }
    }

    /// Returns the shadow root attached to an element node, if any.
    pub fn get_shadow_root(&self, host_id: NodeId) -> Option<NodeId> {
        if let Some(node) = self.get(host_id)
            && let NodeData::Element(el) = &node.data
        {
            return el.shadow_root;
        }
        None
    }

    /// Returns the shadow root mode attached to an element node, if any.
    pub fn get_shadow_root_mode(&self, host_id: NodeId) -> Option<&str> {
        if let Some(node) = self.get(host_id)
            && let NodeData::Element(el) = &node.data
        {
            return el.shadow_root_mode.as_deref();
        }
        None
    }

    /// Returns the host element for a given shadow root fragment ID, if any.
    pub fn get_host_for_shadow_root(&self, sr_id: NodeId) -> Option<NodeId> {
        self.shadow_hosts.get(&sr_id).copied().or_else(|| {
            self.shadow_hosts.iter().find_map(|(sr, host)| {
                if sr.raw() == sr_id.raw() {
                    Some(*host)
                } else {
                    None
                }
            })
        })
    }

    /// Finds the nearest enclosing shadow root fragment ID for a given node, if it is inside a shadow tree.
    pub fn get_enclosing_shadow_root(&self, mut curr: NodeId) -> Option<NodeId> {
        while let Some(parent) = self.get(curr).and_then(|n| n.parent) {
            curr = parent;
        }
        if self.is_document_fragment(curr) && self.shadow_hosts.contains_key(&curr) {
            Some(curr)
        } else {
            None
        }
    }

    /// Returns `true` if the node resides within a shadow DOM tree.
    pub fn is_in_shadow_tree(&self, node_id: NodeId) -> bool {
        self.get_enclosing_shadow_root(node_id).is_some()
    }

    /// Creates a Text node in the document arena.
    pub fn create_text(&mut self, text: &str) -> NodeId {
        self.arena.alloc_with(|id| Node {
            id,
            parent: None,
            first_child: None,
            last_child: None,
            prev_sibling: None,
            next_sibling: None,
            data: NodeData::Text(text.to_string()),
            dirty_flags: NodeDirtyFlags::CLEAN,
        })
    }

    /// Creates a Comment node in the document arena.
    pub fn create_comment(&mut self, comment: &str) -> NodeId {
        self.arena.alloc_with(|id| Node {
            id,
            parent: None,
            first_child: None,
            last_child: None,
            prev_sibling: None,
            next_sibling: None,
            data: NodeData::Comment(comment.to_string()),
            dirty_flags: NodeDirtyFlags::CLEAN,
        })
    }

    /// Creates a DocumentType node in the document arena.
    pub fn create_doctype(&mut self, name: &str, public_id: &str, system_id: &str) -> NodeId {
        self.arena.alloc_with(|id| Node {
            id,
            parent: None,
            first_child: None,
            last_child: None,
            prev_sibling: None,
            next_sibling: None,
            data: NodeData::DocumentType {
                name: name.to_string(),
                public_id: public_id.to_string(),
                system_id: system_id.to_string(),
            },
            dirty_flags: NodeDirtyFlags::CLEAN,
        })
    }
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}
