//! # mango_events
//!
//! W3C DOM Events with capture/bubble phases, decoupled from the browser chrome.
//!
//! Implements the core W3C DOM Level 3 & WHATWG DOM Events specification:
//! - [`EventPhase`]: Capture, AtTarget, Bubble
//! - [`Event`]: Base event with propagation control (`stopPropagation`, `stopImmediatePropagation`, `preventDefault`)
//! - [`EventTarget`]: Trait for objects that can receive and dispatch events
//! - [`ListenerOptions`]: Registration flags (`capture`, `once`, `passive`)
//! - [`EventDispatcher`]: Propagates events along a target chain with proper phase ordering and zero allocations
//! - [`EventModifiers`], [`MouseEventData`], [`KeyboardEventData`], [`WheelEventData`]: High performance input event models
//!
//! This crate is engine-agnostic: it knows nothing about DOM trees, rendering,
//! or the browser chrome. The consumer provides the **propagation path** (a list
//! of event target IDs from window → document → … → target) and this crate
//! handles capture/at-target/bubble dispatch with `stopPropagation`,
//! `stopImmediatePropagation`, `preventDefault`, and `once` semantics.
//!
//! # Example
//! ```
//! use mango_events::{Event, EventDispatcher, EventPhase, ListenerOptions};
//!
//! let mut dispatcher = EventDispatcher::new();
//!
//! // Register a bubble-phase listener on target 1
//! dispatcher.add_listener(1, "click", |evt| {
//!     assert_eq!(evt.event_type, "click");
//! }, ListenerOptions::default());
//!
//! // Dispatch along path [0, 1] (window=0, target=1)
//! let evt = Event::new("click");
//! let result = dispatcher.dispatch(evt, &[0, 1]);
//! assert!(!result.default_prevented);
//! ```

use mango_core::{Atom, Point};
use std::collections::HashMap;
use std::fmt;

/// Unique identifier for an event target (e.g., a DOM node ID or window handle).
pub type TargetId = u32;

/// W3C DOM event propagation phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[repr(u8)]
pub enum EventPhase {
    /// The event is not currently being dispatched.
    #[default]
    None = 0,
    /// The event is propagating down from Window → target's parent.
    Capturing = 1,
    /// The event has reached the target itself.
    AtTarget = 2,
    /// The event is propagating up from target's parent → Window.
    Bubbling = 3,
}

impl EventPhase {
    /// W3C DOM Level 3 Event constant: NONE (0)
    pub const NONE: u16 = 0;
    /// W3C DOM Level 3 Event constant: CAPTURING_PHASE (1)
    pub const CAPTURING_PHASE: u16 = 1;
    /// W3C DOM Level 3 Event constant: AT_TARGET (2)
    pub const AT_TARGET: u16 = 2;
    /// W3C DOM Level 3 Event constant: BUBBLING_PHASE (3)
    pub const BUBBLING_PHASE: u16 = 3;

    /// Returns the integer phase value as `u8`.
    #[inline]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// Returns the integer phase value as `u16` (matching W3C DOM constants).
    #[inline]
    pub const fn as_u16(self) -> u16 {
        self as u16
    }

    /// Converts a numeric `u16` value into an `EventPhase`, if valid.
    #[inline]
    pub const fn from_u16(value: u16) -> Option<Self> {
        match value {
            0 => Some(Self::None),
            1 => Some(Self::Capturing),
            2 => Some(Self::AtTarget),
            3 => Some(Self::Bubbling),
            _ => None,
        }
    }

    /// Returns `true` if the event is in the capturing phase.
    #[inline]
    pub const fn is_capturing(self) -> bool {
        matches!(self, Self::Capturing)
    }

    /// Returns `true` if the event is at the target.
    #[inline]
    pub const fn is_at_target(self) -> bool {
        matches!(self, Self::AtTarget)
    }

    /// Returns `true` if the event is in the bubbling phase.
    #[inline]
    pub const fn is_bubbling(self) -> bool {
        matches!(self, Self::Bubbling)
    }
}

impl fmt::Display for EventPhase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => write!(f, "NONE"),
            Self::Capturing => write!(f, "CAPTURING_PHASE"),
            Self::AtTarget => write!(f, "AT_TARGET"),
            Self::Bubbling => write!(f, "BUBBLING_PHASE"),
        }
    }
}

