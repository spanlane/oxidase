use oxidase::dom::{ComputedOverflow, OverflowMode};
use oxidase::prelude::{ComputedOverflow as PreludeComputedOverflow, OverflowMode as PreludeOverflowMode};

#[test]
fn test_overflow_mode_parsing_and_predicates() {
    assert_eq!(OverflowMode::from_css_value("visible"), Some(OverflowMode::Visible));
    assert_eq!(OverflowMode::from_css_value(" HIDDEN "), Some(OverflowMode::Hidden));
    assert_eq!(OverflowMode::from_css_value("Clip"), Some(OverflowMode::Clip));
    assert_eq!(OverflowMode::from_css_value("scroll"), Some(OverflowMode::Scroll));
    assert_eq!(OverflowMode::from_css_value("auto"), Some(OverflowMode::Auto));
    assert_eq!(OverflowMode::from_css_value("overlay"), Some(OverflowMode::Overlay));
    assert_eq!(OverflowMode::from_css_value(""), None);
    assert_eq!(OverflowMode::from_css_value("unknown"), None);

    // Strictly scrollable only for auto | scroll | overlay
    assert!(!OverflowMode::Visible.is_scrollable());
    assert!(!OverflowMode::Hidden.is_scrollable());
    assert!(!OverflowMode::Clip.is_scrollable());
    assert!(OverflowMode::Scroll.is_scrollable());
    assert!(OverflowMode::Auto.is_scrollable());
    assert!(OverflowMode::Overlay.is_scrollable());

    // Clipping for everything except visible
    assert!(!OverflowMode::Visible.is_clipping());
    assert!(OverflowMode::Hidden.is_clipping());
    assert!(OverflowMode::Clip.is_clipping());
    assert!(OverflowMode::Scroll.is_clipping());
    assert!(OverflowMode::Auto.is_clipping());
    assert!(OverflowMode::Overlay.is_clipping());

    let split: PreludeComputedOverflow = ComputedOverflow {
        x: PreludeOverflowMode::Hidden,
        y: PreludeOverflowMode::Auto,
    };
    assert!(!split.is_scrollable_x());
    assert!(split.is_scrollable_y());
    assert!(split.is_scrollable());

    let non_scroll = ComputedOverflow {
        x: OverflowMode::Clip,
        y: OverflowMode::Hidden,
    };
    assert!(!non_scroll.is_scrollable_x());
    assert!(!non_scroll.is_scrollable_y());
    assert!(!non_scroll.is_scrollable());
}

#[cfg(not(feature = "native"))]
#[test]
fn test_mock_parent_element_and_computed_overflow_roundtrip() {
    use oxidase::dom::{Document, Element};

    let el = Element::mock();
    assert!(el.parent_element().is_none());
    assert_eq!(el.computed_overflow(), None);

    let doc = Document::mock();
    assert_eq!(doc.computed_overflow_by_id("drawer-scroll"), None);

    let expected = ComputedOverflow {
        x: OverflowMode::Hidden,
        y: OverflowMode::Auto,
    };
    doc.set_computed_overflow("drawer-scroll", expected);
    assert_eq!(doc.computed_overflow_by_id("drawer-scroll"), Some(expected));

    doc.clear_computed_overflow("drawer-scroll");
    assert_eq!(doc.computed_overflow_by_id("drawer-scroll"), None);
}

#[cfg(feature = "native")]
mod native_tests {
    use super::*;
    use blitz_dom::{Attribute, BaseDocument, DocumentConfig, LocalName, QualName, ns};
    use oxidase::dom::{Document, Element};
    use std::cell::RefCell;
    use std::rc::Rc;

    fn qname(tag: &'static str) -> QualName {
        QualName::new(None, ns!(html), LocalName::from(tag))
    }

    fn attr(name: &'static str, val: &str) -> Attribute {
        Attribute {
            name: QualName::new(None, ns!(), LocalName::from(name)),
            value: val.to_string(),
        }
    }

