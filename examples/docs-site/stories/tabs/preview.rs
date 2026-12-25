//! What only the site needs for the Tabs page: the canvas state, the notes,
//! the state cards and the size table. The page does not show this file.

use surface_app::{AnimationFrame, AnimationUpdate, FrameInput, FramePress, Queue, View};
use surface_material::{
    shape::LayoutDirection, MaterialSymbol, TabActivation, TabBarInput, TabBarKind, TabBarLayout,
    TabBarMotion, TabBarOptions, TabItem,
};
use surface_material_tokens::components::tabs as tokens;

use crate::scene::{self, Layout, Scene, CAPTION, GAP};
use crate::story::Story;
use crate::template::{Facts, PageText, Selection, Sizes, State};

pub mod code {
    include!(concat!(env!("OUT_DIR"), "/tabs.rs"));
}

const ITEMS: [(&str, &str, MaterialSymbol); 3] = [
    ("general", "General", MaterialSymbol::Settings),
    ("billing", "Billing", MaterialSymbol::Mail),
    ("team", "Team", MaterialSymbol::Person),
];
/// The IDs of the two fixed tab bars, as the template passes them.
const BARS: [&str; 2] = ["state-enabled", "state-disabled"];
/// Height of the panel: one line of 16 px text in 16 px of padding, with room
/// for a second line on a narrow canvas.
const PANEL: f32 = 80.;

const PAGE: &Story = &crate::stories::tabs::STORY;

fn bar_height(selection: &Selection) -> f32 {
    let primary_icons =
        selection.chosen(PAGE, "icons") == 1 && selection.chosen(PAGE, "appearance") == 0;
    let (height, floor) = if primary_icons {
        (
            tokens::ICON_LABEL_HEIGHT,
            tokens::ICON_LABEL_MIN_VISUAL_HEIGHT,
        )
    } else {
        (tokens::HEIGHT, tokens::MIN_VISUAL_HEIGHT)
    };
    scene::density(selection).scale_height(height, floor)
}

/// The three tab bars are one below the other, at the full width.
pub fn layout(selection: &Selection, _width: f32) -> Layout {
    // A bar keeps the 48 dp touch target.
    let bar = bar_height(selection).max(48.);
    let fixed = CAPTION + 4. + bar;
    Layout {
        height: GAP + bar + PANEL + GAP + 1. + GAP + 2. * fixed + GAP + GAP,
        stacked: true,
    }
}

#[derive(Clone)]
pub enum Message {
    Select(&'static str),
    Input(TabBarInput),
}

fn key(id: &str) -> &'static str {
    ITEMS
        .iter()
        .find(|item| item.0 == id)
        .map_or(ITEMS[0].0, |item| item.0)
}

fn options<'a>(
    id: &'a str,
    selected: &'a str,
    width: f32,
    selection: &Selection,
) -> TabBarOptions<'a> {
    TabBarOptions {
        id,
        name: "Settings",
        kind: if selection.chosen(PAGE, "appearance") == 1 {
            TabBarKind::Secondary
        } else {
            TabBarKind::Primary
        },
        layout: TabBarLayout::Fixed,
        direction: LayoutDirection::LeftToRight,
        available_width: width,
        text_scale: 1.,
        selected: Some(selected),
        activation: if selection.chosen(PAGE, "activation") == 1 {
            TabActivation::Automatic
        } else {
            TabActivation::Manual
        },
    }
}

/// The live tabs are controlled: the scene keeps the selected one, and the
/// indicator motion.
pub struct TabsScene {
    selected: &'static str,
    width: f32,
    motion: TabBarMotion,
    /// The indicator of each fixed tab bar. A bar draws it from its motion.
    pictures: [TabBarMotion; 2],
    queue: Option<Queue<scene::Message>>,
}

impl Default for TabsScene {
    fn default() -> Self {
        Self {
            selected: ITEMS[0].0,
            // Replaced by the size of the canvas before the first frame.
            width: 320.,
            motion: TabBarMotion::default(),
            pictures: Default::default(),
            queue: None,
        }
    }
}

impl TabsScene {
    /// The message that selects the tab `id`.
    pub fn choose(id: &str) -> scene::Message {
        scene::Message::new(Message::Select(key(id)))
    }
}