/// A W3C DOM Event.
#[derive(Debug, Clone)]
pub struct Event {
    /// The event type name (e.g. `"click"`, `"keydown"`).
    /// Backed by [`Atom`] for inline 0-allocation storage and O(1) pointer comparisons.
    pub event_type: Atom,
    /// Whether the event bubbles up through the target chain.
    pub bubbles: bool,
    /// Whether the event's default action can be cancelled.
    pub cancelable: bool,
    /// Whether the event propagates across shadow DOM boundaries (W3C DOM Level 4).
    pub composed: bool,
    /// Current propagation phase.
    pub phase: EventPhase,
    /// The target this event was originally dispatched to.
    pub target: Option<TargetId>,
    /// The target currently handling the event (changes during propagation).
    pub current_target: Option<TargetId>,
    /// If true, the default action should be prevented.
    pub default_prevented: bool,
    /// Whether this event was created by `dispatchEvent` (vs. user interaction).
    pub is_trusted: bool,
    /// Monotonic timestamp of event creation in milliseconds.
    pub timestamp: f64,
    /// If true, propagation stops after the current target.
    propagation_stopped: bool,
    /// If true, no more listeners on the current target are called.
    immediate_propagation_stopped: bool,
    /// Guard preventing passive listeners from invoking `preventDefault()`.
    in_passive_listener: bool,
}

impl Event {
    /// Creates a new event with the given type. Bubbles and cancelable by default.
    #[inline]
    pub fn new(event_type: impl Into<Atom>) -> Self {
        Self {
            event_type: event_type.into(),
            bubbles: true,
            cancelable: true,
            composed: false,
            phase: EventPhase::None,
            target: None,
            current_target: None,
            default_prevented: false,
            is_trusted: true,
            timestamp: 0.0,
            propagation_stopped: false,
            immediate_propagation_stopped: false,
            in_passive_listener: false,
        }
    }

    /// Creates a non-bubbling event (e.g. `focus`, `blur`, `load`).
    #[inline]
    pub fn non_bubbling(event_type: impl Into<Atom>) -> Self {
        let mut evt = Self::new(event_type);
        evt.bubbles = false;
        evt
    }

    /// Creates a non-cancelable event (e.g. `load`, `unload`).
    #[inline]
    pub fn non_cancelable(event_type: impl Into<Atom>) -> Self {
        let mut evt = Self::new(event_type);
        evt.cancelable = false;
        evt
    }

    /// Creates a composed event that traverses shadow DOM boundaries.
    #[inline]
    pub fn composed(event_type: impl Into<Atom>) -> Self {
        let mut evt = Self::new(event_type);
        evt.composed = true;
        evt
    }

    /// Builder method to set `bubbles`.
    #[inline]
    pub fn with_bubbles(mut self, bubbles: bool) -> Self {
        self.bubbles = bubbles;
        self
    }

    /// Builder method to set `cancelable`.
    #[inline]
    pub fn with_cancelable(mut self, cancelable: bool) -> Self {
        self.cancelable = cancelable;
        self
    }

    /// Builder method to set `composed`.
    #[inline]
    pub fn with_composed(mut self, composed: bool) -> Self {
        self.composed = composed;
        self
    }

    /// Builder method to set `timestamp`.
    #[inline]
    pub fn with_timestamp(mut self, timestamp: f64) -> Self {
        self.timestamp = timestamp;
        self
    }

    /// Builder method to set `is_trusted`.
    #[inline]
    pub fn with_trusted(mut self, is_trusted: bool) -> Self {
        self.is_trusted = is_trusted;
        self
    }

    /// Builder method to set `target`.
    #[inline]
    pub fn with_target(mut self, target: TargetId) -> Self {
        self.target = Some(target);
        self
    }

    /// Initializes an event with type, bubbles, and cancelable flags (W3C `initEvent`).
    #[inline]
    pub fn init_event(&mut self, event_type: impl Into<Atom>, bubbles: bool, cancelable: bool) {
        self.event_type = event_type.into();
        self.bubbles = bubbles;
        self.cancelable = cancelable;
    }

    /// Stops propagation to subsequent targets in the chain.
    #[inline]
    pub fn stop_propagation(&mut self) {
        self.propagation_stopped = true;
    }

    /// Stops propagation AND prevents remaining listeners on the current target.
    #[inline]
    pub fn stop_immediate_propagation(&mut self) {
        self.propagation_stopped = true;
        self.immediate_propagation_stopped = true;
    }

