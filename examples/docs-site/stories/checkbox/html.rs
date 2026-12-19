use surface_material_html::{checkbox, CheckboxOptions, Node, Plain};

pub fn terms_checkbox() -> Node<Plain> {
    let options = CheckboxOptions::new("terms", "terms", "Accept terms");
    //@ options
    checkbox::<Plain>(options).expect("valid checkbox")
}
