use blitz_dom::{Attribute, BaseDocument, DocumentConfig, NodeId, QualName, local_name, ns};
use oxidase_floating_ui::compute_position;
use oxidase_floating_ui::geometry::{ElementOrVirtual, Placement};
use oxidase_floating_ui::middleware::{
    Flip, FlipOptions, Offset, OffsetOptions, OffsetOptionsValues, Shift, ShiftOptions,
};
use oxidase_floating_ui::platform::NativeFloatingPlatform;
use oxidase_floating_ui::types::ComputePositionConfig;

fn setup_test_doc(
    window_size: (u32, u32),
    ref_style: &str,
    float_style: &str,
) -> (BaseDocument, NodeId, NodeId) {
    let mut doc = BaseDocument::new(DocumentConfig::default());
    {
        let mut vp = doc.viewport_mut();
        vp.window_size = window_size;
        vp.hidpi_scale = 1.0;
    }
    let doc_root = doc.root_node().id;
    let root_id = {
        let mut mutator = doc.mutate();
        let html_id = mutator.create_element(
            QualName::new(None, ns!(), local_name!("html")),
            vec![
                Attribute {
                    name: QualName::new(None, ns!(), local_name!("id")),
                    value: "app-root".into(),
                },
                Attribute {
                    name: QualName::new(None, ns!(), local_name!("style")),
                    value: format!(
                        "width: {}px; height: {}px; margin: 0; padding: 0; position: relative; display: block;",
                        window_size.0, window_size.1
                    ),
                },
            ],
        );
        mutator.append_children(doc_root, &[html_id]);
        html_id
    };

    let ref_id = {
        let mut mutator = doc.mutate();
        let rid = mutator.create_element(
            QualName::new(None, ns!(), local_name!("button")),
            vec![
                Attribute {
                    name: QualName::new(None, ns!(), local_name!("id")),
                    value: "ref".into(),
                },
                Attribute {
                    name: QualName::new(None, ns!(), local_name!("style")),
                    value: ref_style.into(),
                },
            ],
        );
        mutator.append_children(root_id, &[rid]);
        rid
    };

    let float_id = {
        let mut mutator = doc.mutate();
        let fid = mutator.create_element(
            QualName::new(None, ns!(), local_name!("div")),
            vec![
                Attribute {
                    name: QualName::new(None, ns!(), local_name!("id")),
                    value: "float".into(),
                },
                Attribute {
                    name: QualName::new(None, ns!(), local_name!("style")),
                    value: float_style.into(),
                },
            ],
        );
        mutator.append_children(root_id, &[fid]);
        fid
    };

    doc.resolve_at_time_origin();
    (doc, ref_id, float_id)
}

#[test]
fn test_platform_base_placements() {
    // Reference: x=200, y=200, w=100, h=50
    // Floating: w=60, h=40
    let (doc, ref_id, float_id) = setup_test_doc(
        (1000, 800),
        "position: absolute; left: 200px; top: 200px; width: 100px; height: 50px; display: block;",
        "position: absolute; left: 0px; top: 0px; width: 60px; height: 40px; display: block;",
    );

    let platform = NativeFloatingPlatform::from_base(doc);

    // 1. Bottom: x = 200 + (100 - 60)/2 = 220, y = 200 + 50 = 250
    let res_bottom = compute_position(
        ElementOrVirtual::Element(&ref_id),
        &float_id,
        ComputePositionConfig::new(&platform).placement(Placement::Bottom),
    );
    assert_eq!(res_bottom.placement, Placement::Bottom);
    assert_eq!(res_bottom.x, 220.0);
    assert_eq!(res_bottom.y, 250.0);

    // 2. Top: x = 220, y = 200 - 40 = 160
    let res_top = compute_position(
        ElementOrVirtual::Element(&ref_id),
        &float_id,
        ComputePositionConfig::new(&platform).placement(Placement::Top),
    );
    assert_eq!(res_top.placement, Placement::Top);
    assert_eq!(res_top.x, 220.0);
    assert_eq!(res_top.y, 160.0);

    // 3. Left: x = 200 - 60 = 140, y = 200 + (50 - 40)/2 = 205
    let res_left = compute_position(
        ElementOrVirtual::Element(&ref_id),
        &float_id,
        ComputePositionConfig::new(&platform).placement(Placement::Left),
    );
    assert_eq!(res_left.placement, Placement::Left);
    assert_eq!(res_left.x, 140.0);
    assert_eq!(res_left.y, 205.0);

    // 4. Right: x = 200 + 100 = 300, y = 205
    let res_right = compute_position(
        ElementOrVirtual::Element(&ref_id),
        &float_id,
        ComputePositionConfig::new(&platform).placement(Placement::Right),
    );
    assert_eq!(res_right.placement, Placement::Right);
    assert_eq!(res_right.x, 300.0);
    assert_eq!(res_right.y, 205.0);
}

#[test]
fn test_platform_offset_middleware() {
    // Reference: x=200, y=200, w=100, h=50
    // Floating: w=60, h=40
    let (doc, ref_id, float_id) = setup_test_doc(
        (1000, 800),
        "position: absolute; left: 200px; top: 200px; width: 100px; height: 50px; display: block;",
        "position: absolute; left: 0px; top: 0px; width: 60px; height: 40px; display: block;",
    );

    let platform = NativeFloatingPlatform::from_base(doc);

    // Offset: main_axis = 15.0, cross_axis = 10.0
    let offset_mw = Offset::new(OffsetOptions::Values(
        OffsetOptionsValues::default()
            .main_axis(15.0)
            .cross_axis(10.0),
    ));

    // Bottom: base = (220, 250) -> main_axis adds to Y, cross_axis adds to X
    let res_bottom = compute_position(
        ElementOrVirtual::Element(&ref_id),
        &float_id,
        ComputePositionConfig::new(&platform)
            .placement(Placement::Bottom)
            .middleware(vec![Box::new(offset_mw.clone())]),
    );
    assert_eq!(res_bottom.x, 230.0); // 220 + 10
    assert_eq!(res_bottom.y, 265.0); // 250 + 15

    // Top: base = (220, 160) -> main_axis subtracts from Y, cross_axis adds to X
    let res_top = compute_position(
        ElementOrVirtual::Element(&ref_id),
        &float_id,
        ComputePositionConfig::new(&platform)
            .placement(Placement::Top)
            .middleware(vec![Box::new(offset_mw.clone())]),
    );
    assert_eq!(res_top.x, 230.0); // 220 + 10
    assert_eq!(res_top.y, 145.0); // 160 - 15

    // Right: base = (300, 205) -> main_axis adds to X, cross_axis adds to Y
    let res_right = compute_position(
        ElementOrVirtual::Element(&ref_id),
        &float_id,
        ComputePositionConfig::new(&platform)
            .placement(Placement::Right)
            .middleware(vec![Box::new(offset_mw.clone())]),
    );
    assert_eq!(res_right.x, 315.0); // 300 + 15
    assert_eq!(res_right.y, 215.0); // 205 + 10

    // Left: base = (140, 205) -> main_axis subtracts from X, cross_axis adds to Y
    let res_left = compute_position(
        ElementOrVirtual::Element(&ref_id),
        &float_id,
        ComputePositionConfig::new(&platform)
            .placement(Placement::Left)
            .middleware(vec![Box::new(offset_mw)]),
    );
    assert_eq!(res_left.x, 125.0); // 140 - 15
    assert_eq!(res_left.y, 215.0); // 205 + 10
}

