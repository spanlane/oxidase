//! Blitz Native platform adapter backed by `blitz-dom`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use blitz_dom::{BaseDocument, CopyStyleGetters, NodeId, QualName, local_name, ns};

use crate::detect_overflow::DetectOverflowOptions;
use crate::error::{Error, Result};
use crate::geometry::{
    Coords, Dimensions, ElementOrVirtual, ElementOrWindow, ElementRects, OwnedElementOrWindow,
    Rect, SideObject, Strategy,
};
use crate::types::{
    Boundary, ConvertOffsetParentRelativeRectToViewportRelativeRectArgs, FloatingPlatform,
    GetClippingRectArgs, GetElementRectsArgs, MiddlewareState, Platform, RootBoundary,
};

static GENERATED_ID_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Measures the bounding client rectangle of a native node in viewport coordinates,
/// accounting for 2D CSS transforms, `position: fixed`, intermediate scroll offsets, and viewport scroll.
pub fn measure_node_rect(base: &BaseDocument, node_id: NodeId) -> Option<Rect> {
    let rect = base.bounding_client_rect(node_id)?;
    Some(Rect::new(rect.x, rect.y, rect.width, rect.height))
}

/// Returns the layout dimensions (width, height) of a native node.
pub fn get_node_dimensions(base: &BaseDocument, node_id: NodeId) -> Option<Dimensions> {
    let node = base.get_node(node_id)?;
    let layout = node.final_layout();
    Some(Dimensions {
        width: layout.size.width as f64,
        height: layout.size.height as f64,
    })
}

/// Checks if a native node has right-to-left text direction.
pub fn is_node_rtl(base: &BaseDocument, node_id: NodeId) -> bool {
    let Some(node) = base.get_node(node_id) else {
        return false;
    };
    if let Some(styles) = node.primary_styles() {
        let dir = format!("{:?}", styles.clone_direction());
        dir.eq_ignore_ascii_case("rtl")
    } else {
        false
    }
}

/// Checks if a native node's computed styles specify clipping or scrollable overflow.
pub fn is_overflow_node(base: &BaseDocument, node_id: NodeId) -> bool {
    let Some(node) = base.get_node(node_id) else {
        return false;
    };
    if let Some(styles) = node.primary_styles() {
        let ox = format!("{:?}", styles.clone_overflow_x());
        let oy = format!("{:?}", styles.clone_overflow_y());
        ox != "Visible" || oy != "Visible"
    } else {
        false
    }
}

/// Returns the root viewport rectangle in CSS pixels.
pub fn get_root_viewport_rect(base: &BaseDocument) -> Rect {
    let vp = base.viewport();
    let scale = (vp.hidpi_scale * vp.zoom).max(0.001) as f64;
    let width = vp.window_size.0 as f64 / scale;
    let height = vp.window_size.1 as f64 / scale;
    Rect::new(0.0, 0.0, width, height)
}

/// Returns the full document bounding rectangle in viewport-relative CSS pixels.
pub fn get_document_rect(base: &BaseDocument) -> Rect {
    let vp = get_root_viewport_rect(base);
    let scroll = base.viewport_scroll();
    let (width, height) = base
        .try_root_element()
        .map(|root| {
            let sw = root.scroll_width() as f64;
            let sh = root.scroll_height() as f64;
            let cw = root.client_width() as f64;
            let ch = root.client_height() as f64;
            (sw.max(cw).max(vp.width), sh.max(ch).max(vp.height))
        })
        .unwrap_or((vp.width, vp.height));
    Rect::new(-scroll.x, -scroll.y, width, height)
}

/// Resolves a [`RootBoundary`] to a viewport-relative rectangle in CSS pixels.
pub fn get_root_boundary_rect(base: &BaseDocument, root_boundary: RootBoundary) -> Rect {
    match root_boundary {
        RootBoundary::Viewport | RootBoundary::LayoutViewport => get_root_viewport_rect(base),
        RootBoundary::Document => get_document_rect(base),
        RootBoundary::Rect(rect) => rect,
    }
}

/// Intersects two rectangles, returning an empty rectangle if there is no intersection.
fn intersect_rect(a: &Rect, b: &Rect) -> Rect {
    let left = a.x.max(b.x);
    let top = a.y.max(b.y);
    let right = (a.x + a.width).min(b.x + b.width);
    let bottom = (a.y + a.height).min(b.y + b.height);
    let width = (right - left).max(0.0);
    let height = (bottom - top).max(0.0);
    Rect::new(left, top, width, height)
}

/// Checks if a native node's computed styles use `position: fixed`.
pub fn is_fixed_position_node(base: &BaseDocument, node_id: NodeId) -> bool {
    let Some(node) = base.get_node(node_id) else {
        return false;
    };
    node.primary_styles()
        .is_some_and(|styles| format!("{:?}", styles.clone_position()) == "Fixed")
}

/// Checks whether a node acts as the root/viewport offset parent (`html`, `body`, or document root).
fn is_root_offset_parent_node(base: &BaseDocument, node: &blitz_dom::Node) -> bool {
    if node.id == base.root_node().id || node.is_root_element() {
        return true;
    }
    node.element_data().is_some_and(|el| {
        el.name.local == local_name!("html") || el.name.local == local_name!("body")
    })
}

/// Checks whether a node is CSS positioned (`position != static`).
fn is_positioned_node(node: &blitz_dom::Node) -> bool {
    node.primary_styles()
        .is_some_and(|styles| format!("{:?}", styles.clone_position()) != "Static")
}

