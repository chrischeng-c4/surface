use surface_app::View;
use surface_material::{
    shape::LayoutDirection, OutlinedTextFieldOptions, TextFieldEditability, Theme,
};

pub fn email_field<M: 'static>(value: &str, on_input: impl Fn(String) -> M + 'static) -> View<M> {
    let theme = Theme::light();
    let options = OutlinedTextFieldOptions {
        id: "email",
        label: "Email",
        value,
        placeholder: None,
        supporting_text: None,
        error: None,
        editability: TextFieldEditability::Editable,
        direction: LayoutDirection::LeftToRight,
        text_scale: 1.,
    };
    //@ options
    //@ call
    theme
        .outlined_text_field(options, on_input)
        .expect("valid text field")
}
