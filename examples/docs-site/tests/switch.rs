//! The Switch page (issue 488): the built page and its canvas preview.

use std::collections::{BTreeMap, BTreeSet};

use surface::{ExtendedDisplayList, TextMeasurer};
use surface_app::{Event, Runtime};
use surface_docs_site::{
    coverage::{Coverage, JSON},
    demos::switch::{layout, SwitchScene},
    pages::{self, Build},
    scene::StoryApp,
    stories,
    template::Selection,
};

const PAGE: &str = "components/switch.html";
const IDS: [&str; 3] = ["wifi", "state-enabled", "state-disabled"];
const SUPPORT: &str = "Connects to saved networks";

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
    assert!(page.contains("<h1>Switch</h1>"));
    assert!(page.contains("A switch turns one setting on or off."));
    assert!(!page.contains("The demo for this family is not built yet."));
    let try_it = section(page, "try");
    for label in [
        "Selected",
        "Icons",
        "Supporting text",
        "Disabled",
        "Density",
        "Theme",
    ] {
        assert!(
            try_it.contains(&format!(">{label}</span>"))
                || try_it.contains(&format!(">{label}<span")),
            "{label}"
        );
    }
    assert_eq!(try_it.matches("HTML only").count(), 1);
    assert!(try_it.contains("<canvas"));
    assert!(try_it.contains("<surface-switch"));
    assert!(try_it.contains("role=\"switch\""));
    let states = section(page, "states");
    for name in ["Off", "On", "Disabled off", "Disabled on"] {
        assert!(states.contains(&format!(">{name}</span>")), "{name}");
    }
    let sizes = section(page, "sizes");
    for (name, value) in [
        ("Track width", 52),
        ("Track height", 32),
        ("Thumb, off", 16),
        ("Thumb, on or with an icon", 24),
        ("Thumb, pressed", 28),
        ("Row height", 40),
    ] {
        assert!(
            sizes.contains(&format!("<td>{name}</td><td class=\"n\">{value}</td>")),
            "{name}"
        );
    }
    let usage = section(page, "usage");
    assert!(usage.contains("docs/material-web/selection.md"));
    assert!(usage.contains("A switch turns one setting on or off."));
    assert!(usage.contains("<h3>Accessibility</h3>"));
    let options = section(page, "opts");
    for name in ["state", "icons", "supporting_text", "required"] {
        assert!(options.contains(name), "{name}");
    }
    let others = section(page, "others");
    assert!(others.contains("switch_with_options_and_drag"));
}

#[test]
fn the_overview_and_the_navigation_link_to_the_page() {
    let site = site();
    assert!(page(&site, "components/index.html").contains("href=\"switch.html\""));
    let home = page(&site, "index.html");
    let nav = &home[home.find("<nav").unwrap()..home.find("</nav>").unwrap()];
    assert!(nav.contains("switch.html"));
}

