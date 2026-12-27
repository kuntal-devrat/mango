//! Style sharing cache for deduplicating `ComputedStyle` instances across identical elements and text nodes.
//!
//! On large feeds or data-dense pages with thousands of repeated elements (e.g. news cards,
//! comments, table rows, list items), allocating a full ~2 KB `ComputedStyle` per element
//! exhausts hundreds of megabytes of memory.
//!
//! `StyleSharingCache` enables elements with identical tags, classes, attributes, pseudo states,
//! and parent styles to share a single `Arc<ComputedStyle>`, dropping style-tree memory by 80–90%.

use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use mango_core::Atom;
use mango_css::cascade::RuleIndex;
use mango_css::computed::ComputedStyle;
use mango_html::dom::{Document, ElementData, NodeId};
use smallvec::SmallVec;

/// Key uniquely identifying an element's cascaded style equivalence class.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ElementStyleKey {
    /// Pointer address of parent element's computed style (for inheritance).
    pub parent_style_ptr: usize,
    /// Element tag name (canonical lowercase).
    pub tag_name: Atom,
    /// Element id attribute, if any.
    pub id: Option<Atom>,
    /// Element class attribute, if any.
    pub class: Option<Atom>,
    /// Element inline style attribute, if any.
    pub inline_style: Option<Atom>,
    /// Remaining attributes that might affect attribute selectors.
    pub other_attributes: SmallVec<[(Atom, Atom); 2]>,
    /// Positional classification (first-child, last-child, nth-child, etc.).
    pub positional_key: u32,
    /// Signature of the element's position and its preceding element siblings, so that
    /// elements which only differ by sibling position (and by what precedes them) stay
    /// distinct for `+` / `~` matching. `0` when the page has no sibling rules.
    pub sibling_signature: u64,
    /// Hover state.
    pub is_hovered: bool,
    /// Active / mouse-down state.
    pub is_active: bool,
}

/// Cache for sharing `Arc<ComputedStyle>` across structurally identical elements and text nodes.
pub struct StyleSharingCache<'a> {
    /// Element style cache.
    element_cache: HashMap<ElementStyleKey, Arc<ComputedStyle>>,
    /// Text node style cache keyed by parent style pointer address.
    text_cache: HashMap<usize, Arc<ComputedStyle>>,
    /// Positional key cache for DOM elements.
    positional_cache: HashMap<NodeId, u32>,
    /// Per-parent fingerprints of element children, used to key sibling context.
    sibling_cache: HashMap<NodeId, SiblingFingerprints>,
    /// Node-specific style cache to avoid redundant cascade computation during sibling traversal.
    node_style_cache: HashMap<NodeId, Arc<ComputedStyle>>,
    /// Reference to author rule index for checking targeted IDs and attributes.
    rule_index: &'a RuleIndex<'a>,
    /// Whether the stylesheet index contains any positional pseudo-class rules.
    has_positional_rules: bool,
    has_first_rules: bool,
    has_first_type_rules: bool,
    has_last_rules: bool,
    has_last_type_rules: bool,
    /// Whether the stylesheet index contains any nth-child / nth-of-type rules.
    has_nth_rules: bool,
    /// Whether the stylesheet index contains any :empty pseudo-class rules.
    has_empty_rules: bool,
    /// Number of preceding element siblings that `+` chains can observe (0 = none).
    sibling_window: usize,
    /// Whether the index has rules matching on context the key cannot encode.
    sharing_unsafe_rules: bool,
    /// Total hit count.
    hits: usize,
}

impl<'a> StyleSharingCache<'a> {
    /// Creates a new style sharing cache configured for the given author stylesheet index.
    pub fn new(rule_index: &'a RuleIndex<'a>) -> Self {
        let has_first_rules = rule_index.has_first_rules;
        let has_first_type_rules = rule_index.has_first_rules;
        let has_last_rules = rule_index.has_last_rules;
        let has_last_type_rules = rule_index.has_last_rules;
        let has_nth_rules = rule_index.has_nth_rules;
        let has_empty_rules = rule_index.has_empty_rules;
        let sibling_window = rule_index.sibling_window;
        let sharing_unsafe_rules = rule_index.has_subsequent_sibling_rules
            || rule_index.has_sibling_positional_rules
            || rule_index.has_has_rules;
        let has_positional_rules =
            has_first_rules || has_last_rules || has_nth_rules || has_empty_rules;

        Self {
            element_cache: HashMap::new(),
            text_cache: HashMap::new(),
            positional_cache: HashMap::new(),
            sibling_cache: HashMap::new(),
            node_style_cache: HashMap::new(),
            rule_index,
            has_positional_rules,
            has_first_rules,
            has_first_type_rules,
            has_last_rules,
            has_last_type_rules,
            has_nth_rules,
            has_empty_rules,
            sibling_window,
            sharing_unsafe_rules,
            hits: 0,
        }
    }

