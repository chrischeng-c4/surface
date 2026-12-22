//! The Menus page (issue 488): the built page and its canvas preview.

use std::collections::{BTreeMap, BTreeSet};

use surface::{ExtendedDisplayList, TextMeasurer};
use surface_app::{EditKey, Event, Runtime};
use surface_docs_site::{
    coverage::{Coverage, JSON},
    demos::menus::{layout, MenusScene},
    pages::{self, Build},
    scene::StoryApp,
    stories,
    template::Selection,
};

const PAGE: &str = "components/menus.html";
const TRIGGER: &str = "actions-trigger";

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

fn attributes<'a>(html: &'a str, name: &str) -> Vec<&'a str> {
    html.split(&format!(" {name}=\""))
        .skip(1)
        .map(|part| part.split('"').next().unwrap())
        .collect()
}

fn code(site: &BTreeMap<String, String>) -> BTreeMap<String, serde_json::Value> {
    let mut all: BTreeMap<String, serde_json::Value> =
        serde_json::from_str(site.get("assets/menus-code.json").unwrap()).unwrap();
    // The texts of the HTML output view; `markup.rs` checks them.
    all.remove("html");
    all
}

#[test]
fn the_page_comes_from_its_story() {
    let site = site();
    let page = page(&site, PAGE);
    assert!(page.contains("<h1>Menus</h1>"));
    assert!(
        page.contains("A menu displays a temporary list of actions anchored to a trigger control.")
    );
    assert!(!page.contains("The demo for this family is not built yet."));
    let try_it = section(page, "try");
    for label in [
        "Icons",
        "Divider",
        "Disabled item",
        "Placement",
        "Shortcut text",
        "Density",
        "Theme",
    ] {
        assert!(
            try_it.contains(&format!(">{label}</span>"))
                || try_it.contains(&format!(">{label}<span")),
            "{label}"
        );
    }
    assert_eq!(try_it.matches("HTML only").count(), 2);
    assert!(try_it.contains("<canvas"));
    assert!(try_it.contains("<surface-menu"));
    assert!(try_it.contains(
        "Press Actions. Escape closes the menu and focus goes back to the button. With \
         JavaScript off the menu shows open below the button. The items of this menu then \
         do nothing: they need a script. Link and submit items would work."
    ));
    assert!(try_it.contains("<span class=\"mono\">command_menu</span> has no typeahead."));
    // A menu has no state that options set.
    assert!(!page.contains("aria-labelledby=\"states\""));
    let sizes = section(page, "sizes");
    for (name, value) in [
        ("Item height", 48),
        ("Minimum width", 112),
        ("Maximum width", 280),
        ("Maximum height", 384),
        ("Icon", 24),
        ("Corner radius", 4),
    ] {
        assert!(
            sizes.contains(&format!("<td>{name}</td><td class=\"n\">{value}</td>")),
            "{name}"
        );
    }
    let usage = section(page, "usage");
    assert!(usage.contains("docs/material-web/menu.md"));
    assert!(usage.contains("<h3>Accessibility</h3>"));
    let options = section(page, "opts");
    for name in [
        "placement",
        "trailing_text",
        "trigger_id",
        "preferred_width",
    ] {
        assert!(options.contains(name), "{name}");
    }
    let others = section(page, "others");
    for name in ["command_menu_with_typeahead", "vertical_command_menu"] {
        assert!(others.contains(name), "{name}");
    }
}

#[test]
fn the_overview_and_the_navigation_link_to_the_page() {
    let site = site();
    assert!(page(&site, "components/index.html").contains("href=\"menus.html\""));
    let home = page(&site, "index.html");
    let nav = &home[home.find("<nav").unwrap()..home.find("</nav>").unwrap()];
    assert!(nav.contains("menus.html"));
}

