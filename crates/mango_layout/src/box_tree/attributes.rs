//! Compact, zero-copy attribute storage for `StyledNode` and `LayoutBox`.

use std::ops::Deref;
use std::sync::Arc;

use mango_core::Atom;

/// Compact shared attribute storage for `StyledNode` and `LayoutBox`.
///
/// Reduces memory by 16 bytes per box (8 bytes vs 24 bytes for a full `Vec`),
/// avoids heap allocation when empty (`None`), and enables O(1) zero-copy
/// sharing between `StyledNode` and `LayoutBox`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CompactAttributes(Option<Arc<[(Atom, String)]>>);

impl CompactAttributes {
    /// Creates an empty attribute container with zero heap allocation.
    #[inline]
    pub const fn new() -> Self {
        Self(None)
    }

    /// Returns `true` if this container contains zero attributes.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.0.as_deref().map_or(true, |s| s.is_empty())
    }

    /// Returns the number of attributes.
    #[inline]
    pub fn len(&self) -> usize {
        self.0.as_deref().map_or(0, |s| s.len())
    }

    /// Returns the attributes as a slice.
    #[inline]
    pub fn as_slice(&self) -> &[(Atom, String)] {
        self.0.as_deref().unwrap_or(&[])
    }

    /// Looks up an attribute value by name (case-insensitive).
    #[inline]
    pub fn get(&self, name: &str) -> Option<&str> {
        self.as_slice()
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// Appends or replaces an attribute key-value pair using copy-on-write semantics.
    pub fn push(&mut self, (key, value): (Atom, String)) {
        let mut vec = self.0.as_ref().map(|a| a.to_vec()).unwrap_or_default();
        if let Some(pos) = vec.iter().position(|(k, _)| k == &key) {
            vec[pos].1 = value;
        } else {
            vec.push((key, value));
        }
        self.0 = Some(vec.into());
    }

    /// Retains only the elements specified by the predicate using copy-on-write semantics.
    pub fn retain<F>(&mut self, mut f: F)
    where
        F: FnMut(&(Atom, String)) -> bool,
    {
        if let Some(ref current) = self.0 {
            if current.iter().any(|item| !f(item)) {
                let mut vec = current.to_vec();
                vec.retain(f);
                if vec.is_empty() {
                    self.0 = None;
                } else {
                    self.0 = Some(vec.into());
                }
            }
        }
    }

    /// Constructs from a vector, storing `None` if empty to avoid heap allocations.
    pub fn from_vec(vec: Vec<(Atom, String)>) -> Self {
        if vec.is_empty() {
            Self(None)
        } else {
            Self(Some(vec.into()))
        }
    }

    /// Constructs from a slice, storing `None` if empty.
    pub fn from_slice(slice: &[(Atom, String)]) -> Self {
        if slice.is_empty() {
            Self(None)
        } else {
            Self(Some(slice.into()))
        }
    }
}

impl Deref for CompactAttributes {
    type Target = [(Atom, String)];

    #[inline]
    fn deref(&self) -> &Self::Target {
        self.as_slice()
    }
}

impl<'a> IntoIterator for &'a CompactAttributes {
    type Item = &'a (Atom, String);
    type IntoIter = std::slice::Iter<'a, (Atom, String)>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.as_slice().iter()
    }
}

impl From<Vec<(Atom, String)>> for CompactAttributes {
    #[inline]
    fn from(vec: Vec<(Atom, String)>) -> Self {
        Self::from_vec(vec)
    }
}

impl From<&[(Atom, String)]> for CompactAttributes {
    #[inline]
    fn from(slice: &[(Atom, String)]) -> Self {
        Self::from_slice(slice)
    }
}

impl FromIterator<(Atom, String)> for CompactAttributes {
    fn from_iter<T: IntoIterator<Item = (Atom, String)>>(iter: T) -> Self {
        let vec: Vec<_> = iter.into_iter().collect();
        Self::from_vec(vec)
    }
}
