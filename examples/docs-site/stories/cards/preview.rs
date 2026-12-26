//! What only the site needs for the Card page: the selected state of the canvas
//! card, the notes, the state cards and the size table. The page does not show
//! this file.

use surface::{Align, Length, Node, Role, Style};
use surface_app::View;
use surface_material::{
    shape::LayoutDirection, ButtonOptions, CardAction, CardContent, CardInteraction, CardKind,
    MaterialCardOptions,
};
use surface_material_tokens::components::card as tokens;

use crate::scene::{self, Layout, Message, Scene};
use crate::story::Story;
use crate::template::{Facts, PageText, Selection, Sizes, State};

pub mod code {
    include!(concat!(env!("OUT_DIR"), "/cards.rs"));
}

const PAGE: &Story = &crate::stories::cards::STORY;

// The values of the Use control.
const PASSIVE: usize = 0;
const ACTIONS: usize = 1;
const LINK: usize = 2;
const PRESS: usize = 3;
const TOGGLE: usize = 4;
const SELECTED: usize = 5;

const TITLE: &str = "Two days in Tainan";
const SUBTITLE: &str = "12 to 13 March";
const SUPPORTING: &str = "Temples, food and the old harbor.";
/// The widest canvas card.
const WIDTH: f32 = 320.;

fn marked(used: usize) -> bool {
    used == TOGGLE || used == SELECTED
}

/// The canvas card takes the width of its parent, up to [`WIDTH`].
fn card_width(width: f32) -> f32 {
    (width - 2. * scene::GAP).clamp(0., WIDTH)
}

/// An estimate of the height of one canvas card. In a narrow canvas the title
/// and the supporting text take two lines.
fn canvas_height(selection: &Selection, width: f32) -> f32 {
    let used = selection.chosen(PAGE, "use");
    let content = card_width(width) - 2. * tokens::CONTENT_PADDING;
    let title = if marked(used) {
        let column = content - tokens::SELECTION_SIZE - tokens::CONTENT_GAP;
        if column < 220. {
            66.
        } else {
            33.
        }
    } else if content < 240. {
        66.
    } else {
        33.
    };
    let mut height = 2. * tokens::CONTENT_PADDING + title + tokens::HEADING_GAP + 21.;
    if selection.chosen(PAGE, "supporting") == 1 {
        height += tokens::CONTENT_GAP + if content < 240. { 42. } else { 21. };
    }
    if used == ACTIONS {
        height += tokens::CONTENT_GAP + 44.;
    }
    height
}

pub fn layout(selection: &Selection, width: f32) -> Layout {
    Layout::of(canvas_height(selection, width), WIDTH, width)
}

/// A card takes the width of its parent, so each one gets a box.
fn boxed<M>(width: f32, card: View<M>) -> View<M> {
    let style = Style::column()
        .width(Length::Px(width))
        .align(Align::Stretch)
        .shrink(0.);
    View::new(Node::new(Role::Group, "Card box").styled(style)).children([card])
}

/// The selected value of a toggle card belongs to the application: the scene
/// keeps it until the Use control changes.
pub struct CardsScene {
    live: Option<bool>,
    used: usize,
    width: f32,
}

impl Default for CardsScene {
    fn default() -> Self {
        Self {
            live: None,
            used: PASSIVE,
            width: WIDTH,
        }
    }
}

impl CardsScene {
    fn selected(&self) -> bool {
        self.live.unwrap_or(self.used == SELECTED)
    }
}

impl Scene for CardsScene {
    type Message = scene::Message;
    const STORY: &'static Story = &crate::stories::cards::STORY;

    fn select(&mut self, selection: &Selection) {
        let used = selection.chosen(PAGE, "use");
        if used != self.used {
            (self.used, self.live) = (used, None);
        }
    }

    fn update(&mut self, message: Message) {
        // A press and the Share button send no value.
        if let Some(Some(selected)) = message.get::<Option<bool>>() {
            self.live = Some(selected);
        }
    }

    fn resize(&mut self, width: f32, _height: f32) -> bool {
        let width = card_width(width);
        let changed = width != self.width;
        self.width = width;
        changed
    }

    fn live(&self, selection: &Selection) -> View<Message> {
        let next = marked(self.used).then_some(!self.selected());
        let card = code::canvas(
            selection.canvas_index(Self::STORY),
            self.selected(),
            Message::new(next),
        );
        boxed(self.width, card)
    }

