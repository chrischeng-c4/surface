use surface_material_html::ButtonAction;
use surface_material_html::{button, card, ButtonOptions, CardContent, CardOptions, Node, Plain};

#[allow(dead_code)]
fn share_button() -> Node<Plain> {
    let options = ButtonOptions::new("trip-share", "Share", ButtonAction::Script);
    button::<Plain>(options).expect("valid button")
}

pub fn trip_card() -> Node<Plain> {
    let options = CardOptions::<Plain>::new("trip");
    let content = CardContent::<Plain>::new()
        .title("Two days in Tainan")
        .subtitle("12 to 13 March");
    //@ options
    card::<Plain>(options, content).expect("valid card")
}
