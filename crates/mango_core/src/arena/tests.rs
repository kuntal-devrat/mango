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