    /// Cancels the default action if the event is cancelable and not running in a passive listener.
    #[inline]
    pub fn prevent_default(&mut self) {
        if self.cancelable && !self.in_passive_listener {
            self.default_prevented = true;
        }
    }

    /// Returns `true` if `stopPropagation` or `stopImmediatePropagation` was called.
    #[inline]
    pub const fn is_propagation_stopped(&self) -> bool {
        self.propagation_stopped
    }

    /// Returns `true` if `stopImmediatePropagation` was called.
    #[inline]
    pub const fn is_immediate_propagation_stopped(&self) -> bool {
        self.immediate_propagation_stopped
    }

    /// Returns `true` if `preventDefault` was called.
    #[inline]
    pub const fn is_default_prevented(&self) -> bool {
        self.default_prevented
    }

    /// Returns the event type as a string slice.
    #[inline]
    pub fn event_type(&self) -> &str {
        self.event_type.as_str()
    }
}

/// Trait for objects that can receive and dispatch DOM events.
pub trait EventTarget {
    /// Returns the unique target identifier.
    fn target_id(&self) -> TargetId;

    /// Dispatches an event through this target as the sole element in the path.
    fn dispatch_event(&self, dispatcher: &mut EventDispatcher, event: Event) -> DispatchResult {
        dispatcher.dispatch(event, &[self.target_id()])
    }
}

impl EventTarget for TargetId {
    #[inline]
    fn target_id(&self) -> TargetId {
        *self
    }
}

impl<T> EventTarget for mango_core::arena::Id<T> {
    #[inline]
    fn target_id(&self) -> TargetId {
        self.raw()
    }
}

/// Options for registering an event listener.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct ListenerOptions {
    /// If true, the listener runs during the capture phase.
    pub capture: bool,
    /// If true, the listener is removed after the first invocation.
    pub once: bool,
    /// If true, `preventDefault()` will never be called (performance hint).
    pub passive: bool,
}

impl ListenerOptions {
    /// Default listener options (bubble phase, persistent, non-passive).
    pub const DEFAULT: Self = Self {
        capture: false,
        once: false,
        passive: false,
    };

    /// Capturing listener options.
    pub const CAPTURE: Self = Self {
        capture: true,
        once: false,
        passive: false,
    };

    /// One-shot listener options.
    pub const ONCE: Self = Self {
        capture: false,
        once: true,
        passive: false,
    };

    /// Passive listener options.
    pub const PASSIVE: Self = Self {
        capture: false,
        once: false,
        passive: true,
    };

    /// Creates capturing options.
    #[inline]
    pub const fn capture() -> Self {
        Self::CAPTURE
    }

    /// Creates one-shot options.
    #[inline]
    pub const fn once() -> Self {
        Self::ONCE
    }

    /// Creates passive options.
    #[inline]
    pub const fn passive() -> Self {
        Self::PASSIVE
    }

    /// Builder method to set `capture`.
    #[inline]
    pub const fn with_capture(mut self, capture: bool) -> Self {
        self.capture = capture;
        self
    }

    /// Builder method to set `once`.
    #[inline]
    pub const fn with_once(mut self, once: bool) -> Self {
        self.once = once;
        self
    }

    /// Builder method to set `passive`.
    #[inline]
    pub const fn with_passive(mut self, passive: bool) -> Self {
        self.passive = passive;
        self
    }
}

/// A type-erased event listener callback.
pub type ListenerCallback = Box<dyn FnMut(&mut Event) + Send>;

/// A registered event listener entry.
struct RegisteredListener {
    event_type: Atom,
    callback: ListenerCallback,
    options: ListenerOptions,
    /// Marked for removal (e.g. after a `once` listener fires).
    removed: bool,
}

/// The result of dispatching an event through a target chain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DispatchResult {
    /// Whether `preventDefault()` was called.
    pub default_prevented: bool,
    /// Whether `stopPropagation()` was called.
    pub propagation_stopped: bool,
}

impl DispatchResult {
    /// Returns `true` if the default action was prevented.
    #[inline]
    pub const fn is_default_prevented(&self) -> bool {
        self.default_prevented
    }

    /// Returns `true` if propagation was stopped.
    #[inline]
    pub const fn is_propagation_stopped(&self) -> bool {
        self.propagation_stopped
    }
}

