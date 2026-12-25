//! The Card page (issue 610): the built page and its canvas preview.

use std::collections::{BTreeMap, BTreeSet};

use surface::{ExtendedDisplayList, Rect, Role, TextMeasurer};
use surface_app::{Event, Runtime};
use surface_docs_site::{
    coverage::{Coverage, JSON},
    demos::cards::{layout, CardsScene},
    pages::{self, Build},
    scene::{self, StoryApp},
    stories,
    template::Selection,
};

const PAGE: &str = "components/cards.html";
const LEDE: &str = "A card groups content about one subject.";
const TITLE: &str = "Two days in Tainan";
const SUPPORT: &str = "Temples, food and the old harbor.";
const CARDS: [&str; 3] = ["trip", "state-enabled", "state-disabled"];

// The values of the Kind control, and of the Use control.
const ELEVATED: usize = 0;
const FILLED: usize = 1;
const OUTLINED: usize = 2;
const PASSIVE: usize = 0;
const ACTIONS: usize = 1;
const LINK: usize = 2;
const PRESS: usize = 3;
const TOGGLE: usize = 4;
const SELECTED: usize = 5;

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

/// The inert HTML preview of the values of Kind, Use, Supporting text and
/// Disabled.
fn preview<'a>(html: &'a str, key: &str) -> &'a str {
    let start = format!("<template data-preview=\"{key}\">");
    let part = html
        .split_once(&start)
        .unwrap_or_else(|| panic!("no preview {key}"))
        .1;
    part.split_once("</template>").expect("a closed template").0
}

/// The start tag of the first `<name` in `html`.
fn tag<'a>(html: &'a str, name: &str) -> &'a str {
    let start = html
        .find(&format!("<{name}"))
        .unwrap_or_else(|| panic!("no {name} in {html}"));
    let part = &html[start..];
    &part[..part.find('>').expect("a closed tag")]
}

fn has_flag(tag: &str, name: &str) -> bool {
    tag.split_whitespace().any(|part| part == name)
}

