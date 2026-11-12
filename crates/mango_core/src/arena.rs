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
struct Slot<T> {
    value: Option<T>,
    generation: u32,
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
    items: Vec<Slot<T>>,
    free_list: Vec<u32>,
    active_count: usize,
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

/// An iterator over the active items and IDs in an [`Arena`].
#[derive(Clone, Debug)]
pub struct Iter<'a, T> {
    slots: &'a [Slot<T>],
    front: usize,
    back: usize,
    remaining: usize,
}

impl<'a, T> Iterator for Iter<'a, T> {
    type Item = (Id<T>, &'a T);

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        while self.front < self.back {
            let idx = self.front;
            self.front += 1;
            let slot = &self.slots[idx];
            if let Some(ref val) = slot.value {
                self.remaining = self.remaining.saturating_sub(1);
                return Some((Id::from_raw_parts(idx as u32, slot.generation), val));
            }
        }
        None
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.remaining, Some(self.remaining))
    }
}

impl<'a, T> DoubleEndedIterator for Iter<'a, T> {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        while self.back > self.front {
            self.back -= 1;
            let slot = &self.slots[self.back];
            if let Some(ref val) = slot.value {
                self.remaining = self.remaining.saturating_sub(1);
                return Some((Id::from_raw_parts(self.back as u32, slot.generation), val));
            }
        }
        None
    }
}

impl<'a, T> ExactSizeIterator for Iter<'a, T> {
    #[inline]
    fn len(&self) -> usize {
        self.remaining
    }
}

impl<'a, T> std::iter::FusedIterator for Iter<'a, T> {}

/// A mutable iterator over the active items and IDs in an [`Arena`].
pub struct IterMut<'a, T> {
    iter: std::iter::Enumerate<std::slice::IterMut<'a, Slot<T>>>,
    remaining: usize,
}

impl<'a, T> Iterator for IterMut<'a, T> {
    type Item = (Id<T>, &'a mut T);

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        for (idx, slot) in self.iter.by_ref() {
            let generation = slot.generation;
            if let Some(ref mut val) = slot.value {
                self.remaining = self.remaining.saturating_sub(1);
                return Some((Id::from_raw_parts(idx as u32, generation), val));
            }
        }
        None
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.remaining, Some(self.remaining))
    }
}

impl<'a, T> DoubleEndedIterator for IterMut<'a, T> {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        while let Some((idx, slot)) = self.iter.next_back() {
            let generation = slot.generation;
            if let Some(ref mut val) = slot.value {
                self.remaining = self.remaining.saturating_sub(1);
                return Some((Id::from_raw_parts(idx as u32, generation), val));
            }
        }
        None
    }
}

impl<'a, T> ExactSizeIterator for IterMut<'a, T> {
    #[inline]
    fn len(&self) -> usize {
        self.remaining
    }
}

impl<'a, T> std::iter::FusedIterator for IterMut<'a, T> {}

/// An owning iterator over the active items and IDs in an [`Arena`].
pub struct IntoIter<T> {
    iter: std::iter::Enumerate<std::vec::IntoIter<Slot<T>>>,
    remaining: usize,
}

impl<T> Iterator for IntoIter<T> {
    type Item = (Id<T>, T);

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        for (idx, mut slot) in self.iter.by_ref() {
            let generation = slot.generation;
            if let Some(val) = slot.value.take() {
                self.remaining = self.remaining.saturating_sub(1);
                return Some((Id::from_raw_parts(idx as u32, generation), val));
            }
        }
        None
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.remaining, Some(self.remaining))
    }
}

impl<T> DoubleEndedIterator for IntoIter<T> {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        while let Some((idx, mut slot)) = self.iter.next_back() {
            let generation = slot.generation;
            if let Some(val) = slot.value.take() {
                self.remaining = self.remaining.saturating_sub(1);
                return Some((Id::from_raw_parts(idx as u32, generation), val));
            }
        }
        None
    }
}

impl<T> ExactSizeIterator for IntoIter<T> {
    #[inline]
    fn len(&self) -> usize {
        self.remaining
    }
}

impl<T> std::iter::FusedIterator for IntoIter<T> {}

