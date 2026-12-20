//! The Text fields page (issue 488): the built page and its canvas preview.

use std::collections::{BTreeMap, BTreeSet};

use surface::{ExtendedDisplayList, TextMeasurer};
use surface_app::{Event, ImeEvent, Runtime};
use surface_docs_site::{
    coverage::{Coverage, JSON},
    demos::text_fields::{layout, TextFieldScene},
    pages::{self, Build},
    scene::{self, StoryApp},
    stories,
    template::{with_value, Selection},
};

const PAGE: &str = "components/text-fields.html";
const BOXES: [&str; 3] = ["email", "state-enabled", "state-disabled"];
const ERROR: &str = "Enter a valid email address";
const SUPPORT: &str = "We reply here.";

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
    assert!(page.contains("<h1>Text fields</h1>"));
    assert!(page.contains("A text field takes one line or several lines of text."));
    assert!(!page.contains("The demo for this family is not built yet."));
    let try_it = section(page, "try");
    for label in [
        "Appearance",
        "Editing",
        "Error",
        "Supporting text",
        "Required",
        "Density",
        "Theme",
    ] {
        assert!(
            try_it.contains(&format!(">{label}</span>"))
                || try_it.contains(&format!(">{label}<span")),
            "{label}"
        );
    }
    assert!(try_it.contains(">Required<span class=\"only\">HTML only</span>"));
    for label in ["Outlined", "Filled", "Editable", "Read-only", "Disabled"] {
        assert!(try_it.contains(&format!(">{label}</button>")), "{label}");
    }
    assert!(try_it.contains("<canvas"));
    assert!(try_it.contains("<surface-text-field"));
    assert!(try_it.contains(
        "<p class=\"pnote\"><span>Native <span class=\"mono\">&lt;input type=\"email\"&gt;</span>. \
         With JavaScript off the same field shows and works, and a form sends the typed text.\
         </span></p>"
    ));
    assert!(try_it.contains(
        "<p class=\"pnote\"><span>The canvas has no <span class=\"mono\">required</span>. \
         Several lines and a counter are in other builders.</span></p>"
    ));
    let states = section(page, "states");
    assert!(states.contains(
        "The HTML version. Only states that options set. To see hover and focus, use the previews."
    ));
    for (name, note) in [
        ("Enabled", "The default."),
        ("Read-only", "readonly(true). Can be focused and copied."),
        ("Disabled", "disabled(true). No error styling."),
        ("Error", "error(..). The text replaces the supporting text."),
    ] {
        assert!(states.contains(&format!(">{name}</span>")), "{name}");
        assert!(states.contains(note), "{note}");
    }
    let code = section(page, "code");
    assert!(code.contains(
        "Follows the controls above. The application keeps the value of a canvas field."
    ));
    assert!(code.contains(
        "<span class=\"mono\">outlined_text_field</span> and \
         <span class=\"mono\">filled_text_field</span> return"
    ));
    let sizes = section(page, "sizes");
    assert!(sizes.contains("Fixed sizes. A text field has no size option."));
    for (name, value) in [
        ("Face height", 56),
        ("Width", 280),
        ("Side padding", 16),
        ("Icon", 24),
        ("Border", 1),
        ("Border on focus", 3),
        ("Corner radius", 4),
    ] {
        assert!(
            sizes.contains(&format!("<td>{name}</td><td class=\"n\">{value}</td>")),
            "{name}"
        );
    }
    let usage = section(page, "usage");
    assert!(usage.contains("docs/material-web/text-field.md"));
    assert!(usage.contains("<h3>Accessibility</h3>"));
    let options = section(page, "opts");
    for name in ["editability", "supporting_text", "required", "text_scale"] {
        assert!(options.contains(name), "{name}");
    }
    let others = section(page, "others");
    for name in [
        "outlined_text_field_with_submit",
        "text_field_with_counter",
        "multiline_text_field",
    ] {
        assert!(others.contains(name), "{name}");
    }
    // The page code calls it, so it is not one of the other builders.
    assert!(!others.contains(">filled_text_field<"));
    assert!(page.contains("crates/surface-material-html/assets/css/text-field.css"));
}