#[test]
fn test_platform_flip_middleware() {
    // Reference placed near the top boundary: y=10.
    // Floating height = 40. Top placement would yield y = 10 - 40 = -30 (overflow < 0).
    // Viewport: 800 x 600.
    let (doc, ref_id, float_id) = setup_test_doc(
        (800, 600),
        "position: absolute; left: 200px; top: 10px; width: 100px; height: 50px; display: block;",
        "position: absolute; left: 0px; top: 0px; width: 60px; height: 40px; display: block;",
    );

    let platform = NativeFloatingPlatform::from_base(doc);

    let flip_mw = Flip::new(FlipOptions::default());

    // Request Top placement -> must flip to Bottom
    let res = compute_position(
        ElementOrVirtual::Element(&ref_id),
        &float_id,
        ComputePositionConfig::new(&platform)
            .placement(Placement::Top)
            .middleware(vec![Box::new(flip_mw)]),
    );

    assert_eq!(
        res.placement,
        Placement::Bottom,
        "Top placement overflowing boundary must flip to Bottom"
    );
    assert_eq!(res.x, 220.0);
    assert_eq!(res.y, 60.0); // 10 + 50
}

#[test]
fn test_platform_shift_middleware() {
    // Reference placed near the left boundary: x=5, w=30.
    // Floating width = 80.
    // Placement::Bottom center alignment gives: x = 5 + (30 - 80)/2 = -20 (overflows left < 0).
    // Viewport: 800 x 600.
    let (doc, ref_id, float_id) = setup_test_doc(
        (800, 600),
        "position: absolute; left: 5px; top: 100px; width: 30px; height: 40px; display: block;",
        "position: absolute; left: 0px; top: 0px; width: 80px; height: 50px; display: block;",
    );

    let platform = NativeFloatingPlatform::from_base(doc);

    // Shift without limiter or with default limiter
    let shift_mw = Shift::new(ShiftOptions::default());

    let res = compute_position(
        ElementOrVirtual::Element(&ref_id),
        &float_id,
        ComputePositionConfig::new(&platform)
            .placement(Placement::Bottom)
            .middleware(vec![Box::new(shift_mw)]),
    );

    assert_eq!(
        res.placement,
        Placement::Bottom,
        "Shift must preserve placement"
    );
    assert_eq!(
        res.x, 0.0,
        "Shift must clamp overflowing x to viewport left boundary 0.0"
    );
    assert_eq!(res.y, 140.0); // 100 + 40
}

#[test]
fn test_platform_composed_pipeline() {
    // Reference near top-left: x=5, y=15, w=40, h=50.
    // Floating: w=80, h=40.
    // Preferred placement: Top.
    // - Offset main_axis = 10: Top would be y = 15 - 40 - 10 = -35.
    // - Flip detects top overflow (-35 < 0) -> inverts to Bottom: y = 15 + 50 + 10 = 75.
    // - Bottom center x = 5 + (40 - 80)/2 = -15.
    // - Shift detects left overflow (-15 < 0) -> clamps x to 0.
    let (doc, ref_id, float_id) = setup_test_doc(
        (800, 600),
        "position: absolute; left: 5px; top: 15px; width: 40px; height: 50px; display: block;",
        "position: absolute; left: 0px; top: 0px; width: 80px; height: 40px; display: block;",
    );

    let platform = NativeFloatingPlatform::from_base(doc);

    let offset_mw = Offset::new(OffsetOptions::Values(
        OffsetOptionsValues::default().main_axis(10.0),
    ));
    let flip_mw = Flip::new(FlipOptions::default());
    let shift_mw = Shift::new(ShiftOptions::default());

    let res = compute_position(
        ElementOrVirtual::Element(&ref_id),
        &float_id,
        ComputePositionConfig::new(&platform)
            .placement(Placement::Top)
            .middleware(vec![
                Box::new(offset_mw),
                Box::new(flip_mw),
                Box::new(shift_mw),
            ]),
    );

    assert_eq!(
        res.placement,
        Placement::Bottom,
        "Pipeline must flip Top to Bottom when overflowing top"
    );
    assert_eq!(
        res.y, 75.0,
        "Pipeline y must reflect flipped bottom placement + main_axis offset"
    );
    assert_eq!(
        res.x, 0.0,
        "Pipeline x must be shifted into view at viewport boundary"
    );
}

