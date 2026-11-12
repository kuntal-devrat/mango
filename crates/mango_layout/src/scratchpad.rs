//! Bumpalo thread-local scratchpad allocator for layout passes.
//!
//! Provides zero-nanosecond bulk deallocation and prevents heap fragmentation
//! across repeated layout passes and text calculations.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use bumpalo::Bump;

thread_local! {
    static LAYOUT_BUMP: RefCell<Bump> = RefCell::new(Bump::with_capacity(64 * 1024));
    static INTRINSIC_WIDTH_CACHE: RefCell<HashMap<usize, (f32, f32)>> =
        RefCell::new(HashMap::with_capacity(1024));
    static INTRINSIC_HEIGHT_CACHE: RefCell<HashMap<(usize, u32), f32>> =
        RefCell::new(HashMap::with_capacity(1024));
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
pub fn with_intrinsic_width_cache<R>(f: impl FnOnce(&mut HashMap<usize, (f32, f32)>) -> R) -> R {
    INTRINSIC_WIDTH_CACHE.with(|c| {
        let mut cache = c.borrow_mut();
        f(&mut cache)
    })
}

/// Executes a closure with the thread-local intrinsic height measurement cache.
pub fn with_intrinsic_height_cache<R>(f: impl FnOnce(&mut HashMap<(usize, u32), f32>) -> R) -> R {
    INTRINSIC_HEIGHT_CACHE.with(|c| {
        let mut cache = c.borrow_mut();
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
