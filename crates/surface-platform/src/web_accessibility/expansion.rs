//! The expanded state and the popup of a node on the web.
//! Nothing here uses a browser type, so native tests can read each decision.

use surface::Node;

/// The value of `aria-expanded`.
pub(super) fn expanded(node: &Node) -> Option<bool> {
    node.expanded_state()
}

/// The value of `aria-haspopup`. `role` is the ARIA role of the node.
pub(super) fn popup(node: &Node, role: Option<&str>) -> Option<&'static str> {
    if role == Some("combobox") {
        Some("listbox")
    } else {
        node.has_menu_popup().then_some("menu")
    }
}
