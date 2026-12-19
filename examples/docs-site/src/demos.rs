//! The demos: what each story folder adds in `preview.rs`. A new story is
//! added here and in `stories/mod.rs`.

use crate::scene::Layout;
use crate::template::Selection;

#[path = "../stories/buttons/preview.rs"]
pub mod buttons;
#[path = "../stories/checkbox/preview.rs"]
pub mod checkbox;

// The base files, compiled and formatted as written. The pages show the
// copies that the build script makes of them.
#[allow(dead_code)]
#[path = "../stories/buttons/canvas.rs"]
mod buttons_canvas;
#[cfg(not(target_arch = "wasm32"))]
#[allow(dead_code)]
#[path = "../stories/buttons/html.rs"]
mod buttons_html;
#[allow(dead_code)]
#[path = "../stories/checkbox/canvas.rs"]
mod checkbox_canvas;
#[cfg(not(target_arch = "wasm32"))]
#[allow(dead_code)]
#[path = "../stories/checkbox/html.rs"]
mod checkbox_html;

#[cfg(not(target_arch = "wasm32"))]
macro_rules! demo {
    ($family:ident) => {
        crate::template::Demo {
            story: &crate::stories::$family::STORY,
            meta: &$family::code::META,
            text: &$family::TEXT,
            html: &$family::code::HTML,
            canvas: &$family::code::CANVAS,
            node: Some($family::code::node),
        }
    };
}

#[cfg(not(target_arch = "wasm32"))]
pub static DEMOS: [crate::template::Demo; 2] = [demo!(buttons), demo!(checkbox)];

/// The canvas height of one family at one width.
pub fn layout(family: &str, selection: &Selection, width: f32) -> Option<Layout> {
    match family {
        "buttons" => Some(buttons::layout(selection, width)),
        "checkbox" => Some(checkbox::layout(selection, width)),
        _ => None,
    }
}

#[cfg(target_arch = "wasm32")]
pub fn mount(
    family: &str,
    canvas: web_sys::HtmlCanvasElement,
    on_start: js_sys::Function,
) -> Result<(), wasm_bindgen::JsValue> {
    use crate::scene::StoryApp;
    match family {
        "buttons" => crate::web::start(
            canvas,
            StoryApp::<buttons::ButtonScene>::default(),
            on_start,
        ),
        "checkbox" => crate::web::start(
            canvas,
            StoryApp::<checkbox::CheckboxScene>::default(),
            on_start,
        ),
        _ => Err(wasm_bindgen::JsValue::from_str("no demo")),
    }
}
