//! Mock/Host DOM backend implementation for non-browser / test environments.

/// Mock DOM Document implementation for host environments and unit testing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Document {
    _private: (),
}

impl Document {
    /// Returns the current active document. In headless host environments, returns None unless mocked.
    pub fn current() -> Option<Self> {
        None
    }

    /// Creates a mock Document for testing.
    pub fn mock() -> Self {
        Self { _private: () }
    }

    /// Returns whether this document is authoritative. Always true for mock documents.
    pub fn is_authoritative(&self) -> bool {
        true
    }

    /// Returns the element with the specified ID if present in mock document.
    pub fn element_by_id(&self, _id: &str) -> Option<crate::dom::element::Element> {
        None
    }

    /// Queries the first element matching the given CSS selector in mock document.
    pub fn query_selector(&self, _selector: &str) -> Option<crate::dom::element::Element> {
        None
    }

    /// Returns the element that currently holds active keyboard focus in the mock document.
    pub fn active_element(&self) -> Option<crate::dom::element::Element> {
        None
    }

    /// Returns the Window handle associated with this document.
    pub fn window(&self) -> crate::window::Window {
        crate::window::window()
    }

    /// Sets the document viewport scroll offset.
    pub fn set_viewport_scroll(&self, _x: f64, _y: f64) {}

    /// Queries live viewport dimensions (width, height).
    pub fn inner_size(&self) -> (f64, f64) {
        (0.0, 0.0)
    }

    /// Queries live viewport scroll offset (x, y).
    pub fn viewport_scroll_offset(&self) -> (f64, f64) {
        (0.0, 0.0)
    }

    /// Queries mock viewport.
    pub fn viewport(&self) -> crate::runtime::geometry::Viewport {
        crate::runtime::geometry::Viewport::default()
    }

    /// Measures mock rect.
    pub fn measure_rect(&self, _element_id: &str) -> Option<crate::runtime::geometry::Rect> {
        None
    }

    /// Measures pre-transform unscaled rect in mock backend.
    pub fn measure_unscaled_rect(
        &self,
        _element_id: &str,
    ) -> Option<crate::runtime::geometry::Rect> {
        None
    }

    /// Measures natural auto border-box height in mock backend.
    pub fn measure_auto_height(&self, _element_id: &str) -> Option<f64> {
        None
    }

    /// Measures unscaled border-box dimensions without animation in mock backend.
    pub fn measure_without_animation(&self, _element_id: &str) -> Option<(f64, f64)> {
        None
    }

    /// Measures unscaled border-box dimensions after temporarily removing inline CSS properties in mock backend.
    pub fn measure_without_style_properties(
        &self,
        _target_id: &str,
        _clear_props: &[(&str, &[&str])],
    ) -> Option<(f64, f64)> {
        None
    }

    /// Returns `true` when the element currently has a running or pending CSS animation or transition.
    pub fn is_element_animating(&self, _element_id: &str) -> bool {
        false
    }

    /// Looks up `element_id` in this document and returns its CSSOM computed `z-index`
    /// string (`"auto"` or integer string), or `None` if not found / unavailable.
    pub fn computed_z_index_by_id(&self, element_id: &str) -> Option<String> {
        MOCK_COMPUTED_Z_INDEX.with(|cell| {
            let map = cell.borrow();
            let value = map.get(element_id)?;
            let trimmed = value.trim();
            (!trimmed.is_empty()).then(|| trimmed.to_string())
        })
    }

    /// Registers a deterministic computed `z-index` value for `element_id` in host unit tests.
    pub fn set_computed_z_index(&self, element_id: &str, value: &str) {
        MOCK_COMPUTED_Z_INDEX.with(|cell| {
            cell.borrow_mut()
                .insert(element_id.to_string(), value.to_string());
        });
    }

    /// Removes any registered mock computed `z-index` override for `element_id`.
    pub fn clear_computed_z_index(&self, element_id: &str) {
        MOCK_COMPUTED_Z_INDEX.with(|cell| {
            cell.borrow_mut().remove(element_id);
        });
    }

    /// Looks up `element_id` in this document and returns its registered mock computed overflow modes.
    pub fn computed_overflow_by_id(
        &self,
        element_id: &str,
    ) -> Option<crate::dom::element::ComputedOverflow> {
        MOCK_COMPUTED_OVERFLOW.with(|cell| cell.borrow().get(element_id).copied())
    }

