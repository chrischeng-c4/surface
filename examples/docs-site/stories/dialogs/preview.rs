//! What only the site needs for the Dialogs page: the canvas state, the
//! notes, the HTML trigger and the size table. The page does not show this file.

use surface::{Align, Node, Role, Style};
use surface_app::View;
use surface_material::ButtonOptions;
use surface_material_html::{
    button, ButtonAction, ButtonOptions as HtmlButtonOptions, Node as HtmlNode, Plain,
};
use surface_material_tokens::components::dialog as tokens;

use crate::scene::{self, Layout, Scene};
use crate::story::Story;
use crate::template::{Facts, Overlay, PageText, Selection, Sizes};

pub mod code {
    include!(concat!(env!("OUT_DIR"), "/dialogs.rs"));
}

const PAGE: &Story = &crate::stories::dialogs::STORY;
const TRIGGER: &str = "delete-trigger";
/// The canvas keeps this height, so that the dialog has room in its pane.
const PANE: f32 = 420.;

pub fn layout(_selection: &Selection, _width: f32) -> Layout {
    Layout {
        height: PANE,
        stacked: false,
    }
}

#[derive(Clone)]
pub enum Message {
    Open,
    Close,
}

/// The application keeps the open state of the dialog and the size of the
/// canvas.
pub struct DialogsScene {
    open: bool,
    size: (f32, f32),
    selection: Option<Selection>,
}

impl Default for DialogsScene {
    fn default() -> Self {
        Self {
            open: false,
            size: (360., PANE),
            selection: None,
        }
    }
}

impl Scene for DialogsScene {
    type Message = scene::Message;
    const STORY: &'static Story = &crate::stories::dialogs::STORY;

    fn select(&mut self, selection: &Selection) {
        // A change of a control closes the dialog. A new size does not.
        if self.selection.as_ref() != Some(selection) {
            self.open = false;
            self.selection = Some(selection.clone());
        }
    }

    fn update(&mut self, message: scene::Message) {
        self.open = matches!(message.get(), Some(Message::Open));
    }

    fn resize(&mut self, width: f32, height: f32) -> bool {
        let changed = self.size != (width, height);
        self.size = (width, height);
        changed
    }

    fn live(&self, selection: &Selection) -> View<scene::Message> {
        let trigger = scene::theme(selection)
            .button_with_options(
                ButtonOptions::new(TRIGGER, "Delete item", 128.),
                scene::Message::new(Message::Open),
            )
            .expect("valid button");
        let dialog = self
            .open
            .then(|| {
                code::canvas(
                    selection.canvas_index(Self::STORY),
                    self.size,
                    scene::Message::new(Message::Close),
                    scene::Message::new(Message::Close),
                    scene::Message::new(Message::Close),
                )
            })
            .flatten();
        let column = Node::new(Role::Group, "Dialog")
            .styled(Style::column().align(Align::Center).shrink(0.));
        View::new(column).children([trigger].into_iter().chain(dialog))
    }

    fn fixed(&self, _: &Selection, _: &str, _: bool) -> Option<View<scene::Message>> {
        None
    }
}

/// The button in front of the HTML dialog, which opens it.
fn trigger(_: &Selection) -> HtmlNode<Plain> {
    let options = HtmlButtonOptions::new(TRIGGER, "Delete item", ButtonAction::Script)
        .data("data-sm-dialog-open", "delete");
    button::<Plain>(options).expect("valid button")
}

fn sizes() -> Sizes {
    Sizes::fixed(
        "Dialog sizes",
        "Fixed sizes. The title uses Headline Small.",
        "crates/surface-material-tokens/src/components/containment.rs",
        &[
            ("Minimum width", tokens::MIN_WIDTH),
            ("Maximum width", tokens::MAX_WIDTH),
            ("Corner radius", tokens::CORNER_RADIUS),
            ("Padding", tokens::PADDING),
            ("Minimum padding", tokens::MIN_PADDING),
            ("Gap in the header", tokens::HEADER_GAP),
            ("Gap before the actions", tokens::CONTENT_ACTION_GAP),
            ("Gap between actions", tokens::ACTION_GAP),
            ("Icon", tokens::ICON_SIZE),
        ],
    )
}

/// The padding of the HTML dialog, which follows the density as its style
/// sheet says: 3 less for each level, and not below the minimum.
fn html_padding(density: usize) -> f32 {
    (tokens::PADDING - 3. * density as f32).max(tokens::MIN_PADDING)
}

fn facts(selection: &Selection) -> Facts {
    let padding = if selection.density == 0 {
        tokens::PADDING.to_string()
    } else {
        format!(
            "{} in HTML and {} on the canvas",
            html_padding(selection.density),
            tokens::PADDING
        )
    };
    let mut text = format!(
        "Width {} to {} dp, corner {}, padding {padding}.",
        tokens::MIN_WIDTH,
        tokens::MAX_WIDTH,
        tokens::CORNER_RADIUS,
    );
    let marked: Vec<&str> = [
        (selection.chosen(PAGE, "style"), "confirm style"),
        (selection.chosen(PAGE, "confirm"), "confirm disabled"),
    ]
    .into_iter()
    .filter(|(chosen, _)| *chosen != 0)
    .map(|(_, name)| name)
    .collect();
    if !marked.is_empty() {
        text += &format!(" Canvas version only: {}.", marked.join(", "));
    }
    Facts { text, height: PANE }
}

pub static TEXT: PageText = PageText {
    html_note: "Press the button. The dialog opens over the whole page, as the component does. Escape and the dialog buttons close it, and focus goes back to the button. With JavaScript off the dialog shows open in place.",
    canvas_note: "The dialog stays inside the canvas, which keeps a height of 420. Escape and the dialog buttons close it, and focus goes back to the button.",
    canvas_label: "A button that opens a dialog",
    code_intro: "Follows the controls above. The application keeps the open state of a canvas dialog. A control with <span class=\"mono\">data-sm-dialog-open=\"delete\"</span> opens the HTML one.",
    // Without a script the open dialog stands in the middle of its pane. The
    // two panes keep one height, also when one note is longer than the other.
    css: ".panes .pbody.ov{flex:0 0 auto}#html-preview dialog[open]:not(:modal){margin-inline:auto}",
    sizes: Some(sizes),
    facts: Some(facts),
    overlay: Some(Overlay {
        open: code::open_node,
        trigger: Some(trigger),
        trigger_note: "The first button opens the dialog. The Rust code above does not make it.",
    }),
    ..PageText::new("Dialogs")
};
