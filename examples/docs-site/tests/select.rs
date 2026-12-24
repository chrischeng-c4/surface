//! The Select page (issue 610): the built page and its canvas preview.

use std::collections::{BTreeMap, BTreeSet};

use surface::{ExtendedDisplayList, Node, Rect, TextMeasurer};
use surface_app::{EditKey, Event, Key, KeyPress, Modifiers, Runtime};
use surface_docs_site::{
    coverage::{Coverage, JSON},
    demos::select::{layout, SelectScene},
    pages::{self, Build},
    scene::{self, StoryApp},
    stories,
    template::Selection,
};

const PAGE: &str = "components/select.html";
const LEDE: &str = "A select takes one value from a list that opens on press.";
const BOXES: [&str; 3] = ["period", "state-enabled", "state-disabled"];
const TRIGGER: &str = "period-trigger";
const MENU: &str = "period-menu";
const DAILY: &str = "period-option-daily";
const WEEKLY: &str = "period-option-weekly";
const MONTHLY: &str = "period-option-monthly";
const SUPPORT: &str = "Sent by email.";
const ERROR: &str = "Choose a report period";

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
    assert!(page.contains("<h1>Select</h1>"));
    assert!(page.contains(LEDE));
    assert!(!page.contains("The demo for this family is not built yet."));
    let try_it = section(page, "try");
    for label in [
        "Appearance",
        "Value",
        "Supporting line",
        "Disabled",
        "Disabled option",
        "Leading icon",
        "Density",
        "Theme",
    ] {
        assert!(
            try_it.contains(&format!(">{label}</span>"))
                || try_it.contains(&format!(">{label}<span")),
            "{label}"
        );
    }
    for label in [
        "Outlined",
        "Filled",
        "None",
        "Weekly",
        "Supporting text",
        "Error",
    ] {
        assert!(try_it.contains(&format!(">{label}</button>")), "{label}");
    }
    assert!(try_it.contains(">Leading icon<span class=\"only\">HTML only</span>"));
    assert_eq!(try_it.matches("HTML only").count(), 1);
    assert!(try_it.contains("<canvas"));
    assert!(try_it.contains("<surface-select"));
    assert!(try_it.contains("<select "));
    for text in [
        "Report period",
        "Choose a period",
        "Daily",
        "Weekly",
        "Monthly",
    ] {
        assert!(try_it.contains(text), "{text}");
    }
    let states = section(page, "states");
    for name in ["Enabled", "Selected", "Error", "Disabled"] {
        assert!(states.contains(&format!(">{name}</span>")), "{name}");
    }
    let sizes = section(page, "sizes");
    for (name, value) in [
        ("Face height", 56),
        ("Width, canvas default", 280),
        ("Side padding", 16),
        ("Icon", 24),
    ] {
        assert!(
            sizes.contains(&format!("<td>{name}</td><td class=\"n\">{value}</td>")),
            "{name}"
        );
    }
    let usage = section(page, "usage");
    assert!(usage.contains("docs/material-web/selection.md"));
    assert!(
        usage.contains("A select lets the user pick one value from a list that opens on press.")
    );
    assert!(usage.contains("<h3>Accessibility</h3>"));
    let options = section(page, "opts");
    for name in [
        "appearance",
        "placeholder",
        "supporting_text",
        "leading_icon",
        "required",
    ] {
        assert!(options.contains(name), "{name}");
    }
    let others = section(page, "others");
    for name in ["select_with_typeahead", "select_with_typeahead_state"] {
        assert!(others.contains(name), "{name}");
    }
}

#[test]
fn the_overview_and_the_navigation_link_to_the_page() {
    let site = site();
    assert!(page(&site, "components/index.html").contains("href=\"select.html\""));
    let home = page(&site, "index.html");
    let nav = &home[home.find("<nav").unwrap()..home.find("</nav>").unwrap()];
    assert!(nav.contains("select.html"));
}

