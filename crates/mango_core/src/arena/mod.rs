//! A typed arena allocator for cache-friendly, index-based data structures.
//!
//! The DOM tree, style tree, and layout tree all use arenas to store nodes.
//! Nodes reference each other via `u32` indices rather than pointers or
//! `Rc<RefCell<>>`, which gives us:
//! - Cache locality (contiguous memory)
//! - Simple serialization
//! - No reference counting overhead
//! - Straightforward ownership (the arena owns everything)
//!
//! # Thread Safety
//!
//! `Arena<T>` is `Send + Sync` when `T` is, enabling parallel layout and style
//! passes. Static assertions enforce this at compile time.

use std::fmt;
use std::marker::PhantomData;
use std::ops::{Index, IndexMut};

/// A strongly-typed, generational index into an [`Arena`].
///
/// The type parameter `T` prevents mixing up indices from different arenas.
/// `Copy`, `Clone`, `PartialEq`, `Eq`, `PartialOrd`, `Ord`, and `Hash` are
/// implemented without requiring `T` to satisfy those bounds.
#[derive(Debug)]
pub struct Id<T> {
    index: u32,
    generation: u32,
    _marker: PhantomData<fn() -> T>,
}

impl<T> Copy for Id<T> {}

impl<T> Clone for Id<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> PartialEq for Id<T> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index && self.generation == other.generation
    }
}

impl<T> Eq for Id<T> {}

impl<T> PartialOrd for Id<T> {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl<T> Ord for Id<T> {
    #[inline]
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.index
            .cmp(&other.index)
            .then_with(|| self.generation.cmp(&other.generation))
    }
}

impl<T> std::hash::Hash for Id<T> {
    #[inline]
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.index.hash(state);
        self.generation.hash(state);
    }
}

impl<T> Id<T> {
    /// Creates a new `Id` from a raw index with wildcard (0) generation.
    ///
    /// Wildcard ids match any generation during arena lookups via [`Arena::get`],
    /// but maintain standard value equality (`self == other` compares exact index and generation).
    #[inline]
    pub fn from_raw(index: u32) -> Self {
        Self {
            index,
            generation: 0,
            _marker: PhantomData,
        }
    }

    /// Creates a new `Id` with an explicit index and generation.
    #[inline]
    pub fn from_raw_parts(index: u32, generation: u32) -> Self {
        Self {
            index,
            generation,
            _marker: PhantomData,
        }
    }

    /// Creates a new `Id` with an explicit index and generation. Alias for [`from_raw_parts`](Self::from_raw_parts).
    #[inline]
    pub fn new(index: u32, generation: u32) -> Self {
        Self::from_raw_parts(index, generation)
    }

    /// Returns the raw index.
    #[inline]
    pub fn raw(self) -> u32 {
        self.index
    }

    /// Returns the raw index. Alias for [`raw`](Self::raw).
    #[inline]
    pub fn index(self) -> u32 {
        self.index
    }

    /// Returns the generation of this handle.
    #[inline]
    pub fn generation(self) -> u32 {
        self.generation
    }

    /// Returns `true` if this handle has a wildcard (0) generation.
    #[inline]
    pub fn is_wildcard(self) -> bool {
        self.generation == 0
    }

    /// Returns `true` if two IDs point to the same index and either shares a generation or has a wildcard (0) generation.
    #[inline]
    pub fn matches(self, other: Self) -> bool {
        self.index == other.index
            && (self.generation == 0
                || other.generation == 0
                || self.generation == other.generation)
    }

    /// Packs this ID into a 64-bit integer `(index << 32) | generation`.
    #[inline]
    pub fn to_bits(self) -> u64 {
        ((self.index as u64) << 32) | (self.generation as u64)
    }

    /// Unpacks an ID from a 64-bit integer created with [`to_bits`](Self::to_bits).
    #[inline]
    pub fn from_bits(bits: u64) -> Self {
        Self {
            index: (bits >> 32) as u32,
            generation: (bits & 0xFFFF_FFFF) as u32,
            _marker: PhantomData,
        }
    }
}

impl<T> serde::Serialize for Id<T> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        (self.index, self.generation).serialize(serializer)
    }
}

impl<'de, T> serde::Deserialize<'de> for Id<T> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let (index, generation) = <(u32, u32)>::deserialize(deserializer)?;
        Ok(Self::from_raw_parts(index, generation))
    }
}

