//! The List page (issue 610): the built page and its canvas preview.

use std::collections::{BTreeMap, BTreeSet};

use surface::{ExtendedDisplayList, Rect, Role, TextMeasurer};
use surface_app::{EditKey, Event, Runtime};
use surface_docs_site::{
    coverage::{Coverage, JSON},
    demos::lists::{layout, ListsScene},
    pages::{self, Build},
    scene::{self, StoryApp},
    stories,
    template::Selection,
};

const PAGE: &str = "components/lists.html";
const ROWS: [&str; 3] = ["profile", "messages", "preferences"];
const LISTS: [&str; 2] = ["state-enabled", "state-disabled"];
const LEDE: &str = "A list shows rows of related content, which can run an action or be selected.";

fn site() -> BTreeMap<String, String> {
    let coverage = Coverage::parse(JSON).unwrap();
    pages::render(
        &coverage,
        &Build {
            script: "pkg/site.js",
        },
    )
    .unwrap()
}

fn page<'a>(site: &'a BTreeMap<String, String>, path: &str) -> &'a str {
    site.get(path)
        .unwrap_or_else(|| panic!("the site has no {path}"))
}

fn section<'a>(html: &'a str, id: &str) -> &'a str {
    let start = html
        .find(&format!("aria-labelledby=\"{id}\""))
        .unwrap_or_else(|| panic!("no section {id}"));
    let part = &html[start..];
    &part[..part.find("</section>").expect("a closed section")]
}

/// Each value of the attribute `name` in `html`.
fn attributes<'a>(html: &'a str, name: &str) -> Vec<&'a str> {
    html.split(&format!(" {name}=\""))
        .skip(1)
        .map(|part| part.split('"').next().unwrap())
        .collect()
}

#[test]
fn the_page_comes_from_its_story() {
    let site = site();
    let page = page(&site, PAGE);
    assert!(page.contains("<h1>Lists</h1>"));
    assert!(page.contains(LEDE));
    assert!(!page.contains("The demo for this family is not built yet."));
    let try_it = section(page, "try");
    for label in [
        "Style",
        "Mode",
        "Lines",
        "Icons",
        "Disabled row",
        "Density",
        "Theme",
    ] {
        assert!(
            try_it.contains(&format!(">{label}</span>"))
                || try_it.contains(&format!(">{label}<span")),
            "{label}"
        );
    }
    for value in [
        "Standard",
        "Segmented",
        "Passive",
        "Action",
        "Single select",
        "Multi select",
        "One",
        "Two",
        "Three",
    ] {
        assert!(try_it.contains(&format!(">{value}</button>")), "{value}");
    }
    // Each control changes both forms.
    assert_eq!(try_it.matches("HTML only").count(), 0);
    assert_eq!(try_it.matches("Canvas only").count(), 0);
    assert!(try_it.contains("<canvas"));
    assert!(try_it.contains("<surface-list"));
    assert!(try_it.contains("aria-label=\"Account\""));
    // Selection needs the script.
    assert!(try_it.contains("surface-elements.js"));
    let states = section(page, "states");
    for name in [
        "Action rows",
        "Selected",
        "Multiple selected",
        "Disabled row",
    ] {
        assert!(states.contains(&format!(">{name}</span>")), "{name}");
    }
    let sizes = section(page, "sizes");
    for (name, value) in [
        ("Row height, one line", 56),
        ("Row height, two lines", 72),
        ("Row height, three lines", 88),
        ("Side padding", 16),
        ("Slot gap, HTML", 16),
        ("Slot gap, canvas", 12),
        ("Icon, HTML, set by the sample", 24),
        ("Icon, canvas", 20),
        ("Segment gap, HTML", 4),
        ("Segment gap, canvas", 2),
    ] {
        assert!(
            sizes.contains(&format!("<td>{name}</td><td class=\"n\">{value}</td>")),
            "{name}"
        );
    }
    let usage = section(page, "usage");
    assert!(usage.contains("docs/material-web/containment-extended.md"));
    assert!(usage.contains("A list shows rows of related content."));
    assert!(usage.contains("<h3>Accessibility</h3>"));
    let options = section(page, "opts");
    for name in [
        "style",
        "selection",
        "mode",
        "headline",
        "overline",
        "supporting_text",
        "disabled",
        "on_activate",
    ] {
        assert!(
            options.contains(&format!("<strong>{name}</strong>")),
            "{name}"
        );
    }
    let code = section(page, "code");
    for name in ["list", "multi_select_list"] {
        assert!(
            code.contains(&format!("<span class=\"mono\">{name}</span>")),
            "{name}"
        );
    }
    let others = section(page, "others");
    for name in [
        "rich_list",
        "list_with_dividers",
        "expandable_list",
        "media_list",
        "multi_action_list",
        "reorderable_list",
    ] {
        assert!(
            others.contains(&format!("<strong>{name}</strong>")),
            "{name}"
        );
    }
    assert!(!others.contains("<strong>multi_select_list</strong>"));
}