#[test]
fn there_is_a_preview_and_code_for_each_combination() {
    let site = site();
    let page = page(&site, PAGE);
    assert_eq!(page.matches("<template data-preview=").count(), 96);
    let mut all: BTreeMap<String, serde_json::Value> =
        serde_json::from_str(site.get("assets/select-code.json").unwrap()).unwrap();
    // The texts of the HTML output view; `markup.rs` checks them.
    all.remove("html");
    assert_eq!(all.len(), 96 * 4 * 2);
    // Appearance, Value, Supporting line, Disabled, Disabled option,
    // Leading icon, density, theme.
    let code = |key: &str, form: &str| all[key][form].as_str().unwrap();
    let base = "0|0|0|0|0|0|0|0";
    for text in [
        "select::<Plain>(",
        "SelectOptions::new(\"period\", \"period\", \"Report period\")",
        "Choose a period",
        "Daily",
        "Weekly",
        "Monthly",
    ] {
        assert!(code(base, "html").contains(text), "{text}");
    }
    for text in [
        "theme.select(",
        "SelectOptions::new(\"period\", \"Report period\")",
        "Choose a period",
        "Daily",
        "Weekly",
        "Monthly",
    ] {
        assert!(code(base, "canvas").contains(text), "{text}");
    }
    let supporting = format!("Some(\"{SUPPORT}\")");
    let error = format!("Some(\"{ERROR}\")");
    for (key, html, canvas) in [
        (
            "1|0|0|0|0|0|0|0",
            "SelectAppearance::Filled",
            Some("SelectAppearance::Filled"),
        ),
        // The application passes the value, so the canvas call stays.
        ("0|1|0|0|0|0|0|0", ".selected_value(\"weekly\")", None),
        ("0|0|1|0|0|0|0|0", SUPPORT, Some(supporting.as_str())),
        ("0|0|2|0|0|0|0|0", ERROR, Some(error.as_str())),
        (
            "0|0|0|1|0|0|0|0",
            "options.disabled(true)",
            Some("options.disabled = true;"),
        ),
        (
            "0|0|0|0|1|0|0|0",
            "monthly.disabled(true)",
            Some("monthly.disabled = true;"),
        ),
        ("0|0|0|0|0|1|0|0", "MaterialSymbol::CalendarToday", None),
        ("0|0|0|0|0|0|3|0", "Density::Dense", Some("Density::Dense")),
    ] {
        assert!(!code(base, "html").contains(html), "{key}");
        assert!(code(key, "html").contains(html), "{key}");
        match canvas {
            Some(text) => {
                assert!(!code(base, "canvas").contains(text), "{key}");
                assert!(code(key, "canvas").contains(text), "{key}");
            }
            None => assert_eq!(code(key, "canvas"), code(base, "canvas"), "{key}"),
        }
    }
    assert!(code("0|0|1|0|0|0|0|0", "html").contains(".supporting_text("));
    assert!(code("0|0|2|0|0|0|0|0", "html").contains(".error("));
    assert!(code("0|0|0|0|0|1|0|0", "html").contains(".leading_icon("));
    assert!(code("0|0|0|0|0|0|0|1", "canvas").contains("Theme::dark()"));
}

#[test]
fn ids_and_references_are_unique_and_resolve() {
    let site = site();
    let page = page(&site, PAGE);
    let live = page.split("<template").next().unwrap();
    let mut ids = BTreeSet::new();
    for id in attributes(live, "id") {
        assert!(ids.insert(id), "two elements have the id {id}");
    }
    let states = section(page, "states");
    for name in ["for", "aria-describedby"] {
        let references = attributes(states, name);
        assert!(!references.is_empty(), "{name}");
        for reference in references {
            for id in reference.split(' ') {
                assert!(ids.contains(id), "{name}={id}");
            }
        }
    }
    // In each preview, too, a reference names an element of that preview.
    for preview in page.split("<template data-preview=").skip(1) {
        let preview = preview.split("</template>").next().unwrap();
        let ids = attributes(preview, "id");
        for name in ["for", "aria-describedby"] {
            for reference in attributes(preview, name) {
                for id in reference.split(' ') {
                    assert!(ids.contains(&id), "{name}={id} in {preview}");
                }
            }
        }
    }
}

/// The start tag of the `<select>` in a state card, and whether Weekly is
/// selected in it.
fn card(card: &str) -> (&str, bool) {
    let tag = card.split("<select ").nth(1).expect("a select");
    let weekly = card
        .split("<option ")
        .map(|part| part.split('>').next().unwrap())
        .find(|tag| tag.contains("value=\"weekly\""))
        .expect("a Weekly option");
    (tag.split('>').next().unwrap(), weekly.contains("selected"))
}

