use cssparser::ToCss;
use mango_core::Atom;
use mango_html::dom::{Document, NodeData, NodeId};
use precomputed_hash::PrecomputedHash;
use selectors::attr::{AttrSelectorOperation, CaseSensitivity, NamespaceConstraint};
use selectors::bloom::BloomFilter;
use selectors::matching::{ElementSelectorFlags, MatchingContext};
use selectors::parser::SelectorImpl;
use std::borrow::Borrow;
use std::fmt;
use std::ops::Deref;

/// Transparent wrapper around `Atom` implementing Servo `SelectorImpl` bounds.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct CssAtom(pub Atom);

impl Deref for CssAtom {
    type Target = str;
    fn deref(&self) -> &Self::Target {
        self.0.as_str()
    }
}

impl AsRef<str> for CssAtom {
    fn as_ref(&self) -> &str {
        self.0.as_str()
    }
}

impl Borrow<str> for CssAtom {
    fn borrow(&self) -> &str {
        self.0.as_str()
    }
}

impl From<&str> for CssAtom {
    fn from(s: &str) -> Self {
        Self(Atom::from(s))
    }
}

impl ToCss for CssAtom {
    fn to_css<W>(&self, dest: &mut W) -> fmt::Result
    where
        W: fmt::Write,
    {
        dest.write_str(self.0.as_str())
    }
}

impl PrecomputedHash for CssAtom {
    fn precomputed_hash(&self) -> u32 {
        self.0.0.precomputed_hash()
    }
}

/// SelectorImpl implementation for Mango browser engine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MangoSelectorImpl;

impl SelectorImpl for MangoSelectorImpl {
    type ExtraMatchingData<'a> = ();
    type AttrValue = CssAtom;
    type Identifier = CssAtom;
    type LocalName = CssAtom;
    type NamespaceUrl = CssAtom;
    type NamespacePrefix = CssAtom;
    type BorrowedNamespaceUrl = str;
    type BorrowedLocalName = str;
    type NonTSPseudoClass = NonTSPseudoClass;
    type PseudoElement = PseudoElement;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NonTSPseudoClass(pub String);

impl selectors::parser::NonTSPseudoClass for NonTSPseudoClass {
    fn is_active_or_hover(&self) -> bool {
        self.0 == "active" || self.0 == "hover"
    }