impl<T> fmt::Display for Id<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Id({}:gen{})", self.index, self.generation)
    }
}

#[derive(Debug, Clone)]
pub(super) struct Slot<T> {
    pub(super) value: Option<T>,
    pub(super) generation: u32,
}

/// A typed arena that stores elements contiguously and returns generational [`Id`] handles.
///
/// # Example
/// ```
/// use mango_core::arena::{Arena, Id};
///
/// let mut arena: Arena<String> = Arena::new();
/// let id = arena.alloc("hello".to_string());
/// assert_eq!(arena[id], "hello");
/// ```
#[derive(Debug, Clone)]
pub struct Arena<T> {
    pub(super) items: Vec<Slot<T>>,
    pub(super) free_list: Vec<u32>,
    pub(super) active_count: usize,
}

impl<T> Arena<T> {
    /// Creates a new, empty arena.
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            free_list: Vec::new(),
            active_count: 0,
        }
    }

    /// Creates a new arena with pre-allocated capacity.
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            items: Vec::with_capacity(capacity),
            free_list: Vec::new(),
            active_count: 0,
        }
    }

    /// Allocates a new item in the arena and returns its generational [`Id`].
    /// Reuses slots from the free list if available, bumping their generation.
    pub fn alloc(&mut self, item: T) -> Id<T> {
        if let Some(free_idx) = self.free_list.pop() {
            let slot = &mut self.items[free_idx as usize];
            let next_gen = slot.generation.wrapping_add(1);
            // Skip 0 (wildcard generation) on wrap-around to preserve handle invalidation invariants.
            slot.generation = if next_gen == 0 { 1 } else { next_gen };
            let generation = slot.generation;
            slot.value = Some(item);
            self.active_count += 1;
            Id::from_raw_parts(free_idx, generation)
        } else {
            let index = u32::try_from(self.items.len())
                .expect("Arena capacity overflow: exceeds u32::MAX elements");
            self.items.push(Slot {
                value: Some(item),
                generation: 1,
            });
            self.active_count += 1;
            Id::from_raw_parts(index, 1)
        }
    }

    /// Allocates a new item using a closure that receives the assigned [`Id`].
    /// Reuses slots from the free list if available, bumping their generation.
    pub fn alloc_with<F>(&mut self, f: F) -> Id<T>
    where
        F: FnOnce(Id<T>) -> T,
    {
        if let Some(free_idx) = self.free_list.pop() {
            let slot = &mut self.items[free_idx as usize];
            let next_gen = slot.generation.wrapping_add(1);
            slot.generation = if next_gen == 0 { 1 } else { next_gen };
            let generation = slot.generation;
            let id = Id::from_raw_parts(free_idx, generation);
            slot.value = Some(f(id));
            self.active_count += 1;
            id
        } else {
            let index = u32::try_from(self.items.len())
                .expect("Arena capacity overflow: exceeds u32::MAX elements");
            let id = Id::from_raw_parts(index, 1);
            self.items.push(Slot {
                value: Some(f(id)),
                generation: 1,
            });
            self.active_count += 1;
            id
        }
    }

    /// Frees an item in the arena, placing its slot back onto the free-list.
    ///
    /// Requires a non-wildcard ID with a matching generation. The generation is
    /// bumped in [`alloc`](Self::alloc) when the slot is recycled.
    pub fn free(&mut self, id: Id<T>) -> Option<T> {
        let slot = self.items.get_mut(id.index as usize)?;
        if id.generation == 0 || slot.generation != id.generation {
            return None; // Reject wildcard ID, stale ID, or already freed slot
        }
        if let Some(val) = slot.value.take() {
            self.free_list.push(id.index);
            self.active_count = self.active_count.saturating_sub(1);
            Some(val)
        } else {
            None
        }
    }

    /// Frees an active slot in the arena directly by index, bypassing generation matching.
    pub fn free_raw(&mut self, index: u32) -> Option<T> {
        let slot = self.items.get_mut(index as usize)?;
        if let Some(val) = slot.value.take() {
            self.free_list.push(index);
            self.active_count = self.active_count.saturating_sub(1);
            Some(val)
        } else {
            None
        }
    }

    /// Frees an active slot unless its generation has reached `max_generation`.
    ///
    /// Retired slots keep their value cleared and are deliberately kept out of
    /// the free list. This is used to preserve the validity of packed handles
    /// whose generation field is narrower than the arena's `u32` generation.
    pub fn free_raw_below_generation(&mut self, index: u32, max_generation: u32) -> Option<T> {
        let slot = self.items.get_mut(index as usize)?;
        let value = slot.value.take()?;
        self.active_count = self.active_count.saturating_sub(1);
        if slot.generation < max_generation {
            self.free_list.push(index);
        }
        Some(value)
    }

    /// Frees an active slot unless its generation has reached `max_generation`, validating generation.
    pub fn free_below_generation(&mut self, id: Id<T>, max_generation: u32) -> Option<T> {
        let slot = self.items.get_mut(id.index as usize)?;
        if id.generation == 0 || slot.generation != id.generation {
            return None;
        }
        let value = slot.value.take()?;
        self.active_count = self.active_count.saturating_sub(1);
        if slot.generation < max_generation {
            self.free_list.push(id.index);
        }
        Some(value)
    }

    /// Returns the active id at a raw slot index, including its current generation.
    #[inline]
    pub fn id_at(&self, index: u32) -> Option<Id<T>> {
        let slot = self.items.get(index as usize)?;
        slot.value.as_ref().map(|_| Id {
            index,
            generation: slot.generation,
            _marker: std::marker::PhantomData,
        })
    }

    /// Returns the generation of the slot at `index`, whether active or vacant.
    #[inline]
    pub fn slot_generation(&self, index: u32) -> Option<u32> {
        self.items.get(index as usize).map(|slot| slot.generation)
    }

    /// Returns `true` if the item at the given id is currently active (not freed or superseded).
    #[inline]
    pub fn is_alive(&self, id: Id<T>) -> bool {
        if let Some(slot) = self.items.get(id.index as usize)
            && (id.generation == 0 || slot.generation == id.generation)
        {
            return slot.value.is_some();
        }
        false
    }

    /// Returns `true` if the arena contains an active element at the given ID. Alias for [`is_alive`](Self::is_alive).
    #[inline]
    pub fn contains(&self, id: Id<T>) -> bool {
        self.is_alive(id)
    }

    /// Returns the number of active items in the arena.
    #[inline]
    pub fn len(&self) -> usize {
        self.active_count
    }

    /// Returns `true` if the arena contains no active items.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.active_count == 0
    }

    /// Returns the number of freed slots waiting to be reused.
    #[inline]
    pub fn free_slots(&self) -> usize {
        self.free_list.len()
    }

    /// Returns the total number of allocated slot positions.
    #[inline]
    pub fn total_slots(&self) -> usize {
        self.items.len()
    }

    /// Returns the total allocated slot capacity before reallocating.
    #[inline]
    pub fn capacity(&self) -> usize {
        self.items.capacity()
    }

    /// Reserves capacity for at least `additional` more elements to be allocated.
    pub fn reserve(&mut self, additional: usize) {
        self.items.reserve(additional);
    }

    /// Shrinks the capacity of the arena as much as possible.
    pub fn shrink_to_fit(&mut self) {
        self.items.shrink_to_fit();
        self.free_list.shrink_to_fit();
    }

    /// Returns a reference to the item at the given id, or `None` if out of bounds, freed, or stale.
    #[inline]
    pub fn get(&self, id: Id<T>) -> Option<&T> {
        let slot = self.items.get(id.index as usize)?;
        if id.generation == 0 || slot.generation == id.generation {
            slot.value.as_ref()
        } else {
            None
        }
    }

    /// Returns a mutable reference to the item at the given id, or `None` if out of bounds, freed, or stale.
    #[inline]
    pub fn get_mut(&mut self, id: Id<T>) -> Option<&mut T> {
        let slot = self.items.get_mut(id.index as usize)?;
        if id.generation == 0 || slot.generation == id.generation {
            slot.value.as_mut()
        } else {
            None
        }
    }

    /// Returns a reference to the item at a raw slot index, ignoring generation.
    #[inline]
    pub fn get_raw(&self, index: u32) -> Option<&T> {
        self.items.get(index as usize)?.value.as_ref()
    }

    /// Returns a mutable reference to the item at a raw slot index, ignoring generation.
    #[inline]
    pub fn get_raw_mut(&mut self, index: u32) -> Option<&mut T> {
        self.items.get_mut(index as usize)?.value.as_mut()
    }

    /// Returns immutable references to two distinct items simultaneously.
    ///
    /// Returns `None` if `a == b`, if either ID is out of bounds, freed, or stale.
    pub fn get2(&self, a: Id<T>, b: Id<T>) -> Option<(&T, &T)> {
        if a.index == b.index {
            return None;
        }
        let val_a = self.get(a)?;
        let val_b = self.get(b)?;
        Some((val_a, val_b))
    }

    /// Returns mutable references to two distinct items simultaneously.
    ///
    /// Returns `None` if `a == b`, if either ID is out of bounds, freed, or stale.
    pub fn get2_mut(&mut self, a: Id<T>, b: Id<T>) -> Option<(&mut T, &mut T)> {
        if a.index == b.index {
            return None;
        }
        let a_idx = a.index as usize;
        let b_idx = b.index as usize;
        if a_idx >= self.items.len() || b_idx >= self.items.len() {
            return None;
        }
        if a.generation != 0 && self.items[a_idx].generation != a.generation {
            return None;
        }
        if b.generation != 0 && self.items[b_idx].generation != b.generation {
            return None;
        }
        if self.items[a_idx].value.is_none() || self.items[b_idx].value.is_none() {
            return None;
        }

        if a_idx < b_idx {
            let (first, second) = self.items.split_at_mut(b_idx);
            let val_a = first[a_idx].value.as_mut()?;
            let val_b = second[0].value.as_mut()?;
            Some((val_a, val_b))
        } else {
            let (first, second) = self.items.split_at_mut(a_idx);
            let val_b = first[b_idx].value.as_mut()?;
            let val_a = second[0].value.as_mut()?;
            Some((val_a, val_b))
        }
    }

    /// Returns an iterator over all active items with their generational ids.
    #[inline]
    pub fn iter(&self) -> Iter<'_, T> {
        Iter {
            slots: &self.items,
            front: 0,
            back: self.items.len(),
            remaining: self.active_count,
        }
    }

    /// Returns a mutable iterator over all active items with their generational ids.
    #[inline]
    pub fn iter_mut(&mut self) -> IterMut<'_, T> {
        let remaining = self.active_count;
        IterMut {
            iter: self.items.iter_mut().enumerate(),
            remaining,
        }
    }

    /// Returns an iterator over references to all active values.
    #[inline]
    pub fn values(&self) -> Values<'_, T> {
        Values { iter: self.iter() }
    }

    /// Returns an iterator over mutable references to all active values.
    #[inline]
    pub fn values_mut(&mut self) -> ValuesMut<'_, T> {
        ValuesMut {
            iter: self.iter_mut(),
        }
    }

    /// Returns an iterator over active [`Id`] handles without accessing values.
    #[inline]
    pub fn ids(&self) -> Ids<'_, T> {
        Ids { iter: self.iter() }
    }

    /// Removes all items from the arena, resetting it to an empty state.
    ///
    /// This preserves the allocated capacity for reuse. Generations are
    /// **not** reset, so stale `Id` handles from before the clear remain
    /// correctly invalidated.
    pub fn clear(&mut self) {
        for slot in &mut self.items {
            slot.value = None;
        }
        self.free_list.clear();
        // Rebuild the free list from all slots so they can be reused.
        // Iterate in reverse so that the lowest indices are popped first
        // (LIFO), preserving allocation-order locality.
        for i in (0..self.items.len()).rev() {
            self.free_list.push(i as u32);
        }
        self.active_count = 0;
    }

    /// Drops all items, clears the free list, and shrinks underlying storage buffers,
    /// releasing allocated heap memory back to the allocator.
    pub fn purge(&mut self) {
        self.items.clear();
        self.items.shrink_to_fit();
        self.free_list.clear();
        self.free_list.shrink_to_fit();
        self.active_count = 0;
    }

    /// Clears the arena and returns an iterator draining all active elements.
    pub fn drain(&mut self) -> Drain<'_, T> {
        let remaining = self.active_count;
        self.active_count = 0;
        self.free_list.clear();
        for i in (0..self.items.len()).rev() {
            self.free_list.push(i as u32);
        }
        Drain {
            iter: self.items.iter_mut().enumerate(),
            remaining,
        }
    }

    /// Retains only the items for which the predicate returns `true`.
    ///
    /// Items removed by the predicate are freed and their slots added to
    /// the free list for reuse.
    pub fn retain<F>(&mut self, mut predicate: F)
    where
        F: FnMut(Id<T>, &T) -> bool,
    {
        for i in 0..self.items.len() {
            let slot = &self.items[i];
            let dominated = if let Some(ref val) = slot.value {
                let id = Id::from_raw_parts(i as u32, slot.generation);
                !predicate(id, val)
            } else {
                false
            };
            if dominated {
                self.items[i].value = None;
                self.free_list.push(i as u32);
                self.active_count = self.active_count.saturating_sub(1);
            }
        }
    }

    /// Retains only the items for which the predicate returns `true`, allowing in-place mutation.
    pub fn retain_mut<F>(&mut self, mut predicate: F)
    where
        F: FnMut(Id<T>, &mut T) -> bool,
    {
        for i in 0..self.items.len() {
            let slot = &mut self.items[i];
            let dominated = if let Some(ref mut val) = slot.value {
                let id = Id::from_raw_parts(i as u32, slot.generation);
                !predicate(id, val)
            } else {
                false
            };
            if dominated {
                self.items[i].value = None;
                self.free_list.push(i as u32);
                self.active_count = self.active_count.saturating_sub(1);
            }
        }
    }
}