/// Active keyboard and mouse modifier keys.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct EventModifiers {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
}

impl EventModifiers {
    /// No modifiers active.
    pub const NONE: Self = Self {
        ctrl: false,
        shift: false,
        alt: false,
        meta: false,
    };
    pub const CTRL: Self = Self {
        ctrl: true,
        shift: false,
        alt: false,
        meta: false,
    };
    pub const SHIFT: Self = Self {
        ctrl: false,
        shift: true,
        alt: false,
        meta: false,
    };
    pub const ALT: Self = Self {
        ctrl: false,
        shift: false,
        alt: true,
        meta: false,
    };
    pub const META: Self = Self {
        ctrl: false,
        shift: false,
        alt: false,
        meta: true,
    };

    /// Creates new modifier state.
    #[inline]
    pub const fn new(ctrl: bool, shift: bool, alt: bool, meta: bool) -> Self {
        Self {
            ctrl,
            shift,
            alt,
            meta,
        }
    }

    /// Returns `true` if no modifier keys are held.
    #[inline]
    pub const fn is_empty(&self) -> bool {
        !self.ctrl && !self.shift && !self.alt && !self.meta
    }
}

/// Standard W3C MouseEvent coordinates, buttons, and modifiers.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MouseEventData {
    /// Viewport coordinates.
    pub client: Point,
    /// Screen coordinates.
    pub screen: Point,
    /// Document / page coordinates.
    pub page: Point,
    /// Offset relative to the target element.
    pub offset: Point,
    /// Triggering button (0=Left, 1=Middle, 2=Right).
    pub button: i16,
    /// Bitmask of currently depressed buttons.
    pub buttons: u16,
    /// Keyboard modifiers.
    pub modifiers: EventModifiers,
}

impl MouseEventData {
    /// Creates a mouse event data payload with client coordinates.
    #[inline]
    pub fn new(client_x: f32, client_y: f32, button: i16) -> Self {
        let pt = Point::new(client_x, client_y);
        Self {
            client: pt,
            screen: pt,
            page: pt,
            offset: Point::ZERO,
            button,
            buttons: if (0..16).contains(&button) {
                1 << button
            } else {
                0
            },
            modifiers: EventModifiers::NONE,
        }
    }
}

/// Standard W3C WheelEvent delta and delta mode.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WheelEventData {
    pub delta_x: f64,
    pub delta_y: f64,
    pub delta_z: f64,
    pub delta_mode: u32,
    pub modifiers: EventModifiers,
}

impl WheelEventData {
    pub const DOM_DELTA_PIXEL: u32 = 0x00;
    pub const DOM_DELTA_LINE: u32 = 0x01;
    pub const DOM_DELTA_PAGE: u32 = 0x02;

    #[inline]
    pub fn new(delta_x: f64, delta_y: f64) -> Self {
        Self {
            delta_x,
            delta_y,
            delta_z: 0.0,
            delta_mode: Self::DOM_DELTA_PIXEL,
            modifiers: EventModifiers::NONE,
        }
    }
}

/// Standard W3C KeyboardEvent data.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeyboardEventData {
    pub key: Atom,
    pub code: Atom,
    pub location: u32,
    pub repeat: bool,
    pub is_composing: bool,
    pub modifiers: EventModifiers,
}

/// Central event dispatcher implementing W3C DOM Events capture/bubble model.
///
/// Listeners are registered per target ID and dispatched along a propagation
/// path provided by the caller. Features zero heap allocations during dispatch.
pub struct EventDispatcher {
    /// Listeners keyed by target ID.
    listeners: HashMap<TargetId, Vec<RegisteredListener>>,
}

impl Default for EventDispatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl EventDispatcher {
    /// Creates a new empty dispatcher.
    pub fn new() -> Self {
        Self {
            listeners: HashMap::new(),
        }
    }

    /// Registers an event listener on the specified target.
    pub fn add_listener<F>(
        &mut self,
        target: TargetId,
        event_type: impl Into<Atom>,
        callback: F,
        options: ListenerOptions,
    ) where
        F: FnMut(&mut Event) + Send + 'static,
    {
        self.listeners
            .entry(target)
            .or_default()
            .push(RegisteredListener {
                event_type: event_type.into(),
                callback: Box::new(callback),
                options,
                removed: false,
            });
    }

