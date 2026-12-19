//! The docs site can run one component demo without the gallery around it.

use surface::TextMeasurer;
use surface_app::Runtime;
use surface_material_gallery::ButtonDemoApp;

struct Fonts;

impl TextMeasurer for Fonts {
    fn measure(&mut self, text: &str, font: f32, width: Option<f32>) -> (f32, f32) {
        let natural = text.chars().count() as f32 * font;
        let limit = width.unwrap_or(natural).max(font);
        (natural.min(limit), font * 1.5)
    }
}

#[test]
fn the_button_demo_runs_alone() {
    let mut runtime = Runtime::new(ButtonDemoApp::default()).unwrap();
    runtime.render_extended(960., 1160., &mut Fonts).unwrap();
    assert!(runtime.dom().by_id("button-demo-command-filled").is_some());
    // No way back into a gallery that is not there.
    assert!(runtime.dom().by_id("button-demo-back").is_none());
    assert!(runtime.dom().by_id("rail-home").is_none());
    assert!(runtime.activate("button-demo-theme").unwrap());
}

#[test]
fn the_gallery_wasm_start_is_a_default_feature() {
    let manifest = include_str!("../Cargo.toml");
    assert!(manifest.contains("default = [\"web-start\"]"));
    let lib = include_str!("../src/lib.rs");
    assert!(lib.contains("cfg_attr(feature = \"web-start\", wasm_bindgen(start))"));
}
