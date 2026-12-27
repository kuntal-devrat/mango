use super::{Id, Slot};

/// An iterator over the active items and IDs in an [`Arena`].
#[derive(Clone, Debug)]
pub struct Iter<'a, T> {
    pub(super) slots: &'a [Slot<T>],
    pub(super) front: usize,
    pub(super) back: usize,
    pub(super) remaining: usize,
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
    pub(super) iter: std::iter::Enumerate<std::slice::IterMut<'a, Slot<T>>>,
    pub(super) remaining: usize,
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
    pub(super) iter: std::iter::Enumerate<std::vec::IntoIter<Slot<T>>>,
    pub(super) remaining: usize,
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
    pub(super) iter: Iter<'a, T>,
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
    pub(super) iter: IterMut<'a, T>,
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
    pub(super) iter: Iter<'a, T>,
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
    pub(super) iter: std::iter::Enumerate<std::slice::IterMut<'a, Slot<T>>>,
    pub(super) remaining: usize,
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

impl<'a, T> Drop for Drain<'a, T> {
    fn drop(&mut self) {
        // Ensure every remaining slot is emptied so `Arena::active_count == 0`
        // and `free_list` stay consistent even if `Drain` is dropped early.
        for (_, slot) in self.iter.by_ref() {
            slot.value = None;
        }
        self.remaining = 0;
    }
}
