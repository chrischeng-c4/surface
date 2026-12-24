//! What only the site needs for the Button page: the canvas state, the notes,
//! the state cards and the size table. The page does not show this file.

use surface_app::View;
use surface_material::ButtonOptions;
use surface_material_tokens::components::button as tokens;

use crate::scene::{self, Layout, Message, Scene};
use crate::story::Story;
use crate::template::{Facts, PageText, Selection, Sizes, State};

pub mod code {
    include!(concat!(env!("OUT_DIR"), "/buttons.rs"));
}

#[derive(Clone)]
pub struct Pressed;

const TOKENS: [tokens::ButtonSizeMetrics; 5] = [
    tokens::EXTRA_SMALL,
    tokens::SMALL,
    tokens::MEDIUM,
    tokens::LARGE,
    tokens::EXTRA_LARGE,
];
const NAMES: [&str; 5] = ["Extra small", "Small", "Medium", "Large", "Extra large"];
const TYPES: [&str; 5] = [
    "Label Large",
    "Label Large",
    "Title Medium",
    "Headline Small",
    "Headline Large",
];
/// Label width of "Save" at each size, in dp, as the boards measure it.
const LABEL: [f32; 5] = [32.2, 32.2, 36.3, 50.8, 67.9];

pub fn layout(selection: &Selection, width: f32) -> Layout {
    let size = selection.chosen(&crate::stories::buttons::STORY, "size");
    let tokens = TOKENS[size];
    // Density takes 4 dp a step. The layout keeps at least the hit target.
    let button = (tokens.min_height - 4. * selection.density as f32).max(48.);
    let wide = LABEL[size] + 2. * (tokens.side_padding + tokens.border_width);
    Layout::of(button, wide, width)
}

#[derive(Default)]
pub struct ButtonScene;

impl Scene for ButtonScene {
    type Message = Message;
    const STORY: &'static Story = &crate::stories::buttons::STORY;

    fn live(&self, selection: &Selection) -> View<Message> {
        code::canvas(selection.canvas_index(Self::STORY), Message::new(Pressed))
    }

    /// The live button's options with another ID.
    fn fixed(&self, selection: &Selection, id: &str, disabled: bool) -> Option<View<Message>> {
        use surface_material::{ButtonAppearance, ButtonShape, ButtonSize};
        let mut options = ButtonOptions::new(id, "Save", 240.);
        options.appearance = [
            ButtonAppearance::Elevated,
            ButtonAppearance::Filled,
            ButtonAppearance::Tonal,
            ButtonAppearance::Outlined,
            ButtonAppearance::Text,
        ][selection.chosen(Self::STORY, "variant")];
        options.size = [
            ButtonSize::ExtraSmall,
            ButtonSize::Small,
            ButtonSize::Medium,
            ButtonSize::Large,
            ButtonSize::ExtraLarge,
        ][selection.chosen(Self::STORY, "size")];
        options.shape =
            [ButtonShape::Round, ButtonShape::Square][selection.chosen(Self::STORY, "shape")];
        options.disabled = disabled;
        scene::theme(selection).button_with_options(options, Message::new(Pressed))
    }
}

fn floor(size: tokens::ButtonSizeMetrics) -> f32 {
    (size.min_height - 12.).max(tokens::MIN_VISUAL_HEIGHT)
}

/// The numbers of one size, in the order of the table.
fn numbers(size: tokens::ButtonSizeMetrics) -> [f32; 8] {
    [
        size.min_height,
        floor(size),
        size.side_padding,
        size.icon_size,
        size.gap,
        size.square_corner,
        size.pressed_corner,
        size.border_width,
    ]
}

fn sizes() -> Sizes {
    let rows = TOKENS
        .iter()
        .zip(NAMES)
        .zip(TYPES)
        .map(|((size, name), kind)| {
            std::iter::once(name.to_owned())
                .chain(numbers(*size).iter().map(f32::to_string))
                .chain(std::iter::once(kind.to_owned()))
                .collect()
        })
        .collect();
    Sizes {
        label: "Expressive button sizes",
        intro: "Expressive sizes, in dp. The current size is marked.",
        head: &[
            "Size",
            "Height",
            "Height floor with density",
            "Side padding",
            "Icon",
            "Gap",
            "Square corner",
            "Pressed corner",
            "Border",
            "Type",
        ],
        rows,
        control: Some("size"),
        note: String::from("Density lowers the height by 4 dp a step: 0, -1, -2, -3 give 0, -4, -8, -12 dp, never below the floor. In HTML, Extra small and Small stop at 30 px at density -3, because the label sets the height. Baseline has one size: minimum height 40, icon 18, gap 8, Label Large, border 1."),
    }
}

/// `{h}` stands for the height that the page measures.
fn facts(selection: &Selection) -> Facts {
    let size = selection.chosen(&crate::stories::buttons::STORY, "size");
    let [base, floor, side, icon, gap, square, pressed, border] = numbers(TOKENS[size]);
    let (name, kind) = (NAMES[size], TYPES[size]);
    Facts {
        text: format!(
            "{name}: {{h}} dp tall in HTML (base {base}, floor {floor}), side padding {side}, icon {icon}, gap {gap}, square corner {square}, pressed corner {pressed}, border {border}, {kind}."
        ),
        height: base,
    }
}

/// The cards follow the variant, size and shape of the page.
const STATES: [State; 5] = [
    State::new("Enabled", "Resting look.", &[]),
    State::new(
        "Hover",
        "State layer 8%. Elevated and Tonal add a shadow level.",
        &[],
    )
    .forced("is-hover"),
    State::new(
        "Focus",
        "State layer 10% and a 3 px ring with a 2 px gap.",
        &[],
    )
    .forced("is-focus"),
    State::new(
        "Pressed",
        "State layer 10%. The corner shrinks to the pressed corner.",
        &[],
    )
    .forced("sm-button--pressing"),
    State::new(
        "Disabled",
        "Container On Surface at 10%. Label at 38%. No shadow.",
        &[("disabled", 1)],
    ),
];

pub static TEXT: PageText = PageText {
    title: "Button",
    element: "<button>",
    html_note: "",
    canvas_note: "One canvas, drawn by <span class=\"mono\">surface-material</span>. Hover the top button, move to it with Tab, or press it to see its states.",
    canvas_label: "A live Save button, with an enabled and a disabled Save button below it",
    code_intro: "Follows the variant, size, shape, density, theme and disabled switch above. The theme of the HTML version is CSS, so only the canvas code names it.",
    states_intro: "The HTML version, with the variant, size, shape, density and theme chosen above. To see these states on WebGPU, use the button in the WebGPU preview.",
    states: &STATES,
    follow: &["variant", "size", "shape"],
    card_value: "",
    css: include_str!("states.css"),
    sizes: Some(sizes),
    facts: Some(facts),
    overlay: None,
};