#[test]
fn the_table_of_other_builders_has_a_first_sentence_column() {
    let site = site();
    for path in [PAGE, "components/buttons.html"] {
        let others = section(page(&site, path), "others");
        assert!(
            others.contains("<th>First sentence of its doc comment</th>"),
            "{path}"
        );
        assert!(!others.contains("First line of its doc comment"), "{path}");
    }
}

#[test]
fn the_overview_and_the_navigation_link_to_the_page() {
    let site = site();
    assert!(page(&site, "components/index.html").contains("href=\"text-fields.html\""));
    let home = page(&site, "index.html");
    let nav = &home[home.find("<nav").unwrap()..home.find("</nav>").unwrap()];
    assert!(nav.contains("text-fields.html"));
}

#[test]
fn there_is_a_preview_and_code_for_each_value_of_each_control() {
    let site = site();
    let page = page(&site, PAGE);
    assert_eq!(page.matches("<template data-preview=").count(), 48);
    let mut all: BTreeMap<String, serde_json::Value> =
        serde_json::from_str(site.get("assets/text-fields-code.json").unwrap()).unwrap();
    // The texts of the HTML output view; `markup.rs` checks them.
    all.remove("html");
    assert_eq!(all.len(), 48 * 4 * 2);
    // Appearance, Editing, Error, Supporting text, Required, density, theme.
    let code = |key: &str, form: &str| all[key][form].as_str().unwrap();
    let base = "0|0|0|0|0|0|0";
    assert!(code(base, "html").contains("TextFieldKind::Email"));
    assert!(code(base, "html").contains("text_field::<Plain>("));
    assert!(code(base, "canvas").contains(".outlined_text_field(options, on_input)"));
    for (key, html, canvas) in [
        (
            "1|0|0|0|0|0|0",
            Some("TextFieldAppearance::Filled"),
            Some(".filled_text_field(options, on_input)"),
        ),
        (
            "0|1|0|0|0|0|0",
            Some("readonly(true)"),
            Some("options.editability = TextFieldEditability::ReadOnly;"),
        ),
        (
            "0|2|0|0|0|0|0",
            Some("disabled(true)"),
            Some("options.editability = TextFieldEditability::Disabled;"),
        ),
        (
            "0|0|1|0|0|0|0",
            Some("error(\"Enter a valid email address\")"),
            Some("options.error = Some(\"Enter a valid email address\");"),
        ),
        (
            "0|0|0|1|0|0|0",
            Some("supporting_text(\"We reply here.\")"),
            Some("options.supporting_text = Some(\"We reply here.\");"),
        ),
        ("0|0|0|0|1|0|0", Some("required(true)"), None),
    ] {
        for (form, wanted) in [("html", html), ("canvas", canvas)] {
            match wanted {
                Some(text) => assert!(code(key, form).contains(text), "{key} {form}"),
                None => assert_eq!(code(key, form), code(base, form), "{key} {form}"),
            }
        }
    }
    assert!(!code("1|0|0|0|0|0|0", "canvas").contains("outlined_text_field("));
    let facts = |key: &str| all[key]["facts"].as_str().unwrap();
    assert_eq!(facts(base), "Face 56 dp high at density 0.");
    assert_eq!(
        facts("0|0|1|1|1|3|0"),
        "Face 44 dp high at density -3. Required changes the HTML version only. \
         The error text replaces the supporting text."
    );
    assert_eq!(facts("0|2|1|1|0|0|0"), "Face 56 dp high at density 0.");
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
    assert!(!states.contains(" tabindex=\"0\""));
}

#[test]
fn the_state_cards_hold_text_and_show_their_state() {
    let site = site();
    let states = section(page(&site, PAGE), "states");
    assert_eq!(states.matches(" value=\"jo@example.com\"").count(), 4);
    assert_eq!(states.matches(" readonly").count(), 1);
    assert_eq!(states.matches(" disabled").count(), 1);
    assert_eq!(states.matches("aria-invalid").count(), 1);
    assert!(states.contains(ERROR));
}

