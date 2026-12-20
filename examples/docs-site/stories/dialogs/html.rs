use surface_material_html::{
    button, dialog, ButtonAction, ButtonAppearance, ButtonOptions, DialogOptions, Node, Plain,
    SubmitAction,
};

pub fn delete_dialog() -> Node<Plain> {
    let cancel = ButtonOptions::new(
        "delete-cancel",
        "Cancel",
        ButtonAction::Submit(SubmitAction::new()),
    )
    .appearance(ButtonAppearance::Text)
    .data("data-sm-dialog-close", "cancel");
    let cancel = button::<Plain>(cancel).expect("valid button");
    let confirm = ButtonOptions::new(
        "delete-confirm",
        "Delete",
        ButtonAction::Submit(SubmitAction::new()),
    )
    .appearance(ButtonAppearance::Text)
    .data("data-sm-dialog-close", "delete");
    let confirm = button::<Plain>(confirm).expect("valid button");
    let actions = vec![cancel, confirm];
    let options = DialogOptions::new("delete", "Delete item?");
    //@ options
    dialog::<Plain>(options.action(actions)).expect("valid dialog")
}
