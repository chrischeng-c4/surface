//! What only the site needs for the Icon button page: the canvas state, the
//! notes, the state cards and the size table. The page does not show this file.

use surface_app::View;
use surface_material::{
    IconButtonKind, IconButtonOptions, IconButtonShape, IconButtonSize, IconButtonWidth,
    MaterialIcon, MaterialSymbol,
};
use surface_material_tokens::components::icon_button as tokens;

use crate::scene::{self, Layout, Message, Scene};
use crate::story::Story;
use crate::template::{Facts, PageText, Selection, Sizes, State};

pub mod code {
    include!(concat!(env!("OUT_DIR"), "/icon-buttons.rs"));
}

/// Name, container, floor with density, icon, square corner and pressed corner.
/// The Size control has all but the last.
const SIZES: [(&str, [f32; 5]); 5] = [
    (
        "Extra small",
        [
            tokens::XS_SIZE,
            tokens::XS_MIN_VISUAL_HEIGHT,
            tokens::XS_ICON_SIZE,
            tokens::XS_SQUARE_CORNER,
            tokens::XS_PRESSED_CORNER,
        ],
    ),
    (
        "Small",
        [
            tokens::SM_SIZE,
            tokens::SM_MIN_VISUAL_HEIGHT,
            tokens::SM_ICON_SIZE,
            tokens::SM_SQUARE_CORNER,
            tokens::SM_PRESSED_CORNER,
        ],
    ),
    (
        "Medium",
        [
            tokens::MD_SIZE,
            tokens::MD_MIN_VISUAL_HEIGHT,
            tokens::MD_ICON_SIZE,
            tokens::MD_SQUARE_CORNER,
            tokens::MD_PRESSED_CORNER,
        ],
    ),
    (
        "Large",
        [
            tokens::LG_SIZE,
            tokens::LG_MIN_VISUAL_HEIGHT,
            tokens::LG_ICON_SIZE,
            tokens::LG_SQUARE_CORNER,
            tokens::LG_PRESSED_CORNER,
        ],
    ),
    (
        "Extra large",
        [
            tokens::XL_SIZE,
            tokens::XL_MIN_VISUAL_HEIGHT,
            tokens::XL_ICON_SIZE,
            tokens::XL_SQUARE_CORNER,
            tokens::XL_PRESSED_CORNER,
        ],
    ),
];

/// The side of the square button, for the chosen size and density.
fn side(selection: &Selection) -> f32 {
    let size = selection.chosen(&crate::stories::icon_buttons::STORY, "size");
    let [container, floor, ..] = SIZES[size].1;
    scene::density(selection).scale_height(container, floor)
}

pub fn layout(selection: &Selection, width: f32) -> Layout {
    let target = side(selection).max(tokens::MIN_TARGET);
    Layout::of(target, target, width)
}

fn options<'a>(id: &'a str, selection: &Selection, disabled: bool) -> IconButtonOptions<'a> {
    let story = &crate::stories::icon_buttons::STORY;
    IconButtonOptions {
        id,
        name: "Favorite",
        description: None,
        kind: [
            IconButtonKind::Standard,
            IconButtonKind::Filled,
            IconButtonKind::Tonal,
            IconButtonKind::Outlined,
        ][selection.chosen(story, "appearance")],
        size: [
            IconButtonSize::ExtraSmall,
            IconButtonSize::Small,
            IconButtonSize::Medium,
            IconButtonSize::Large,
        ][selection.chosen(story, "size")],
        width: IconButtonWidth::Default,
        shape: IconButtonShape::Round,
        disabled,
    }
}

/// The live toggle is controlled: the scene keeps its value. The Type control
/// sets it, and input changes it until that control does.
#[derive(Default)]
pub struct IconButtonsScene {
    live: Option<bool>,
    chosen: usize,
}

impl IconButtonsScene {
    fn selected(&self) -> bool {
        self.live.unwrap_or(self.chosen == 2)
    }
}