#[test]
fn the_overview_and_the_navigation_link_to_the_page() {
    let site = site();
    assert!(page(&site, "components/index.html").contains("href=\"lists.html\""));
    let home = page(&site, "index.html");
    let nav = &home[home.find("<nav").unwrap()..home.find("</nav>").unwrap()];
    assert!(nav.contains("lists.html"));
}

fn code(site: &BTreeMap<String, String>) -> BTreeMap<String, serde_json::Value> {
    let mut all: BTreeMap<String, serde_json::Value> =
        serde_json::from_str(site.get("assets/lists-code.json").unwrap()).unwrap();
    // The texts of the HTML output view; `markup.rs` checks them.
    all.remove("html");
    all
}

#[test]
fn there_is_a_preview_and_code_for_each_combination() {
    let site = site();
    assert_eq!(
        page(&site, PAGE).matches("<template data-preview=").count(),
        96
    );
    let all = code(&site);
    assert_eq!(all.len(), 96 * 4 * 2);
    // Style, Mode, Lines, Icons, Disabled row, density, theme.
    let get = |key: &str, form: &str| all[key][form].as_str().unwrap();
    let base = "0|0|0|0|0|0|0";
    for text in [
        "list::<Plain>(",
        "ListOptions::<Plain>::new(\"account\", \"Account\")",
        "Node::text(\"3\")",
    ] {
        assert!(get(base, "html").contains(text), "{text}");
    }
    for text in ["theme.list(", "\"Account\"", "Some(\"3\")"] {
        assert!(get(base, "canvas").contains(text), "{text}");
    }
    assert!(!get(base, "canvas").contains("multi_select_list"));
    let cases: [(&str, &[&str], &[&str]); 8] = [
        (
            "1|0|0|0|0|0|0",
            &["ListStyle::Segmented"],
            &["options.style = ListStyle::Segmented;"],
        ),
        (
            "0|1|0|0|0|0|0",
            &["ListItemAction::Submit(SubmitAction::new())"],
            &["options.mode = ListMode::Action;"],
        ),
        (
            "0|2|0|0|0|0|0",
            &["ListSelection::Single", "profile.selected(true)"],
            &["ListMode::SingleSelect"],
        ),
        (
            "0|3|0|0|0|0|0",
            &[
                "ListSelection::Multiple",
                "profile.selected(true)",
                "messages.selected(true)",
            ],
            &["theme.multi_select_list(", "MultiSelectListOptions"],
        ),
        (
            "0|0|1|0|0|0|0",
            &["supporting_text(\"Name and photo\")"],
            &["ListLines::Two", "Some(\"Name and photo\")"],
        ),
        (
            "0|0|2|0|0|0|0",
            &[
                "overline(\"Account\")",
                "supporting_text(\"Name and photo\")",
            ],
            &["ListLines::Three", "overline = Some(\"Account\")"],
        ),
        (
            "0|0|0|1|0|0|0",
            &[
                "MaterialSymbol::Person",
                "MaterialSymbol::Mail",
                "MaterialSymbol::Settings",
            ],
            &[
                "MaterialSymbol::Person.icon()",
                "MaterialSymbol::Mail.icon()",
                "MaterialSymbol::Settings.icon()",
            ],
        ),
        (
            "0|0|0|0|1|0|0",
            &["preferences.disabled(true)"],
            &["preferences.disabled = true;"],
        ),
    ];
    for (key, html, canvas) in cases {
        for (form, wanted) in [("html", html), ("canvas", canvas)] {
            for text in wanted {
                assert!(
                    get(key, form).contains(text),
                    "{key} {form} {text}: {}",
                    get(key, form)
                );
            }
        }
    }
    assert!(!get("0|0|1|0|0|0|0", "html").contains("overline("));
    assert!(!get("0|3|0|0|0|0|0", "canvas").contains("theme.list("));
    for form in ["html", "canvas"] {
        assert!(
            get("0|0|0|0|0|3|0", form).contains("Density::Dense"),
            "{form}"
        );
    }
    assert!(get("0|0|0|0|0|0|1", "canvas").contains("Theme::dark()"));
}

