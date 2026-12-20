use surface_app::View;
use surface_material::{
    shape::LayoutDirection, ChoiceState, SwitchIcons, SwitchMotion, SwitchOptions, Theme,
};

pub fn wifi_switch<M>(
    selected: bool,
    motion: &SwitchMotion,
    on_change: impl Fn(bool) -> M,
) -> View<M> {
    let theme = Theme::light();
    let options = SwitchOptions {
        id: "wifi",
        label: "Wi-Fi",
        name: None,
        state: ChoiceState {
            selected,
            disabled: false,
        },
        icons: SwitchIcons::None,
        direction: LayoutDirection::LeftToRight,
        text_scale: 1.,
    };
    //@ options
    theme.switch_with_options(options, motion, on_change)
}