    fn new_doc_with_body() -> (Rc<RefCell<BaseDocument>>, Document, blitz_dom::NodeId) {
        let mut base = BaseDocument::new(DocumentConfig::default());
        {
            let mut vp = base.viewport_mut();
            vp.window_size = (800, 600);
            vp.hidpi_scale = 1.0;
        }
        let doc_root = base.root_node().id;
        let body_id = {
            let mut mutator = base.mutate();
            let html = mutator.create_element(
                qname("html"),
                vec![attr("style", "margin: 0; padding: 0; display: block;")],
            );
            let body = mutator.create_element(
                qname("body"),
                vec![attr("style", "margin: 0; padding: 0; display: block;")],
            );
            mutator.append_children(html, &[body]);
            mutator.append_children(doc_root, &[html]);
            body
        };
        let base_rc = Rc::new(RefCell::new(base));
        let doc = Document::from_base(base_rc.clone());
        (base_rc, doc, body_id)
    }

    // W0-2 Assertion 1: All CSS overflow keywords + split axes + display: none fallback + computed_overflow_by_id
    #[test]
    fn test_native_computed_overflow_all_keywords_and_split_axes() {
        let (base_rc, doc, body_id) = new_doc_with_body();
        {
            let mut base = base_rc.borrow_mut();
            let mut mutator = base.mutate();
            let cases = [
                ("ov-visible", "overflow: visible; width: 100px; height: 50px; display: block;"),
                ("ov-hidden", "overflow: hidden; width: 100px; height: 50px; display: block;"),
                ("ov-clip", "overflow: clip; width: 100px; height: 50px; display: block;"),
                ("ov-scroll", "overflow: scroll; width: 100px; height: 50px; display: block;"),
                ("ov-auto", "overflow: auto; width: 100px; height: 50px; display: block;"),
                ("ov-overlay", "overflow: overlay; width: 100px; height: 50px; display: block;"),
                (
                    "ov-split",
                    "overflow-x: hidden; overflow-y: auto; width: 100px; height: 50px; display: block;",
                ),
                (
                    "ov-display-none",
                    "display: none; overflow-x: clip; overflow-y: scroll;",
                ),
                (
                    "ov-display-none-clip",
                    "display: none; overflow: clip;",
                ),
            ];
            let mut children = Vec::new();
            for (id, style) in cases {
                let el = mutator.create_element(
                    qname("div"),
                    vec![attr("id", id), attr("style", style)],
                );
                children.push(el);
            }
            mutator.append_children(body_id, &children);
        }
        doc.resolve(0.0);

        let visible = doc.computed_overflow_by_id("ov-visible").expect("visible");
        assert_eq!(visible, ComputedOverflow { x: OverflowMode::Visible, y: OverflowMode::Visible });
        assert!(!visible.is_scrollable());

        let hidden = doc.computed_overflow_by_id("ov-hidden").expect("hidden");
        assert_eq!(hidden, ComputedOverflow { x: OverflowMode::Hidden, y: OverflowMode::Hidden });
        assert!(!hidden.is_scrollable());

        let clip = doc.computed_overflow_by_id("ov-clip").expect("clip");
        assert_eq!(clip, ComputedOverflow { x: OverflowMode::Clip, y: OverflowMode::Clip });
        assert!(!clip.is_scrollable());

        let scroll = doc.computed_overflow_by_id("ov-scroll").expect("scroll");
        assert_eq!(scroll, ComputedOverflow { x: OverflowMode::Scroll, y: OverflowMode::Scroll });
        assert!(scroll.is_scrollable());

        let auto = doc.computed_overflow_by_id("ov-auto").expect("auto");
        assert_eq!(auto, ComputedOverflow { x: OverflowMode::Auto, y: OverflowMode::Auto });
        assert!(auto.is_scrollable());

        // Stylo parses CSS `overflow: overlay` as `Auto`, preserving `is_scrollable() == true`
        let overlay = doc.computed_overflow_by_id("ov-overlay").expect("overlay");
        assert_eq!(overlay, ComputedOverflow { x: OverflowMode::Auto, y: OverflowMode::Auto });
        assert!(overlay.is_scrollable());

        let split = doc.computed_overflow_by_id("ov-split").expect("split");
        assert_eq!(split, ComputedOverflow { x: OverflowMode::Hidden, y: OverflowMode::Auto });
        assert!(!split.is_scrollable_x());
        assert!(split.is_scrollable_y());
        assert!(split.is_scrollable());

        // Element inside display: none uses resolved_style_value fallback.
        // Per CSS Overflow 3 §3.1, pairing `clip` with `scroll` computes `clip` -> `hidden`.
        let display_none = doc.computed_overflow_by_id("ov-display-none").expect("display-none fallback");
        assert_eq!(display_none, ComputedOverflow { x: OverflowMode::Hidden, y: OverflowMode::Scroll });
        assert!(!display_none.is_scrollable_x());
        assert!(display_none.is_scrollable_y());

        let display_none_clip = doc
            .computed_overflow_by_id("ov-display-none-clip")
            .expect("display-none clip fallback");
        assert_eq!(display_none_clip, ComputedOverflow { x: OverflowMode::Clip, y: OverflowMode::Clip });
        assert!(!display_none_clip.is_scrollable());

        assert_eq!(doc.computed_overflow_by_id("does-not-exist"), None);
    }

