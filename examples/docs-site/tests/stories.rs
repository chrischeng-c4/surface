//! A wrong story fails the build with a message that names the story and the
//! problem (issue 489). `build.rs` calls these checks, so the tests call them
//! with wrong input.

#[path = "../build/mod.rs"]
mod checks;
mod story {
    pub use surface_docs_site::story::*;
}

use checks::{check, docs, source, table};
use story::*;

const fn line(code: &'static str) -> Line {
    Line { code, uses: &[] }
}

const OFF: Value = Value {
    label: "Off",
    html: None,
    canvas: None,
};
const ON_OFF: [Value; 2] = [
    OFF,
    Value {
        label: "On",
        html: Some(line("let options = options.disabled(true);")),
        canvas: Some(line("options.disabled = true;")),
    },
];

const fn toggle(id: &'static str) -> Control {
    Control {
        id,
        label: "Disabled",
        form: None,
        default: 0,
        values: &ON_OFF,
    }
}

fn story(controls: &'static [Control]) -> Story {
    Story {
        family: "demo",
        lede: "A demo.",
        forms: Forms::Both,
        doc: None,
        types: Types {
            canvas: &["DemoOptions"],
            html: &["DemoOptions"],
            other: &[],
        },
        controls,
    }
}

const CANVAS: &str = "
/// Options.
pub struct DemoOptions<'a> {
    pub id: &'a str,
    /// Stops input.
    pub disabled: bool,
    secret: u8,
}
";
const HTML: &str = "
pub struct DemoOptions {
    pub disabled: bool,
}
impl DemoOptions {
    pub fn new() -> Self { todo!() }
    pub fn checked(mut self, checked: bool) -> Self { self }
    pub fn label(&self) -> &str { \"\" }
}
";

fn sources(text: &str) -> Vec<(String, String)> {
    vec![("demo.rs".into(), text.into())]
}

fn options(text: &str) -> Vec<source::Field> {
    source::options("demo", &["DemoOptions"], &sources(text)).unwrap()
}

fn names_story(error: &str, problem: &str) {
    assert!(error.contains("story `demo`"), "{error}");
    assert!(error.contains(problem), "{error}");
}

#[test]
fn a_line_that_names_an_unknown_option_fails() {
    const VALUES: [Value; 2] = [
        OFF,
        Value {
            label: "On",
            html: Some(line("let options = options.sparkle(true);")),
            canvas: None,
        },
    ];
    const CONTROLS: [Control; 1] = [Control {
        id: "shine",
        label: "Shine",
        form: None,
        default: 0,
        values: &VALUES,
    }];
    let error = check::lines(&story(&CONTROLS), &options(CANVAS), &options(HTML)).unwrap_err();
    names_story(&error, "sparkle");
    names_story(&error, "shine");
}

#[test]
fn a_type_that_the_source_does_not_have_fails() {
    let error = source::options("demo", &["NoOptions"], &sources(CANVAS)).unwrap_err();
    names_story(&error, "NoOptions");
}

#[test]
fn a_story_above_the_limits_fails() {
    // 2^6 = 64 previews and 512 code combinations fit.
    const SIX: [Control; 6] = [
        toggle("a"),
        toggle("b"),
        toggle("c"),
        toggle("d"),
        toggle("e"),
        toggle("f"),
    ];
    const SEVEN: [Control; 7] = [
        toggle("a"),
        toggle("b"),
        toggle("c"),
        toggle("d"),
        toggle("e"),
        toggle("f"),
        toggle("g"),
    ];
    check::limits(&story(&SIX)).unwrap();
    let error = check::limits(&story(&SEVEN)).unwrap_err();
    names_story(&error, "128 HTML previews");
    names_story(&error, "100");
}

#[test]
fn a_control_for_one_form_has_no_line_for_the_other() {
    const CONTROLS: [Control; 1] = [Control {
        id: "a",
        label: "A",
        form: Some(Form::Html),
        default: 0,
        values: &ON_OFF,
    }];
    let error = check::story(&story(&CONTROLS), "demo", true, true).unwrap_err();
    names_story(&error, "HTML only");
}

#[test]
fn the_files_of_a_story_match_its_forms() {
    let error = check::story(&story(&[]), "demo", true, false).unwrap_err();
    names_story(&error, "canvas.rs");
    let one = Story {
        forms: Forms::Only(Form::Html, "The canvas crate has no builder."),
        ..story(&[])
    };
    check::story(&one, "demo", true, false).unwrap();
    let none = Story {
        forms: Forms::Only(Form::Html, " "),
        ..story(&[])
    };
    names_story(
        &check::story(&none, "demo", true, false).unwrap_err(),
        "reason",
    );
    names_story(
        &check::story(&story(&[]), "other", true, true)
            .unwrap_err()
            .replace("`other`", "`demo`"),
        "family",
    );
}

#[test]
fn a_base_file_needs_one_options_marker() {
    let error = check::marker("demo", "html.rs", "fn a() {}").unwrap_err();
    names_story(&error, "//@ options");
    check::marker("demo", "html.rs", "fn a() {\n    //@ options\n}").unwrap();
}

#[test]
fn a_missing_docs_heading_fails() {
    let text = "# Demo\n\n## Usage\n\nText.\n";
    let error = docs::sections("demo", "docs/material-web/demo.md", None, text).unwrap_err();
    names_story(&error, "Accessibility");
    names_story(&error, "docs/material-web/demo.md");
    let text = "## Switch\n\n### Usage\n\nA.\n\n## Radio\n\n### Accessibility\n\nB.\n";
    let error = docs::sections("demo", "docs/x.md", Some("Switch"), text).unwrap_err();
    names_story(&error, "Accessibility");
}

#[test]
fn a_section_ends_at_the_next_heading_and_links_stay_usable() {
    let text = "## Usage\n\nSee [the code](../../crates/a.rs).\n\n### Keys\n\n| K | D |\n| - | - |\n| a | b |\n\n## Accessibility\n\nUse `x`.\n\n## Options\n\n- `disabled`: A note\n  on two lines.\n- `id`, `checked`: Both.\n\n## Later\n\nNot shown.\n";
    let out = docs::sections("demo", "docs/material-web/demo.md", None, text).unwrap();
    assert!(out
        .usage
        .contains("href=\"https://github.com/chrischeng-c4/surface/blob/main/crates/a.rs\""));
    assert!(out.usage.contains("<h4>Keys</h4>"));
    assert!(out.usage.contains("class=\"tbl\""));
    assert!(out.accessibility.contains("<code>x</code>"));
    assert!(!out.accessibility.contains("Not shown"));
    assert_eq!(out.notes.len(), 2);
    assert_eq!(out.notes[0].names, ["disabled"]);
    assert_eq!(out.notes[0].text, "A note on two lines.");
    assert_eq!(out.notes[1].names, ["id", "checked"]);
}

#[test]
fn a_note_for_an_option_that_does_not_exist_fails() {
    let notes = [docs::Note {
        names: vec!["sparkle".into()],
        text: "Shines.".into(),
    }];
    let error = table::build("demo", &options(CANVAS), &options(HTML), &notes).unwrap_err();
    names_story(&error, "sparkle");
}

#[test]
fn the_table_holds_each_public_option_of_the_source() {
    let rows = table::build("demo", &options(CANVAS), &options(HTML), &[]).unwrap();
    let names: Vec<&str> = rows.iter().map(|row| row.name.as_str()).collect();
    assert_eq!(names, ["id", "disabled", "checked"]);
    // The option is in both forms, so the cell names the form of the comment.
    assert_eq!(rows[1].doc, "Canvas: Stops input.");
    assert_eq!(rows[0].canvas.as_deref(), Some("&'a str"));
    assert_eq!(rows[0].html, None);
    assert_eq!(rows[2].html.as_deref(), Some("bool"));
    check::table_complete("demo", &rows, &["DemoOptions"], &sources(CANVAS)).unwrap();
    let error =
        check::table_complete("demo", &rows[1..], &["DemoOptions"], &sources(CANVAS)).unwrap_err();
    names_story(&error, "`id`");
}

#[test]
fn page_code_that_names_a_component_fails() {
    for text in [
        "if family == \"demo\" {}",
        "use surface_material::DemoOptions;",
        ".sm-demo { color: red }",
    ] {
        let error = check::page_code("template.rs", text, &[&story(&[])]).unwrap_err();
        names_story(&error, "template.rs");
    }
    check::page_code("template.rs", "let demos = 1;", &[&story(&[])]).unwrap();
}

#[test]
fn the_page_code_names_no_component() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let stories = surface_docs_site::stories::ALL;
    assert!(stories.len() >= 2);
    for file in checks::PAGE_CODE {
        let text = std::fs::read_to_string(root.join(file)).unwrap();
        check::page_code(file, &text, &stories).unwrap();
    }
}

#[test]
fn the_other_builders_are_the_public_functions_of_the_types() {
    let text = "
pub struct DemoOptions;
pub fn demo(o: DemoOptions) -> Option<Node<H>> { None }
/// A variant.
pub fn demo_with_host(o: DemoOptions, host: u8) -> View<M> { todo!() }
pub fn height(o: DemoOptions) -> f32 { 0. }
fn private(o: DemoOptions) -> View<M> { todo!() }
pub fn other(o: u8) -> View<M> { todo!() }
";
    let found = source::builders(&["DemoOptions"], &sources(text));
    let names: Vec<&str> = found.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["demo", "demo_with_host"]);
    assert_eq!(found[1].doc, "A variant.");
    assert_eq!(found[1].returns, "View<M>");
    assert_eq!(found[1].file, "demo.rs");
    assert_eq!(table::summary("A thing. The rest\nof it."), "A thing.");
    assert_eq!(
        table::summary("See [`Self::a`] here."),
        "See <code>Self::a</code> here."
    );
    assert_eq!(table::summary(""), "-");
}
