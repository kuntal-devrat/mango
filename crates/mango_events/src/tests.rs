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
