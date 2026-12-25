//! What only the site needs for the Select page: the canvas state, the notes,
//! the state cards and the size table. The page does not show this file.

use surface_app::{AnimationFrame, AnimationUpdate, FrameInput, FramePress, View};
use surface_material::{SelectAppearance, SelectMeasurement, SelectOption, SelectOptions};
use surface_material_tokens::components::{menu, select as tokens};

use crate::scene::{self, Layout, Scene, GAP};
use crate::story::Story;
use crate::template::{Facts, PageText, Selection, Sizes, State};

pub mod code {
    include!(concat!(env!("OUT_DIR"), "/select.rs"));
}

const PAGE: &Story = &crate::stories::select::STORY;
/// The line below the face: one line of Body Small and its padding.
const BELOW: f32 = 24.;
/// The popup of the three options at Standard density, the highest one.
const POPUP: f32 = 2. * menu::CONTAINER_PADDING_BLOCK + 3. * tokens::OPTION_HEIGHT;

fn face(selection: &Selection) -> f32 {
    scene::density(selection).scale_height(tokens::HEIGHT, tokens::MIN_VISUAL_HEIGHT)
}

pub fn layout(selection: &Selection, width: f32) -> Layout {
    let face = face(selection);
    let below = if selection.chosen(PAGE, "supporting") == 0 {
        0.
    } else {
        BELOW
    };
    let base = Layout::of(face + below, tokens::DEFAULT_WIDTH, width);
    // The stage centers its content, so room below the live field takes twice
    // its height. The popup needs a gap of 4 above it and 8 below it, and 16
    // is to spare.
    let content = base.height - 2. * GAP;
    let open = 2. * (face + 4. + POPUP + 8.) - content + 16.;
    Layout {
        height: base.height.max(open),
        ..base
    }
}

#[derive(Clone)]
pub enum Message {
    Open(bool),
    Pick(String),
}

/// The application keeps the value, the open state and the measurement of the
/// popup. The Value control sets the value, and input changes it until that
/// control does.
pub struct SelectScene {
    open: bool,
    picked: Option<String>,
    chosen: usize,
    measurement: SelectMeasurement,
    selection: Option<Selection>,
    width: f32,
}

impl Default for SelectScene {
    fn default() -> Self {
        Self {
            open: false,
            picked: None,
            chosen: 0,
            measurement: SelectMeasurement::new(),
            selection: None,
            width: tokens::DEFAULT_WIDTH,
        }
    }
}

impl Scene for SelectScene {
    type Message = scene::Message;
    const STORY: &'static Story = &crate::stories::select::STORY;

    fn select(&mut self, selection: &Selection) {
        let chosen = selection.chosen(Self::STORY, "value");
        if chosen != self.chosen {
            (self.chosen, self.picked) = (chosen, None);
        }
        // A change of a control closes the popup. A new size does not.
        if self.selection.as_ref() != Some(selection) {
            self.open = false;
            self.selection = Some(selection.clone());
        }
    }

    fn update(&mut self, message: scene::Message) {
        match message.get() {
            Some(Message::Open(open)) => self.open = open,
            Some(Message::Pick(id)) => {
                self.picked = Some(id);
                self.open = false;
            }
            None => {}
        }
    }

    fn resize(&mut self, width: f32, _height: f32) -> bool {
        let width = (width - 2. * GAP).clamp(0., tokens::DEFAULT_WIDTH);
        let changed = width != self.width;
        self.width = width;
        changed
    }

    fn live(&self, selection: &Selection) -> View<scene::Message> {
        let selected = self
            .picked
            .as_deref()
            .or((self.chosen == 1).then_some("weekly"));
        code::canvas(
            selection.canvas_index(Self::STORY),
            self.width,
            selected,
            self.open,
            |open| scene::Message::new(Message::Open(open)),
            |id| scene::Message::new(Message::Pick(id.to_owned())),
            &self.measurement,
        )
    }

