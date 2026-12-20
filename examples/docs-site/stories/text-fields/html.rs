use surface_material_html::{text_field, Node, Plain, TextFieldKind, TextFieldOptions};

pub fn email_field() -> Node<Plain> {
    let options = TextFieldOptions::new("email", "email", "Email").kind(TextFieldKind::Email);
    //@ options
    text_field::<Plain>(options).expect("valid text field")
}
