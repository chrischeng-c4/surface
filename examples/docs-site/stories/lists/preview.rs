//! What only the site needs for the List page: the canvas state, the notes,
//! the state cards and the size table. The page does not show this file.

use surface::{Length, Node, Role, Style};
use surface_app::View;
use surface_material::{
    shape::LayoutDirection, ListItem, ListLines, ListMode, ListOptions, ListStyle, MaterialSymbol,
    MultiSelectListOptions,
};
use surface_material_tokens::components::list as tokens;

use crate::scene::{self, Layout, Message, Scene, CAPTION, GAP};
use crate::story::Story;
use crate::template::{Facts, PageText, Selection, Sizes, State};

pub mod code {
    include!(concat!(env!("OUT_DIR"), "/lists.rs"));
}

const PAGE: &Story = &crate::stories::lists::STORY;

/// ID, headline, supporting text and icon of each row.
const ROWS: [(&str, &str, &str, MaterialSymbol); 3] = [
    (
        "profile",
        "Profile",
        "Name and photo",
        MaterialSymbol::Person,
    ),
    (
        "messages",
        "Messages",
        "From your team",
        MaterialSymbol::Mail,
    ),
    (
        "preferences",
        "Preferences",
        "Language and theme",
        MaterialSymbol::Settings,
    ),
];
/// Width of each list on the canvas. A list fills the width that it gets.
const WIDTH: f32 = 280.;
/// Gap between two segmented rows of the canvas list.
const SEGMENT_GAP: f32 = 2.;

/// The minimum height of a row at the chosen lines and density.
fn row_height(selection: &Selection) -> f32 {
    let (height, floor) = match selection.chosen(PAGE, "lines") {
        0 => (tokens::ONE_LINE_HEIGHT, tokens::ONE_LINE_MIN_VISUAL_HEIGHT),
        1 => (tokens::TWO_LINE_HEIGHT, tokens::TWO_LINE_MIN_VISUAL_HEIGHT),
        _ => (
            tokens::THREE_LINE_HEIGHT,
            tokens::THREE_LINE_MIN_VISUAL_HEIGHT,
        ),
    };
    scene::density(selection).scale_height(height, floor)
}

/// The height of one canvas list.
fn list_height(selection: &Selection) -> f32 {
    // At a high density the text and its padding are higher than the minimum.
    let text = [24., 45., 62.][selection.chosen(PAGE, "lines")];
    let row = row_height(selection).max(text + 20.);
    let gaps = if selection.chosen(PAGE, "style") == 1 {
        2. * SEGMENT_GAP
    } else {
        0.
    };
    3. * row + gaps
}

pub fn layout(selection: &Selection, width: f32) -> Layout {
    let list = list_height(selection);
    let stacked = width < 2. * WIDTH + 3. * GAP;
    let fixed = CAPTION + 4. + list;
    let pair = if stacked { 2. * fixed + GAP } else { fixed };
    Layout {
        height: GAP + list + GAP + 1. + GAP + pair + GAP,
        stacked,
    }
}

/// A list in a column of a fixed width.
fn column(list: View<Message>) -> View<Message> {
    let node = Node::new(Role::Group, "List column")
        .styled(Style::column().width(Length::Px(WIDTH)).shrink(0.));
    View::new(node).children([list])
}

/// The rows that are selected when the Mode control changes.
fn first_choice(mode: usize) -> [bool; 3] {
    [true, mode == 3, false]
}

/// The application keeps the choice of the live list. A change of Mode resets
/// it.
#[derive(Default)]
pub struct ListsScene {
    mode: Option<usize>,
    selected: [bool; 3],
}

impl Scene for ListsScene {
    type Message = scene::Message;
    const STORY: &'static Story = &crate::stories::lists::STORY;
    const CAPTIONS: [&'static str; 2] = ["Enabled", "With a disabled row"];

    fn select(&mut self, selection: &Selection) {
        let mode = selection.chosen(PAGE, "mode");
        if self.mode != Some(mode) {
            (self.mode, self.selected) = (Some(mode), first_choice(mode));
        }
    }

    fn update(&mut self, message: Message) {
        let Some(id) = message.get::<&'static str>() else {
            return;
        };
        let Some(at) = ROWS.iter().position(|row| row.0 == id) else {
            return;
        };
        match self.mode {
            Some(2) => self.selected = [at == 0, at == 1, at == 2],
            Some(3) => self.selected[at] = !self.selected[at],
            _ => {}
        }
    }

    fn live(&self, selection: &Selection) -> View<Message> {
        let selected = |id: &str| {
            ROWS.iter()
                .zip(self.selected)
                .any(|(row, selected)| selected && row.0 == id)
        };
        column(code::canvas(
            selection.canvas_index(Self::STORY),
            &selected,
            Message::new,
        ))
    }

