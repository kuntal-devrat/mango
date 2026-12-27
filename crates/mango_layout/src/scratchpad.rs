//! Bumpalo thread-local scratchpad allocator for layout passes.
//!
//! Provides zero-nanosecond bulk deallocation and prevents heap fragmentation
//! across repeated layout passes and text calculations.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher};

use bumpalo::Bump;

/// Fast non-cryptographic integer hasher for thread-local layout scratchpad maps.
#[derive(Clone, Copy, Default)]
pub struct FastIntBuildHasher;

pub struct FastIntHasher(u64);

impl Hasher for FastIntHasher {
    #[inline]
    fn finish(&self) -> u64 {
        // Final SplitMix64 avalanche step
        let mut x = self.0;
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
        x ^ (x >> 31)
    }

    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        let mut h = self.0;
        for &b in bytes {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        self.0 = h;
    }

    #[inline]
    fn write_usize(&mut self, i: usize) {
        self.0 = (i as u64).wrapping_add(0x9e3779b97f4a7c15);
    }

    #[inline]
    fn write_u64(&mut self, i: u64) {
        self.0 = i.wrapping_add(0x9e3779b97f4a7c15);
    }

    #[inline]
    fn write_u32(&mut self, i: u32) {
        self.0 = (i as u64).wrapping_mul(0x9e3779b97f4a7c15);
    }
}

impl BuildHasher for FastIntBuildHasher {
    type Hasher = FastIntHasher;

    #[inline]
    fn build_hasher(&self) -> Self::Hasher {
        FastIntHasher(0xcbf29ce484222325)
    }
}

pub type IntrinsicWidthCache = HashMap<usize, (f32, f32), FastIntBuildHasher>;
pub type IntrinsicHeightCache = HashMap<(usize, u32), f32, FastIntBuildHasher>;

thread_local! {
    static LAYOUT_BUMP: RefCell<Bump> = RefCell::new(Bump::with_capacity(64 * 1024));
    static INTRINSIC_WIDTH_CACHE: RefCell<IntrinsicWidthCache> =
        RefCell::new(HashMap::with_capacity_and_hasher(2048, FastIntBuildHasher));
    static INTRINSIC_HEIGHT_CACHE: RefCell<IntrinsicHeightCache> =
        RefCell::new(HashMap::with_capacity_and_hasher(1024, FastIntBuildHasher));
    static IS_INTRINSIC_MEASURING: Cell<bool> = const { Cell::new(false) };
}

/// Executes a closure with a thread-local `Bump` arena, automatically resetting it on completion.
pub fn with_layout_scratchpad<R>(f: impl FnOnce(&Bump) -> R) -> R {
    INTRINSIC_WIDTH_CACHE.with(|c| c.borrow_mut().clear());
    INTRINSIC_HEIGHT_CACHE.with(|c| c.borrow_mut().clear());
    let res = LAYOUT_BUMP.with(|cell| {
        let mut bump = cell.borrow_mut();
        bump.reset();
        f(&bump)
    });
    INTRINSIC_WIDTH_CACHE.with(|c| c.borrow_mut().clear());
    INTRINSIC_HEIGHT_CACHE.with(|c| c.borrow_mut().clear());
    res
}

/// Executes a closure with the thread-local intrinsic width measurement cache.
pub fn with_intrinsic_width_cache<R>(f: impl FnOnce(&mut IntrinsicWidthCache) -> R) -> R {
    INTRINSIC_WIDTH_CACHE.with(|c| {
        let mut cache = c.borrow_mut();
        // Bound Rayon worker caches when `with_layout_scratchpad` only clears the caller thread.
        if cache.len() >= 1536 {
            cache.clear();
        }
        f(&mut cache)
    })
}

/// Executes a closure with the thread-local intrinsic height measurement cache.
pub fn with_intrinsic_height_cache<R>(f: impl FnOnce(&mut IntrinsicHeightCache) -> R) -> R {
    INTRINSIC_HEIGHT_CACHE.with(|c| {
        let mut cache = c.borrow_mut();
        if cache.len() >= 1024 {
            cache.clear();
        }
        f(&mut cache)
    })
}

/// Returns true if layout is currently in an intrinsic sizing or measuring pass.
pub fn is_intrinsic_measuring() -> bool {
    IS_INTRINSIC_MEASURING.with(|c| c.get())
}

/// Executes a closure while marking layout as currently within an intrinsic sizing pass.
pub fn with_intrinsic_measuring<R>(f: impl FnOnce() -> R) -> R {
    IS_INTRINSIC_MEASURING.with(|c| {
        let prev = c.get();
        c.set(true);
        let res = f();
        c.set(prev);
        res
    })
}
