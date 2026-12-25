use surface::{Node, Role, Style};
use surface_app::View;
use surface_material::{
    shape::LayoutDirection, ChoiceState, RadioGroupLayout, RadioGroupOptions, RadioMotion,
    RadioOptions, Theme,
};

pub fn delivery_radios<M>(
    selected: Option<&str>,
    motions: &[RadioMotion; 3],
    on_select: impl Fn(&'static str) -> M,
) -> View<M> {
    let theme = Theme::light();
    let standard = RadioOptions {
        id: "delivery-standard",
        label: "Standard",
        name: None,
        state: ChoiceState {
            selected: selected == Some("standard"),
            disabled: false,
        },
        direction: LayoutDirection::LeftToRight,
        text_scale: 1.,
    };
    let express = RadioOptions {
        id: "delivery-express",
        label: "Express",
        name: None,
        state: ChoiceState {
            selected: selected == Some("express"),
            disabled: false,
        },
        direction: LayoutDirection::LeftToRight,
        text_scale: 1.,
    };
    let pickup = RadioOptions {
        id: "delivery-pickup",
        label: "Store pickup",
        name: None,
        state: ChoiceState {
            selected: selected == Some("pickup"),
            disabled: false,
        },
        direction: LayoutDirection::LeftToRight,
        text_scale: 1.,
    };
    let options = RadioGroupOptions {
        id: "delivery",
        name: "Delivery",
        direction: LayoutDirection::LeftToRight,
        layout: RadioGroupLayout::Vertical,
    };
    //@ options
    let group = theme.radio_group_with_options(
        options,
        [
            theme.radio_with_options(standard, &motions[0], on_select("standard")),
            theme.radio_with_options(express, &motions[1], on_select("express")),
            theme.radio_with_options(pickup, &motions[2], on_select("pickup")),
        ],
    );
    // The group has an accessible name only, so the heading is drawn here.
    let heading = Node::new(Role::Text, "Delivery")
        .text("Delivery")
        .styled(Style::column().foreground(theme.colors.on_surface));
    let column =
        Node::new(Role::Group, "Delivery options").styled(Style::column().gap(4.).shrink(0.));
    View::new(column).children([View::new(heading), group])
}
