use surface_material_html::{
    button, menu, ButtonAction, ButtonOptions, MenuEntry, MenuItem, MenuItemAction, MenuOptions,
    Node, Plain,
};

pub fn actions_menu() -> Node<Plain> {
    let trigger = ButtonOptions::new("actions-trigger", "Actions", ButtonAction::Script);
    let trigger = button::<Plain>(trigger).expect("valid button");
    let options = MenuOptions::new("actions", vec![trigger]).label("Actions");
    let edit = MenuItem::new("Edit", MenuItemAction::Script);
    let duplicate = MenuItem::new("Duplicate", MenuItemAction::Script);
    let delete = MenuItem::new("Delete", MenuItemAction::Script);
    let divider: Option<MenuEntry<Plain>> = None;
    //@ options
    let entries = [
        Some(MenuEntry::Item(edit)),
        Some(MenuEntry::Item(duplicate)),
        divider,
        Some(MenuEntry::Item(delete)),
    ];
    menu::<Plain>(options.entries(entries.into_iter().flatten())).expect("valid menu")
}
