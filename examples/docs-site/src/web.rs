//! wasm entry points that `assets/site.js` calls.

use std::{cell::RefCell, rc::Rc};

use surface_app::Runtime;
use surface_platform::{mount, HostConfig, HostError, MountedApp, WakeHandle};
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

use crate::{
    demos,
    fonts::FONTS,
    home::HomeApp,
    scene::{self, Page},
    template::Selection,
};

thread_local! {
    static APP: RefCell<Option<MountedApp>> = const { RefCell::new(None) };
    static WAKE: RefCell<Option<WakeHandle>> = const { RefCell::new(None) };
}

/// Mounts `app` and calls `on_start` once: with nothing after the first
/// frame, or with the error that stopped the start.
pub(crate) fn start(
    canvas: HtmlCanvasElement,
    app: Page,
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
    let config = FONTS
        .iter()
        .fold(config, |config, font| config.with_font(font.to_vec()));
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
    start(canvas, Page::new(HomeApp), on_start)
}

#[wasm_bindgen]
pub fn mount_story(
    family: &str,
    canvas: HtmlCanvasElement,
    on_start: js_sys::Function,
) -> Result<(), JsValue> {
    demos::mount(family, canvas, on_start)
}

/// The chosen value of each control of the story, then density and theme.
/// Returns the height that a canvas of this width needs.
#[wasm_bindgen]
pub fn set_story(family: &str, values: Vec<u32>, density: u32, dark: bool, width: f32) -> f32 {
    let values = values.into_iter().map(|value| value as usize).collect();
    let selection = Selection::new(values, (density as usize).min(3), dark);
    let Some(layout) = demos::layout(family, &selection, width) else {
        return 0.;
    };
    scene::set_selection(selection, layout.stacked);
    WAKE.with(|wake| {
        if let Some(wake) = wake.borrow().as_ref() {
            wake.wake();
        }
    });
    layout.height
}