/// Resolves the nearest non-root positioned offset parent `NodeId` for a native node.
/// Returns `None` when the offset parent is the document root (`html`/`body`/viewport).
pub fn get_node_offset_parent(base: &BaseDocument, node_id: NodeId) -> Option<NodeId> {
    let mut current = base.get_node(node_id)?;
    while let Some(parent) = current.offset_parent() {
        if is_root_offset_parent_node(base, parent) {
            return None;
        }
        if is_positioned_node(parent) {
            return Some(parent.id);
        }
        current = parent;
    }
    None
}

/// Computes the `(dx, dy)` offset translating offsetParent-relative coordinates to viewport coordinates.
/// - For a non-root positioned offset parent: `parent_rect.{x,y} + border.{left,top} - scroll.{x,y}`.
/// - For root/viewport (`None`): `(-viewport_scroll.x, -viewport_scroll.y)`.
fn offset_parent_viewport_offset(base: &BaseDocument, offset_parent: Option<NodeId>) -> (f64, f64) {
    if let Some(parent_id) = offset_parent
        && let Some(parent_rect) = measure_node_rect(base, parent_id)
        && let Some(parent_node) = base.get_node(parent_id)
    {
        let border = parent_node.final_layout().border;
        let scroll = parent_node.scroll_offset();
        return (
            parent_rect.x + border.left as f64 - scroll.x,
            parent_rect.y + border.top as f64 - scroll.y,
        );
    }
    let scroll = base.viewport_scroll();
    (-scroll.x, -scroll.y)
}

/// Collects all scrollable/clipping ancestor `NodeId`s in traversal order.
/// Stops when crossing a `position: fixed` boundary, because in CSS a `position: fixed`
/// subtree escapes outer normal `overflow` clipping containers.
pub fn get_node_overflow_ancestors(base: &BaseDocument, node_id: NodeId) -> Vec<NodeId> {
    let chain = base.node_chain(node_id);
    let root_id = base.root_node().id;
    let mut ancestors = Vec::new();
    if is_fixed_position_node(base, node_id) {
        return ancestors;
    }
    for &anc_id in chain.iter().skip(1) {
        if anc_id == root_id {
            break;
        }
        if is_overflow_node(base, anc_id) {
            ancestors.push(anc_id);
        }
        if is_fixed_position_node(base, anc_id) {
            break;
        }
    }
    ancestors
}

/// Calculates the clipping boundary rectangle for a native node under boundary constraints.
pub fn get_clipping_rect_for_node(
    base: &BaseDocument,
    node_id: NodeId,
    boundary: Boundary<String>,
) -> Result<Rect> {
    get_clipping_rect_for_node_with_root_boundary_and_resolver(
        base,
        node_id,
        boundary,
        RootBoundary::Viewport,
        |id| base.get_element_by_id(id),
    )
}

/// Calculates the clipping boundary rectangle for a native node constrained by both `boundary` and `root_boundary`.
pub fn get_clipping_rect_for_node_with_root_boundary(
    base: &BaseDocument,
    node_id: NodeId,
    boundary: Boundary<String>,
    root_boundary: RootBoundary,
) -> Result<Rect> {
    get_clipping_rect_for_node_with_root_boundary_and_resolver(
        base,
        node_id,
        boundary,
        root_boundary,
        |id| base.get_element_by_id(id),
    )
}

/// Calculates the clipping boundary rectangle for a native node resolving element IDs via a custom resolver.
pub fn get_clipping_rect_for_node_with_resolver<F>(
    base: &BaseDocument,
    node_id: NodeId,
    boundary: Boundary<String>,
    resolve_id: F,
) -> Result<Rect>
where
    F: Fn(&str) -> Option<NodeId>,
{
    get_clipping_rect_for_node_with_root_boundary_and_resolver(
        base,
        node_id,
        boundary,
        RootBoundary::Viewport,
        resolve_id,
    )
}

/// Calculates the clipping boundary rectangle for a native node constrained by both `boundary` and
/// `root_boundary`, resolving element IDs via a custom resolver.
pub fn get_clipping_rect_for_node_with_root_boundary_and_resolver<F>(
    base: &BaseDocument,
    node_id: NodeId,
    boundary: Boundary<String>,
    root_boundary: RootBoundary,
    resolve_id: F,
) -> Result<Rect>
where
    F: Fn(&str) -> Option<NodeId>,
{
    let is_custom_root = matches!(root_boundary, RootBoundary::Rect(_));
    let root_rect = get_root_boundary_rect(base, root_boundary);
    match boundary {
        Boundary::RootViewport => Ok(root_rect),
        Boundary::Document => {
            let doc_rect = get_document_rect(base);
            if is_custom_root {
                Ok(intersect_rect(&doc_rect, &root_rect))
            } else {
                Ok(doc_rect)
            }
        }
        Boundary::Custom(rect) => {
            if is_custom_root {
                Ok(intersect_rect(&rect, &root_rect))
            } else {
                Ok(rect)
            }
        }
        Boundary::Element(id) => {
            let target_node = resolve_id(&id).ok_or(Error::ElementNotFound(id))?;
            let rect = measure_node_rect(base, target_node).ok_or_else(|| {
                Error::Unsupported(format!("Could not measure element {:?}", target_node))
            })?;
            Ok(intersect_rect(&root_rect, &rect))
        }
        Boundary::Elements(ids) => {
            let mut current = root_rect;
            for id in ids {
                let target_node = resolve_id(&id).ok_or(Error::ElementNotFound(id))?;
                let rect = measure_node_rect(base, target_node).ok_or_else(|| {
                    Error::Unsupported(format!("Could not measure element {:?}", target_node))
                })?;
                current = intersect_rect(&current, &rect);
            }
            Ok(current)
        }
        Boundary::ClippingAncestors => {
            let ancestors = get_node_overflow_ancestors(base, node_id);
            let mut current = root_rect;
            for anc_id in ancestors {
                if let Some(rect) = measure_node_rect(base, anc_id) {
                    current = intersect_rect(&current, &rect);
                }
            }
            Ok(current)
        }
    }
}

