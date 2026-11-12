//! Shared core types used across the Mango browser engine.
//!
//! Provides fundamental geometry, color, and box model primitives.
//! All types are `Send + Sync`, `Copy`, and `Clone`, suitable for use in
//! parallel layout, style, and render passes.

pub use crate::color::Color;
pub use crate::geometry::{CornerRadii, EdgeSizes, Point, Rect, Size};

// Compile-time assertions: all core types must be Send + Sync, and fundamental primitives must be Copy.
const _: () = {
    struct AssertSendSync<T: Send + Sync>(std::marker::PhantomData<T>);
    struct AssertCopy<T: Copy>(std::marker::PhantomData<T>);

    let _ = AssertSendSync::<Point>(std::marker::PhantomData);
    let _ = AssertSendSync::<Size>(std::marker::PhantomData);
    let _ = AssertSendSync::<Rect>(std::marker::PhantomData);
    let _ = AssertSendSync::<Color>(std::marker::PhantomData);
    let _ = AssertSendSync::<CornerRadii>(std::marker::PhantomData);
    let _ = AssertSendSync::<EdgeSizes>(std::marker::PhantomData);
    let _ = AssertSendSync::<crate::arena::Id<()>>(std::marker::PhantomData);
    let _ = AssertSendSync::<crate::atom::Atom>(std::marker::PhantomData);

    let _ = AssertCopy::<Point>(std::marker::PhantomData);
    let _ = AssertCopy::<Size>(std::marker::PhantomData);
    let _ = AssertCopy::<Rect>(std::marker::PhantomData);
    let _ = AssertCopy::<Color>(std::marker::PhantomData);
    let _ = AssertCopy::<CornerRadii>(std::marker::PhantomData);
    let _ = AssertCopy::<EdgeSizes>(std::marker::PhantomData);
    let _ = AssertCopy::<crate::arena::Id<()>>(std::marker::PhantomData);

    // Strict memory layout guarantees (cache friendly and compact)
    assert!(std::mem::size_of::<Point>() == 8);
    assert!(std::mem::size_of::<Size>() == 8);
    assert!(std::mem::size_of::<Rect>() == 16);
    assert!(std::mem::size_of::<Color>() == 12);
    assert!(std::mem::size_of::<CornerRadii>() == 16);
    assert!(std::mem::size_of::<EdgeSizes>() == 16);
    assert!(std::mem::size_of::<crate::arena::Id<()>>() == 8);
    assert!(std::mem::size_of::<crate::atom::Atom>() == 8);
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_send_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<Point>();
        assert_send_sync::<Size>();
        assert_send_sync::<Rect>();
        assert_send_sync::<Color>();
        assert_send_sync::<CornerRadii>();
        assert_send_sync::<EdgeSizes>();
        assert_send_sync::<crate::arena::Id<()>>();
        assert_send_sync::<crate::atom::Atom>();
    }

    #[test]
    fn test_primitive_sizes() {
        assert_eq!(std::mem::size_of::<Point>(), 8);
        assert_eq!(std::mem::size_of::<Size>(), 8);
        assert_eq!(std::mem::size_of::<Rect>(), 16);
        assert_eq!(std::mem::size_of::<Color>(), 12);
        assert_eq!(std::mem::size_of::<CornerRadii>(), 16);
        assert_eq!(std::mem::size_of::<EdgeSizes>(), 16);
        assert_eq!(std::mem::size_of::<crate::arena::Id<()>>(), 8);
        assert_eq!(std::mem::size_of::<crate::atom::Atom>(), 8);
    }
}
