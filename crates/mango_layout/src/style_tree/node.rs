use std::sync::Arc;

use mango_core::Atom;
use mango_css::computed::ComputedStyle;
use mango_html::dom::NodeId;

use crate::box_tree::CompactAttributes;

/// A node in the style tree, holding computed style, optional DOM ID, and optional text payload.
#[derive(Debug, Clone, PartialEq)]
pub struct StyledNode {
    pub node_id: Option<NodeId>,
    /// Document-scoped key for a `<canvas>` backing store, if this node is a canvas.
    pub canvas_key: Option<u64>,
    pub style: Arc<ComputedStyle>,
    pub text: Option<Atom>,
    /// The element's tag name (e.g. "div", "img"), or None for text/document nodes.
    pub tag_name: Option<Atom>,
    /// Element attributes (e.g. "src", "width", "height").
    pub attributes: CompactAttributes,
    pub children: Vec<StyledNode>,
}

impl StyledNode {
    pub fn new(node_id: Option<NodeId>, style: impl Into<Arc<ComputedStyle>>) -> Self {
        Self {
            node_id,
            canvas_key: None,
            style: style.into(),
            text: None,
            tag_name: None,
            attributes: CompactAttributes::new(),
            children: Vec::new(),
        }
    }

    pub fn with_text(
        node_id: Option<NodeId>,
        style: impl Into<Arc<ComputedStyle>>,
        text: impl Into<Atom>,
    ) -> Self {
        Self {
            node_id,
            canvas_key: None,
            style: style.into(),
            text: Some(text.into()),
            tag_name: None,
            attributes: CompactAttributes::new(),
            children: Vec::new(),
        }
    }

    /// Looks up an attribute value by name (case-insensitive).
    #[inline]
    pub fn get_attribute(&self, name: &str) -> Option<&str> {
        self.attributes.get(name)
    }

    /// Returns `true` if this styled node represents a text fragment.
    pub fn is_text(&self) -> bool {
        self.text.is_some()
    }

    /// Recursively finds a styled node matching `target_node_id`.
    pub fn find_node(&self, target_node_id: NodeId) -> Option<&StyledNode> {
        if self.node_id == Some(target_node_id) {
            return Some(self);
        }
        for child in &self.children {
            if let Some(found) = child.find_node(target_node_id) {
                return Some(found);
            }
        }
        None
    }

    /// Recursively finds a mutable styled node matching `target_node_id`.
    pub fn find_node_mut(&mut self, target_node_id: NodeId) -> Option<&mut StyledNode> {
        if self.node_id == Some(target_node_id) {
            return Some(self);
        }
        for child in &mut self.children {
            if let Some(found) = child.find_node_mut(target_node_id) {
                return Some(found);
            }
        }
        None
    }
}