    /// Registers a deterministic computed overflow value for `element_id` in host unit tests.
    pub fn set_computed_overflow(
        &self,
        element_id: &str,
        overflow: crate::dom::element::ComputedOverflow,
    ) {
        MOCK_COMPUTED_OVERFLOW.with(|cell| {
            cell.borrow_mut().insert(element_id.to_string(), overflow);
        });
    }

    /// Removes any registered mock computed overflow override for `element_id`.
    pub fn clear_computed_overflow(&self, element_id: &str) {
        MOCK_COMPUTED_OVERFLOW.with(|cell| {
            cell.borrow_mut().remove(element_id);
        });
    }

    /// Requests mock focus.
    pub fn set_focus(&self, element_id: &str) -> Result<(), crate::error::HostError> {
        self.set_focus_with_options(element_id, crate::dom::element::FocusOptions::default())
    }

    /// Requests mock focus with explicit focus options.
    pub fn set_focus_with_options(
        &self,
        element_id: &str,
        _options: crate::dom::element::FocusOptions,
    ) -> Result<(), crate::error::HostError> {
        Err(crate::error::HostError::ElementNotFound(
            element_id.to_string(),
        ))
    }

    /// Blurs any active element in mock backend.
    pub fn blur_active(&self) -> Result<(), crate::error::HostError> {
        Ok(())
    }

    /// Queries mock active element.
    pub fn is_element_active(&self, _element_id: &str) -> bool {
        false
    }

    /// Queries mock focus containment.
    pub fn is_focus_within(&self, _element_id: &str) -> bool {
        false
    }

    /// Queries mock `:focus-visible` state.
    pub fn is_element_focus_visible(&self, _element_id: &str) -> bool {
        false
    }

    /// Returns whether the mock document is currently marked hidden.
    pub fn is_document_hidden(&self) -> bool {
        MOCK_DOCUMENT_HIDDEN.with(|c| c.get())
    }

    /// Sets mock document visibility state and notifies registered visibility observers on transitions.
    pub fn set_document_hidden(&self, hidden: bool) {
        let prev = MOCK_DOCUMENT_HIDDEN.with(|c| c.replace(hidden));
        if prev == hidden {
            return;
        }
        let vis = if hidden {
            crate::dom::observer::DocumentVisibility::Hidden
        } else {
            crate::dom::observer::DocumentVisibility::Visible
        };
        let handles = MOCK_VISIBILITY_OBSERVERS.with(|cell| {
            let Ok(reg) = cell.try_borrow() else {
                return Vec::new();
            };
            reg.values().cloned().collect::<Vec<_>>()
        });
        for handle in handles {
            if let Ok(mut cb) = handle.try_borrow_mut() {
                cb(vis);
            }
        }
    }

    /// Returns `true` when the mock document currently has an active text selection.
    pub fn has_text_selection(&self) -> bool {
        false
    }

    /// Queries mock reference hidden.
    pub fn is_reference_hidden(&self, _anchor_ids: &[&str]) -> bool {
        false
    }

    /// Returns whether any CSS animations are currently active. Always false in mock backend.
    #[inline]
    pub fn is_animating(&self) -> bool {
        false
    }

    /// Synchronizes hosted observers. No-op in mock backend.
    #[inline]
    pub fn pump_hosted_observers(&self) {}

    #[inline]
    pub(crate) fn advance_observer_frame(&self) {}

    #[inline]
    pub(crate) fn has_pending_transition_work(&self) -> bool {
        false
    }

    /// Deterministically updates a mock image state and notifies active image watchers.
    pub fn set_image_load_status(&self, src: &str, status: crate::dom::observer::ImageLoadStatus) {
        let status = MOCK_IMAGE_STATES.with(|cell| {
            let mut states = cell.borrow_mut();
            match status {
                crate::dom::observer::ImageLoadStatus::Loading => {
                    states.remove(src);
                    status
                }
                terminal => {
                    states.insert(src.to_string(), terminal);
                    terminal
                }
            }
        });
        let callbacks = MOCK_IMAGE_OBSERVERS.with(|cell| {
            cell.borrow()
                .values()
                .filter(|entry| entry.src == src)
                .map(|entry| entry.callback.clone())
                .collect::<Vec<_>>()
        });
        for callback in callbacks {
            if let Ok(mut callback) = callback.try_borrow_mut() {
                callback(status);
            }
        }
    }

