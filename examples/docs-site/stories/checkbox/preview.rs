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
        error: selection.chosen(&crate::stories::checkbox::STORY, "error") == 1,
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
    motion: CheckboxMotion,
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
        let chosen = selection.chosen(Self::STORY, "value");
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
            &self.motion,
            |value| value,
        )
    }

    fn fixed(&self, selection: &Selection, id: &str, disabled: bool) -> Option<View<CheckValue>> {
        let value = VALUES[selection.chosen(Self::STORY, "value")];
        let options = options(id, value, selection, disabled);
        let motion = CheckboxMotion::default();
        Some(scene::theme(selection).checkbox_with_options(options, &motion, |value| value))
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
        let value = self.value();
        let options = options("terms", value, selection, disabled);
        self.motion.advance(options, &frame, &input, press, hovered)
    }
}

fn sizes() -> Sizes {
    Sizes::fixed(
        "Checkbox sizes",
        "Fixed sizes. A checkbox has no size option.",
        "crates/surface-material-tokens/src/components/inputs.rs",
        &[
            ("Row height", tokens::ROW_HEIGHT),
            ("Row floor with density", tokens::MIN_VISUAL_HEIGHT),
            ("Minimum touch target", tokens::MIN_TARGET),
            ("Box", tokens::BOX_SIZE),
            ("Box corner radius", tokens::BOX_CORNER_RADIUS),
            ("Outline", tokens::OUTLINE_WIDTH),
            ("State layer", tokens::STATE_LAYER_SIZE),
            ("Gap to the label", tokens::LABEL_GAP),
        ],
    )
}

fn facts(selection: &Selection) -> Facts {
    let story = &crate::stories::checkbox::STORY;
    let error = selection.chosen(story, "error") == 1;
    let support = selection.chosen(story, "supporting") == 1;
    let disabled = selection.chosen(story, "disabled") == 1;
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

const STATES: [State; 5] = [
    State::new("Unchecked", "The default.", &[]),
    State::new("Checked", "state(CheckboxState::Checked)", &[("value", 1)]),
    State::new(
        "Mixed",
        "state(CheckboxState::Indeterminate)",
        &[("value", 2)],
    ),
    State::new(
        "Error",
        "error(..). The text replaces the supporting text.",
        &[("error", 1)],
    ),
    State::new(
        "Disabled",
        "disabled(true). No error styling.",
        &[("value", 1), ("disabled", 1)],
    ),
];

pub static TEXT: PageText = PageText {
    element: "<input type=\"checkbox\">",
    canvas_note: "Click the top checkbox, or move to it with Tab and press Space. Hover, focus and pressed come only from real input. The canvas draws no error text: the application draws it.",
    canvas_label: "A live Accept terms checkbox, with an enabled and a disabled one below it",
    code_intro: "Follows the controls above. The value of a canvas checkbox belongs to the application.",
    states_intro: "The HTML version. Only states that options set. To see hover, focus and pressed, use the previews.",
    states: &STATES,
    sizes: Some(sizes),
    facts: Some(facts),
    ..PageText::new("Checkbox")
};