#[test]
fn test_double_correction_invariants() {
    use oxidase_floating_ui::compute_coords_from_placement;
    use oxidase_floating_ui::geometry::{ElementRects, Rect, Strategy};
    use oxidase_floating_ui::types::{FloatingPlatform, GetElementRectsArgs, Platform};

    // Invariant 1: compute_coords_from_placement produces identical results regardless of floating.x / floating.y input.
    let reference = Rect {
        x: 150.0,
        y: 220.0,
        width: 100.0,
        height: 40.0,
    };

    let all_placements = [
        Placement::Top,
        Placement::TopStart,
        Placement::TopEnd,
        Placement::Right,
        Placement::RightStart,
        Placement::RightEnd,
        Placement::Bottom,
        Placement::BottomStart,
        Placement::BottomEnd,
        Placement::Left,
        Placement::LeftStart,
        Placement::LeftEnd,
    ];

    let rtl_options = [None, Some(false), Some(true)];

    let floating_variations = [
        Rect {
            x: 0.0,
            y: 0.0,
            width: 80.0,
            height: 60.0,
        },
        Rect {
            x: 50.0,
            y: 120.0,
            width: 80.0,
            height: 60.0,
        },
        Rect {
            x: -300.0,
            y: -450.0,
            width: 80.0,
            height: 60.0,
        },
        Rect {
            x: 12345.0,
            y: -98765.0,
            width: 80.0,
            height: 60.0,
        },
    ];

    for &placement in &all_placements {
        for &rtl in &rtl_options {
            let canonical_rects = ElementRects {
                reference,
                floating: floating_variations[0],
            };
            let canonical_coords = compute_coords_from_placement(&canonical_rects, placement, rtl);

            for &varied_floating in &floating_variations[1..] {
                let varied_rects = ElementRects {
                    reference,
                    floating: varied_floating,
                };
                let varied_coords = compute_coords_from_placement(&varied_rects, placement, rtl);
                assert_eq!(
                    canonical_coords,
                    varied_coords,
                    "compute_coords_from_placement must ignore floating.x/y for placement={:?}, rtl={:?}: expected {:?}, got {:?}",
                    placement,
                    rtl,
                    canonical_coords,
                    varied_coords
                );
            }
        }
    }

    // Invariant 2: NativeFloatingPlatform::get_element_rects produces floating.x == 0.0 and floating.y == 0.0 for Strategy::Fixed
    let (doc, ref_id, float_id) = setup_test_doc(
        (1000, 800),
        "position: absolute; left: 150px; top: 220px; width: 100px; height: 40px; display: block;",
        "position: fixed; left: 400px; top: 600px; width: 80px; height: 60px; display: block;",
    );

    let platform = NativeFloatingPlatform::from_base(doc);

    // 2a. FloatingPlatform trait
    let rects_from_fp = FloatingPlatform::get_element_rects(&platform, "ref", "float")
        .expect("FloatingPlatform::get_element_rects must succeed");
    assert_eq!(
        rects_from_fp.floating.x, 0.0,
        "FloatingPlatform floating.x must be 0.0 to prevent double-correction under Strategy::Fixed"
    );
    assert_eq!(
        rects_from_fp.floating.y, 0.0,
        "FloatingPlatform floating.y must be 0.0 to prevent double-correction under Strategy::Fixed"
    );
    assert_eq!(rects_from_fp.floating.width, 80.0);
    assert_eq!(rects_from_fp.floating.height, 60.0);

    // 2b. Platform<NodeId, ()> trait
    let rects_from_node_platform = Platform::<NodeId, ()>::get_element_rects(
        &platform,
        GetElementRectsArgs {
            reference: ElementOrVirtual::Element(&ref_id),
            floating: &float_id,
            strategy: Strategy::Fixed,
        },
    );
    assert_eq!(
        rects_from_node_platform.floating.x, 0.0,
        "Platform<NodeId> floating.x must be 0.0 to prevent double-correction under Strategy::Fixed"
    );
    assert_eq!(
        rects_from_node_platform.floating.y, 0.0,
        "Platform<NodeId> floating.y must be 0.0 to prevent double-correction under Strategy::Fixed"
    );
    assert_eq!(rects_from_node_platform.floating.width, 80.0);
    assert_eq!(rects_from_node_platform.floating.height, 60.0);

    // 2c. Platform<String, ()> trait
    let rects_from_string_platform = Platform::<String, ()>::get_element_rects(
        &platform,
        GetElementRectsArgs {
            reference: ElementOrVirtual::Element(&"ref".to_string()),
            floating: &"float".to_string(),
            strategy: Strategy::Fixed,
        },
    );
    assert_eq!(
        rects_from_string_platform.floating.x, 0.0,
        "Platform<String> floating.x must be 0.0 to prevent double-correction under Strategy::Fixed"
    );
    assert_eq!(
        rects_from_string_platform.floating.y, 0.0,
        "Platform<String> floating.y must be 0.0 to prevent double-correction under Strategy::Fixed"
    );
    assert_eq!(rects_from_string_platform.floating.width, 80.0);
    assert_eq!(rects_from_string_platform.floating.height, 60.0);
}