    fn is_user_action_state(&self) -> bool {
        matches!(
            self.0.as_str(),
            "active" | "hover" | "focus" | "focus-visible"
        )
    }
}

impl ToCss for NonTSPseudoClass {
    fn to_css<W>(&self, dest: &mut W) -> fmt::Result
    where
        W: fmt::Write,
    {
        write!(dest, ":{}", self.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PseudoElement(pub String);

impl selectors::parser::PseudoElement for PseudoElement {}

impl ToCss for PseudoElement {
    fn to_css<W>(&self, dest: &mut W) -> fmt::Result
    where
        W: fmt::Write,
    {
        write!(dest, "::{}", self.0)
    }
}

/// Lightweight DOM element adapter for Servo selector matching.
#[derive(Copy, Clone, Debug)]
pub struct MangoElement<'a> {
    pub node_id: NodeId,
    pub doc: &'a Document,
}

impl<'a> selectors::Element for MangoElement<'a> {
    type Impl = MangoSelectorImpl;

    fn opaque(&self) -> selectors::OpaqueElement {
        static MISSING_NODE_SENTINEL: u8 = 0;
        match self.doc.get(self.node_id) {
            Some(node) => selectors::OpaqueElement::new(node),
            None => selectors::OpaqueElement::new(&MISSING_NODE_SENTINEL),
        }
    }

    fn parent_element(&self) -> Option<Self> {
        crate::selectors::nav::parent_element(self.node_id, self.doc).map(|id| MangoElement {
            node_id: id,
            doc: self.doc,
        })
    }

    fn parent_node_is_shadow_root(&self) -> bool {
        if let Some(parent) = self.doc.get(self.node_id).and_then(|n| n.parent) {
            if let Some(node) = self.doc.get(parent) {
                return matches!(node.data, NodeData::DocumentFragment);
            }
        }
        false
    }

    fn containing_shadow_host(&self) -> Option<Self> {
        self.doc
            .get_enclosing_shadow_root(self.node_id)
            .and_then(|sr| self.doc.get_host_for_shadow_root(sr))
            .map(|id| MangoElement {
                node_id: id,
                doc: self.doc,
            })
    }

    fn assigned_slot(&self) -> Option<Self> {
        let node = self.doc.get(self.node_id)?;
        let parent_id = node.parent?;
        let parent_node = self.doc.get(parent_id)?;
        if let NodeData::Element(parent_elem) = &parent_node.data {
            if parent_elem.tag_name.eq_ignore_ascii_case("slot") {
                return Some(MangoElement {
                    node_id: parent_id,
                    doc: self.doc,
                });
            }
            if let Some(sr_id) = parent_elem.shadow_root {
                let child_slot = if let NodeData::Element(el) = &node.data {
                    el.get_attribute("slot").unwrap_or("")
                } else {
                    ""
                };
                let mut stack: smallvec::SmallVec<[NodeId; 16]> = smallvec::smallvec![sr_id];
                while let Some(curr) = stack.pop() {
                    if let Some(curr_node) = self.doc.get(curr) {
                        if let NodeData::Element(curr_el) = &curr_node.data {
                            if curr_el.tag_name.eq_ignore_ascii_case("template") {
                                continue;
                            }
                            if curr_el.tag_name.eq_ignore_ascii_case("slot") {
                                let name = curr_el.get_attribute("name").unwrap_or("");
                                if name == child_slot {
                                    return Some(MangoElement {
                                        node_id: curr,
                                        doc: self.doc,
                                    });
                                }
                            }
                        }
                        let start = stack.len();
                        stack.extend(self.doc.children(curr).map(|c| c.id));
                        stack[start..].reverse();
                    }
                }
            }
        }
        None
    }

    fn is_pseudo_element(&self) -> bool {
        false
    }

    fn pseudo_element_originating_element(&self) -> Option<Self> {
        Some(*self)
    }

    fn prev_sibling_element(&self) -> Option<Self> {
        crate::selectors::nav::prev_element_sibling(self.node_id, self.doc).map(|id| MangoElement {
            node_id: id,
            doc: self.doc,
        })
    }

    fn next_sibling_element(&self) -> Option<Self> {
        crate::selectors::nav::next_element_sibling(self.node_id, self.doc).map(|id| MangoElement {
            node_id: id,
            doc: self.doc,
        })
    }

    fn first_element_child(&self) -> Option<Self> {
        self.doc.children(self.node_id).find_map(|child| {
            if matches!(child.data, NodeData::Element(_)) {
                Some(MangoElement {
                    node_id: child.id,
                    doc: self.doc,
                })
            } else {
                None
            }
        })
    }

    fn is_html_element_in_html_document(&self) -> bool {
        let is_html_doc = self.doc.content_type.is_empty() || self.doc.content_type == "text/html";
        if !is_html_doc {
            return false;
        }
        let Some(node) = self.doc.get(self.node_id) else {
            return false;
        };
        let NodeData::Element(elem) = &node.data else {
            return false;
        };
        elem.namespace
            .as_ref()
            .is_none_or(|ns| ns.as_ref() == "http://www.w3.org/1999/xhtml")
    }

    fn has_local_name(&self, local_name: &<Self::Impl as SelectorImpl>::BorrowedLocalName) -> bool {
        let Some(node) = self.doc.get(self.node_id) else {
            return false;
        };
        let NodeData::Element(elem) = &node.data else {
            return false;
        };
        let is_html = self.is_html_element_in_html_document();
        let name_match = |stored: &str| {
            if is_html {
                stored.eq_ignore_ascii_case(local_name)
            } else {
                stored == local_name
            }
        };
        name_match(elem.tag_name.as_ref())
            || elem
                .tag_name
                .split_once(':')
                .is_some_and(|(_, local)| name_match(local))
    }

    fn has_namespace(&self, ns: &<Self::Impl as SelectorImpl>::BorrowedNamespaceUrl) -> bool {
        let Some(node) = self.doc.get(self.node_id) else {
            return false;
        };
        let NodeData::Element(elem) = &node.data else {
            return false;
        };
        if ns.is_empty() {
            elem.namespace.is_none()
        } else {
            elem.namespace.as_ref().map(|s| s.as_str()) == Some(ns)
        }
    }

    fn is_same_type(&self, other: &Self) -> bool {
        let (Some(n1), Some(n2)) = (self.doc.get(self.node_id), self.doc.get(other.node_id)) else {
            return false;
        };
        let (NodeData::Element(e1), NodeData::Element(e2)) = (&n1.data, &n2.data) else {
            return false;
        };
        e1.tag_name == e2.tag_name && e1.namespace == e2.namespace
    }

    fn attr_matches(
        &self,
        ns: &NamespaceConstraint<&<Self::Impl as SelectorImpl>::NamespaceUrl>,
        local_name: &<Self::Impl as SelectorImpl>::LocalName,
        operation: &AttrSelectorOperation<&<Self::Impl as SelectorImpl>::AttrValue>,
    ) -> bool {
        let Some(node) = self.doc.get(self.node_id) else {
            return false;
        };
        let NodeData::Element(elem) = &node.data else {
            return false;
        };
        let is_html_doc = self.doc.content_type.is_empty() || self.doc.content_type == "text/html";
        let is_html = is_html_doc
            && elem
                .namespace
                .as_ref()
                .is_none_or(|ns| ns.as_ref() == "http://www.w3.org/1999/xhtml");

        let direct_val = if is_html {
            elem.attributes
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(local_name.as_ref()))
                .map(|(_, v)| v.as_str())
        } else {
            elem.attributes
                .iter()
                .find(|(k, _)| k.as_ref() == local_name.as_ref())
                .map(|(_, v)| v.as_str())
        };

        if let Some(val) = direct_val {
            operation.eval_str(val)
        } else if matches!(ns, NamespaceConstraint::Any) {
            for (k, v) in &elem.attributes {
                let local = k.split_once(':').map(|(_, l)| l).unwrap_or(k.as_ref());
                let matches_name = if is_html {
                    local.eq_ignore_ascii_case(local_name.as_ref())
                } else {
                    local == local_name.as_ref()
                };
                if matches_name {
                    return operation.eval_str(v);
                }
            }
            false
        } else {
            false
        }
    }

    fn match_non_ts_pseudo_class(
        &self,
        pc: &<Self::Impl as SelectorImpl>::NonTSPseudoClass,
        _context: &mut MatchingContext<Self::Impl>,
    ) -> bool {
        let Some(node) = self.doc.get(self.node_id) else {
            return false;
        };
        let NodeData::Element(elem) = &node.data else {
            return false;
        };
        crate::selectors::pseudo::matches_pseudo_class(&pc.0, elem, self.node_id, node, self.doc)
    }

    fn match_pseudo_element(
        &self,
        _pe: &<Self::Impl as SelectorImpl>::PseudoElement,
        _context: &mut MatchingContext<Self::Impl>,
    ) -> bool {
        // DOM elements never match pseudo-elements.
        false
    }

    fn apply_selector_flags(&self, _flags: ElementSelectorFlags) {}

    fn is_link(&self) -> bool {
        let Some(node) = self.doc.get(self.node_id) else {
            return false;
        };
        let NodeData::Element(elem) = &node.data else {
            return false;
        };
        (elem.tag_name == "a" || elem.tag_name == "area" || elem.tag_name == "link")
            && elem.get_attribute("href").is_some()
    }

    fn is_html_slot_element(&self) -> bool {
        let Some(node) = self.doc.get(self.node_id) else {
            return false;
        };
        let NodeData::Element(elem) = &node.data else {
            return false;
        };
        elem.tag_name.eq_ignore_ascii_case("slot")
    }

    fn has_id(
        &self,
        id: &<Self::Impl as SelectorImpl>::Identifier,
        case_sensitivity: CaseSensitivity,
    ) -> bool {
        let Some(node) = self.doc.get(self.node_id) else {
            return false;
        };
        let NodeData::Element(elem) = &node.data else {
            return false;
        };
        match elem.id() {
            Some(elem_id) => case_sensitivity.eq(elem_id.as_bytes(), id.as_bytes()),
            None => false,
        }
    }

    fn has_class(
        &self,
        name: &<Self::Impl as SelectorImpl>::Identifier,
        case_sensitivity: CaseSensitivity,
    ) -> bool {
        let Some(node) = self.doc.get(self.node_id) else {
            return false;
        };
        let NodeData::Element(elem) = &node.data else {
            return false;
        };
        elem.classes()
            .any(|c| case_sensitivity.eq(c.as_bytes(), name.as_bytes()))
    }

    fn has_custom_state(&self, _name: &<Self::Impl as SelectorImpl>::Identifier) -> bool {
        false
    }

    fn imported_part(
        &self,
        _name: &<Self::Impl as SelectorImpl>::Identifier,
    ) -> Option<<Self::Impl as SelectorImpl>::Identifier> {
        None
    }

    fn is_part(&self, name: &<Self::Impl as SelectorImpl>::Identifier) -> bool {
        let Some(node) = self.doc.get(self.node_id) else {
            return false;
        };
        let NodeData::Element(elem) = &node.data else {
            return false;
        };
        if let Some(part_attr) = elem.get_attribute("part") {
            part_attr
                .split_whitespace()
                .any(|p| p.eq_ignore_ascii_case(name.as_ref()))
        } else {
            false
        }
    }

    fn is_empty(&self) -> bool {
        for child in self.doc.children(self.node_id) {
            match &child.data {
                NodeData::Element(_) => return false,
                NodeData::Text(t) if !t.is_empty() => return false,
                _ => {}
            }
        }
        true
    }

    fn is_root(&self) -> bool {
        let Some(node) = self.doc.get(self.node_id) else {
            return false;
        };
        let NodeData::Element(elem) = &node.data else {
            return false;
        };
        elem.tag_name.eq_ignore_ascii_case("html")
    }

    fn add_element_unique_hashes(&self, filter: &mut BloomFilter) -> bool {
        let Some(node) = self.doc.get(self.node_id) else {
            return false;
        };
        let NodeData::Element(elem) = &node.data else {
            return false;
        };
        let mut added = false;
        let tag = elem.tag_name.as_str();
        if tag.bytes().all(|b| !b.is_ascii_uppercase()) {
            filter.insert_hash(elem.tag_name.precomputed_hash());
            added = true;
        }
        if let Some(id_hash) = elem.id_hash {
            filter.insert_hash(id_hash);
            added = true;
        }
        for &class_hash in &elem.class_hashes {
            filter.insert_hash(class_hash);
            added = true;
        }
        added
    }
}

impl<'a> MangoElement<'a> {
    /// Computes a 64-bit Bloom filter mask for this element's tag, id, and classes.
    #[inline]
    pub fn element_bloom_mask(&self) -> u64 {
        let Some(node) = self.doc.get(self.node_id) else {
            return 0;
        };
        let NodeData::Element(elem) = &node.data else {
            return 0;
        };
        let mut mask = 0u64;
        let tag = elem.tag_name.as_str();
        if tag.bytes().all(|b| !b.is_ascii_uppercase()) {
            mask |= crate::cascade::types::bloom_mask_u64(elem.tag_name.precomputed_hash());
        }
        if let Some(id_hash) = elem.id_hash {
            mask |= crate::cascade::types::bloom_mask_u64(id_hash);
        }
        for &class_hash in &elem.class_hashes {
            mask |= crate::cascade::types::bloom_mask_u64(class_hash);
        }
        mask
    }

    /// Inserts this element's unique hashes into the CountingBloomFilter.
    #[inline]
    pub fn add_element_unique_hashes(&self, filter: &mut BloomFilter) -> bool {
        selectors::Element::add_element_unique_hashes(self, filter)
    }

    /// Removes this element's unique hashes from the CountingBloomFilter.
    pub fn remove_element_unique_hashes(&self, filter: &mut BloomFilter) -> bool {
        let Some(node) = self.doc.get(self.node_id) else {
            return false;
        };
        let NodeData::Element(elem) = &node.data else {
            return false;
        };
        let mut removed = false;
        let tag = elem.tag_name.as_str();
        if tag.bytes().all(|b| !b.is_ascii_uppercase()) {
            filter.remove_hash(elem.tag_name.precomputed_hash());
            removed = true;
        }
        if let Some(id_hash) = elem.id_hash {
            filter.remove_hash(id_hash);
            removed = true;
        }
        for &class_hash in &elem.class_hashes {
            filter.remove_hash(class_hash);
            removed = true;
        }
        removed
    }
}

mod parser;
pub use parser::*;

#[cfg(test)]
mod tests;
