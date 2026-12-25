use surface_material_html::{
    icon_button, ButtonAction, IconButtonOptions, IconSource, Node, Plain,
};
use surface_material_tokens::MaterialSymbol;

pub fn favorite_button() -> Node<Plain> {
    let options = IconButtonOptions::new(
        "favorite",
        "Favorite",
        IconSource::Symbol(MaterialSymbol::Favorite),
        ButtonAction::Script,
    );
    //@ options
    icon_button::<Plain>(options).expect("valid icon button")
}
