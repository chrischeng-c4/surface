//! The canvas apps of the site: the generated Button sample on a themed
//! page, and the three buttons of the home page.

use std::cell::RefCell;

use surface::{Align, Length, Node, Role, Style};
use surface_app::{Application, View};
use surface_material::{ButtonAppearance, ButtonOptions, Theme};

use crate::{controls::Controls, samples};

thread_local! {
    /// Controls set from outside the app, taken on the next wake.
    static NEXT: RefCell<Option<Controls>> = const { RefCell::new(None) };
}

/// Hands new controls to the preview. Wake the host after this.
pub fn set_controls(controls: Controls) {
    NEXT.with(|next| *next.borrow_mut() = Some(controls));
}

#[derive(Default)]
pub struct PreviewApp {
    pub controls: Controls,
    /// The two fixed buttons are one above the other.
    pub stacked: bool,
}

/// How the canvas preview lays out in a canvas of one width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub height: f32,
    pub stacked: bool,
}

pub fn layout(_controls: Controls, _width: f32) -> Layout {
    Layout {
        height: 0.,
        stacked: false,
    }
}

#[derive(Clone)]
pub struct Pressed;

fn theme(dark: bool) -> Theme {
    if dark {
        Theme::dark()
    } else {
        Theme::light()
    }
}

/// A full-size surface with its content in the middle.
fn stage<M>(theme: &Theme, name: &str, row: bool, children: Vec<View<M>>) -> View<M> {
    let style = if row { Style::row() } else { Style::column() };
    View::new(
        Node::new(Role::Window, name).id("stage").styled(
            style
                .width(Length::Percent(1.))
                .height(Length::Percent(1.))
                .align(Align::Center)
                .justify(Align::Center)
                .gap(12.)
                .wrap(true)
                .background(theme.colors.surface)
                .foreground(theme.colors.on_surface),
        ),
    )
    .children(children)
}

impl Application for PreviewApp {
    type Message = Pressed;

    fn update(&mut self, _message: Pressed) {}

    fn wake(&mut self) {
        if let Some(controls) = NEXT.with(|next| next.borrow_mut().take()) {
            self.controls = controls;
        }
    }

    fn view(&self) -> View<Pressed> {
        stage(
            &theme(self.controls.dark),
            "Button preview",
            false,
            vec![samples::canvas_view(self.controls, Pressed)],
        )
    }
}

/// Filled, Tonal and Outlined, as on the home page.
#[derive(Default)]
pub struct HomeApp;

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