/// An iterator over references to values in an [`Arena`].
#[derive(Clone, Debug)]
pub struct Values<'a, T> {
    iter: Iter<'a, T>,
}

impl<'a, T> Iterator for Values<'a, T> {
    type Item = &'a T;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        self.iter.next().map(|(_, v)| v)
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.iter.size_hint()
    }
}

impl<'a, T> DoubleEndedIterator for Values<'a, T> {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        self.iter.next_back().map(|(_, v)| v)
    }
}

impl<'a, T> ExactSizeIterator for Values<'a, T> {
    #[inline]
    fn len(&self) -> usize {
        self.iter.len()
    }
}

impl<'a, T> std::iter::FusedIterator for Values<'a, T> {}

/// An iterator over mutable references to values in an [`Arena`].
pub struct ValuesMut<'a, T> {
    iter: IterMut<'a, T>,
}

impl<'a, T> Iterator for ValuesMut<'a, T> {
    type Item = &'a mut T;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        self.iter.next().map(|(_, v)| v)
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.iter.size_hint()
    }
}

impl<'a, T> DoubleEndedIterator for ValuesMut<'a, T> {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        self.iter.next_back().map(|(_, v)| v)
    }
}

impl<'a, T> ExactSizeIterator for ValuesMut<'a, T> {
    #[inline]
    fn len(&self) -> usize {
        self.iter.len()
    }
}

impl<'a, T> std::iter::FusedIterator for ValuesMut<'a, T> {}

/// An iterator over active [`Id`] handles in an [`Arena`].
#[derive(Clone, Debug)]
pub struct Ids<'a, T> {
    iter: Iter<'a, T>,
}

impl<'a, T> Iterator for Ids<'a, T> {
    type Item = Id<T>;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        self.iter.next().map(|(id, _)| id)
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.iter.size_hint()
    }
}

impl<'a, T> DoubleEndedIterator for Ids<'a, T> {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        self.iter.next_back().map(|(id, _)| id)
    }
}

impl<'a, T> ExactSizeIterator for Ids<'a, T> {
    #[inline]
    fn len(&self) -> usize {
        self.iter.len()
    }
}

impl<'a, T> std::iter::FusedIterator for Ids<'a, T> {}

/// A draining iterator over items in an [`Arena`].
pub struct Drain<'a, T> {
    iter: std::iter::Enumerate<std::slice::IterMut<'a, Slot<T>>>,
    remaining: usize,
}

impl<'a, T> Iterator for Drain<'a, T> {
    type Item = (Id<T>, T);

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        for (idx, slot) in self.iter.by_ref() {
            let generation = slot.generation;
            if let Some(val) = slot.value.take() {
                self.remaining = self.remaining.saturating_sub(1);
                return Some((Id::from_raw_parts(idx as u32, generation), val));
            }
        }
        None
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.remaining, Some(self.remaining))
    }
}

impl<'a, T> DoubleEndedIterator for Drain<'a, T> {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        while let Some((idx, slot)) = self.iter.next_back() {
            let generation = slot.generation;
            if let Some(val) = slot.value.take() {
                self.remaining = self.remaining.saturating_sub(1);
                return Some((Id::from_raw_parts(idx as u32, generation), val));
            }
        }
        None
    }
}

impl<'a, T> ExactSizeIterator for Drain<'a, T> {
    #[inline]
    fn len(&self) -> usize {
        self.remaining
    }
}

impl<'a, T> std::iter::FusedIterator for Drain<'a, T> {}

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
mod tests {
    use super::*;
    use std::collections::{BTreeSet, HashSet};

    #[test]
    fn test_arena_alloc_and_access() {
        let mut arena = Arena::new();
        let id1 = arena.alloc(42);
        let id2 = arena.alloc(99);

        assert_eq!(arena[id1], 42);
        assert_eq!(arena[id2], 99);
        assert_eq!(arena.len(), 2);
    }

    #[test]
    fn test_arena_get_out_of_bounds() {
        let arena: Arena<i32> = Arena::new();
        let bad_id = Id::from_raw(999);
        assert!(arena.get(bad_id).is_none());
    }