impl<T> Default for Arena<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> FromIterator<T> for Arena<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let iter = iter.into_iter();
        let (lower, _) = iter.size_hint();
        let mut arena = Self::with_capacity(lower);
        for item in iter {
            arena.alloc(item);
        }
        arena
    }
}

impl<T> Extend<T> for Arena<T> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
        for item in iter {
            self.alloc(item);
        }
    }
}

impl<T> Index<Id<T>> for Arena<T> {
    type Output = T;

    #[inline]
    #[track_caller]
    fn index(&self, id: Id<T>) -> &T {
        self.get(id)
            .expect("Attempted to index a freed, stale, or unallocated Arena slot")
    }
}

impl<T> Index<&Id<T>> for Arena<T> {
    type Output = T;

    #[inline]
    #[track_caller]
    fn index(&self, id: &Id<T>) -> &T {
        self.get(*id)
            .expect("Attempted to index a freed, stale, or unallocated Arena slot")
    }
}

impl<T> IndexMut<Id<T>> for Arena<T> {
    #[inline]
    #[track_caller]
    fn index_mut(&mut self, id: Id<T>) -> &mut T {
        self.get_mut(id)
            .expect("Attempted to index a freed, stale, or unallocated Arena slot")
    }
}

impl<T> IndexMut<&Id<T>> for Arena<T> {
    #[inline]
    #[track_caller]
    fn index_mut(&mut self, id: &Id<T>) -> &mut T {
        self.get_mut(*id)
            .expect("Attempted to index a freed, stale, or unallocated Arena slot")
    }
}

