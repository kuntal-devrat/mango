//! Ancestor Bloom filter acceleration for CSS selector matching conforming to Blink/Chromium.
//!
//! Blink maintains an ancestor Bloom filter stack to reject non-matching CSS rules with
//! complex descendant combinators in single CPU instructions, avoiding sequential ancestor walks.

use mango_html::dom::{Document, NodeId};
use selectors::bloom::BloomFilter;

/// Stack-allocated ancestor Bloom filter conforming to Chromium / LayoutNG selector matching acceleration.
///
/// Maintains both a 64-bit fast bitmask for single-instruction candidate rule rejection
/// and a counting Bloom filter for zero-ancestor-walk complex descendant matching.
#[derive(Clone, Default, Debug)]
pub struct AncestorFilter {
    filter: BloomFilter,
    fast_mask: u64,
    mask_stack: Vec<u64>,
}

impl AncestorFilter {
    /// Creates a new empty ancestor filter.
    #[inline]
    pub fn new() -> Self {
        Self::default()
    }

    /// Borrows the underlying counting Bloom filter.
    #[inline]
    pub fn filter(&self) -> &BloomFilter {
        &self.filter
    }

    /// Returns the current 64-bit fast ancestor bitmask.
    #[inline]
    pub fn fast_mask(&self) -> u64 {
        self.fast_mask
    }

    /// Pushes an ancestor element onto the filter stack.
    pub fn push(&mut self, doc: &Document, node_id: NodeId) -> bool {
        let elem = crate::selectors::servo::MangoElement { node_id, doc };
        self.mask_stack.push(self.fast_mask);
        self.fast_mask |= elem.element_bloom_mask();
        elem.add_element_unique_hashes(&mut self.filter)
    }

    /// Pops an ancestor element from the filter stack.
    pub fn pop(&mut self, doc: &Document, node_id: NodeId) -> bool {
        let elem = crate::selectors::servo::MangoElement { node_id, doc };
        self.fast_mask = self.mask_stack.pop().unwrap_or(0);
        elem.remove_element_unique_hashes(&mut self.filter)
    }

    /// Reconstructs an ancestor filter for an arbitrary element by walking upward to the root.
    pub fn from_ancestors(doc: &Document, node_id: NodeId) -> Self {
        let mut af = Self::new();
        let mut cur = doc.get(node_id).and_then(|n| n.parent);
        let mut chain = Vec::new();
        while let Some(pid) = cur {
            chain.push(pid);
            cur = doc
                .get(pid)
                .and_then(|n| n.parent)
                .or_else(|| doc.get_host_for_shadow_root(pid));
        }
        for &pid in chain.iter().rev() {
            af.push(doc, pid);
        }
        af
    }
}
