//! What only the site needs for the Text fields page: the typed text of the
//! canvas field, the notes, the state cards and the size table. The page does
//! not show this file.

use surface::{Align, Length, Node, Role, Style};
use surface_app::View;
use surface_material::{
    shape::LayoutDirection, OutlinedTextFieldOptions, TextFieldAppearance, TextFieldEditability,
};
use surface_material_tokens::components::text_field as tokens;

use crate::scene::{self, Layout, Message, Scene};
use crate::story::Story;
use crate::template::{Facts, PageText, Selection, Sizes, State};

pub mod code {
    include!(concat!(env!("OUT_DIR"), "/text-fields.rs"));
}

const PAGE: &Story = &crate::stories::text_fields::STORY;
/// The text of the fixed fields and of the state cards.
const SAMPLE: &str = "jo@example.com";
/// The line below the face: the gap and one line of Body Small.
const BELOW: f32 = tokens::SUPPORTING_TOP_GAP + 16.;
/// The canvas keeps this much above each face, for the floating label.
const LABEL_ROOM: f32 = 8.;

fn face(selection: &Selection) -> f32 {
    scene::density(selection).scale_height(tokens::FACE_MIN_HEIGHT, tokens::MIN_VISUAL_HEIGHT)
}

fn error(selection: &Selection) -> bool {
    selection.chosen(PAGE, "error") == 1
}

fn supporting(selection: &Selection) -> bool {
    selection.chosen(PAGE, "supporting") == 1
}

pub fn layout(selection: &Selection, width: f32) -> Layout {
    let below = if error(selection) || supporting(selection) {
        BELOW
    } else {
        0.
    };
    let field = LABEL_ROOM + face(selection) + below;
    Layout::of(field, tokens::DEFAULT_WIDTH, width)
}

/// A field takes the width of its parent, so each one gets a box.
fn boxed<M>(width: f32, field: View<M>) -> View<M> {
    let style = Style::column()
        .width(Length::Px(width))
        .align(Align::Stretch)
        .shrink(0.);
    View::new(Node::new(Role::Group, "Field").styled(style)).children([field])
}

/// The live field is controlled: the scene keeps the typed text.
pub struct TextFieldScene {
    value: String,
    width: f32,
}

impl Default for TextFieldScene {
    fn default() -> Self {
        Self {
            value: String::new(),
            width: tokens::DEFAULT_WIDTH,
        }
    }
}

impl Scene for TextFieldScene {
    type Message = Message;
    const STORY: &'static Story = &crate::stories::text_fields::STORY;

    fn update(&mut self, message: Message) {
        self.value = message.get().unwrap_or_default();
    }

    fn resize(&mut self, width: f32, _height: f32) -> bool {
        let width = (width - 2. * scene::GAP).clamp(0., tokens::DEFAULT_WIDTH);
        let changed = width != self.width;
        self.width = width;
        changed
    }

    fn live(&self, selection: &Selection) -> View<Message> {
        let index = selection.canvas_index(Self::STORY);
        boxed(self.width, code::canvas(index, &self.value, Message::new))
    }

    fn fixed(&self, selection: &Selection, id: &str, disabled: bool) -> Option<View<Message>> {
        let options = OutlinedTextFieldOptions {
            id,
            label: "Email",
            value: SAMPLE,
            placeholder: None,
            supporting_text: supporting(selection).then_some("We reply here."),
            error: None,
            editability: if disabled {
                TextFieldEditability::Disabled
            } else {
                TextFieldEditability::Editable
            },
            direction: LayoutDirection::LeftToRight,
            text_scale: 1.,
        };
        let appearance = if selection.chosen(PAGE, "appearance") == 1 {
            TextFieldAppearance::Filled
        } else {
            TextFieldAppearance::Outlined
        };
        let theme = scene::theme(selection);
        let field = match appearance {
            TextFieldAppearance::Outlined => theme.outlined_text_field(options, Message::new),
            TextFieldAppearance::Filled => theme.filled_text_field(options, Message::new),
        };
        field.map(|field| boxed(self.width, field))
    }
}

fn sizes() -> Sizes {
    Sizes::fixed(
        "Text field sizes",
        "Fixed sizes. A text field has no size option.",
        "crates/surface-material-tokens/src/components/inputs.rs",
        &[
            ("Face height", tokens::FACE_MIN_HEIGHT),
            ("Width", tokens::DEFAULT_WIDTH),
            ("Side padding", tokens::SIDE_PADDING),
            ("Icon", tokens::ICON_SIZE),
            ("Border", tokens::BORDER_WIDTH_REST),
            ("Border on focus", tokens::BORDER_WIDTH_FOCUSED),
            ("Corner radius", tokens::CORNER_RADIUS),
        ],
    )
}

fn facts(selection: &Selection) -> Facts {
    let height = face(selection);
    let mut text = format!(
        "Face {height} dp high at density {}.",
        -(selection.density as i32)
    );
    if selection.chosen(PAGE, "required") == 1 {
        text += " Required changes the HTML version only.";
    }
    // A disabled field shows no error.
    if supporting(selection) && error(selection) && selection.chosen(PAGE, "editing") != 2 {
        text += " The error text replaces the supporting text.";
    }
    Facts { text, height }
}

const STATES: [State; 4] = [
    State::new("Enabled", "The default.", &[]),
    State::new(
        "Read-only",
        "readonly(true). Can be focused and copied.",
        &[("editing", 1)],
    ),
    State::new(
        "Disabled",
        "disabled(true). No error styling.",
        &[("editing", 2)],
    ),
    State::new(
        "Error",
        "error(..). The text replaces the supporting text.",
        &[("error", 1)],
    ),
];

pub static TEXT: PageText = PageText {
    html_note: "Native <span class=\"mono\">&lt;input type=\"email\"&gt;</span>. With JavaScript off the same field shows and works, and a form sends the typed text.",
    canvas_note: "The canvas has no <span class=\"mono\">required</span>. Several lines and a counter are in other builders.",
    canvas_label: "A live Email field, with an enabled and a disabled one below it",
    code_intro: "Follows the controls above. The application keeps the value of a canvas field.",
    states_intro: "The HTML version. Only states that options set. To see hover and focus, use the previews.",
    states: &STATES,
    follow: &["appearance"],
    card_value: SAMPLE,
    css: include_str!("states.css"),
    sizes: Some(sizes),
    facts: Some(facts),
    ..PageText::new("Text fields")
};