// FM-OX-3: VirtualElement (context_element: None & Some) + HideStrategy::{ReferenceHidden, Escaped}
// on both Platform<String, ()> and Platform<NodeId, ()>.
#[test]
fn test_fm_ox_3_virtual_element_hide_reference_hidden_and_escaped() {
    use oxidase_floating_ui::geometry::{ClientRectObject, DefaultVirtualElement, Rect, Strategy};
    use oxidase_floating_ui::middleware::{HIDE_NAME, Hide, HideData, HideOptions, HideStrategy};
    use std::rc::Rc;

    let mut doc = BaseDocument::new(DocumentConfig::default());
    {
        let mut vp = doc.viewport_mut();
        vp.window_size = (800, 600);
        vp.hidpi_scale = 1.0;
    }
    let doc_root = doc.root_node().id;
    let html_id = {
        let mut mutator = doc.mutate();
        let html = mutator.create_element(
            QualName::new(None, ns!(), local_name!("html")),
            vec![
                Attribute {
                    name: QualName::new(None, ns!(), local_name!("id")),
                    value: "app-root".into(),
                },
                Attribute {
                    name: QualName::new(None, ns!(), local_name!("style")),
                    value: "width: 800px; height: 600px; margin: 0; padding: 0; position: relative; display: block;".into(),
                },
            ],
        );
        mutator.append_children(doc_root, &[html]);
        html
    };

    // Scroll container occupying (0, 0, 200, 200) inside the 800x600 viewport.
    let scroll_id = {
        let mut mutator = doc.mutate();
        let sc = mutator.create_element(
            QualName::new(None, ns!(), local_name!("div")),
            vec![
                Attribute {
                    name: QualName::new(None, ns!(), local_name!("id")),
                    value: "scroll-clip".into(),
                },
                Attribute {
                    name: QualName::new(None, ns!(), local_name!("style")),
                    value: "position: absolute; left: 0px; top: 0px; width: 200px; height: 200px; overflow: scroll; display: block;".into(),
                },
            ],
        );
        mutator.append_children(html_id, &[sc]);
        sc
    };

    // Context element and floating element inside the 200x200 scroll container.
    let ctx_node_id = {
        let mut mutator = doc.mutate();
        let cid = mutator.create_element(
            QualName::new(None, ns!(), local_name!("div")),
            vec![
                Attribute {
                    name: QualName::new(None, ns!(), local_name!("id")),
                    value: "ctx-el".into(),
                },
                Attribute {
                    name: QualName::new(None, ns!(), local_name!("style")),
                    value: "position: absolute; left: 10px; top: 10px; width: 20px; height: 20px; display: block;".into(),
                },
            ],
        );
        mutator.append_children(scroll_id, &[cid]);
        cid
    };

    let float_node_id = {
        let mut mutator = doc.mutate();
        let fid = mutator.create_element(
            QualName::new(None, ns!(), local_name!("div")),
            vec![
                Attribute {
                    name: QualName::new(None, ns!(), local_name!("id")),
                    value: "float".into(),
                },
                Attribute {
                    name: QualName::new(None, ns!(), local_name!("style")),
                    value: "position: absolute; left: 0px; top: 0px; width: 80px; height: 40px; display: block;".into(),
                },
            ],
        );
        mutator.append_children(scroll_id, &[fid]);
        fid
    };

    doc.resolve_at_time_origin();
    let platform = NativeFloatingPlatform::from_base(doc);
    let float_str = "float".to_string();

    // 1. Virtual point inside viewport (at x=350, y=100, outside the 200x200 scroll container)
    //    with context_element: None -> must clip against viewport (not float's scroll container)
    //    and report reference_hidden = Some(false) and escaped = Some(false).
    let in_vp_rect = ClientRectObject::from(Rect::new(350.0, 100.0, 10.0, 10.0));
    let off_vp_rect = ClientRectObject::from(Rect::new(-120.0, 100.0, 10.0, 10.0));

    // 1a. Platform<String, ()> — in-viewport ReferenceHidden & Escaped
    let virt_str_in = DefaultVirtualElement::<String>::new(Rc::new({
        let r = in_vp_rect.clone();
        move || r.clone()
    }));
    let res_str_in_ref = compute_position::<String, ()>(
        ElementOrVirtual::VirtualElement(Box::new(virt_str_in.clone())),
        &float_str,
        ComputePositionConfig::new(&platform)
            .placement(Placement::Bottom)
            .strategy(Strategy::Fixed)
            .middleware(vec![Box::new(Hide::new(
                HideOptions::default().strategy(HideStrategy::ReferenceHidden),
            ))]),
    );
    let hide_str_in_ref: HideData = res_str_in_ref
        .middleware_data
        .get_as(HIDE_NAME)
        .expect("HideData present");
    assert_eq!(hide_str_in_ref.reference_hidden, Some(false));

    let res_str_in_esc = compute_position::<String, ()>(
        ElementOrVirtual::VirtualElement(Box::new(virt_str_in)),
        &float_str,
        ComputePositionConfig::new(&platform)
            .placement(Placement::Bottom)
            .strategy(Strategy::Fixed)
            .middleware(vec![Box::new(Hide::new(
                HideOptions::default().strategy(HideStrategy::Escaped),
            ))]),
    );
    let hide_str_in_esc: HideData = res_str_in_esc
        .middleware_data
        .get_as(HIDE_NAME)
        .expect("HideData present");
    assert_eq!(hide_str_in_esc.escaped, Some(false));

    // 1b. Platform<String, ()> — off-viewport ReferenceHidden & Escaped
    let virt_str_off = DefaultVirtualElement::<String>::new(Rc::new({
        let r = off_vp_rect.clone();
        move || r.clone()
    }));
    let res_str_off_ref = compute_position::<String, ()>(
        ElementOrVirtual::VirtualElement(Box::new(virt_str_off.clone())),
        &float_str,
        ComputePositionConfig::new(&platform)
            .placement(Placement::Bottom)
            .strategy(Strategy::Fixed)
            .middleware(vec![Box::new(Hide::new(
                HideOptions::default().strategy(HideStrategy::ReferenceHidden),
            ))]),
    );
    let hide_str_off_ref: HideData = res_str_off_ref
        .middleware_data
        .get_as(HIDE_NAME)
        .expect("HideData present");
    assert_eq!(hide_str_off_ref.reference_hidden, Some(true));

    let res_str_off_esc = compute_position::<String, ()>(
        ElementOrVirtual::VirtualElement(Box::new(virt_str_off)),
        &float_str,
        ComputePositionConfig::new(&platform)
            .placement(Placement::Bottom)
            .strategy(Strategy::Fixed)
            .middleware(vec![Box::new(Hide::new(
                HideOptions::default().strategy(HideStrategy::Escaped),
            ))]),
    );
    let hide_str_off_esc: HideData = res_str_off_esc
        .middleware_data
        .get_as(HIDE_NAME)
        .expect("HideData present");
    assert_eq!(hide_str_off_esc.escaped, Some(true));

    // 2a. Platform<NodeId, ()> — in-viewport ReferenceHidden & Escaped
    let virt_node_in = DefaultVirtualElement::<NodeId>::new(Rc::new({
        let r = in_vp_rect.clone();
        move || r.clone()
    }));
    let res_node_in_ref = compute_position::<NodeId, ()>(
        ElementOrVirtual::VirtualElement(Box::new(virt_node_in.clone())),
        &float_node_id,
        ComputePositionConfig::new(&platform)
            .placement(Placement::Bottom)
            .strategy(Strategy::Fixed)
            .middleware(vec![Box::new(Hide::new(
                HideOptions::default().strategy(HideStrategy::ReferenceHidden),
            ))]),
    );
    let hide_node_in_ref: HideData = res_node_in_ref
        .middleware_data
        .get_as(HIDE_NAME)
        .expect("HideData present");
    assert_eq!(hide_node_in_ref.reference_hidden, Some(false));

    let res_node_in_esc = compute_position::<NodeId, ()>(
        ElementOrVirtual::VirtualElement(Box::new(virt_node_in)),
        &float_node_id,
        ComputePositionConfig::new(&platform)
            .placement(Placement::Bottom)
            .strategy(Strategy::Fixed)
            .middleware(vec![Box::new(Hide::new(
                HideOptions::default().strategy(HideStrategy::Escaped),
            ))]),
    );
    let hide_node_in_esc: HideData = res_node_in_esc
        .middleware_data
        .get_as(HIDE_NAME)
        .expect("HideData present");
    assert_eq!(hide_node_in_esc.escaped, Some(false));

    // 2b. Platform<NodeId, ()> — off-viewport ReferenceHidden & Escaped
    let virt_node_off = DefaultVirtualElement::<NodeId>::new(Rc::new({
        let r = off_vp_rect.clone();
        move || r.clone()
    }));
    let res_node_off_ref = compute_position::<NodeId, ()>(
        ElementOrVirtual::VirtualElement(Box::new(virt_node_off.clone())),
        &float_node_id,
        ComputePositionConfig::new(&platform)
            .placement(Placement::Bottom)
            .strategy(Strategy::Fixed)
            .middleware(vec![Box::new(Hide::new(
                HideOptions::default().strategy(HideStrategy::ReferenceHidden),
            ))]),
    );
    let hide_node_off_ref: HideData = res_node_off_ref
        .middleware_data
        .get_as(HIDE_NAME)
        .expect("HideData present");
    assert_eq!(hide_node_off_ref.reference_hidden, Some(true));

    let res_node_off_esc = compute_position::<NodeId, ()>(
        ElementOrVirtual::VirtualElement(Box::new(virt_node_off)),
        &float_node_id,
        ComputePositionConfig::new(&platform)
            .placement(Placement::Bottom)
            .strategy(Strategy::Fixed)
            .middleware(vec![Box::new(Hide::new(
                HideOptions::default().strategy(HideStrategy::Escaped),
            ))]),
    );
    let hide_node_off_esc: HideData = res_node_off_esc
        .middleware_data
        .get_as(HIDE_NAME)
        .expect("HideData present");
    assert_eq!(hide_node_off_esc.escaped, Some(true));

    // 3. context_element: Some(...) still clips to its scroll container (200x200).
    //    Point at (350, 100) is inside the 800x600 viewport, but outside the 200x200 container -> hidden!
    let virt_str_ctx = DefaultVirtualElement::<String>::new(Rc::new({
        let r = in_vp_rect.clone();
        move || r.clone()
    }))
    .context_element("ctx-el".to_string());
    let res_str_ctx = compute_position::<String, ()>(
        ElementOrVirtual::VirtualElement(Box::new(virt_str_ctx)),
        &float_str,
        ComputePositionConfig::new(&platform)
            .placement(Placement::Bottom)
            .strategy(Strategy::Fixed)
            .middleware(vec![Box::new(Hide::new(
                HideOptions::default().strategy(HideStrategy::ReferenceHidden),
            ))]),
    );
    let hide_str_ctx: HideData = res_str_ctx
        .middleware_data
        .get_as(HIDE_NAME)
        .expect("HideData present");
    assert_eq!(
        hide_str_ctx.reference_hidden,
        Some(true),
        "context_element: Some(...) must still clip to enclosing scroll container on Platform<String>"
    );

    let virt_node_ctx = DefaultVirtualElement::<NodeId>::new(Rc::new(move || in_vp_rect.clone()))
        .context_element(ctx_node_id);
    let res_node_ctx = compute_position::<NodeId, ()>(
        ElementOrVirtual::VirtualElement(Box::new(virt_node_ctx)),
        &float_node_id,
        ComputePositionConfig::new(&platform)
            .placement(Placement::Bottom)
            .strategy(Strategy::Fixed)
            .middleware(vec![Box::new(Hide::new(
                HideOptions::default().strategy(HideStrategy::ReferenceHidden),
            ))]),
    );
    let hide_node_ctx: HideData = res_node_ctx
        .middleware_data
        .get_as(HIDE_NAME)
        .expect("HideData present");
    assert_eq!(
        hide_node_ctx.reference_hidden,
        Some(true),
        "context_element: Some(...) must still clip to enclosing scroll container on Platform<NodeId>"
    );
}

