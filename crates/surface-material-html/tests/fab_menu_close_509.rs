//! The name of the button of a FAB menu (issue 509, item 12): it is the name of
//! the menu, open or closed. `aria-expanded` says which. `close_label` stays in
//! the builder and in its data attribute.

use surface_material_html::{
    fab_menu, render_node, ButtonAction, FabMenuItem, FabMenuOptions, Plain,
};
use surface_material_tokens::MaterialSymbol;

/// The opening tag of the toggle.
fn toggle(open: bool) -> String {
    let node = fab_menu(
        FabMenuOptions::<Plain>::new("fm", "Create", MaterialSymbol::Add)
            .close_label("Dismiss")
            .entry(FabMenuItem::new(
                "Copy",
                MaterialSymbol::Add,
                ButtonAction::Script,
            ))
            .open(open),
    )
    .expect("a FAB menu");
    render_node(&node)
        .split('<')
        .find(|part| part.contains("data-sm-fab-toggle"))
        .expect("a toggle")
        .to_owned()
}

#[test]
fn the_button_keeps_the_name_of_the_menu_while_it_is_open() {
    for open in [false, true] {
        let tag = toggle(open);
        assert!(tag.contains(r#"aria-label="Create""#), "{tag}");
        assert!(tag.contains(&format!(r#"aria-expanded="{open}""#)), "{tag}");
        assert!(tag.contains(r#"data-sm-close-label="Dismiss""#), "{tag}");
    }
}