    // W0-2 Assertion 2: Overflowing hidden and clip containers have scroll_height > client_height AND is_scrollable_y == false
    #[test]
    fn test_native_hidden_and_clip_overflowing_containers_not_scrollable() {
        let (base_rc, doc, body_id) = new_doc_with_body();
        {
            let mut base = base_rc.borrow_mut();
            let mut mutator = base.mutate();
            for (id, kw) in [("hidden-box", "hidden"), ("clip-box", "clip")] {
                let container = mutator.create_element(
                    qname("div"),
                    vec![
                        attr("id", id),
                        attr(
                            "style",
                            &format!("width: 200px; height: 100px; overflow: {kw}; display: block;"),
                        ),
                    ],
                );
                let tall_child = mutator.create_element(
                    qname("div"),
                    vec![attr("style", "width: 200px; height: 320px; display: block;")],
                );
                mutator.append_children(container, &[tall_child]);
                mutator.append_children(body_id, &[container]);
            }
        }
        doc.resolve(0.0);

        for id in ["hidden-box", "clip-box"] {
            let el = doc.element_by_id(id).expect("container must exist");
            let sh = el.scroll_height_sync().expect("scroll_height_sync");
            let ch = el.client_height_sync().expect("client_height_sync");
            assert!(
                sh > ch,
                "{id}: expected scroll_height ({sh}) > client_height ({ch})"
            );
            let ov = el.computed_overflow().expect("computed_overflow must resolve");
            assert!(
                !ov.is_scrollable_y(),
                "{id}: computed_overflow().is_scrollable_y() must be false, got {ov:?}"
            );
        }
    }

    // W0-2 Assertion 3: parent_element() walk terminates cleanly at body -> html -> None (never Document root)
    #[test]
    fn test_native_parent_element_walk_terminates_at_html_never_document_root() {
        let (base_rc, doc, body_id) = new_doc_with_body();
        {
            let mut base = base_rc.borrow_mut();
            let mut mutator = base.mutate();
            let outer_div = mutator.create_element(qname("div"), vec![attr("id", "outer-div")]);
            let section = mutator.create_element(qname("section"), vec![attr("id", "mid-section")]);
            let inner_div = mutator.create_element(qname("div"), vec![attr("id", "inner-div")]);
            let leaf_btn = mutator.create_element(qname("button"), vec![attr("id", "leaf-btn")]);
            mutator.append_children(inner_div, &[leaf_btn]);
            mutator.append_children(section, &[inner_div]);
            mutator.append_children(outer_div, &[section]);
            mutator.append_children(body_id, &[outer_div]);
        }
        doc.resolve(0.0);

        let mut tags = Vec::new();
        let mut cur = doc.element_by_id("leaf-btn");
        while let Some(el) = cur {
            let tag = el
                .tag_name()
                .expect("every yielded Element must have an element tag_name (never Document root)");
            tags.push(tag.to_ascii_lowercase());
            cur = el.parent_element();
        }
        assert_eq!(tags, vec!["button", "div", "section", "div", "body", "html"]);
    }

