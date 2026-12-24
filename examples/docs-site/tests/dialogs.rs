//! The Dialogs page (issue 488): the built page and its canvas preview.

use std::collections::{BTreeMap, BTreeSet};

use surface::{ExtendedDisplayList, TextMeasurer};
use surface_app::{Event, Runtime};
use surface_docs_site::{
    coverage::{Coverage, JSON},
    demos::dialogs::{layout, DialogsScene, Message},
    pages::{self, Build},
    scene::{Scene, StoryApp},
    stories,
    template::Selection,
};

const PAGE: &str = "components/dialogs.html";
const TRIGGER: &str = "delete-trigger";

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
        serde_json::from_str(site.get("assets/dialogs-code.json").unwrap()).unwrap();
    // The texts of the HTML output view; `markup.rs` checks them.
    all.remove("html");
    all
}

#[test]
fn the_page_comes_from_its_story() {
    let site = site();
    let page = page(&site, PAGE);
    assert!(page.contains("<h1>Dialogs</h1>"));
    assert!(page.contains("A dialog presents a modal decision or focused content."));
    assert!(!page.contains("The demo for this family is not built yet."));
    let try_it = section(page, "try");
    for label in [
        "Icon",
        "Supporting text",
        "Actions",
        "Backdrop closes",
        "Confirm style",
        "Confirm disabled",
        "Density",
        "Theme",
    ] {
        assert!(
            try_it.contains(&format!(">{label}</span>"))
                || try_it.contains(&format!(">{label}<span")),
            "{label}"
        );
    }
    assert_eq!(try_it.matches("Canvas only").count(), 2);
    assert!(try_it.contains("<canvas"));
    assert!(try_it.contains("<surface-dialog"));
    assert!(try_it.contains(
        "Press the button. The dialog opens over the whole page, as the component does. \
         Escape and the dialog buttons close it, and focus goes back to the button. With \
         JavaScript off the dialog shows open in place."
    ));
    assert!(try_it.contains(
        "The dialog stays inside the canvas, which keeps a height of 420. Escape and the \
         dialog buttons close it, and focus goes back to the button."
    ));
    // A closed dialog has no state that options set.
    assert!(!page.contains("aria-labelledby=\"states\""));
    assert!(section(page, "code").contains("data-sm-dialog-open=\"delete\""));
    let sizes = section(page, "sizes");
    for (name, value) in [
        ("Minimum width", 280),
        ("Maximum width", 560),
        ("Corner radius", 28),
        ("Padding", 24),
        ("Minimum padding", 16),
        ("Gap in the header", 16),
        ("Gap before the actions", 24),
        ("Gap between actions", 8),
        ("Icon", 24),
    ] {
        assert!(
            sizes.contains(&format!("<td>{name}</td><td class=\"n\">{value}</td>")),
            "{name}"
        );
    }
    let usage = section(page, "usage");
    assert!(usage.contains("docs/material-web/dialog.md"));
    assert!(usage.contains("<h3>Accessibility</h3>"));
    let options = section(page, "opts");
    for name in [
        "close_on_backdrop",
        "supporting_text",
        "dismissal",
        "restore_focus_to",
        "on_dismiss",
    ] {
        assert!(options.contains(name), "{name}");
    }
    let others = section(page, "others");
    for name in ["basic_dialog_with_motion", "full_screen_dialog"] {
        assert!(others.contains(name), "{name}");
    }
}

#[test]
fn the_overview_and_the_navigation_link_to_the_page() {
    let site = site();
    assert!(page(&site, "components/index.html").contains("href=\"dialogs.html\""));
    let home = page(&site, "index.html");
    let nav = &home[home.find("<nav").unwrap()..home.find("</nav>").unwrap()];
    assert!(nav.contains("dialogs.html"));
}

