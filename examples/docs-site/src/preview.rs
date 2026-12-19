//! The canvas app of the Button page: the generated sample on a themed page.

use surface_app::{Application, View};

use crate::controls::Controls;

#[derive(Default)]
pub struct PreviewApp {
    pub controls: Controls,
}

#[derive(Clone)]
pub struct Pressed;

impl Application for PreviewApp {
    type Message = Pressed;

    fn update(&mut self, _message: Pressed) {}

    fn view(&self) -> View<Pressed> {
        surface_material::Theme::light().page([])
    }
}