#[test]
fn the_menu_holds_its_own_trigger_and_is_closed_until_pressed() {
    let site = site();
    let page = page(&site, PAGE);
    assert!(!page.contains("ovtrig"));
    let preview = page.split_once("id=\"html-preview\"").unwrap().1;
    let preview = preview.split_once("<p class=\"pnote\"").unwrap().0;
    let (live, noscript) = preview.split_once("<noscript>").unwrap();
    assert!(live.contains("id=\"actions-trigger\""), "{live}");
    assert!(
        live.contains("role=\"menu\"") && live.contains(" hidden"),
        "{live}"
    );
    let noscript = noscript.split_once("</noscript>").unwrap().0;
    assert!(noscript.contains("id=\"actions-list-open\""), "{noscript}");
    assert!(noscript.contains("sm-menu--open"), "{noscript}");
    assert!(!noscript.contains(" hidden"), "{noscript}");
    // The pane keeps the height that the canvas asks for.
    assert!(page.contains("style=\"--ov:440px\""));
}

#[test]
fn there_is_a_preview_and_code_for_each_combination() {
    let site = site();
    assert_eq!(
        page(&site, PAGE).matches("<template data-preview=").count(),
        64
    );
    let all = code(&site);
    assert_eq!(all.len(), 64 * 4 * 2);
    // Icons, Divider, Disabled item, Placement, Shortcut text, density, theme.
    let get = |key: &str, form: &str| all[key][form].as_str().unwrap();
    let base = "0|0|0|0|0|0|0";
    assert!(get(base, "html").contains("menu::<Plain>("));
    assert!(get(base, "canvas").contains("theme.command_menu("));
    for (key, html, canvas) in [
        (
            "1|0|0|0|0|0|0",
            "MaterialSymbol::ContentCopy",
            Some("MaterialSymbol::ContentCopy.icon().clone()"),
        ),
        (
            "0|1|0|0|0|0|0",
            "MenuEntry::Divider",
            Some("CommandMenuEntry::Separator"),
        ),
        (
            "0|0|1|0|0|0|0",
            "duplicate.disabled(true)",
            Some("duplicate.disabled = true;"),
        ),
        ("0|0|0|1|0|0|0", "MenuPlacement::BottomEnd", None),
        ("0|0|0|2|0|0|0", "MenuPlacement::TopStart", None),
        ("0|0|0|3|0|0|0", "MenuPlacement::TopEnd", None),
        ("0|0|0|0|1|0|0", "trailing_text(\"Ctrl+D\")", None),
        ("0|0|0|0|0|3|0", "Density::Dense", Some("Density::Dense")),
    ] {
        assert!(
            get(key, "html").contains(html),
            "{key}: {}",
            get(key, "html")
        );
        match canvas {
            Some(text) => assert!(get(key, "canvas").contains(text), "{key}"),
            None => assert_eq!(get(key, "canvas"), get(base, "canvas"), "{key}"),
        }
    }
    assert!(get("0|0|0|0|0|0|1", "canvas").contains("Theme::dark()"));
}

#[test]
fn the_fact_line_names_what_only_the_html_version_has() {
    let all = code(&site());
    let facts = |key: &str| all[key]["facts"].as_str().unwrap();
    assert_eq!(
        facts("0|0|0|0|0|0|0"),
        "Item 48 dp high at density 0, width 112 to 280."
    );
    assert_eq!(
        facts("0|0|0|1|1|3|0"),
        "Item 36 dp high at density -3, width 112 to 280. \
         HTML version only: shortcut text, placement."
    );
}

