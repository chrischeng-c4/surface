//! The canvas apps of the site: the generated Button sample on a themed
//! page, and the three buttons of the home page.

use std::cell::RefCell;

use surface::{Align, Length, Node, Role, Style};
use surface_app::{Application, View};
use surface_material::{ButtonAppearance, ButtonOptions, Theme};
use surface_material_tokens::components::button as tokens;

use crate::{
    controls::{Controls, DENSITIES, SHAPES, SIZES, VARIANTS},
    samples,
};

thread_local! {
    /// Controls set from outside the app, taken on the next wake.
    static NEXT: RefCell<Option<(Controls, bool)>> = const { RefCell::new(None) };
}

/// Hands new controls to the preview. Wake the host after this.
pub fn set_controls(controls: Controls, stacked: bool) {
    NEXT.with(|next| *next.borrow_mut() = Some((controls, stacked)));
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

/// Label width of "Save" at each size, in dp, as the boards measure it.
const LABEL: [f32; 5] = [32.2, 32.2, 36.3, 50.8, 67.9];
/// Padding of the canvas, and the gap between its parts.
const GAP: f32 = 16.;
/// Height of the "Enabled" and "Disabled" captions.
const CAPTION: f32 = 20.;

/// The canvas is as high as its content, so it follows the size control.
pub fn layout(controls: Controls, width: f32) -> Layout {
    let tokens = [
        tokens::EXTRA_SMALL,
        tokens::SMALL,
        tokens::MEDIUM,
        tokens::LARGE,
        tokens::EXTRA_LARGE,
    ][controls.size];
    // Density takes 4 dp a step. The layout keeps at least the hit target.
    let button = (tokens.min_height - 4. * controls.density as f32).max(48.);
    let wide = LABEL[controls.size] + 2. * (tokens.side_padding + tokens.border_width);
    // Room to spare, because the estimate is not the font of the host.
    let stacked = width < 2. * wide + 3. * GAP;
    let fixed = CAPTION + button;
    let row = if stacked { 2. * fixed + GAP } else { fixed };
    Layout {
        height: GAP + button + GAP + 1. + GAP + row + GAP,
        stacked,
    }
}

/// The live button's sample with another ID, and no input.
fn fixed(theme: &Theme, controls: Controls, disabled: bool) -> View<Pressed> {
    let (id, caption) = if disabled {
        ("state-disabled", "Disabled")
    } else {
        ("state-enabled", "Enabled")
    };
    let mut options = ButtonOptions::new(id, "Save", 240.);
    options.appearance = VARIANTS[controls.variant].0;
    options.size = SIZES[controls.size].0;
    options.shape = SHAPES[controls.shape].0;
    options.disabled = disabled;
    let caption = Node::new(Role::Text, caption)
        .text(caption)
        .styled(Style::column().foreground(theme.colors.on_surface_variant));
    View::new(
        Node::new(Role::Group, "State")
            .styled(Style::column().align(Align::Center).gap(4.).shrink(0.)),
    )
    .children(
        std::iter::once(View::new(caption)).chain(
            theme
                .with_density(DENSITIES[controls.density].0)
                .button_with_options(options, Pressed)
                .map(|button| button.without_interaction(None)),
        ),
    )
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
                .gap(GAP)
                .wrap(row)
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
        if let Some((controls, stacked)) = NEXT.with(|next| next.borrow_mut().take()) {
            (self.controls, self.stacked) = (controls, stacked);
        }
    }

    fn view(&self) -> View<Pressed> {
        let theme = theme(self.controls.dark);
        let line = Node::new(Role::Group, "Divider").styled(
            Style::row()
                .width(Length::Percent(0.9))
                .height(Length::Px(1.))
                .shrink(0.)
                .background(theme.colors.outline_variant),
        );
        let row = if self.stacked {
            Style::column()
        } else {
            Style::row()
        };
        let row = Node::new(Role::Group, "Fixed states")
            .styled(row.align(Align::Center).gap(GAP).shrink(0.));
        stage(
            &theme,
            "Button preview",
            false,
            vec![
                samples::canvas_view(self.controls, Pressed),
                View::new(line),
                View::new(row)
                    .children([false, true].map(|disabled| fixed(&theme, self.controls, disabled))),
            ],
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