    pub fn hits(&self) -> usize {
        self.hits
    }

    pub fn len(&self) -> usize {
        self.element_cache.len()
    }

    pub fn is_empty(&self) -> bool {
        self.element_cache.is_empty()
    }

    /// Computes or retrieves a shared `Arc<ComputedStyle>` for a text node inheriting from `parent_style`.
    pub fn get_or_compute_text_style(
        &mut self,
        parent_style: Option<&Arc<ComputedStyle>>,
        compute_fn: impl FnOnce() -> ComputedStyle,
    ) -> Arc<ComputedStyle> {
        let ptr = parent_style.map(|s| Arc::as_ptr(s) as usize).unwrap_or(0);

        if let Some(cached) = self.text_cache.get(&ptr) {
            return Arc::clone(cached);
        }

        let computed = Arc::new(compute_fn());
        self.text_cache.insert(ptr, Arc::clone(&computed));
        computed
    }

    /// Checks if a cached style exists for the given element key.
    pub fn get_element_style(&mut self, key: &ElementStyleKey) -> Option<Arc<ComputedStyle>> {
        if let Some(s) = self.element_cache.get(key) {
            self.hits += 1;
            Some(Arc::clone(s))
        } else {
            None
        }
    }

    /// Stores a computed style for the given element key.
    pub fn insert_element_style(&mut self, key: ElementStyleKey, style: Arc<ComputedStyle>) {
        self.element_cache.insert(key, style);
    }

    /// Retrieves the cached computed style for a specific DOM node, if previously computed.
    pub fn get_node_style(&self, node_id: NodeId) -> Option<Arc<ComputedStyle>> {
        self.node_style_cache.get(&node_id).cloned()
    }

    /// Stores the computed style for a specific DOM node.
    pub fn insert_node_style(&mut self, node_id: NodeId, style: Arc<ComputedStyle>) {
        self.node_style_cache.insert(node_id, style);
    }

    /// Builds a cache key for an element node, if eligible for style sharing.
    pub fn make_element_key(
        &mut self,
        doc: &Document,
        node_id: NodeId,
        el: &ElementData,
        parent_style: Option<&Arc<ComputedStyle>>,
    ) -> Option<ElementStyleKey> {
        // Never share style for shadow hosts or template elements
        if el.shadow_root.is_some() || el.template_contents.is_some() {
            return None;
        }

        // `~` can observe every preceding sibling, `:has()` matches on descendants, and
        // positional `+` selectors match on absolute position — none of which the key
        // encodes, so such pages fall back to computing every element.
        if self.sharing_unsafe_rules {
            return None;
        }

        let sibling_signature = if self.sibling_window > 0 {
            self.compute_sibling_signature(doc, node_id)
        } else {
            0
        };

        let parent_ptr = parent_style.map(|s| Arc::as_ptr(s) as usize).unwrap_or(0);

        let mut id = None;
        let mut class = None;
        let mut inline_style = None;
        let mut other_attrs = SmallVec::<[(Atom, Atom); 2]>::new();

        for (name, val) in &el.attributes {
            if name.eq_ignore_ascii_case("id") {
                if self.rule_index.has_id_rule(val) {
                    id = Some(Atom::from(val.as_str()));
                }
            } else if name.eq_ignore_ascii_case("class") {
                class = Some(Atom::from(val.as_str()));
            } else if name.eq_ignore_ascii_case("style") {
                inline_style = Some(Atom::from(val.as_str()));
            } else if is_style_affecting_attribute(name, self.rule_index) {
                other_attrs.push((name.clone(), Atom::from(val.as_str())));
            }
        }

        let positional_key = if self.has_positional_rules {
            self.compute_positional_key(doc, node_id, &el.tag_name)
        } else {
            0
        };

        Some(ElementStyleKey {
            parent_style_ptr: parent_ptr,
            tag_name: el.tag_name.clone(),
            id,
            class,
            inline_style,
            other_attributes: other_attrs,
            positional_key,
            sibling_signature,
            is_hovered: el.is_hovered,
            is_active: el.is_active,
        })
    }

