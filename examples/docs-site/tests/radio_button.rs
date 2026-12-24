//! The Radio button page (issue 610): the built page and its canvas preview.

use std::collections::{BTreeMap, BTreeSet};

use surface::{ExtendedDisplayList, Rect, Role, TextMeasurer};
use surface_app::{EditKey, Event, Runtime};
use surface_docs_site::{
    coverage::{Coverage, JSON},
    demos::radio_button::{layout, RadioButtonScene},
    pages::{self, Build},
    scene::{self, StoryApp},
    stories,
    template::Selection,
};

const PAGE: &str = "components/radio-button.html";
/// The `value` of each option, which also ends the ID of its radio.
const VALUES: [&str; 3] = ["standard", "express", "pickup"];
const LABELS: [&str; 3] = ["Standard", "Express", "Store pickup"];
const GROUPS: [&str; 3] = ["delivery", "state-enabled", "state-disabled"];
const SUPPORT: &str = "You can change this later.";
const ERROR: &str = "Choose a delivery option";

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

/// The start tag of the radio input whose `value` is `value`.
fn input<'a>(html: &'a str, value: &str) -> &'a str {
    html.split("<input ")
        .skip(1)
        .map(|part| part.split('>').next().unwrap())
        .find(|tag| tag.contains(&format!(" value=\"{value}\"")))
        .unwrap_or_else(|| panic!("no radio {value}"))
}

/// Which of the three radios have the flag, such as `checked`.
fn flags(html: &str, flag: &str) -> [bool; 3] {
    VALUES.map(|value| format!(" {} ", input(html, value)).contains(&format!(" {flag}")))
}

/// The HTML preview of one set of control values.
fn preview<'a>(html: &'a str, key: &str) -> &'a str {
    let start = format!("<template data-preview=\"{key}\">");
    let part = html
        .split_once(&start)
        .unwrap_or_else(|| panic!("no preview {key}"))
        .1;
    part.split("</template>").next().unwrap()
}

