use oxidase::dom::observer::{
    TouchMoveEvent as ObserverTouchMoveEvent,
    observe_touch_move_non_passive as observer_observe_touch_move_non_passive,
};
use oxidase::dom::{Document, TouchMoveEvent, observe_touch_move_non_passive};

fn sample_event(touch_count: u32, cancelable: bool) -> TouchMoveEvent {
    ObserverTouchMoveEvent {
        client_x: 120.0,
        client_y: 240.0,
        touch_count,
        identifier: 7,
        cancelable,
    }
}

#[cfg(not(feature = "native"))]
mod mock_tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    // W0-3 Assertion 1: return false -> false; return true + cancelable:true -> true; return true + cancelable:false -> false
    #[test]
    fn test_mock_touch_move_prevent_and_cancelable_semantics() {
        let doc = Document::mock();

        // Callback returns false -> dispatch returns false
        let seen = Rc::new(RefCell::new(Vec::<TouchMoveEvent>::new()));
        let seen_clone = seen.clone();
        let g_false = observe_touch_move_non_passive(None, move |ev| {
            seen_clone.borrow_mut().push(ev);
            false
        })
        .expect("observe_touch_move_non_passive must succeed");
        assert!(!doc.dispatch_touch_move(None, sample_event(1, true)));
        assert_eq!(seen.borrow().len(), 1);
        drop(g_false);

        // Callback returns true: cancelable:true -> true; cancelable:false -> false
        let g_true = observer_observe_touch_move_non_passive(None, |_ev| true)
            .expect("observe_touch_move_non_passive must succeed");
        assert!(doc.dispatch_touch_move(None, sample_event(1, true)));
        assert!(!doc.dispatch_touch_move(None, sample_event(1, false)));
        drop(g_true);
    }

    // W0-3 Assertion 2: Multi-touch (touch_count: 2) passes through unprevented when callback guards ev.touch_count == 1
    #[test]
    fn test_mock_touch_move_multitouch_passthrough() {
        let doc = Document::mock();
        let observed_counts = Rc::new(RefCell::new(Vec::<u32>::new()));
        let obs = observed_counts.clone();
        let _guard = observe_touch_move_non_passive(None, move |ev| {
            obs.borrow_mut().push(ev.touch_count);
            ev.touch_count == 1
        })
        .expect("observe_touch_move_non_passive must succeed");

        assert!(doc.dispatch_touch_move(None, sample_event(1, true)));
        assert!(!doc.dispatch_touch_move(None, sample_event(2, true)));
        assert_eq!(*observed_counts.borrow(), vec![1, 2]);
    }

    // W0-3 Assertion 3: Target scoping + document-capture-first deterministic ordering + non-short-circuiting
    #[test]
    fn test_mock_touch_move_target_scoping_and_capture_order() {
        let doc = Document::mock();
        let order = Rc::new(RefCell::new(Vec::<&'static str>::new()));

        let o_target = order.clone();
        // Register target observer BEFORE document observer to confirm document-capture always runs first
        let _g_target = observe_touch_move_non_passive(Some("drawer-popup"), move |_ev| {
            o_target.borrow_mut().push("target:drawer-popup");
            false
        })
        .expect("target observe must succeed");

        let o_doc1 = order.clone();
        let _g_doc1 = observe_touch_move_non_passive(None, move |_ev| {
            o_doc1.borrow_mut().push("doc:1");
            true // returns true; must NOT short-circuit subsequent observers
        })
        .expect("doc1 observe must succeed");

        let o_doc2 = order.clone();
        let _g_doc2 = observe_touch_move_non_passive(None, move |_ev| {
            o_doc2.borrow_mut().push("doc:2");
            false
        })
        .expect("doc2 observe must succeed");

        // Dispatch targeting "drawer-popup": doc:1 -> doc:2 -> target:drawer-popup
        let prevented_popup = doc.dispatch_touch_move(Some("drawer-popup"), sample_event(1, true));
        assert!(prevented_popup);
        assert_eq!(
            *order.borrow(),
            vec!["doc:1", "doc:2", "target:drawer-popup"]
        );

        order.borrow_mut().clear();

        // Dispatch targeting "other": only document-capture observers fire (target:drawer-popup ignored)
        let prevented_other = doc.dispatch_touch_move(Some("other"), sample_event(1, true));
        assert!(prevented_other);
        assert_eq!(*order.borrow(), vec!["doc:1", "doc:2"]);
    }

    // W0-3 Assertion 4: Dropping WatcherGuard removes observer; subsequent dispatches invoke zero callbacks
    #[test]
    fn test_mock_touch_move_guard_drop_teardown() {
        let doc = Document::mock();
        let count = Rc::new(RefCell::new(0usize));
        let c = count.clone();
        let guard = observe_touch_move_non_passive(Some("drawer-popup"), move |_ev| {
            *c.borrow_mut() += 1;
            true
        })
        .expect("observe must succeed");

        assert!(doc.dispatch_touch_move(Some("drawer-popup"), sample_event(1, true)));
        assert_eq!(*count.borrow(), 1);

        drop(guard);

        assert!(!doc.dispatch_touch_move(Some("drawer-popup"), sample_event(1, true)));
        assert_eq!(
            *count.borrow(),
            1,
            "dropped guard must remove touchmove observer"
        );
    }
}

#[cfg(feature = "native")]
mod native_tests {
    use super::*;
    use blitz_dom::{BaseDocument, DocumentConfig};
    use std::cell::RefCell;
    use std::rc::Rc;

    // W0-3 Assertion 5: Under --features native, observe_touch_move_non_passive(None & Some) returns Ok(guard) and drops cleanly
    #[test]
    fn test_native_touch_move_non_passive_documented_noop() {
        let base_doc = Rc::new(RefCell::new(BaseDocument::new(DocumentConfig::default())));
        let doc = Document::from_base(base_doc);

        let g_doc = observe_touch_move_non_passive(None, |_ev| true)
            .expect("native observe_touch_move_non_passive(None) must return Ok(guard)");
        let g_target = observer_observe_touch_move_non_passive(Some("any"), |_ev| true)
            .expect("native observe_touch_move_non_passive(Some) must return Ok(guard)");

        assert!(!doc.dispatch_touch_move(None, sample_event(1, true)));
        assert!(!doc.dispatch_touch_move(Some("any"), sample_event(1, true)));

        drop(g_doc);
        drop(g_target);
    }
}