/// Native Blitz platform adapter for Floating UI backed by `blitz_dom::BaseDocument`.
///
/// Implements both the host-neutral [`FloatingPlatform`] substrate trait and the
/// generic [`Platform<NodeId, ()>`][Platform] and [`Platform<String, ()>`][Platform]
/// traits for native Blitz environments.
#[derive(Clone)]
pub struct NativeFloatingPlatform {
    doc: Rc<RefCell<BaseDocument>>,
    generated_ids: Rc<RefCell<HashMap<NodeId, String>>>,
    generated_nodes: Rc<RefCell<HashMap<String, NodeId>>>,
}

impl std::fmt::Debug for NativeFloatingPlatform {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut s = f.debug_struct("NativeFloatingPlatform");
        if let Ok(base) = self.doc.try_borrow() {
            s.field("document_id", &base.id());
        } else {
            s.field("borrowed", &true);
        }
        s.finish()
    }
}

impl NativeFloatingPlatform {
    /// Creates a new NativeFloatingPlatform wrapping an `Rc<RefCell<BaseDocument>>`.
    pub fn new(doc: Rc<RefCell<BaseDocument>>) -> Self {
        Self {
            doc,
            generated_ids: Rc::new(RefCell::new(HashMap::new())),
            generated_nodes: Rc::new(RefCell::new(HashMap::new())),
        }
    }

    /// Creates a new NativeFloatingPlatform from an owned `BaseDocument`.
    pub fn from_base(doc: BaseDocument) -> Self {
        Self::new(Rc::new(RefCell::new(doc)))
    }

    /// Access the underlying `Rc<RefCell<BaseDocument>>`.
    pub fn document(&self) -> &Rc<RefCell<BaseDocument>> {
        &self.doc
    }

    /// Resolves an element's `NodeId` by explicit ID or generated ancestor ID.
    pub fn get_element_by_id(&self, id: &str) -> Option<NodeId> {
        let base = self.doc.try_borrow().ok()?;
        if let Some(node_id) = base.get_element_by_id(id) {
            return Some(node_id);
        }
        if let Ok(Some(node_id)) = base.query_selector(&format!("#{id}")) {
            return Some(node_id);
        }
        let mut stack = vec![base.root_node().id];
        while let Some(nid) = stack.pop() {
            if let Some(node) = base.get_node(nid) {
                if let Some(el) = node.element_data()
                    && el.id.as_deref() == Some(id) {
                        return Some(nid);
                    }
                if node.attr(blitz_dom::local_name!("id")) == Some(id) {
                    return Some(nid);
                }
                stack.extend(node.children.iter().rev().copied());
            }
        }
        self.generated_nodes.borrow().get(id).copied()
    }

    fn get_or_assign_element_id(&self, nid: NodeId, prefix: &str) -> Option<String> {
        let explicit_id = {
            let base = self.doc.try_borrow().ok()?;
            base.get_node(nid)
                .and_then(|n| n.element_data())
                .and_then(|el| el.id.as_ref())
                .filter(|id| !id.is_empty())
                .map(|id| id.to_string())
        };
        if let Some(explicit) = explicit_id {
            return Some(explicit);
        }
        let mut gen_ids = self.generated_ids.borrow_mut();
        if let Some(existing) = gen_ids.get(&nid) {
            return Some(existing.clone());
        }
        let gen_id = format!(
            "{prefix}-{}",
            GENERATED_ID_COUNTER.fetch_add(1, Ordering::Relaxed)
        );
        gen_ids.insert(nid, gen_id.clone());
        self.generated_nodes.borrow_mut().insert(gen_id.clone(), nid);
        if let Ok(mut base) = self.doc.try_borrow_mut() {
            base.mutate().set_attribute(
                nid,
                QualName::new(None, ns!(), local_name!("id")),
                &gen_id,
            );
        }
        Some(gen_id)
    }

    /// Measures element rects given native `NodeId`s for the requested positioning [`Strategy`].
    pub fn get_element_rects_by_node_id_with_strategy(
        &self,
        reference: NodeId,
        floating: NodeId,
        strategy: Strategy,
    ) -> Result<ElementRects> {
        let base = self.doc.try_borrow().map_err(|_| {
            Error::Unsupported("Document currently mutably borrowed".to_string())
        })?;
        let mut ref_rect = measure_node_rect(&base, reference).ok_or_else(|| {
            Error::Unsupported(format!("Could not measure reference node {:?}", reference))
        })?;
        if strategy == Strategy::Absolute {
            let offset_parent = get_node_offset_parent(&base, floating);
            let (dx, dy) = offset_parent_viewport_offset(&base, offset_parent);
            ref_rect.x -= dx;
            ref_rect.y -= dy;
        }
        let floating_dim = get_node_dimensions(&base, floating).ok_or_else(|| {
            Error::Unsupported(format!(
                "Could not get dimensions for floating node {:?}",
                floating
            ))
        })?;

        Ok(ElementRects {
            reference: ref_rect,
            floating: Rect::new(0.0, 0.0, floating_dim.width, floating_dim.height),
        })
    }

