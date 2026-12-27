//! Sparse sorted property map backed by `SmallVec` for compact property storage.

use super::id::{CSS_PROPERTY_COUNT, CssPropertyId};
use crate::values::Value;
use smallvec::SmallVec;
use std::collections::HashMap;

/// A compact enum-keyed map of CSS properties.
///
/// Backed by a sorted `SmallVec<[(CssPropertyId, Value); 8]>` so small rule
/// and style sets avoid large heap allocations while preserving deterministic
/// discriminant ordering and fast lookups.
#[derive(Debug, Clone, PartialEq)]
pub struct PropertyMap {
    entries: SmallVec<[(CssPropertyId, Value); 8]>,
}

impl Default for PropertyMap {
    fn default() -> Self {
        Self::new()
    }
}

impl PropertyMap {
    /// Creates an empty `PropertyMap`.
    pub fn new() -> Self {
        Self {
            entries: SmallVec::new(),
        }
    }

    /// Creates an empty `PropertyMap` with pre-allocated capacity.
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            entries: SmallVec::with_capacity(capacity.min(CSS_PROPERTY_COUNT)),
        }
    }

    #[inline]
    fn find_idx(&self, property: CssPropertyId) -> Result<usize, usize> {
        self.entries
            .binary_search_by_key(&(property as u16), |(id, _)| *id as u16)
    }

    /// Inserts a property and its value into the map.
    pub fn insert(&mut self, property: CssPropertyId, value: Value) -> Option<Value> {
        match self.find_idx(property) {
            Ok(idx) => Some(std::mem::replace(&mut self.entries[idx].1, value)),
            Err(idx) => {
                self.entries.insert(idx, (property, value));
                None
            }
        }
    }

    /// Gets a reference to the value for a property, if present.
    pub fn get(&self, property: CssPropertyId) -> Option<&Value> {
        self.find_idx(property).ok().map(|idx| &self.entries[idx].1)
    }

    /// Gets a mutable reference to the value for a property, if present.
    pub fn get_mut(&mut self, property: CssPropertyId) -> Option<&mut Value> {
        self.find_idx(property)
            .ok()
            .map(|idx| &mut self.entries[idx].1)
    }

    /// Removes a property from the map and returns its value.
    pub fn remove(&mut self, property: CssPropertyId) -> Option<Value> {
        self.find_idx(property)
            .ok()
            .map(|idx| self.entries.remove(idx).1)
    }

    /// Returns `true` if the map contains the specified property.
    pub fn contains(&self, property: CssPropertyId) -> bool {
        self.find_idx(property).is_ok()
    }

    /// Returns the number of properties in the map.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if the map contains no properties.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Clears all properties from the map.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Returns an iterator over property-value pairs.
    pub fn iter(&self) -> impl Iterator<Item = (&CssPropertyId, &Value)> {
        self.entries.iter().map(|(id, val)| (id, val))
    }

    /// Returns a mutable iterator over property-value pairs.
    pub fn iter_mut(&mut self) -> PropertyMapIterMut<'_> {
        PropertyMapIterMut {
            iter: self.entries.iter_mut(),
        }
    }

    /// Converts a string-based declaration map into a strongly typed `PropertyMap`.
    /// Properties that are not recognized by `CssPropertyId` are omitted.
    pub fn from_string_map(map: &HashMap<String, Value>) -> Self {
        let mut prop_map = Self::with_capacity(map.len());
        for (k, v) in map {
            if let Some(prop_id) = CssPropertyId::from_name(k) {
                prop_map.insert(prop_id, v.clone());
            }
        }
        prop_map
    }

    /// Converts this `PropertyMap` into a standard string-keyed map for backward compatibility.
    pub fn to_string_map(&self) -> HashMap<String, Value> {
        let mut map = HashMap::with_capacity(self.entries.len());
        for (id, val) in self.iter() {
            map.insert(id.name().to_string(), val.clone());
        }
        map
    }
}

/// Mutable iterator for `PropertyMap`.
pub struct PropertyMapIterMut<'a> {
    iter: std::slice::IterMut<'a, (CssPropertyId, Value)>,
}

impl<'a> Iterator for PropertyMapIterMut<'a> {
    type Item = (CssPropertyId, &'a mut Value);

    fn next(&mut self) -> Option<Self::Item> {
        self.iter.next().map(|(id, val)| (*id, val))
    }
}
