use oxidase::dom::observer::{
    observe_window_blur as observer_observe_window_blur,
    observe_window_focus as observer_observe_window_focus,
    observe_window_resize as observer_observe_window_resize,
};
#[cfg(not(feature = "native"))]
use oxidase::dom::{Element, Rect};
use oxidase::dom::{Document, observe_window_blur, observe_window_focus, observe_window_resize};
use oxidase::time::local_today_ymd;
use std::cell::RefCell;
use std::rc::Rc;

fn run_window_blur_focus_parity_assertions(doc: &Document) {
    // 1. Symmetric blur/focus log with zero registry cross-talk
    let log = Rc::new(RefCell::new(Vec::<&'static str>::new()));
    let blur_log = log.clone();
    let blur_guard = observer_observe_window_blur(move || {
        blur_log.borrow_mut().push("blur");
    })
    .expect("observe_window_blur must succeed");
    let focus_log = log.clone();
    let focus_guard = observer_observe_window_focus(move || {
        focus_log.borrow_mut().push("focus");
    })
    .expect("observe_window_focus must succeed");

    doc.dispatch_window_blur();
    doc.dispatch_window_focus();
    doc.dispatch_window_blur();
    doc.dispatch_window_focus();
    assert_eq!(*log.borrow(), vec!["blur", "focus", "blur", "focus"]);
    drop(blur_guard);
    drop(focus_guard);

    // 2. Double-subscribe selective teardown
    let c1 = Rc::new(RefCell::new(0usize));
    let c2 = Rc::new(RefCell::new(0usize));
    let c1_clone = c1.clone();
    let c2_clone = c2.clone();
    let g1 = observe_window_focus(move || {
        *c1_clone.borrow_mut() += 1;
    })
    .expect("g1 observe_window_focus must succeed");
    let g2 = observer_observe_window_focus(move || {
        *c2_clone.borrow_mut() += 1;
    })
    .expect("g2 observe_window_focus must succeed");

    doc.dispatch_window_focus();
    assert_eq!((*c1.borrow(), *c2.borrow()), (1, 1));

    drop(g1);
    doc.dispatch_window_focus();
    assert_eq!((*c1.borrow(), *c2.borrow()), (1, 2));

    drop(g2);
    doc.dispatch_window_focus();
    assert_eq!((*c1.borrow(), *c2.borrow()), (1, 2));

    // 3. Re-entrancy: dropping another guard + invoking dispatch_window_focus / Document::current() inside callback
    let victim_guard = Rc::new(RefCell::new(Some(
        observe_window_focus(|| {}).expect("victim focus observer must succeed"),
    )));
    let victim_for_cb = victim_guard.clone();
    let reentrant_depth = Rc::new(RefCell::new(0usize));
    let depth_for_cb = reentrant_depth.clone();
    let doc_for_cb = doc.clone();
    let primary_guard = observe_window_focus(move || {
        let _ = Document::current();
        victim_for_cb.borrow_mut().take();
        let mut depth = depth_for_cb.borrow_mut();
        *depth += 1;
        if *depth == 1 {
            drop(depth);
            doc_for_cb.dispatch_window_focus();
        }
    })
    .expect("reentrant observe_window_focus must succeed");

    doc.dispatch_window_focus();
    assert!(
        victim_guard.borrow().is_none(),
        "victim guard must have been dropped safely inside callback"
    );
    assert_eq!(
        *reentrant_depth.borrow(),
        1,
        "reentrant try_borrow_mut skips self-reentry without panicking"
    );
    drop(primary_guard);

    // 4. W0-4b window resize observer parity + guard teardown
    let resize_count = Rc::new(RefCell::new(0usize));
    let r1 = resize_count.clone();
    let rg1 = observe_window_resize(move || {
        *r1.borrow_mut() += 1;
    })
    .expect("observe_window_resize must succeed");
    let r2 = resize_count.clone();
    let rg2 = observer_observe_window_resize(move || {
        *r2.borrow_mut() += 10;
    })
    .expect("dom::observer::observe_window_resize must succeed");

    doc.dispatch_window_resize();
    assert_eq!(*resize_count.borrow(), 11);

    drop(rg1);
    doc.dispatch_window_resize();
    assert_eq!(*resize_count.borrow(), 21);

    drop(rg2);
    doc.dispatch_window_resize();
    assert_eq!(*resize_count.borrow(), 21);
}

#[test]
fn test_local_today_ymd_returns_valid_calendar_date() {
    let (year, month, day) = local_today_ymd();
    assert!(year >= 1970, "unexpected year: {year}");
    assert!((1..=12).contains(&month), "invalid month: {month}");
    assert!((1..=31).contains(&day), "invalid day: {day}");
}

#[cfg(not(feature = "native"))]
#[test]
fn test_mock_batch2_substrate_apis() {
    let doc = Document::mock();

    let el = Element::mock();
    let rect: Option<Rect> = el.offset_rect();
    assert_eq!(rect, None);

    let guard = observe_window_blur(|| {}).expect("mock observe_window_blur must succeed");
    drop(guard);
    let guard2 = observer_observe_window_blur(|| {}).expect("re-export must succeed");
    drop(guard2);

    run_window_blur_focus_parity_assertions(&doc);
}

#[cfg(feature = "native")]
mod native_tests {
    use super::*;
    use blitz_dom::{Attribute, BaseDocument, DocumentConfig, LocalName, QualName, ns};
    use oxidase::dom::Rect;

    fn qname(tag: &'static str) -> QualName {
        QualName::new(None, ns!(html), LocalName::from(tag))
    }

    fn attr(name: &'static str, val: &str) -> Attribute {
        Attribute {
            name: QualName::new(None, ns!(), LocalName::from(name)),
            value: val.to_string(),
        }
    }

    #[test]
    fn test_native_element_offset_rect() {
        let base_doc = Rc::new(RefCell::new(BaseDocument::new(DocumentConfig::default())));
        let doc = Document::from_base(base_doc.clone());

        {
            let mut base = base_doc.borrow_mut();
            let root_id = base.root_node().id;
            let mut mutator = base.mutate();
            let html = mutator.create_element(qname("html"), vec![]);
            let body = mutator.create_element(
                qname("body"),
                vec![attr("style", "margin: 0; padding: 0;")],
            );
            let outer = mutator.create_element(
                qname("div"),
                vec![attr(
                    "style",
                    "position: relative; margin-left: 100px; margin-top: 50px; padding-left: 10px; padding-top: 8px; border: 2px solid black;",
                )],
            );
            let target = mutator.create_element(
                qname("div"),
                vec![
                    attr("id", "offset-target"),
                    attr(
                        "style",
                        "margin-left: 24px; margin-top: 12px; width: 120px; height: 40px; display: block;",
                    ),
                ],
            );
            mutator.append_children(outer, &[target]);
            mutator.append_children(body, &[outer]);
            mutator.append_children(html, &[body]);
            mutator.append_children(root_id, &[html]);
        }
        doc.resolve(0.0);

        let target = doc
            .element_by_id("offset-target")
            .expect("offset-target must exist");
        let offset_rect: Rect = target
            .offset_rect()
            .expect("native Element::offset_rect must return Some(Rect)");

        // Offset relative to positioned `outer` padding edge: padding (10, 8) + margin (24, 12) = (34, 20)
        assert!((offset_rect.x - 34.0).abs() < 1.0, "got x={}", offset_rect.x);
        assert!((offset_rect.y - 20.0).abs() < 1.0, "got y={}", offset_rect.y);
        assert!(
            (offset_rect.width - 120.0).abs() < 1.0,
            "got width={}",
            offset_rect.width
        );
        assert!(
            (offset_rect.height - 40.0).abs() < 1.0,
            "got height={}",
            offset_rect.height
        );
    }

    #[test]
    fn test_native_observe_window_blur_and_guard_cleanup() {
        let base_doc = Rc::new(RefCell::new(BaseDocument::new(DocumentConfig::default())));
        let doc = Document::from_base(base_doc);

        let count = Rc::new(RefCell::new(0usize));
        let count_clone = count.clone();
        let guard = observer_observe_window_blur(move || {
            *count_clone.borrow_mut() += 1;
        })
        .expect("observe_window_blur via dom::observer must succeed");
        let guard_reexport =
            observe_window_blur(|| {}).expect("re-exported observe_window_blur must succeed");

        doc.dispatch_window_blur();
        assert_eq!(*count.borrow(), 1);

        doc.dispatch_window_blur();
        assert_eq!(*count.borrow(), 2);

        drop(guard);
        drop(guard_reexport);
        doc.dispatch_window_blur();
        assert_eq!(
            *count.borrow(),
            2,
            "Dropped observe_window_blur guard must remove observer"
        );
    }

    #[test]
    fn test_native_observe_window_focus_symmetry_and_reentrancy() {
        let base_doc = Rc::new(RefCell::new(BaseDocument::new(DocumentConfig::default())));
        let doc = Document::from_base(base_doc);
        Document::with_current(doc.clone(), || {
            run_window_blur_focus_parity_assertions(&doc);
        });
    }
}
