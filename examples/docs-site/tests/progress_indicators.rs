//! The Progress indicator page (issue 610): the built page and its canvas
//! preview. The plan is in "Batch 2 pages" of `docs/docs-site.md`.

use std::collections::{BTreeMap, BTreeSet};

use surface::{ExtendedDisplayList, Role, TextMeasurer};
use surface_app::{Event, Runtime};
use surface_docs_site::{
    coverage::{Coverage, JSON},
    demos::{
        progress_indicators::{layout, ProgressIndicatorsScene},
        DEMOS,
    },
    pages::{self, Build},
    scene::{self, Layout, StoryApp},
    stories,
    template::Selection,
};

const PAGE: &str = "components/progress-indicators.html";
const IDS: [&str; 3] = ["upload", "state-enabled", "state-disabled"];
const NAME: &str = "Uploading photos";
/// The values of the Progress control, as `aria-valuenow` and as the canvas
/// range. The last one is Indeterminate.
const PERCENT: [Option<&str>; 4] = [Some("25"), Some("65"), Some("100"), None];
const FRACTION: [Option<f64>; 4] = [Some(0.25), Some(0.65), Some(1.), None];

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
    assert!(page.contains("<h1>Progress indicators</h1>"));
    assert!(page.contains(
        "A progress indicator shows how far an operation has come, or that it is still running."
    ));
    assert!(!page.contains("The demo for this family is not built yet."));

    let try_it = section(page, "try");
    let mut at = 0;
    for label in ["Type", "Shape", "Progress", "Density", "Theme"] {
        let next = try_it
            .find(&format!(">{label}</span>"))
            .unwrap_or_else(|| panic!("no control {label}"));
        assert!(next > at, "{label} is out of order");
        at = next;
    }
    for value in [
        "Linear",
        "Circular",
        "Flat",
        "Wavy",
        "25%",
        "65%",
        "100%",
        "Indeterminate",
    ] {
        assert!(try_it.contains(&format!(">{value}</button>")), "{value}");
    }
    // Every control changes both forms.
    assert!(!try_it.contains("HTML only</span>"));
    assert!(!try_it.contains("Canvas only</span>"));
    assert!(try_it.contains("<canvas"));
    for text in [
        "role=\"progressbar\"",
        "aria-label=\"Uploading photos\"",
        "aria-valuenow=\"65\"",
        "sm-progress--linear",
        "sm-progress--flat",
    ] {
        assert!(try_it.contains(text), "{text}");
    }
    // The canvas draws a wavy indicator flat near both ends.
    assert!(try_it.contains("95%"));

    let states = section(page, "states");
    for (name, note) in [
        ("Indeterminate", "No value."),
        ("Determinate", "value(0.65)"),
        ("Complete", "value(1.0)"),
    ] {
        assert!(states.contains(&format!(">{name}</span>")), "{name}");
        assert!(states.contains(note), "{note}");
    }

    let usage = section(page, "usage");
    assert!(usage.contains("docs/material-web/progress.md"));
    assert!(usage.contains("how far an operation has come"));
    assert!(usage.contains("<h3>Accessibility</h3>"));

    let options = section(page, "opts");
    for name in [
        "kind",
        "shape",
        "value",
        "value_text",
        "live_value",
        "state",
        "elapsed_ms",
        "reduced_motion",
        "active",
        "track",
    ] {
        assert!(
            options.contains(&format!("<strong>{name}</strong>")),
            "{name}"
        );
    }
}

#[test]
fn the_sizes_are_the_token_numbers_and_say_which_form_uses_them() {
    let site = site();
    let sizes = section(page(&site, PAGE), "sizes").to_lowercase();
    let rows: Vec<(&str, &str)> = sizes
        .split("<tr><td>")
        .skip(1)
        .map(|row| {
            let (name, rest) = row.split_once("</td><td class=\"n\">").expect("a number");
            (name, rest.split('<').next().unwrap())
        })
        .collect();
    let has = |words: &[&str], value: &str| {
        rows.iter()
            .any(|(name, dp)| *dp == value && words.iter().all(|word| name.contains(word)))
    };
    for (words, value) in [
        (&["linear", "height"][..], "4"),
        (&["circular", "html"][..], "48"),
        (&["circular", "floor", "html"][..], "32"),
        (&["stroke"][..], "4"),
        (&["gap", "canvas"][..], "4"),
        (&["stop", "canvas"][..], "4"),
    ] {
        assert!(has(words, value), "{words:?} {value}: {rows:?}");
    }
}

