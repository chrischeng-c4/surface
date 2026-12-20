use surface_material_html::{
    button, menu, ButtonAction, ButtonOptions, MenuEntry, MenuItem, MenuItemAction, MenuOptions,
    Node, Plain, SubmitAction,
};

pub fn actions_menu() -> Node<Plain> {
    let trigger = ButtonOptions::new(
        "actions-trigger",
        "Actions",
        ButtonAction::Submit(SubmitAction::new()),
    );
    let trigger = button::<Plain>(trigger).expect("valid button");
    let options = MenuOptions::new("actions", vec![trigger]).label("Actions");
    let edit = MenuItem::new("Edit", MenuItemAction::Submit(SubmitAction::new()));
    let duplicate = MenuItem::new("Duplicate", MenuItemAction::Submit(SubmitAction::new()));
    let delete = MenuItem::new("Delete", MenuItemAction::Submit(SubmitAction::new()));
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
