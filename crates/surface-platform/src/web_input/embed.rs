//! Input rules for a canvas in a page that other code owns.
//!
//! winit can only block all browser defaults of its canvas or none. An
//! embedded canvas turns that off and blocks a default here, during the DOM
//! event, when Surface uses the input. The page keeps the rest.
use super::{dispatch, scroll_input, WebInput};
use crate::{
    embed_rules::{keeps_wheel, touch_action},
    key_route::{embedded_tab, TabStep},
    motion::Clock,
    web_dom,
};
use std::{cell::Cell, rc::Rc};
use surface_app::{Application, Event};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, EventTarget, KeyboardEvent, WheelEvent};
use winit::platform::web::WindowExtWebSys;

impl<A: Application> WebInput<A> {
    /// `accessibility` is the root of the app's accessibility elements.
    pub(crate) fn embed(&mut self, accessibility: &Element) -> Result<(), JsValue> {
        let Some(canvas) = self.window.canvas() else {
            return Ok(());
        };
        self.embedded = true;
        // The direction of a Tab press whose focus move the browser still has
        // to make. It tells a Tab into the canvas from any other focus.
        let entering = Rc::new(Cell::new(None::<bool>));
        let browser: EventTarget = web_sys::window().unwrap().unchecked_into();
        {
            let entering = entering.clone();
            self.listen_with_capture(browser.clone(), "keydown", true, move |event| {
                entering.set(
                    event
                        .dyn_ref::<KeyboardEvent>()
                        .and_then(plain_tab)
                        .filter(|_| !event.default_prevented()),
                );
            })?;
        }
        for name in ["keyup", "pointerdown"] {
            let entering = entering.clone();
            self.listen_with_capture(browser.clone(), name, true, move |_| entering.set(None))?;
        }
        {
            let (runtime, window) = (self.runtime.clone(), self.window.clone());
            let entering = entering.clone();
            self.listen(canvas.clone().unchecked_into(), "focus", move |_| {
                let Some(reverse) = entering.take() else {
                    return;
                };
                if runtime.borrow().focused().is_none() {
                    dispatch(&runtime, &window, Event::FocusNext { reverse });
                }
            })?;
        }
        // The browser focus of an app is on one of these.
        let [area, input] = self.textarea.elements();
        let targets: [EventTarget; 4] = [
            canvas.clone().unchecked_into(),
            area.unchecked_into(),
            input.unchecked_into(),
            accessibility.clone().unchecked_into(),
        ];
        for target in targets {
            let (runtime, window) = (self.runtime.clone(), self.window.clone());
            let composing = self.composing.clone();
            let entering = entering.clone();
            let canvas = canvas.clone();
            self.listen_with_capture(target, "keydown", true, move |event| {
                let Some(key) = event.dyn_ref::<KeyboardEvent>() else {
                    return;
                };
                let Some(reverse) = plain_tab(key).filter(|_| !composing.get()) else {
                    return;
                };
                event.stop_immediate_propagation();
                let step = embedded_tab(&mut runtime.borrow_mut(), reverse, key.repeat());
                entering.set(None);
                match step {
                    TabStep::Leave => {
                        dispatch(&runtime, &window, Event::Blur);
                        // The text input and the accessibility elements are at
                        // the end of the page. The browser continues from the
                        // element that has the focus now.
                        let _ = web_dom::focus(&canvas);
                        return;
                    }
                    TabStep::Move => {
                        dispatch(&runtime, &window, Event::FocusNext { reverse });
                    }
                    TabStep::Consumed => window.request_redraw(),
                    TabStep::Fail(error) => web_sys::console::error_1(&error.into()),
                }
                event.prevent_default();
            })?;
        }
        for name in ["keydown", "keyup"] {
            self.listen(canvas.clone().unchecked_into(), name, |event| {
                // Keep browser shortcuts. Other keys belong to the app, so
                // Space and the arrows do not scroll the page.
                if event
                    .dyn_ref::<KeyboardEvent>()
                    .is_some_and(|key| !browser_key(key))
                {
                    event.prevent_default();
                }
            })?;
        }
        // A press handles its focus and selection itself. The secondary
        // button belongs to the app.
        for name in ["pointerdown", "contextmenu"] {
            self.listen(canvas.clone().unchecked_into(), name, |event| {
                event.prevent_default();
            })?;
        }
        {
            let runtime = self.runtime.clone();
            self.listen(
                canvas.clone().unchecked_into(),
                "touchstart",
                move |event| {
                    // The pointerdown of this touch already reached the runtime.
                    if runtime.borrow().owns_touch() {
                        event.prevent_default();
                    }
                },
            )?;
        }
        let (runtime, window) = (self.runtime.clone(), self.window.clone());
        let clock = Clock::new();
        self.listen(canvas.unchecked_into(), "wheel", move |event| {
            let Some(wheel) = event.dyn_ref::<WheelEvent>() else {
                return;
            };
            let mut runtime = runtime.borrow_mut();
            let modal = runtime.has_open_modal();
            let mut used = false;
            // A wheel in pages has no input for the app.
            if let Some(input) = scroll_input(wheel) {
                if let Some(now) = clock.now_ms() {
                    runtime.set_time(now);
                }
                match runtime.dispatch_scroll_input(input) {
                    Ok(true) => window.request_redraw(),
                    Ok(false) => {}
                    Err(error) => web_sys::console::error_1(&error.to_string().into()),
                }
                used = runtime.scroll_input_used();
            }
            if keeps_wheel(used, modal, wheel.ctrl_key()) {
                event.prevent_default();
            }
        })
    }
}

