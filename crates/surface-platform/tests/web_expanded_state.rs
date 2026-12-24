//! The decisions of the web adapter for the expanded state and the popup.
//! These tests read the values that the adapter gets to write. They run
//! natively. No browser runs, so they do not show the attributes of a real
//! element or what a screen reader says.
#[path = "../src/web_accessibility/expansion.rs"]
mod expansion;

use surface::{Node, Role};

/// `aria-expanded` and `aria-haspopup`.
fn attributes(node: &Node, role: &str) -> (Option<bool>, Option<&'static str>) {
    (
        expansion::expanded(node),
        expansion::popup(node, Some(role)),
    )
}

#[test]
fn a_menu_item_that_folds_has_an_expanded_state_and_no_popup() {
    for open in [false, true] {
        let fold = Node::new(Role::MenuItem, "Quiet, 44 tabs").disclosure_expanded(open);
        assert_eq!(attributes(&fold, "menuitem"), (Some(open), None));
    }
}

#[test]
fn a_disclosure_a_menu_trigger_and_a_submenu_keep_their_attributes() {
    for open in [false, true] {
        let button = Node::new(Role::Button, "Commands");
        assert_eq!(
            attributes(&button.clone().disclosure_expanded(open), "button"),
            (Some(open), None)
        );
        let trigger = button.menu_expanded(open);
        assert_eq!(attributes(&trigger, "button"), (Some(open), Some("menu")));
        assert_eq!(
            attributes(&trigger, "combobox"),
            (Some(open), Some("listbox"))
        );
        let submenu = Node::new(Role::MenuItem, "Export").submenu_expanded(open);
        assert_eq!(attributes(&submenu, "menuitem"), (Some(open), Some("menu")));
    }
    let plain = Node::new(Role::MenuItem, "Copy");
    assert_eq!(attributes(&plain, "menuitem"), (None, None));
}
