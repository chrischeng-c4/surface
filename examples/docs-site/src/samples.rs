//! One compiled function for each combination. `build.rs` writes a file for
//! each one. The pages show the text of these files, and the previews call
//! the functions in them.

use surface_app::View;
#[cfg(not(target_arch = "wasm32"))]
use surface_material_html::{Node, Plain};

use crate::controls::Controls;

mod generated {
    include!(concat!(env!("OUT_DIR"), "/samples.rs"));
}

/// Position of a combination without the theme.
fn html_index(c: Controls) -> usize {
    (((c.variant * 5 + c.size) * 2 + c.shape) * 4 + c.density) * 2 + usize::from(c.disabled)
}

fn canvas_index(c: Controls) -> usize {
    ((((c.variant * 5 + c.size) * 2 + c.shape) * 4 + c.density) * 2 + usize::from(c.dark)) * 2
        + usize::from(c.disabled)
}

/// The HTML sample file. The theme is CSS, so it is not part of the code.
pub fn html(controls: Controls) -> &'static str {
    generated::HTML[html_index(controls)]
}

#[cfg(not(target_arch = "wasm32"))]
pub fn html_node(controls: Controls) -> Option<Node<Plain>> {
    Some(generated::HTML_NODES[html_index(controls)]())
}

/// The canvas sample file.
pub fn canvas(controls: Controls) -> &'static str {
    generated::CANVAS[canvas_index(controls)]
}

pub fn canvas_view<M>(controls: Controls, on_press: M) -> View<M> {
    generated::canvas_call(canvas_index(controls), on_press)
}