    /// Clears deterministic cached state for a mock image URL.
    pub fn clear_image_load_status(&self, src: &str) {
        MOCK_IMAGE_STATES.with(|cell| {
            cell.borrow_mut().remove(src);
        });
    }

    /// Returns the active observer counts for element scroll listeners.
    pub fn element_scroll_observer_count(&self, _element_id: Option<&str>) -> usize {
        0
    }

    /// Dispatches a window blur notification to all registered mock window blur observers.
    pub fn dispatch_window_blur(&self) {
        let handles = MOCK_WINDOW_BLUR_OBSERVERS.with(|cell| {
            let Ok(reg) = cell.try_borrow() else {
                return Vec::new();
            };
            reg.values().cloned().collect::<Vec<_>>()
        });
        for handle in handles {
            if let Ok(mut cb) = handle.try_borrow_mut() {
                cb();
            }
        }
    }

    /// Dispatches a window focus notification to all registered mock window focus observers.
    pub fn dispatch_window_focus(&self) {
        let handles = MOCK_WINDOW_FOCUS_OBSERVERS.with(|cell| {
            let Ok(reg) = cell.try_borrow() else {
                return Vec::new();
            };
            reg.values().cloned().collect::<Vec<_>>()
        });
        for handle in handles {
            if let Ok(mut cb) = handle.try_borrow_mut() {
                cb();
            }
        }
    }

    /// Dispatches a window resize notification to all registered mock window resize observers.
    pub fn dispatch_window_resize(&self) {
        let handles = MOCK_WINDOW_RESIZE_OBSERVERS.with(|cell| {
            let Ok(reg) = cell.try_borrow() else {
                return Vec::new();
            };
            reg.values().cloned().collect::<Vec<_>>()
        });
        for handle in handles {
            if let Ok(mut cb) = handle.try_borrow_mut() {
                cb();
            }
        }
    }

    /// Dispatches a non-passive `touchmove` event to document-capture (`None`) observers first
    /// in subscription order, then matching target-scoped observers without short-circuiting.
    ///
    /// Returns `true` when at least one observer requested cancellation and `event.cancelable` is `true`.
    pub fn dispatch_touch_move(
        &self,
        target_id: Option<&str>,
        event: crate::dom::observer::TouchMoveEvent,
    ) -> bool {
        let (doc_handles, target_handles) = MOCK_TOUCH_MOVE_OBSERVERS.with(|cell| {
            let Ok(reg) = cell.try_borrow() else {
                return (Vec::new(), Vec::new());
            };
            let mut doc_list = Vec::new();
            let mut target_list = Vec::new();
            for entry in reg.values() {
                match entry.target_id.as_deref() {
                    None => doc_list.push(entry.callback.clone()),
                    Some(id) if target_id == Some(id) => target_list.push(entry.callback.clone()),
                    Some(_) => {}
                }
            }
            (doc_list, target_list)
        });

        let mut any_prevented = false;
        for handle in doc_handles.into_iter().chain(target_handles) {
            if let Ok(mut cb) = handle.try_borrow_mut() {
                any_prevented |= cb(event);
            }
        }
        any_prevented && event.cancelable
    }

    /// Dispatches an animation completion signal for testing / host API parity.
    pub fn dispatch_animation_end(&self, _element_id: &str, _animation_name: &str) {}

    /// Dispatches an animation cancellation signal for testing / host API parity.
    pub fn dispatch_animation_cancel(&self, _element_id: &str, _animation_name: &str) {}

    /// Dispatches a transition completion signal for testing / host API parity.
    pub fn dispatch_transition_end(&self, _element_id: &str, _property_name: &str) {}

    /// Dispatches a transition cancellation signal for testing / host API parity.
    pub fn dispatch_transition_cancel(&self, _element_id: &str, _property_name: &str) {}

