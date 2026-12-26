//! The Tabs page (issue 488): the built page and its canvas preview.

use std::collections::{BTreeMap, BTreeSet};

use surface::{ExtendedDisplayList, TextMeasurer};
use surface_app::{EditKey, Event, Runtime};
use surface_docs_site::{
    coverage::{Coverage, JSON},
    demos::tabs::{layout, TabsScene},
    pages::{self, Build},
    scene::StoryApp,
    stories,
    template::Selection,
};

const PAGE: &str = "components/tabs.html";
const ITEMS: [&str; 3] = ["general", "billing", "team"];
const BARS: [&str; 2] = ["state-enabled", "state-disabled"];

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
    assert!(page.contains("<h1>Tabs</h1>"));
    assert!(page.contains("Tabs organize related views into switchable panels."));
    assert!(!page.contains("The demo for this family is not built yet."));
    let try_it = section(page, "try");
    for label in [
        "Appearance",
        "Icons",
        "Disabled tab",
        "Badge",
        "Activation",
        "Density",
        "Theme",
    ] {
        assert!(
            try_it.contains(&format!(">{label}</span>"))
                || try_it.contains(&format!(">{label}<span")),
            "{label}"
        );
    }
    assert!(try_it.contains(">Badge<span class=\"only\">HTML only</span>"));
    assert!(try_it.contains(">Activation<span class=\"only\">Canvas only</span>"));
    assert!(try_it.contains("<canvas"));
    assert!(try_it.contains("<surface-tabs"));
    for text in [
        "Name and time zone of the workspace.",
        "Invoices and payment method.",
        "Members and their roles.",
    ] {
        assert!(try_it.contains(text), "{text}");
    }
    let states = section(page, "states");
    for name in ["Default", "Disabled tab"] {
        assert!(states.contains(&format!(">{name}</span>")), "{name}");
    }
    let sizes = section(page, "sizes");
    for (name, value) in [
        ("Height", 48),
        ("Height with icon and label, Primary", 64),
        ("Primary indicator", 3),
        ("Secondary indicator", 2),
        ("Icon", 24),
    ] {
        assert!(
            sizes.contains(&format!("<td>{name}</td><td class=\"n\">{value}</td>")),
            "{name}"
        );
    }
    let usage = section(page, "usage");
    assert!(usage.contains("docs/material-web/tabs.md"));
    assert!(usage.contains("<h3>Accessibility</h3>"));
    let options = section(page, "opts");
    for name in ["activation", "panel_id", "active_index", "badge"] {
        assert!(options.contains(name), "{name}");
    }
    assert!(section(page, "others").contains("tab_bar_with_badges"));
}

#[test]
fn the_overview_and_the_navigation_link_to_the_page() {
    let site = site();
    assert!(page(&site, "components/index.html").contains("href=\"tabs.html\""));
    let home = page(&site, "index.html");
    let nav = &home[home.find("<nav").unwrap()..home.find("</nav>").unwrap()];
    assert!(nav.contains("tabs.html"));
}