impl Scene for TabsScene {
    type Message = scene::Message;
    const STORY: &'static Story = &crate::stories::tabs::STORY;
    const CAPTIONS: [&'static str; 2] = ["Enabled", "With a disabled tab"];

    fn select(&mut self, selection: &Selection) {
        if selection.chosen(PAGE, "disabled") == 1 && self.selected == ITEMS[2].0 {
            self.selected = ITEMS[0].0;
        }
    }

    fn update(&mut self, message: scene::Message) {
        // A fixed layout does not scroll, so no drag arrives.
        if let Some(Message::Select(id)) = message.get() {
            self.selected = id;
        }
    }

    fn attach_queue(&mut self, queue: Queue<scene::Message>) {
        self.queue = Some(queue);
    }

    fn resize(&mut self, width: f32, _height: f32) -> bool {
        let width = (width - 2. * GAP).max(3. * 48.);
        let changed = width != self.width;
        self.width = width;
        changed
    }

    fn live(&self, selection: &Selection) -> View<scene::Message> {
        // The disabled tab is never the selected one.
        let selected = if selection.chosen(PAGE, "disabled") == 1 && self.selected == ITEMS[2].0 {
            ITEMS[0].0
        } else {
            self.selected
        };
        code::canvas(
            selection.canvas_index(Self::STORY),
            selected,
            self.width,
            &self.motion,
            Self::choose,
            |input| scene::Message::new(Message::Input(input)),
        )
    }

    fn fixed(
        &self,
        selection: &Selection,
        id: &str,
        disabled: bool,
    ) -> Option<View<scene::Message>> {
        let selected = format!("{id}-general");
        let ids = ITEMS.map(|item| (format!("{id}-{}", item.0), format!("{id}-panel-{}", item.0)));
        let icons = selection.chosen(PAGE, "icons") == 1;
        let items = ITEMS.iter().zip(&ids).map(|(item, (tab, panel))| TabItem {
            id: tab,
            label: item.1,
            name: None,
            icon: icons.then(|| item.2.icon().clone()),
            disabled: disabled && item.0 == ITEMS[2].0,
            panel_id: panel,
            on_select: scene::Message::new(Message::Select(item.0)),
        });
        scene::theme(selection).tab_bar(
            options(id, &selected, self.width, selection),
            items,
            &self.pictures[usize::from(disabled)],
            |input| scene::Message::new(Message::Input(input)),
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
        let Some(queue) = &self.queue else {
            return AnimationUpdate::default();
        };
        let options = options("settings", self.selected, self.width, selection);
        let rebuild = self.motion.observe_interaction(
            options,
            &frame,
            input,
            press.map(|press| press.id),
            hovered,
        );
        let mut update = self.motion.advance(options, &frame, queue);
        update.rebuild |= rebuild;
        for (id, motion) in BARS.iter().zip(&mut self.pictures) {
            let selected = format!("{id}-general");
            let options = self::options(id, &selected, self.width, selection);
            update.request_next |= motion.advance(options, &frame, queue).request_next;
        }
        update
    }
}

fn sizes() -> Sizes {
    Sizes::fixed(
        "Tabs sizes",
        "Fixed sizes. Secondary stays 48 high with icons.",
        "crates/surface-material-tokens/src/components/navigation.rs",
        &[
            ("Height", tokens::HEIGHT),
            (
                "Height with icon and label, Primary",
                tokens::ICON_LABEL_HEIGHT,
            ),
            ("Primary indicator", tokens::PRIMARY_INDICATOR_HEIGHT),
            ("Secondary indicator", tokens::SECONDARY_INDICATOR_HEIGHT),
            ("Icon", tokens::ICON_SIZE),
        ],
    )
}

fn facts(selection: &Selection) -> Facts {
    let height = bar_height(selection);
    let mut text = format!(
        "Tabs {height} dp high at density {}.",
        -(selection.density as i32)
    );
    // A canvas tab with an icon is no lower than its icon, label and padding.
    let least = if selection.chosen(PAGE, "appearance") == 1 {
        40.
    } else {
        64.
    };
    if selection.chosen(PAGE, "icons") == 1 && height < least {
        text.pop();
        text += &format!(" in the HTML version, and {least} dp high on the canvas.");
    }
    if selection.chosen(PAGE, "badge") == 1 {
        text += " The badge shows in the HTML version only.";
    }
    if selection.chosen(PAGE, "activation") == 1 {
        text += " Activation changes the canvas version only.";
    }
    Facts { text, height }
}

const STATES: [State; 2] = [
    State::new("Default", "The first tab is active.", &[]),
    State::new(
        "Disabled tab",
        "disabled(true) on the Team tab.",
        &[("disabled", 1)],
    ),
];

pub static TEXT: PageText = PageText {
    html_note: "Arrow keys move and select at once. With JavaScript off the chosen tab and its panel show; the other tabs do not switch. Use links for tabs that must switch then.",
    canvas_note: "Click a tab, or move to the tabs with Tab and use the arrow keys. With Manual activation, Enter or Space selects. The canvas draws badges only with <span class=\"mono\">tab_bar_with_badges</span>. Its Scrollable layout is not shown here.",
    canvas_label: "Live settings tabs with a panel, then an enabled tab bar and one with a disabled tab",
    code_intro: "Follows the controls above. The selected tab of a canvas tab bar belongs to the application.",
    states_intro: "The HTML version. Only states that options set. To see hover, focus and pressed, use the previews.",
    states: &STATES,
    follow: &["appearance", "icons", "badge"],
    css: include_str!("states.css"),
    sizes: Some(sizes),
    facts: Some(facts),
    ..PageText::new("Tabs")
};