    /// Measures element rects given native `NodeId`s (viewport-relative `Strategy::Fixed`).
    pub fn get_element_rects_by_node_id(
        &self,
        reference: NodeId,
        floating: NodeId,
    ) -> Result<ElementRects> {
        self.get_element_rects_by_node_id_with_strategy(reference, floating, Strategy::Fixed)
    }

    /// Returns layout dimensions for a native node.
    pub fn get_dimensions_by_node_id(&self, element: NodeId) -> Result<Dimensions> {
        let base = self.doc.try_borrow().map_err(|_| {
            Error::Unsupported("Document currently mutably borrowed".to_string())
        })?;
        get_node_dimensions(&base, element).ok_or_else(|| {
            Error::Unsupported(format!("Could not get dimensions for node {:?}", element))
        })
    }

    /// Returns the scale factor for a native node (normalized to 1.0 per Phase 6 ledger).
    pub fn get_scale_by_node_id(&self, _element: NodeId) -> Coords {
        Coords::new(1.0)
    }

    /// Checks if a native node has right-to-left text direction.
    pub fn is_rtl_by_node_id(&self, element: NodeId) -> bool {
        let Ok(base) = self.doc.try_borrow() else {
            return false;
        };
        is_node_rtl(&base, element)
    }

    /// Collects clipping ancestor `NodeId`s for a native node.
    pub fn get_overflow_ancestors_by_node_id(&self, element: NodeId) -> Vec<NodeId> {
        let Ok(base) = self.doc.try_borrow() else {
            return Vec::new();
        };
        get_node_overflow_ancestors(&base, element)
    }

    /// Measures bounding client rects for reference and floating elements by ID.
    pub fn get_element_rects(&self, reference_id: &str, floating_id: &str) -> Result<ElementRects> {
        let ref_node = self
            .get_element_by_id(reference_id)
            .ok_or_else(|| Error::ElementNotFound(reference_id.to_string()))?;
        let floating_node = self
            .get_element_by_id(floating_id)
            .ok_or_else(|| Error::ElementNotFound(floating_id.to_string()))?;
        self.get_element_rects_by_node_id(ref_node, floating_node)
    }

    /// Computes the visible clipping boundary rect for an element constrained by boundary rules.
    pub fn get_clipping_rect(&self, element_id: &str, boundary: Boundary<String>) -> Result<Rect> {
        self.get_clipping_rect_with_root_boundary(element_id, boundary, RootBoundary::Viewport)
    }

    /// Computes the visible clipping boundary rect constrained by both `boundary` and `root_boundary`.
    pub fn get_clipping_rect_with_root_boundary(
        &self,
        element_id: &str,
        boundary: Boundary<String>,
        root_boundary: RootBoundary,
    ) -> Result<Rect> {
        if element_id == super::DOCUMENT_ELEMENT_SENTINEL {
            let base = self.doc.try_borrow().map_err(|_| {
                Error::Unsupported("Document currently mutably borrowed".to_string())
            })?;
            let is_custom_root = matches!(root_boundary, RootBoundary::Rect(_));
            let root_rect = get_root_boundary_rect(&base, root_boundary.clone());
            return match boundary {
                Boundary::ClippingAncestors | Boundary::RootViewport => Ok(root_rect),
                Boundary::Document => {
                    let doc_rect = get_document_rect(&base);
                    if is_custom_root {
                        Ok(intersect_rect(&doc_rect, &root_rect))
                    } else {
                        Ok(doc_rect)
                    }
                }
                Boundary::Custom(rect) => {
                    if is_custom_root {
                        Ok(intersect_rect(&rect, &root_rect))
                    } else {
                        Ok(rect)
                    }
                }
                other => {
                    let root_id = base
                        .try_root_element()
                        .map(|root| root.id)
                        .unwrap_or_else(|| base.root_node().id);
                    get_clipping_rect_for_node_with_root_boundary_and_resolver(
                        &base,
                        root_id,
                        other,
                        root_boundary,
                        |id| self.get_element_by_id(id),
                    )
                }
            };
        }
        let node_id = self
            .get_element_by_id(element_id)
            .ok_or_else(|| Error::ElementNotFound(element_id.to_string()))?;
        let base = self.doc.try_borrow().map_err(|_| {
            Error::Unsupported("Document currently mutably borrowed".to_string())
        })?;
        get_clipping_rect_for_node_with_root_boundary_and_resolver(
            &base,
            node_id,
            boundary,
            root_boundary,
            |id| self.get_element_by_id(id),
        )
    }

    /// Returns the layout dimensions (width, height) of an element by ID.
    pub fn get_dimensions(&self, element_id: &str) -> Result<Dimensions> {
        let node_id = self
            .get_element_by_id(element_id)
            .ok_or_else(|| Error::ElementNotFound(element_id.to_string()))?;
        self.get_dimensions_by_node_id(node_id)
    }

    /// Checks if the element's computed text direction is right-to-left.
    pub fn is_rtl(&self, element_id: &str) -> bool {
        let Some(node_id) = self.get_element_by_id(element_id) else {
            return false;
        };
        self.is_rtl_by_node_id(node_id)
    }