#[test]
fn the_page_comes_from_its_story() {
    let site = site();
    let page = page(&site, PAGE);
    assert!(page.contains("<h1>Cards</h1>"));
    assert!(page.contains(LEDE));
    assert!(!page.contains("The demo for this family is not built yet."));
    let try_it = section(page, "try");
    for label in [
        "Kind",
        "Use",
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
    for value in [
        "Elevated",
        "Filled",
        "Outlined",
        "Passive",
        "With actions",
        "Link",
        "Press",
        "Toggle",
        "Selected",
    ] {
        assert!(try_it.contains(&format!(">{value}</button>")), "{value}");
    }
    // Every control changes both forms.
    assert!(!try_it.contains("<span class=\"only\">"));
    assert!(try_it.contains("<canvas"));
    assert!(try_it.contains("<surface-card"));
    assert!(try_it.contains("data-density=\".sm-card\""));
    assert!(try_it.contains(TITLE));
    let states = section(page, "states");
    for name in [
        "Not selected",
        "Selected",
        "Disabled press",
        "Disabled selected",
    ] {
        assert!(states.contains(&format!(">{name}</span>")), "{name}");
    }
    let sizes = section(page, "sizes");
    for (name, value) in [
        ("Corner radius", 12),
        ("Content padding", 16),
        ("Content gap", 8),
        ("Selection mark", 24),
    ] {
        assert!(
            sizes.contains(&format!("<td>{name}</td><td class=\"n\">{value}</td>")),
            "{name}"
        );
    }
    assert!(sizes.contains("crates/surface-material-tokens/src/components/containment.rs"));
    let usage = section(page, "usage");
    assert!(usage.contains("docs/material-web/card.md"));
    assert!(usage.contains(LEDE));
    assert!(usage.contains("<h3>Accessibility</h3>"));
    let options = section(page, "opts");
    for name in [
        "kind",
        "heading_level",
        "disabled",
        "link",
        "press",
        "toggle",
        "interaction",
        "restore_focus_to",
    ] {
        assert!(
            options.contains(&format!("<strong>{name}</strong>")),
            "{name}"
        );
    }
    let code = section(page, "code");
    let others = section(page, "others");
    for name in ["material_card", "material_action_card"] {
        assert!(code.contains(&format!("<span class=\"mono\">{name}</span>")));
        assert!(!others.contains(&format!("<strong>{name}</strong>")));
        let other = format!("<strong>{name}_with_display_contrast</strong>");
        assert!(others.contains(&other), "{other}");
    }
}

#[test]
fn the_overview_and_the_navigation_link_to_the_page() {
    let site = site();
    assert!(page(&site, "components/index.html").contains("href=\"cards.html\""));
    let home = page(&site, "index.html");
    let nav = &home[home.find("<nav").unwrap()..home.find("</nav>").unwrap()];
    assert!(nav.contains("cards.html"));
}

#[test]
fn there_is_a_preview_and_code_for_each_combination() {
    let site = site();
    let page = page(&site, PAGE);
    // Kind 3, Use 6, Supporting text 2, Disabled 2.
    assert_eq!(page.matches("<template data-preview=").count(), 72);
    let mut all: BTreeMap<String, serde_json::Value> =
        serde_json::from_str(site.get("assets/cards-code.json").unwrap()).unwrap();
    // The texts of the HTML output view; `markup.rs` checks them.
    all.remove("html");
    assert_eq!(all.len(), 72 * 4 * 2);
    // Kind, Use, Supporting text, Disabled, density, theme. Without spaces and
    // line breaks, so that the layout of rustfmt does not matter.
    let code = |key: &str, form: &str| -> String {
        all[key][form]
            .as_str()
            .unwrap()
            .split_whitespace()
            .collect()
    };
    let base = "2|0|0|0|0|0";
    assert!(code(base, "html").contains("card::<Plain>(options,content)"));
    assert!(code(base, "canvas").contains("theme.material_card(options,content,[])"));
    assert!(code(base, "canvas").contains("kind:CardKind::Outlined"));
    for (key, html, canvas) in [
        (
            "0|0|0|0|0|0",
            ".kind(CardKind::Elevated)",
            "options.kind=CardKind::Elevated;",
        ),
        (
            "1|0|0|0|0|0",
            ".kind(CardKind::Filled)",
            "options.kind=CardKind::Filled;",
        ),
        ("2|1|0|0|0|0", ".action(", "share_button(&theme,on_press)"),
        ("2|3|0|0|0|0", ".press(", "CardAction::Press(on_press)"),
        ("2|4|0|0|0|0", "toggle(false,", "checked:selected"),
        ("2|5|0|0|0|0", "toggle(true,", "checked:selected"),
        ("2|0|1|0|0|0", SUPPORT, "content.supporting=Some("),
        ("2|0|0|1|0|0", ".disabled(true)", "options.disabled=true;"),
    ] {
        let html: String = html.split_whitespace().collect();
        assert!(code(key, "html").contains(&html), "{key} {html}");
        assert!(code(key, "canvas").contains(canvas), "{key} {canvas}");
    }
    for key in ["2|3|0|0|0|0", "2|4|0|0|0|0", "2|5|0|0|0|0"] {
        assert!(
            code(key, "canvas").contains("theme.material_action_card("),
            "{key}"
        );
    }
    // The canvas has no link card. The selected value belongs to the
    // application, so both toggle values have one call.
    assert!(code("2|2|0|0|0|0", "html").contains("#trip"));
    assert_eq!(code("2|2|0|0|0|0", "canvas"), code(base, "canvas"));
    assert_eq!(code("2|4|0|0|0|0", "canvas"), code("2|5|0|0|0|0", "canvas"));
}

#[test]
fn each_control_value_changes_the_html_preview() {
    let site = site();
    let page = page(&site, PAGE);
    let of = |kind: usize, used: usize, supporting: usize, disabled: usize| {
        preview(page, &format!("{kind}|{used}|{supporting}|{disabled}"))
    };
    for (kind, class) in [
        (ELEVATED, "sm-card--elevated"),
        (FILLED, "sm-card--filled"),
        (OUTLINED, "sm-card--outlined"),
    ] {
        assert!(of(kind, PASSIVE, 0, 0).contains(class), "{class}");
    }
    let passive = of(OUTLINED, PASSIVE, 0, 0);
    assert!(passive.contains("role=\"group\""));
    assert!(passive.contains("aria-labelledby=\"trip-title\""));
    assert!(passive.contains(TITLE));
    assert!(!passive.contains("sm-card__supporting"));
    assert!(!passive.contains("<button"));
    // A passive HTML card ignores Disabled.
    assert_eq!(of(OUTLINED, PASSIVE, 0, 1), passive);
    assert!(of(OUTLINED, PASSIVE, 1, 0).contains(SUPPORT));

    let actions = of(OUTLINED, ACTIONS, 0, 0);
    assert!(actions.contains("sm-card__actions"));
    assert!(actions.contains("id=\"trip-share\""));
    assert!(actions.contains(">Share<"));

    let link = of(OUTLINED, LINK, 0, 0);
    assert!(link.contains("sm-card--link"));
    assert!(link.contains("href=\"#trip\""));
    let off = of(OUTLINED, LINK, 0, 1);
    assert!(off.contains("aria-disabled=\"true\""));
    assert!(!off.contains("href="));

    for (used, pressed) in [
        (PRESS, None),
        (TOGGLE, Some("false")),
        (SELECTED, Some("true")),
    ] {
        for disabled in [0, 1] {
            let button = tag(of(OUTLINED, used, 0, disabled), "button");
            assert!(button.contains("sm-card--press"), "{button}");
            assert!(button.contains("type=\"submit\""), "{button}");
            assert_eq!(
                attributes(button, "aria-pressed").first().copied(),
                pressed,
                "{button}"
            );
            assert_eq!(has_flag(button, "disabled"), disabled == 1, "{button}");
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
    for part in page.split("<template data-preview=").skip(1) {
        let part = part.split("</template>").next().unwrap();
        let mut own = BTreeSet::new();
        for id in attributes(part, "id") {
            assert!(own.insert(id), "a preview has the id {id} twice");
        }
        for reference in attributes(part, "aria-labelledby") {
            assert!(own.contains(reference), "{reference}");
        }
    }
}

#[test]
fn the_state_cards_set_use_and_disabled_and_follow_the_rest() {
    let site = site();
    let page = page(&site, PAGE);
    let cards: Vec<&str> = section(page, "states")
        .split("<div class=\"stc\"")
        .skip(1)
        .collect();
    assert_eq!(cards.len(), 4);
    for (card, (name, set, pressed, disabled)) in cards.iter().zip([
        ("Not selected", "1:4 3:0", Some("false"), false),
        ("Selected", "1:5 3:0", Some("true"), false),
        ("Disabled press", "1:3 3:1", None, true),
        ("Disabled selected", "1:5 3:1", Some("true"), true),
    ]) {
        assert!(card.contains(&format!(">{name}</span>")), "{name}");
        assert_eq!(attributes(card, "data-set"), [set], "{name}");
        let button = tag(card, "button");
        assert!(button.contains("tabindex=\"-1\""), "{name}");
        assert_eq!(
            attributes(button, "aria-pressed").first().copied(),
            pressed,
            "{name}"
        );
        assert_eq!(has_flag(button, "disabled"), disabled, "{name}");
    }
}

struct Fonts;

impl TextMeasurer for Fonts {
    fn measure(&mut self, text: &str, font: f32, width: Option<f32>) -> (f32, f32) {
        let natural = text.chars().count() as f32 * font * 0.6;
        let limit = width.unwrap_or(natural).max(font);
        let lines = (natural / limit).ceil().max(1.);
        (natural.min(limit), font * 1.5 * lines)
    }
}

type App = Runtime<StoryApp<CardsScene>>;

/// Values of Kind, Use, Supporting text and Disabled.
fn selection(values: [usize; 4], density: usize, dark: bool) -> Selection {
    Selection::new(values.to_vec(), density, dark)
}

fn using(used: usize) -> Selection {
    selection([OUTLINED, used, 0, 0], 0, false)
}

fn render(runtime: &mut App, width: f32, height: f32) -> ExtendedDisplayList {
    runtime.render_extended(width, height, &mut Fonts).unwrap()
}

/// A canvas of one height, so that only the content can change the paint.
const HEIGHT: f32 = 900.;

fn run(selection: Selection) -> (App, ExtendedDisplayList) {
    let stacked = layout(&selection, 460.).stacked;
    let app = StoryApp::<CardsScene>::new(selection, stacked);
    let mut runtime = Runtime::new(app).unwrap();
    runtime.set_reduced_motion(true);
    let list = render(&mut runtime, 460., HEIGHT);
    (runtime, list)
}

fn paint(selection: Selection) -> String {
    format!("{:?}", run(selection).1.ops())
}

fn change(runtime: &mut App, selection: Selection) {
    let stacked = layout(&selection, 460.).stacked;
    scene::set_selection(selection, stacked);
    runtime.wake().unwrap();
    render(runtime, 460., HEIGHT);
}

fn has(runtime: &App, id: &str) -> bool {
    runtime.dom().by_id(id).is_some()
}

fn role(runtime: &App, id: &str) -> Role {
    let dom = runtime.dom();
    dom.get(dom.by_id(id).unwrap_or_else(|| panic!("no {id}")))
        .unwrap()
        .role()
}

fn name<'a>(runtime: &'a App, id: &str) -> &'a str {
    let dom = runtime.dom();
    dom.get(dom.by_id(id).unwrap_or_else(|| panic!("no {id}")))
        .unwrap()
        .name()
}

fn checked(runtime: &App, id: &str) -> Option<bool> {
    let dom = runtime.dom();
    dom.get(dom.by_id(id).unwrap_or_else(|| panic!("no {id}")))
        .unwrap()
        .is_checked()
}

fn disabled(runtime: &App, id: &str) -> bool {
    let dom = runtime.dom();
    dom.get(dom.by_id(id).unwrap_or_else(|| panic!("no {id}")))
        .unwrap()
        .is_disabled()
}

fn bounds(runtime: &App, id: &str) -> Rect {
    let node = runtime.dom().by_id(id).unwrap_or_else(|| panic!("no {id}"));
    runtime.computed().unwrap().nodes[node.index()].bounds
}

/// A press and a release in the middle of the node `id`.
fn click(runtime: &mut App, id: &str) {
    let b = bounds(runtime, id);
    let (x, y) = (b.x + b.width / 2., b.y + b.height / 2.);
    runtime.dispatch(Event::PointerDown { x, y }).unwrap();
    runtime.dispatch(Event::PointerUp { x, y }).unwrap();
    render(runtime, 460., HEIGHT);
}

fn tab(runtime: &mut App) {
    // With nothing to focus, the event may be an error; the focus is the proof.
    let _ = runtime.dispatch(Event::FocusNext { reverse: false });
}

fn activate(runtime: &mut App) {
    runtime.dispatch(Event::Activate).unwrap();
    render(runtime, 460., HEIGHT);
}

#[test]
fn each_control_of_the_canvas_form_changes_the_canvas() {
    let base = using(PASSIVE);
    assert_eq!(Selection::of(&stories::cards::STORY), base);
    let before = paint(base);
    for changed in [
        selection([ELEVATED, PASSIVE, 0, 0], 0, false),
        selection([FILLED, PASSIVE, 0, 0], 0, false),
        using(ACTIONS),
        using(SELECTED),
        selection([OUTLINED, PASSIVE, 1, 0], 0, false),
        selection([OUTLINED, PASSIVE, 0, 1], 0, false),
        selection([OUTLINED, PASSIVE, 0, 0], 0, true),
    ] {
        assert_ne!(paint(changed.clone()), before, "{changed:?}");
    }
    assert_ne!(paint(using(SELECTED)), paint(using(TOGGLE)));
    // A toggle card that is off looks as a passive one. The canvas has no link
    // card, and its card ignores density.
    assert_eq!(paint(using(TOGGLE)), before);
    assert_eq!(paint(using(LINK)), before);
    assert_eq!(
        paint(selection([OUTLINED, PASSIVE, 0, 0], 2, false)),
        before
    );
    // Density does change the Share button.
    assert_ne!(
        paint(selection([OUTLINED, ACTIONS, 0, 0], 2, false)),
        paint(using(ACTIONS))
    );
}

#[test]
fn the_three_canvas_cards_have_the_parts_that_the_controls_name() {
    for used in [PASSIVE, ACTIONS, LINK, PRESS, TOGGLE, SELECTED] {
        for supporting in [0, 1] {
            let (runtime, _) = run(selection([OUTLINED, used, supporting, 0], 0, false));
            for id in CARDS {
                let action = [PRESS, TOGGLE, SELECTED].contains(&used);
                let expected = if action { Role::Button } else { Role::Group };
                assert_eq!(role(&runtime, id), expected, "{used} {id}");
                assert_eq!(name(&runtime, id), TITLE, "{used} {id}");
                let mark = match used {
                    TOGGLE => Some(false),
                    SELECTED => Some(true),
                    _ => None,
                };
                assert_eq!(checked(&runtime, id), mark, "{used} {id}");
                assert!(has(&runtime, &format!("{id}-title")), "{id}");
                assert!(has(&runtime, &format!("{id}-subtitle")), "{id}");
                assert_eq!(
                    has(&runtime, &format!("{id}-supporting")),
                    supporting == 1,
                    "{used} {id}"
                );
                assert_eq!(
                    has(&runtime, &format!("{id}-share")),
                    used == ACTIONS,
                    "{used} {id}"
                );
            }
            assert!(!disabled(&runtime, "trip"), "{used}");
            assert!(!disabled(&runtime, "state-enabled"), "{used}");
            assert!(disabled(&runtime, "state-disabled"), "{used}");
        }
    }
    let (runtime, _) = run(selection([OUTLINED, PRESS, 0, 1], 0, false));
    assert!(disabled(&runtime, "trip"));
}

#[test]
fn the_three_canvas_cards_fit_their_canvas() {
    for density in 0..4 {
        for width in [300., 460., 640.] {
            for used in [ACTIONS, SELECTED] {
                let selection = selection([OUTLINED, used, 1, 0], density, false);
                let size = layout(&selection, width);
                let app = StoryApp::<CardsScene>::new(selection, size.stacked);
                let mut runtime = Runtime::new(app).unwrap();
                runtime.set_reduced_motion(true);
                render(&mut runtime, width, size.height);
                let mut ids: Vec<String> = CARDS.iter().map(ToString::to_string).collect();
                if used == ACTIONS {
                    ids.extend(CARDS.iter().map(|id| format!("{id}-share")));
                }
                for id in ids {
                    let b = bounds(&runtime, &id);
                    assert!(
                        b.x >= 0.
                            && b.y >= 0.
                            && b.x + b.width <= width
                            && b.y + b.height <= size.height,
                        "{density} {used} {id} at {width}: {b:?} in {}",
                        size.height
                    );
                }
                // The pair stays below the live card.
                let live = bounds(&runtime, "trip");
                for id in ["state-enabled", "state-disabled"] {
                    assert!(bounds(&runtime, id).y >= live.y + live.height, "{id}");
                }
            }
        }
    }
}

#[test]
fn tab_reaches_only_what_the_live_card_offers() {
    for (used, target) in [
        (PASSIVE, None),
        (ACTIONS, Some("trip-share")),
        (LINK, None),
        (PRESS, Some("trip")),
        (TOGGLE, Some("trip")),
        (SELECTED, Some("trip")),
    ] {
        let (mut runtime, _) = run(using(used));
        // Twice: the fixed cards are never reached.
        for _ in 0..2 {
            tab(&mut runtime);
            assert_eq!(runtime.focused(), target, "{used}");
        }
        let (mut runtime, _) = run(selection([OUTLINED, used, 0, 1], 0, false));
        tab(&mut runtime);
        assert_eq!(runtime.focused(), None, "disabled {used}");
    }
}

#[test]
fn keys_and_the_pointer_toggle_the_live_card_only() {
    let (mut runtime, first) = run(using(TOGGLE));
    tab(&mut runtime);
    let focused = format!("{:?}", render(&mut runtime, 460., HEIGHT).ops());
    assert_ne!(focused, format!("{:?}", first.ops()), "a focus ring");
    activate(&mut runtime);
    assert_eq!(checked(&runtime, "trip"), Some(true));
    activate(&mut runtime);
    assert_eq!(checked(&runtime, "trip"), Some(false));
    click(&mut runtime, "trip");
    assert_eq!(checked(&runtime, "trip"), Some(true));
    for id in ["state-enabled", "state-disabled"] {
        click(&mut runtime, id);
        assert_eq!(checked(&runtime, id), Some(false), "{id}");
    }
    assert_eq!(checked(&runtime, "trip"), Some(true));
}

#[test]
fn a_press_and_a_share_change_nothing() {
    let (mut runtime, _) = run(using(PRESS));
    click(&mut runtime, "trip");
    tab(&mut runtime);
    activate(&mut runtime);
    assert_eq!(role(&runtime, "trip"), Role::Button);
    assert_eq!(checked(&runtime, "trip"), None);

    let (mut runtime, _) = run(using(ACTIONS));
    click(&mut runtime, "trip-share");
    assert!(has(&runtime, "trip-share"));
    assert_eq!(checked(&runtime, "trip"), None);
}

#[test]
fn a_disabled_live_card_ignores_the_pointer() {
    for (used, value) in [(TOGGLE, false), (SELECTED, true)] {
        let (mut runtime, _) = run(selection([OUTLINED, used, 0, 1], 0, false));
        click(&mut runtime, "trip");
        assert_eq!(checked(&runtime, "trip"), Some(value), "{used}");
    }
}

#[test]
fn the_canvas_keeps_the_choice_until_the_use_control_changes() {
    let (mut runtime, _) = run(using(TOGGLE));
    click(&mut runtime, "trip");
    for other in [
        selection([FILLED, TOGGLE, 0, 0], 0, false),
        selection([OUTLINED, TOGGLE, 1, 0], 0, false),
        selection([OUTLINED, TOGGLE, 0, 1], 0, false),
        selection([OUTLINED, TOGGLE, 0, 0], 2, true),
    ] {
        change(&mut runtime, other.clone());
        assert_eq!(checked(&runtime, "trip"), Some(true), "{other:?}");
    }
    change(&mut runtime, using(SELECTED));
    assert_eq!(checked(&runtime, "trip"), Some(true));
    click(&mut runtime, "trip");
    assert_eq!(checked(&runtime, "trip"), Some(false));
    change(&mut runtime, using(TOGGLE));
    assert_eq!(checked(&runtime, "trip"), Some(false));
    change(&mut runtime, using(SELECTED));
    assert_eq!(checked(&runtime, "trip"), Some(true));
}