#[test]
fn there_is_a_preview_and_code_for_each_combination() {
    let site = site();
    let page = page(&site, PAGE);
    assert_eq!(page.matches("<template data-preview=").count(), 16);
    let mut all: BTreeMap<String, serde_json::Value> =
        serde_json::from_str(site.get("assets/switch-code.json").unwrap()).unwrap();
    // The texts of the HTML output view; `markup.rs` checks them.
    all.remove("html");
    assert_eq!(all.len(), 16 * 4 * 2);
    // Selected, Icons, Supporting text, Disabled, density, theme.
    let code = |key: &str, form: &str| all[key][form].as_str().unwrap();
    let base = "0|0|0|0|0|0";
    assert!(code(base, "html").contains("switch::<Plain>(options)"));
    assert!(code(base, "canvas").contains("theme.switch_with_options("));
    for (key, html, canvas) in [
        ("1|0|0|0|0|0", ".checked(true)", None),
        ("0|1|0|0|0|0", ".icons(true)", Some("MaterialSymbol::Check")),
        ("0|0|1|0|0|0", SUPPORT, None),
        (
            "0|0|0|1|0|0",
            ".disabled(true)",
            Some("options.state.disabled = true;"),
        ),
    ] {
        assert!(code(key, "html").contains(html), "{key}");
        match canvas {
            Some(text) => assert!(code(key, "canvas").contains(text), "{key}"),
            // The application passes the value, so the call stays.
            None => assert_eq!(code(key, "canvas"), code(base, "canvas"), "{key}"),
        }
    }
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
    for name in ["for", "aria-describedby", "aria-labelledby"] {
        for reference in attributes(states, name) {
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

fn run(selection: Selection, width: f32) -> (Runtime<StoryApp<SwitchScene>>, ExtendedDisplayList) {
    let size = layout(&selection, width);
    let app = StoryApp::<SwitchScene>::new(selection, size.stacked);
    let mut runtime = Runtime::new(app).unwrap();
    runtime.set_reduced_motion(true);
    let list = runtime
        .render_extended(width, size.height, &mut Fonts)
        .unwrap();
    (runtime, list)
}

fn selection(values: [usize; 4], density: usize, dark: bool) -> Selection {
    Selection::new(values.to_vec(), density, dark)
}

fn paint(selection: Selection) -> String {
    format!("{:?}", run(selection, 460.).1.ops())
}

#[test]
fn each_control_of_the_canvas_form_changes_the_canvas() {
    let base = selection([0; 4], 0, false);
    assert_eq!(Selection::of(&stories::switch::STORY), base);
    let before = paint(base);
    for changed in [
        selection([1, 0, 0, 0], 0, false),
        selection([0, 1, 0, 0], 0, false),
        selection([0, 0, 0, 1], 0, false),
        selection([0; 4], 0, true),
    ] {
        assert_ne!(paint(changed.clone()), before, "{changed:?}");
    }
    // The canvas has no supporting text.
    assert_eq!(paint(selection([0, 0, 1, 0], 0, false)), before);
}

#[test]
fn the_three_canvas_switches_fit_their_canvas() {
    for density in 0..4 {
        for width in [300., 460., 640.] {
            let selection = selection([1, 1, 0, 0], density, false);
            let height = layout(&selection, width).height;
            let (runtime, _) = run(selection, width);
            for id in IDS {
                let node = runtime.dom().by_id(id).unwrap_or_else(|| panic!("no {id}"));
                let b = runtime.computed().unwrap().nodes[node.index()].bounds;
                assert!(
                    b.x >= 0. && b.y >= 0. && b.x + b.width <= width && b.y + b.height <= height,
                    "{density} {id} at {width}: {b:?} in {height}"
                );
            }
        }
    }
}

#[test]
fn the_fixed_canvas_switches_follow_selected_and_icons() {
    for selected in [0, 1] {
        for icons in [0, 1] {
            let (runtime, _) = run(selection([selected, icons, 0, 0], 0, false), 460.);
            let dom = runtime.dom();
            for id in ["state-enabled", "state-disabled"] {
                let node = dom.get(dom.by_id(id).unwrap()).unwrap();
                assert_eq!(node.is_checked(), Some(selected == 1), "{id}");
                let icon = dom.by_id(&format!("{id}-icon"));
                assert_eq!(icon.is_some(), icons == 1, "{id}");
            }
        }
    }
}

#[test]
fn keyboard_reaches_and_toggles_the_live_switch_only() {
    let (mut runtime, first) = run(selection([0; 4], 0, false), 460.);
    for _ in 0..3 {
        runtime
            .dispatch(Event::FocusNext { reverse: false })
            .unwrap();
        assert_eq!(runtime.focused(), Some("wifi"));
    }
    let height = layout(&selection([0; 4], 0, false), 460.).height;
    let focused = format!(
        "{:?}",
        runtime
            .render_extended(460., height, &mut Fonts)
            .unwrap()
            .ops()
    );
    assert_ne!(focused, format!("{:?}", first.ops()));
    runtime.dispatch(Event::Activate).unwrap();
    let after = runtime.render_extended(460., height, &mut Fonts).unwrap();
    assert_ne!(format!("{:?}", after.ops()), focused);
}

#[test]
fn a_disabled_live_switch_takes_no_focus() {
    let (mut runtime, _) = run(selection([0, 0, 0, 1], 0, false), 460.);
    let _ = runtime.dispatch(Event::FocusNext { reverse: false });
    assert_eq!(runtime.focused(), None);
}