#[test]
fn there_is_a_preview_and_code_for_each_value_of_each_control() {
    let site = site();
    let page = page(&site, PAGE);
    assert_eq!(page.matches("<template data-preview=").count(), 32);
    let mut all: BTreeMap<String, serde_json::Value> =
        serde_json::from_str(site.get("assets/tabs-code.json").unwrap()).unwrap();
    // The texts of the HTML output view; `markup.rs` checks them.
    all.remove("html");
    assert_eq!(all.len(), 32 * 4 * 2);
    // Appearance, Icons, Disabled tab, Badge, Activation, density, theme.
    let code = |key: &str, form: &str| all[key][form].as_str().unwrap();
    let base = "0|0|0|0|0|0|0";
    assert!(code(base, "html").contains("tabs::<Plain>("));
    assert!(code(base, "canvas").contains(".tab_bar("));
    assert!(code(base, "canvas").contains(".tab_panel("));
    for (key, html, canvas) in [
        (
            "1|0|0|0|0|0|0",
            Some("TabsAppearance::Secondary"),
            Some("options.kind = TabBarKind::Secondary;"),
        ),
        (
            "0|1|0|0|0|0|0",
            Some("MaterialSymbol::Mail"),
            Some("MaterialSymbol::Mail.icon()"),
        ),
        (
            "0|0|1|0|0|0|0",
            Some("team.disabled(true)"),
            Some("team.disabled = true;"),
        ),
        ("0|0|0|1|0|0|0", Some(".badge(\"2\")"), None),
        (
            "0|0|0|0|1|0|0",
            None,
            Some("options.activation = TabActivation::Automatic;"),
        ),
    ] {
        for (form, wanted) in [("html", html), ("canvas", canvas)] {
            match wanted {
                Some(text) => assert!(code(key, form).contains(text), "{key} {form}"),
                None => assert_eq!(code(key, form), code(base, form), "{key} {form}"),
            }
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
    for name in ["aria-controls", "aria-labelledby"] {
        let references = attributes(states, name);
        assert!(!references.is_empty(), "{name}");
        for reference in references {
            for id in reference.split(' ') {
                assert!(ids.contains(id), "{name}={id}");
            }
        }
    }
    assert!(!states.contains(" tabindex=\"0\""));
}

struct Fonts;

impl TextMeasurer for Fonts {
    fn measure(&mut self, text: &str, font: f32, width: Option<f32>) -> (f32, f32) {
        let natural = text.chars().count() as f32 * font * 0.6;
        let limit = width.unwrap_or(natural).max(font);
        (natural.min(limit), font * 1.5)
    }
}

/// Appearance, Icons, Disabled tab, Badge, Activation.
fn selection(values: [usize; 5], density: usize, dark: bool) -> Selection {
    Selection::new(values.to_vec(), density, dark)
}

fn render(
    runtime: &mut Runtime<StoryApp<TabsScene>>,
    selection: &Selection,
    width: f32,
) -> ExtendedDisplayList {
    let height = layout(selection, width).height;
    runtime.render_extended(width, height, &mut Fonts).unwrap()
}

fn run(selection: Selection, width: f32) -> (Runtime<StoryApp<TabsScene>>, ExtendedDisplayList) {
    let size = layout(&selection, width);
    let app = StoryApp::<TabsScene>::new(selection.clone(), size.stacked);
    let mut runtime = Runtime::new(app).unwrap();
    runtime.set_reduced_motion(true);
    // The first frame gives the scene the width of the canvas.
    render(&mut runtime, &selection, width);
    let list = render(&mut runtime, &selection, width);
    (runtime, list)
}

fn paint(selection: Selection) -> String {
    format!("{:?}", run(selection, 460.).1.ops())
}

fn selected(runtime: &Runtime<StoryApp<TabsScene>>, id: &str) -> Option<bool> {
    let dom = runtime.dom();
    dom.get(dom.by_id(id).unwrap_or_else(|| panic!("no {id}")))
        .unwrap()
        .is_selected()
}

#[test]
fn each_control_of_the_canvas_form_changes_the_canvas() {
    let base = selection([0; 5], 0, false);
    assert_eq!(Selection::of(&stories::tabs::STORY), base);
    let before = paint(base);
    for changed in [
        selection([1, 0, 0, 0, 0], 0, false),
        selection([0, 1, 0, 0, 0], 0, false),
        selection([0, 0, 1, 0, 0], 0, false),
        selection([0; 5], 2, false),
        selection([0; 5], 0, true),
    ] {
        assert_ne!(paint(changed.clone()), before, "{changed:?}");
    }
    // The canvas draws no badge, and activation shows only with the keys.
    assert_eq!(paint(selection([0, 0, 0, 1, 0], 0, false)), before);
    assert_eq!(paint(selection([0, 0, 0, 0, 1], 0, false)), before);
}

#[test]
fn the_canvas_tabs_fit_their_canvas() {
    for appearance in [0, 1] {
        for density in 0..4 {
            for width in [300., 460., 640.] {
                let selection = selection([appearance, 1, 1, 0, 0], density, false);
                let height = layout(&selection, width).height;
                let (runtime, _) = run(selection, width);
                let live = ITEMS.map(str::to_owned).into_iter();
                let fixed = BARS
                    .iter()
                    .flat_map(|bar| ITEMS.map(|item| format!("{bar}-{item}")));
                for id in live.chain(fixed).chain(["settings-panel-general".into()]) {
                    let node = runtime
                        .dom()
                        .by_id(&id)
                        .unwrap_or_else(|| panic!("no {id}"));
                    let b = runtime.computed().unwrap().nodes[node.index()].bounds;
                    assert!(
                        b.x >= 0.
                            && b.y >= 0.
                            && b.x + b.width <= width
                            && b.y + b.height <= height,
                        "{appearance} {density} {id} at {width}: {b:?} in {height}"
                    );
                }
            }
        }
    }
}

#[test]
fn the_fixed_canvas_tabs_follow_appearance_icons_and_their_caption() {
    for appearance in [0, 1] {
        for icons in [0, 1] {
            // The Disabled tab control does not change the fixed bars.
            for off in [0, 1] {
                let selection = selection([appearance, icons, off, 0, 0], 0, false);
                let (runtime, _) = run(selection, 460.);
                let dom = runtime.dom();
                for bar in BARS {
                    for item in ITEMS {
                        let id = format!("{bar}-{item}");
                        let node = dom.get(dom.by_id(&id).unwrap()).unwrap();
                        assert_eq!(node.is_selected(), Some(item == "general"), "{id}");
                        let disabled = bar == "state-disabled" && item == "team";
                        assert_eq!(node.is_disabled(), disabled, "{id}");
                        let icon = dom.by_id(&format!("{id}-icon"));
                        assert_eq!(icon.is_some(), icons == 1, "{id}");
                    }
                }
            }
        }
    }
}

#[test]
fn keys_move_and_select_as_activation_says() {
    for activation in [0, 1] {
        let selection = selection([0, 0, 0, 0, activation], 0, false);
        let (mut runtime, _) = run(selection.clone(), 460.);
        runtime
            .dispatch(Event::FocusNext { reverse: false })
            .unwrap();
        assert_eq!(runtime.focused(), Some("general"));
        runtime
            .dispatch(Event::Edit {
                key: EditKey::Right,
                extend: false,
                by_word: false,
            })
            .unwrap();
        render(&mut runtime, &selection, 460.);
        assert_eq!(runtime.focused(), Some("billing"));
        assert_eq!(selected(&runtime, "billing"), Some(activation == 1));
        if activation == 0 {
            runtime.dispatch(Event::Activate).unwrap();
            render(&mut runtime, &selection, 460.);
        }
        assert_eq!(selected(&runtime, "billing"), Some(true));
        assert!(runtime.dom().by_id("settings-panel-billing").is_some());
        assert!(runtime.dom().by_id("settings-panel-general").is_none());
    }
}

#[test]
fn a_disabled_tab_is_never_the_selected_one() {
    let base = selection([0; 5], 0, false);
    let (mut runtime, _) = run(base.clone(), 460.);
    let team = runtime.dom().by_id("team").unwrap();
    let b = runtime.computed().unwrap().nodes[team.index()].bounds;
    let (x, y) = (b.x + b.width / 2., b.y + b.height / 2.);
    runtime.dispatch(Event::PointerDown { x, y }).unwrap();
    runtime.dispatch(Event::PointerUp { x, y }).unwrap();
    render(&mut runtime, &base, 460.);
    assert_eq!(selected(&runtime, "team"), Some(true));
    let off = selection([0, 0, 1, 0, 0], 0, false);
    let mut app = StoryApp::<TabsScene>::new(off.clone(), true);
    surface_app::Application::update(&mut app, TabsScene::choose("team"));
    let mut runtime = Runtime::new(app).unwrap();
    render(&mut runtime, &off, 460.);
    assert_eq!(selected(&runtime, "team"), Some(false));
    assert_eq!(selected(&runtime, "general"), Some(true));
}

#[test]
fn the_html_preview_has_the_note_of_the_board() {
    let site = site();
    let try_it = section(page(&site, PAGE), "try");
    assert!(try_it.contains(
        "<p class=\"pnote\"><span>Arrow keys move and select at once. With JavaScript off the \
         chosen tab and its panel show; the other tabs do not switch. Use links for tabs that \
         must switch then.</span></p>"
    ));
}

/// Where the canvas bar is higher than the number, the fact line says so. A
/// label never changes the height: a tab with an icon has one line.
#[test]
fn the_fact_line_names_the_height_of_a_canvas_tab_with_an_icon() {
    let site = site();
    let all: BTreeMap<String, serde_json::Value> =
        serde_json::from_str(site.get("assets/tabs-code.json").unwrap()).unwrap();
    for (appearance, numbers, canvas) in [
        (0, [64, 60, 56, 52], [64, 64, 64, 64]),
        (1, [48, 44, 40, 36], [48, 44, 40, 40]),
    ] {
        for density in 0..4 {
            let (number, drawn) = (numbers[density], canvas[density]);
            let mut fact = format!("Tabs {number} dp high at density {}.", -(density as i32));
            if drawn != number {
                fact.pop();
                fact += &format!(" in the HTML version, and {drawn} dp high on the canvas.");
            }
            let key = format!("{appearance}|1|0|0|0|{density}|0");
            assert_eq!(all[&key]["facts"].as_str(), Some(fact.as_str()), "{key}");
            let chosen = selection([appearance, 1, 0, 0, 0], density, false);
            let (runtime, _) = run(chosen, 390.);
            for bar in BARS {
                for item in ITEMS {
                    let id = format!("{bar}-{item}");
                    let node = runtime.dom().by_id(&id).unwrap();
                    let bounds = runtime.computed().unwrap().nodes[node.index()].bounds;
                    assert_eq!(bounds.height, drawn as f32, "{id} at {key}");
                }
            }
        }
    }
}