    fn fixed(&self, selection: &Selection, id: &str, disabled: bool) -> Option<View<Message>> {
        let used = selection.chosen(PAGE, "use");
        let kind = match selection.chosen(PAGE, "kind") {
            0 => CardKind::Elevated,
            1 => CardKind::Filled,
            _ => CardKind::Outlined,
        };
        let options = MaterialCardOptions {
            id,
            name: TITLE,
            kind,
            direction: LayoutDirection::LeftToRight,
            disabled,
            interaction: CardInteraction::Rest,
            restore_focus_to: None,
        };
        let content = CardContent {
            title: Some(TITLE),
            subtitle: Some(SUBTITLE),
            supporting: (selection.chosen(PAGE, "supporting") == 1).then_some(SUPPORTING),
            media: None,
            body: None,
        };
        let theme = scene::theme(selection);
        let message = Message::new(None::<bool>);
        let card = match used {
            PRESS => theme.material_action_card(options, content, CardAction::Press(message)),
            TOGGLE | SELECTED => theme.material_action_card(
                options,
                content,
                CardAction::Toggle {
                    checked: used == SELECTED,
                    on_toggle: message,
                },
            ),
            ACTIONS => {
                let share = format!("{id}-share");
                let button = ButtonOptions::new(&share, "Share", 96.);
                let button = theme.button_with_options(button, message);
                theme.material_card(options, content, button)
            }
            _ => theme.material_card(options, content, []),
        };
        Some(boxed(self.width, card))
    }
}

fn sizes() -> Sizes {
    Sizes::fixed(
        "Card sizes",
        "Fixed sizes. A card has no size option, and its width is that of its parent.",
        "crates/surface-material-tokens/src/components/containment.rs",
        &[
            ("Corner radius", tokens::CORNER_RADIUS),
            ("Content padding", tokens::CONTENT_PADDING),
            (
                "Padding floor with density, HTML",
                tokens::MIN_CONTENT_PADDING,
            ),
            ("Content gap", tokens::CONTENT_GAP),
            ("Gap floor with density, HTML", tokens::MIN_CONTENT_GAP),
            ("Title to subtitle", tokens::HEADING_GAP),
            ("Minimum height of an action card", tokens::MIN_TOUCH_SIZE),
            ("Outline", tokens::BORDER_WIDTH),
            ("Selection mark", tokens::SELECTION_SIZE),
            ("Focus ring", tokens::FOCUS_WIDTH),
            ("Focus gap", tokens::FOCUS_GAP),
        ],
    )
}

fn facts(selection: &Selection) -> Facts {
    let used = selection.chosen(PAGE, "use");
    // The padding and the gap of the HTML style sheet at this density.
    let step = 4. * selection.density as f32;
    let padding = (tokens::CONTENT_PADDING - step * 0.5).max(tokens::MIN_CONTENT_PADDING);
    let gap = (tokens::CONTENT_GAP - step * 0.33).max(tokens::MIN_CONTENT_GAP);
    // The outline, the title, the gap below it and the subtitle.
    let mut height = 2. * (padding + tokens::BORDER_WIDTH) + 28. + tokens::HEADING_GAP + 20.;
    if selection.chosen(PAGE, "supporting") == 1 {
        height += gap + 20.;
    }
    if used == ACTIONS {
        height += gap + 40.;
    }
    if marked(used) {
        height += gap + tokens::SELECTION_SIZE;
    }
    let mut text = format!(
        "Padding {padding} dp, corner {} dp, {{h}} dp high in HTML.",
        tokens::CORNER_RADIUS
    );
    if selection.density != 0 {
        text += " The canvas card ignores density.";
    }
    if used == TOGGLE {
        text += " On the canvas, a card that is off looks as a passive one.";
    }
    if used == LINK {
        text += " Link changes the HTML version only.";
    }
    if selection.chosen(PAGE, "disabled") == 1 && (used == PASSIVE || used == ACTIONS) {
        text += " A passive HTML card ignores Disabled.";
    }
    Facts { text, height }
}

const STATES: [State; 4] = [
    State::new("Not selected", "toggle(false, ..)", &[("use", TOGGLE)]),
    State::new("Selected", "toggle(true, ..)", &[("use", SELECTED)]),
    State::new(
        "Disabled press",
        "press(..) and disabled(true)",
        &[("use", PRESS), ("disabled", 1)],
    ),
    State::new(
        "Disabled selected",
        "toggle(true, ..) and disabled(true)",
        &[("use", SELECTED), ("disabled", 1)],
    ),
];

pub static TEXT: PageText = PageText {
    html_note: "A passive card is a group, and it ignores <span class=\"mono\">disabled</span>. A link card holds a link, and a press or toggle card is a <span class=\"mono\">&lt;button&gt;</span> with no body or actions. A click does not flip the HTML toggle: the server writes the new value.",
    canvas_note: "With Toggle or Selected, click the top card, or move to it with Tab and press Space. With Toggle it is off and looks as a passive card until you turn it on. The canvas has no link card and no heading level. Its card ignores Density. Its selection mark is beside the title; in HTML it is above the title.",
    canvas_label: "A live trip card, with an enabled and a disabled one below it",
    code_intro: "Follows the controls above. The application keeps the selected value of a canvas card.",
    states_intro: "The HTML version. Only states that options set, with the kind and supporting text above. To see hover, focus and pressed, use the previews.",
    states: &STATES,
    follow: &["kind", "supporting"],
    css: include_str!("states.css"),
    sizes: Some(sizes),
    facts: Some(facts),
    ..PageText::new("Cards")
};