    /// Computes the signature of the element's sibling context for `+` matching.
    ///
    /// The signature covers the `sibling_window` preceding element siblings relative to the
    /// element, each hashed by the state a compound selector can observe (tag, attributes,
    /// interaction state, `:empty`). Because it is relative, identically built rows at
    /// different positions still share one style; absolute position is deliberately left
    /// out and handled by `sharing_unsafe_rules`.
    fn compute_sibling_signature(&mut self, doc: &Document, node_id: NodeId) -> u64 {
        let Some(parent_id) = doc.get(node_id).and_then(|n| n.parent) else {
            return 0;
        };

        let sibling_window = self.sibling_window;
        let fingerprints = self.sibling_cache.entry(parent_id).or_insert_with(|| {
            let mut index_of = HashMap::new();
            let mut hashes = Vec::new();
            for child in doc.children(parent_id) {
                let mango_html::dom::NodeData::Element(ref el) = child.data else {
                    continue;
                };

                let mut hasher = DefaultHasher::new();
                el.tag_name.as_str().hash(&mut hasher);
                el.is_hovered.hash(&mut hasher);
                el.is_active.hash(&mut hasher);
                matches_empty(doc, child.id).hash(&mut hasher);
                for (name, value) in &el.attributes {
                    name.as_str().hash(&mut hasher);
                    value.as_str().hash(&mut hasher);
                }

                index_of.insert(child.id, hashes.len());
                hashes.push(hasher.finish());
            }
            SiblingFingerprints { index_of, hashes }
        });

        let Some(&index) = fingerprints.index_of.get(&node_id) else {
            return 0;
        };

        let mut hasher = DefaultHasher::new();
        for offset in 1..=sibling_window {
            match index.checked_sub(offset) {
                Some(sibling_index) => {
                    1u8.hash(&mut hasher);
                    fingerprints.hashes[sibling_index].hash(&mut hasher);
                }
                None => 0u8.hash(&mut hasher),
            }
        }
        hasher.finish()
    }

    fn compute_positional_key(&mut self, doc: &Document, node_id: NodeId, _tag: &str) -> u32 {
        let Some(parent_id) = doc.get(node_id).and_then(|n| n.parent) else {
            return 1; // Root element flag
        };

        if let Some(&k) = self.positional_cache.get(&node_id) {
            return k;
        }

        // Collect all element children of parent in order
        let mut elem_children: SmallVec<[(NodeId, &str); 16]> = SmallVec::new();
        for child in doc.children(parent_id) {
            if let mango_html::dom::NodeData::Element(ref ce) = child.data {
                elem_children.push((child.id, ce.tag_name.as_str()));
            }
        }

        let total = elem_children.len();
        let mut first_of_type = SmallVec::<[bool; 16]>::new();
        let mut last_of_type = SmallVec::<[bool; 16]>::new();
        first_of_type.resize(total, false);
        last_of_type.resize(total, false);

        if self.has_first_type_rules {
            let mut seen_tags: SmallVec<[&str; 16]> = SmallVec::new();
            for (i, &(_, child_tag)) in elem_children.iter().enumerate() {
                if !seen_tags.iter().any(|&t| t.eq_ignore_ascii_case(child_tag)) {
                    seen_tags.push(child_tag);
                    first_of_type[i] = true;
                }
            }
        }

        if self.has_last_type_rules {
            let mut seen_tags: SmallVec<[&str; 16]> = SmallVec::new();
            for (i, &(_, child_tag)) in elem_children.iter().enumerate().rev() {
                if !seen_tags.iter().any(|&t| t.eq_ignore_ascii_case(child_tag)) {
                    seen_tags.push(child_tag);
                    last_of_type[i] = true;
                }
            }
        }

        for (i, &(cid, _)) in elem_children.iter().enumerate() {
            let mut k: u32 = 0;
            let is_first = i == 0;
            let is_last = i + 1 == total;
            if self.has_first_rules && is_first {
                k |= 1 << 0;
            }
            if self.has_last_rules && is_last {
                k |= 1 << 1;
            }
            if self.has_first_type_rules && first_of_type[i] {
                k |= 1 << 2;
            }
            if self.has_last_type_rules && last_of_type[i] {
                k |= 1 << 3;
            }
            if self.has_empty_rules {
                let is_empty = doc.get(cid).and_then(|n| n.first_child).is_none();
                if is_empty {
                    k |= 1 << 4;
                }
            }
            if self.has_nth_rules {
                let parity = ((i + 1) % 2) as u32;
                let small_idx = if i < 4 { (i + 1) as u32 } else { 4 };
                k |= (parity | (small_idx << 1)) << 16;
            }
            self.positional_cache.insert(cid, k);
        }

        self.positional_cache.get(&node_id).copied().unwrap_or(0)
    }
}