#[test]
fn the_state_cards_show_their_state() {
    let site = site();
    let cards: Vec<&str> = section(page(&site, PAGE), "states")
        .split("<div class=\"stc\"")
        .skip(1)
        .collect();
    assert_eq!(cards.len(), 4);
    // Enabled, Selected, Error, Disabled.
    for (at, (selected, invalid, disabled)) in [
        (false, false, false),
        (true, false, false),
        (false, true, false),
        (false, false, true),
    ]
    .into_iter()
    .enumerate()
    {
        let (tag, weekly) = card(cards[at]);
        assert_eq!(weekly, selected, "{}", cards[at]);
        assert_eq!(tag.contains("aria-invalid"), invalid, "{tag}");
        assert_eq!(tag.contains(" disabled"), disabled, "{tag}");
        assert!(tag.contains("tabindex=\"-1\""), "{tag}");
        assert_eq!(cards[at].contains(ERROR), invalid, "{}", cards[at]);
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

/// Appearance, Value, Supporting line, Disabled, Disabled option, Leading icon.
fn selection(values: [usize; 6], density: usize, dark: bool) -> Selection {
    Selection::new(values.to_vec(), density, dark)
}

fn base() -> Selection {
    selection([0; 6], 0, false)
}

struct Canvas {
    runtime: Runtime<StoryApp<SelectScene>>,
    width: f32,
    height: f32,
}

impl Canvas {
    fn new(selection: Selection, width: f32) -> Self {
        let size = layout(&selection, width);
        let app = StoryApp::<SelectScene>::new(selection, size.stacked);
        let mut runtime = Runtime::new(app).unwrap();
        runtime.set_reduced_motion(true);
        let mut canvas = Self {
            runtime,
            width,
            height: size.height,
        };
        canvas.frames();
        canvas
    }

    /// Draws until the measurement of the popup has settled.
    fn frames(&mut self) -> ExtendedDisplayList {
        let mut list = None;
        for _ in 0..4 {
            list = Some(
                self.runtime
                    .render_extended(self.width, self.height, &mut Fonts)
                    .unwrap(),
            );
        }
        list.unwrap()
    }

    fn paint(&mut self) -> String {
        format!("{:?}", self.frames().ops())
    }

    /// New controls, as the page hands them over.
    fn change(&mut self, selection: &Selection) {
        let size = layout(selection, self.width);
        self.height = size.height;
        scene::set_selection(selection.clone(), size.stacked);
        self.runtime.wake().unwrap();
        self.frames();
    }

    fn node(&self, id: &str) -> &Node {
        let dom = self.runtime.dom();
        dom.get(dom.by_id(id).unwrap_or_else(|| panic!("no {id}")))
            .unwrap()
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

    /// The value of the live field.
    fn value(&self) -> Option<&str> {
        self.node(TRIGGER).combobox_value()
    }

    fn event(&mut self, event: Event) {
        self.runtime.dispatch(event).unwrap();
        self.frames();
    }

    fn key(&mut self, key: Key) {
        self.runtime
            .key(&KeyPress::new(key, Modifiers::default()))
            .unwrap();
        self.frames();
    }

    fn press(&mut self, x: f32, y: f32) {
        self.runtime.dispatch(Event::PointerDown { x, y }).unwrap();
        self.runtime.dispatch(Event::PointerUp { x, y }).unwrap();
        self.frames();
    }

    fn click(&mut self, id: &str) {
        let b = self.bounds(id);
        self.press(b.x + b.width / 2., b.y + b.height / 2.);
    }

    fn focus_next(&mut self) {
        // With nothing to focus, the runtime may report an error.
        let _ = self.runtime.dispatch(Event::FocusNext { reverse: false });
        self.frames();
    }
}

#[test]
fn each_control_of_the_canvas_form_changes_the_canvas() {
    assert_eq!(Selection::of(&stories::select::STORY), base());
    let paint = |selection: Selection| Canvas::new(selection, 460.).paint();
    let before = paint(base());
    for changed in [
        selection([1, 0, 0, 0, 0, 0], 0, false),
        selection([0, 1, 0, 0, 0, 0], 0, false),
        selection([0, 0, 1, 0, 0, 0], 0, false),
        selection([0, 0, 2, 0, 0, 0], 0, false),
        selection([0, 0, 0, 1, 0, 0], 0, false),
        selection([0; 6], 2, false),
        selection([0; 6], 0, true),
    ] {
        assert_ne!(paint(changed.clone()), before, "{changed:?}");
    }
    assert_ne!(
        paint(selection([0, 0, 1, 0, 0, 0], 0, false)),
        paint(selection([0, 0, 2, 0, 0, 0], 0, false))
    );
    // The canvas has no leading icon.
    assert_eq!(paint(selection([0, 0, 0, 0, 0, 1], 0, false)), before);
}

/// The disabled option shows only in the open popup.
#[test]
fn the_open_popup_shows_the_disabled_option_and_no_icon() {
    let paint = |selection: Selection| {
        let mut canvas = Canvas::new(selection, 460.);
        canvas.click(TRIGGER);
        assert!(canvas.has(MENU));
        canvas.paint()
    };
    let before = paint(base());
    assert_ne!(paint(selection([0, 0, 0, 0, 1, 0], 0, false)), before);
    assert_eq!(paint(selection([0, 0, 0, 0, 0, 1], 0, false)), before);
}

#[test]
fn the_canvas_fields_and_the_open_popup_fit_their_canvas() {
    for density in 0..4 {
        for width in [300., 460., 640.] {
            for appearance in [0, 1] {
                let selection = selection([appearance, 1, 2, 0, 0, 0], density, false);
                let mut canvas = Canvas::new(selection, width);
                let inside = |b: Rect, canvas: &Canvas| {
                    b.x >= 0.
                        && b.y >= 0.
                        && b.x + b.width <= width
                        && b.y + b.height <= canvas.height
                };
                for id in BOXES {
                    let b = canvas.bounds(id);
                    assert!(
                        inside(b, &canvas) && b.width <= 280.,
                        "{appearance} {density} {id} at {width}: {b:?} in {}",
                        canvas.height
                    );
                }
                canvas.click(TRIGGER);
                let menu = canvas.bounds(MENU);
                let trigger = canvas.bounds(TRIGGER);
                assert!(
                    inside(menu, &canvas),
                    "{density} at {width}: {menu:?} in {}",
                    canvas.height
                );
                assert!(
                    menu.y >= trigger.y + trigger.height || menu.y + menu.height <= trigger.y,
                    "{density} at {width}: {menu:?} over {trigger:?}"
                );
                // The popup is not cut: each option is in it.
                for id in [DAILY, WEEKLY, MONTHLY] {
                    let b = canvas.bounds(id);
                    assert!(
                        b.y >= menu.y && b.y + b.height <= menu.y + menu.height,
                        "{density} {id} at {width}: {b:?} in {menu:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn the_fixed_canvas_fields_follow_the_controls_but_disabled() {
    for disabled in [0, 1] {
        for (value, line) in [(0, 0), (1, 1), (0, 2)] {
            let canvas = Canvas::new(selection([0, value, line, disabled, 0, 0], 0, false), 460.);
            for (id, off) in [("state-enabled", false), ("state-disabled", true)] {
                let trigger = canvas.node(&format!("{id}-trigger"));
                assert_eq!(trigger.is_disabled(), off, "{id}");
                assert_eq!(
                    trigger.combobox_value(),
                    (value == 1).then_some("Weekly"),
                    "{id}"
                );
                assert_eq!(trigger.is_invalid(), line == 2 && !off, "{id}");
                assert!(!canvas.has(&format!("{id}-menu")), "{id}");
            }
            let support = "state-enabled-supporting";
            match line {
                0 => assert!(!canvas.has(support)),
                1 => assert_eq!(canvas.node(support).name(), SUPPORT),
                _ => assert_eq!(canvas.node(support).name(), ERROR),
            }
        }
    }
}

#[test]
fn keys_open_the_live_field_choose_and_close_it() {
    let mut canvas = Canvas::new(base(), 460.);
    for _ in 0..3 {
        canvas.focus_next();
        assert_eq!(canvas.runtime.focused(), Some(TRIGGER));
    }
    assert!(!canvas.has(MENU));
    canvas.event(Event::Activate);
    assert_eq!(canvas.runtime.focused(), Some(DAILY));
    // In an open list the arrows come as caret moves, as in the menus.
    canvas.event(Event::Edit {
        key: EditKey::Down,
        extend: false,
        by_word: false,
    });
    assert_eq!(canvas.runtime.focused(), Some(WEEKLY));
    canvas.key(Key::End);
    assert_eq!(canvas.runtime.focused(), Some(MONTHLY));
    canvas.key(Key::Home);
    assert_eq!(canvas.runtime.focused(), Some(DAILY));
    canvas.key(Key::Character("w".into()));
    assert_eq!(canvas.runtime.focused(), Some(WEEKLY));
    canvas.event(Event::Activate);
    assert!(!canvas.has(MENU));
    assert_eq!(canvas.value(), Some("Weekly"));
    assert_eq!(canvas.runtime.focused(), Some(TRIGGER));
    for arrow in [Key::ArrowDown, Key::ArrowUp] {
        canvas.key(arrow);
        assert_eq!(canvas.runtime.focused(), Some(WEEKLY));
        assert_eq!(canvas.node(WEEKLY).is_selected(), Some(true));
        canvas.event(Event::Cancel);
        assert!(!canvas.has(MENU), "Escape");
        assert_eq!(canvas.runtime.focused(), Some(TRIGGER));
        assert_eq!(canvas.value(), Some("Weekly"));
    }
}

#[test]
fn the_pointer_opens_the_live_field_chooses_and_closes_it() {
    let mut canvas = Canvas::new(base(), 460.);
    assert_eq!(canvas.value(), None);
    canvas.click(TRIGGER);
    assert_eq!(canvas.node(TRIGGER).expanded_state(), Some(true));
    canvas.press(450., 5.);
    assert!(!canvas.has(MENU), "outside press");
    assert_eq!(canvas.value(), None);
    canvas.click(TRIGGER);
    canvas.click(MONTHLY);
    assert!(!canvas.has(MENU), "choice");
    assert_eq!(canvas.value(), Some("Monthly"));
    // The fixed fields take no input and keep their value.
    canvas.click("state-enabled-trigger");
    assert!(!canvas.has("state-enabled-menu") && !canvas.has(MENU));
    assert_eq!(canvas.node("state-enabled-trigger").combobox_value(), None);
}

#[test]
fn a_disabled_live_field_takes_no_input() {
    let mut canvas = Canvas::new(selection([0, 0, 0, 1, 0, 0], 0, false), 460.);
    canvas.focus_next();
    assert_eq!(canvas.runtime.focused(), None);
    canvas.click(TRIGGER);
    assert!(!canvas.has(MENU));
    assert!(canvas.node(TRIGGER).is_disabled());
}

#[test]
fn a_disabled_option_is_not_chosen() {
    let mut canvas = Canvas::new(selection([0, 0, 0, 0, 1, 0], 0, false), 460.);
    canvas.click(TRIGGER);
    assert!(canvas.node(MONTHLY).is_disabled());
    canvas.click(MONTHLY);
    assert!(canvas.has(MENU));
    assert_eq!(canvas.value(), None);
    // End goes to the last enabled option.
    canvas.key(Key::End);
    assert_eq!(canvas.runtime.focused(), Some(WEEKLY));
}

#[test]
fn a_change_of_a_control_closes_the_canvas_popup() {
    let mut canvas = Canvas::new(base(), 460.);
    canvas.click(TRIGGER);
    canvas.change(&selection([1, 0, 0, 0, 0, 0], 0, false));
    assert!(!canvas.has(MENU));
}

#[test]
fn the_canvas_keeps_the_choice_until_the_value_control_changes() {
    let mut canvas = Canvas::new(base(), 460.);
    canvas.click(TRIGGER);
    canvas.click(MONTHLY);
    for changed in [
        selection([1, 0, 0, 0, 0, 0], 0, false),
        selection([1, 0, 2, 0, 0, 0], 2, true),
        selection([0, 0, 1, 1, 0, 0], 0, false),
        selection([0, 0, 0, 0, 1, 0], 0, false),
        selection([0, 0, 0, 0, 0, 1], 0, false),
        base(),
    ] {
        canvas.change(&changed);
        assert_eq!(canvas.value(), Some("Monthly"), "{changed:?}");
    }
    canvas.change(&selection([0, 1, 0, 0, 0, 0], 0, false));
    assert_eq!(canvas.value(), Some("Weekly"));
    canvas.click(TRIGGER);
    canvas.click(DAILY);
    canvas.change(&selection([1, 1, 0, 0, 0, 0], 0, false));
    assert_eq!(canvas.value(), Some("Daily"));
    canvas.change(&base());
    assert_eq!(canvas.value(), None);
}