    /// Queries mock descendant order. Fails closed with Unsupported.
    pub fn query_descendant_order(
        &self,
        _root_id: &str,
        _candidate_ids: &[&str],
    ) -> Result<Vec<String>, crate::error::HostError> {
        Err(crate::error::HostError::Unsupported(
            "Mock DOM does not support query_descendant_order".into(),
        ))
    }

    /// Intentional no-op in mock backend.
    pub fn set_body_user_select_none(&self) {}

    /// Intentional no-op in mock backend.
    pub fn restore_body_user_select(&self) {}

    /// Intentional no-op in mock backend: portal tree structure is VDOM-owned outside browser DOM hosts.
    pub fn teleport_portal_to_host(&self, _element_id: &str, _host_id: Option<&str>) {}

    /// Intentional no-op in mock backend: portal tree structure is VDOM-owned outside browser DOM hosts.
    pub fn remove_portal_element_by_id(&self, _element_id: &str) {}

    /// Serializes form data entries in mock backend. Fails closed with Unsupported.
    pub fn collect_form_data(
        &self,
        _form_element_id: &str,
    ) -> Result<Vec<(String, String)>, crate::error::HostError> {
        Err(crate::error::HostError::Unsupported(
            "Mock DOM does not support collect_form_data".into(),
        ))
    }
}

pub(crate) fn observe_element_resize_with_box(
    _element_id: &str,
    _box_model: crate::dom::observer::ResizeObserverBox,
    _callback: Box<dyn FnMut(crate::dom::observer::ResizeEntry) + 'static>,
) -> crate::error::Result<crate::watcher_guard::WatcherGuard> {
    Ok(crate::watcher_guard::WatcherGuard::new(
        "mock_resize",
        0,
        None,
    ))
}

#[allow(dead_code)]
pub(crate) fn observe_element_resize(
    _element_id: &str,
    _callback: Box<dyn FnMut(crate::dom::observer::ResizeEntry) + 'static>,
) -> crate::error::Result<crate::watcher_guard::WatcherGuard> {
    Ok(crate::watcher_guard::WatcherGuard::new(
        "mock_resize",
        0,
        None,
    ))
}

pub(crate) fn observe_capture_events_with_mask(
    _mask: crate::dom::observer::CaptureEventMask,
    _callback: Box<dyn FnMut(crate::dom::observer::CaptureEvent) + 'static>,
) -> crate::error::Result<crate::watcher_guard::WatcherGuard> {
    Ok(crate::watcher_guard::WatcherGuard::new(
        "mock_capture",
        0,
        None,
    ))
}

pub(crate) fn observe_transition_lifecycle(
    _element_id: &str,
    _callback: Box<dyn FnMut(crate::dom::observer::TransitionLifecycleEvent) + 'static>,
) -> crate::error::Result<crate::watcher_guard::WatcherGuard> {
    Ok(crate::watcher_guard::WatcherGuard::new(
        "mock_transition",
        0,
        None,
    ))
}

pub(crate) fn observe_form_reset(
    _element_id: &str,
    _form_id: Option<&str>,
    _callback: Box<dyn FnMut() + 'static>,
) -> crate::error::Result<crate::watcher_guard::WatcherGuard> {
    Ok(crate::watcher_guard::WatcherGuard::new(
        "mock_form_reset",
        0,
        None,
    ))
}

pub(crate) fn observe_pointer_move(
    _callback: Box<dyn FnMut(f64, f64) + 'static>,
) -> crate::error::Result<crate::watcher_guard::WatcherGuard> {
    Ok(crate::watcher_guard::WatcherGuard::new(
        "mock_pointer_move",
        0,
        None,
    ))
}

pub(crate) fn observe_pointer_up(
    _callback: Box<dyn FnMut() + 'static>,
) -> crate::error::Result<crate::watcher_guard::WatcherGuard> {
    Ok(crate::watcher_guard::WatcherGuard::new(
        "mock_pointer_up",
        0,
        None,
    ))
}