    fn fixed(
        &self,
        selection: &Selection,
        id: &str,
        disabled: bool,
    ) -> Option<View<scene::Message>> {
        let selected = (selection.chosen(PAGE, "value") == 1).then_some("weekly");
        let mut options = SelectOptions::new(id, "Report period")
            .with_placeholder("Choose a period")
            .with_selected(selected)
            .with_disabled(disabled)
            .with_width(self.width);
        if selection.chosen(PAGE, "appearance") == 1 {
            options.appearance = SelectAppearance::Filled;
        }
        match selection.chosen(PAGE, "supporting") {
            1 => options.supporting_text = Some("Sent by email."),
            2 => options.error = Some("Choose a report period"),
            _ => {}
        }
        let items = [
            SelectOption::new("daily", "Daily"),
            SelectOption::new("weekly", "Weekly"),
            SelectOption::new("monthly", "Monthly")
                .with_disabled(selection.chosen(PAGE, "option") == 1),
        ];
        // A fixed field takes no input and stays closed.
        let close = scene::Message::new(Message::Open(false));
        Some(scene::theme(selection).select(
            options,
            items,
            close.clone(),
            |_| close.clone(),
            close.clone(),
            &SelectMeasurement::new(),
        ))
    }

    fn advance(
        &mut self,
        _selection: &Selection,
        frame: AnimationFrame<'_>,
        _input: FrameInput<'_>,
        _press: Option<FramePress<'_>>,
        _hovered: Option<&str>,
    ) -> AnimationUpdate {
        self.measurement.advance("period", &frame)
    }
}

fn sizes() -> Sizes {
    Sizes::fixed(
        "Select sizes",
        "Fixed sizes. A select has no size option, and the HTML field takes the width of its container.",
        "crates/surface-material-tokens/src/components/inputs.rs",
        &[
            ("Face height", tokens::HEIGHT),
            ("Width, canvas default", tokens::DEFAULT_WIDTH),
            ("Side padding", tokens::PADDING_INLINE),
            ("Icon", tokens::ICON_SIZE),
            ("Corner radius", tokens::CORNER_RADIUS),
            ("Option height, canvas", tokens::OPTION_HEIGHT),
            ("Border", tokens::BORDER_WIDTH_REST),
            (
                "Border when open, canvas Outlined",
                tokens::BORDER_WIDTH_FOCUSED,
            ),
        ],
    )
}

fn facts(selection: &Selection) -> Facts {
    let height = face(selection);
    let mut text = format!(
        "Canvas face {height} dp high at density {}. The HTML field keeps its height at each density.",
        -(selection.density as i32)
    );
    if selection.chosen(PAGE, "icon") == 1 {
        text += " Leading icon changes the HTML version only.";
    }
    Facts {
        text,
        height: tokens::HEIGHT,
    }
}

const STATES: [State; 4] = [
    State::new("Enabled", "The default.", &[]),
    State::new("Selected", "selected_value(..)", &[("value", 1)]),
    State::new(
        "Error",
        "error(..). The text replaces the supporting text.",
        &[("supporting", 2)],
    ),
    State::new(
        "Disabled",
        "disabled(true). No error styling.",
        &[("disabled", 1)],
    ),
];

pub static TEXT: PageText = PageText {
    html_note: "Native <span class=\"mono\">&lt;select&gt;</span>. The browser draws the open list. With JavaScript off it works the same.",
    canvas_note: "Press the field. The application keeps the value and the open state. The canvas has no leading icon, option groups, <span class=\"mono\">required</span>, name or form value. A disabled canvas select keeps its error text, without the error color.",
    canvas_label: "A live Report period select, with an enabled and a disabled one below it",
    code_intro: "Follows the controls above. The value and the open state of a canvas select belong to the application.",
    states_intro: "The HTML version. Only states that options set. To see focus and the open list, use the previews.",
    states: &STATES,
    follow: &["appearance"],
    css: include_str!("states.css"),
    sizes: Some(sizes),
    facts: Some(facts),
    ..PageText::new("Select")
};