/// The HTML preview of one set of values.
fn preview<'a>(html: &'a str, key: &str) -> &'a str {
    let open = format!("<template data-preview=\"{key}\">");
    let start = html
        .find(&open)
        .unwrap_or_else(|| panic!("no preview {key}"));
    let part = &html[start + open.len()..];
    &part[..part.find("</template>").expect("a closed template")]
}

#[test]
fn each_control_changes_the_html_preview() {
    let site = site();
    let page = page(&site, PAGE);
    // Style, Mode, Lines, Icons, Disabled row.
    let base = preview(page, "0|0|0|0|0");
    for row in ROWS {
        assert!(base.contains(&format!("id=\"{row}\"")), "{row}");
    }
    assert!(base.contains("sm-list--standard"));
    assert!(base.contains("data-sm-selection=\"none\""));
    assert_eq!(base.matches("sm-list__item--one-line").count(), 3);
    for absent in [
        "<button",
        "role=\"option\"",
        "<svg",
        "sm-list__item--disabled",
    ] {
        assert!(!base.contains(absent), "{absent}");
    }
    assert!(preview(page, "1|0|0|0|0").contains("sm-list--segmented"));
    let action = preview(page, "0|1|0|0|0");
    assert_eq!(action.matches("type=\"submit\"").count(), 3);
    assert!(!action.contains("role=\"listbox\""));
    for (key, selection, selected) in [("0|2|0|0|0", "single", 1), ("0|3|0|0|0", "multiple", 2)] {
        let list = preview(page, key);
        assert!(list.contains(&format!("data-sm-selection=\"{selection}\"")));
        assert!(list.contains("role=\"listbox\""));
        assert_eq!(list.matches("role=\"option\"").count(), 3);
        assert_eq!(list.matches("aria-selected=\"true\"").count(), selected);
        assert_eq!(
            list.contains("aria-multiselectable=\"true\""),
            selected == 2
        );
    }
    assert_eq!(
        preview(page, "0|0|1|0|0")
            .matches("sm-list__item--two-line")
            .count(),
        3
    );
    let three = preview(page, "0|0|2|0|0");
    assert_eq!(three.matches("sm-list__item--three-line").count(), 3);
    assert_eq!(three.matches("sm-list__overline").count(), 3);
    let icons = preview(page, "0|0|0|1|0");
    assert_eq!(icons.matches("<svg").count(), 3);
    // The list CSS does not size a leading icon.
    assert_eq!(icons.matches("width=\"24\"").count(), 3);
    assert_eq!(
        preview(page, "0|0|0|0|1")
            .matches("sm-list__item--disabled")
            .count(),
        1
    );
}

#[test]
fn ids_are_unique_and_the_state_cards_show_their_states() {
    let site = site();
    let page = page(&site, PAGE);
    let live = page.split("<template").next().unwrap();
    let mut ids = BTreeSet::new();
    for id in attributes(live, "id") {
        assert!(ids.insert(id), "two elements have the id {id}");
    }
    for name in [
        "for",
        "aria-controls",
        "aria-describedby",
        "aria-labelledby",
    ] {
        for reference in attributes(section(page, "states"), name) {
            for id in reference.split(' ') {
                assert!(ids.contains(id), "{name}={id}");
            }
        }
    }
    let states = section(page, "states");
    assert!(!states.contains(" tabindex=\"0\""));
    let cards: Vec<&str> = states.split("<div class=\"stc\"").skip(1).collect();
    assert_eq!(cards.len(), 4);
    assert_eq!(cards[0].matches("type=\"submit\"").count(), 3);
    assert_eq!(cards[1].matches("aria-selected=\"true\"").count(), 1);
    assert_eq!(cards[2].matches("aria-selected=\"true\"").count(), 2);
    assert_eq!(cards[3].matches("sm-list__item--disabled").count(), 1);
}

