//! What only the site needs for the Checkbox page: the canvas state, the
//! notes, the state cards and the size table. The page does not show this file.

use surface_app::{AnimationFrame, AnimationUpdate, FrameInput, FramePress, View};
use surface_material::{shape::LayoutDirection, CheckValue, CheckboxMotion, CheckboxOptions};
use surface_material_tokens::components::checkbox as tokens;

use crate::scene::{self, Layout, Scene};
use crate::story::Story;
use crate::template::{Facts, PageText, Selection, Sizes, State};

pub mod code {
    include!(concat!(env!("OUT_DIR"), "/checkbox.rs"));
}

const VALUES: [CheckValue; 3] = [
    CheckValue::Unchecked,
    CheckValue::Checked,
    CheckValue::Mixed,
];
/// Width of the box, the gap and "Accept terms", as the board measures it.
const WIDTH: f32 = 160.;

fn row(selection: &Selection) -> f32 {
    scene::density(selection).scale_height(tokens::ROW_HEIGHT, tokens::MIN_VISUAL_HEIGHT)
}

pub fn layout(selection: &Selection, width: f32) -> Layout {
    Layout::of(row(selection).max(tokens::MIN_TARGET), WIDTH, width)
}

fn options<'a>(
    id: &'a str,
    value: CheckValue,
    selection: &Selection,
    disabled: bool,
) -> CheckboxOptions<'a> {
    CheckboxOptions {
        id,
        label: "Accept terms",
        name: None,
        value,
        disabled,
        error: selection.values[1] == 1,
        error_description: None,
        direction: LayoutDirection::LeftToRight,
        text_scale: 1.,
    }
}

/// The live checkbox is controlled: the scene keeps its value. The Value and
/// Disabled controls set it, and input changes it until a control does.
#[derive(Default)]
pub struct CheckboxScene {
    live: Option<CheckValue>,
    chosen: usize,
    motions: [CheckboxMotion; 3],
}

impl CheckboxScene {
    fn value(&self) -> CheckValue {
        self.live.unwrap_or(VALUES[self.chosen])
    }
}

impl Scene for CheckboxScene {
    type Message = CheckValue;
    const STORY: &'static Story = &crate::stories::checkbox::STORY;

    fn select(&mut self, selection: &Selection) {
        let chosen = selection.values[0];
        if chosen != self.chosen {
            (self.chosen, self.live) = (chosen, None);
        }
    }

    fn update(&mut self, value: CheckValue) {
        self.live = Some(value);
    }

    fn live(&self, selection: &Selection) -> View<CheckValue> {
        code::canvas(
            selection.canvas_index(Self::STORY),
            self.value(),
            &self.motions[0],
            |value| value,
        )
    }

    fn fixed(&self, selection: &Selection, disabled: bool) -> Option<View<CheckValue>> {
        let (id, motion) = if disabled {
            ("state-disabled", &self.motions[2])
        } else {
            ("state-enabled", &self.motions[1])
        };
        let options = options(id, VALUES[selection.values[0]], selection, disabled);
        Some(
            scene::theme(selection)
                .checkbox_with_options(options, motion, |value| value)
                .without_interaction(None),
        )
    }

    fn advance(
        &mut self,
        selection: &Selection,
        frame: AnimationFrame<'_>,
        input: FrameInput<'_>,
        press: Option<FramePress<'_>>,
        hovered: Option<&str>,
    ) -> AnimationUpdate {
        let disabled = selection.values[3] == 1;
        let value = self.value();
        let options = options("terms", value, selection, disabled);
        self.motions[0].advance(options, &frame, &input, press, hovered)
    }
}

fn sizes() -> Sizes {
    let rows = [
        ("Row height", tokens::ROW_HEIGHT),
        ("Row floor with density", tokens::MIN_VISUAL_HEIGHT),
        ("Minimum touch target", tokens::MIN_TARGET),
        ("Box", tokens::BOX_SIZE),
        ("Box corner radius", tokens::BOX_CORNER_RADIUS),
        ("Outline", tokens::OUTLINE_WIDTH),
        ("State layer", tokens::STATE_LAYER_SIZE),
        ("Gap to the label", tokens::LABEL_GAP),
    ]
    .map(|(name, value)| vec![name.to_owned(), value.to_string()])
    .into();
    Sizes {
        label: "Checkbox sizes",
        intro: "Fixed sizes. A checkbox has no size option.",
        head: &["Measure", "dp"],
        rows,
        control: None,
        note: "Numbers from <span class=\"mono\">crates/surface-material-tokens/src/components/inputs.rs</span>.",
    }
}

fn facts(selection: &Selection) -> Facts {
    let (error, support, disabled) = (
        selection.values[1] == 1,
        selection.values[2] == 1,
        selection.values[3] == 1,
    );
    let mut text = format!(
        "Box {} dp, row {} dp at density {}.",
        tokens::BOX_SIZE,
        row(selection),
        -(selection.density as i32)
    );
    if support {
        text += " Supporting text changes the HTML version only.";
        if error && !disabled {
            text += " The error text replaces it.";
        }
    }
    Facts {
        text,
        height: row(selection),
    }
}

/// Each card sets every control that changes the look.
const STATES: [State; 5] = [
    State {
        name: "Unchecked",
        note: "The default.",
        class: "",
        set: &[
            ("value", 0),
            ("error", 0),
            ("supporting", 0),
            ("disabled", 0),
        ],
    },
    State {
        name: "Checked",
        note: "state(CheckboxState::Checked)",
        class: "",
        set: &[
            ("value", 1),
            ("error", 0),
            ("supporting", 0),
            ("disabled", 0),
        ],
    },
    State {
        name: "Mixed",
        note: "state(CheckboxState::Indeterminate)",
        class: "",
        set: &[
            ("value", 2),
            ("error", 0),
            ("supporting", 0),
            ("disabled", 0),
        ],
    },
    State {
        name: "Error",
        note: "error(..). The text replaces the supporting text.",
        class: "",
        set: &[
            ("value", 0),
            ("error", 1),
            ("supporting", 0),
            ("disabled", 0),
        ],
    },
    State {
        name: "Disabled",
        note: "disabled(true). No error styling.",
        class: "",
        set: &[
            ("value", 1),
            ("error", 0),
            ("supporting", 0),
            ("disabled", 1),
        ],
    },
];

pub static TEXT: PageText = PageText {
    title: "Checkbox",
    html_note: "Native <span class=\"mono\">&lt;input type=\"checkbox\"&gt;</span>. Works with JavaScript off.",
    canvas_note: "Click the top checkbox, or move to it with Tab and press Space. Hover, focus and pressed come only from real input. The canvas draws no error text: the application draws it.",
    canvas_label: "A live Accept terms checkbox, with an enabled and a disabled one below it",
    code_intro: "Follows the controls above. The value of a canvas checkbox belongs to the application.",
    states_intro: "The HTML version. Only states that options set. To see hover, focus and pressed, use the previews.",
    states: &STATES,
    css: "",
    sizes: Some(sizes),
    facts: Some(facts),
};