pub(crate) fn observe_touch_move_non_passive(
    target_id: Option<&str>,
    callback: Box<dyn FnMut(crate::dom::observer::TouchMoveEvent) -> bool + 'static>,
) -> crate::error::Result<crate::watcher_guard::WatcherGuard> {
    let sub_id = crate::internal::next_subscription_id();
    MOCK_TOUCH_MOVE_OBSERVERS.with(|cell| {
        cell.borrow_mut().insert(
            sub_id,
            MockTouchMoveObserver {
                target_id: target_id.map(ToString::to_string),
                callback: std::rc::Rc::new(std::cell::RefCell::new(callback)),
            },
        );
    });
    Ok(crate::watcher_guard::WatcherGuard::with_cleanup(
        "mock_touch_move_non_passive_observer",
        sub_id,
        None,
        move || {
            MOCK_TOUCH_MOVE_OBSERVERS.with(|cell| {
                if let Ok(mut reg) = cell.try_borrow_mut() {
                    reg.remove(&sub_id);
                }
            });
        },
    ))
}

pub(crate) fn observe_window_blur(
    callback: Box<dyn FnMut() + 'static>,
) -> crate::error::Result<crate::watcher_guard::WatcherGuard> {
    let sub_id = crate::internal::next_subscription_id();
    MOCK_WINDOW_BLUR_OBSERVERS.with(|cell| {
        cell.borrow_mut()
            .insert(sub_id, std::rc::Rc::new(std::cell::RefCell::new(callback)));
    });
    Ok(crate::watcher_guard::WatcherGuard::with_cleanup(
        "mock_window_blur_observer",
        sub_id,
        None,
        move || {
            MOCK_WINDOW_BLUR_OBSERVERS.with(|cell| {
                if let Ok(mut reg) = cell.try_borrow_mut() {
                    reg.remove(&sub_id);
                }
            });
        },
    ))
}

pub(crate) fn observe_window_focus(
    callback: Box<dyn FnMut() + 'static>,
) -> crate::error::Result<crate::watcher_guard::WatcherGuard> {
    let sub_id = crate::internal::next_subscription_id();
    MOCK_WINDOW_FOCUS_OBSERVERS.with(|cell| {
        cell.borrow_mut()
            .insert(sub_id, std::rc::Rc::new(std::cell::RefCell::new(callback)));
    });
    Ok(crate::watcher_guard::WatcherGuard::with_cleanup(
        "mock_window_focus_observer",
        sub_id,
        None,
        move || {
            MOCK_WINDOW_FOCUS_OBSERVERS.with(|cell| {
                if let Ok(mut reg) = cell.try_borrow_mut() {
                    reg.remove(&sub_id);
                }
            });
        },
    ))
}

pub(crate) fn observe_window_resize(
    callback: Box<dyn FnMut() + 'static>,
) -> crate::error::Result<crate::watcher_guard::WatcherGuard> {
    let sub_id = crate::internal::next_subscription_id();
    MOCK_WINDOW_RESIZE_OBSERVERS.with(|cell| {
        cell.borrow_mut()
            .insert(sub_id, std::rc::Rc::new(std::cell::RefCell::new(callback)));
    });
    Ok(crate::watcher_guard::WatcherGuard::with_cleanup(
        "mock_window_resize_observer",
        sub_id,
        None,
        move || {
            MOCK_WINDOW_RESIZE_OBSERVERS.with(|cell| {
                if let Ok(mut reg) = cell.try_borrow_mut() {
                    reg.remove(&sub_id);
                }
            });
        },
    ))
}

pub(crate) fn observe_scroll(
    _callback: Box<dyn FnMut() + 'static>,
) -> crate::error::Result<crate::watcher_guard::WatcherGuard> {
    Ok(crate::watcher_guard::WatcherGuard::new(
        "mock_scroll",
        0,
        None,
    ))
}

pub(crate) fn observe_viewport_scroll(
    _callback: Box<dyn FnMut() + 'static>,
) -> crate::error::Result<crate::watcher_guard::WatcherGuard> {
    Ok(crate::watcher_guard::WatcherGuard::new("mock_viewport_scroll", 0, None))
}

pub(crate) fn observe_element_scroll(
    _element_id: &str,
    _callback: Box<dyn FnMut() + 'static>,
) -> crate::error::Result<crate::watcher_guard::WatcherGuard> {
    Ok(crate::watcher_guard::WatcherGuard::new(
        "mock_element_scroll",
        0,
        None,
    ))
}

