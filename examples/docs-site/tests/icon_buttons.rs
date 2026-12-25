//! The Icon button page (issue 610): the built page and its canvas preview.

use std::collections::{BTreeMap, BTreeSet};

use surface::{ExtendedDisplayList, Rect, Role, TextMeasurer};
use surface_app::{Event, Runtime};
use surface_docs_site::{
    coverage::{Coverage, JSON},
    demos::icon_buttons::{layout, IconButtonsScene},
    pages::{self, Build},
    scene::{self, StoryApp},
    stories,
    template::Selection,
};

const PAGE: &str = "components/icon-buttons.html";
const IDS: [&str; 3] = ["favorite", "state-enabled", "state-disabled"];
const APPEARANCES: [&str; 4] = ["standard", "filled", "tonal", "outlined"];
const SIZES: [&str; 4] = ["extra-small", "small", "medium", "large"];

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

/// The inert preview of one set of values.
fn preview<'a>(page: &'a str, key: &str) -> &'a str {
    let start = format!("<template data-preview=\"{key}\">");
    let part = page
        .split_once(&start)
        .unwrap_or_else(|| panic!("no preview {key}"))
        .1;
    part.split_once("</template>").expect("a closed template").0
}

/// The state card `key`, up to the next one.
fn card<'a>(states: &'a str, key: &str) -> &'a str {
    let part = states
        .split_once(&format!("data-state=\"{key}\""))
        .unwrap_or_else(|| panic!("no card {key}"))
        .1;
    part.split("<div class=\"stc\"").next().unwrap()
}

#[test]
fn the_page_comes_from_its_story() {
    let site = site();
    let page = page(&site, PAGE);
    assert!(page.contains("<h1>Icon buttons</h1>"));
    assert!(page.contains(
        "An icon button runs one action, or turns one option on or off, with an icon and no visible label."
    ));
    assert!(!page.contains("The demo for this family is not built yet."));
    let try_it = section(page, "try");
    for label in ["Appearance", "Type", "Size", "Disabled", "Density", "Theme"] {
        assert!(try_it.contains(&format!(">{label}</span>")), "{label}");
    }
    // Every control changes both forms.
    assert!(!try_it.contains("class=\"only\""));
    for (control, values) in [
        ("appearance", &APPEARANCES[..]),
        ("type", &["command", "toggle-off", "toggle-on"]),
        ("size", &SIZES),
        ("disabled", &["on"]),
    ] {
        let attribute = format!("data-control=\"{control}\"");
        assert_eq!(
            try_it.matches(&attribute).count(),
            values.len(),
            "{control}"
        );
        for value in values {
            let button = format!("data-control=\"{control}\" data-value=\"{value}\"");
            assert!(try_it.contains(&button), "{button}");
        }
    }
    assert!(try_it.contains("<canvas"));
    assert!(try_it.contains("<surface-icon-button"));
    assert!(try_it.contains("aria-label=\"Favorite\""));
}