// W0-4a Assertion 1: RootBoundary::Rect(0, 0, 150, 140) inside a 1000x800 viewport clips
// detect_overflow / Flip / Shift strictly against (0, 0, 150, 140) on BOTH Platform<NodeId, ()> and Platform<String, ()>.
#[test]
fn test_w0_4a_root_boundary_rect_clips_detect_overflow_flip_and_shift() {
    use oxidase_floating_ui::detect_overflow::{DetectOverflowOptions, detect_overflow};
    use oxidase_floating_ui::geometry::{Rect, Strategy};
    use oxidase_floating_ui::types::{
        Elements, MiddlewareData, MiddlewareState, Platform, RootBoundary,
    };

    let custom_root = Rect::new(0.0, 0.0, 150.0, 140.0);

    // 1. Flip + detect_overflow case:
    //    Reference (100, 100, 40, 30), Floating (60, 40) in 1000x800 viewport.
    //    Bottom places floating at (90, 130, 60, 40) -> bottom = 170 -> overflows custom_root (140) by +30.
    //    Flip flips Bottom -> Top at (90, 60).
    let (doc_flip, ref_id_flip, float_id_flip) = setup_test_doc(
        (1000, 800),
        "position: absolute; left: 100px; top: 100px; width: 40px; height: 30px; display: block;",
        "position: absolute; left: 0px; top: 0px; width: 60px; height: 40px; display: block;",
    );
    let platform_flip = NativeFloatingPlatform::from_base(doc_flip);
    let ref_str = "ref".to_string();
    let float_str = "float".to_string();

    // Direct detect_overflow on Platform<NodeId, ()>
    let node_rects = platform_flip
        .get_element_rects_by_node_id(ref_id_flip, float_id_flip)
        .expect("node rects");
    let empty_data = MiddlewareData::default();
    let node_overflow_custom = detect_overflow(
        MiddlewareState {
            x: 90.0,
            y: 130.0,
            initial_placement: Placement::Bottom,
            placement: Placement::Bottom,
            strategy: Strategy::Absolute,
            middleware_data: &empty_data,
            elements: Elements {
                reference: ElementOrVirtual::Element(&ref_id_flip),
                floating: &float_id_flip,
            },
            rects: &node_rects,
            platform: &platform_flip as &dyn Platform<NodeId, ()>,
        },
        DetectOverflowOptions::default().root_boundary(RootBoundary::Rect(custom_root)),
    );
    assert!(
        (node_overflow_custom.bottom - 30.0).abs() < 1e-3,
        "Platform<NodeId> detect_overflow bottom expected +30.0, got {}",
        node_overflow_custom.bottom
    );

    // Direct detect_overflow on Platform<String, ()>
    let str_rects = platform_flip
        .get_element_rects("ref", "float")
        .expect("str rects");
    let str_overflow_custom = detect_overflow(
        MiddlewareState {
            x: 90.0,
            y: 130.0,
            initial_placement: Placement::Bottom,
            placement: Placement::Bottom,
            strategy: Strategy::Absolute,
            middleware_data: &empty_data,
            elements: Elements {
                reference: ElementOrVirtual::Element(&ref_str),
                floating: &float_str,
            },
            rects: &str_rects,
            platform: &platform_flip as &dyn Platform<String, ()>,
        },
        DetectOverflowOptions::default().root_boundary(RootBoundary::Rect(custom_root)),
    );
    assert!(
        (str_overflow_custom.bottom - 30.0).abs() < 1e-3,
        "Platform<String> detect_overflow bottom expected +30.0, got {}",
        str_overflow_custom.bottom
    );

    // Flip on Platform<NodeId, ()>: stays Bottom against 1000x800 Viewport, flips to Top against Rect(0, 0, 150, 140)
    let flip_node_vp = compute_position::<NodeId, ()>(
        ElementOrVirtual::Element(&ref_id_flip),
        &float_id_flip,
        ComputePositionConfig::new(&platform_flip)
            .placement(Placement::Bottom)
            .middleware(vec![Box::new(Flip::new(FlipOptions::default()))]),
    );
    assert_eq!(flip_node_vp.placement, Placement::Bottom);

    let flip_node_custom = compute_position::<NodeId, ()>(
        ElementOrVirtual::Element(&ref_id_flip),
        &float_id_flip,
        ComputePositionConfig::new(&platform_flip)
            .placement(Placement::Bottom)
            .middleware(vec![Box::new(Flip::new(FlipOptions::default().detect_overflow(
                DetectOverflowOptions::default().root_boundary(RootBoundary::Rect(custom_root)),
            )))]),
    );
    assert_eq!(flip_node_custom.placement, Placement::Top);
    assert_eq!(flip_node_custom.y, 60.0);

    // Flip on Platform<String, ()>
    let flip_str_custom = compute_position::<String, ()>(
        ElementOrVirtual::Element(&ref_str),
        &float_str,
        ComputePositionConfig::new(&platform_flip)
            .placement(Placement::Bottom)
            .middleware(vec![Box::new(Flip::new(FlipOptions::default().detect_overflow(
                DetectOverflowOptions::default().root_boundary(RootBoundary::Rect(custom_root)),
            )))]),
    );
    assert_eq!(flip_str_custom.placement, Placement::Top);
    assert_eq!(flip_str_custom.y, 60.0);

    // 2. Shift case:
    //    Reference (120, 40, 40, 20), Floating (60, 30) in 1000x800 viewport.
    //    Bottom center x = 120 + (40 - 60)/2 = 110 -> right = 170 > 150 -> Shift clamps x = 90.0.
    let (doc_shift, ref_id_shift, float_id_shift) = setup_test_doc(
        (1000, 800),
        "position: absolute; left: 120px; top: 40px; width: 40px; height: 20px; display: block;",
        "position: absolute; left: 0px; top: 0px; width: 60px; height: 30px; display: block;",
    );
    let platform_shift = NativeFloatingPlatform::from_base(doc_shift);

    let shift_node = compute_position::<NodeId, ()>(
        ElementOrVirtual::Element(&ref_id_shift),
        &float_id_shift,
        ComputePositionConfig::new(&platform_shift)
            .placement(Placement::Bottom)
            .middleware(vec![Box::new(Shift::new(
                ShiftOptions::default().detect_overflow(
                    DetectOverflowOptions::default().root_boundary(RootBoundary::Rect(custom_root)),
                ),
            ))]),
    );
    assert_eq!(shift_node.placement, Placement::Bottom);
    assert_eq!(shift_node.x, 90.0);

    let shift_str = compute_position::<String, ()>(
        ElementOrVirtual::Element(&ref_str),
        &float_str,
        ComputePositionConfig::new(&platform_shift)
            .placement(Placement::Bottom)
            .middleware(vec![Box::new(Shift::new(
                ShiftOptions::default().detect_overflow(
                    DetectOverflowOptions::default().root_boundary(RootBoundary::Rect(custom_root)),
                ),
            ))]),
    );
    assert_eq!(shift_str.placement, Placement::Bottom);
    assert_eq!(shift_str.x, 90.0);
}