    // W0-2 Assertion 4: Untyped/un-IDed leaf inside data-swipe-ignore & data-base-ui-swipe-ignore
    #[test]
    fn test_native_unided_leaf_parent_walk_and_swipe_ignore_closest() {
        let (base_rc, doc, body_id) = new_doc_with_body();
        let (leaf_a_id, leaf_b_id) = {
            let mut base = base_rc.borrow_mut();
            let mut mutator = base.mutate();

            let ignore_a = mutator.create_element(
                qname("div"),
                vec![attr("data-swipe-ignore", ""), attr("data-marker", "a")],
            );
            let wrap_a = mutator.create_element(qname("span"), vec![]);
            let leaf_a = mutator.create_element(qname("em"), vec![]);
            mutator.append_children(wrap_a, &[leaf_a]);
            mutator.append_children(ignore_a, &[wrap_a]);

            let ignore_b = mutator.create_element(
                qname("div"),
                vec![attr("data-base-ui-swipe-ignore", "y"), attr("data-marker", "b")],
            );
            let wrap_b = mutator.create_element(qname("span"), vec![]);
            let leaf_b = mutator.create_element(qname("em"), vec![]);
            mutator.append_children(wrap_b, &[leaf_b]);
            mutator.append_children(ignore_b, &[wrap_b]);

            mutator.append_children(body_id, &[ignore_a, ignore_b]);
            (leaf_a, leaf_b)
        };
        doc.resolve(0.0);

        for (leaf_nid, expected_marker) in [(leaf_a_id, "a"), (leaf_b_id, "b")] {
            let leaf = Element::from_native(base_rc.clone(), leaf_nid);
            assert_eq!(leaf.id(), None, "leaf must be un-IDed");

            // Walk via parent_element() to locate ancestor carrying swipe-ignore attribute
            let mut found_via_walk = None;
            let mut cur = Some(leaf.clone());
            while let Some(el) = cur {
                if el.has_attribute("data-swipe-ignore")
                    || el.has_attribute("data-base-ui-swipe-ignore")
                {
                    found_via_walk = Some(el);
                    break;
                }
                cur = el.parent_element();
            }
            let walked = found_via_walk.expect("parent_element walk must find swipe-ignore ancestor");
            assert_eq!(
                walked.get_attribute("data-marker").as_deref(),
                Some(expected_marker)
            );

            // Must match closest("[data-swipe-ignore], [data-base-ui-swipe-ignore]")
            let via_closest = leaf
                .closest("[data-swipe-ignore], [data-base-ui-swipe-ignore]")
                .expect("closest must match swipe-ignore ancestor");
            assert_eq!(
                via_closest.get_attribute("data-marker").as_deref(),
                Some(expected_marker)
            );
        }
    }

    // W0-2 Assertion 5: Scrollable overflow-y: auto container top / midway / bottom boundary readings
    #[test]
    fn test_native_scrollable_auto_container_top_midway_bottom_boundaries() {
        let (base_rc, doc, body_id) = new_doc_with_body();
        {
            let mut base = base_rc.borrow_mut();
            let mut mutator = base.mutate();
            let scroller = mutator.create_element(
                qname("div"),
                vec![
                    attr("id", "auto-scroller"),
                    attr(
                        "style",
                        "width: 200px; height: 100px; overflow-y: auto; display: block;",
                    ),
                ],
            );
            let child = mutator.create_element(
                qname("div"),
                vec![attr("style", "width: 200px; height: 300px; display: block;")],
            );
            mutator.append_children(scroller, &[child]);
            mutator.append_children(body_id, &[scroller]);
        }
        doc.resolve(0.0);

        let scroller = doc
            .element_by_id("auto-scroller")
            .expect("auto-scroller must exist");
        let ov = scroller
            .computed_overflow()
            .expect("computed_overflow must resolve");
        assert!(ov.is_scrollable_y());

        let ch = scroller.client_height_sync().expect("client_height");
        let sh = scroller.scroll_height_sync().expect("scroll_height");
        assert!((ch - 100.0).abs() < 1.0, "expected ch~100, got {ch}");
        assert!((sh - 300.0).abs() < 1.0, "expected sh~300, got {sh}");

        // Top
        let top_y = scroller.scroll_y_sync().expect("scroll_y top");
        assert_eq!(top_y, 0.0);

        // Midway
        scroller.scroll_to_sync(0.0, 100.0).expect("scroll_to midway");
        let mid_y = scroller.scroll_y_sync().expect("scroll_y midway");
        assert!((mid_y - 100.0).abs() < 1.0, "expected mid_y~100, got {mid_y}");
        assert!(mid_y + ch < sh);

        // Bottom
        scroller.scroll_to_sync(0.0, 200.0).expect("scroll_to bottom");
        let bot_y = scroller.scroll_y_sync().expect("scroll_y bottom");
        assert!(
            bot_y + ch >= sh - 0.5,
            "expected scroll_y ({bot_y}) + client_height ({ch}) >= scroll_height ({sh})"
        );
    }
}
