//! Pure-Rust cross-platform DOM abstraction layer.
//!
//! Provides a unified, synchronous DOM access API across Web (`wasm32`)
//! and Native (`blitz-dom`).

#[cfg(target_arch = "wasm32")]
#[path = "web.rs"]
mod backend;

#[cfg(all(not(target_arch = "wasm32"), feature = "native"))]
#[path = "native.rs"]
mod backend;

#[cfg(all(not(target_arch = "wasm32"), not(feature = "native")))]
#[path = "mock.rs"]
mod backend;

pub mod element;
pub use element::*;

pub mod observer;
pub use observer::*;

pub mod modal_shield;
pub use modal_shield::{
    ModalShieldGuard, ModalShieldMode, hide_others, inert_others, shield_others_with_mode,
    suppress_others,
};

pub mod scroll_lock;
pub use scroll_lock::{
    ScrollLockOptions, acquire_scroll_lock, acquire_scroll_lock_with_options,
    is_body_pointer_events_locked, is_scroll_locked, release_scroll_lock,
};

pub use backend::Document;
pub use crate::runtime::geometry::Rect;

#[cfg(all(not(target_arch = "wasm32"), feature = "native"))]
pub use backend::extract_base_doc;

/// Returns the ambient active `Document`.
pub fn document() -> Document {
    Document::current().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mock_document_current() {
        // On non-wasm host without active mock, current() returns None
        assert!(Document::current().is_none());
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "native"))]
    #[test]
    fn test_native_document_resolution() {
        use blitz_dom::{BaseDocument, DocumentConfig};
        use std::cell::RefCell;
        use std::rc::Rc;

        // Initially None
        assert!(Document::current().is_none());

        // Create a real Blitz BaseDocument handle
        let base_doc = Rc::new(RefCell::new(BaseDocument::new(DocumentConfig::default())));
        let native_doc = Document::from_base(base_doc.clone());
        assert!(native_doc.is_authoritative());

        let unattached_doc = Document::from_unattached_base(base_doc.clone());
        assert!(!unattached_doc.is_authoritative());
        assert!(Document::default().is_authoritative());

        // Test with_current scope
        Document::with_current(native_doc.clone(), || {
            let cur =
                Document::current().expect("Document::current() must be Some within with_current");
            assert_eq!(cur.base().borrow().id(), base_doc.borrow().id());
        });

        // After scope, must be None again
        assert!(Document::current().is_none());

        // Test set_current
        Document::set_current(Some(native_doc));
        assert!(Document::current().is_some());
        Document::set_current(None);
        assert!(Document::current().is_none());
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "native"))]
    #[test]
    fn test_native_document_query_descendant_order() {
        use blitz_dom::{BaseDocument, DocumentConfig};
        use std::cell::RefCell;
        use std::rc::Rc;

        let base_doc = Rc::new(RefCell::new(BaseDocument::new(DocumentConfig::default())));
        let native_doc = Document::from_base(base_doc.clone());

        let qual_name = |name: &'static str| blitz_dom::QualName {
            prefix: None,
            ns: blitz_dom::ns!(html),
            local: blitz_dom::LocalName::from(name),
        };
        let attr = |name: &'static str, value: &str| blitz_dom::Attribute {
            name: blitz_dom::QualName {
                prefix: None,
                ns: blitz_dom::ns!(),
                local: blitz_dom::LocalName::from(name),
            },
            value: value.to_string(),
        };

        {
            let mut base = base_doc.borrow_mut();
            let root_id = base.root_node().id;
            let mut mutator = base.mutate();
            let content = mutator.create_element(qual_name("div"), vec![attr("id", "content")]);
            let g1 = mutator.create_element(qual_name("div"), vec![attr("id", "g1")]);
            let g1_a = mutator.create_element(qual_name("div"), vec![attr("id", "g1-a")]);
            let g1_b = mutator.create_element(qual_name("div"), vec![attr("id", "g1-b")]);
            let g2 = mutator.create_element(qual_name("div"), vec![attr("id", "g2")]);
            let g2_c = mutator.create_element(qual_name("div"), vec![attr("id", "g2-c")]);
            let g2_d = mutator.create_element(qual_name("div"), vec![attr("id", "g2-d")]);

            mutator.append_children(g1, &[g1_a, g1_b]);
            mutator.append_children(g2, &[g2_c, g2_d]);
            mutator.append_children(content, &[g1, g2]);
            mutator.append_children(root_id, &[content]);
        }

        let order = native_doc
            .query_descendant_order("content", &["g2-d", "g1-b", "g2-c", "g1-a"])
            .expect("query_descendant_order should succeed");
        assert_eq!(order, vec!["g1-a", "g1-b", "g2-c", "g2-d"]);

        // Non-existent root returns ElementNotFound
        let missing = native_doc.query_descendant_order("nonexistent", &["g1-a"]);
        assert!(matches!(
            missing,
            Err(crate::error::HostError::ElementNotFound(_))
        ));
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "native"))]
    fn queue_test_dom_event(
        base: &mut blitz_dom::BaseDocument,
        target: blitz_dom::NodeId,
        data: blitz_traits::events::DomEventData,
    ) {
        let ts = base.frame_time();
        base.queue_event(blitz_traits::events::DomEvent::new(
            target,
            data,
            blitz_traits::events::EventDispatchSource::UserAgent,
            ts,
        ));
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "native"))]
    fn peek_test_pending_events(
        base: &mut blitz_dom::BaseDocument,
    ) -> Vec<blitz_traits::events::DomEvent> {
        let mut drained = Vec::new();
        while let Some(ev) = base.pop_pending_event() {
            drained.push(ev);
        }
        let snapshot = drained.clone();
        for ev in drained {
            base.queue_event(ev);
        }
        snapshot
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "native"))]
    fn flush_test_pending_events(base: &std::rc::Rc<std::cell::RefCell<blitz_dom::BaseDocument>>) {
        let mut doc_handle = base.clone();
        blitz_dom::EventDriver::new(&mut doc_handle, blitz_dom::NoopEventHandler)
            .flush_pending_events();
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "native"))]
    #[test]
    fn test_native_sync_animation_observers_non_destructive() {
        use crate::dom::observer::{TransitionLifecycleEvent, observe_transition_lifecycle};
        use blitz_dom::{BaseDocument, DocumentConfig};
        use blitz_traits::events::{BlitzAnimationEvent, DomEventData};
        use std::cell::RefCell;
        use std::rc::Rc;

        let base_doc = Rc::new(RefCell::new(BaseDocument::new(DocumentConfig::default())));
        let native_doc = Document::from_base(base_doc.clone());

        let target_node_id = {
            let mut base = base_doc.borrow_mut();
            let root_id = base.root_node().id;
            let mut mutator = base.mutate();
            let el = mutator.create_element(
                blitz_dom::QualName {
                    prefix: None,
                    ns: blitz_dom::ns!(html),
                    local: blitz_dom::LocalName::from("div"),
                },
                vec![blitz_dom::Attribute {
                    name: blitz_dom::QualName {
                        prefix: None,
                        ns: blitz_dom::ns!(html),
                        local: blitz_dom::LocalName::from("id"),
                    },
                    value: "anim-box".to_string(),
                }],
            );
            mutator.append_children(root_id, &[el]);
            el
        };

        let events_log = Rc::new(RefCell::new(Vec::new()));
        let el_clone = events_log.clone();
        let _guard = observe_transition_lifecycle("anim-box", move |ev| {
            el_clone.borrow_mut().push(ev);
        })
        .expect("observe_transition_lifecycle must succeed");

        // Push AnimationEnd event to Blitz's pending queue
        queue_test_dom_event(
            &mut base_doc.borrow_mut(),
            target_node_id,
            DomEventData::AnimationEnd(BlitzAnimationEvent {
                animation_name: "fade-in".to_string(),
                elapsed_time: 1.0,
                pseudo_element: String::new(),
            }),
        );

        // Sync from seq 0
        native_doc.sync_animation_observers(0);

        // Verification 1: Callback received AnimationEnd
        assert_eq!(
            *events_log.borrow(),
            vec![TransitionLifecycleEvent::AnimationEnd {
                animation_name: "fade-in".to_string(),
            }]
        );

        // Verification 2: Non-destructive - queue is NOT drained or cleared
        assert_eq!(peek_test_pending_events(&mut base_doc.borrow_mut()).len(), 1);

        // Re-register observer for subsequent event (transition observers are one-shot)
        let el_clone2 = events_log.clone();
        let _guard2 = observe_transition_lifecycle("anim-box", move |ev| {
            el_clone2.borrow_mut().push(ev);
        })
        .expect("observe_transition_lifecycle must succeed");

        // Sync with since_seq = 1 (no new events)
        native_doc.sync_animation_observers(1);
        assert_eq!(events_log.borrow().len(), 1);

        // Push AnimationCancel event
        queue_test_dom_event(
            &mut base_doc.borrow_mut(),
            target_node_id,
            DomEventData::AnimationCancel(BlitzAnimationEvent {
                animation_name: "slide-out".to_string(),
                elapsed_time: 0.5,
                pseudo_element: String::new(),
            }),
        );

        // Sync delta from since_seq = 1
        native_doc.sync_animation_observers(1);

        // Verification 3: Received AnimationCancel
        assert_eq!(
            *events_log.borrow(),
            vec![
                TransitionLifecycleEvent::AnimationEnd {
                    animation_name: "fade-in".to_string(),
                },
                TransitionLifecycleEvent::AnimationCancel {
                    animation_name: "slide-out".to_string(),
                },
            ]
        );

        // Verification 4: Both events remain preserved in pending_events for EventDriver flush
        assert_eq!(peek_test_pending_events(&mut base_doc.borrow_mut()).len(), 2);
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "native"))]
    #[test]
    fn test_native_sync_transition_observers_non_destructive() {
        use crate::dom::observer::{TransitionLifecycleEvent, observe_transition_lifecycle};
        use blitz_dom::{BaseDocument, DocumentConfig};
        use blitz_traits::events::{BlitzTransitionEvent, DomEventData};
        use std::cell::RefCell;
        use std::rc::Rc;

        let base_doc = Rc::new(RefCell::new(BaseDocument::new(DocumentConfig::default())));
        let native_doc = Document::from_base(base_doc.clone());

        let target_node_id = {
            let mut base = base_doc.borrow_mut();
            let root_id = base.root_node().id;
            let mut mutator = base.mutate();
            let el = mutator.create_element(
                blitz_dom::QualName {
                    prefix: None,
                    ns: blitz_dom::ns!(html),
                    local: blitz_dom::LocalName::from("div"),
                },
                vec![blitz_dom::Attribute {
                    name: blitz_dom::QualName {
                        prefix: None,
                        ns: blitz_dom::ns!(html),
                        local: blitz_dom::LocalName::from("id"),
                    },
                    value: "trans-box".to_string(),
                }],
            );
            mutator.append_children(root_id, &[el]);
            el
        };

        let events_log = Rc::new(RefCell::new(Vec::new()));
        let el_clone = events_log.clone();
        let _guard = observe_transition_lifecycle("trans-box", move |ev| {
            el_clone.borrow_mut().push(ev);
        })
        .expect("observe_transition_lifecycle must succeed");

        // Push TransitionEnd event to Blitz's pending queue
        queue_test_dom_event(
            &mut base_doc.borrow_mut(),
            target_node_id,
            DomEventData::TransitionEnd(BlitzTransitionEvent {
                property_name: "opacity".to_string(),
                elapsed_time: 0.1,
                pseudo_element: String::new(),
            }),
        );

        // Sync from seq 0
        native_doc.sync_animation_observers(0);

        // Verification 1: Callback received TransitionEnd
        assert_eq!(
            *events_log.borrow(),
            vec![TransitionLifecycleEvent::TransitionEnd {
                property_name: "opacity".to_string(),
            }]
        );

        // Verification 2: Non-destructive - queue is NOT drained or cleared
        assert_eq!(peek_test_pending_events(&mut base_doc.borrow_mut()).len(), 1);

        // Re-register observer for subsequent event (transition observers are one-shot)
        let el_clone2 = events_log.clone();
        let _guard2 = observe_transition_lifecycle("trans-box", move |ev| {
            el_clone2.borrow_mut().push(ev);
        })
        .expect("observe_transition_lifecycle must succeed");

        // Sync with since_seq = 1 (no new events)
        native_doc.sync_animation_observers(1);
        assert_eq!(events_log.borrow().len(), 1);

        // Push TransitionCancel event
        queue_test_dom_event(
            &mut base_doc.borrow_mut(),
            target_node_id,
            DomEventData::TransitionCancel(BlitzTransitionEvent {
                property_name: "transform".to_string(),
                elapsed_time: 0.05,
                pseudo_element: String::new(),
            }),
        );

        // Sync delta from since_seq = 1
        native_doc.sync_animation_observers(1);

        // Verification 3: Received TransitionCancel
        assert_eq!(
            *events_log.borrow(),
            vec![
                TransitionLifecycleEvent::TransitionEnd {
                    property_name: "opacity".to_string(),
                },
                TransitionLifecycleEvent::TransitionCancel {
                    property_name: "transform".to_string(),
                },
            ]
        );

        // Verification 4: Both events remain preserved in pending_events for EventDriver flush
        assert_eq!(peek_test_pending_events(&mut base_doc.borrow_mut()).len(), 2);
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "native"))]
    #[test]
    fn test_native_sync_animation_observers_borrow_safety() {
        use crate::dom::observer::observe_transition_lifecycle;
        use blitz_dom::{BaseDocument, DocumentConfig};
        use blitz_traits::events::{BlitzAnimationEvent, DomEventData};
        use std::cell::RefCell;
        use std::rc::Rc;

        let base_doc = Rc::new(RefCell::new(BaseDocument::new(DocumentConfig::default())));
        let native_doc = Document::from_base(base_doc.clone());

        let target_node_id = {
            let mut base = base_doc.borrow_mut();
            let root_id = base.root_node().id;
            let mut mutator = base.mutate();
            let el = mutator.create_element(
                blitz_dom::QualName {
                    prefix: None,
                    ns: blitz_dom::ns!(html),
                    local: blitz_dom::LocalName::from("div"),
                },
                vec![blitz_dom::Attribute {
                    name: blitz_dom::QualName {
                        prefix: None,
                        ns: blitz_dom::ns!(html),
                        local: blitz_dom::LocalName::from("id"),
                    },
                    value: "borrow-box".to_string(),
                }],
            );
            mutator.append_children(root_id, &[el]);
            el
        };

        let reentrancy_called = Rc::new(RefCell::new(false));
        let rc_clone = reentrancy_called.clone();
        let doc_clone = native_doc.clone();

        let _guard = observe_transition_lifecycle("borrow-box", move |_| {
            // Re-entrant mutable borrow on base document inside observer callback
            doc_clone.resolve(0.0);
            *rc_clone.borrow_mut() = true;
        })
        .expect("observe_transition_lifecycle must succeed");

        queue_test_dom_event(
            &mut base_doc.borrow_mut(),
            target_node_id,
            DomEventData::AnimationEnd(BlitzAnimationEvent {
                animation_name: "reentrant-anim".to_string(),
                elapsed_time: 1.0,
                pseudo_element: String::new(),
            }),
        );

        // If the base document borrow were held during observer callback execution,
        // this call would panic with BorrowMutError. It must succeed safely.
        native_doc.sync_animation_observers(0);

        assert!(
            *reentrancy_called.borrow(),
            "Re-entrant callback must be invoked safely"
        );
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "native"))]
    #[test]
    fn test_native_sync_animation_observers_all() {
        use crate::dom::observer::{TransitionLifecycleEvent, observe_transition_lifecycle};
        use blitz_dom::{BaseDocument, DocumentConfig};
        use blitz_traits::events::{BlitzAnimationEvent, DomEventData};
        use std::cell::RefCell;
        use std::rc::Rc;

        let base_doc = Rc::new(RefCell::new(BaseDocument::new(DocumentConfig::default())));
        let native_doc = Document::from_base(base_doc.clone());

        let target_node_id = {
            let mut base = base_doc.borrow_mut();
            let root_id = base.root_node().id;
            let mut mutator = base.mutate();
            let el = mutator.create_element(
                blitz_dom::QualName {
                    prefix: None,
                    ns: blitz_dom::ns!(html),
                    local: blitz_dom::LocalName::from("div"),
                },
                vec![blitz_dom::Attribute {
                    name: blitz_dom::QualName {
                        prefix: None,
                        ns: blitz_dom::ns!(html),
                        local: blitz_dom::LocalName::from("id"),
                    },
                    value: "box-all".to_string(),
                }],
            );
            mutator.append_children(root_id, &[el]);
            el
        };

        let events_log = Rc::new(RefCell::new(Vec::new()));
        let el_clone = events_log.clone();
        let _guard = observe_transition_lifecycle("box-all", move |ev| {
            el_clone.borrow_mut().push(ev);
        })
        .expect("observe_transition_lifecycle must succeed");

        queue_test_dom_event(
            &mut base_doc.borrow_mut(),
            target_node_id,
            DomEventData::AnimationEnd(BlitzAnimationEvent {
                animation_name: "zoom-in".to_string(),
                elapsed_time: 0.25,
                pseudo_element: String::new(),
            }),
        );

        native_doc.sync_animation_observers_all();

        assert_eq!(
            *events_log.borrow(),
            vec![TransitionLifecycleEvent::AnimationEnd {
                animation_name: "zoom-in".to_string(),
            }]
        );
        assert_eq!(peek_test_pending_events(&mut base_doc.borrow_mut()).len(), 1);
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "native"))]
    #[test]
    fn test_native_document_bind_live_base_in_place_upgrade() {
        use blitz_dom::{BaseDocument, DocumentConfig};
        use std::cell::RefCell;
        use std::rc::Rc;

        let ambient_base = Rc::new(RefCell::new(BaseDocument::new(DocumentConfig::default())));
        let doc = Document::from_unattached_base(ambient_base.clone());
        assert!(!doc.is_authoritative());

        let doc_clone = doc.clone();
        assert!(!doc_clone.is_authoritative());

        let live_base = Rc::new(RefCell::new(BaseDocument::new(DocumentConfig::default())));
        assert_ne!(ambient_base.borrow().id(), live_base.borrow().id());

        doc.bind_live_base(live_base.clone());

        assert!(doc.is_authoritative());
        assert!(doc_clone.is_authoritative());
        assert_eq!(doc_clone.base().borrow().id(), live_base.borrow().id());
        assert_eq!(doc.base().borrow().id(), live_base.borrow().id());
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "native"))]
    #[test]
    fn test_native_document_pump_hosted_observers() {
        use crate::dom::observer::{TransitionLifecycleEvent, observe_transition_lifecycle};
        use blitz_dom::{BaseDocument, DocumentConfig};
        use blitz_traits::events::{BlitzAnimationEvent, DomEventData};
        use std::cell::RefCell;
        use std::rc::Rc;

        let base_doc = Rc::new(RefCell::new(BaseDocument::new(DocumentConfig::default())));
        let native_doc = Document::from_base(base_doc.clone());

        let target_node_id = {
            let mut base = base_doc.borrow_mut();
            let root_id = base.root_node().id;
            let mut mutator = base.mutate();
            let el = mutator.create_element(
                blitz_dom::QualName {
                    prefix: None,
                    ns: blitz_dom::ns!(html),
                    local: blitz_dom::LocalName::from("div"),
                },
                vec![blitz_dom::Attribute {
                    name: blitz_dom::QualName {
                        prefix: None,
                        ns: blitz_dom::ns!(html),
                        local: blitz_dom::LocalName::from("id"),
                    },
                    value: "pump-box".to_string(),
                }],
            );
            mutator.append_children(root_id, &[el]);
            el
        };

        let events_log = Rc::new(RefCell::new(Vec::new()));
        let el_clone = events_log.clone();
        let _guard = observe_transition_lifecycle("pump-box", move |ev| {
            el_clone.borrow_mut().push(ev);
        })
        .expect("observe_transition_lifecycle must succeed");

        // External resolve / event queueing
        queue_test_dom_event(
            &mut base_doc.borrow_mut(),
            target_node_id,
            DomEventData::AnimationEnd(BlitzAnimationEvent {
                animation_name: "pump-anim-1".to_string(),
                elapsed_time: 0.1,
                pseudo_element: String::new(),
            }),
        );

        // Pump observers
        native_doc.pump_hosted_observers();

        assert_eq!(
            *events_log.borrow(),
            vec![TransitionLifecycleEvent::AnimationEnd {
                animation_name: "pump-anim-1".to_string(),
            }]
        );
        // Non-destructive: queue is not drained
        assert_eq!(peek_test_pending_events(&mut base_doc.borrow_mut()).len(), 1);

        // Subsequent pump without new events should be idempotent (no duplicated callbacks)
        native_doc.pump_hosted_observers();
        assert_eq!(events_log.borrow().len(), 1);

        // Re-register observer for second event
        let el_clone2 = events_log.clone();
        let _guard2 = observe_transition_lifecycle("pump-box", move |ev| {
            el_clone2.borrow_mut().push(ev);
        })
        .expect("observe_transition_lifecycle must succeed");

        // Second external event queued
        queue_test_dom_event(
            &mut base_doc.borrow_mut(),
            target_node_id,
            DomEventData::AnimationEnd(BlitzAnimationEvent {
                animation_name: "pump-anim-2".to_string(),
                elapsed_time: 0.2,
                pseudo_element: String::new(),
            }),
        );

        // Pump again
        native_doc.pump_hosted_observers();
        assert_eq!(
            *events_log.borrow(),
            vec![
                TransitionLifecycleEvent::AnimationEnd {
                    animation_name: "pump-anim-1".to_string(),
                },
                TransitionLifecycleEvent::AnimationEnd {
                    animation_name: "pump-anim-2".to_string(),
                },
            ]
        );
        assert_eq!(peek_test_pending_events(&mut base_doc.borrow_mut()).len(), 2);

        // Drain queue externally via EventDriver (simulating DioxusDocument::poll flush)
        flush_test_pending_events(&base_doc);
        assert!(!base_doc.borrow().has_pending_events());

        // Pumping after drain preserves monotonic sequence cursor without panic
        native_doc.pump_hosted_observers();
        assert_eq!(events_log.borrow().len(), 2);

        // Re-register observer for third event after drain
        let el_clone3 = events_log.clone();
        let _guard3 = observe_transition_lifecycle("pump-box", move |ev| {
            el_clone3.borrow_mut().push(ev);
        })
        .expect("observe_transition_lifecycle must succeed");

        queue_test_dom_event(
            &mut base_doc.borrow_mut(),
            target_node_id,
            DomEventData::AnimationEnd(BlitzAnimationEvent {
                animation_name: "pump-anim-3".to_string(),
                elapsed_time: 0.3,
                pseudo_element: String::new(),
            }),
        );

        native_doc.pump_hosted_observers();
        assert_eq!(
            *events_log.borrow(),
            vec![
                TransitionLifecycleEvent::AnimationEnd {
                    animation_name: "pump-anim-1".to_string(),
                },
                TransitionLifecycleEvent::AnimationEnd {
                    animation_name: "pump-anim-2".to_string(),
                },
                TransitionLifecycleEvent::AnimationEnd {
                    animation_name: "pump-anim-3".to_string(),
                },
            ]
        );
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "native"))]
    #[test]
    fn test_native_document_is_animating() {
        use blitz_dom::{BaseDocument, DocumentConfig};
        use std::cell::RefCell;
        use std::rc::Rc;

        let base_doc = Rc::new(RefCell::new(BaseDocument::new(DocumentConfig::default())));
        let native_doc = Document::from_base(base_doc.clone());
        assert!(!native_doc.is_animating());
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "native"))]
    #[test]
    fn test_element_attribute_empty_namespace_parity() {
        use blitz_dom::{BaseDocument, DocumentConfig, QualName, local_name, ns};
        use std::cell::RefCell;
        use std::rc::Rc;

        let base_doc = Rc::new(RefCell::new(BaseDocument::new(DocumentConfig::default())));
        let native_doc = Document::from_base(base_doc.clone());

        let target_node_id = {
            let mut base = base_doc.borrow_mut();
            let root_id = base.root_node().id;
            let mut mutator = base.mutate();
            let el = mutator.create_element(
                QualName::new(None, ns!(html), local_name!("div")),
                vec![blitz_dom::Attribute {
                    name: QualName::new(None, ns!(), local_name!("id")),
                    value: "attr-test-box".to_string(),
                }],
            );
            mutator.append_children(root_id, &[el]);
            el
        };

        let el = native_doc
            .element_by_id("attr-test-box")
            .expect("element attr-test-box must exist");

        // Initial state
        assert!(!el.has_attribute("data-state"));
        assert_eq!(el.get_attribute("data-state"), None);

        // 1. set_attribute with non-namespaced attribute
        el.set_attribute("data-state", "open");
        assert!(el.has_attribute("data-state"));
        assert_eq!(el.get_attribute("data-state"), Some("open".to_string()));

        // Inspect raw Blitz DOM attributes to assert strict empty namespace parity ns!()
        {
            let base = base_doc.borrow();
            let node = base.get_node(target_node_id).expect("node must exist");
            let elem_data = node.element_data().expect("must be element");
            let matching_attrs: Vec<_> = elem_data
                .attrs
                .iter()
                .filter(|a| &*a.name.local == "data-state")
                .collect();
            assert_eq!(
                matching_attrs.len(),
                1,
                "Must have exactly one data-state attribute"
            );
            assert_eq!(
                matching_attrs[0].name.ns,
                blitz_dom::ns!(),
                "Attribute namespace must strictly match empty namespace ns!()"
            );
            assert_eq!(matching_attrs[0].value, "open");
        }

        // 2. update attribute value
        el.set_attribute("data-state", "closed");
        assert!(el.has_attribute("data-state"));
        assert_eq!(el.get_attribute("data-state"), Some("closed".to_string()));

        // Assert zero duplicate entries and updated value in raw DOM
        {
            let base = base_doc.borrow();
            let node = base.get_node(target_node_id).expect("node must exist");
            let elem_data = node.element_data().expect("must be element");
            let matching_attrs: Vec<_> = elem_data
                .attrs
                .iter()
                .filter(|a| &*a.name.local == "data-state")
                .collect();
            assert_eq!(
                matching_attrs.len(),
                1,
                "Must not create duplicate attributes across updates"
            );
            assert_eq!(matching_attrs[0].name.ns, blitz_dom::ns!());
            assert_eq!(matching_attrs[0].value, "closed");
        }

        // 3. remove_attribute
        el.remove_attribute("data-state");
        assert!(!el.has_attribute("data-state"));
        assert_eq!(el.get_attribute("data-state"), None);

        // Assert attribute is completely gone from raw DOM
        {
            let base = base_doc.borrow();
            let node = base.get_node(target_node_id).expect("node must exist");
            let elem_data = node.element_data().expect("must be element");
            assert!(
                !elem_data
                    .attrs
                    .iter()
                    .any(|a| &*a.name.local == "data-state"),
                "Attribute must be removed from raw element attrs"
            );
        }
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "native"))]
    #[test]
    fn test_native_focus_options_and_focus_visible_parity() {
        use blitz_dom::{BaseDocument, DocumentConfig, FocusSource, QualName, local_name, ns};
        use std::cell::RefCell;
        use std::rc::Rc;

        let base_doc = Rc::new(RefCell::new(BaseDocument::new(DocumentConfig::default())));
        let native_doc = Document::from_base(base_doc.clone());

        let (btn_a_id, btn_b_id) = {
            let mut base = base_doc.borrow_mut();
            let root_id = base.root_node().id;
            let mut mutator = base.mutate();
            let container = mutator.create_element(
                QualName::new(None, ns!(html), local_name!("div")),
                vec![blitz_dom::Attribute {
                    name: QualName::new(None, ns!(), local_name!("id")),
                    value: "dialog-box".to_string(),
                }],
            );
            let btn_a = mutator.create_element(
                QualName::new(None, ns!(html), local_name!("button")),
                vec![blitz_dom::Attribute {
                    name: QualName::new(None, ns!(), local_name!("id")),
                    value: "btn-a".to_string(),
                }],
            );
            let btn_b = mutator.create_element(
                QualName::new(None, ns!(html), local_name!("button")),
                vec![blitz_dom::Attribute {
                    name: QualName::new(None, ns!(), local_name!("id")),
                    value: "btn-b".to_string(),
                }],
            );
            mutator.append_children(container, &[btn_b]);
            mutator.append_children(root_id, &[btn_a, container]);
            (btn_a, btn_b)
        };
        native_doc.resolve(0.0);

        let btn_a = native_doc.element_by_id("btn-a").expect("btn-a must exist");
        let dialog_box = native_doc
            .element_by_id("dialog-box")
            .expect("dialog-box must exist");
        let queried_btn = dialog_box
            .query_selector("button")
            .expect("scoped query_selector must find btn-b");
        assert_eq!(queried_btn.id().as_deref(), Some("btn-b"));
        assert_eq!(queried_btn.tag_name().as_deref(), Some("button"));

        // 1. Pointer focus clears keyboard modality -> :focus-visible is false
        base_doc
            .borrow_mut()
            .set_focus_to_with_source(btn_a_id, FocusSource::Pointer);
        assert!(btn_a.has_focus());
        assert!(!btn_a.matches_focus_visible());
        assert!(!native_doc.is_element_focus_visible("btn-a"));

        // 2. Programmatic focus with FocusOptions { focus_visible: Some(true) } overrides pointer modality
        queried_btn
            .focus_sync_with_options(FocusOptions::with_focus_visible(false, Some(true)))
            .expect("focus_sync_with_options must succeed");
        assert!(queried_btn.has_focus());
        assert!(queried_btn.matches_focus_visible());
        assert!(native_doc.is_element_focus_visible("btn-b"));

        // 3. Keyboard focus sets keyboard modality -> :focus-visible is true, then FocusOptions { focus_visible: Some(false) } suppresses ring
        base_doc
            .borrow_mut()
            .set_focus_to_with_source(btn_b_id, FocusSource::Keyboard);
        assert!(queried_btn.matches_focus_visible());

        native_doc
            .set_focus_with_options(
                "btn-a",
                FocusOptions::with_focus_visible(false, Some(false)),
            )
            .expect("set_focus_with_options must succeed");
        assert!(btn_a.has_focus());
        assert!(
            !btn_a.matches_focus_visible(),
            "focus_visible: Some(false) must suppress focus ring even after keyboard modality"
        );
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "native"))]
    #[test]
    fn test_native_pointer_capture_target_helpers_and_passive_move_observer() {
        use blitz_dom::{BaseDocument, DocumentConfig, QualName, local_name, ns};
        use blitz_traits::events::{
            BlitzPointerEvent, BlitzPointerId, MouseEventButton, MouseEventButtons, PointerCoords,
            PointerDetails, UiEvent, UiEventData,
        };
        use dioxus::html::PointerData;
        use std::cell::RefCell;
        use std::rc::Rc;

        let base_doc = Rc::new(RefCell::new(BaseDocument::new(DocumentConfig::default())));
        let native_doc = Document::from_base(base_doc.clone());

        let (toast_id, close_span_id) = {
            let mut base = base_doc.borrow_mut();
            let root_id = base.root_node().id;
            let mut mutator = base.mutate();
            let toast_li = mutator.create_element(
                QualName::new(None, ns!(html), local_name!("li")),
                vec![
                    blitz_dom::Attribute {
                        name: QualName::new(None, ns!(), local_name!("id")),
                        value: "toast-1".to_string(),
                    },
                    blitz_dom::Attribute {
                        name: QualName::new(None, ns!(), local_name!("style")),
                        value: "position: fixed; left: 10px; top: 10px; width: 200px; height: 60px; display: block;".to_string(),
                    },
                ],
            );
            let close_btn = mutator.create_element(
                QualName::new(None, ns!(html), local_name!("button")),
                vec![blitz_dom::Attribute {
                    name: QualName::new(None, ns!(), local_name!("id")),
                    value: "toast-close".to_string(),
                }],
            );
            let close_span = mutator.create_element(
                QualName::new(None, ns!(html), local_name!("span")),
                vec![blitz_dom::Attribute {
                    name: QualName::new(None, ns!(), local_name!("id")),
                    value: "toast-close-icon".to_string(),
                }],
            );
            mutator.append_children(close_btn, &[close_span]);
            mutator.append_children(toast_li, &[close_btn]);
            mutator.append_children(root_id, &[toast_li]);
            (toast_li, close_span)
        };
        native_doc.resolve(0.0);

        let moves = Rc::new(RefCell::new(Vec::new()));
        let moves_clone = moves.clone();
        let move_guard = crate::dom::observer::observe_pointer_move(move |x, y| {
            moves_clone.borrow_mut().push((x, y));
        })
        .expect("observe_pointer_move must succeed");

        let mk_pe = |x: f32, y: f32, buttons: MouseEventButtons| BlitzPointerEvent {
            id: BlitzPointerId::MOUSE,
            is_primary: true,
            coords: PointerCoords {
                page_x: x,
                page_y: y,
                screen_x: x,
                screen_y: y,
                client_x: x,
                client_y: y,
            },
            button: MouseEventButton::Main,
            buttons,
            mods: Default::default(),
            details: PointerDetails::default(),
            element: Default::default(),
            active_pointers: Default::default(),
        };

        // 1. Press down inside toast so mouse pointer (id=1) is active with Primary button
        native_doc.handle_ui_event(UiEvent::untimed(UiEventData::PointerDown(mk_pe(
            25.0,
            25.0,
            MouseEventButtons::Primary,
        ))));

        let toast_el = native_doc
            .element_by_id("toast-1")
            .expect("toast-1 must exist");
        let down_data_toast = PointerData::new(dioxus_native::NativePointerData::with_target(
            mk_pe(25.0, 25.0, MouseEventButtons::Primary),
            Rc::downgrade(&base_doc),
            toast_id,
        ));
        let pid = extract_pointer_id(&down_data_toast);
        assert_eq!(pid, 0);
        assert!(!is_interactive_button_target(&down_data_toast));

        // Nested span inside <button> must be detected as interactive button target
        let down_data_btn_icon = PointerData::new(dioxus_native::NativePointerData::with_target(
            mk_pe(25.0, 25.0, MouseEventButtons::Primary),
            Rc::downgrade(&base_doc),
            close_span_id,
        ));
        assert!(is_interactive_button_target(&down_data_btn_icon));

        // Acquire capture on toast_el
        toast_el
            .set_pointer_capture(pid)
            .expect("set_pointer_capture must succeed while button is active");
        assert!(toast_el.has_pointer_capture(pid));

        // Dispatch PointerMove outside toast bounds: passive observer still receives coordinates without stealing capture
        native_doc.handle_ui_event(UiEvent::untimed(UiEventData::PointerMove(mk_pe(
            350.0,
            420.0,
            MouseEventButtons::Primary,
        ))));
        assert_eq!(*moves.borrow(), vec![(350.0, 420.0)]);
        assert!(toast_el.has_pointer_capture(pid));

        toast_el
            .release_pointer_capture(pid)
            .expect("release_pointer_capture must succeed");
        assert!(!toast_el.has_pointer_capture(pid));

        native_doc.handle_ui_event(UiEvent::untimed(UiEventData::PointerUp(mk_pe(
            350.0,
            420.0,
            MouseEventButtons::None,
        ))));

        drop(move_guard);
        native_doc.handle_ui_event(UiEvent::untimed(UiEventData::PointerMove(mk_pe(
            400.0,
            450.0,
            MouseEventButtons::None,
        ))));
        assert_eq!(
            *moves.borrow(),
            vec![(350.0, 420.0)],
            "Dropped observe_pointer_move guard must clean up listener"
        );
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "native"))]
    #[test]
    fn test_native_presence_mid_open_animation_interrupt_waits_for_replacement() {
        use crate::dom::observer::{TransitionLifecycleEvent, observe_transition_lifecycle};
        use blitz_dom::{
            Attribute, BaseDocument, DocumentConfig, QualName, UserAgentStylesheet, local_name, ns,
        };
        use blitz_traits::events::DomEventData;
        use std::cell::RefCell;
        use std::rc::Rc;

        let base_doc = Rc::new(RefCell::new(BaseDocument::new(DocumentConfig::default())));
        base_doc
            .borrow_mut()
            .add_user_agent_stylesheet(UserAgentStylesheet::parse(
                r#"
                @keyframes accordion-down {
                    from { height: 0px; }
                    to { height: 100px; }
                }
                @keyframes accordion-up {
                    from { height: 100px; }
                    to { height: 0px; }
                }
                #panel[data-state="open"] {
                    animation: accordion-down 0.2s linear;
                }
                #panel[data-state="closed"] {
                    animation: accordion-up 0.2s linear;
                }
                "#,
            ));

        {
            let mut base = base_doc.borrow_mut();
            let root_id = base.root_node().id;
            let mut mutator = base.mutate();
            let el = mutator.create_element(
                QualName::new(None, ns!(html), local_name!("div")),
                vec![
                    Attribute {
                        name: QualName::new(None, ns!(), local_name!("id")),
                        value: "panel".to_string(),
                    },
                    Attribute {
                        name: QualName::new(None, ns!(), blitz_dom::LocalName::from("data-state")),
                        value: "open".to_string(),
                    },
                ],
            );
            mutator.append_children(root_id, &[el]);
        }

        let native_doc = Document::from_base(base_doc.clone());
        Document::with_current(native_doc.clone(), || {
            native_doc.resolve(0.0);
            assert!(
                native_doc.is_element_animating("panel"),
                "accordion-down must be active at t=0.0"
            );

            native_doc.resolve(0.08);
            assert!(
                native_doc.is_element_animating("panel"),
                "accordion-down must still be active at t=0.08"
            );

            let events_log = Rc::new(RefCell::new(Vec::new()));
            let log_clone = events_log.clone();
            let _guard = observe_transition_lifecycle("panel", move |ev| {
                log_clone.borrow_mut().push(ev);
            })
            .expect("observe_transition_lifecycle must succeed");

            let panel = native_doc
                .element_by_id("panel")
                .expect("panel must exist");
            panel.set_attribute("data-state", "closed");

            // Interrupt mid-open: cancels accordion-down and starts replacement accordion-up
            native_doc.resolve(0.08);
            assert!(
                peek_test_pending_events(&mut base_doc.borrow_mut())
                    .iter()
                    .any(|e| {
                        matches!(
                            &e.data,
                            DomEventData::AnimationCancel(anim) if anim.animation_name == "accordion-down"
                        )
                    }),
                "Stylo must queue AnimationCancel(accordion-down) on mid-open interrupt"
            );
            assert!(
                native_doc.is_element_animating("panel"),
                "Replacement accordion-up must keep element animating"
            );
            assert!(
                events_log.borrow().is_empty(),
                "Observer must not fire on AnimationCancel while replacement animation is active"
            );

            native_doc.resolve(0.18);
            assert!(
                events_log.borrow().is_empty(),
                "Observer must remain armed while accordion-up is still running"
            );

            // Replacement accordion-up finishes
            native_doc.resolve(0.30);
            assert!(!native_doc.is_element_animating("panel"));
            assert_eq!(
                *events_log.borrow(),
                vec![TransitionLifecycleEvent::AnimationEnd {
                    animation_name: "accordion-up".to_string(),
                }]
            );
        });
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "native"))]
    #[test]
    fn test_native_presence_mid_flight_transition_reversal_waits_for_final_end() {
        use crate::dom::observer::{TransitionLifecycleEvent, observe_transition_lifecycle};
        use blitz_dom::{
            Attribute, BaseDocument, DocumentConfig, QualName, UserAgentStylesheet, local_name, ns,
        };
        use blitz_traits::events::DomEventData;
        use std::cell::RefCell;
        use std::rc::Rc;

        let base_doc = Rc::new(RefCell::new(BaseDocument::new(DocumentConfig::default())));
        base_doc
            .borrow_mut()
            .add_user_agent_stylesheet(UserAgentStylesheet::parse(
                r#"
                #panel {
                    transition: height 0.2s linear;
                    height: 0px;
                }
                #panel[data-state="open"] {
                    height: 100px;
                }
                #panel[data-state="closed"] {
                    height: 0px;
                }
                "#,
            ));

        {
            let mut base = base_doc.borrow_mut();
            let root_id = base.root_node().id;
            let mut mutator = base.mutate();
            let el = mutator.create_element(
                QualName::new(None, ns!(html), local_name!("div")),
                vec![
                    Attribute {
                        name: QualName::new(None, ns!(), local_name!("id")),
                        value: "panel".to_string(),
                    },
                    Attribute {
                        name: QualName::new(None, ns!(), blitz_dom::LocalName::from("data-state")),
                        value: "closed".to_string(),
                    },
                ],
            );
            mutator.append_children(root_id, &[el]);
        }

        let native_doc = Document::from_base(base_doc.clone());
        Document::with_current(native_doc.clone(), || {
            // Establish baseline height: 0px
            native_doc.resolve(0.0);

            let panel = native_doc
                .element_by_id("panel")
                .expect("panel must exist");
            panel.set_attribute("data-state", "open");
            native_doc.resolve(0.0);
            assert!(
                native_doc.is_element_animating("panel"),
                "Opening height transition must start at t=0.0"
            );

            // Advance mid-flight
            native_doc.resolve(0.08);
            assert!(native_doc.is_element_animating("panel"));

            let events_log = Rc::new(RefCell::new(Vec::new()));
            let log_clone = events_log.clone();
            let _guard = observe_transition_lifecycle("panel", move |ev| {
                log_clone.borrow_mut().push(ev);
            })
            .expect("observe_transition_lifecycle must succeed");

            // Reverse mid-flight back to closed
            panel.set_attribute("data-state", "closed");
            native_doc.resolve(0.08);
            assert!(
                peek_test_pending_events(&mut base_doc.borrow_mut())
                    .iter()
                    .any(|e| {
                        matches!(
                            &e.data,
                            DomEventData::TransitionCancel(trans) if trans.property_name == "height"
                        )
                    }),
                "Mid-flight reversal must queue TransitionCancel(height)"
            );
            assert!(
                native_doc.is_element_animating("panel"),
                "Replacement height reversal transition must be active"
            );
            assert!(
                events_log.borrow().is_empty(),
                "Observer must not fire on TransitionCancel while replacement transition is active"
            );

            // Mid-reversal still running
            native_doc.resolve(0.12);
            assert!(
                events_log.borrow().is_empty(),
                "Observer must stay armed while reversal transition is still running"
            );

            // Reversal completes
            native_doc.resolve(0.35);
            assert!(!native_doc.is_element_animating("panel"));
            assert_eq!(
                *events_log.borrow(),
                vec![TransitionLifecycleEvent::TransitionEnd {
                    property_name: "height".to_string(),
                }]
            );
        });
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "native"))]
    #[test]
    fn test_native_presence_pre_registration_stale_event_watermark() {
        use crate::dom::observer::{TransitionLifecycleEvent, observe_transition_lifecycle};
        use blitz_dom::{Attribute, BaseDocument, DocumentConfig, QualName, local_name, ns};
        use blitz_traits::events::{BlitzAnimationEvent, DomEventData};
        use std::cell::RefCell;
        use std::rc::Rc;

        let base_doc = Rc::new(RefCell::new(BaseDocument::new(DocumentConfig::default())));
        let target_node_id = {
            let mut base = base_doc.borrow_mut();
            let root_id = base.root_node().id;
            let mut mutator = base.mutate();
            let el = mutator.create_element(
                QualName::new(None, ns!(html), local_name!("div")),
                vec![Attribute {
                    name: QualName::new(None, ns!(), local_name!("id")),
                    value: "panel".to_string(),
                }],
            );
            mutator.append_children(root_id, &[el]);
            el
        };

        let native_doc = Document::from_base(base_doc.clone());
        Document::with_current(native_doc.clone(), || {
            // Queue stale AnimationEnd BEFORE registering observer (simulating Pass-B pre-registration event)
            queue_test_dom_event(
                &mut base_doc.borrow_mut(),
                target_node_id,
                DomEventData::AnimationEnd(BlitzAnimationEvent {
                    animation_name: "stale-enter".to_string(),
                    elapsed_time: 0.2,
                    pseudo_element: String::new(),
                }),
            );

            let events_log = Rc::new(RefCell::new(Vec::new()));
            let log_clone = events_log.clone();
            let _guard = observe_transition_lifecycle("panel", move |ev| {
                log_clone.borrow_mut().push(ev);
            })
            .expect("observe_transition_lifecycle must succeed");

            // Even syncing from seq 0 or pumping must ignore the pre-registration stale event
            native_doc.sync_animation_observers(0);
            native_doc.pump_hosted_observers();
            assert!(
                events_log.borrow().is_empty(),
                "Stale AnimationEnd queued before registration must be ignored"
            );

            // Draining via EventDriver preserves monotonic sequence watermark
            flush_test_pending_events(&base_doc);
            assert!(!base_doc.borrow().has_pending_events());
            native_doc.pump_hosted_observers();
            assert!(events_log.borrow().is_empty());

            // Post-registration event delivers cleanly
            queue_test_dom_event(
                &mut base_doc.borrow_mut(),
                target_node_id,
                DomEventData::AnimationEnd(BlitzAnimationEvent {
                    animation_name: "live-exit".to_string(),
                    elapsed_time: 0.2,
                    pseudo_element: String::new(),
                }),
            );
            native_doc.pump_hosted_observers();
            assert_eq!(
                *events_log.borrow(),
                vec![TransitionLifecycleEvent::AnimationEnd {
                    animation_name: "live-exit".to_string(),
                }]
            );

            // Prove same-length post-flush batch is never skipped (length wrap-around eliminated)
            queue_test_dom_event(
                &mut base_doc.borrow_mut(),
                target_node_id,
                DomEventData::AnimationStart(BlitzAnimationEvent {
                    animation_name: "batch-1".to_string(),
                    elapsed_time: 0.0,
                    pseudo_element: String::new(),
                }),
            );
            native_doc.pump_hosted_observers();
            assert_eq!(peek_test_pending_events(&mut base_doc.borrow_mut()).len(), 2);
            flush_test_pending_events(&base_doc);
            assert!(!base_doc.borrow().has_pending_events());

            let batch2_log = Rc::new(RefCell::new(Vec::new()));
            let b2 = batch2_log.clone();
            let _guard2 = observe_transition_lifecycle("panel", move |ev| {
                b2.borrow_mut().push(ev);
            })
            .expect("observe_transition_lifecycle must succeed");

            // Push 2 new events after drain (identical queue length 2 as before drain)
            queue_test_dom_event(
                &mut base_doc.borrow_mut(),
                target_node_id,
                DomEventData::AnimationStart(BlitzAnimationEvent {
                    animation_name: "batch-2".to_string(),
                    elapsed_time: 0.0,
                    pseudo_element: String::new(),
                }),
            );
            queue_test_dom_event(
                &mut base_doc.borrow_mut(),
                target_node_id,
                DomEventData::AnimationEnd(BlitzAnimationEvent {
                    animation_name: "batch-2".to_string(),
                    elapsed_time: 0.2,
                    pseudo_element: String::new(),
                }),
            );
            assert_eq!(peek_test_pending_events(&mut base_doc.borrow_mut()).len(), 2);

            native_doc.pump_hosted_observers();
            assert_eq!(
                *batch2_log.borrow(),
                vec![TransitionLifecycleEvent::AnimationEnd {
                    animation_name: "batch-2".to_string(),
                }]
            );
        });
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "native"))]
    #[test]
    fn test_native_presence_multi_property_transition_waits_for_slowest() {
        use crate::dom::observer::{TransitionLifecycleEvent, observe_transition_lifecycle};
        use blitz_dom::{
            Attribute, BaseDocument, DocumentConfig, QualName, UserAgentStylesheet, local_name, ns,
        };
        use blitz_traits::events::DomEventData;
        use std::cell::RefCell;
        use std::rc::Rc;

        let base_doc = Rc::new(RefCell::new(BaseDocument::new(DocumentConfig::default())));
        base_doc
            .borrow_mut()
            .add_user_agent_stylesheet(UserAgentStylesheet::parse(
                r#"
                #panel {
                    transition: opacity 0.15s linear, height 0.2s linear;
                    opacity: 1;
                    height: 100px;
                }
                #panel[data-state="closed"] {
                    opacity: 0;
                    height: 0px;
                }
                "#,
            ));

        {
            let mut base = base_doc.borrow_mut();
            let root_id = base.root_node().id;
            let mut mutator = base.mutate();
            let el = mutator.create_element(
                QualName::new(None, ns!(html), local_name!("div")),
                vec![
                    Attribute {
                        name: QualName::new(None, ns!(), local_name!("id")),
                        value: "panel".to_string(),
                    },
                    Attribute {
                        name: QualName::new(None, ns!(), blitz_dom::LocalName::from("data-state")),
                        value: "open".to_string(),
                    },
                ],
            );
            mutator.append_children(root_id, &[el]);
        }

        let native_doc = Document::from_base(base_doc.clone());
        Document::with_current(native_doc.clone(), || {
            native_doc.resolve(0.0);

            let events_log = Rc::new(RefCell::new(Vec::new()));
            let log_clone = events_log.clone();
            let _guard = observe_transition_lifecycle("panel", move |ev| {
                log_clone.borrow_mut().push(ev);
            })
            .expect("observe_transition_lifecycle must succeed");

            let panel = native_doc
                .element_by_id("panel")
                .expect("panel must exist");
            panel.set_attribute("data-state", "closed");
            native_doc.resolve(0.0);
            assert!(native_doc.is_element_animating("panel"));

            // At t=0.16s, opacity (150ms) has ended while height (200ms) is still running
            native_doc.resolve(0.16);
            assert!(
                peek_test_pending_events(&mut base_doc.borrow_mut())
                    .iter()
                    .any(|e| {
                        matches!(
                            &e.data,
                            DomEventData::TransitionEnd(trans) if trans.property_name == "opacity"
                        )
                    }),
                "opacity TransitionEnd must have been queued at t=0.16s"
            );
            assert!(
                native_doc.is_element_animating("panel"),
                "height transition must still be active at t=0.16s"
            );
            assert!(
                events_log.borrow().is_empty(),
                "Observer must not tear down early when shorter opacity transition ends while height is still running"
            );

            // At t=0.22s, height (200ms) completes
            native_doc.resolve(0.22);
            assert!(!native_doc.is_element_animating("panel"));
            assert_eq!(
                *events_log.borrow(),
                vec![TransitionLifecycleEvent::TransitionEnd {
                    property_name: "height".to_string(),
                }]
            );
        });
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "native"))]
    #[test]
    fn test_native_presence_pseudo_element_events_ignored() {
        use crate::dom::observer::{TransitionLifecycleEvent, observe_transition_lifecycle};
        use blitz_dom::{Attribute, BaseDocument, DocumentConfig, QualName, local_name, ns};
        use blitz_traits::events::{BlitzAnimationEvent, BlitzTransitionEvent, DomEventData};
        use std::cell::RefCell;
        use std::rc::Rc;

        let base_doc = Rc::new(RefCell::new(BaseDocument::new(DocumentConfig::default())));
        let target_node_id = {
            let mut base = base_doc.borrow_mut();
            let root_id = base.root_node().id;
            let mut mutator = base.mutate();
            let el = mutator.create_element(
                QualName::new(None, ns!(html), local_name!("div")),
                vec![Attribute {
                    name: QualName::new(None, ns!(), local_name!("id")),
                    value: "panel".to_string(),
                }],
            );
            mutator.append_children(root_id, &[el]);
            el
        };

        let native_doc = Document::from_base(base_doc.clone());
        Document::with_current(native_doc.clone(), || {
            let events_log = Rc::new(RefCell::new(Vec::new()));
            let log_clone = events_log.clone();
            let _guard = observe_transition_lifecycle("panel", move |ev| {
                log_clone.borrow_mut().push(ev);
            })
            .expect("observe_transition_lifecycle must succeed");

            {
                let mut base = base_doc.borrow_mut();
                queue_test_dom_event(
                    &mut base,
                    target_node_id,
                    DomEventData::AnimationEnd(BlitzAnimationEvent {
                        animation_name: "pseudo-fade".to_string(),
                        elapsed_time: 0.1,
                        pseudo_element: "::before".to_string(),
                    }),
                );
                queue_test_dom_event(
                    &mut base,
                    target_node_id,
                    DomEventData::AnimationCancel(BlitzAnimationEvent {
                        animation_name: "pseudo-fade".to_string(),
                        elapsed_time: 0.1,
                        pseudo_element: "::after".to_string(),
                    }),
                );
                queue_test_dom_event(
                    &mut base,
                    target_node_id,
                    DomEventData::TransitionEnd(BlitzTransitionEvent {
                        property_name: "opacity".to_string(),
                        elapsed_time: 0.1,
                        pseudo_element: "::before".to_string(),
                    }),
                );
                queue_test_dom_event(
                    &mut base,
                    target_node_id,
                    DomEventData::TransitionCancel(BlitzTransitionEvent {
                        property_name: "height".to_string(),
                        elapsed_time: 0.1,
                        pseudo_element: "::after".to_string(),
                    }),
                );
            }

            native_doc.pump_hosted_observers();
            assert!(
                events_log.borrow().is_empty(),
                "Pseudo-element animation/transition end and cancel events must be ignored"
            );

            queue_test_dom_event(
                &mut base_doc.borrow_mut(),
                target_node_id,
                DomEventData::AnimationEnd(BlitzAnimationEvent {
                    animation_name: "host-fade".to_string(),
                    elapsed_time: 0.2,
                    pseudo_element: String::new(),
                }),
            );
            native_doc.pump_hosted_observers();
            assert_eq!(
                *events_log.borrow(),
                vec![TransitionLifecycleEvent::AnimationEnd {
                    animation_name: "host-fade".to_string(),
                }]
            );
        });
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "native"))]
    #[test]
    fn test_native_presence_terminal_cancel_fires_when_no_replacement() {
        use crate::dom::observer::{TransitionLifecycleEvent, observe_transition_lifecycle};
        use blitz_dom::{
            Attribute, BaseDocument, DocumentConfig, QualName, UserAgentStylesheet, local_name, ns,
        };
        use std::cell::RefCell;
        use std::rc::Rc;

        let base_doc = Rc::new(RefCell::new(BaseDocument::new(DocumentConfig::default())));
        base_doc
            .borrow_mut()
            .add_user_agent_stylesheet(UserAgentStylesheet::parse(
                r#"
                @keyframes exit-anim {
                    from { opacity: 1; }
                    to { opacity: 0; }
                }
                #panel[data-state="closed"] {
                    animation: exit-anim 0.2s linear;
                }
                #panel[data-cancel="true"] {
                    animation: none;
                }
                "#,
            ));

        {
            let mut base = base_doc.borrow_mut();
            let root_id = base.root_node().id;
            let mut mutator = base.mutate();
            let el = mutator.create_element(
                QualName::new(None, ns!(html), local_name!("div")),
                vec![
                    Attribute {
                        name: QualName::new(None, ns!(), local_name!("id")),
                        value: "panel".to_string(),
                    },
                    Attribute {
                        name: QualName::new(None, ns!(), blitz_dom::LocalName::from("data-state")),
                        value: "open".to_string(),
                    },
                ],
            );
            mutator.append_children(root_id, &[el]);
        }

        let native_doc = Document::from_base(base_doc.clone());
        Document::with_current(native_doc.clone(), || {
            native_doc.resolve(0.0);

            let events_log = Rc::new(RefCell::new(Vec::new()));
            let log_clone = events_log.clone();
            let _guard = observe_transition_lifecycle("panel", move |ev| {
                log_clone.borrow_mut().push(ev);
            })
            .expect("observe_transition_lifecycle must succeed");

            let panel = native_doc
                .element_by_id("panel")
                .expect("panel must exist");
            panel.set_attribute("data-state", "closed");
            native_doc.resolve(0.0);
            assert!(native_doc.is_element_animating("panel"));
            assert!(events_log.borrow().is_empty());

            native_doc.resolve(0.05);
            assert!(native_doc.is_element_animating("panel"));
            assert!(events_log.borrow().is_empty());

            // Terminal cancel: remove animation with no replacement
            panel.set_attribute("data-cancel", "true");
            native_doc.resolve(0.05);
            assert!(!native_doc.is_element_animating("panel"));
            assert_eq!(
                *events_log.borrow(),
                vec![TransitionLifecycleEvent::AnimationCancel {
                    animation_name: "exit-anim".to_string(),
                }]
            );
        });
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "native"))]
    #[test]
    fn test_native_measure_without_style_properties_restores_and_no_observers() {
        use crate::dom::observer::{observe_element_resize, observe_transition_lifecycle};
        use blitz_dom::{
            Attribute, BaseDocument, DocumentConfig, QualName, UserAgentStylesheet, local_name, ns,
        };
        use std::cell::RefCell;
        use std::rc::Rc;

        let base_doc = Rc::new(RefCell::new(BaseDocument::new(DocumentConfig::default())));
        {
            let mut base = base_doc.borrow_mut();
            {
                let mut vp = base.viewport_mut();
                vp.window_size = (1000, 800);
                vp.hidpi_scale = 1.0;
            }
            base.add_user_agent_stylesheet(UserAgentStylesheet::parse(
                r#"
                #pos {
                    position: fixed;
                    left: 0px;
                    top: 0px;
                    width: var(--pos-w);
                    height: var(--pos-h);
                    display: block;
                    transition: width 0.2s linear, height 0.2s linear;
                }
                #popup {
                    width: var(--pop-w);
                    height: var(--pop-h);
                    display: block;
                    transition: width 0.2s linear, height 0.2s linear;
                }
                #content {
                    height: 100%;
                    width: auto;
                    display: block;
                }
                #inner {
                    width: 200px;
                    height: 120px;
                    display: block;
                }
                "#,
            ));

            let root_id = base.root_node().id;
            let mut mutator = base.mutate();
            let pos = mutator.create_element(
                QualName::new(None, ns!(html), local_name!("div")),
                vec![
                    Attribute {
                        name: QualName::new(None, ns!(), local_name!("id")),
                        value: "pos".to_string(),
                    },
                    Attribute {
                        name: QualName::new(None, ns!(), local_name!("style")),
                        value: "--pos-w: 590px; --pos-h: 266px;".to_string(),
                    },
                ],
            );
            let popup = mutator.create_element(
                QualName::new(None, ns!(html), local_name!("div")),
                vec![
                    Attribute {
                        name: QualName::new(None, ns!(), local_name!("id")),
                        value: "popup".to_string(),
                    },
                    Attribute {
                        name: QualName::new(None, ns!(), local_name!("style")),
                        value: "--pop-w: 590px; --pop-h: 266px;".to_string(),
                    },
                ],
            );
            let content = mutator.create_element(
                QualName::new(None, ns!(html), local_name!("div")),
                vec![Attribute {
                    name: QualName::new(None, ns!(), local_name!("id")),
                    value: "content".to_string(),
                }],
            );
            let inner = mutator.create_element(
                QualName::new(None, ns!(html), local_name!("div")),
                vec![Attribute {
                    name: QualName::new(None, ns!(), local_name!("id")),
                    value: "inner".to_string(),
                }],
            );
            mutator.append_children(content, &[inner]);
            mutator.append_children(popup, &[content]);
            mutator.append_children(pos, &[popup]);
            mutator.append_children(root_id, &[pos]);
        }

        let native_doc = Document::from_base(base_doc.clone());
        Document::with_current(native_doc.clone(), || {
            native_doc.resolve(0.0);

            // Baseline geometry must reflect the constrained custom properties (590x266).
            let baseline_pos = native_doc
                .measure_unscaled_rect("pos")
                .expect("pos baseline rect");
            let baseline_popup = native_doc
                .measure_unscaled_rect("popup")
                .expect("popup baseline rect");
            assert!((baseline_pos.width - 590.0).abs() < 1.0);
            assert!((baseline_pos.height - 266.0).abs() < 1.0);
            assert!((baseline_popup.width - 590.0).abs() < 1.0);
            assert!((baseline_popup.height - 266.0).abs() < 1.0);

            let transition_events = Rc::new(RefCell::new(Vec::new()));
            let te_clone = transition_events.clone();
            let _trans_guard = observe_transition_lifecycle("popup", move |ev| {
                te_clone.borrow_mut().push(ev);
            })
            .expect("observe_transition_lifecycle must succeed");

            let resize_count = Rc::new(RefCell::new(0usize));
            let rc_clone = resize_count.clone();
            let _resize_guard = observe_element_resize("popup", move |_entry| {
                *rc_clone.borrow_mut() += 1;
            })
            .expect("observe_element_resize must succeed");

            // Pump once to establish resize observer baseline, then reset counter.
            native_doc.pump_hosted_observers();
            *resize_count.borrow_mut() = 0;

            let measured = native_doc
                .measure_without_style_properties(
                    "popup",
                    &[("pos", &["--pos-w", "--pos-h"]), ("popup", &["--pop-w", "--pop-h"])],
                )
                .expect("measure_without_style_properties must return Some");

            assert!(
                (measured.0 - 200.0).abs() < 1.0 && (measured.1 - 120.0).abs() < 1.0,
                "Expected natural content size ~(200, 120), got {:?}",
                measured
            );

            // Immediately after measurement: 0 observer notifications, 0 pending transition/animation DOM events.
            assert!(
                transition_events.borrow().is_empty(),
                "Expected 0 transition observer events during measurement, got {:?}",
                *transition_events.borrow()
            );
            assert!(
                peek_test_pending_events(&mut base_doc.borrow_mut()).is_empty(),
                "Expected 0 pending Blitz DOM transition/animation events during measurement"
            );
            assert_eq!(
                *resize_count.borrow(),
                0,
                "Expected 0 resize observer notifications during measurement"
            );

            // Original inline style attributes and restored layout must remain intact.
            let pos_el = native_doc.element_by_id("pos").expect("pos must exist");
            let popup_el = native_doc.element_by_id("popup").expect("popup must exist");
            assert_eq!(
                pos_el.get_attribute("style").as_deref(),
                Some("--pos-w: 590px; --pos-h: 266px;")
            );
            assert_eq!(
                popup_el.get_attribute("style").as_deref(),
                Some("--pop-w: 590px; --pop-h: 266px;")
            );

            // Advance subsequent frames and pump observers: restored sizes must stay 590x266,
            // no animations/transitions must start, 0 transition/animation DOM events must queue,
            // and 0 resize observer notifications must fire.
            native_doc.resolve(0.05);
            native_doc.resolve(0.25);
            native_doc.pump_hosted_observers();

            let restored_pos = native_doc
                .measure_unscaled_rect("pos")
                .expect("pos restored rect");
            let restored_popup = native_doc
                .measure_unscaled_rect("popup")
                .expect("popup restored rect");
            assert!((restored_pos.width - 590.0).abs() < 1.0);
            assert!((restored_pos.height - 266.0).abs() < 1.0);
            assert!((restored_popup.width - 590.0).abs() < 1.0);
            assert!((restored_popup.height - 266.0).abs() < 1.0);

            assert!(!native_doc.is_element_animating("pos"));
            assert!(!native_doc.is_element_animating("popup"));
            assert!(
                peek_test_pending_events(&mut base_doc.borrow_mut()).is_empty(),
                "Expected 0 Blitz transition/animation DOM events across subsequent frames"
            );
            assert!(
                transition_events.borrow().iter().all(|ev| matches!(
                    ev,
                    crate::dom::observer::TransitionLifecycleEvent::NoAnimation
                )),
                "Expected zero transition/animation lifecycle events (only NoAnimation fallback if resolved), got {:?}",
                *transition_events.borrow()
            );
            assert_eq!(
                *resize_count.borrow(),
                0,
                "Expected 0 resize observer notifications"
            );
        });
    }
}
