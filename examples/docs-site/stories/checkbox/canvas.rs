use surface_app::View;
use surface_material::{
    shape::LayoutDirection, CheckValue, CheckboxMotion, CheckboxOptions, Theme,
};

pub fn terms_checkbox<M>(
    value: CheckValue,
    motion: &CheckboxMotion,
    on_change: impl Fn(CheckValue) -> M,
) -> View<M> {
    let theme = Theme::light();
    let options = CheckboxOptions {
        id: "terms",
        label: "Accept terms",
        name: None,
        value,
        disabled: false,
        error: false,
        error_description: None,
        direction: LayoutDirection::LeftToRight,
        text_scale: 1.,
    };
    //@ options
    theme.checkbox_with_options(options, motion, on_change)
}