#[test]
fn each_card_input_has_one_value() {
    let site = site();
    let states = section(page(&site, PAGE), "states");
    let inputs: Vec<&str> = states
        .split("<input ")
        .skip(1)
        .map(|part| part.split('>').next().unwrap())
        .collect();
    assert_eq!(inputs.len(), 4);
    for input in inputs {
        let input = format!(" {input}");
        assert_eq!(attributes(&input, "value"), ["jo@example.com"], "{input}");
    }
}

#[test]
fn a_card_value_is_escaped_and_goes_to_text_inputs_only() {
    let text = "a \"b\" <c> 😀";
    let escaped = "a &quot;b&quot; &lt;c&gt; 😀";
    for (markup, wanted) in [
        (
            "<input id=\"a\" type=\"email\" value=\"\" placeholder=\" \">",
            format!("<input id=\"a\" type=\"email\" value=\"{escaped}\" placeholder=\" \">"),
        ),
        (
            "<input type=\"text\"><input type=\"text\" value=\"old\">",
            format!("<input value=\"{escaped}\" type=\"text\"><input type=\"text\" value=\"{escaped}\">"),
        ),
    ] {
        assert_eq!(with_value(markup, text), wanted);
    }
    for kind in [
        "checkbox", "radio", "hidden", "button", "submit", "reset", "file",
    ] {
        let markup = format!("<input type=\"{kind}\" value=\"on\">");
        assert_eq!(with_value(&markup, text), markup);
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

/// Appearance, Editing, Error, Supporting text, Required.
fn selection(values: [usize; 5], density: usize, dark: bool) -> Selection {
    Selection::new(values.to_vec(), density, dark)
}

type App = Runtime<StoryApp<TextFieldScene>>;

fn render(runtime: &mut App, selection: &Selection, width: f32) -> ExtendedDisplayList {
    let height = layout(selection, width).height;
    runtime.render_extended(width, height, &mut Fonts).unwrap()
}

fn run(selection: Selection, width: f32) -> (App, ExtendedDisplayList) {
    let size = layout(&selection, width);
    let app = StoryApp::<TextFieldScene>::new(selection.clone(), size.stacked);
    let mut runtime = Runtime::new(app).unwrap();
    runtime.set_reduced_motion(true);
    // The first frame gives the scene the width of the canvas.
    render(&mut runtime, &selection, width);
    let list = render(&mut runtime, &selection, width);
    (runtime, list)
}

fn change(runtime: &mut App, selection: &Selection) {
    scene::set_selection(selection.clone(), layout(selection, 460.).stacked);
    runtime.wake().unwrap();
    render(runtime, selection, 460.);
}

fn paint(selection: Selection) -> String {
    format!("{:?}", run(selection, 460.).1.ops())
}

fn value<'a>(runtime: &'a App, id: &str) -> &'a str {
    let dom = runtime.dom();
    dom.get(dom.by_id(id).unwrap_or_else(|| panic!("no {id}")))
        .unwrap()
        .text_value()
        .unwrap_or_default()
}

fn focus_live(runtime: &mut App) {
    runtime
        .dispatch(Event::FocusNext { reverse: false })
        .unwrap();
    assert_eq!(runtime.focused(), Some("email"));
}

#[test]
fn each_control_of_the_canvas_form_changes_the_canvas() {
    let base = selection([0; 5], 0, false);
    assert_eq!(Selection::of(&stories::text_fields::STORY), base);
    let before = paint(base);
    for changed in [
        selection([1, 0, 0, 0, 0], 0, false),
        selection([0, 2, 0, 0, 0], 0, false),
        selection([0, 0, 1, 0, 0], 0, false),
        selection([0, 0, 0, 1, 0], 0, false),
        selection([0; 5], 2, false),
        selection([0; 5], 0, true),
    ] {
        assert_ne!(paint(changed.clone()), before, "{changed:?}");
    }
    // The canvas has no required.
    assert_eq!(paint(selection([0, 0, 0, 0, 1], 0, false)), before);
}