#[test]
fn a_trigger_opens_the_dialog_and_nothing_opens_by_itself() {
    let site = site();
    let page = page(&site, PAGE);
    let preview = page.split_once("id=\"html-preview\"").unwrap().1;
    let preview = preview.split_once("<p class=\"pnote\"").unwrap().0;
    let (live, noscript) = preview.split_once("<noscript>").unwrap();
    assert!(live.contains("class=\"ovtrig\""), "{live}");
    assert!(live.contains("id=\"delete-trigger\""), "{live}");
    assert!(live.contains("data-sm-dialog-open=\"delete\""), "{live}");
    assert!(live.contains("<dialog"), "{live}");
    assert!(!live.contains(" open"), "{live}");
    let noscript = noscript.split_once("</noscript>").unwrap().0;
    assert!(noscript.contains(" open"), "{noscript}");
    assert!(noscript.contains("This cannot be undone."), "{noscript}");
    assert!(
        noscript.contains("id=\"delete-headline-open\""),
        "{noscript}"
    );
    assert!(page.contains("style=\"--ov:420px\""));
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
    // Icon, Supporting text, Actions, Backdrop closes, Confirm style, Confirm
    // disabled, density, theme.
    let get = |key: &str, form: &str| all[key][form].as_str().unwrap();
    let base = "0|1|1|1|0|0|0|0";
    assert!(get(base, "html").contains("dialog::<Plain>("));
    assert!(get(base, "html").contains(".supporting_text(\"This cannot be undone.\")"));
    assert!(get(base, "canvas").contains("theme.basic_dialog_with_confirm("));
    assert!(get(base, "canvas").contains("Some(\"This cannot be undone.\")"));
    for (key, html, canvas) in [
        (
            "1|1|1|1|0|0|0|0",
            Some("MaterialSymbol::Delete"),
            Some("options.icon = Some(\"!\");"),
        ),
        (
            "0|1|0|1|0|0|0|0",
            Some("actions.remove(0);"),
            Some("content.cancel = None;"),
        ),
        (
            "0|1|1|0|0|0|0|0",
            Some("close_on_backdrop(false)"),
            Some("ModalDismissal::Escape;"),
        ),
        (
            "0|1|1|1|1|0|0|0",
            None,
            Some("BasicDialogConfirmStyle::Filled"),
        ),
        ("0|1|1|1|0|1|0|0", None, Some("confirm.disabled = true;")),
        (
            "0|1|1|1|0|0|3|0",
            Some("Density::Dense"),
            Some("Density::Dense"),
        ),
    ] {
        match html {
            Some(text) => assert!(
                get(key, "html").contains(text),
                "{key}: {}",
                get(key, "html")
            ),
            None => assert_eq!(get(key, "html"), get(base, "html"), "{key}"),
        }
        if let Some(text) = canvas {
            assert!(
                get(key, "canvas").contains(text),
                "{key}: {}",
                get(key, "canvas")
            );
        }
    }
    assert!(!get("0|0|1|1|0|0|0|0", "html").contains("supporting_text"));
    assert!(!get("0|0|1|1|0|0|0|0", "canvas").contains("This cannot be undone."));
    assert!(get("0|1|1|1|0|0|0|1", "canvas").contains("Theme::dark()"));
}

#[test]
fn the_fact_line_is_true_for_both_forms() {
    let all = code(&site());
    let facts = |key: &str| all[key]["facts"].as_str().unwrap();
    assert_eq!(
        facts("0|1|1|1|0|0|0|0"),
        "Width 280 to 560 dp, corner 28, padding 24."
    );
    // Only the HTML padding follows the density.
    assert_eq!(
        facts("0|1|1|1|1|1|1|0"),
        "Width 280 to 560 dp, corner 28, padding 21 in HTML and 24 on the canvas. \
         Canvas version only: confirm style, confirm disabled."
    );
    assert!(facts("0|1|1|1|0|0|3|0").contains("padding 16 in HTML and 24 on the canvas."));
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
        "data-sm-dialog-open",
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
    runtime: Runtime<StoryApp<DialogsScene>>,
    width: f32,
    height: f32,
}

impl Canvas {
    fn new(selection: Selection, width: f32) -> Self {
        let stacked = layout(&selection, width).stacked;
        let app = StoryApp::<DialogsScene>::new(selection.clone(), stacked);
        Self::of(app, selection, width)
    }