#[test]
fn the_page_shows_states_sizes_usage_options_and_other_builders() {
    let site = site();
    let page = page(&site, PAGE);

    let states = section(page, "states");
    assert_eq!(states.matches("<div class=\"stc\"").count(), 5);
    for (name, key, kind, pressed, disabled) in [
        ("Enabled", "enabled", 0, None, false),
        ("Toggle off", "toggle-off", 1, Some("false"), false),
        ("Toggle on", "toggle-on", 2, Some("true"), false),
        ("Disabled", "disabled", 0, None, true),
        (
            "Toggle on and disabled",
            "toggle-on-and-disabled",
            2,
            Some("true"),
            true,
        ),
    ] {
        assert!(states.contains(&format!(">{name}</span>")), "{name}");
        let card = card(states, key);
        // The cards follow Appearance and Size, and set the other two.
        let set = format!("data-set=\"1:{kind} 3:{}\"", usize::from(disabled));
        assert!(card.contains(&set), "{name}: {card}");
        assert!(card.contains(&format!("id=\"favorite-{key}\"")), "{name}");
        let found = attributes(card, "aria-pressed");
        assert_eq!(found, pressed.into_iter().collect::<Vec<_>>(), "{name}");
        let tag = card.split_once("<button").expect("a button").1;
        let tag = tag.split('>').next().unwrap();
        assert_eq!(tag.contains(" disabled"), disabled, "{name}: {tag}");
    }

    let sizes = section(page, "sizes");
    assert!(sizes.contains("data-sizes=\"size\""));
    assert!(sizes.contains("data-row=\"1\" class=\"cur\"><td>Small<span class=\"mark\"> (current)"));
    assert_eq!(sizes.matches("<tr data-row=").count(), 5);
    // Container, floor with density, icon, square corner, pressed corner.
    for (at, (name, numbers)) in [
        ("Extra small", [32, 28, 20, 12, 8]),
        ("Small", [40, 28, 24, 12, 8]),
        ("Medium", [56, 44, 24, 16, 12]),
        ("Large", [96, 84, 32, 28, 16]),
        ("Extra large", [136, 124, 40, 28, 16]),
    ]
    .into_iter()
    .enumerate()
    {
        let row = sizes
            .split_once(&format!("<tr data-row=\"{at}\""))
            .unwrap_or_else(|| panic!("no row {at}"))
            .1;
        let row = row.split_once("</tr>").expect("a closed row").0;
        assert!(row.contains(&format!("<td>{name}<span")), "{row}");
        for number in numbers {
            assert!(row.contains(&format!(">{number}</td>")), "{name}: {number}");
        }
    }

    let usage = section(page, "usage");
    assert!(usage.contains("docs/material-web/actions-extended.md"));
    assert!(usage.contains("An icon button runs one action, or turns one option on or off."));
    assert!(usage.contains("<h3>Accessibility</h3>"));

    let options = section(page, "opts");
    for name in [
        "kind",
        "appearance",
        "size",
        "width",
        "shape",
        "disabled",
        "selected",
        "selected_icon",
        "description",
        "accessible_name",
    ] {
        assert!(
            options.contains(&format!("<strong>{name}</strong>")),
            "{name}"
        );
    }
    let others = section(page, "others");
    for name in [
        "icon_button_with_target_density",
        "icon_button_with_options_and_display_contrast",
        "icon_button_with_options_and_display_contrast_and_target_density",
    ] {
        assert!(
            others.contains(&format!("<strong>{name}</strong>")),
            "{name}"
        );
    }
}

#[test]
fn the_overview_and_the_navigation_link_to_the_page() {
    let site = site();
    assert!(page(&site, "components/index.html").contains("href=\"icon-buttons.html\""));
    let home = page(&site, "index.html");
    let nav = &home[home.find("<nav").unwrap()..home.find("</nav>").unwrap()];
    assert!(nav.contains("icon-buttons.html"));
}

#[test]
fn each_html_preview_follows_its_values() {
    let site = site();
    let page = page(&site, PAGE);
    assert_eq!(page.matches("<template data-preview=").count(), 96);
    for (a, appearance) in APPEARANCES.iter().enumerate() {
        for kind in 0..3 {
            for (s, size) in SIZES.iter().enumerate() {
                for disabled in [false, true] {
                    let key = format!("{a}|{kind}|{s}|{}", usize::from(disabled));
                    let html = preview(page, &key);
                    assert!(html.contains("id=\"favorite\""), "{key}");
                    assert!(html.contains("aria-label=\"Favorite\""), "{key}");
                    let class = format!("sm-icon-button--{appearance}");
                    assert!(html.contains(&class), "{key}: {html}");
                    let class = format!("sm-icon-button--{size}");
                    assert!(html.contains(&class), "{key}: {html}");
                    let pressed = [None, Some("false"), Some("true")][kind];
                    assert_eq!(
                        attributes(html, "aria-pressed"),
                        pressed.into_iter().collect::<Vec<_>>(),
                        "{key}"
                    );
                    assert_eq!(
                        html.contains("data-sm-toggle=\"client\""),
                        kind != 0,
                        "{key}"
                    );
                    assert_eq!(
                        html.matches("<svg").count(),
                        if kind == 0 { 1 } else { 2 },
                        "{key}"
                    );
                    let tag = html.split_once("<button").expect("a button").1;
                    let tag = tag.split('>').next().unwrap();
                    assert_eq!(tag.contains(" disabled"), disabled, "{key}: {tag}");
                }
            }
        }
    }
}

