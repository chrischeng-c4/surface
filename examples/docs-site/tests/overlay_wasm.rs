//! A `preview.rs` is compiled for the browser too, so it sets an overlay with
//! no `cfg` gate. Run with
//! `cargo check --target wasm32-unknown-unknown --test overlay_wasm`.

use surface_docs_site::template::{Overlay, PageText, Selection};
use surface_material_html::{Element, Node, Plain};

fn node(_: usize) -> Node<Plain> {
    Element::new("dialog").into_node()
}

fn trigger(_: &Selection) -> Node<Plain> {
    Element::new("button").into_node()
}

pub static TEXT: PageText = PageText {
    overlay: Some(Overlay {
        open: node,
        trigger: Some(trigger),
        trigger_note: "",
    }),
    ..PageText::new("Demo")
};

#[test]
fn an_overlay_is_part_of_a_page() {
    assert!(TEXT.overlay.is_some());
}