impl<A: Application> WebInput<A> {
    /// While an embedded app has an open modal, a finger on the canvas does
    /// not pan the page. `touch-action` does that without a listener, and the
    /// browser reads it when the touch starts. So set it after each change of
    /// the app, not during the touch.
    pub(super) fn sync_touch_action(&self) {
        let (true, Some(canvas)) = (self.embedded, self.window.canvas()) else {
            return;
        };
        let open = self.runtime.borrow().has_open_modal();
        if open == self.modal_touch_action.borrow().is_some() {
            return;
        }
        if !open {
            self.restore_touch_action();
            return;
        }
        let style = canvas.style();
        let computed = web_sys::window()
            .and_then(|browser| browser.get_computed_style(&canvas).ok().flatten())
            .and_then(|computed| computed.get_property_value("touch-action").ok())
            .unwrap_or_default();
        let replaced = touch_action(open, &computed).and_then(|value| {
            let page = style.get_property_value("touch-action").unwrap_or_default();
            let priority = style.get_property_priority("touch-action");
            style.set_property("touch-action", value).ok()?;
            Some((page, priority))
        });
        // Also remember a canvas that keeps its own value, so that its
        // computed style is read once for each modal.
        *self.modal_touch_action.borrow_mut() = Some(replaced);
    }

    pub(super) fn restore_touch_action(&self) {
        let replaced = self.modal_touch_action.borrow_mut().take().flatten();
        if let (Some((page, priority)), Some(canvas)) = (replaced, self.window.canvas()) {
            // An empty value removes the property.
            let _ = canvas
                .style()
                .set_property_with_priority("touch-action", &page, &priority);
        }
    }
}

/// `Some(reverse)` for Tab and Shift+Tab.
fn plain_tab(key: &KeyboardEvent) -> Option<bool> {
    (key.key() == "Tab"
        && !key.ctrl_key()
        && !key.alt_key()
        && !key.meta_key()
        && !key.is_composing())
    .then(|| key.shift_key())
}

fn browser_key(key: &KeyboardEvent) -> bool {
    let name = key.key();
    let function = name
        .strip_prefix('F')
        .is_some_and(|number| number.parse::<u8>().is_ok());
    name == "Tab" || function || key.ctrl_key() || key.alt_key() || key.meta_key()
}
