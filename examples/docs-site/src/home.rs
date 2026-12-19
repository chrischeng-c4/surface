//! The canvas app of the home page: Filled, Tonal and Outlined.

use surface_app::{Application, View};
use surface_material::{ButtonAppearance, ButtonOptions, Theme};

use crate::scene::stage;

#[derive(Default)]
pub struct HomeApp;

#[derive(Clone)]
pub struct Pressed;

impl Application for HomeApp {
    type Message = Pressed;

    fn update(&mut self, _message: Pressed) {}

    fn view(&self) -> View<Pressed> {
        let theme = Theme::light();
        let buttons = [
            ("filled", "Filled", ButtonAppearance::Filled),
            ("tonal", "Tonal", ButtonAppearance::Tonal),
            ("outlined", "Outlined", ButtonAppearance::Outlined),
        ]
        .into_iter()
        .filter_map(|(id, label, appearance)| {
            let mut options = ButtonOptions::new(id, label, 140.);
            options.appearance = appearance;
            theme.button_with_options(options, Pressed)
        })
        .collect();
        stage(&theme, "Three buttons", true, buttons)
    }
}
