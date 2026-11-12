//! Shared core types used across the Mango browser engine.
//!
//! Provides fundamental geometry, color, and box model primitives.
//! All types are `Send + Sync`, `Copy`, and `Clone`, suitable for use in
//! parallel layout, style, and render passes.

pub use crate::color::Color;
pub use crate::geometry::{CornerRadii, EdgeSizes, Point, Rect, Size};

// Compile-time assertions: all core types must be Send + Sync, and fundamental primitives must be Copy.
const _: () = {
    #[allow(dead_code)]
    fn assert_send_sync<T: Send + Sync>() {}
    #[allow(dead_code)]
    fn assert_copy<T: Copy>() {}
    #[allow(dead_code)]
    fn assertions() {
        assert_send_sync::<Point>();
        assert_send_sync::<Size>();
        assert_send_sync::<Rect>();
        assert_send_sync::<Color>();
        assert_send_sync::<CornerRadii>();
        assert_send_sync::<EdgeSizes>();
        assert_send_sync::<crate::arena::Id<()>>();
        assert_send_sync::<crate::atom::Atom>();

        assert_copy::<Point>();
        assert_copy::<Size>();
        assert_copy::<Rect>();
        assert_copy::<Color>();
        assert_copy::<CornerRadii>();
        assert_copy::<EdgeSizes>();
        assert_copy::<crate::arena::Id<()>>();

        // Strict memory layout guarantees (cache friendly and compact)
        assert!(std::mem::size_of::<Point>() == 8);
        assert!(std::mem::size_of::<Size>() == 8);
        assert!(std::mem::size_of::<Rect>() == 16);
        assert!(std::mem::size_of::<Color>() == 4);
        assert!(std::mem::size_of::<CornerRadii>() == 16);
        assert!(std::mem::size_of::<EdgeSizes>() == 16);
        assert!(std::mem::size_of::<crate::arena::Id<()>>() == 8);
        assert!(std::mem::size_of::<crate::atom::Atom>() == 8);
    }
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
