//! Lightweight, deduplicated string atom backed by `string_cache`.
//!
//! Inline storage handles strings up to 7 bytes with zero heap allocation.
//! Longer strings are deduplicated in a thread-safe global pool.

use std::borrow::{Borrow, Cow};
use std::fmt;
use std::ops::Deref;

/// A lightweight, deduplicated string atom backed by `string_cache`.
///
/// Inline storage handles strings up to 7 bytes without any heap allocation.
/// Longer strings are interned in a shared global pool.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Atom(pub string_cache::DefaultAtom);

impl Atom {
    /// Creates a new `Atom` from any string-like reference.
    #[inline]
    pub fn new(s: impl AsRef<str>) -> Self {
        Self(string_cache::DefaultAtom::from(s.as_ref()))
    }

    /// Returns an interned empty string atom `""`.
    #[inline]
    pub fn empty() -> Self {
        Self(string_cache::DefaultAtom::from(""))
    }

    /// Returns a string slice view of this atom.
    #[inline]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns the length of this atom in bytes.
    #[inline]
    pub fn len(&self) -> usize {
        self.as_str().len()
    }

    /// Returns `true` if this atom contains zero bytes.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.as_str().is_empty()
    }
    /// Returns a byte slice view of this atom.
    #[inline]
    pub fn as_bytes(&self) -> &[u8] {
        self.as_str().as_bytes()
    }

    /// Returns the precomputed 32-bit hash for Bloom filter element and selector matching.
    #[inline]
    pub fn precomputed_hash(&self) -> u32 {
        use precomputed_hash::PrecomputedHash;
        self.0.precomputed_hash()
    }
}

impl precomputed_hash::PrecomputedHash for Atom {
    #[inline]
    fn precomputed_hash(&self) -> u32 {
        self.0.precomputed_hash()
    }
}

impl Deref for Atom {
    type Target = str;

    #[inline]
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl AsRef<str> for Atom {
    #[inline]
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl Borrow<str> for Atom {
    #[inline]
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl From<&str> for Atom {
    #[inline]
    fn from(s: &str) -> Self {
        Self(string_cache::DefaultAtom::from(s))
    }
}

impl From<String> for Atom {
    #[inline]
    fn from(s: String) -> Self {
        Self(string_cache::DefaultAtom::from(s))
    }
}

impl From<&String> for Atom {
    #[inline]
    fn from(s: &String) -> Self {
        Self(string_cache::DefaultAtom::from(s.as_str()))
    }
}

impl From<Box<str>> for Atom {
    #[inline]
    fn from(s: Box<str>) -> Self {
        Self(string_cache::DefaultAtom::from(&*s))
    }
}

impl<'a> From<Cow<'a, str>> for Atom {
    #[inline]
    fn from(s: Cow<'a, str>) -> Self {
        Self(string_cache::DefaultAtom::from(&*s))
    }
}

impl From<char> for Atom {
    #[inline]
    fn from(c: char) -> Self {
        let mut buf = [0u8; 4];
        Self::from(c.encode_utf8(&mut buf) as &str)
    }
}

impl From<&Atom> for Atom {
    #[inline]
    fn from(atom: &Atom) -> Self {
        atom.clone()
    }
}

impl From<string_cache::DefaultAtom> for Atom {
    #[inline]
    fn from(atom: string_cache::DefaultAtom) -> Self {
        Self(atom)
    }
}

impl PartialEq<&str> for Atom {
    #[inline]
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl PartialEq<str> for Atom {
    #[inline]
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<String> for Atom {
    #[inline]
    fn eq(&self, other: &String) -> bool {
        self.as_str() == other.as_str()
    }
}

impl PartialEq<&String> for Atom {
    #[inline]
    fn eq(&self, other: &&String) -> bool {
        self.as_str() == other.as_str()
    }
}

impl PartialEq<Box<str>> for Atom {
    #[inline]
    fn eq(&self, other: &Box<str>) -> bool {
        self.as_str() == &**other
    }
}

impl<'a> PartialEq<Cow<'a, str>> for Atom {
    #[inline]
    fn eq(&self, other: &Cow<'a, str>) -> bool {
        self.as_str() == other.as_ref()
    }
}

impl<'a> PartialEq<Atom> for Cow<'a, str> {
    #[inline]
    fn eq(&self, other: &Atom) -> bool {
        self.as_ref() == other.as_str()
    }
}

impl PartialEq<&Atom> for Atom {
    #[inline]
    fn eq(&self, other: &&Atom) -> bool {
        self == *other
    }
}

impl PartialEq<Atom> for &Atom {
    #[inline]
    fn eq(&self, other: &Atom) -> bool {
        *self == other
    }
}

impl PartialEq<Atom> for &str {
    #[inline]
    fn eq(&self, other: &Atom) -> bool {
        *self == other.as_str()
    }
}

impl PartialEq<Atom> for str {
    #[inline]
    fn eq(&self, other: &Atom) -> bool {
        self == other.as_str()
    }
}

impl PartialEq<Atom> for String {
    #[inline]
    fn eq(&self, other: &Atom) -> bool {
        self.as_str() == other.as_str()
    }
}

impl fmt::Debug for Atom {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Atom({:?})", self.as_str())
    }
}

impl fmt::Display for Atom {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl serde::Serialize for Atom {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(self.as_str())
    }
}

struct AtomVisitor;

impl<'de> serde::de::Visitor<'de> for AtomVisitor {
    type Value = Atom;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a string for Atom")
    }

    #[inline]
    fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
    where
        E: serde::de::Error,
    {
        Ok(Atom::from(v))
    }

    #[inline]
    fn visit_borrowed_str<E>(self, v: &'de str) -> Result<Self::Value, E>
    where
        E: serde::de::Error,
    {
        Ok(Atom::from(v))
    }

    #[inline]
    fn visit_string<E>(self, v: String) -> Result<Self::Value, E>
    where
        E: serde::de::Error,
    {
        Ok(Atom::from(v))
    }
}

impl<'de> serde::Deserialize<'de> for Atom {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserializer.deserialize_str(AtomVisitor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_atom_basic_operations() {
        let a = Atom::from("div");
        assert_eq!(a, "div");
        assert_eq!(&*a, "div");
        assert_eq!(a.as_str(), "div");
        assert_eq!(a.as_ref(), "div");
        assert_eq!("div", a);
        assert_eq!(a, "div".to_string());
        assert_eq!(a, Atom::from("div"));
        assert_ne!(a, "span");

        // Inline <= 7 byte storage
        assert_eq!(std::mem::size_of::<Atom>(), 8);

        // Extended conversions and helpers
        let empty = Atom::empty();
        assert!(empty.is_empty());
        assert_eq!(empty.len(), 0);

        let cow = Cow::Borrowed("hello");
        let atom_cow = Atom::from(cow);
        assert_eq!(atom_cow, "hello");

        let boxed_str: Box<str> = "world".into();
        let atom_box = Atom::from(boxed_str);
        assert_eq!(atom_box, "world");

        let atom_char = Atom::from('x');
        assert_eq!(atom_char, "x");

        // Serde round trip
        let json = serde_json::to_string(&a).unwrap();
        assert_eq!(json, "\"div\"");
        let de: Atom = serde_json::from_str(&json).unwrap();
        assert_eq!(de, a);
    }
}