    /// Traverses the element's ancestor tree, collecting all scrollable/clipping ancestor element IDs.
    pub fn get_overflow_ancestors(&self, element_id: &str) -> Result<Vec<String>> {
        let (_node_id, anc_nodes) = {
            let base = self.doc.try_borrow().map_err(|_| {
                Error::Unsupported("Document currently mutably borrowed".to_string())
            })?;
            let node_id = self
                .get_element_by_id(element_id)
                .ok_or_else(|| Error::ElementNotFound(element_id.to_string()))?;
            let anc_nodes = get_node_overflow_ancestors(&base, node_id);
            (node_id, anc_nodes)
        };

        let mut ids = Vec::new();
        for &nid in &anc_nodes {
            let explicit_id = {
                let Ok(base) = self.doc.try_borrow() else {
                    continue;
                };
                base.get_node(nid)
                    .and_then(|n| n.element_data())
                    .and_then(|el| el.id.as_ref())
                    .filter(|id| !id.is_empty())
                    .map(|id| id.to_string())
            };

            let id = if let Some(explicit) = explicit_id {
                explicit
            } else {
                let mut gen_ids = self.generated_ids.borrow_mut();
                if let Some(existing) = gen_ids.get(&nid) {
                    existing.clone()
                } else {
                    let gen_id = format!(
                        "ox-oa-{}",
                        GENERATED_ID_COUNTER.fetch_add(1, Ordering::Relaxed)
                    );
                    gen_ids.insert(nid, gen_id.clone());
                    self.generated_nodes.borrow_mut().insert(gen_id.clone(), nid);

                    let mut base = self.doc.borrow_mut();
                    base.mutate().set_attribute(
                        nid,
                        QualName::new(None, ns!(), local_name!("id")),
                        &gen_id,
                    );

                    gen_id
                }
            };
            ids.push(id);
        }
        Ok(ids)
    }
}

impl FloatingPlatform for NativeFloatingPlatform {
    fn get_element_rects(&self, reference_id: &str, floating_id: &str) -> Result<ElementRects> {
        self.get_element_rects(reference_id, floating_id)
    }

    fn get_clipping_rect(&self, element_id: &str, boundary: Boundary<String>) -> Result<Rect> {
        self.get_clipping_rect(element_id, boundary)
    }

    fn get_clipping_rect_with_root_boundary(
        &self,
        element_id: &str,
        boundary: Boundary<String>,
        root_boundary: RootBoundary,
    ) -> Result<Rect> {
        self.get_clipping_rect_with_root_boundary(element_id, boundary, root_boundary)
    }

    fn get_dimensions(&self, element_id: &str) -> Result<Dimensions> {
        self.get_dimensions(element_id)
    }

    fn is_rtl(&self, element_id: &str) -> bool {
        self.is_rtl(element_id)
    }

    fn get_overflow_ancestors(&self, element_id: &str) -> Result<Vec<String>> {
        self.get_overflow_ancestors(element_id)
    }
}

impl Platform<NodeId, ()> for NativeFloatingPlatform {
    fn get_element_rects(&self, args: GetElementRectsArgs<NodeId>) -> ElementRects {
        let ref_node = match args.reference {
            ElementOrVirtual::Element(nid) => nid,
            ElementOrVirtual::VirtualElement(v) => {
                let mut r: Rect = v.get_bounding_client_rect().into();
                if args.strategy == Strategy::Absolute
                    && let Ok(base) = self.doc.try_borrow()
                {
                    let offset_parent = get_node_offset_parent(&base, *args.floating);
                    let (dx, dy) = offset_parent_viewport_offset(&base, offset_parent);
                    r.x -= dx;
                    r.y -= dy;
                }
                let dim = self
                    .get_dimensions_by_node_id(*args.floating)
                    .unwrap_or_default();
                return ElementRects {
                    reference: r,
                    floating: Rect::new(0.0, 0.0, dim.width, dim.height),
                };
            }
        };
        self.get_element_rects_by_node_id_with_strategy(*ref_node, *args.floating, args.strategy)
            .unwrap_or_else(|_| ElementRects {
                reference: Rect::default(),
                floating: Rect::default(),
            })
    }