    #[test]
    fn test_arena_mutation() {
        let mut arena = Arena::new();
        let id = arena.alloc("hello".to_string());
        arena[id] = "world".to_string();
        assert_eq!(arena[id], "world");
    }

    #[test]
    fn test_arena_iter() {
        let mut arena = Arena::new();
        arena.alloc(10);
        arena.alloc(20);
        arena.alloc(30);

        let values: Vec<i32> = arena.iter().map(|(_, v)| *v).collect();
        assert_eq!(values, vec![10, 20, 30]);

        let plain_values: Vec<i32> = arena.values().copied().collect();
        assert_eq!(plain_values, vec![10, 20, 30]);
    }

    #[test]
    fn test_arena_free_and_slot_recycling() {
        let mut arena = Arena::new();
        let _a = arena.alloc("first");
        let b = arena.alloc("second");
        let _c = arena.alloc("third");
        assert_eq!(arena.len(), 3);
        assert_eq!(arena.total_slots(), 3);

        // Free slot b
        let freed_b = arena.free(b);
        assert_eq!(freed_b, Some("second"));
        assert_eq!(arena.len(), 2);
        assert_eq!(arena.free_slots(), 1);
        assert!(!arena.is_alive(b));
        assert!(arena.get(b).is_none());

        // Allocate a new item — should recycle slot b
        let d = arena.alloc("recycled");
        assert_eq!(d.raw(), b.raw(), "Should reuse the freed slot index");
        assert_ne!(
            d.generation(),
            b.generation(),
            "Generations must differ to invalidate stale handles"
        );
        assert_eq!(arena[d], "recycled");
        assert!(
            arena.get(b).is_none(),
            "Stale handle b must not access newly recycled item d"
        );
        assert_eq!(arena.len(), 3);
        assert_eq!(arena.free_slots(), 0);
        assert_eq!(arena.total_slots(), 3, "No new slot allocation needed");
    }

    #[test]
    fn test_arena_free_rejects_wildcard() {
        let mut arena = Arena::new();
        let id = arena.alloc("item");
        assert_eq!(arena.len(), 1);

        // Attempting to free with a wildcard generation should be rejected
        let wildcard_id = Id::from_raw(id.raw());
        assert_eq!(arena.free(wildcard_id), None);
        assert_eq!(arena.len(), 1);
        assert!(arena.is_alive(id));

        // Freeing with the exact id succeeds
        assert_eq!(arena.free(id), Some("item"));
        assert_eq!(arena.len(), 0);
    }

    #[test]
    fn test_arena_get2_mut() {
        let mut arena = Arena::new();
        let a = arena.alloc(10);
        let b = arena.alloc(20);

        // Disjoint borrow succeeds
        if let Some((val_a, val_b)) = arena.get2_mut(a, b) {
            *val_a += 1;
            *val_b += 2;
        } else {
            panic!("Expected get2_mut to succeed for distinct slots");
        }

        assert_eq!(arena[a], 11);
        assert_eq!(arena[b], 22);

        // Same ID returns None
        assert!(arena.get2_mut(a, a).is_none());

        // Stale or invalid ID returns None
        let bad = Id::from_raw_parts(999, 1);
        assert!(arena.get2_mut(a, bad).is_none());
    }

    #[test]
    fn test_id_transitivity_and_hash() {
        let a = Id::<i32>::from_raw_parts(1, 1);
        let b = Id::<i32>::from_raw_parts(1, 1);
        let c = Id::<i32>::from_raw_parts(1, 2);
        let wildcard = Id::<i32>::from_raw(1);

        // Exact equality is transitive: a == b, a != c, b != c
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert_ne!(a, wildcard);

        // Wildcard matching is performed explicitly via .matches()
        assert!(a.matches(wildcard));
        assert!(wildcard.matches(c));
        assert!(!a.matches(Id::<i32>::from_raw_parts(2, 1)));

        // HashSet lookup works strictly and consistently
        let mut set = HashSet::new();
        set.insert(a);
        assert!(set.contains(&b));
        assert!(!set.contains(&c));
        assert!(!set.contains(&wildcard));

        // BTreeSet ordering works
        let mut tree = BTreeSet::new();
        tree.insert(c);
        tree.insert(a);
        let sorted: Vec<_> = tree.into_iter().collect();
        assert_eq!(sorted, vec![a, c]);
    }