    /// Removes all listeners matching the given target, event type, and capture flag.
    pub fn remove_listener(
        &mut self,
        target: TargetId,
        event_type: impl AsRef<str>,
        capture: bool,
    ) {
        let etype = event_type.as_ref();
        if let std::collections::hash_map::Entry::Occupied(mut entry) = self.listeners.entry(target)
        {
            entry
                .get_mut()
                .retain(|l| !(l.event_type == etype && l.options.capture == capture));
            if entry.get().is_empty() {
                entry.remove_entry();
            }
        }
    }

    /// Removes all listeners for a given target (used on node removal).
    pub fn remove_all_listeners(&mut self, target: TargetId) {
        self.listeners.remove(&target);
    }

    /// Clears all registered event listeners across all targets.
    #[inline]
    pub fn clear(&mut self) {
        self.listeners.clear();
    }

    /// Returns `true` if there are no registered listeners.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.listeners.is_empty()
    }

    /// Returns the number of distinct targets that have registered listeners.
    #[inline]
    pub fn target_count(&self) -> usize {
        self.listeners.len()
    }

    /// Returns the total count of active listeners registered across all targets.
    pub fn total_listener_count(&self) -> usize {
        self.listeners.values().map(|v| v.len()).sum()
    }

    /// Returns the number of listeners registered for the given target.
    pub fn listener_count(&self, target: TargetId) -> usize {
        self.listeners.get(&target).map_or(0, |l| l.len())
    }

    /// Returns `true` if the target has any listener matching the given event type.
    pub fn has_listener(&self, target: TargetId, event_type: impl AsRef<str>) -> bool {
        let etype = event_type.as_ref();
        self.listeners
            .get(&target)
            .is_some_and(|list| list.iter().any(|l| l.event_type == etype))
    }

    /// Returns `true` if any target along the propagation path listens to the given event type.
    pub fn has_listeners_for(&self, path: &[TargetId], event_type: impl AsRef<str>) -> bool {
        let etype = event_type.as_ref();
        path.iter().any(|&target| self.has_listener(target, etype))
    }

    /// Dispatches an event along the given propagation path.
    ///
    /// The `path` is ordered from the outermost ancestor (e.g. Window, index 0)
    /// to the deepest target (last element). The last element in `path` is
    /// treated as the event target.
    ///
    /// Dispatch phases:
    /// 1. **Capture**: Walk `path[0..target)` calling capture-phase listeners.
    /// 2. **At-Target**: Call listeners on the target in registration order.
    /// 3. **Bubble**: Walk `path[target-1..0]` calling bubble-phase listeners (if `bubbles`).
    ///
    /// This implementation performs zero heap allocations during traversal.
    pub fn dispatch(&mut self, mut event: Event, path: &[TargetId]) -> DispatchResult {
        if path.is_empty() {
            return DispatchResult {
                default_prevented: event.default_prevented,
                propagation_stopped: false,
            };
        }

        let target_idx = path.len() - 1;
        let target_id = path[target_idx];
        event.target = Some(target_id);

        // ── Capture phase ──
        event.phase = EventPhase::Capturing;
        for &current in &path[..target_idx] {
            if event.is_propagation_stopped() {
                break;
            }
            event.current_target = Some(current);
            self.invoke_listeners(current, &mut event);
        }

        // ── At-Target phase ──
        if !event.is_propagation_stopped() {
            event.phase = EventPhase::AtTarget;
            event.current_target = Some(target_id);
            self.invoke_listeners(target_id, &mut event);
        }

        // ── Bubble phase ──
        if event.bubbles && !event.is_propagation_stopped() {
            event.phase = EventPhase::Bubbling;
            for &current in path[..target_idx].iter().rev() {
                if event.is_propagation_stopped() {
                    break;
                }
                event.current_target = Some(current);
                self.invoke_listeners(current, &mut event);
            }
        }

        event.phase = EventPhase::None;
        event.current_target = None;

        DispatchResult {
            default_prevented: event.default_prevented,
            propagation_stopped: event.is_propagation_stopped(),
        }
    }

    /// Invokes matching listeners on the target for the event's current phase.
    ///
    /// - `Capturing`: calls only listeners with `capture: true`
    /// - `Bubbling`: calls only listeners with `capture: false`
    /// - `AtTarget`: calls all listeners in exact registration order (WHATWG DOM standard)
    fn invoke_listeners(&mut self, target: TargetId, event: &mut Event) {
        let Some(list) = self.listeners.get_mut(&target) else {
            return;
        };

        let phase = event.phase;
        let mut any_removed = false;

        for listener in list.iter_mut() {
            if listener.event_type == event.event_type {
                let matches_phase = match phase {
                    EventPhase::Capturing => listener.options.capture,
                    EventPhase::Bubbling => !listener.options.capture,
                    EventPhase::AtTarget => true,
                    EventPhase::None => false,
                };

                if matches_phase {
                    if listener.options.once {
                        listener.removed = true;
                        any_removed = true;
                    }
                    if listener.options.passive {
                        event.in_passive_listener = true;
                    }
                    (listener.callback)(event);
                    event.in_passive_listener = false;

                    if event.is_immediate_propagation_stopped() {
                        break;
                    }
                }
            }
        }

        if any_removed {
            list.retain(|l| !l.removed);
            if list.is_empty() {
                self.listeners.remove(&target);
            }
        }
    }
}

