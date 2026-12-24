//! What only the site needs for the Radio button page: the canvas state, the
//! notes, the state cards and the size table. The page does not show this file.

use surface::{Node, Role, Style};
use surface_app::{AnimationFrame, AnimationUpdate, FrameInput, FramePress, View};
use surface_material::{
    shape::LayoutDirection, ChoiceState, RadioGroupLayout, RadioGroupOptions, RadioMotion,
    RadioOptions,
};
use surface_material_tokens::components::radio as tokens;

use crate::scene::{self, Layout, Message, Scene, CAPTION, GAP};
use crate::story::Story;
use crate::template::{Facts, PageText, Selection, Sizes, State};

pub mod code {
    include!(concat!(env!("OUT_DIR"), "/radio-button.rs"));
}

const PAGE: &Story = &crate::stories::radio_button::STORY;
/// The value and the label of each option.
const OPTIONS: [(&str, &str); 3] = [
    ("standard", "Standard"),
    ("express", "Express"),
    ("pickup", "Store pickup"),
];
/// The option that each value of the Selected control checks.
const SELECTED: [Option<&str>; 3] = [Some("standard"), Some("express"), None];
/// Height of the drawn "Delivery" heading and the gap below it.
const HEADING: f32 = 28.;
/// Height of a canvas radio. Its artwork keeps 48 dp at every density.
const RADIO: f32 = 48.;
/// Gap between the radios, in both canvas layouts.
const BETWEEN: f32 = 4.;
/// Width of each radio in a row, with room to spare.
const WIDTHS: [f32; 3] = [136., 128., 176.];
/// Width of one vertical group.
const WIDTH: f32 = 180.;

fn row(selection: &Selection) -> f32 {
    scene::density(selection).scale_height(tokens::ROW_HEIGHT, tokens::MIN_VISUAL_HEIGHT)
}

/// The number of lines that a horizontal group takes in `width`.
fn lines(width: f32) -> f32 {
    let mut lines = 1.;
    let mut used = 0.;
    for radio in WIDTHS {
        if used == 0. {
            used = radio;
        } else if used + BETWEEN + radio <= width {
            used += BETWEEN + radio;
        } else {
            lines += 1.;
            used = radio;
        }
    }
    lines
}

/// Horizontal groups are one below the other, and can wrap.
pub fn layout(selection: &Selection, width: f32) -> Layout {
    if selection.chosen(PAGE, "orientation") == 0 {
        return Layout::of(HEADING + 3. * RADIO + 2. * BETWEEN, WIDTH, width);
    }
    let lines = lines(width);
    let group = HEADING + lines * RADIO + (lines - 1.) * BETWEEN;
    let fixed = CAPTION + 4. + group;
    Layout {
        height: GAP + group + GAP + 1. + GAP + 2. * fixed + GAP + GAP,
        stacked: true,
    }
}

fn options<'a>(
    id: &'a str,
    index: usize,
    selected: Option<&str>,
    selection: &Selection,
    disabled: bool,
) -> RadioOptions<'a> {
    let (value, label) = OPTIONS[index];
    let option = index == 1 && selection.chosen(PAGE, "option") == 1;
    RadioOptions {
        id,
        label,
        name: None,
        state: ChoiceState {
            selected: selected == Some(value),
            disabled: disabled || option,
        },
        direction: LayoutDirection::LeftToRight,
        text_scale: 1.,
    }
}

/// The live group is controlled: the scene keeps its value. The Selected
/// control sets it, and input changes it until that control does.
#[derive(Default)]
pub struct RadioButtonScene {
    live: Option<&'static str>,
    chosen: usize,
    /// One for each radio of the live group.
    motions: [RadioMotion; 3],
}

impl RadioButtonScene {
    fn selected(&self) -> Option<&'static str> {
        self.live.or(SELECTED[self.chosen])
    }
}

impl Scene for RadioButtonScene {
    type Message = Message;
    const STORY: &'static Story = &crate::stories::radio_button::STORY;

    fn select(&mut self, selection: &Selection) {
        let chosen = selection.chosen(Self::STORY, "value");
        if chosen != self.chosen {
            (self.chosen, self.live) = (chosen, None);
        }
    }

    fn update(&mut self, message: Message) {
        self.live = message.get();
    }

    fn live(&self, selection: &Selection) -> View<Message> {
        code::canvas(
            selection.canvas_index(Self::STORY),
            self.selected(),
            &self.motions,
            Message::new,
        )
    }