#[test]
fn there_is_code_for_each_combination() {
    let site = site();
    let mut all: BTreeMap<String, serde_json::Value> =
        serde_json::from_str(site.get("assets/icon-buttons-code.json").unwrap()).unwrap();
    // The texts of the HTML output view; `markup.rs` checks them.
    all.remove("html");
    assert_eq!(all.len(), 96 * 4 * 2);
    // Appearance, type, size, disabled, density, theme.
    let code = |key: &str, form: &str| all[key][form].as_str().unwrap();
    let base = "0|0|1|0|0|0";
    assert!(code(base, "html").contains("icon_button::<Plain>(options)"));
    assert!(code(base, "html").contains("MaterialSymbol::Favorite"));
    assert!(!code(base, "html").contains("selected"));
    assert!(code(base, "canvas").contains(".icon_button_with_options("));
    assert!(code(base, "canvas").contains("MaterialIcon::Command("));
    assert!(!code(base, "canvas").contains("MaterialIcon::Toggle"));
    for (key, html, canvas) in [
        (
            "1|0|1|0|0|0",
            "IconButtonAppearance::Filled",
            "options.kind = IconButtonKind::Filled;",
        ),
        (
            "2|0|1|0|0|0",
            "IconButtonAppearance::Tonal",
            "options.kind = IconButtonKind::Tonal;",
        ),
        (
            "3|0|1|0|0|0",
            "IconButtonAppearance::Outlined",
            "options.kind = IconButtonKind::Outlined;",
        ),
        ("0|1|1|0|0|0", ".selected(false)", "MaterialIcon::Toggle"),
        ("0|2|1|0|0|0", ".selected(true)", "MaterialIcon::Toggle"),
        (
            "0|0|0|0|0|0",
            "IconButtonSize::ExtraSmall",
            "options.size = IconButtonSize::ExtraSmall;",
        ),
        (
            "0|0|2|0|0|0",
            "IconButtonSize::Medium",
            "options.size = IconButtonSize::Medium;",
        ),
        (
            "0|0|3|0|0|0",
            "IconButtonSize::Large",
            "options.size = IconButtonSize::Large;",
        ),
        ("0|0|1|1|0|0", ".disabled(true)", "options.disabled = true;"),
        ("0|0|1|0|3|0", "Density::Dense", "Density::Dense"),
    ] {
        assert!(
            code(key, "html").contains(html),
            "{key}: {}",
            code(key, "html")
        );
        assert!(
            code(key, "canvas").contains(canvas),
            "{key}: {}",
            code(key, "canvas")
        );
    }
    for key in ["0|1|1|0|0|0", "0|2|1|0|0|0"] {
        for part in [
            "IconSource::SymbolFilled(MaterialSymbol::Favorite)",
            "selected_icon(",
            "\"data-sm-toggle\", \"client\"",
        ] {
            assert!(code(key, "html").contains(part), "{key}: {part}");
        }
    }
    // The value of a canvas toggle belongs to the application.
    assert_eq!(code("0|1|1|0|0|0", "canvas"), code("0|2|1|0|0|0", "canvas"));
    assert!(code("0|0|1|0|0|1", "canvas").contains("Theme::dark()"));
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
    for part in [section(page, "try"), section(page, "states")] {
        for name in [
            "for",
            "aria-controls",
            "aria-describedby",
            "aria-labelledby",
        ] {
            for reference in attributes(part, name) {
                for id in reference.split(' ') {
                    assert!(ids.contains(id), "{name}={id}");
                }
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
    runtime: Runtime<StoryApp<IconButtonsScene>>,
    width: f32,
    height: f32,
}

impl Canvas {
    fn new(selection: Selection, width: f32) -> Self {
        let size = layout(&selection, width);
        let app = StoryApp::<IconButtonsScene>::new(selection, size.stacked);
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
        self.runtime
            .render_extended(self.width, self.height, &mut Fonts)
            .unwrap()
    }

    fn paint(&mut self) -> String {
        format!("{:?}", self.frame().ops())
    }

    fn bounds(&self, id: &str) -> Rect {
        let node = self
            .runtime
            .dom()
            .by_id(id)
            .unwrap_or_else(|| panic!("no {id}"));
        self.runtime.computed().unwrap().nodes[node.index()].bounds
    }

    /// The disabled and checked state of the button `id`.
    fn button(&self, id: &str) -> (bool, Option<bool>) {
        let dom = self.runtime.dom();
        let node = dom.by_id(id).unwrap_or_else(|| panic!("no {id}"));
        let node = dom.get(node).unwrap();
        assert_eq!(node.role(), Role::Button, "{id}");
        assert_eq!(node.name(), "Favorite", "{id}");
        (node.is_disabled(), node.is_checked())
    }

    fn checked(&self) -> Option<bool> {
        self.button("favorite").1
    }

    fn event(&mut self, event: Event) {
        self.runtime.dispatch(event).unwrap();
        self.frame();
    }

    fn click(&mut self, id: &str) {
        let b = self.bounds(id);
        let (x, y) = (b.x + b.width / 2., b.y + b.height / 2.);
        self.event(Event::PointerDown { x, y });
        self.event(Event::PointerUp { x, y });
    }

    /// New controls, as the page hands them to a mounted canvas.
    fn select(&mut self, selection: Selection) {
        let size = layout(&selection, self.width);
        self.height = size.height;
        scene::set_selection(selection, size.stacked);
        self.runtime.wake().unwrap();
        self.frame();
    }
}

fn selection(values: [usize; 4], density: usize, dark: bool) -> Selection {
    Selection::new(values.to_vec(), density, dark)
}

/// Standard, Command, Small, enabled.
fn base() -> Selection {
    selection([0, 0, 1, 0], 0, false)
}

fn paint(selection: Selection) -> String {
    Canvas::new(selection, 460.).paint()
}

#[test]
fn each_control_changes_the_canvas() {
    assert_eq!(Selection::of(&stories::icon_buttons::STORY), base());
    let before = paint(base());
    for changed in [
        selection([1, 0, 1, 0], 0, false),
        selection([2, 0, 1, 0], 0, false),
        selection([3, 0, 1, 0], 0, false),
        selection([0, 2, 1, 0], 0, false),
        selection([0, 0, 0, 0], 0, false),
        selection([0, 0, 2, 0], 0, false),
        selection([0, 0, 3, 0], 0, false),
        selection([0, 0, 1, 1], 0, false),
        selection([0, 0, 1, 0], 3, false),
        selection([0, 0, 1, 0], 0, true),
    ] {
        assert_ne!(paint(changed.clone()), before, "{changed:?}");
    }
    // An off Standard toggle looks like a command, so compare Filled ones.
    let off = paint(selection([1, 1, 1, 0], 0, false));
    assert_ne!(off, paint(selection([1, 0, 1, 0], 0, false)));
    assert_ne!(off, paint(selection([1, 2, 1, 0], 0, false)));
}

#[test]
fn the_three_canvas_buttons_fit_their_canvas_at_each_size() {
    let heights = [[32., 40., 56., 96.], [28., 28., 44., 84.]];
    for (density, heights) in [(0, heights[0]), (3, heights[1])] {
        for (size, height) in heights.into_iter().enumerate() {
            let canvas = Canvas::new(selection([0, 0, size, 0], density, false), 460.);
            for id in IDS {
                let face = canvas.bounds(&format!("{id}-face"));
                assert_eq!(
                    (face.width, face.height),
                    (height, height),
                    "{density} {size} {id}"
                );
            }
        }
    }
    for density in 0..4 {
        for width in [300., 460., 640.] {
            for size in 0..4 {
                let canvas = Canvas::new(selection([3, 2, size, 0], density, false), width);
                for id in IDS {
                    let b = canvas.bounds(id);
                    assert!(
                        b.x >= 0.
                            && b.y >= 0.
                            && b.x + b.width <= width
                            && b.y + b.height <= canvas.height,
                        "{density} {size} {id} at {width}: {b:?} in {}",
                        canvas.height
                    );
                }
            }
        }
    }
}

#[test]
fn the_canvas_buttons_follow_type_and_disabled() {
    for (kind, checked) in [None, Some(false), Some(true)].into_iter().enumerate() {
        for disabled in [false, true] {
            let values = [0, kind, 1, usize::from(disabled)];
            let canvas = Canvas::new(selection(values, 0, false), 460.);
            assert_eq!(canvas.button("favorite"), (disabled, checked), "{kind}");
            assert_eq!(canvas.button("state-enabled"), (false, checked), "{kind}");
            assert_eq!(canvas.button("state-disabled"), (true, checked), "{kind}");
        }
    }
}

#[test]
fn keyboard_reaches_and_toggles_the_live_button_only() {
    let mut canvas = Canvas::new(selection([0, 1, 1, 0], 0, false), 460.);
    let resting = canvas.paint();
    for _ in 0..3 {
        canvas.event(Event::FocusNext { reverse: false });
        assert_eq!(canvas.runtime.focused(), Some("favorite"));
    }
    let focused = canvas.paint();
    assert_ne!(focused, resting);
    canvas.event(Event::Activate);
    assert_eq!(canvas.checked(), Some(true));
    assert_ne!(canvas.paint(), focused);
    canvas.event(Event::Activate);
    assert_eq!(canvas.checked(), Some(false));
    for id in ["state-enabled", "state-disabled"] {
        assert_eq!(canvas.button(id).1, Some(false), "{id}");
    }
}

#[test]
fn a_click_toggles_the_live_button_only() {
    let mut canvas = Canvas::new(selection([0, 2, 1, 0], 0, false), 460.);
    canvas.click("favorite");
    assert_eq!(canvas.checked(), Some(false));
    canvas.click("favorite");
    assert_eq!(canvas.checked(), Some(true));
    for id in ["state-enabled", "state-disabled"] {
        canvas.click(id);
        assert_eq!(canvas.button(id).1, Some(true), "{id}");
    }
    assert_eq!(canvas.checked(), Some(true));
}

#[test]
fn a_command_button_never_becomes_a_toggle() {
    let mut canvas = Canvas::new(base(), 460.);
    canvas.click("favorite");
    assert_eq!(canvas.checked(), None);
    canvas.event(Event::FocusNext { reverse: false });
    canvas.event(Event::Activate);
    assert_eq!(canvas.checked(), None);
}

#[test]
fn a_disabled_live_button_takes_no_focus_and_no_click() {
    let mut canvas = Canvas::new(selection([0, 1, 1, 1], 0, false), 460.);
    let _ = canvas.runtime.dispatch(Event::FocusNext { reverse: false });
    assert_eq!(canvas.runtime.focused(), None);
    canvas.click("favorite");
    assert_eq!(canvas.checked(), Some(false));
}

#[test]
fn the_canvas_keeps_the_choice_until_the_type_control_changes() {
    let mut canvas = Canvas::new(selection([0, 1, 1, 0], 0, false), 460.);
    canvas.click("favorite");
    assert_eq!(canvas.checked(), Some(true));
    // Appearance, size, density, theme and Disabled keep it.
    for (values, density, dark) in [
        ([1, 1, 1, 0], 0, false),
        ([1, 1, 3, 0], 0, false),
        ([1, 1, 3, 0], 2, false),
        ([1, 1, 3, 0], 2, true),
        ([1, 1, 3, 1], 2, true),
    ] {
        canvas.select(selection(values, density, dark));
        assert_eq!(canvas.checked(), Some(true), "{values:?} {density} {dark}");
    }
    // Type sets it again.
    canvas.select(selection([0, 0, 1, 0], 0, false));
    assert_eq!(canvas.checked(), None);
    canvas.select(selection([0, 1, 1, 0], 0, false));
    assert_eq!(canvas.checked(), Some(false));
    canvas.select(selection([0, 2, 1, 0], 0, false));
    assert_eq!(canvas.checked(), Some(true));
    canvas.click("favorite");
    canvas.select(selection([0, 1, 1, 0], 0, false));
    canvas.select(selection([0, 2, 1, 0], 0, false));
    assert_eq!(canvas.checked(), Some(true));
}
