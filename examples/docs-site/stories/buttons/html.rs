use surface_material_html::{button, ButtonAction, ButtonOptions, Node, Plain, SubmitAction};

pub fn save_button() -> Node<Plain> {
    let options = ButtonOptions::new("save", "Save", ButtonAction::Submit(SubmitAction::new()));
    //@ options
    button::<Plain>(options).expect("valid button")
}
