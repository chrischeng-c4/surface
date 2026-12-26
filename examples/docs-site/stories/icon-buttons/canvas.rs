use surface_app::View;
use surface_material::{
    IconButtonKind, IconButtonOptions, IconButtonShape, IconButtonSize, IconButtonWidth,
    MaterialIcon, MaterialSymbol, Theme,
};

pub fn favorite_button<M>(selected: bool, on_press: impl FnOnce(bool) -> M) -> View<M> {
    let theme = Theme::light();
    let icon = MaterialIcon::Command(MaterialSymbol::Favorite.icon());
    let options = IconButtonOptions {
        id: "favorite",
        name: "Favorite",
        description: None,
        kind: IconButtonKind::Standard,
        size: IconButtonSize::Small,
        width: IconButtonWidth::Default,
        shape: IconButtonShape::Round,
        disabled: false,
    };
    //@ options
    theme
        .icon_button_with_options(options, icon, on_press(!selected))
        .expect("valid icon button")
}
