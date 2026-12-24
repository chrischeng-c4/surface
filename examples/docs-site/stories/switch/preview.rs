//! What only the site needs for the Switch page: the canvas state, the notes,
//! the state cards and the size table. The page does not show this file.

use surface_app::{AnimationFrame, AnimationUpdate, FrameInput, FramePress, View};
use surface_material::{
    shape::LayoutDirection, ChoiceState, MaterialSymbol, SwitchIcons, SwitchMotion, SwitchOptions,
};
use surface_material_tokens::components::switch as tokens;

use crate::scene::{self, Layout, Message, Scene};
use crate::story::Story;
use crate::template::{Facts, PageText, Selection, Sizes, State};

pub mod code {
    include!(concat!(env!("OUT_DIR"), "/switch.rs"));
}

/// Width of the track with its focus ring, the gap and "Wi-Fi".
const WIDTH: f32 = 140.;

fn row(selection: &Selection) -> f32 {
    scene::density(selection).scale_height(tokens::ROW_HEIGHT, tokens::MIN_VISUAL_HEIGHT)
}

pub fn layout(selection: &Selection, width: f32) -> Layout {
    Layout::of(row(selection).max(tokens::MIN_TARGET), WIDTH, width)
}

fn options<'a>(
    id: &'a str,
    selected: bool,
    selection: &Selection,
    disabled: bool,
) -> SwitchOptions<'a> {
    let icons = selection.chosen(&crate::stories::switch::STORY, "icons") == 1;
    SwitchOptions {
        id,
        label: "Wi-Fi",
        name: None,
        state: ChoiceState { selected, disabled },
        icons: if icons {
            SwitchIcons::Both {
                unselected: MaterialSymbol::Close.icon(),
                selected: MaterialSymbol::Check.icon(),
            }
        } else {
            SwitchIcons::None
        },
        direction: LayoutDirection::LeftToRight,
        text_scale: 1.,
    }
}

/// The live switch is controlled: the scene keeps its value. The Selected control
/// sets it, and input changes it until that control does.
#[derive(Default)]
pub struct SwitchScene {
    live: Option<bool>,
    chosen: usize,
    motion: SwitchMotion,
}

impl SwitchScene {
    fn selected(&self) -> bool {
        self.live.unwrap_or(self.chosen == 1)
    }
}

impl Scene for SwitchScene {
    type Message = Message;
    const STORY: &'static Story = &crate::stories::switch::STORY;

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
            &self.motion,
            Message::new,
        )
    }

    fn fixed(&self, selection: &Selection, id: &str, disabled: bool) -> Option<View<Message>> {
        let selected = selection.chosen(Self::STORY, "value") == 1;
        let options = options(id, selected, selection, disabled);
        let motion = SwitchMotion::new();
        Some(scene::theme(selection).switch_with_options(options, &motion, Message::new))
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
        let options = options("wifi", self.selected(), selection, disabled);
        self.motion.advance(options, &frame, &input, press, hovered)
    }
}

fn sizes() -> Sizes {
    Sizes::fixed(
        "Switch sizes",
        "Fixed sizes. A switch has no size option.",
        "crates/surface-material-tokens/src/components/inputs.rs",
        &[
            ("Row height", tokens::ROW_HEIGHT),
            ("Row floor with density", tokens::MIN_VISUAL_HEIGHT),
            ("Minimum touch target", tokens::MIN_TARGET),
            ("Track width", tokens::TRACK_WIDTH),
            ("Track height", tokens::TRACK_HEIGHT),
            ("Track outline", tokens::TRACK_OUTLINE_WIDTH),
            ("Thumb, off", tokens::THUMB_OFF_DIAMETER),
            ("Thumb, on or with an icon", tokens::THUMB_ON_DIAMETER),
            ("Thumb, pressed", tokens::THUMB_PRESSED_DIAMETER),
            ("Icon", tokens::ICON_SIZE),
            ("State layer", tokens::STATE_LAYER_SIZE),
        ],
    )
}

fn facts(selection: &Selection) -> Facts {
    let story = &crate::stories::switch::STORY;
    let on = selection.chosen(story, "value") == 1;
    let icons = selection.chosen(story, "icons") == 1;
    let thumb = if on || icons {
        tokens::THUMB_ON_DIAMETER
    } else {
        tokens::THUMB_OFF_DIAMETER
    };
    let mut text = format!(
        "Track {} × {} dp, thumb {thumb} dp, row {} dp at density {}.",
        tokens::TRACK_WIDTH,
        tokens::TRACK_HEIGHT,
        row(selection),
        -(selection.density as i32)
    );
    if selection.chosen(story, "supporting") == 1 {
        text += " Supporting text changes the HTML version only.";
    }
    Facts {
        text,
        height: row(selection),
    }
}

const STATES: [State; 4] = [
    State::new("Off", "The default.", &[]),
    State::new("On", "checked(true)", &[("value", 1)]),
    State::new("Disabled off", "disabled(true)", &[("disabled", 1)]),
    State::new(
        "Disabled on",
        "checked(true) and disabled(true)",
        &[("value", 1), ("disabled", 1)],
    ),
];

pub static TEXT: PageText = PageText {
    element: "<input type=\"checkbox\" role=\"switch\">",
    canvas_note: "Click the top switch, or move to it with Tab and press Space. Hover, focus and pressed come only from real input. The canvas draws no supporting text.",
    canvas_label: "A live Wi-Fi switch, with an enabled and a disabled one below it",
    code_intro: "Follows the controls above. The value of a canvas switch belongs to the application.",
    states_intro: "The HTML version. Only states that options set, with the icons of the control above. To see hover, focus and pressed, use the previews.",
    states: &STATES,
    follow: &["icons"],
    sizes: Some(sizes),
    facts: Some(facts),
    ..PageText::new("Switch")
};