#[test]
fn the_fact_line_gives_the_row_height() {
    let all = code(&site());
    let facts = |key: &str| all[key]["facts"].as_str().unwrap();
    for (key, height) in [
        ("0|0|0|0|0|0|0", "56 dp"),
        ("0|0|1|0|0|0|0", "72 dp"),
        ("0|0|2|0|0|0|0", "88 dp"),
        ("0|0|0|0|0|3|0", "44 dp"),
        ("0|0|2|0|0|3|0", "76 dp"),
    ] {
        assert!(facts(key).contains(height), "{key}: {}", facts(key));
    }
}

struct Fonts;

impl TextMeasurer for Fonts {
    fn measure(&mut self, text: &str, font: f32, width: Option<f32>) -> (f32, f32) {
        let natural = text.chars().count() as f32 * font * 0.6;
        let limit = width.unwrap_or(natural).max(font);
        (natural.min(limit), font * 1.5)
    }
}

/// Style, Mode, Lines, Icons, Disabled row.
fn selection(values: [usize; 5], density: usize, dark: bool) -> Selection {
    Selection::new(values.to_vec(), density, dark)
}

struct Canvas {
    runtime: Runtime<StoryApp<ListsScene>>,
    width: f32,
    height: f32,
}

impl Canvas {
    fn new(selection: Selection, width: f32) -> Self {
        let size = layout(&selection, width);
        let app = StoryApp::<ListsScene>::new(selection, size.stacked);
        let mut runtime = Runtime::new(app).unwrap();
        runtime.set_reduced_motion(true);
        let mut canvas = Self {
            runtime,
            width,
            height: size.height,
        };
        canvas.frame();
        canvas
    }

    fn frame(&mut self) -> ExtendedDisplayList {
        // The second frame has what the first one measured.
        self.runtime
            .render_extended(self.width, self.height, &mut Fonts)
            .unwrap();
        self.runtime
            .render_extended(self.width, self.height, &mut Fonts)
            .unwrap()
    }

    fn controls(&mut self, selection: Selection) {
        let size = layout(&selection, self.width);
        self.height = size.height;
        scene::set_selection(selection, size.stacked);
        self.runtime.wake().unwrap();
        self.frame();
    }

    fn node(&self, id: &str) -> &surface::Node {
        let dom = self.runtime.dom();
        let node = dom.by_id(id).unwrap_or_else(|| panic!("no {id}"));
        dom.get(node).unwrap()
    }

    fn has(&self, id: &str) -> bool {
        self.runtime.dom().by_id(id).is_some()
    }

    fn bounds(&self, id: &str) -> Rect {
        let node = self
            .runtime
            .dom()
            .by_id(id)
            .unwrap_or_else(|| panic!("no {id}"));
        self.runtime.computed().unwrap().nodes[node.index()].bounds
    }

    fn checked(&self) -> [Option<bool>; 3] {
        ROWS.map(|row| self.node(row).is_checked())
    }

    fn click(&mut self, id: &str) {
        let b = self.bounds(id);
        let (x, y) = (b.x + b.width / 2., b.y + b.height / 2.);
        self.runtime.dispatch(Event::PointerDown { x, y }).unwrap();
        self.runtime.dispatch(Event::PointerUp { x, y }).unwrap();
        self.frame();
    }

    fn tab(&mut self) {
        // Nothing to focus is not an error of the test.
        let _ = self.runtime.dispatch(Event::FocusNext { reverse: false });
        self.frame();
    }

    fn key(&mut self, key: EditKey) {
        self.runtime
            .dispatch(Event::Edit {
                key,
                extend: false,
                by_word: false,
            })
            .unwrap();
        self.frame();
    }

    fn activate(&mut self) {
        self.runtime.dispatch(Event::Activate).unwrap();
        self.frame();
    }
}

const YES: Option<bool> = Some(true);
const NO: Option<bool> = Some(false);

fn paint(selection: Selection) -> String {
    format!("{:?}", Canvas::new(selection, 460.).frame().ops())
}

