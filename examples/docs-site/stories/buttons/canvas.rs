use surface_app::View;
use surface_material::{ButtonOptions, Theme};

pub fn save_button<M>(on_press: M) -> View<M> {
    let theme = Theme::light();
    let options = ButtonOptions::new("save", "Save", 240.);
    //@ options
    theme
        .button_with_options(options, on_press)
        .expect("valid button")
}