    fn fixed(&self, selection: &Selection, id: &str, disabled: bool) -> Option<View<Message>> {
        let theme = scene::theme(selection);
        let selected = SELECTED[selection.chosen(Self::STORY, "value")];
        let motion = RadioMotion::new();
        let radios: Vec<_> = (0..OPTIONS.len())
            .map(|index| {
                let value = OPTIONS[index].0;
                let id = format!("{id}-{value}");
                let options = options(&id, index, selected, selection, disabled);
                theme.radio_with_options(options, &motion, Message::new(value))
            })
            .collect();
        let group = RadioGroupOptions {
            id,
            name: "Delivery",
            direction: LayoutDirection::LeftToRight,
            layout: if selection.chosen(Self::STORY, "orientation") == 1 {
                RadioGroupLayout::Horizontal
            } else {
                RadioGroupLayout::Vertical
            },
        };
        let group = theme.radio_group_with_options(group, radios);
        let heading = Node::new(Role::Text, "Delivery")
            .text("Delivery")
            .styled(Style::column().foreground(theme.colors.on_surface));
        let column =
            Node::new(Role::Group, "Delivery options").styled(Style::column().gap(4.).shrink(0.));
        Some(View::new(column).children([View::new(heading), group]))
    }

    fn advance(
        &mut self,
        selection: &Selection,
        frame: AnimationFrame<'_>,
        input: FrameInput<'_>,
        press: Option<FramePress<'_>>,
        hovered: Option<&str>,
    ) -> AnimationUpdate {
        let disabled = selection.chosen(Self::STORY, "disabled") == 1;
        let selected = self.selected();
        let mut update = AnimationUpdate::default();
        for (index, motion) in self.motions.iter_mut().enumerate() {
            let id = format!("delivery-{}", OPTIONS[index].0);
            let options = options(&id, index, selected, selection, disabled);
            let one = motion.advance(options, &frame, &input, press, hovered);
            update.rebuild |= one.rebuild;
            update.request_next |= one.request_next;
        }
        update
    }
}

fn sizes() -> Sizes {
    let mut sizes = Sizes::fixed(
        "Radio button sizes",
        "Fixed sizes. A radio button has no size option.",
        "crates/surface-material-tokens/src/components/inputs.rs",
        &[
            ("Row height", tokens::ROW_HEIGHT),
            ("Row floor with density", tokens::MIN_VISUAL_HEIGHT),
            ("Minimum touch target", tokens::MIN_TARGET),
            ("Ring", tokens::RING_SIZE),
            ("Ring outline", tokens::RING_STROKE_WIDTH),
            ("Dot", tokens::DOT_SIZE),
            ("State layer", tokens::STATE_LAYER_SIZE),
            ("Gap to the label", tokens::LABEL_GAP),
        ],
    );
    sizes.note += " The style sheet of the HTML version draws the state layer 36 dp across. A canvas row stays 48 dp high at every density.";
    sizes
}

fn facts(selection: &Selection) -> Facts {
    let support = selection.chosen(PAGE, "supporting") == 1;
    let error = selection.chosen(PAGE, "error") == 1;
    let disabled = selection.chosen(PAGE, "disabled") == 1;
    let mut text = format!(
        "Ring {} dp, row {} dp at density {}.",
        tokens::RING_SIZE,
        row(selection),
        -(selection.density as i32)
    );
    if support {
        text += " Supporting text changes the HTML version only.";
    }
    if error {
        text += " Error changes the HTML version only.";
        if disabled {
            text += " A disabled group shows no error.";
        } else if support {
            text += " The error text replaces the supporting text.";
        }
    }
    Facts {
        text,
        height: row(selection),
    }
}

const STATES: [State; 5] = [
    State::new("Selected", "selected_value(\"standard\")", &[]),
    State::new("Unselected", "No selected_value.", &[("value", 2)]),
    State::new(
        "Disabled option",
        "disabled(true) on the Express option.",
        &[("option", 1)],
    ),
    State::new(
        "Disabled",
        "disabled(true) on the group.",
        &[("disabled", 1)],
    ),
    State::new(
        "Error",
        "error(..). The text replaces the supporting text.",
        &[("error", 1)],
    ),
];

pub static TEXT: PageText = PageText {
    element: "<input type=\"radio\">",
    html_note: "Native radio inputs in a group with a legend. Tab enters the group once, the arrow keys move and check, and Space checks the focused radio. This needs no script. A control puts this preview back to the values of the controls.",
    canvas_note: "Click a radio, or move to the group with Tab and use the arrow keys. Space checks the focused radio. The canvas group has no legend, so the page draws the \"Delivery\" text. It has no supporting text, error, required or form value.",
    canvas_label: "A live Delivery radio group, with an enabled and a disabled one below it",
    code_intro: "Follows the controls above. The selected option of a canvas group belongs to the application.",
    states_intro: "The HTML version. Only states that options set. To see hover, focus and pressed, use the previews.",
    states: &STATES,
    sizes: Some(sizes),
    facts: Some(facts),
    ..PageText::new("Radio button")
};