#[test]
fn each_control_changes_the_canvas() {
    let base = selection([0; 5], 0, false);
    assert_eq!(Selection::of(&stories::lists::STORY), base);
    let before = paint(base);
    for changed in [
        selection([1, 0, 0, 0, 0], 0, false),
        selection([0, 2, 0, 0, 0], 0, false),
        selection([0, 3, 0, 0, 0], 0, false),
        selection([0, 0, 1, 0, 0], 0, false),
        selection([0, 0, 2, 0, 0], 0, false),
        selection([0, 0, 0, 1, 0], 0, false),
        selection([0, 0, 0, 0, 1], 0, false),
        selection([0; 5], 3, false),
        selection([0; 5], 0, true),
    ] {
        assert_ne!(paint(changed.clone()), before, "{changed:?}");
    }
}

#[test]
fn the_canvas_lists_have_the_roles_and_parts_of_their_controls() {
    for (mode, list, row) in [
        (0, Role::List, Role::ListItem),
        (1, Role::List, Role::Button),
        (2, Role::RadioGroup, Role::Radio),
        (3, Role::Group, Role::Checkbox),
    ] {
        let canvas = Canvas::new(selection([0, mode, 0, 0, 0], 0, false), 460.);
        assert_eq!(canvas.node("account").role(), list, "mode {mode}");
        assert_eq!(canvas.node("account").name(), "Account");
        for id in ROWS {
            assert_eq!(canvas.node(id).role(), row, "mode {mode} {id}");
            assert!(!canvas.node(id).is_disabled(), "mode {mode} {id}");
            assert!(!canvas.has(&format!("{id}-supporting")), "{id}");
            assert!(!canvas.has(&format!("{id}-overline")), "{id}");
            assert!(!canvas.has(&format!("{id}-leading")), "{id}");
        }
        assert_eq!(canvas.node("messages-trailing").name(), "3");
        let checked = match mode {
            2 => [YES, NO, NO],
            3 => [YES, YES, NO],
            _ => [None; 3],
        };
        assert_eq!(canvas.checked(), checked, "mode {mode}");
    }
    for lines in [1, 2] {
        let canvas = Canvas::new(selection([0, 0, lines, 1, 0], 0, false), 460.);
        for id in ROWS {
            assert!(canvas.has(&format!("{id}-supporting")), "{id}");
            assert_eq!(canvas.has(&format!("{id}-overline")), lines == 2, "{id}");
            assert!(canvas.has(&format!("{id}-leading")), "{id}");
        }
    }
    for (lines, height) in [(0, 56.), (1, 72.), (2, 88.)] {
        let canvas = Canvas::new(selection([0, 0, lines, 0, 0], 0, false), 460.);
        for id in ROWS {
            assert_eq!(canvas.bounds(id).height, height, "lines {lines} {id}");
        }
    }
    for (style, gap) in [(0, 0.), (1, 2.)] {
        let canvas = Canvas::new(selection([style, 0, 0, 0, 0], 0, false), 460.);
        let (first, second) = (canvas.bounds("profile"), canvas.bounds("messages"));
        assert_eq!(second.y - first.y - first.height, gap, "style {style}");
    }
}

#[test]
fn the_canvas_lists_fit_their_canvas() {
    for density in 0..4 {
        for width in [300., 460., 640.] {
            for (style, mode, lines) in [(0, 0, 0), (1, 1, 2), (1, 3, 2), (0, 2, 1)] {
                let selection = selection([style, mode, lines, 1, 1], density, false);
                let canvas = Canvas::new(selection, width);
                let fixed = LISTS
                    .iter()
                    .flat_map(|list| ROWS.map(|row| format!("{list}-{row}")));
                for id in ROWS.map(str::to_owned).into_iter().chain(fixed) {
                    let b = canvas.bounds(&id);
                    assert!(
                        b.x >= 0.
                            && b.y >= 0.
                            && b.x + b.width <= width
                            && b.y + b.height <= canvas.height,
                        "{style} {mode} {lines} {density} {id} at {width}: {b:?} in {}",
                        canvas.height
                    );
                }
            }
        }
    }
}

#[test]
fn the_fixed_canvas_lists_follow_the_controls_and_their_caption() {
    for mode in 0..4 {
        // The Disabled row control does not change the fixed lists.
        for off in [0, 1] {
            let canvas = Canvas::new(selection([0, mode, 2, 1, off], 0, false), 460.);
            for list in LISTS {
                for row in ROWS {
                    let id = format!("{list}-{row}");
                    let disabled = list == "state-disabled" && row == "preferences";
                    assert_eq!(canvas.node(&id).is_disabled(), disabled, "{mode} {id}");
                    let checked = match mode {
                        2 => Some(row == "profile"),
                        3 => Some(row != "preferences"),
                        _ => None,
                    };
                    assert_eq!(canvas.node(&id).is_checked(), checked, "{mode} {id}");
                    assert!(canvas.has(&format!("{id}-overline")), "{id}");
                    assert!(canvas.has(&format!("{id}-leading")), "{id}");
                }
            }
        }
    }
}

