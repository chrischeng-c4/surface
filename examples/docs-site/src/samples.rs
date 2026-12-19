//! One compiled function for each combination. The pages show the files of
//! these functions, and the previews call them.

use surface_app::View;
#[cfg(not(target_arch = "wasm32"))]
use surface_material_html::{Node, Plain};

use crate::controls::Controls;

pub fn html(_controls: Controls) -> &'static str {
    ""
}

#[cfg(not(target_arch = "wasm32"))]
pub fn html_node(_controls: Controls) -> Option<Node<Plain>> {
    None
}

pub fn canvas(_controls: Controls) -> &'static str {
    ""
}

pub fn canvas_view<M: Clone + 'static>(_controls: Controls, _message: M) -> Option<View<M>> {
    None
}