#[test]
fn the_facts_follow_the_type_and_the_shape() {
    let demo = DEMOS
        .iter()
        .find(|demo| demo.story.family == "progress-indicators")
        .expect("a demo");
    let facts = demo.text.facts.expect("facts");
    // The height of the HTML version.
    for (values, height) in [([0, 0, 1], 4.), ([0, 1, 1], 10.), ([1, 0, 1], 48.)] {
        let facts = facts(&selection(values, 0, false));
        assert_eq!(facts.height, height, "{values:?}");
        let text = facts.text.replace("{h}", &facts.height.to_string());
        assert!(text.contains(&format!("{height} dp")), "{values:?}: {text}");
    }
    assert!(site()[PAGE].contains("id=\"facts\""));
}

#[test]
fn the_other_builders_are_listed() {
    let site = site();
    let page = page(&site, PAGE);
    let code = section(page, "code");
    for name in [
        "linear_progress_indicator",
        "circular_progress_indicator",
        "progress_indicator",
    ] {
        assert!(code.contains(&format!(">{name}</span>")), "{name}");
    }
    let others = section(page, "others");
    for name in [
        "linear_progress",
        "circular_progress",
        "linear_progress_indicator_with_colors",
        "linear_progress_indicator_with_style",
        "circular_progress_indicator_with_colors",
        "circular_progress_indicator_with_style",
        "circular_progress_indicator_with_size",
    ] {
        assert!(
            others.contains(&format!("<strong>{name}</strong>")),
            "{name}"
        );
    }
    // The previews show these, so they are not "other".
    for name in [
        "progress_indicator",
        "linear_progress_indicator",
        "circular_progress_indicator",
    ] {
        assert!(
            !others.contains(&format!("<strong>{name}</strong>")),
            "{name}"
        );
    }
}

#[test]
fn the_overview_and_the_navigation_link_to_the_page() {
    let site = site();
    assert!(page(&site, "components/index.html").contains("href=\"progress-indicators.html\""));
    let home = page(&site, "index.html");
    let nav = &home[home.find("<nav").unwrap()..home.find("</nav>").unwrap()];
    assert!(nav.contains("progress-indicators.html"));
}

#[test]
fn there_is_a_preview_for_each_combination() {
    let site = site();
    let page = page(&site, PAGE);
    assert_eq!(page.matches("<template data-preview=").count(), 16);
    for (kind, kind_class) in ["linear", "circular"].iter().enumerate() {
        for (shape, shape_class) in ["flat", "wavy"].iter().enumerate() {
            for (progress, percent) in PERCENT.iter().enumerate() {
                let key = format!("{kind}|{shape}|{progress}");
                let start = format!("<template data-preview=\"{key}\">");
                let part = page
                    .split_once(&start)
                    .unwrap_or_else(|| panic!("no preview {key}"))
                    .1;
                let part = &part[..part.find("</template>").unwrap()];
                for class in [kind_class, shape_class] {
                    assert!(part.contains(&format!("sm-progress--{class}")), "{key}");
                }
                assert_eq!(part.matches("role=\"progressbar\"").count(), 1, "{key}");
                assert!(part.contains(&format!("aria-label=\"{NAME}\"")), "{key}");
                match percent {
                    Some(percent) => assert!(
                        part.contains(&format!("aria-valuenow=\"{percent}\"")),
                        "{key}"
                    ),
                    None => assert!(!part.contains("aria-valuenow"), "{key}"),
                }
                assert_eq!(attributes(part, "id"), ["upload"], "{key}");
            }
        }
    }
}

#[test]
fn each_control_changes_the_code_of_both_forms() {
    let site = site();
    let mut all: BTreeMap<String, serde_json::Value> =
        serde_json::from_str(site.get("assets/progress-indicators-code.json").unwrap()).unwrap();
    // The texts of the HTML output view; `markup.rs` checks them.
    all.remove("html");
    assert_eq!(all.len(), 16 * 4 * 2);
    // Type, Shape, Progress, density, theme.
    let code = |key: &str, form: &str| all[key][form].as_str().unwrap().to_owned();
    for kind in 0..2 {
        for shape in 0..2 {
            for progress in 0..4 {
                let key = format!("{kind}|{shape}|{progress}|0|0");
                let html = code(&key, "html");
                let canvas = code(&key, "canvas");
                assert!(
                    html.contains("progress_indicator::<Plain>(options)"),
                    "{key}"
                );
                assert_eq!(
                    html.contains(".kind(ProgressKind::Circular)"),
                    kind == 1,
                    "{key}"
                );
                assert_eq!(
                    html.contains(".shape(ProgressShape::Wavy)"),
                    shape == 1,
                    "{key}"
                );
                assert_eq!(
                    canvas.contains("circular_progress_indicator(options)"),
                    kind == 1,
                    "{key}"
                );
                assert_eq!(
                    canvas.contains("linear_progress_indicator("),
                    kind == 0,
                    "{key}"
                );
                assert_eq!(
                    canvas.contains("options.shape = ProgressShape::Wavy;"),
                    shape == 1,
                    "{key}"
                );
                let value = [".value(0.25)", ".value(0.65)", ".value(1.0)"].get(progress);
                let state =
                    ["Determinate(0.25)", "Determinate(0.65)", "Determinate(1."].get(progress);
                match value.zip(state) {
                    Some((value, state)) => {
                        assert!(html.contains(value), "{key}");
                        assert!(canvas.contains(state), "{key}");
                    }
                    None => {
                        assert!(!html.contains(".value("), "{key}");
                        assert!(!canvas.contains("Determinate("), "{key}");
                        assert!(canvas.contains("ProgressState::Indeterminate"), "{key}");
                    }
                }
            }
        }
    }
}

