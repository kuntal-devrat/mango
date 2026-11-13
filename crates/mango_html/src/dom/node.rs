//! DOM nodes, element data, and DOM error types conforming to WHATWG DOM.

use mango_core::{Atom, Id};

/// DOM errors per WHATWG DOM spec (NotFoundError / HierarchyRequestError).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DomError {
    NotFoundError,
    HierarchyRequestError,
}

impl std::fmt::Display for DomError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DomError::NotFoundError => write!(f, "NotFoundError"),
            DomError::HierarchyRequestError => write!(f, "HierarchyRequestError"),
        }
    }
}

impl std::error::Error for DomError {}

/// Handle to a DOM node inside a [`Document`]'s arena.
pub type NodeId = Id<Node>;

bitflags::bitflags! {
    /// Fine-grained dirty flags for incremental DOM invalidation.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct NodeDirtyFlags: u8 {
        const CLEAN = 0;
        const STYLE_DIRTY = 1 << 0;
        const LAYOUT_DIRTY = 1 << 1;
        const PAINT_DIRTY = 1 << 2;
        const CHILD_DIRTY = 1 << 3;
        const STRUCTURE_DIRTY = 1 << 4;
    }
}

/// A DOM node in the tree.
#[derive(Debug, Clone)]
pub struct Node {
    pub id: NodeId,
    pub parent: Option<NodeId>,
    pub first_child: Option<NodeId>,
    pub last_child: Option<NodeId>,
    pub prev_sibling: Option<NodeId>,
    pub next_sibling: Option<NodeId>,
    pub data: NodeData,
    pub dirty_flags: NodeDirtyFlags,
}

impl Node {
    /// Returns a reference to the element data if this node is an element.
    pub fn as_element(&self) -> Option<&ElementData> {
        if let NodeData::Element(ref el) = self.data {
            Some(el)
        } else {
            None
        }
    }

    /// Returns a mutable reference to the element data if this node is an element.
    pub fn as_element_mut(&mut self) -> Option<&mut ElementData> {
        if let NodeData::Element(ref mut el) = self.data {
            Some(el)
        } else {
            None
        }
    }
}

/// The specific payload of a DOM node.
#[derive(Debug, Clone, PartialEq)]
pub enum NodeData {
    Document,
    DocumentType {
        name: String,
        public_id: String,
        system_id: String,
    },
    Element(ElementData),
    Text(String),
    Comment(String),
    /// A `DocumentFragment` created by `document.createDocumentFragment()`.
    ///
    /// Fragments are never rendered: inserting one into the tree moves its children
    /// instead (see `Document::append_child` / `insert_before`).
    DocumentFragment,
}

/// Payload for an element node (tag name, attributes).
#[derive(Debug, Clone, PartialEq)]
pub struct ElementData {
    pub tag_name: Atom,
    pub attributes: Vec<(Atom, String)>,
    pub namespace: Option<Atom>,
    pub shadow_root: Option<NodeId>,
    pub shadow_root_mode: Option<String>,
    pub shadow_root_clonable: bool,
    pub shadow_root_delegates_focus: bool,
    pub template_contents: Option<NodeId>,
    pub is_hovered: bool,
    pub is_active: bool,
    /// Precomputed Atom hash of the element's id attribute for O(1) Bloom filter insertion.
    pub id_hash: Option<u32>,
    /// Precomputed Atom hashes of the element's class names for O(1) Bloom filter insertion.
    pub class_hashes: smallvec::SmallVec<[u32; 4]>,
}

impl ElementData {
    pub fn new<K, V>(
        tag_name: impl Into<Atom>,
        attributes: impl IntoIterator<Item = (K, V)>,
    ) -> Self
    where
        K: Into<Atom>,
        V: Into<String>,
    {
        let mut data = Self {
            tag_name: tag_name.into(),
            attributes: attributes
                .into_iter()
                .map(|(k, v)| (k.into(), v.into()))
                .collect(),
            namespace: Some(Atom::from("http://www.w3.org/1999/xhtml")),
            shadow_root: None,
            shadow_root_mode: None,
            shadow_root_clonable: false,
            shadow_root_delegates_focus: false,
            template_contents: None,
            is_hovered: false,
            is_active: false,
            id_hash: None,
            class_hashes: smallvec::SmallVec::new(),
        };
        data.refresh_selector_hashes();
        data
    }