std::thread_local! {
    static MOCK_COMPUTED_Z_INDEX: std::cell::RefCell<std::collections::HashMap<String, String>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
    static MOCK_COMPUTED_OVERFLOW: std::cell::RefCell<
        std::collections::HashMap<String, crate::dom::element::ComputedOverflow>,
    > = std::cell::RefCell::new(std::collections::HashMap::new());
    static MOCK_IMAGE_STATES: std::cell::RefCell<std::collections::HashMap<String, crate::dom::observer::ImageLoadStatus>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
    static MOCK_IMAGE_OBSERVERS: std::cell::RefCell<
        std::collections::BTreeMap<u64, MockImageObserver>,
    > = const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
    static MOCK_DOCUMENT_HIDDEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static MOCK_VISIBILITY_OBSERVERS: std::cell::RefCell<
        std::collections::BTreeMap<
            u64,
            std::rc::Rc<std::cell::RefCell<Box<dyn FnMut(crate::dom::observer::DocumentVisibility)>>>,
        >,
    > = const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
    static MOCK_WINDOW_BLUR_OBSERVERS: std::cell::RefCell<
        std::collections::BTreeMap<u64, std::rc::Rc<std::cell::RefCell<Box<dyn FnMut()>>>>,
    > = const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
    static MOCK_WINDOW_FOCUS_OBSERVERS: std::cell::RefCell<
        std::collections::BTreeMap<u64, std::rc::Rc<std::cell::RefCell<Box<dyn FnMut()>>>>,
    > = const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
    static MOCK_WINDOW_RESIZE_OBSERVERS: std::cell::RefCell<
        std::collections::BTreeMap<u64, std::rc::Rc<std::cell::RefCell<Box<dyn FnMut()>>>>,
    > = const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
    static MOCK_TOUCH_MOVE_OBSERVERS: std::cell::RefCell<
        std::collections::BTreeMap<u64, MockTouchMoveObserver>,
    > = const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
}

struct MockTouchMoveObserver {
    target_id: Option<String>,
    callback: std::rc::Rc<
        std::cell::RefCell<Box<dyn FnMut(crate::dom::observer::TouchMoveEvent) -> bool>>,
    >,
}

struct MockImageObserver {
    src: String,
    callback:
        std::rc::Rc<std::cell::RefCell<Box<dyn FnMut(crate::dom::observer::ImageLoadStatus)>>>,
}

pub(crate) fn watch_image_load(
    src: &str,
    _options: crate::dom::observer::ImageLoadOptions,
    mut callback: Box<dyn FnMut(crate::dom::observer::ImageLoadStatus) + 'static>,
) -> crate::error::Result<crate::watcher_guard::WatcherGuard> {
    let initial = MOCK_IMAGE_STATES
        .with(|cell| cell.borrow().get(src).copied())
        .unwrap_or(crate::dom::observer::ImageLoadStatus::Loading);
    callback(initial);

    let sub_id = crate::internal::next_subscription_id();
    MOCK_IMAGE_OBSERVERS.with(|cell| {
        cell.borrow_mut().insert(
            sub_id,
            MockImageObserver {
                src: src.to_string(),
                callback: std::rc::Rc::new(std::cell::RefCell::new(callback)),
            },
        );
    });
    Ok(crate::watcher_guard::WatcherGuard::with_cleanup(
        "mock_image_load_observer",
        sub_id,
        None,
        move || {
            MOCK_IMAGE_OBSERVERS.with(|cell| {
                cell.borrow_mut().remove(&sub_id);
            });
        },
    ))
}

pub(crate) fn observe_visibility_change(
    callback: Box<dyn FnMut(crate::dom::observer::DocumentVisibility) + 'static>,
) -> crate::error::Result<crate::watcher_guard::WatcherGuard> {
    let sub_id = crate::internal::next_subscription_id();
    MOCK_VISIBILITY_OBSERVERS.with(|cell| {
        cell.borrow_mut()
            .insert(sub_id, std::rc::Rc::new(std::cell::RefCell::new(callback)));
    });
    Ok(crate::watcher_guard::WatcherGuard::with_cleanup(
        "mock_visibility_observer",
        sub_id,
        None,
        move || {
            MOCK_VISIBILITY_OBSERVERS.with(|cell| {
                if let Ok(mut reg) = cell.try_borrow_mut() {
                    reg.remove(&sub_id);
                }
            });
        },
    ))
}