/// Fingerprints of one parent's element children, used to key sibling context.
struct SiblingFingerprints {
    /// Position of each element child within its parent's element children.
    index_of: HashMap<NodeId, usize>,
    /// Hash of each element child's matching-relevant state.
    hashes: Vec<u64>,
}

/// Whether an element matches `:empty` (no element or text children; comments are ignored).
fn matches_empty(doc: &Document, node_id: NodeId) -> bool {
    for child in doc.children(node_id) {
        match child.data {
            mango_html::dom::NodeData::Element(_) | mango_html::dom::NodeData::Text(_) => {
                return false;
            }
            _ => {}
        }
    }
    true
}

fn is_style_affecting_attribute(name: &str, rule_index: &RuleIndex) -> bool {
    let lower = name.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "align"
            | "valign"
            | "width"
            | "height"
            | "bgcolor"
            | "background"
            | "border"
            | "color"
            | "cellspacing"
            | "cellpadding"
            | "hspace"
            | "vspace"
            | "dir"
            | "hidden"
            | "type"
            | "disabled"
            | "checked"
            | "selected"
            | "readonly"
            | "multiple"
            | "wrap"
            | "nowrap"
            | "clear"
            | "size"
            | "face"
            | "role"
            | "aria-hidden"
            | "open"
            | "popover"
            | "data-mango-popover-open"
            | ":popover-open"
    ) || rule_index.has_attr_rule(&lower)
}

/// Derives the normalized inline computed style for a text node from its parent element style.
pub fn derive_text_computed_style(parent_style: Option<&ComputedStyle>) -> ComputedStyle {
    let mut style = parent_style.cloned().unwrap_or_default();
    style.display = mango_css::values::Display::Inline;
    style.position = mango_css::values::Position::Static;
    style.float = mango_css::values::Float::None;
    style.clear = mango_css::values::Clear::None;

    let is_parent_inline = parent_style
        .map(|s| {
            matches!(
                s.display,
                mango_css::values::Display::Inline
                    | mango_css::values::Display::Ruby
                    | mango_css::values::Display::RubyBase
                    | mango_css::values::Display::RubyText
            )
        })
        .unwrap_or(false);
    if !is_parent_inline {
        style.vertical_align = mango_css::values::VerticalAlign::Baseline;
        style.opacity = 1.0;
        style.z_index = None;
    }

    style.background_image = None;
    style.background_color = mango_core::Color::TRANSPARENT;
    style.rare_box = None;
    style.border_top_width = 0.0;
    style.border_right_width = 0.0;
    style.border_bottom_width = 0.0;
    style.border_left_width = 0.0;
    style.margin_top = mango_css::values::Length::Px(0.0);
    style.margin_right = mango_css::values::Length::Px(0.0);
    style.margin_bottom = mango_css::values::Length::Px(0.0);
    style.margin_left = mango_css::values::Length::Px(0.0);
    style.padding_top = mango_css::values::Length::Px(0.0);
    style.padding_right = mango_css::values::Length::Px(0.0);
    style.padding_bottom = mango_css::values::Length::Px(0.0);
    style.padding_left = mango_css::values::Length::Px(0.0);
    style.width = mango_css::values::Length::Auto;
    style.height = mango_css::values::Length::Auto;
    style.min_width = mango_css::values::Length::Auto;
    style.min_height = mango_css::values::Length::Auto;
    style.max_width = mango_css::values::Length::Auto;
    style.max_height = mango_css::values::Length::Auto;

    style
}
