//! # mango_core
//!
//! Core types, geometry primitives, color types, string interning, and arena allocators
//! shared across all Mango browser engine crates. It depends on `string_cache`
//! for atoms and `serde` for serialization support.
//!
//! The geometry and color value types are `Send + Sync`, enabling parallel
//! processing across parsing, style resolution, layout, and rendering phases.
//! Compile-time assertions enforce these bounds for those value types.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod arena;
pub mod atom;
pub mod color;
pub mod encoding;
pub mod geometry;
pub mod types;

pub use arena::{Arena, Id, Ids, IntoIter, Iter, IterMut, Values, ValuesMut};
pub use atom::Atom;
pub use color::Color;
pub use encoding::{base64_decode, base64_encode, html_escape};
pub use geometry::{CornerRadii, EdgeSizes, Point, Rect, Size};

use std::sync::{Arc, OnceLock};

/// Thread-safe callback to wake up the browser event loop.
pub type EventLoopWaker = Arc<dyn Fn() + Send + Sync>;

static EVENT_LOOP_WAKER: OnceLock<EventLoopWaker> = OnceLock::new();

/// Registers the process-wide event loop waker.
///
/// Registration is one-shot; later calls are ignored. Applications with more
/// than one independently managed event loop should use per-loop ownership
/// instead of this process-wide hook.
pub fn register_event_loop_waker(waker: EventLoopWaker) {
    let _ = EVENT_LOOP_WAKER.set(waker);
}

/// Returns `true` if an event loop waker has been registered.
pub fn has_event_loop_waker() -> bool {
    EVENT_LOOP_WAKER.get().is_some()
}

/// Wakes up the main UI thread's event loop immediately from any background thread.
pub fn wake_event_loop() {
    if let Some(waker) = EVENT_LOOP_WAKER.get() {
        waker();
    }
}