    fn of(app: StoryApp<DialogsScene>, selection: Selection, width: f32) -> Self {
        let size = layout(&selection, width);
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

    fn has(&self, id: &str) -> bool {
        self.runtime.dom().by_id(id).is_some()
    }

    /// The panel of the dialog has the ID of the dialog.
    fn open(&self) -> bool {
        self.has("delete")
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

    fn event(&mut self, event: Event) {
        self.runtime.dispatch(event).unwrap();
        self.frames();
    }

    fn tab(&mut self, reverse: bool) -> Option<String> {
        self.event(Event::FocusNext { reverse });
        self.runtime.focused().map(str::to_owned)
    }
}

/// Icon, Supporting text, Actions, Backdrop closes, Confirm style, Confirm
/// disabled.
fn selection(values: [usize; 6], density: usize, dark: bool) -> Selection {
    Selection::new(values.to_vec(), density, dark)
}

const BASE: [usize; 6] = [0, 1, 1, 1, 0, 0];

fn base() -> Selection {
    selection(BASE, 0, false)
}

#[test]
fn the_canvas_shows_only_the_trigger_until_it_is_pressed() {
    assert_eq!(Selection::of(&stories::dialogs::STORY), base());
    let mut canvas = Canvas::new(base(), 460.);
    assert!(!canvas.open());
    assert!(!canvas.has("state-enabled"));
    assert_eq!(canvas.height, 420.);
    canvas.click(TRIGGER);
    assert!(canvas.open());
    assert_eq!(canvas.runtime.focused(), Some("delete-cancel"));
}

#[test]
fn the_open_dialog_fits_the_canvas() {
    for width in [300., 390., 640.] {
        for density in 0..4 {
            let mut canvas = Canvas::new(selection([1, 1, 1, 1, 1, 0], density, false), width);
            canvas.click(TRIGGER);
            let panel = canvas.bounds("delete");
            assert!(
                panel.x >= 0.
                    && panel.y >= 0.
                    && panel.x + panel.width <= width
                    && panel.y + panel.height <= canvas.height,
                "{width} {density}: {panel:?}"
            );
            assert!(
                (panel.x + panel.width / 2. - width / 2.).abs() < 1.,
                "{width}"
            );
        }
    }
}

#[test]
fn escape_and_each_action_close_the_dialog_and_give_the_focus_back() {
    let mut canvas = Canvas::new(base(), 460.);
    canvas.click(TRIGGER);
    canvas.event(Event::Cancel);
    assert!(!canvas.open(), "Escape");
    assert_eq!(canvas.runtime.focused(), Some(TRIGGER));
    for action in ["delete-cancel", "delete-confirm"] {
        canvas.click(TRIGGER);
        canvas.click(action);
        assert!(!canvas.open(), "{action}");
        assert_eq!(canvas.runtime.focused(), Some(TRIGGER), "{action}");
    }
}

#[test]
fn an_outside_press_closes_only_when_the_backdrop_closes() {
    let mut canvas = Canvas::new(base(), 460.);
    canvas.click(TRIGGER);
    canvas.press(10., 10.);
    assert!(!canvas.open());
    let mut kept = Canvas::new(selection([0, 1, 1, 0, 0, 0], 0, false), 460.);
    kept.click(TRIGGER);
    kept.press(10., 10.);
    assert!(kept.open());
    kept.event(Event::Cancel);
    assert!(!kept.open(), "Escape still closes it");
}

#[test]
fn tab_stays_in_the_dialog() {
    let mut canvas = Canvas::new(base(), 460.);
    canvas.click(TRIGGER);
    let mut seen = BTreeSet::new();
    for reverse in [false, false, false, true, true] {
        seen.insert(canvas.tab(reverse).expect("a focus"));
    }
    assert_eq!(
        seen.into_iter().collect::<Vec<_>>(),
        ["delete-cancel", "delete-confirm"]
    );
}

#[test]
fn one_action_and_a_disabled_confirm_change_the_dialog() {
    let mut one = Canvas::new(selection([0, 1, 0, 1, 0, 0], 0, false), 460.);
    one.click(TRIGGER);
    assert!(!one.has("delete-cancel"));
    assert!(one.has("delete-confirm"));
    let mut off = Canvas::new(selection([0, 1, 1, 1, 0, 1], 0, false), 460.);
    off.click(TRIGGER);
    off.click("delete-confirm");
    assert!(off.open(), "a disabled confirm does nothing");
}

#[test]
fn a_change_of_a_control_closes_the_canvas_dialog() {
    let mut canvas = Canvas::new(base(), 460.);
    canvas.click(TRIGGER);
    surface_docs_site::scene::set_selection(selection([1, 1, 1, 1, 0, 0], 0, false), false);
    canvas.runtime.wake().unwrap();
    canvas.frames();
    assert!(!canvas.open());
}

#[test]
fn each_control_of_the_canvas_form_changes_the_open_dialog() {
    let paint = |selection: Selection| {
        let mut canvas = Canvas::new(selection, 460.);
        canvas.click(TRIGGER);
        format!("{:?}", canvas.frames().ops())
    };
    let before = paint(base());
    for changed in [
        selection([1, 1, 1, 1, 0, 0], 0, false),
        selection([0, 0, 1, 1, 0, 0], 0, false),
        selection([0, 1, 0, 1, 0, 0], 0, false),
        selection([0, 1, 1, 1, 1, 0], 0, false),
        selection([0, 1, 1, 1, 0, 1], 0, false),
        selection(BASE, 3, false),
        selection(BASE, 0, true),
    ] {
        assert_ne!(paint(changed.clone()), before, "{changed:?}");
    }
}

/// A click on the trigger leaves the focus there, so the runtime gives it back
/// by itself. A dialog that is open from the start has no earlier focus: only
/// `restore_focus_to` of the sample names the trigger then.
#[test]
fn the_canvas_code_names_the_trigger_for_the_returning_focus() {
    let all = code(&site());
    for (key, entry) in &all {
        let shown = entry["canvas"].as_str().unwrap();
        assert!(
            shown.contains("restore_focus_to: Some(\"delete-trigger\"),"),
            "{key}: {shown}"
        );
    }
    let mut app = StoryApp::<DialogsScene>::new(base(), false);
    app.scene
        .update(surface_docs_site::scene::Message::new(Message::Open));
    let mut canvas = Canvas::of(app, base(), 460.);
    assert!(canvas.open());
    canvas.event(Event::Cancel);
    assert!(!canvas.open());
    assert_eq!(canvas.runtime.focused(), Some(TRIGGER));
}