#[test]
fn a_passive_canvas_list_takes_no_focus() {
    let mut canvas = Canvas::new(selection([0; 5], 0, false), 460.);
    canvas.tab();
    assert_eq!(canvas.runtime.focused(), None);
    canvas.click("messages");
    assert_eq!(canvas.checked(), [None; 3]);
}

#[test]
fn keys_move_over_the_canvas_rows_and_select_on_activation() {
    let mut action = Canvas::new(selection([0, 1, 0, 0, 0], 0, false), 460.);
    action.tab();
    assert_eq!(action.runtime.focused(), Some("profile"));
    action.key(EditKey::Down);
    assert_eq!(action.runtime.focused(), Some("messages"));
    action.key(EditKey::End);
    assert_eq!(action.runtime.focused(), Some("preferences"));
    action.key(EditKey::Home);
    assert_eq!(action.runtime.focused(), Some("profile"));
    action.activate();
    assert_eq!(action.checked(), [None; 3]);

    let mut single = Canvas::new(selection([0, 2, 0, 0, 0], 0, false), 460.);
    single.tab();
    assert_eq!(single.runtime.focused(), Some("profile"));
    single.key(EditKey::Down);
    assert_eq!(single.runtime.focused(), Some("messages"));
    assert_eq!(single.checked(), [YES, NO, NO]);
    single.activate();
    assert_eq!(single.checked(), [NO, YES, NO]);
    single.activate();
    assert_eq!(single.checked(), [NO, YES, NO]);

    let mut multi = Canvas::new(selection([0, 3, 0, 0, 0], 0, false), 460.);
    multi.tab();
    assert_eq!(multi.runtime.focused(), Some("profile"));
    multi.activate();
    assert_eq!(multi.checked(), [NO, YES, NO]);
    multi.key(EditKey::End);
    multi.activate();
    assert_eq!(multi.checked(), [NO, YES, YES]);
}

#[test]
fn a_press_selects_a_canvas_row() {
    let mut single = Canvas::new(selection([0, 2, 0, 0, 0], 0, false), 460.);
    single.click("messages");
    assert_eq!(single.checked(), [NO, YES, NO]);
    let mut multi = Canvas::new(selection([0, 3, 0, 0, 0], 0, false), 460.);
    multi.click("preferences");
    assert_eq!(multi.checked(), [YES, YES, YES]);
    multi.click("messages");
    assert_eq!(multi.checked(), [YES, NO, YES]);
}

#[test]
fn a_disabled_canvas_row_takes_no_focus_and_no_press() {
    let mut canvas = Canvas::new(selection([0, 2, 0, 0, 1], 0, false), 460.);
    assert!(canvas.node("preferences").is_disabled());
    canvas.click("preferences");
    assert_eq!(canvas.checked(), [YES, NO, NO]);
    canvas.tab();
    canvas.key(EditKey::End);
    assert_eq!(canvas.runtime.focused(), Some("messages"));
    canvas.key(EditKey::Down);
    assert_eq!(canvas.runtime.focused(), Some("profile"));
}

#[test]
fn the_canvas_keeps_the_choice_until_the_mode_changes() {
    let mut canvas = Canvas::new(selection([0, 3, 0, 0, 0], 0, false), 460.);
    canvas.click("preferences");
    canvas.click("profile");
    assert_eq!(canvas.checked(), [NO, YES, YES]);
    canvas.controls(selection([1, 3, 1, 1, 0], 2, true));
    assert_eq!(canvas.checked(), [NO, YES, YES]);
    canvas.controls(selection([0, 2, 0, 0, 0], 0, false));
    assert_eq!(canvas.checked(), [YES, NO, NO]);
    canvas.click("messages");
    canvas.controls(selection([0, 2, 2, 0, 0], 0, false));
    assert_eq!(canvas.checked(), [NO, YES, NO]);
    canvas.controls(selection([0, 3, 0, 0, 0], 0, false));
    assert_eq!(canvas.checked(), [YES, YES, NO]);
}