    fn get_clipping_rect(&self, args: GetClippingRectArgs<NodeId>) -> Rect {
        let boundary = match args.boundary {
            Boundary::ClippingAncestors => Boundary::ClippingAncestors,
            Boundary::RootViewport => Boundary::RootViewport,
            Boundary::Document => Boundary::Document,
            Boundary::Custom(r) => Boundary::Custom(r),
            Boundary::Element(nid) => {
                let id = self
                    .doc
                    .try_borrow()
                    .ok()
                    .and_then(|base| {
                        base.get_node(nid)
                            .and_then(|n| n.element_data())
                            .and_then(|e| e.id.as_ref().map(|id| id.to_string()))
                    })
                    .unwrap_or_default();
                Boundary::Element(id)
            }
            Boundary::Elements(nids) => {
                let ids = self
                    .doc
                    .try_borrow()
                    .ok()
                    .map(|base| {
                        nids.into_iter()
                            .filter_map(|nid| {
                                base.get_node(nid)
                                    .and_then(|n| n.element_data())
                                    .and_then(|e| e.id.as_ref().map(|id| id.to_string()))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                Boundary::Elements(ids)
            }
        };
        let Ok(base) = self.doc.try_borrow() else {
            return Rect::default();
        };
        get_clipping_rect_for_node_with_root_boundary_and_resolver(
            &base,
            *args.element,
            boundary,
            args.root_boundary,
            |id| self.get_element_by_id(id),
        )
        .unwrap_or_default()
    }

    fn get_dimensions(&self, element: &NodeId) -> Dimensions {
        self.get_dimensions_by_node_id(*element).unwrap_or_default()
    }

    fn is_rtl(&self, element: &NodeId) -> Option<bool> {
        Some(self.is_rtl_by_node_id(*element))
    }

    fn get_scale(&self, element: &NodeId) -> Option<Coords> {
        Some(self.get_scale_by_node_id(*element))
    }

    fn get_offset_parent(&self, element: &NodeId) -> Option<OwnedElementOrWindow<NodeId, ()>> {
        let base = self.doc.try_borrow().ok()?;
        match get_node_offset_parent(&base, *element) {
            Some(parent_id) => Some(OwnedElementOrWindow::Element(parent_id)),
            None => Some(OwnedElementOrWindow::Window(())),
        }
    }

    fn convert_offset_parent_relative_rect_to_viewport_relative_rect(
        &self,
        args: ConvertOffsetParentRelativeRectToViewportRelativeRectArgs<NodeId, ()>,
    ) -> Option<Rect> {
        if args.strategy == Strategy::Fixed {
            return Some(args.rect);
        }
        let base = self.doc.try_borrow().ok()?;
        let parent_id = match args.offset_parent {
            Some(ElementOrWindow::Element(&nid)) => Some(nid),
            _ => None,
        };
        let (dx, dy) = offset_parent_viewport_offset(&base, parent_id);
        Some(Rect::new(
            args.rect.x + dx,
            args.rect.y + dy,
            args.rect.width,
            args.rect.height,
        ))
    }

    fn get_document_element(&self, _element: &NodeId) -> Option<NodeId> {
        let base = self.doc.try_borrow().ok()?;
        Some(
            base.try_root_element()
                .map(|root| root.id)
                .unwrap_or_else(|| base.root_node().id),
        )
    }

    fn detect_overflow(
        &self,
        state: MiddlewareState<NodeId, ()>,
        options: DetectOverflowOptions<NodeId>,
    ) -> SideObject {
        crate::detect_overflow::detect_overflow(state, options)
    }
}

impl Platform<String, ()> for NativeFloatingPlatform {
    fn get_element_rects(&self, args: GetElementRectsArgs<String>) -> ElementRects {
        let ref_id = match args.reference {
            ElementOrVirtual::Element(id) => id,
            ElementOrVirtual::VirtualElement(v) => {
                let mut r: Rect = v.get_bounding_client_rect().into();
                if args.strategy == Strategy::Absolute
                    && let Some(floating_nid) = self.get_element_by_id(args.floating)
                    && let Ok(base) = self.doc.try_borrow()
                {
                    let offset_parent = get_node_offset_parent(&base, floating_nid);
                    let (dx, dy) = offset_parent_viewport_offset(&base, offset_parent);
                    r.x -= dx;
                    r.y -= dy;
                }
                let dim =
                    FloatingPlatform::get_dimensions(self, args.floating).unwrap_or_default();
                return ElementRects {
                    reference: r,
                    floating: Rect::new(0.0, 0.0, dim.width, dim.height),
                };
            }
        };
        let default_rects = || ElementRects {
            reference: Rect::default(),
            floating: Rect::default(),
        };
        let Some(ref_node) = self.get_element_by_id(ref_id) else {
            return default_rects();
        };
        let Some(floating_node) = self.get_element_by_id(args.floating) else {
            return default_rects();
        };
        self.get_element_rects_by_node_id_with_strategy(ref_node, floating_node, args.strategy)
            .unwrap_or_else(|_| default_rects())
    }

    fn get_clipping_rect(&self, args: GetClippingRectArgs<String>) -> Rect {
        FloatingPlatform::get_clipping_rect_with_root_boundary(
            self,
            args.element,
            args.boundary,
            args.root_boundary,
        )
        .unwrap_or_default()
    }

    fn get_dimensions(&self, element: &String) -> Dimensions {
        FloatingPlatform::get_dimensions(self, element).unwrap_or_default()
    }

    fn get_offset_parent(&self, element: &String) -> Option<OwnedElementOrWindow<String, ()>> {
        let node_id = self.get_element_by_id(element)?;
        let parent_nid = {
            let base = self.doc.try_borrow().ok()?;
            get_node_offset_parent(&base, node_id)
        };
        match parent_nid {
            Some(pid) => self
                .get_or_assign_element_id(pid, "ox-op")
                .map(OwnedElementOrWindow::Element),
            None => Some(OwnedElementOrWindow::Window(())),
        }
    }

    fn convert_offset_parent_relative_rect_to_viewport_relative_rect(
        &self,
        args: ConvertOffsetParentRelativeRectToViewportRelativeRectArgs<String, ()>,
    ) -> Option<Rect> {
        if args.strategy == Strategy::Fixed {
            return Some(args.rect);
        }
        let parent_id = match args.offset_parent {
            Some(ElementOrWindow::Element(id)) => self.get_element_by_id(id),
            _ => None,
        };
        let base = self.doc.try_borrow().ok()?;
        let (dx, dy) = offset_parent_viewport_offset(&base, parent_id);
        Some(Rect::new(
            args.rect.x + dx,
            args.rect.y + dy,
            args.rect.width,
            args.rect.height,
        ))
    }

    fn get_document_element(&self, _element: &String) -> Option<String> {
        Some(super::DOCUMENT_ELEMENT_SENTINEL.to_string())
    }

    fn is_rtl(&self, element: &String) -> Option<bool> {
        Some(FloatingPlatform::is_rtl(self, element))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use blitz_dom::DocumentConfig;

    #[test]
    fn test_native_platform_missing_elements() {
        let doc = BaseDocument::new(DocumentConfig::default());
        let platform = NativeFloatingPlatform::from_base(doc);

        assert!(matches!(
            platform.get_dimensions("nonexistent"),
            Err(Error::ElementNotFound(_))
        ));
        assert!(matches!(
            platform.get_element_rects("ref", "float"),
            Err(Error::ElementNotFound(_))
        ));
        assert!(!platform.is_rtl("nonexistent"));
        assert!(matches!(
            platform.get_overflow_ancestors("nonexistent"),
            Err(Error::ElementNotFound(_))
        ));
        assert!(matches!(
            platform.get_clipping_rect("nonexistent", Boundary::RootViewport),
            Err(Error::ElementNotFound(_))
        ));
    }

    #[test]
    fn test_native_platform_viewport_geometry() {
        let doc = BaseDocument::new(DocumentConfig::default());
        let platform = NativeFloatingPlatform::from_base(doc);

        let vp = get_root_viewport_rect(&platform.document().borrow());
        assert_eq!(vp.x, 0.0);
        assert_eq!(vp.y, 0.0);
        assert!(vp.width >= 0.0);
        assert!(vp.height >= 0.0);
    }

    #[test]
    fn test_native_platform_scale_and_rtl() {
        let doc = BaseDocument::new(DocumentConfig::default());
        let root_id = doc.root_node().id;
        let platform = NativeFloatingPlatform::from_base(doc);

        // Scale is normalized to 1.0 per Phase 6 ledger
        assert_eq!(platform.get_scale_by_node_id(root_id), Coords::new(1.0));
        assert!(!platform.is_rtl_by_node_id(root_id));
    }

    #[test]
    fn test_native_platform_generated_ancestor_ids_and_resolution() {
        use blitz_dom::{Attribute, QualName, local_name, ns};

        let mut doc = BaseDocument::new(DocumentConfig::default());
        let root_id = doc.root_node().id;

        // Container without ID, styled with overflow: scroll
        let container_id = {
            let mut mutator = doc.mutate();
            let cid = mutator.create_element(
                QualName::new(None, ns!(), local_name!("div")),
                vec![Attribute {
                    name: QualName::new(None, ns!(), local_name!("style")),
                    value: "width: 300px; height: 300px; overflow: scroll; position: relative;".into(),
                }],
            );
            mutator.append_children(root_id, &[cid]);
            cid
        };

        // Target with ID inside container
        let _target_id = {
            let mut mutator = doc.mutate();
            let tid = mutator.create_element(
                QualName::new(None, ns!(), local_name!("button")),
                vec![
                    Attribute {
                        name: QualName::new(None, ns!(), local_name!("id")),
                        value: "my-target".into(),
                    },
                    Attribute {
                        name: QualName::new(None, ns!(), local_name!("style")),
                        value: "width: 100px; height: 30px;".into(),
                    },
                ],
            );
            mutator.append_children(container_id, &[tid]);
            tid
        };

        // Resolve style & layout
        doc.resolve_at_time_origin();

        let platform = NativeFloatingPlatform::from_base(doc);

        let ancestors = platform
            .get_overflow_ancestors("my-target")
            .expect("must resolve overflow ancestors");
        assert_eq!(ancestors.len(), 1, "Ancestor with overflow: scroll must be detected");
        let gen_id = &ancestors[0];
        assert!(gen_id.starts_with("ox-oa-"), "Generated ID must follow ox-oa-N pattern: {}", gen_id);

        // Verification of seamless resolution:
        // 1. get_element_by_id
        assert_eq!(platform.get_element_by_id(gen_id), Some(container_id));

        // 2. get_dimensions
        let dim = platform.get_dimensions(gen_id).expect("must resolve dimensions for generated ID");
        assert!(dim.width >= 0.0);
        assert!(dim.height >= 0.0);

        // 3. get_clipping_rect
        let clip = platform
            .get_clipping_rect("my-target", Boundary::Element(gen_id.clone()))
            .expect("must resolve clipping rect with generated boundary ID");
        assert!(clip.width >= 0.0);

        // 4. Stable ID parity: calling get_overflow_ancestors again returns the exact same ID
        let ancestors_again = platform
            .get_overflow_ancestors("my-target")
            .expect("must resolve overflow ancestors again");
        assert_eq!(ancestors_again[0], *gen_id, "Generated ID must be stable across queries");
    }

    #[test]
    fn test_measure_node_rect_2d_transform_fixed_and_child() {
        use blitz_dom::{Attribute, QualName, local_name, ns};

        let mut doc = BaseDocument::new(DocumentConfig::default());
        {
            let mut vp = doc.viewport_mut();
            vp.window_size = (1280, 720);
            vp.hidpi_scale = 1.0;
        }
        let doc_root = doc.root_node().id;

        let (wrapper_id, child_id) = {
            let mut mutator = doc.mutate();
            let html = mutator.create_element(
                QualName::new(None, ns!(), local_name!("html")),
                vec![Attribute {
                    name: QualName::new(None, ns!(), local_name!("style")),
                    value: "margin: 0; padding: 0; width: 1280px; height: 2000px; display: block;"
                        .into(),
                }],
            );
            let body = mutator.create_element(
                QualName::new(None, ns!(), local_name!("body")),
                vec![Attribute {
                    name: QualName::new(None, ns!(), local_name!("style")),
                    value: "margin: 0; padding: 0; width: 1280px; height: 2000px; display: block;"
                        .into(),
                }],
            );
            let wrapper = mutator.create_element(
                QualName::new(None, ns!(), local_name!("div")),
                vec![
                    Attribute {
                        name: QualName::new(None, ns!(), local_name!("id")),
                        value: "fixed-wrapper".into(),
                    },
                    Attribute {
                        name: QualName::new(None, ns!(), local_name!("style")),
                        value: "position: fixed; left: 0px; top: 0px; width: 200px; height: 100px; transform: translate(120px, 80px); display: block;".into(),
                    },
                ],
            );
            let child = mutator.create_element(
                QualName::new(None, ns!(), local_name!("div")),
                vec![
                    Attribute {
                        name: QualName::new(None, ns!(), local_name!("id")),
                        value: "fixed-child".into(),
                    },
                    Attribute {
                        name: QualName::new(None, ns!(), local_name!("style")),
                        value: "position: relative; left: 10px; top: 15px; width: 80px; height: 40px; display: block;".into(),
                    },
                ],
            );
            mutator.append_children(wrapper, &[child]);
            mutator.append_children(body, &[wrapper]);
            mutator.append_children(html, &[body]);
            mutator.append_children(doc_root, &[html]);
            (wrapper, child)
        };

        doc.resolve_at_time_origin();

        let wrapper_rect = measure_node_rect(&doc, wrapper_id).expect("wrapper rect must resolve");
        assert!(
            (wrapper_rect.x - 120.0).abs() < 1e-3,
            "wrapper x: {}",
            wrapper_rect.x
        );
        assert!(
            (wrapper_rect.y - 80.0).abs() < 1e-3,
            "wrapper y: {}",
            wrapper_rect.y
        );
        assert!((wrapper_rect.width - 200.0).abs() < 1e-3);
        assert!((wrapper_rect.height - 100.0).abs() < 1e-3);

        let child_rect = measure_node_rect(&doc, child_id).expect("child rect must resolve");
        assert!(
            (child_rect.x - 130.0).abs() < 1e-3,
            "child x: {}",
            child_rect.x
        );
        assert!(
            (child_rect.y - 95.0).abs() < 1e-3,
            "child y: {}",
            child_rect.y
        );
        assert!((child_rect.width - 80.0).abs() < 1e-3);
        assert!((child_rect.height - 40.0).abs() < 1e-3);

        // Viewport scroll must not shift fixed wrapper or its child in viewport coordinates
        doc.set_viewport_scroll(blitz_dom::Point { x: 0.0, y: 250.0 });
        let wrapper_after_scroll =
            measure_node_rect(&doc, wrapper_id).expect("wrapper rect after scroll");
        assert!((wrapper_after_scroll.x - 120.0).abs() < 1e-3);
        assert!((wrapper_after_scroll.y - 80.0).abs() < 1e-3);

        let child_after_scroll =
            measure_node_rect(&doc, child_id).expect("child rect after scroll");
        assert!((child_after_scroll.x - 130.0).abs() < 1e-3);
        assert!((child_after_scroll.y - 95.0).abs() < 1e-3);
    }

    #[test]
    fn test_document_element_sentinel_honors_root_boundary_rect_and_document() {
        use blitz_dom::{Attribute, QualName, local_name, ns};

        let mut doc = BaseDocument::new(DocumentConfig::default());
        {
            let mut vp = doc.viewport_mut();
            vp.window_size = (800, 600);
            vp.hidpi_scale = 1.0;
        }
        let doc_root = doc.root_node().id;
        {
            let mut mutator = doc.mutate();
            let html = mutator.create_element(
                QualName::new(None, ns!(), local_name!("html")),
                vec![Attribute {
                    name: QualName::new(None, ns!(), local_name!("style")),
                    value: "margin: 0; padding: 0; width: 1280px; height: 2000px; display: block;"
                        .into(),
                }],
            );
            let body = mutator.create_element(
                QualName::new(None, ns!(), local_name!("body")),
                vec![Attribute {
                    name: QualName::new(None, ns!(), local_name!("style")),
                    value: "margin: 0; padding: 0; width: 1280px; height: 2000px; display: block;"
                        .into(),
                }],
            );
            mutator.append_children(html, &[body]);
            mutator.append_children(doc_root, &[html]);
        }
        doc.resolve_at_time_origin();
        doc.set_viewport_scroll(blitz_dom::Point { x: 0.0, y: 250.0 });

        let platform = NativeFloatingPlatform::from_base(doc);
        let sentinel = crate::platform::DOCUMENT_ELEMENT_SENTINEL;

        let custom_root = Rect::new(10.0, 20.0, 150.0, 140.0);
        let clip_rect = FloatingPlatform::get_clipping_rect_with_root_boundary(
            &platform,
            sentinel,
            Boundary::ClippingAncestors,
            RootBoundary::Rect(custom_root),
        )
        .expect("sentinel with RootBoundary::Rect must succeed");
        assert_eq!(clip_rect, custom_root);

        let clip_doc = FloatingPlatform::get_clipping_rect_with_root_boundary(
            &platform,
            sentinel,
            Boundary::ClippingAncestors,
            RootBoundary::Document,
        )
        .expect("sentinel with RootBoundary::Document must succeed");
        assert_eq!(clip_doc, Rect::new(0.0, -250.0, 1280.0, 2000.0));

        let clip_vp = FloatingPlatform::get_clipping_rect_with_root_boundary(
            &platform,
            sentinel,
            Boundary::RootViewport,
            RootBoundary::Viewport,
        )
        .expect("sentinel with RootBoundary::Viewport must succeed");
        assert_eq!(clip_vp, Rect::new(0.0, 0.0, 800.0, 600.0));

        let clip_layout_vp = FloatingPlatform::get_clipping_rect_with_root_boundary(
            &platform,
            sentinel,
            Boundary::RootViewport,
            RootBoundary::LayoutViewport,
        )
        .expect("sentinel with RootBoundary::LayoutViewport must succeed");
        assert_eq!(clip_layout_vp, Rect::new(0.0, 0.0, 800.0, 600.0));
    }
}