// W0-4a Assertions 2 & 3:
// 1280x2000 document inside 800x600 viewport scrolled to (0.0, 250.0):
// - Viewport & LayoutViewport return (0, 0, 800, 600), Document returns (0, -250, 1280, 2000).
// - Floating element at y = 620 overflows Viewport (triggers Flip -> Top) and does NOT overflow Document (stays Bottom).
// - DOCUMENT_ELEMENT_SENTINEL honors RootBoundary::Rect(...) and RootBoundary::Document.
#[test]
fn test_w0_4a_scrolled_document_root_boundary_vs_viewport_and_sentinel() {
    use oxidase_floating_ui::detect_overflow::DetectOverflowOptions;
    use oxidase_floating_ui::geometry::{Rect, Strategy};
    use oxidase_floating_ui::platform::native::{get_document_rect, get_root_boundary_rect};
    use oxidase_floating_ui::types::{Boundary, GetClippingRectArgs, Platform, RootBoundary};

    let mut doc = BaseDocument::new(DocumentConfig::default());
    {
        let mut vp = doc.viewport_mut();
        vp.window_size = (800, 600);
        vp.hidpi_scale = 1.0;
    }
    let doc_root = doc.root_node().id;
    let (ref_id, float_id) = {
        let mut mutator = doc.mutate();
        let html = mutator.create_element(
            QualName::new(None, ns!(), local_name!("html")),
            vec![Attribute {
                name: QualName::new(None, ns!(), local_name!("style")),
                value: "margin: 0; padding: 0; width: 1280px; height: 2000px; position: relative; display: block;"
                    .into(),
            }],
        );
        let body = mutator.create_element(
            QualName::new(None, ns!(), local_name!("body")),
            vec![Attribute {
                name: QualName::new(None, ns!(), local_name!("style")),
                value: "margin: 0; padding: 0; width: 1280px; height: 2000px; position: relative; display: block;"
                    .into(),
            }],
        );
        // Reference at doc top=830, height=40 -> scrolled by 250 => viewport y=580..620.
        // Floating (height=40) under Placement::Bottom lands at y=620 (bottom=660 > 600 viewport, <= 1750 document).
        let ref_el = mutator.create_element(
            QualName::new(None, ns!(), local_name!("button")),
            vec![
                Attribute {
                    name: QualName::new(None, ns!(), local_name!("id")),
                    value: "ref".into(),
                },
                Attribute {
                    name: QualName::new(None, ns!(), local_name!("style")),
                    value: "position: absolute; left: 200px; top: 830px; width: 100px; height: 40px; display: block;"
                        .into(),
                },
            ],
        );
        let float_el = mutator.create_element(
            QualName::new(None, ns!(), local_name!("div")),
            vec![
                Attribute {
                    name: QualName::new(None, ns!(), local_name!("id")),
                    value: "float".into(),
                },
                Attribute {
                    name: QualName::new(None, ns!(), local_name!("style")),
                    value: "position: absolute; left: 0px; top: 0px; width: 80px; height: 40px; display: block;"
                        .into(),
                },
            ],
        );
        mutator.append_children(body, &[ref_el, float_el]);
        mutator.append_children(html, &[body]);
        mutator.append_children(doc_root, &[html]);
        (ref_el, float_el)
    };
    doc.resolve_at_time_origin();
    doc.set_viewport_scroll(blitz_dom::Point { x: 0.0, y: 250.0 });

    // Verify root boundary rects
    assert_eq!(
        get_root_boundary_rect(&doc, RootBoundary::Viewport),
        Rect::new(0.0, 0.0, 800.0, 600.0)
    );
    assert_eq!(
        get_root_boundary_rect(&doc, RootBoundary::LayoutViewport),
        Rect::new(0.0, 0.0, 800.0, 600.0)
    );
    assert_eq!(
        get_document_rect(&doc),
        Rect::new(0.0, -250.0, 1280.0, 2000.0)
    );
    assert_eq!(
        get_root_boundary_rect(&doc, RootBoundary::Document),
        Rect::new(0.0, -250.0, 1280.0, 2000.0)
    );

    let platform = NativeFloatingPlatform::from_base(doc);
    let ref_str = "ref".to_string();
    let float_str = "float".to_string();

    // Platform<NodeId, ()> Strategy::Absolute (default): coords are document/offsetParent-relative
    // (doc ref top=830, height=40), while Flip compares viewport-relative rects (scroll_y=250):
    // Viewport triggers Flip (Bottom -> Top at y=790); Document stays Bottom (y=870).
    let node_vp_abs = compute_position::<NodeId, ()>(
        ElementOrVirtual::Element(&ref_id),
        &float_id,
        ComputePositionConfig::new(&platform)
            .placement(Placement::Bottom)
            .middleware(vec![Box::new(Flip::new(FlipOptions::default().detect_overflow(
                DetectOverflowOptions::default().root_boundary(RootBoundary::Viewport),
            )))]),
    );
    assert_eq!(node_vp_abs.placement, Placement::Top);
    assert_eq!(node_vp_abs.y, 790.0);

    let node_doc_abs = compute_position::<NodeId, ()>(
        ElementOrVirtual::Element(&ref_id),
        &float_id,
        ComputePositionConfig::new(&platform)
            .placement(Placement::Bottom)
            .middleware(vec![Box::new(Flip::new(FlipOptions::default().detect_overflow(
                DetectOverflowOptions::default().root_boundary(RootBoundary::Document),
            )))]),
    );
    assert_eq!(node_doc_abs.placement, Placement::Bottom);
    assert_eq!(node_doc_abs.y, 870.0);

    // Platform<NodeId, ()> Strategy::Fixed: coords are viewport-relative (y=540 / y=620)
    let node_vp = compute_position::<NodeId, ()>(
        ElementOrVirtual::Element(&ref_id),
        &float_id,
        ComputePositionConfig::new(&platform)
            .placement(Placement::Bottom)
            .strategy(Strategy::Fixed)
            .middleware(vec![Box::new(Flip::new(FlipOptions::default().detect_overflow(
                DetectOverflowOptions::default().root_boundary(RootBoundary::Viewport),
            )))]),
    );
    assert_eq!(node_vp.placement, Placement::Top);
    assert_eq!(node_vp.y, 540.0);

    let node_doc = compute_position::<NodeId, ()>(
        ElementOrVirtual::Element(&ref_id),
        &float_id,
        ComputePositionConfig::new(&platform)
            .placement(Placement::Bottom)
            .strategy(Strategy::Fixed)
            .middleware(vec![Box::new(Flip::new(FlipOptions::default().detect_overflow(
                DetectOverflowOptions::default().root_boundary(RootBoundary::Document),
            )))]),
    );
    assert_eq!(node_doc.placement, Placement::Bottom);
    assert_eq!(node_doc.y, 620.0);

    // Platform<String, ()> Strategy::Absolute (default): Viewport flips to Top (y=790); Document stays Bottom (y=870)
    let str_vp_abs = compute_position::<String, ()>(
        ElementOrVirtual::Element(&ref_str),
        &float_str,
        ComputePositionConfig::new(&platform)
            .placement(Placement::Bottom)
            .middleware(vec![Box::new(Flip::new(FlipOptions::default().detect_overflow(
                DetectOverflowOptions::default().root_boundary(RootBoundary::Viewport),
            )))]),
    );
    assert_eq!(str_vp_abs.placement, Placement::Top);
    assert_eq!(str_vp_abs.y, 790.0);

    let str_doc_abs = compute_position::<String, ()>(
        ElementOrVirtual::Element(&ref_str),
        &float_str,
        ComputePositionConfig::new(&platform)
            .placement(Placement::Bottom)
            .middleware(vec![Box::new(Flip::new(FlipOptions::default().detect_overflow(
                DetectOverflowOptions::default().root_boundary(RootBoundary::Document),
            )))]),
    );
    assert_eq!(str_doc_abs.placement, Placement::Bottom);
    assert_eq!(str_doc_abs.y, 870.0);

    // Platform<String, ()> Strategy::Fixed: Viewport flips to Top (y=540); Document stays Bottom (y=620)
    let str_vp = compute_position::<String, ()>(
        ElementOrVirtual::Element(&ref_str),
        &float_str,
        ComputePositionConfig::new(&platform)
            .placement(Placement::Bottom)
            .strategy(Strategy::Fixed)
            .middleware(vec![Box::new(Flip::new(FlipOptions::default().detect_overflow(
                DetectOverflowOptions::default().root_boundary(RootBoundary::Viewport),
            )))]),
    );
    assert_eq!(str_vp.placement, Placement::Top);
    assert_eq!(str_vp.y, 540.0);

    let str_doc = compute_position::<String, ()>(
        ElementOrVirtual::Element(&ref_str),
        &float_str,
        ComputePositionConfig::new(&platform)
            .placement(Placement::Bottom)
            .strategy(Strategy::Fixed)
            .middleware(vec![Box::new(Flip::new(FlipOptions::default().detect_overflow(
                DetectOverflowOptions::default().root_boundary(RootBoundary::Document),
            )))]),
    );
    assert_eq!(str_doc.placement, Placement::Bottom);
    assert_eq!(str_doc.y, 620.0);

    // Verify DOCUMENT_ELEMENT_SENTINEL via Platform<String, ()>::get_document_element + get_clipping_rect
    let sentinel = Platform::<String, ()>::get_document_element(&platform, &float_str)
        .expect("get_document_element sentinel must exist");
    let custom_rect = Rect::new(5.0, 10.0, 150.0, 140.0);
    assert_eq!(
        Platform::<String, ()>::get_clipping_rect(
            &platform,
            GetClippingRectArgs {
                element: &sentinel,
                boundary: Boundary::ClippingAncestors,
                root_boundary: RootBoundary::Rect(custom_rect),
                strategy: Strategy::Fixed,
            },
        ),
        custom_rect
    );
    assert_eq!(
        Platform::<String, ()>::get_clipping_rect(
            &platform,
            GetClippingRectArgs {
                element: &sentinel,
                boundary: Boundary::ClippingAncestors,
                root_boundary: RootBoundary::Document,
                strategy: Strategy::Fixed,
            },
        ),
        Rect::new(0.0, -250.0, 1280.0, 2000.0)
    );
}