impl<'a, T> IntoIterator for &'a Arena<T> {
    type Item = (Id<T>, &'a T);
    type IntoIter = Iter<'a, T>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a, T> IntoIterator for &'a mut Arena<T> {
    type Item = (Id<T>, &'a mut T);
    type IntoIter = IterMut<'a, T>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

impl<T> IntoIterator for Arena<T> {
    type Item = (Id<T>, T);
    type IntoIter = IntoIter<T>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        let remaining = self.active_count;
        IntoIter {
            iter: self.items.into_iter().enumerate(),
            remaining,
        }
    }
}

mod iter;
pub use iter::{Drain, Ids, IntoIter, Iter, IterMut, Values, ValuesMut};

// Compile-time assertions: Arena<T> is Send+Sync when T is.
const _: () = {
    struct AssertSend<T: Send>(std::marker::PhantomData<T>);
    struct AssertSync<T: Sync>(std::marker::PhantomData<T>);

    let _ = AssertSend::<Arena<String>>(std::marker::PhantomData);
    let _ = AssertSync::<Arena<String>>(std::marker::PhantomData);
    let _ = AssertSend::<Id<String>>(std::marker::PhantomData);
    let _ = AssertSync::<Id<String>>(std::marker::PhantomData);
};

#[cfg(test)]
mod tests;
