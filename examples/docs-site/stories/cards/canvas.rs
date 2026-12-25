use surface_app::View;
use surface_material::{
    shape::LayoutDirection, ButtonOptions, CardContent, CardInteraction, CardKind,
    MaterialCardOptions, Theme,
};

#[allow(dead_code)]
fn share_button<M>(theme: &Theme, on_press: M) -> View<M> {
    let options = ButtonOptions::new("trip-share", "Share", 96.);
    theme
        .button_with_options(options, on_press)
        .expect("valid button")
}

#[allow(unused_variables)]
pub fn trip_card<M>(selected: bool, on_press: M) -> View<M> {
    let theme = Theme::light();
    let options = MaterialCardOptions {
        id: "trip",
        name: "Two days in Tainan",
        kind: CardKind::Outlined,
        direction: LayoutDirection::LeftToRight,
        disabled: false,
        interaction: CardInteraction::Rest,
        restore_focus_to: None,
    };
    let content = CardContent {
        title: Some("Two days in Tainan"),
        subtitle: Some("12 to 13 March"),
        supporting: None,
        media: None,
        body: None,
    };
    //@ options
    //@ call
    theme.material_card(options, content, [])
}