#[test]
fn test_strategy_absolute_offset_parent_relative_coords_and_overflow() {
    use oxidase_floating_ui::geometry::{ElementOrWindow, OwnedElementOrWindow, Rect, Strategy};
    use oxidase_floating_ui::types::{
        ConvertOffsetParentRelativeRectToViewportRelativeRectArgs, Platform,
    };

    let mut doc = BaseDocument::new(DocumentConfig::default());
    {
        let mut vp = doc.viewport_mut();
        vp.window_size = (1000, 800);
        vp.hidpi_scale = 1.0;
    }
    let doc_root = doc.root_node().id;
    let (ancestor_id, ref_id, float_id) = {
        let mut mutator = doc.mutate();
        let html = mutator.create_element(
            QualName::new(None, ns!(), local_name!("html")),
            vec![Attribute {
                name: QualName::new(None, ns!(), local_name!("style")),
                value: "width: 1000px; height: 800px; margin: 0; padding: 0; display: block;"
                    .into(),
            }],
        );
        let body = mutator.create_element(
            QualName::new(None, ns!(), local_name!("body")),
            vec![Attribute {
                name: QualName::new(None, ns!(), local_name!("style")),
                value: "width: 1000px; height: 800px; margin: 0; padding: 0; display: block;"
                    .into(),
            }],
        );
        // Positioned ancestor without explicit ID (exercises generated ox-op-* ID path on Platform<String, ()>)
        // placed at viewport (438, 400).
        let ancestor = mutator.create_element(
            QualName::new(None, ns!(), local_name!("div")),
            vec![Attribute {
                name: QualName::new(None, ns!(), local_name!("style")),
                value: "position: relative; left: 438px; top: 400px; width: 300px; height: 200px; display: block;"
                    .into(),
            }],
        );
        // Trigger at offsetParent-relative (2, 26) -> viewport (440, 426), size 120x36.
        let trigger = mutator.create_element(
            QualName::new(None, ns!(), local_name!("button")),
            vec![
                Attribute {
                    name: QualName::new(None, ns!(), local_name!("id")),
                    value: "trigger".into(),
                },
                Attribute {
                    name: QualName::new(None, ns!(), local_name!("style")),
                    value: "position: absolute; left: 2px; top: 26px; width: 120px; height: 36px; display: block;"
                        .into(),
                },
            ],
        );
        // Absolutely positioned floating element inside the positioned ancestor.
        let floating = mutator.create_element(
            QualName::new(None, ns!(), local_name!("div")),
            vec![
                Attribute {
                    name: QualName::new(None, ns!(), local_name!("id")),
                    value: "floating".into(),
                },
                Attribute {
                    name: QualName::new(None, ns!(), local_name!("style")),
                    value: "position: absolute; left: 0px; top: 0px; width: 120px; height: 80px; display: block;"
                        .into(),
                },
            ],
        );
        mutator.append_children(ancestor, &[trigger, floating]);
        mutator.append_children(body, &[ancestor]);
        mutator.append_children(html, &[body]);
        mutator.append_children(doc_root, &[html]);
        (ancestor, trigger, floating)
    };

    doc.resolve_at_time_origin();

    // Verify absolute viewport geometry first: ancestor=(438,400), trigger=(440,426,120x36).
    let ancestor_vp = doc.bounding_client_rect(ancestor_id).expect("ancestor bcr");
    let trigger_vp = doc.bounding_client_rect(ref_id).expect("trigger bcr");
    assert!((ancestor_vp.x - 438.0).abs() < 1e-3);
    assert!((ancestor_vp.y - 400.0).abs() < 1e-3);
    assert!((trigger_vp.x - 440.0).abs() < 1e-3);
    assert!((trigger_vp.y - 426.0).abs() < 1e-3);

    let platform = NativeFloatingPlatform::from_base(doc);
    let ref_str = "trigger".to_string();
    let float_str = "floating".to_string();
    let offset_px = 8.0;
    let offset_mw_node = Offset::new(OffsetOptions::Values(
        OffsetOptionsValues::default().main_axis(offset_px),
    ));
    let offset_mw_str = Offset::new(OffsetOptions::Values(
        OffsetOptionsValues::default().main_axis(offset_px),
    ));

    // 1. Platform<NodeId, ()> with Strategy::Absolute -> offsetParent-relative (x ≈ 2, y ≈ 62 + 8 = 70)
    let node_abs = compute_position::<NodeId, ()>(
        ElementOrVirtual::Element(&ref_id),
        &float_id,
        ComputePositionConfig::new(&platform)
            .placement(Placement::BottomStart)
            .strategy(Strategy::Absolute)
            .middleware(vec![Box::new(offset_mw_node)]),
    );
    assert!(
        (node_abs.x - 2.0).abs() < 1e-3,
        "Expected offsetParent-relative x ≈ 2.0, got {}",
        node_abs.x
    );
    assert!(
        (node_abs.y - (62.0 + offset_px)).abs() < 1e-3,
        "Expected offsetParent-relative y ≈ 70.0, got {}",
        node_abs.y
    );

    // 2. Platform<String, ()> with Strategy::Absolute -> identical offsetParent-relative (x ≈ 2, y ≈ 70)
    let str_abs = compute_position::<String, ()>(
        ElementOrVirtual::Element(&ref_str),
        &float_str,
        ComputePositionConfig::new(&platform)
            .placement(Placement::BottomStart)
            .strategy(Strategy::Absolute)
            .middleware(vec![Box::new(offset_mw_str.clone())]),
    );
    assert!(
        (str_abs.x - 2.0).abs() < 1e-3,
        "Expected offsetParent-relative x ≈ 2.0 on Platform<String>, got {}",
        str_abs.x
    );
    assert!(
        (str_abs.y - (62.0 + offset_px)).abs() < 1e-3,
        "Expected offsetParent-relative y ≈ 70.0 on Platform<String>, got {}",
        str_abs.y
    );

    // 3. Strategy::Fixed remains viewport-relative (x ≈ 440, y ≈ 462 + 8 = 470)
    let str_fixed = compute_position::<String, ()>(
        ElementOrVirtual::Element(&ref_str),
        &float_str,
        ComputePositionConfig::new(&platform)
            .placement(Placement::BottomStart)
            .strategy(Strategy::Fixed)
            .middleware(vec![Box::new(offset_mw_str)]),
    );
    assert!((str_fixed.x - 440.0).abs() < 1e-3);
    assert!((str_fixed.y - (462.0 + offset_px)).abs() < 1e-3);

    // 4. get_offset_parent & convert_offset_parent_relative_rect_to_viewport_relative_rect exact inverse
    let node_op = Platform::<NodeId, ()>::get_offset_parent(&platform, &float_id)
        .expect("Platform<NodeId> offsetParent must resolve");
    assert_eq!(node_op, OwnedElementOrWindow::Element(ancestor_id));

    let str_op = Platform::<String, ()>::get_offset_parent(&platform, &float_str)
        .expect("Platform<String> offsetParent must resolve");
    let str_op_id = match &str_op {
        OwnedElementOrWindow::Element(id) => {
            assert!(
                id.starts_with("ox-op-"),
                "Unidentified offsetParent must receive ox-op-* ID, got {id}"
            );
            id.clone()
        }
        OwnedElementOrWindow::Window(_) => panic!("Expected positioned ancestor Element, got Window"),
    };
    let converted_vp = Platform::<String, ()>::convert_offset_parent_relative_rect_to_viewport_relative_rect(
        &platform,
        ConvertOffsetParentRelativeRectToViewportRelativeRectArgs {
            elements: None,
            rect: Rect::new(str_abs.x, str_abs.y, 120.0, 80.0),
            offset_parent: Some(ElementOrWindow::Element(&str_op_id)),
            strategy: Strategy::Absolute,
        },
    )
    .expect("viewport conversion must succeed");
    assert!((converted_vp.x - 440.0).abs() < 1e-3);
    assert!((converted_vp.y - 470.0).abs() < 1e-3);

    // 5. Flip middleware uses viewport-relative coordinates via convert_offset_parent_relative_rect_to_viewport_relative_rect:
    //    With viewport height shrunk to 500px, floating at viewport y=462..542 overflows bottom -> flips to TopStart (y = 26 - 80 = -54).
    {
        let mut base = platform.document().borrow_mut();
        base.viewport_mut().window_size = (1000, 500);
    }
    let str_flipped = compute_position::<String, ()>(
        ElementOrVirtual::Element(&ref_str),
        &float_str,
        ComputePositionConfig::new(&platform)
            .placement(Placement::BottomStart)
            .strategy(Strategy::Absolute)
            .middleware(vec![Box::new(Flip::new(FlipOptions::default()))]),
    );
    assert_eq!(
        str_flipped.placement,
        Placement::TopStart,
        "Flip must detect viewport bottom overflow using offsetParent-to-viewport conversion"
    );
    assert!((str_flipped.x - 2.0).abs() < 1e-3);
    assert!((str_flipped.y - (-54.0)).abs() < 1e-3);
}