impl Scene for IconButtonsScene {
    type Message = Message;
    const STORY: &'static Story = &crate::stories::icon_buttons::STORY;

    fn select(&mut self, selection: &Selection) {
        let chosen = selection.chosen(Self::STORY, "type");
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
            Message::new,
        )
    }

    fn fixed(&self, selection: &Selection, id: &str, disabled: bool) -> Option<View<Message>> {
        let outline = MaterialSymbol::Favorite.icon();
        let toggle = |checked| MaterialIcon::Toggle {
            checked,
            off: outline,
            on: MaterialSymbol::Favorite.filled(),
        };
        let icon = match selection.chosen(Self::STORY, "type") {
            0 => MaterialIcon::Command(outline),
            kind => toggle(kind == 2),
        };
        let options = options(id, selection, disabled);
        scene::theme(selection).icon_button_with_options(options, icon, Message::new(false))
    }
}

fn sizes() -> Sizes {
    let rows = SIZES
        .iter()
        .map(|(name, numbers)| {
            std::iter::once((*name).to_owned())
                .chain(numbers.iter().map(f32::to_string))
                .collect()
        })
        .collect();
    Sizes {
        label: "Icon button sizes",
        intro: "Sizes of the Default width, which is square, in dp. The current size is marked.",
        head: &[
            "Size",
            "Container",
            "Floor with density",
            "Icon",
            "Square corner",
            "Pressed corner",
        ],
        rows,
        control: Some("size"),
        note: String::from("Density lowers the container by 4 dp a step, never below the floor. The minimum touch target is 48. The Size control has no Extra large. The Narrow and Wide widths differ between the two forms, except at Small. The outline is 1 px in HTML; on the canvas it is 2 at Large and 3 at Extra large. Numbers from <span class=\"mono\">crates/surface-material-tokens/src/components/actions.rs</span>."),
    }
}

fn facts(selection: &Selection) -> Facts {
    let size = selection.chosen(&crate::stories::icon_buttons::STORY, "size");
    let (name, [_, _, icon, ..]) = SIZES[size];
    let height = side(selection);
    Facts {
        text: format!(
            "{name}: {height} × {height} dp at density {}, icon {icon} dp.",
            -(selection.density as i32)
        ),
        height,
    }
}

/// The cards follow the appearance and size of the page.
const STATES: [State; 5] = [
    State::new("Enabled", "A command button.", &[]),
    State::new("Toggle off", "selected(false)", &[("type", 1)]),
    State::new("Toggle on", "selected(true)", &[("type", 2)]),
    State::new("Disabled", "disabled(true)", &[("disabled", 1)]),
    State::new(
        "Toggle on and disabled",
        "selected(true) and disabled(true)",
        &[("type", 2), ("disabled", 1)],
    ),
];

pub static TEXT: PageText = PageText {
    html_note: "A native <span class=\"mono\">&lt;button type=\"button\"&gt;</span> named by <span class=\"mono\">aria-label</span>. The command button does nothing until your page gives it an action. The toggle flips only with <span class=\"mono\">surface-elements.js</span> and <span class=\"mono\">data-sm-toggle</span>, and a control change puts it back to the Type value. This version has no <span class=\"mono\">description</span>.",
    canvas_note: "Click the top button, or move to it with Tab and press Enter or Space. A toggle keeps its value until Type changes. The canvas has no link or submit action. Both forms have Extra large, width and shape, but no control here. Some colors and outlines differ from the HTML version, such as an off Filled toggle and an on Tonal toggle.",
    canvas_label: "A live Favorite button, with an enabled and a disabled one below it",
    code_intro: "Follows the controls above. The value of a canvas toggle belongs to the application.",
    states_intro: "The HTML version, with the appearance and size chosen above. Only states that options set. To see hover, focus and pressed, use the previews.",
    states: &STATES,
    follow: &["appearance", "size"],
    sizes: Some(sizes),
    facts: Some(facts),
    ..PageText::new("Icon buttons")
};