#[test]
fn the_page_comes_from_its_story() {
    let site = site();
    let page = page(&site, PAGE);
    assert!(page.contains("<h1>Radio button</h1>"));
    assert!(page.contains("Radio buttons select one option from a named group."));
    assert!(!page.contains("The demo for this family is not built yet."));
    let try_it = section(page, "try");
    for label in [
        "Selected",
        "Orientation",
        "Disabled option",
        "Disabled",
        "Supporting text",
        "Error",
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
    for label in ["Supporting text", "Error"] {
        let marked = format!(">{label}<span class=\"only\">HTML only</span>");
        assert!(try_it.contains(&marked), "{label}");
    }
    assert!(try_it.contains("<canvas"));
    assert!(try_it.contains("<surface-radio"));
    assert!(try_it.contains(">Delivery</legend>"));
    for label in LABELS {
        assert!(try_it.contains(&format!(">{label}</label>")), "{label}");
    }
    let sizes = section(page, "sizes");
    for (name, value) in [
        ("Row height", 40),
        ("Row floor with density", 28),
        ("Minimum touch target", 48),
        ("Ring", 20),
        ("Ring outline", 2),
        ("Dot", 10),
        ("State layer", 40),
        ("Gap to the label", 8),
    ] {
        assert!(
            sizes.contains(&format!("<td>{name}</td><td class=\"n\">{value}</td>")),
            "{name}"
        );
    }
    let usage = section(page, "usage");
    assert!(usage.contains("docs/material-web/selection.md"));
    assert!(usage.contains("Radio buttons let the user pick one option from a short list."));
    assert!(usage.contains("<h3>Accessibility</h3>"));
    let options = section(page, "opts");
    for name in [
        "legend",
        "selected_value",
        "orientation",
        "supporting_text",
        "error",
        "required",
        "layout",
        "state",
    ] {
        assert!(options.contains(name), "{name}");
    }
    assert!(section(page, "others").contains("radio_with_options_and_display_contrast"));
}

#[test]
fn the_state_cards_show_the_five_states() {
    let site = site();
    let states = section(page(&site, PAGE), "states");
    let cards: Vec<&str> = states.split("<div class=\"stc\"").skip(1).collect();
    let names = [
        "Selected",
        "Unselected",
        "Disabled option",
        "Disabled",
        "Error",
    ];
    assert_eq!(cards.len(), names.len());
    for (card, name) in cards.iter().zip(names) {
        let title = format!("<span class=\"stl\">{name}</span>");
        assert!(card.contains(&title), "{name}");
    }
    assert_eq!(flags(cards[0], "checked"), [true, false, false]);
    assert_eq!(flags(cards[0], "disabled"), [false; 3]);
    assert_eq!(flags(cards[1], "checked"), [false; 3]);
    assert_eq!(flags(cards[2], "checked"), [true, false, false]);
    assert_eq!(flags(cards[2], "disabled"), [false, true, false]);
    assert_eq!(flags(cards[3], "disabled"), [true; 3]);
    assert!(cards[4].contains("aria-invalid"));
    assert!(cards[4].contains(ERROR));
}

#[test]
fn the_overview_and_the_navigation_link_to_the_page() {
    let site = site();
    assert!(page(&site, "components/index.html").contains("href=\"radio-button.html\""));
    let home = page(&site, "index.html");
    let nav = &home[home.find("<nav").unwrap()..home.find("</nav>").unwrap()];
    assert!(nav.contains("radio-button.html"));
}

#[test]
fn there_is_a_preview_and_code_for_each_combination() {
    let site = site();
    let page = page(&site, PAGE);
    assert_eq!(page.matches("<template data-preview=").count(), 96);
    let mut all: BTreeMap<String, serde_json::Value> =
        serde_json::from_str(site.get("assets/radio-button-code.json").unwrap()).unwrap();
    // The texts of the HTML output view; `markup.rs` checks them.
    all.remove("html");
    assert_eq!(all.len(), 96 * 4 * 2);
    // Selected, Orientation, Disabled option, Disabled, Supporting text,
    // Error, density, theme.
    let code = |key: &str, form: &str| all[key][form].as_str().unwrap();
    let base = "0|0|0|0|0|0|0|0";
    for text in ["radio_group::<Plain>(", ".selected_value(\"standard\")"] {
        assert!(code(base, "html").contains(text), "{text}");
    }
    for text in ["radio_group_with_options(", "radio_with_options("] {
        assert!(code(base, "canvas").contains(text), "{text}");
    }
    let express = code("1|0|0|0|0|0|0|0", "html");
    assert!(express.contains(".selected_value(\"express\")"));
    assert!(!code("2|0|0|0|0|0|0|0", "html").contains("selected_value"));
    // The application passes the value, so the canvas call stays.
    for key in ["1|0|0|0|0|0|0|0", "2|0|0|0|0|0|0|0"] {
        assert_eq!(code(key, "canvas"), code(base, "canvas"), "{key}");
    }
    let changes: [(&str, &str, &[&str]); 3] = [
        (
            "0|1|0|0|0|0|0|0",
            "RadioOrientation::Horizontal",
            &["RadioGroupLayout::Horizontal"],
        ),
        (
            "0|0|1|0|0|0|0|0",
            "express.disabled(true)",
            &["express.state.disabled = true;"],
        ),
        (
            "0|0|0|1|0|0|0|0",
            "options.disabled(true)",
            &[
                "standard.state.disabled = true;",
                "express.state.disabled = true;",
                "pickup.state.disabled = true;",
            ],
        ),
    ];
    for (key, html, canvas) in changes {
        assert!(code(key, "html").contains(html), "{key}");
        for text in canvas {
            assert!(code(key, "canvas").contains(text), "{key} {text}");
        }
    }
    for (key, html) in [("0|0|0|0|1|0|0|0", SUPPORT), ("0|0|0|0|0|1|0|0", ERROR)] {
        assert!(!code(base, "html").contains(html), "{key}");
        assert!(code(key, "html").contains(html), "{key}");
        assert_eq!(code(key, "canvas"), code(base, "canvas"), "{key}");
    }
    let dense = all["0|0|0|0|0|0|3|0"]["facts"].as_str().unwrap();
    assert!(
        dense.contains("Ring 20 dp, row 28 dp at density -3."),
        "{dense}"
    );
    for key in ["0|0|0|0|1|0|0|0", "0|0|0|0|0|1|0|0"] {
        let facts = all[key]["facts"].as_str().unwrap();
        assert!(facts.contains("HTML version only"), "{key}: {facts}");
    }
}

#[test]
fn each_control_value_changes_the_html_preview() {
    let site = site();
    let page = page(&site, PAGE);
    let base = preview(page, "0|0|0|0|0|0");
    assert_eq!(flags(base, "checked"), [true, false, false]);
    assert_eq!(flags(base, "disabled"), [false; 3]);
    for text in ["--horizontal", "aria-invalid", SUPPORT, ERROR] {
        assert!(!base.contains(text), "{text}");
    }
    let express = preview(page, "1|0|0|0|0|0");
    assert_eq!(flags(express, "checked"), [false, true, false]);
    let none = preview(page, "2|0|0|0|0|0");
    assert_eq!(flags(none, "checked"), [false; 3]);
    assert!(preview(page, "0|1|0|0|0|0").contains("sm-radio-group--horizontal"));
    let option = preview(page, "1|0|1|0|0|0");
    assert_eq!(flags(option, "disabled"), [false, true, false]);
    assert_eq!(flags(option, "checked"), [false, true, false]);
    let off = preview(page, "0|0|0|1|0|0");
    assert_eq!(flags(off, "disabled"), [true; 3]);
    assert!(preview(page, "0|0|0|0|1|0").contains(SUPPORT));
    let error = preview(page, "0|0|0|0|1|1");
    assert!(error.contains(ERROR) && error.contains("aria-invalid"));
    assert!(!error.contains(SUPPORT), "the error replaces it");
    let disabled = preview(page, "0|0|0|1|0|1");
    assert!(!disabled.contains(ERROR) && !disabled.contains("aria-invalid"));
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
    for value in VALUES {
        assert!(
            ids.contains(format!("delivery-{value}").as_str()),
            "{value}"
        );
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
}

struct Fonts;

impl TextMeasurer for Fonts {
    fn measure(&mut self, text: &str, font: f32, width: Option<f32>) -> (f32, f32) {
        let natural = text.chars().count() as f32 * font * 0.6;
        let limit = width.unwrap_or(natural).max(font);
        (natural.min(limit), font * 1.5)
    }
}

type App = StoryApp<RadioButtonScene>;

/// Selected, Orientation, Disabled option, Disabled, Supporting text, Error.
fn selection(values: [usize; 6], density: usize, dark: bool) -> Selection {
    Selection::new(values.to_vec(), density, dark)
}

fn base() -> Selection {
    selection([0; 6], 0, false)
}

fn render(runtime: &mut Runtime<App>, selection: &Selection, width: f32) -> ExtendedDisplayList {
    let height = layout(selection, width).height;
    runtime.render_extended(width, height, &mut Fonts).unwrap()
}

fn run(selection: Selection, width: f32) -> (Runtime<App>, ExtendedDisplayList) {
    let size = layout(&selection, width);
    let app = App::new(selection.clone(), size.stacked);
    let mut runtime = Runtime::new(app).unwrap();
    runtime.set_reduced_motion(true);
    let list = render(&mut runtime, &selection, width);
    (runtime, list)
}

fn paint(selection: Selection) -> String {
    format!("{:?}", run(selection, 460.).1.ops())
}

/// Sets the controls of a running preview, as the page does.
fn set(runtime: &mut Runtime<App>, selection: &Selection) {
    scene::set_selection(selection.clone(), layout(selection, 460.).stacked);
    runtime.wake().unwrap();
    render(runtime, selection, 460.);
}

fn bounds(runtime: &Runtime<App>, id: &str) -> Rect {
    let node = runtime.dom().by_id(id).unwrap_or_else(|| panic!("no {id}"));
    runtime.computed().unwrap().nodes[node.index()].bounds
}

/// Whether each radio of a group is checked, and whether it is disabled.
fn radios(runtime: &Runtime<App>, group: &str) -> ([bool; 3], [bool; 3]) {
    let dom = runtime.dom();
    let nodes = VALUES.map(|value| {
        let id = format!("{group}-{value}");
        let node = dom.by_id(&id).unwrap_or_else(|| panic!("no {id}"));
        let node = dom.get(node).unwrap();
        assert_eq!(node.role(), Role::Radio, "{id}");
        (node.is_checked() == Some(true), node.is_disabled())
    });
    (nodes.map(|node| node.0), nodes.map(|node| node.1))
}

fn checked(runtime: &Runtime<App>) -> [bool; 3] {
    radios(runtime, "delivery").0
}

fn click(runtime: &mut Runtime<App>, selection: &Selection, id: &str) {
    let b = bounds(runtime, id);
    let (x, y) = (b.x + b.width / 2., b.y + b.height / 2.);
    runtime.dispatch(Event::PointerDown { x, y }).unwrap();
    runtime.dispatch(Event::PointerUp { x, y }).unwrap();
    render(runtime, selection, 460.);
}

fn key(runtime: &mut Runtime<App>, selection: &Selection, key: EditKey) {
    runtime
        .dispatch(Event::Edit {
            key,
            extend: false,
            by_word: false,
        })
        .unwrap();
    render(runtime, selection, 460.);
}

fn tab(runtime: &mut Runtime<App>, selection: &Selection) {
    runtime
        .dispatch(Event::FocusNext { reverse: false })
        .unwrap();
    render(runtime, selection, 460.);
}

#[test]
fn each_control_of_the_canvas_form_changes_the_canvas() {
    let start = base();
    assert_eq!(Selection::of(&stories::radio_button::STORY), start);
    let before = paint(start);
    for changed in [
        selection([1, 0, 0, 0, 0, 0], 0, false),
        selection([2, 0, 0, 0, 0, 0], 0, false),
        selection([0, 1, 0, 0, 0, 0], 0, false),
        selection([0, 0, 1, 0, 0, 0], 0, false),
        selection([0, 0, 0, 1, 0, 0], 0, false),
        selection([0; 6], 0, true),
    ] {
        assert_ne!(paint(changed.clone()), before, "{changed:?}");
    }
    // The canvas has no supporting text and no error.
    assert_eq!(paint(selection([0, 0, 0, 0, 1, 0], 0, false)), before);
    assert_eq!(paint(selection([0, 0, 0, 0, 0, 1], 0, false)), before);
}

#[test]
fn the_canvas_names_its_group_and_draws_the_name() {
    let (runtime, list) = run(base(), 460.);
    let dom = runtime.dom();
    for group in GROUPS {
        let node = dom.get(dom.by_id(group).unwrap()).unwrap();
        assert_eq!(node.role(), Role::RadioGroup, "{group}");
        assert_eq!(node.name(), "Delivery", "{group}");
    }
    let ops = format!("{:?}", list.ops());
    for text in ["Delivery", "Standard", "Express", "Store pickup"] {
        assert!(ops.contains(text), "{text}");
    }
}

#[test]
fn the_canvas_radio_groups_fit_their_canvas() {
    for orientation in [0, 1] {
        for density in 0..4 {
            for width in [300., 460., 640.] {
                let selection = selection([0, orientation, 1, 0, 0, 0], density, false);
                let height = layout(&selection, width).height;
                let (runtime, _) = run(selection, width);
                for group in GROUPS {
                    for value in VALUES {
                        let id = format!("{group}-{value}");
                        let b = bounds(&runtime, &id);
                        assert!(
                            b.x >= 0.
                                && b.y >= 0.
                                && b.x + b.width <= width
                                && b.y + b.height <= height,
                            "{orientation} {density} {id} at {width}: {b:?} in {height}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn the_canvas_groups_follow_orientation() {
    for orientation in [0, 1] {
        let (runtime, _) = run(selection([0, orientation, 0, 0, 0, 0], 0, false), 640.);
        for group in GROUPS {
            let first = bounds(&runtime, &format!("{group}-standard"));
            let second = bounds(&runtime, &format!("{group}-express"));
            if orientation == 0 {
                assert!(second.y > first.y, "{group}: {first:?} {second:?}");
            } else {
                assert_eq!(second.y, first.y, "{group}");
                assert!(second.x > first.x, "{group}: {first:?} {second:?}");
            }
        }
    }
}

#[test]
fn the_fixed_canvas_groups_follow_selected_and_their_caption() {
    for selected in 0..3 {
        let (runtime, _) = run(selection([selected, 0, 0, 0, 0, 0], 0, false), 460.);
        let expected = [selected == 0, selected == 1, false];
        for group in GROUPS {
            assert_eq!(radios(&runtime, group).0, expected, "{group}");
        }
        assert_eq!(radios(&runtime, "state-enabled").1, [false; 3]);
        assert_eq!(radios(&runtime, "state-disabled").1, [true; 3]);
    }
}

#[test]
fn keys_move_and_check_in_the_live_group_only() {
    for orientation in [0, 1] {
        let selection = selection([0, orientation, 0, 0, 0, 0], 0, false);
        let (mut runtime, _) = run(selection.clone(), 460.);
        // One Tab stop: the fixed groups take none.
        for _ in 0..3 {
            tab(&mut runtime, &selection);
            assert_eq!(runtime.focused(), Some("delivery-standard"));
        }
        let next = if orientation == 0 {
            EditKey::Down
        } else {
            EditKey::Right
        };
        for index in [1, 2, 0] {
            key(&mut runtime, &selection, next);
            let id = format!("delivery-{}", VALUES[index]);
            assert_eq!(runtime.focused(), Some(id.as_str()));
            assert_eq!(checked(&runtime), [index == 0, index == 1, index == 2]);
        }
    }
}

#[test]
fn space_checks_the_first_radio_of_an_empty_group() {
    let selection = selection([2, 0, 0, 0, 0, 0], 0, false);
    let (mut runtime, _) = run(selection.clone(), 460.);
    tab(&mut runtime, &selection);
    assert_eq!(runtime.focused(), Some("delivery-standard"));
    assert_eq!(checked(&runtime), [false; 3]);
    runtime.dispatch(Event::Activate).unwrap();
    render(&mut runtime, &selection, 460.);
    assert_eq!(checked(&runtime), [true, false, false]);
}

#[test]
fn a_disabled_option_takes_no_input() {
    let selection = selection([0, 0, 1, 0, 0, 0], 0, false);
    let (mut runtime, _) = run(selection.clone(), 460.);
    assert_eq!(radios(&runtime, "delivery").1, [false, true, false]);
    click(&mut runtime, &selection, "delivery-express");
    assert_eq!(checked(&runtime), [true, false, false]);
    tab(&mut runtime, &selection);
    key(&mut runtime, &selection, EditKey::Down);
    assert_eq!(runtime.focused(), Some("delivery-pickup"));
    assert_eq!(checked(&runtime), [false, false, true]);
}

#[test]
fn a_disabled_live_group_takes_no_focus_and_no_click() {
    let selection = selection([0, 0, 0, 1, 0, 0], 0, false);
    let (mut runtime, _) = run(selection.clone(), 460.);
    assert_eq!(radios(&runtime, "delivery").1, [true; 3]);
    let _ = runtime.dispatch(Event::FocusNext { reverse: false });
    assert_eq!(runtime.focused(), None);
    click(&mut runtime, &selection, "delivery-express");
    assert_eq!(checked(&runtime), [true, false, false]);
}

#[test]
fn the_canvas_keeps_the_choice_until_selected_changes() {
    let (mut runtime, _) = run(base(), 460.);
    click(&mut runtime, &base(), "delivery-pickup");
    assert_eq!(checked(&runtime), [false, false, true]);
    // The fixed groups show the control, not the choice.
    assert_eq!(radios(&runtime, "state-enabled").0, [true, false, false]);
    for other in [
        selection([0, 1, 0, 0, 0, 0], 0, false),
        selection([0, 0, 1, 0, 0, 0], 0, false),
        selection([0, 0, 0, 1, 0, 0], 0, false),
        selection([0, 0, 0, 0, 1, 1], 0, false),
        selection([0; 6], 3, true),
        base(),
    ] {
        set(&mut runtime, &other);
        assert_eq!(checked(&runtime), [false, false, true], "{other:?}");
    }
    set(&mut runtime, &selection([2, 0, 0, 0, 0, 0], 0, false));
    assert_eq!(checked(&runtime), [false; 3]);
    set(&mut runtime, &selection([1, 0, 0, 0, 0, 0], 0, false));
    assert_eq!(checked(&runtime), [false, true, false]);
    set(&mut runtime, &base());
    assert_eq!(checked(&runtime), [true, false, false]);
}