#[test]
fn ids_are_unique_and_the_state_cards_show_their_values() {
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
    let cards: Vec<&str> = states.split("data-state=\"").skip(1).collect();
    assert_eq!(cards.len(), 3);
    // Progress is the third control. The cards follow Type and Shape.
    for (card, (key, set, percent)) in cards.iter().zip([
        ("indeterminate", "2:3", None),
        ("determinate", "2:1", Some("65")),
        ("complete", "2:2", Some("100")),
    ]) {
        assert!(card.starts_with(key), "{key}");
        assert_eq!(attributes(card, "data-set"), [set], "{key}");
        assert_eq!(card.matches("role=\"progressbar\"").count(), 1, "{key}");
        assert_eq!(
            attributes(card, "aria-valuenow"),
            percent.into_iter().collect::<Vec<_>>(),
            "{key}"
        );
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

type Canvas = Runtime<StoryApp<ProgressIndicatorsScene>>;

fn run(selection: Selection, width: f32) -> (Canvas, ExtendedDisplayList) {
    let size = layout(&selection, width);
    let app = StoryApp::<ProgressIndicatorsScene>::new(selection, size.stacked);
    let mut runtime = Runtime::new(app).unwrap();
    runtime.set_reduced_motion(true);
    let list = runtime
        .render_extended(width, size.height, &mut Fonts)
        .unwrap();
    (runtime, list)
}

/// Type, Shape and Progress.
fn selection(values: [usize; 3], density: usize, dark: bool) -> Selection {
    Selection::new(values.to_vec(), density, dark)
}

fn paint(selection: Selection) -> String {
    format!("{:?}", run(selection, 460.).1.ops())
}

fn frame(runtime: &mut Canvas, height: f32) -> String {
    let list = runtime.render_extended(460., height, &mut Fonts).unwrap();
    format!("{:?}", list.ops())
}

/// The range value of a canvas progress node, after the checks of its role.
fn value(runtime: &Canvas, id: &str) -> Option<f64> {
    let dom = runtime.dom();
    let node = dom
        .get(dom.by_id(id).unwrap_or_else(|| panic!("no {id}")))
        .unwrap();
    assert_eq!(node.role(), Role::Progress, "{id}");
    node.range_value().map(|range| {
        assert_eq!((range.min, range.max), (0., 1.), "{id}");
        range.value
    })
}

fn size_of(runtime: &Canvas, id: &str) -> (f32, f32) {
    let node = runtime.dom().by_id(id).unwrap_or_else(|| panic!("no {id}"));
    let b = runtime.computed().unwrap().nodes[node.index()].bounds;
    (b.width, b.height)
}

#[test]
fn each_control_changes_the_canvas_and_density_does_not() {
    let base = selection([0, 0, 1], 0, false);
    assert_eq!(Selection::of(&stories::progress_indicators::STORY), base);
    let before = paint(base);
    for changed in [
        selection([1, 0, 1], 0, false),
        selection([0, 1, 1], 0, false),
        selection([0, 0, 0], 0, false),
        selection([0, 0, 2], 0, false),
        selection([0, 0, 3], 0, false),
        selection([0, 0, 1], 0, true),
    ] {
        assert_ne!(paint(changed.clone()), before, "{changed:?}");
    }
    // The canvas component ignores density.
    for density in 1..4 {
        assert_eq!(paint(selection([0, 0, 1], density, false)), before);
    }
}

#[test]
fn the_canvas_nodes_carry_the_name_and_the_values() {
    for (progress, fraction) in FRACTION.into_iter().enumerate() {
        let (runtime, _) = run(selection([0, 0, progress], 0, false), 460.);
        assert_eq!(value(&runtime, "upload"), fraction, "{progress}");
        let dom = runtime.dom();
        let live = dom.get(dom.by_id("upload").unwrap()).unwrap();
        assert_eq!(live.name(), NAME);
        // The fixed pair does not follow Progress.
        assert_eq!(value(&runtime, "state-enabled"), Some(0.65));
        assert_eq!(value(&runtime, "state-disabled"), None);
    }
    let page = run(selection([0, 0, 1], 0, false), 460.);
    let text = format!("{:?}", page.1.ops());
    assert!(text.contains("\"Determinate\""));
    assert!(text.contains("\"Indeterminate\""));
}

#[test]
fn all_three_indicators_follow_type_and_shape() {
    for (kind, shape, size) in [
        (0, 0, (240., 4.)),
        (0, 1, (240., 10.)),
        (1, 0, (40., 40.)),
        (1, 1, (48., 48.)),
    ] {
        let (runtime, _) = run(selection([kind, shape, 1], 0, false), 640.);
        for id in IDS {
            assert_eq!(size_of(&runtime, id), size, "{id} {kind} {shape}");
        }
    }
}

#[test]
fn the_canvas_parts_fit_and_the_height_does_not_change_with_the_controls() {
    for kind in 0..2 {
        for shape in 0..2 {
            for progress in 0..4 {
                for density in 0..4 {
                    for width in [300., 460., 640.] {
                        let selection = selection([kind, shape, progress], density, false);
                        let size = layout(&selection, width);
                        assert_eq!(size, Layout::of(48., 240., width));
                        let (runtime, _) = run(selection.clone(), width);
                        for id in IDS {
                            let node = runtime.dom().by_id(id).unwrap();
                            let b = runtime.computed().unwrap().nodes[node.index()].bounds;
                            assert!(
                                b.x >= 0.
                                    && b.y >= 0.
                                    && b.x + b.width <= width
                                    && b.y + b.height <= size.height,
                                "{selection:?} {id} at {width}: {b:?} in {}",
                                size.height
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn the_canvas_draws_new_frames_and_stops_under_reduced_motion() {
    for values in [[0, 0, 1], [0, 0, 3], [1, 1, 3]] {
        let chosen = selection(values, 0, false);
        let size = layout(&chosen, 460.);
        for reduced in [false, true] {
            let app = StoryApp::<ProgressIndicatorsScene>::new(chosen.clone(), size.stacked);
            let mut runtime = Runtime::new(app).unwrap();
            runtime.set_reduced_motion(reduced);
            runtime.set_time(1000.);
            let first = frame(&mut runtime, size.height);
            assert_eq!(runtime.needs_frame(), !reduced, "{values:?}");
            runtime.set_time(1400.);
            let second = frame(&mut runtime, size.height);
            assert_eq!(first == second, reduced, "{values:?} {reduced}");
        }
    }
}

#[test]
fn the_indicator_takes_no_focus_and_no_input() {
    for kind in 0..2 {
        let chosen = selection([kind, 0, 1], 0, false);
        let height = layout(&chosen, 460.).height;
        let (mut runtime, first) = run(chosen, 460.);
        let first = format!("{:?}", first.ops());
        for reverse in [false, true] {
            let _ = runtime.dispatch(Event::FocusNext { reverse });
            assert_eq!(runtime.focused(), None);
        }
        let node = runtime.dom().by_id("upload").unwrap();
        let b = runtime.computed().unwrap().nodes[node.index()].bounds;
        let (x, y) = (b.x + b.width / 2., b.y + b.height / 2.);
        let _ = runtime.dispatch(Event::PointerDown { x, y });
        let _ = runtime.dispatch(Event::PointerUp { x, y });
        let _ = runtime.dispatch(Event::Activate);
        assert_eq!(runtime.focused(), None);
        assert_eq!(frame(&mut runtime, height), first);
        assert_eq!(value(&runtime, "upload"), Some(0.65));
    }
}

#[test]
fn a_control_change_reaches_the_running_canvas() {
    let (mut runtime, _) = run(selection([0, 0, 1], 0, false), 460.);
    let height = layout(&selection([0, 0, 1], 0, false), 460.).height;
    for (values, fraction, size) in [
        ([0, 0, 0], Some(0.25), (240., 4.)),
        ([1, 0, 0], Some(0.25), (40., 40.)),
        ([1, 1, 3], None, (48., 48.)),
        ([0, 0, 1], Some(0.65), (240., 4.)),
    ] {
        scene::set_selection(selection(values, 0, false), true);
        runtime.wake().unwrap();
        frame(&mut runtime, height);
        assert_eq!(value(&runtime, "upload"), fraction, "{values:?}");
        assert_eq!(size_of(&runtime, "upload"), size, "{values:?}");
    }
}