    /// Precomputes and caches 32-bit atom hashes for `id` and `class` attributes to eliminate
    /// string scanning and atom pool contention during CSS cascade matching and Bloom filtering.
    #[inline]
    pub fn refresh_selector_hashes(&mut self) {
        self.id_hash = self.id().map(|id| Atom::from(id).precomputed_hash());
        let mut hashes = smallvec::SmallVec::new();
        for class in self.classes() {
            hashes.push(Atom::from(class).precomputed_hash());
        }
        self.class_hashes = hashes;
    }

    /// Returns whether the element is hovered.
    pub fn is_hovered(&self) -> bool {
        self.is_hovered
    }

    /// Returns whether the element is active.
    pub fn is_active(&self) -> bool {
        self.is_active
    }

    /// Returns whether this element is in the HTML namespace (or default namespace).
    #[inline]
    pub fn is_html_namespace(&self) -> bool {
        self.namespace
            .as_ref()
            .is_none_or(|ns| ns.as_ref() == "http://www.w3.org/1999/xhtml")
    }

    /// Looks up an attribute value by name (case-insensitive for HTML attributes per WHATWG DOM § 4.2.3).
    pub fn get_attribute(&self, name: &str) -> Option<&str> {
        if self.is_html_namespace() {
            self.attributes
                .iter()
                .find(|(k, _)| k.as_str() == name || k.eq_ignore_ascii_case(name))
                .map(|(_, v)| v.as_str())
        } else {
            self.attributes
                .iter()
                .find(|(k, _)| k.as_ref() == name)
                .map(|(_, v)| v.as_str())
        }
    }

    /// Returns the element's `id` attribute, if present.
    pub fn id(&self) -> Option<&str> {
        self.get_attribute("id")
    }

    /// Returns an iterator over CSS classes from the `class` attribute.
    pub fn classes(&self) -> impl Iterator<Item = &str> {
        self.get_attribute("class")
            .unwrap_or("")
            .split_ascii_whitespace()
    }

    /// Returns `true` if the element has the specified class.
    pub fn has_class(&self, class_name: &str) -> bool {
        self.classes().any(|c| c == class_name)
    }

    /// Sets an attribute value by name (case-insensitive for HTML attributes).
    pub fn set_attribute(&mut self, name: &str, value: &str) {
        let is_html = self.is_html_namespace();
        let found = if is_html {
            self.attributes
                .iter_mut()
                .find(|(k, _)| k.as_str() == name || k.eq_ignore_ascii_case(name))
        } else {
            self.attributes.iter_mut().find(|(k, _)| k.as_ref() == name)
        };
        if let Some((_, v)) = found {
            *v = value.to_string();
        } else {
            self.attributes.push((Atom::from(name), value.to_string()));
        }
    }

    /// Removes an attribute by name (case-insensitive for HTML attributes, removes first match per DOM spec).
    pub fn remove_attribute(&mut self, name: &str) {
        let is_html = self.is_html_namespace();
        if let Some(pos) = self.attributes.iter().position(|(k, _)| {
            if is_html {
                k.as_str() == name || k.eq_ignore_ascii_case(name)
            } else {
                k.as_ref() == name
            }
        }) {
            self.attributes.remove(pos);
        }
    }

    /// Returns `true` if this element is `<details>`.
    pub fn is_details(&self) -> bool {
        self.tag_name.eq_ignore_ascii_case("details")
    }

    /// Returns `true` if this element is `<summary>`.
    pub fn is_summary(&self) -> bool {
        self.tag_name.eq_ignore_ascii_case("summary")
    }

    /// Returns `true` if this element has the `open` attribute.
    pub fn is_open(&self) -> bool {
        self.get_attribute("open").is_some()
    }

    /// Toggles the `open` attribute on this element, returning the new open state.
    pub fn toggle_open(&mut self) -> bool {
        if self.is_open() {
            self.remove_attribute("open");
            false
        } else {
            self.set_attribute("open", "");
            true
        }
    }
}

/// Rendering mode determined by DOCTYPE parsing per WHATWG HTML §13.2.6.4.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QuirksMode {
    #[default]
    NoQuirks,
    LimitedQuirks,
    Quirks,
}