    #[test]
    fn test_arena_clear() {
        let mut arena = Arena::new();
        let a = arena.alloc("one");
        let _b = arena.alloc("two");
        arena.clear();
        assert_eq!(arena.len(), 0);
        assert!(arena.is_empty());
        assert!(arena.get(a).is_none());
        // Slots are preserved for reuse
        assert_eq!(arena.total_slots(), 2);
        assert_eq!(arena.free_slots(), 2);
        // New allocation reuses slot
        let c = arena.alloc("three");
        assert_eq!(arena[c], "three");
        assert_eq!(arena.len(), 1);
    }

    #[test]
    fn test_arena_retain() {
        let mut arena = Arena::new();
        arena.alloc(1);
        arena.alloc(2);
        arena.alloc(3);
        arena.alloc(4);
        arena.retain(|_, &v| v % 2 == 0);
        assert_eq!(arena.len(), 2);
        let values: Vec<i32> = arena.iter().map(|(_, v)| *v).collect();
        assert_eq!(values, vec![2, 4]);
    }

    #[test]
    fn test_id_display() {
        let id: Id<i32> = Id::from_raw_parts(42, 3);
        assert_eq!(format!("{id}"), "Id(42:gen3)");
    }

    #[test]
    fn test_capacity_and_shrink() {
        let mut arena = Arena::with_capacity(100);
        assert!(arena.capacity() >= 100);
        arena.alloc("test");
        arena.shrink_to_fit();
        assert!(arena.capacity() >= 1);
    }

    #[test]
    fn test_purge() {
        let mut arena = Arena::with_capacity(100);
        arena.alloc("test");
        arena.purge();
        assert_eq!(arena.len(), 0);
        assert_eq!(arena.capacity(), 0);
    }

    #[test]
    fn test_send_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<Arena<i32>>();
        assert_send_sync::<Id<i32>>();
    }

    #[test]
    fn test_arena_drain_and_into_iter() {
        let mut arena = Arena::new();
        let a = arena.alloc(100);
        let b = arena.alloc(200);

        let drained: Vec<_> = arena.drain().collect();
        assert_eq!(drained, vec![(a, 100), (b, 200)]);
        assert!(arena.is_empty());
        assert_eq!(arena.total_slots(), 2);
        assert_eq!(arena.free_slots(), 2);

        let arena2 = Arena::from_iter(vec![1, 2, 3]);
        assert_eq!(arena2.len(), 3);
        let mut sum = 0;
        for (_, val) in arena2 {
            sum += val;
        }
        assert_eq!(sum, 6);
    }

    #[test]
    fn test_id_bits_and_serde() {
        let id: Id<String> = Id::from_raw_parts(1234, 5678);
        let bits = id.to_bits();
        let decoded = Id::<String>::from_bits(bits);
        assert_eq!(id, decoded);

        let json = serde_json::to_string(&id).unwrap();
        let de: Id<String> = serde_json::from_str(&json).unwrap();
        assert_eq!(id, de);
    }

    #[test]
    fn test_retain_mut_and_ids() {
        let mut arena = Arena::new();
        let id1 = arena.alloc(1);
        let id2 = arena.alloc(2);
        let id3 = arena.alloc(3);

        let ids: Vec<_> = arena.ids().collect();
        assert_eq!(ids, vec![id1, id2, id3]);

        arena.retain_mut(|_, v| {
            if *v % 2 == 1 {
                *v *= 10;
                true
            } else {
                false
            }
        });

        assert_eq!(arena.len(), 2);
        assert_eq!(arena[id1], 10);
        assert!(arena.get(id2).is_none());
        assert_eq!(arena[id3], 30);
    }

    #[test]
    fn test_get_raw_and_get2() {
        let mut arena = Arena::new();
        let a = arena.alloc("hello");
        let b = arena.alloc("world");

        assert_eq!(arena.get_raw(a.raw()), Some(&"hello"));
        assert_eq!(arena.get_raw(999), None);
        assert_eq!(arena.get2(a, b), Some((&"hello", &"world")));
        assert_eq!(arena.get2(a, a), None);
    }
}
