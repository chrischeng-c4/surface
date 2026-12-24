//! What only the site needs for the Menus page: the canvas state, the notes
//! and the size table. The page does not show this file.

use surface::{Align, Length, Node, Role, Style};
use surface_app::{AnimationFrame, AnimationUpdate, FrameInput, FramePress, View};
use surface_material::{ButtonOptions, CommandMenuMeasurement};
use surface_material_tokens::components::menu as tokens;

use crate::scene::{self, Layout, Scene, GAP};
use crate::story::Story;
use crate::template::{Facts, Overlay, PageText, Selection, Sizes};

pub mod code {
    include!(concat!(env!("OUT_DIR"), "/menus.rs"));
}

const PAGE: &Story = &crate::stories::menus::STORY;
const TRIGGER: &str = "actions-trigger";
/// Both panes keep this height, so that the page does not move when a menu
/// opens above or below its trigger.
const PANE: f32 = 440.;

pub fn layout(_selection: &Selection, _width: f32) -> Layout {
    Layout {
        height: PANE,
        stacked: false,
    }
}

#[derive(Clone)]
pub enum Message {
    Toggle,
    Close,
}

/// The application keeps the open state and the measurement of the menu.
#[derive(Default)]
pub struct MenusScene {
    open: bool,
    measurement: CommandMenuMeasurement,
    selection: Option<Selection>,
}

impl Scene for MenusScene {
    type Message = scene::Message;
    const STORY: &'static Story = &crate::stories::menus::STORY;

    fn select(&mut self, selection: &Selection) {
        // A change of a control closes the menu. A new size does not.
        if self.selection.as_ref() != Some(selection) {
            self.open = false;
            self.selection = Some(selection.clone());
        }
    }

    fn update(&mut self, message: scene::Message) {
        self.open = matches!(message.get(), Some(Message::Toggle)) && !self.open;
    }

    fn live(&self, selection: &Selection) -> View<scene::Message> {
        let trigger = scene::theme(selection)
            .button_with_options(
                ButtonOptions::new(TRIGGER, "Actions", 96.),
                scene::Message::new(Message::Toggle),
            )
            .expect("valid button");
        let menu = code::canvas(
            selection.canvas_index(Self::STORY),
            self.open,
            trigger,
            |_| scene::Message::new(Message::Close),
            scene::Message::new(Message::Close),
            &self.measurement,
        );
        // At the start of the pane, where the menu has room on its right.
        let row = Node::new(Role::Group, "Menu").styled(
            Style::row()
                .width(Length::Percent(1.))
                .padding(GAP)
                .align(Align::Center),
        );
        View::new(row).children([menu])
    }

    fn fixed(&self, _: &Selection, _: &str, _: bool) -> Option<View<scene::Message>> {
        None
    }

    fn advance(
        &mut self,
        _selection: &Selection,
        frame: AnimationFrame<'_>,
        _input: FrameInput<'_>,
        _press: Option<FramePress<'_>>,
        _hovered: Option<&str>,
    ) -> AnimationUpdate {
        self.measurement.advance("actions", TRIGGER, &frame)
    }
}

fn sizes() -> Sizes {
    Sizes::fixed(
        "Menu sizes",
        "Fixed sizes. A menu has no size option.",
        "crates/surface-material-tokens/src/components/containment.rs",
        &[
            ("Item height", tokens::ITEM_HEIGHT),
            ("Minimum width", tokens::MIN_WIDTH),
            ("Maximum width", tokens::MAX_WIDTH),
            ("Maximum height", tokens::MAX_HEIGHT),
            ("Icon", tokens::ICON_SIZE),
            ("Corner radius", tokens::CORNER_RADIUS),
        ],
    )
}

fn facts(selection: &Selection) -> Facts {
    let height =
        scene::density(selection).scale_height(tokens::ITEM_HEIGHT, tokens::MIN_VISUAL_HEIGHT);
    let mut text = format!(
        "Item {height} dp high at density {}, width {} to {}.",
        -(selection.density as i32),
        tokens::MIN_WIDTH,
        tokens::MAX_WIDTH,
    );
    let marked: Vec<&str> = [
        (selection.chosen(PAGE, "shortcut"), "shortcut text"),
        (selection.chosen(PAGE, "placement"), "placement"),
    ]
    .into_iter()
    .filter(|(chosen, _)| *chosen != 0)
    .map(|(_, name)| name)
    .collect();
    if !marked.is_empty() {
        text += &format!(" HTML version only: {}.", marked.join(", "));
    }
    Facts { text, height }
}

pub static TEXT: PageText = PageText {
    html_note: "Press Actions. Escape closes the menu and focus goes back to the button. With JavaScript off the menu shows open below the button. The items of this menu then do nothing: they need a script. Link and submit items would work.",
    canvas_note: "Press Actions. The canvas places the menu itself, draws no shortcut text, and its items send a message: no link or form submit. <span class=\"mono\">command_menu</span> has no typeahead.",
    canvas_label: "A button that opens a menu of actions",
    code_intro: "Follows the controls above. The open state of a canvas menu belongs to the application.",
    // The HTML trigger stands where the menu has room: at the side that the
    // placement names.
    css: "#html-preview:has(.sm-menu){justify-content:flex-start}#html-preview:has(:is(.sm-menu--bottom-end,.sm-menu--top-end)){justify-content:flex-end}#html-preview .sm-menu-host{display:block;margin:0 16px}",
    sizes: Some(sizes),
    facts: Some(facts),
    overlay: Some(Overlay {
        open: code::open_node,
        trigger: None,
        trigger_note: "",
    }),
    ..PageText::new("Menus")
};