#[test]
fn ids_are_unique_and_references_resolve() {
    let site = site();
    let live = page(&site, PAGE).split("<template").next().unwrap();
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
        for reference in attributes(live, name) {
            for id in reference.split(' ') {
                assert!(ids.contains(id), "{name}={id}");
            }
        }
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

struct Canvas {
    runtime: Runtime<StoryApp<MenusScene>>,
    width: f32,
    height: f32,
}

impl Canvas {
    fn new(selection: Selection, width: f32) -> Self {
        let size = layout(&selection, width);
        let app = StoryApp::<MenusScene>::new(selection, size.stacked);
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

    /// Draws until the measurement of the menu has settled.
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

    fn bounds(&self, id: &str) -> surface::Rect {
        let node = self
            .runtime
            .dom()
            .by_id(id)
            .unwrap_or_else(|| panic!("no {id}"));
        self.runtime.computed().unwrap().nodes[node.index()].bounds
    }

    fn open(&self) -> bool {
        self.runtime.dom().by_id("edit").is_some()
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

    fn key(&mut self, key: EditKey) {
        self.runtime
            .dispatch(Event::Edit {
                key,
                extend: false,
                by_word: false,
            })
            .unwrap();
        self.frames();
    }

    fn event(&mut self, event: Event) {
        self.runtime.dispatch(event).unwrap();
        self.frames();
    }
}

fn selection(values: [usize; 5], density: usize, dark: bool) -> Selection {
    Selection::new(values.to_vec(), density, dark)
}

fn base() -> Selection {
    selection([0; 5], 0, false)
}

#[test]
fn the_canvas_shows_only_the_trigger_until_it_is_pressed() {
    assert_eq!(Selection::of(&stories::menus::STORY), base());
    let mut canvas = Canvas::new(base(), 460.);
    assert!(!canvas.open());
    assert!(canvas.runtime.dom().by_id("state-enabled").is_none());
    canvas.click(TRIGGER);
    assert!(canvas.open());
}

#[test]
fn the_open_menu_fits_the_canvas_below_its_trigger() {
    for width in [300., 390., 640.] {
        for density in 0..4 {
            let mut canvas = Canvas::new(selection([1, 1, 0, 0, 0], density, false), width);
            let trigger = canvas.bounds(TRIGGER);
            assert_eq!(trigger.x, 16., "{width} {density}");
            canvas.click(TRIGGER);
            for id in ["edit", "duplicate", "delete"] {
                let b = canvas.bounds(id);
                assert!(
                    b.x >= 0.
                        && b.y >= trigger.y + trigger.height
                        && b.x + b.width <= width
                        && b.y + b.height <= canvas.height,
                    "{width} {density} {id}: {b:?}"
                );
            }
        }
    }
}

#[test]
fn escape_an_outside_press_and_a_choice_close_the_canvas_menu() {
    let mut canvas = Canvas::new(base(), 460.);
    canvas.click(TRIGGER);
    canvas.event(Event::Cancel);
    assert!(!canvas.open(), "Escape");
    assert_eq!(canvas.runtime.focused(), Some(TRIGGER));
    canvas.click(TRIGGER);
    canvas.press(450., 10.);
    assert!(!canvas.open(), "outside press");
    canvas.click(TRIGGER);
    canvas.click("delete");
    assert!(!canvas.open(), "choice");
    assert_eq!(canvas.runtime.focused(), Some(TRIGGER));
}

#[test]
fn keys_move_over_the_canvas_items() {
    let mut canvas = Canvas::new(selection([0, 0, 1, 0, 0], 0, false), 460.);
    canvas
        .runtime
        .dispatch(Event::FocusNext { reverse: false })
        .unwrap();
    assert_eq!(canvas.runtime.focused(), Some(TRIGGER));
    canvas.event(Event::Activate);
    assert_eq!(canvas.runtime.focused(), Some("edit"));
    canvas.key(EditKey::End);
    assert_eq!(canvas.runtime.focused(), Some("delete"));
    canvas.key(EditKey::Home);
    assert_eq!(canvas.runtime.focused(), Some("edit"));
}

#[test]
fn a_change_of_a_control_closes_the_canvas_menu() {
    let mut canvas = Canvas::new(base(), 460.);
    canvas.click(TRIGGER);
    surface_docs_site::scene::set_selection(selection([1, 0, 0, 0, 0], 0, false), false);
    canvas.runtime.wake().unwrap();
    canvas.frames();
    assert!(!canvas.open());
}

#[test]
fn each_control_of_the_canvas_form_changes_the_open_menu() {
    let paint = |selection: Selection| {
        let mut canvas = Canvas::new(selection, 460.);
        canvas.click(TRIGGER);
        format!("{:?}", canvas.frames().ops())
    };
    let before = paint(base());
    for changed in [
        selection([1, 0, 0, 0, 0], 0, false),
        selection([0, 1, 0, 0, 0], 0, false),
        selection([0, 0, 1, 0, 0], 0, false),
        selection([0; 5], 2, false),
        selection([0; 5], 0, true),
    ] {
        assert_ne!(paint(changed.clone()), before, "{changed:?}");
    }
    for same in [
        selection([0, 0, 0, 1, 0], 0, false),
        selection([0, 0, 0, 0, 1], 0, false),
    ] {
        assert_eq!(paint(same.clone()), before, "{same:?}");
    }
}
