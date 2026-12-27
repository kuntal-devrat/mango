use crate::{
    DispatchResult, Event, EventModifiers, EventPhase, ListenerOptions, MouseEventData,
    RegisteredListener, TargetId,
};
use mango_core::Atom;
use std::collections::HashMap;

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