// Compile-time assertions: layout guarantees and thread safety
const _: () = {
    struct AssertSend<T: Send>(std::marker::PhantomData<T>);
    struct AssertSync<T: Sync>(std::marker::PhantomData<T>);
    struct AssertCopy<T: Copy>(std::marker::PhantomData<T>);

    let _ = AssertSend::<Event>(std::marker::PhantomData);
    let _ = AssertSync::<Event>(std::marker::PhantomData);
    let _ = AssertSend::<EventDispatcher>(std::marker::PhantomData);
    let _ = AssertSend::<EventPhase>(std::marker::PhantomData);
    let _ = AssertSync::<EventPhase>(std::marker::PhantomData);
    let _ = AssertCopy::<EventPhase>(std::marker::PhantomData);
    let _ = AssertSend::<ListenerOptions>(std::marker::PhantomData);
    let _ = AssertSync::<ListenerOptions>(std::marker::PhantomData);
    let _ = AssertCopy::<ListenerOptions>(std::marker::PhantomData);
    let _ = AssertSend::<DispatchResult>(std::marker::PhantomData);
    let _ = AssertSync::<DispatchResult>(std::marker::PhantomData);
    let _ = AssertCopy::<DispatchResult>(std::marker::PhantomData);
    let _ = AssertSend::<EventModifiers>(std::marker::PhantomData);
    let _ = AssertSync::<EventModifiers>(std::marker::PhantomData);
    let _ = AssertCopy::<EventModifiers>(std::marker::PhantomData);
    let _ = AssertSend::<MouseEventData>(std::marker::PhantomData);
    let _ = AssertSync::<MouseEventData>(std::marker::PhantomData);
    let _ = AssertCopy::<MouseEventData>(std::marker::PhantomData);

    assert!(std::mem::size_of::<EventPhase>() == 1);
    assert!(std::mem::size_of::<ListenerOptions>() == 3);
    assert!(std::mem::size_of::<DispatchResult>() == 2);
    assert!(std::mem::size_of::<EventModifiers>() == 4);
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn test_capture_at_target_bubble_ordering() {
        let mut dispatcher = EventDispatcher::new();
        let log = Arc::new(Mutex::new(Vec::<String>::new()));

        // Window (id=0) capture listener
        let log_c = log.clone();
        dispatcher.add_listener(
            0,
            "click",
            move |evt| {
                log_c
                    .lock()
                    .unwrap()
                    .push(format!("window:capture:{:?}", evt.phase));
            },
            ListenerOptions {
                capture: true,
                ..Default::default()
            },
        );

        // Target (id=2) bubble listener
        let log_c = log.clone();
        dispatcher.add_listener(
            2,
            "click",
            move |evt| {
                log_c
                    .lock()
                    .unwrap()
                    .push(format!("target:bubble:{:?}", evt.phase));
            },
            ListenerOptions::default(),
        );

        // Parent (id=1) bubble listener
        let log_c = log.clone();
        dispatcher.add_listener(
            1,
            "click",
            move |evt| {
                log_c
                    .lock()
                    .unwrap()
                    .push(format!("parent:bubble:{:?}", evt.phase));
            },
            ListenerOptions::default(),
        );

        let event = Event::new("click");
        let result = dispatcher.dispatch(event, &[0, 1, 2]);

        let entries = log.lock().unwrap();
        assert_eq!(
            entries.len(),
            3,
            "expected 3 listener invocations, got: {:?}",
            *entries
        );
        assert!(
            entries[0].starts_with("window:capture"),
            "first should be window capture"
        );
        assert!(
            entries[1].starts_with("target:bubble"),
            "second should be target at-target"
        );
        assert!(
            entries[2].starts_with("parent:bubble"),
            "third should be parent bubble"
        );
        assert!(!result.default_prevented);
    }

    #[test]
    fn test_stop_propagation() {
        let mut dispatcher = EventDispatcher::new();
        let reached_parent = Arc::new(Mutex::new(false));

        // Target stops propagation
        dispatcher.add_listener(
            1,
            "click",
            |evt| {
                evt.stop_propagation();
            },
            ListenerOptions::default(),
        );

        // Parent should NOT be reached
        let reached = reached_parent.clone();
        dispatcher.add_listener(
            0,
            "click",
            move |_| {
                *reached.lock().unwrap() = true;
            },
            ListenerOptions::default(),
        );

        let event = Event::new("click");
        dispatcher.dispatch(event, &[0, 1]);

        assert!(
            !*reached_parent.lock().unwrap(),
            "parent should not be reached"
        );
    }

    #[test]
    fn test_prevent_default() {
        let mut dispatcher = EventDispatcher::new();

        dispatcher.add_listener(
            0,
            "click",
            |evt| {
                evt.prevent_default();
            },
            ListenerOptions::default(),
        );

        let event = Event::new("click");
        let result = dispatcher.dispatch(event, &[0]);

        assert!(result.default_prevented);
    }

    #[test]
    fn test_once_listener_removed_after_dispatch() {
        let mut dispatcher = EventDispatcher::new();
        let count = Arc::new(Mutex::new(0u32));

        let count_c = count.clone();
        dispatcher.add_listener(
            0,
            "click",
            move |_| {
                *count_c.lock().unwrap() += 1;
            },
            ListenerOptions {
                once: true,
                ..Default::default()
            },
        );

        // First dispatch
        dispatcher.dispatch(Event::new("click"), &[0]);
        assert_eq!(*count.lock().unwrap(), 1);

        // Second dispatch — listener should be gone
        dispatcher.dispatch(Event::new("click"), &[0]);
        assert_eq!(*count.lock().unwrap(), 1);
    }

    #[test]
    fn test_non_bubbling_event() {
        let mut dispatcher = EventDispatcher::new();
        let reached_parent = Arc::new(Mutex::new(false));

        let reached = reached_parent.clone();
        dispatcher.add_listener(
            0,
            "focus",
            move |_| {
                *reached.lock().unwrap() = true;
            },
            ListenerOptions::default(),
        );

        dispatcher.add_listener(1, "focus", |_| {}, ListenerOptions::default());

        let event = Event::non_bubbling("focus");
        dispatcher.dispatch(event, &[0, 1]);

        assert!(
            !*reached_parent.lock().unwrap(),
            "non-bubbling event should not reach parent"
        );
    }

    #[test]
    fn test_remove_listener() {
        let mut dispatcher = EventDispatcher::new();
        let called = Arc::new(Mutex::new(false));

        let called_c = called.clone();
        dispatcher.add_listener(
            0,
            "click",
            move |_| {
                *called_c.lock().unwrap() = true;
            },
            ListenerOptions::default(),
        );

        dispatcher.remove_listener(0, "click", false);
        dispatcher.dispatch(Event::new("click"), &[0]);

        assert!(!*called.lock().unwrap());
    }

    #[test]
    fn test_remove_all_listeners() {
        let mut dispatcher = EventDispatcher::new();

        dispatcher.add_listener(5, "click", |_| {}, ListenerOptions::default());
        dispatcher.add_listener(5, "keydown", |_| {}, ListenerOptions::default());
        assert_eq!(dispatcher.listener_count(5), 2);

        dispatcher.remove_all_listeners(5);
        assert_eq!(dispatcher.listener_count(5), 0);
        assert!(dispatcher.is_empty());
    }

    #[test]
    fn test_stop_immediate_propagation() {
        let mut dispatcher = EventDispatcher::new();
        let second_called = Arc::new(Mutex::new(false));

        // First listener stops immediate propagation
        dispatcher.add_listener(
            0,
            "click",
            |evt| {
                evt.stop_immediate_propagation();
            },
            ListenerOptions::default(),
        );

        // Second listener on same target should NOT fire
        let called = second_called.clone();
        dispatcher.add_listener(
            0,
            "click",
            move |_| {
                *called.lock().unwrap() = true;
            },
            ListenerOptions::default(),
        );

        dispatcher.dispatch(Event::new("click"), &[0]);
        assert!(!*second_called.lock().unwrap());
    }

    #[test]
    fn test_passive_listener_cannot_prevent_default() {
        let mut dispatcher = EventDispatcher::new();

        dispatcher.add_listener(
            1,
            "touchstart",
            |evt| {
                evt.prevent_default();
            },
            ListenerOptions::passive(),
        );

        let result = dispatcher.dispatch(Event::new("touchstart"), &[1]);
        assert!(
            !result.default_prevented,
            "passive listener must not be able to prevent default"
        );
    }

    #[test]
    fn test_at_target_registration_order() {
        let mut dispatcher = EventDispatcher::new();
        let order = Arc::new(Mutex::new(Vec::<&'static str>::new()));

        // Listener 1: bubble, added first
        let order_c1 = order.clone();
        dispatcher.add_listener(
            10,
            "custom",
            move |_| {
                order_c1.lock().unwrap().push("first-bubble");
            },
            ListenerOptions::default(),
        );

        // Listener 2: capture, added second
        let order_c2 = order.clone();
        dispatcher.add_listener(
            10,
            "custom",
            move |_| {
                order_c2.lock().unwrap().push("second-capture");
            },
            ListenerOptions::capture(),
        );

        dispatcher.dispatch(Event::new("custom"), &[10]);

        let entries = order.lock().unwrap();
        assert_eq!(
            *entries,
            vec!["first-bubble", "second-capture"],
            "at-target listeners must be called in registration order"
        );
    }

    #[test]
    fn test_has_listeners_querying() {
        let mut dispatcher = EventDispatcher::new();
        dispatcher.add_listener(1, "click", |_| {}, ListenerOptions::default());
        dispatcher.add_listener(2, "scroll", |_| {}, ListenerOptions::default());

        assert!(dispatcher.has_listener(1, "click"));
        assert!(!dispatcher.has_listener(1, "scroll"));
        assert!(dispatcher.has_listeners_for(&[1, 2], "scroll"));
        assert!(!dispatcher.has_listeners_for(&[3, 4], "click"));
        assert_eq!(dispatcher.target_count(), 2);
        assert_eq!(dispatcher.total_listener_count(), 2);

        dispatcher.clear();
        assert!(dispatcher.is_empty());
    }

    #[test]
    fn test_event_phase_properties() {
        assert_eq!(EventPhase::Capturing.as_u16(), 1);
        assert_eq!(EventPhase::AtTarget.as_u16(), 2);
        assert_eq!(EventPhase::Bubbling.as_u16(), 3);
        assert_eq!(EventPhase::from_u16(1), Some(EventPhase::Capturing));
        assert_eq!(EventPhase::from_u16(99), None);
        assert_eq!(format!("{}", EventPhase::Bubbling), "BUBBLING_PHASE");
    }

    #[test]
    fn test_event_target_trait() {
        let mut dispatcher = EventDispatcher::new();
        let target: TargetId = 42;
        let called = Arc::new(Mutex::new(false));

        let called_c = called.clone();
        dispatcher.add_listener(
            target,
            "test",
            move |_| {
                *called_c.lock().unwrap() = true;
            },
            ListenerOptions::default(),
        );

        target.dispatch_event(&mut dispatcher, Event::new("test"));
        assert!(*called.lock().unwrap());
    }

    #[test]
    fn test_mouse_and_keyboard_primitives() {
        let mouse = MouseEventData::new(100.0, 200.0, 0);
        assert_eq!(mouse.client, Point::new(100.0, 200.0));
        assert_eq!(mouse.button, 0);
        assert_eq!(mouse.buttons, 1);
        assert!(mouse.modifiers.is_empty());

        let kb = KeyboardEventData {
            key: Atom::from("Enter"),
            code: Atom::from("Enter"),
            location: 0,
            repeat: false,
            is_composing: false,
            modifiers: EventModifiers::CTRL,
        };
        assert_eq!(kb.key, "Enter");
        assert!(kb.modifiers.ctrl);
    }
}
