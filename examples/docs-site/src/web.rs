//! wasm entry points that `assets/site.js` calls.

use std::{cell::RefCell, rc::Rc};

use surface_app::{Application, Runtime};
use surface_platform::{mount, HostConfig, HostError, MountedApp, WakeHandle};
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

use crate::{
    controls::Controls,
    preview::{self, HomeApp, PreviewApp},
};

thread_local! {
    static APP: RefCell<Option<MountedApp>> = const { RefCell::new(None) };
    static WAKE: RefCell<Option<WakeHandle>> = const { RefCell::new(None) };
}

/// Mounts `app` and calls `on_start` once: with nothing after the first
/// frame, or with the error that stopped the start.
fn start<A: Application>(
    canvas: HtmlCanvasElement,
    app: A,
    on_start: js_sys::Function,
) -> Result<(), JsValue> {
    console_error_panic_hook::set_once();
    let config = HostConfig::new(Default::default())
        .with_canvas(canvas)
        .without_status()
        .with_on_start(move |result| {
            let error = match result {
                Ok(()) => JsValue::NULL,
                Err(error) => JsValue::from_str(&error.to_string()),
            };
            let _ = on_start.call1(&JsValue::NULL, &error);
        });
    let mounted = mount(config, |wake| {
        WAKE.with(|slot| *slot.borrow_mut() = Some(wake));
        let runtime = Runtime::new(app).map_err(|e| HostError::new(e.to_string()))?;
        Ok(Rc::new(RefCell::new(runtime)))
    })
    .map_err(|e| JsValue::from_str(&e.to_string()))?;
    APP.with(|slot| *slot.borrow_mut() = Some(mounted));
    Ok(())
}

#[wasm_bindgen]
pub fn mount_home(canvas: HtmlCanvasElement, on_start: js_sys::Function) -> Result<(), JsValue> {
    start(canvas, HomeApp, on_start)
}

#[wasm_bindgen]
pub fn mount_button(canvas: HtmlCanvasElement, on_start: js_sys::Function) -> Result<(), JsValue> {
    start(canvas, PreviewApp::default(), on_start)
}

/// Indexes into the tables of `controls`, and the two switches. Returns the
/// height that a canvas of this width needs.
#[wasm_bindgen]
pub fn set_button(
    variant: usize,
    size: usize,
    shape: usize,
    density: usize,
    dark: bool,
    disabled: bool,
    width: f32,
) -> f32 {
    let controls = Controls {
        variant: variant.min(4),
        size: size.min(4),
        shape: shape.min(1),
        density: density.min(3),
        dark,
        disabled,
    };
    let layout = preview::layout(controls, width);
    preview::set_controls(controls, layout.stacked);
    WAKE.with(|wake| {
        if let Some(wake) = wake.borrow().as_ref() {
            wake.wake();
        }
    });
    layout.height
}