#[test]
fn typed_text_stays_when_a_control_changes() {
    let base = selection([0; 5], 0, false);
    let (mut runtime, _) = run(base.clone(), 460.);
    focus_live(&mut runtime);
    runtime
        .dispatch(Event::Text("ann@example.com".into()))
        .unwrap();
    render(&mut runtime, &base, 460.);
    assert_eq!(value(&runtime, "email"), "ann@example.com");
    for changed in [
        selection([1, 0, 0, 0, 0], 0, false),
        selection([1, 0, 1, 1, 0], 2, true),
        selection([0, 1, 0, 0, 0], 0, false),
        selection([0, 2, 0, 0, 0], 0, false),
        base,
    ] {
        change(&mut runtime, &changed);
        assert_eq!(value(&runtime, "email"), "ann@example.com", "{changed:?}");
    }
    // The fixed fields have their own text.
    assert_eq!(value(&runtime, "state-enabled"), "jo@example.com");
    assert_eq!(value(&runtime, "state-disabled"), "jo@example.com");
}

#[test]
fn a_composition_shows_and_commits_its_text() {
    let base = selection([0; 5], 0, false);
    let (mut runtime, _) = run(base.clone(), 460.);
    focus_live(&mut runtime);
    for event in [
        ImeEvent::Begin,
        ImeEvent::Preedit {
            text: "ㄊㄞ".into(),
            selection: Some((2, 2)),
        },
    ] {
        runtime.dispatch(Event::Ime(event)).unwrap();
    }
    render(&mut runtime, &base, 460.);
    runtime
        .dispatch(Event::Ime(ImeEvent::Commit("台".into())))
        .unwrap();
    render(&mut runtime, &base, 460.);
    assert_eq!(value(&runtime, "email"), "台");
}

#[test]
fn a_read_only_or_disabled_field_takes_no_text() {
    for editing in [1, 2] {
        let selection = selection([0, editing, 0, 0, 0], 0, false);
        let (mut runtime, _) = run(selection.clone(), 460.);
        runtime
            .dispatch(Event::FocusNext { reverse: false })
            .unwrap();
        // A read-only field takes focus; a disabled one does not.
        assert_eq!(runtime.focused() == Some("email"), editing == 1);
        runtime.dispatch(Event::Text("x".into())).unwrap();
        render(&mut runtime, &selection, 460.);
        assert_eq!(value(&runtime, "email"), "", "{editing}");
    }
}

#[test]
fn the_canvas_fields_fit_their_canvas() {
    for appearance in [0, 1] {
        for density in 0..4 {
            for width in [300., 460., 700.] {
                let selection = selection([appearance, 0, 1, 1, 0], density, false);
                let height = layout(&selection, width).height;
                let (runtime, _) = run(selection, width);
                for id in BOXES {
                    let node = runtime.dom().by_id(id).unwrap_or_else(|| panic!("no {id}"));
                    let b = runtime.computed().unwrap().nodes[node.index()].bounds;
                    // The padding of the canvas stays free above and below.
                    assert!(
                        b.x >= 0.
                            && b.y >= scene::GAP
                            && b.width <= 280.
                            && b.x + b.width <= width
                            && b.y + b.height <= height - scene::GAP,
                        "{appearance} {density} {id} at {width}: {b:?} in {height}"
                    );
                }
            }
        }
    }
}

#[test]
fn the_fixed_canvas_fields_follow_their_caption() {
    for editing in 0..3 {
        // The Editing control does not change the fixed fields.
        let (runtime, _) = run(selection([0, editing, 1, 1, 0], 0, false), 460.);
        let dom = runtime.dom();
        for (id, disabled) in [("state-enabled", false), ("state-disabled", true)] {
            let node = dom.get(dom.by_id(id).unwrap()).unwrap();
            assert_eq!(node.is_disabled(), disabled, "{id}");
            assert!(!node.is_invalid(), "{id}");
        }
        let text = format!(
            "{:?}",
            run(selection([0, editing, 0, 1, 0], 0, false), 460.)
                .1
                .ops()
        );
        assert!(text.contains(SUPPORT));
    }
}