    fn fixed(&self, selection: &Selection, id: &str, disabled: bool) -> Option<View<Message>> {
        let style = if selection.chosen(PAGE, "style") == 1 {
            ListStyle::Segmented
        } else {
            ListStyle::Standard
        };
        let mode = selection.chosen(PAGE, "mode");
        let lines = selection.chosen(PAGE, "lines");
        let icons = selection.chosen(PAGE, "icons") == 1;
        let ids = ROWS.map(|row| format!("{id}-{}", row.0));
        let items = ROWS.iter().zip(&ids).map(|(row, row_id)| ListItem {
            id: row_id,
            headline: row.1,
            overline: (lines == 2).then_some("Account"),
            supporting: (lines > 0).then_some(row.2),
            leading: icons.then(|| row.3.icon()),
            trailing: (row.0 == "messages").then_some("3"),
            lines: [ListLines::One, ListLines::Two, ListLines::Three][lines],
            disabled: disabled && row.0 == "preferences",
            on_activate: Some(Message::new(row.0)),
        });
        let theme = scene::theme(selection);
        let direction = LayoutDirection::LeftToRight;
        let chosen = |row: &str| {
            ids.iter()
                .zip(first_choice(mode))
                .any(|(id, selected)| selected && row == id)
        };
        let list = if mode == 3 {
            theme.multi_select_list(
                MultiSelectListOptions {
                    id,
                    name: "Account",
                    style,
                    direction,
                    is_selected: &chosen,
                },
                items,
            )
        } else {
            let mode = match mode {
                0 => ListMode::Passive,
                1 => ListMode::Action,
                _ => ListMode::SingleSelect {
                    selected_id: Some(&ids[0]),
                },
            };
            theme.list(
                ListOptions {
                    id,
                    name: "Account",
                    style,
                    mode,
                    direction,
                },
                items,
            )
        };
        Some(column(list))
    }
}

fn sizes() -> Sizes {
    let mut sizes = Sizes::fixed(
        "List sizes",
        "Fixed sizes. A list has no size option.",
        "crates/surface-material-tokens/src/components/containment.rs",
        &[
            ("Row height, one line", tokens::ONE_LINE_HEIGHT),
            ("Row height, two lines", tokens::TWO_LINE_HEIGHT),
            ("Row height, three lines", tokens::THREE_LINE_HEIGHT),
            ("Side padding", tokens::PADDING_INLINE),
            ("Slot gap, HTML", tokens::GAP),
            ("Slot gap, canvas", 12.),
            ("Icon, HTML, set by the sample", tokens::LEADING_ICON_SIZE),
            ("Icon, canvas", 20.),
            ("Segment gap, HTML", 4.),
            ("Segment gap, canvas", SEGMENT_GAP),
        ],
    );
    sizes.note = "Row heights, side padding, and the HTML slot gap come from <span class=\"mono\">crates/surface-material-tokens/src/components/containment.rs</span>. The list CSS gives a leading icon no size: the sample sets its width and height to the token. The canvas slot gap, icon and segment gap come from <span class=\"mono\">crates/surface-material/src/list.rs</span>, and the HTML segment gap from <span class=\"mono\">crates/surface-material-html/assets/css/list.css</span>.".to_owned();
    sizes
}

fn facts(selection: &Selection) -> Facts {
    let height = row_height(selection);
    let mut text = format!(
        "Rows at least {height} dp high at density {}.",
        -(selection.density as i32)
    );
    if selection.chosen(PAGE, "mode") > 1 {
        text += " The HTML version draws no radio or checkbox mark.";
    }
    Facts { text, height }
}

const STATES: [State; 4] = [
    State::new(
        "Action rows",
        "action(ListItemAction::Submit(..)) on each row.",
        &[("mode", 1)],
    ),
    State::new(
        "Selected",
        "selection(ListSelection::Single) and selected(true).",
        &[("mode", 2)],
    ),
    State::new(
        "Multiple selected",
        "selection(ListSelection::Multiple) and two selected rows.",
        &[("mode", 3)],
    ),
    State::new(
        "Disabled row",
        "disabled(true) on the Preferences row.",
        &[("mode", 1), ("disabled", 1)],
    ),
];

pub static TEXT: PageText = PageText {
    html_note: "A native <span class=\"mono\">&lt;ul&gt;</span>. Action rows are submit buttons, which work in a form with JavaScript off. Selection needs <span class=\"mono\">surface-elements.js</span>: arrow keys move, and a click, Enter or Space selects. A selected row changes its fill, with no radio or checkbox mark. The selection has no form value.",
    canvas_note: "In a select mode, click a row, or move into the list with Tab, use the arrow keys and press Enter or Space. The actions of this example do nothing. Canvas rows have no link or form submit.",
    canvas_label: "A live Account list, then an enabled list and one with a disabled row",
    code_intro: "Follows the controls above. The choice of a canvas list belongs to the application.",
    states_intro: "The HTML version. Only states that options set, with the style, lines and icons of the controls above. To see hover, focus and pressed, use the previews.",
    states: &STATES,
    follow: &["style", "lines", "icons"],
    // A list is as wide as its box, and these boxes fit their content.
    css: "#html-preview .sm-list-host,.stp .sm-list-host{display:block;width:280px;max-width:100%}",
    sizes: Some(sizes),
    facts: Some(facts),
    ..PageText::new("Lists")
};
