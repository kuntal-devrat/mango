//! Compact, zero-copy attribute storage for `StyledNode` and `LayoutBox`.

use std::ops::Deref;
use std::sync::Arc;

use mango_core::Atom;

#[derive(Clone)]
struct SingleAttrEntry {
    atom: Atom,
    val: String,
    arc: Arc<[(Atom, String)]>,
}

thread_local! {
    static SINGLE_ATTR_CACHE: std::cell::RefCell<[Option<SingleAttrEntry>; 256]> =
        const { std::cell::RefCell::new([const { None }; 256]) };
}

fn get_or_intern_single_attr(atom: &Atom, val: &str) -> Arc<[(Atom, String)]> {
    let mut h = atom.precomputed_hash() as u64;
    for &b in val.as_bytes() {
        h = (h ^ (b as u64)).wrapping_mul(0x100000001b3);
    }
    let idx = ((h ^ (h >> 16)) as usize) % 256;

    SINGLE_ATTR_CACHE.with(|cache| {
        let mut borrowed = cache.borrow_mut();
        if let Some(entry) = &borrowed[idx] {
            if entry.atom == *atom && entry.val == val {
                return Arc::clone(&entry.arc);
            }
        }
        let arc: Arc<[(Atom, String)]> = vec![(atom.clone(), val.to_string())].into();
        borrowed[idx] = Some(SingleAttrEntry {
            atom: atom.clone(),
            val: val.to_string(),
            arc: Arc::clone(&arc),
        });
        arc
    })
}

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
        self.0.as_deref().is_none_or(|s| s.is_empty())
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
        if let Some(pos) = vec.iter().position(|(k, _)| k == key) {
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
    pub fn from_vec(mut vec: Vec<(Atom, String)>) -> Self {
        if vec.is_empty() {
            Self(None)
        } else if vec.len() == 1
            && let Some((k, v)) = vec.pop()
        {
            Self(Some(get_or_intern_single_attr(&k, &v)))
        } else {
            Self(Some(vec.into()))
        }
    }

    /// Constructs from a slice, storing `None` if empty.
    pub fn from_slice(slice: &[(Atom, String)]) -> Self {
        if slice.is_empty() {
            Self(None)
        } else if slice.len() == 1 {
            Self(Some(get_or_intern_single_attr(&slice[0].0, &slice[0].1)))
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
