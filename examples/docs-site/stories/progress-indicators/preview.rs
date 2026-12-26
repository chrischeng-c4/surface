//! What only the site needs for the Progress indicator page: the animation
//! time, the notes, the state cards and the size table. The page does not show
//! this file.

use surface_app::{AnimationFrame, AnimationUpdate, FrameInput, FramePress, View};
use surface_material::{
    shape::LayoutDirection, ProgressIndicatorOptions, ProgressShape, ProgressState,
};
use surface_material_tokens::components::progress as tokens;

use crate::scene::{self, Layout, Message, Scene};
use crate::story::Story;
use crate::template::{Facts, PageText, Selection, Sizes, State};

pub mod code {
    include!(concat!(env!("OUT_DIR"), "/progress-indicators.rs"));
}

/// The width that the canvas sample gives a linear indicator.
const WIDTH: f32 = 240.;
/// The height of the wavy linear indicator in the HTML style sheet.
const WAVY_HEIGHT: f32 = 10.;
/// The height of the live indicator: the highest one, so that the canvas keeps
/// its height when a control changes.
const LIVE: f32 = 48.;

pub fn layout(_selection: &Selection, width: f32) -> Layout {
    Layout::of(LIVE, WIDTH, width)
}

/// The indicator takes no input. The scene keeps only the animation time.
#[derive(Default)]
pub struct ProgressIndicatorsScene {
    /// The time of the first timed frame.
    epoch_ms: Option<f64>,
    elapsed_ms: f64,
    reduced_motion: bool,
}

impl Scene for ProgressIndicatorsScene {
    type Message = Message;
    const STORY: &'static Story = &crate::stories::progress_indicators::STORY;
    const CAPTIONS: [&'static str; 2] = ["Determinate", "Indeterminate"];

    fn live(&self, selection: &Selection) -> View<Message> {
        code::canvas(
            selection.canvas_index(Self::STORY),
            self.elapsed_ms,
            self.reduced_motion,
        )
    }

    fn fixed(&self, selection: &Selection, id: &str, disabled: bool) -> Option<View<Message>> {
        let story = &crate::stories::progress_indicators::STORY;
        // There is no disabled indicator: the second one has no value.
        let options = ProgressIndicatorOptions {
            id,
            name: "Uploading photos",
            state: if disabled {
                ProgressState::Indeterminate
            } else {
                ProgressState::Determinate(0.65)
            },
            shape: if selection.chosen(story, "shape") == 1 {
                ProgressShape::Wavy
            } else {
                ProgressShape::Flat
            },
            elapsed_ms: self.elapsed_ms,
            reduced_motion: self.reduced_motion,
        };
        let theme = scene::theme(selection);
        Some(if selection.chosen(story, "type") == 1 {
            theme.circular_progress_indicator(options)
        } else {
            theme.linear_progress_indicator(options, WIDTH, LayoutDirection::LeftToRight)
        })
    }

    fn advance(
        &mut self,
        _selection: &Selection,
        frame: AnimationFrame<'_>,
        _input: FrameInput<'_>,
        _press: Option<FramePress<'_>>,
        _hovered: Option<&str>,
    ) -> AnimationUpdate {
        let elapsed_ms = match frame.now_ms {
            Some(now) => now - *self.epoch_ms.get_or_insert(now),
            None => self.elapsed_ms,
        };
        // Under reduced motion the time changes nothing that is drawn.
        let rebuild = frame.reduced_motion != self.reduced_motion
            || (!frame.reduced_motion && elapsed_ms != self.elapsed_ms);
        self.elapsed_ms = elapsed_ms;
        self.reduced_motion = frame.reduced_motion;
        // The second fixed indicator is always indeterminate, so it moves.
        AnimationUpdate {
            rebuild,
            request_next: !frame.reduced_motion,
        }
    }
}

fn sizes() -> Sizes {
    Sizes::fixed(
        "Progress indicator sizes",
        "Fixed sizes. A row that names one form holds for that form only. On the canvas a circular indicator is 40 dp flat and 48 dp wavy.",
        "crates/surface-material-tokens/src/components/communication.rs",
        &[
            ("Linear track height", tokens::LINEAR_TRACK_HEIGHT),
            ("Circular size, HTML", tokens::CIRCULAR_SIZE),
            (
                "Circular floor with density, HTML",
                tokens::CIRCULAR_MIN_VISUAL_HEIGHT,
            ),
            ("Circular stroke", tokens::CIRCULAR_STROKE_WIDTH),
            ("Linear gap, canvas", tokens::LINEAR_GAP),
            (
                "Linear stop indicator, canvas",
                tokens::LINEAR_STOP_INDICATOR_SIZE,
            ),
        ],
    )
}

/// The height of the HTML version.
fn height(selection: &Selection) -> f32 {
    let story = &crate::stories::progress_indicators::STORY;
    if selection.chosen(story, "type") == 1 {
        // The style sheet takes 1.33 of the density offset.
        let offset = scene::density(selection).offset_px() * 1.33;
        (tokens::CIRCULAR_SIZE + offset)
            .max(tokens::CIRCULAR_MIN_VISUAL_HEIGHT)
            .round()
    } else if selection.chosen(story, "shape") == 1 {
        WAVY_HEIGHT
    } else {
        tokens::LINEAR_TRACK_HEIGHT
    }
}

fn facts(selection: &Selection) -> Facts {
    let story = &crate::stories::progress_indicators::STORY;
    let height = height(selection);
    let text = if selection.chosen(story, "type") == 1 {
        let canvas = if selection.chosen(story, "shape") == 1 {
            48
        } else {
            40
        };
        format!(
            "HTML: {height} dp high at density {}. Canvas: {canvas} dp at each density.",
            -(selection.density as i32)
        )
    } else {
        format!("{height} dp high at each density. The canvas one is {WIDTH} dp wide.")
    };
    Facts { text, height }
}

const STATES: [State; 3] = [
    State::new("Indeterminate", "No value.", &[("progress", 3)]),
    State::new("Determinate", "value(0.65)", &[("progress", 1)]),
    State::new("Complete", "value(1.0)", &[("progress", 2)]),
];

pub static TEXT: PageText = PageText {
    element: "<div role=\"progressbar\">",
    html_note: "A <span class=\"mono\">div</span> with <span class=\"mono\">role=\"progressbar\"</span>. It takes no input and needs no script: CSS moves it, and reduced motion stops it. It has no track gap, stop dot, thickness or color option.",
    canvas_note: "The canvas ignores density. It draws a wavy indicator flat at 10% or less and at 95% or more. Its flat circular size is 40 dp, not 48 dp, and its wave differs from the HTML one. Its linear indicator has a track gap and, with a value below 100%, a stop dot.",
    canvas_label: "A live upload indicator, with a determinate and an indeterminate one below it",
    code_intro: "Follows the controls above. For a canvas indicator the application gives the time and the reduced motion setting.",
    states_intro: "The HTML version. Only values that options set. There is no disabled or error state, and the component takes no input.",
    states: &STATES,
    follow: &["type", "shape"],
    css: include_str!("states.css"),
    sizes: Some(sizes),
    facts: Some(facts),
    ..PageText::new("Progress indicators")
};
