//! A wrong story fails the build with a message that names the story and the
//! problem (issue 489). `build.rs` calls these checks, so the tests call them
//! with wrong input.

// Each test file uses a part of the build checks.
#[allow(dead_code)]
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
    // A sentence may run over several lines of the first paragraph.
    assert_eq!(
        table::summary("A thing that runs\nover two lines. The rest."),
        "A thing that runs over two lines."
    );
    assert_eq!(
        table::summary("No period\n\nSecond paragraph."),
        "No period"
    );
}

fn root() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn story_folders() -> Vec<String> {
    let mut folders: Vec<String> = std::fs::read_dir(root().join("stories"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.join("story.rs").is_file())
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    folders.sort();
    folders
}

#[test]
fn the_registered_stories_are_the_folders() {
    let registered: Vec<&str> = surface_docs_site::stories::FOLDERS
        .iter()
        .map(|(folder, _)| *folder)
        .collect();
    assert_eq!(registered, story_folders());
    let demos: Vec<&str> = surface_docs_site::demos::DEMOS
        .iter()
        .map(|demo| demo.story.family)
        .collect();
    assert_eq!(demos, registered);
}

fn files(path: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    if path.is_dir() {
        for entry in std::fs::read_dir(path).unwrap() {
            files(&entry.unwrap().path(), out);
        }
    } else {
        out.push(path.to_owned());
    }
}

/// A new story needs its folder and its docs, and no edit of the site. The
/// family table is the one place that names every family.
#[test]
fn no_file_of_the_site_names_a_family_with_a_story() {
    let mut all = Vec::new();
    for part in [
        "build.rs",
        "build",
        "registry",
        "src",
        "assets",
        "Cargo.toml",
    ] {
        files(&root().join(part), &mut all);
    }
    let mut found = Vec::new();
    for file in all.iter().filter(|f| !f.ends_with("families.rs")) {
        let text = std::fs::read_to_string(file).unwrap();
        for name in story_folders() {
            for form in [
                format!("\"{name}\""),
                format!("{name}::"),
                format!("::{name}"),
                format!("{name}.html"),
                format!("stories/{name}"),
            ] {
                if text.contains(&form) {
                    found.push(format!("{}: {form}", file.display()));
                }
            }
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}

/// `cargo fmt` does not see the modules that the build script declares.
#[test]
fn every_story_file_is_formatted() {
    let mut all = Vec::new();
    files(&root().join("stories"), &mut all);
    let rust = all
        .iter()
        .filter(|f| f.extension().is_some_and(|e| e == "rs"));
    let status = std::process::Command::new("rustfmt")
        .args(["--edition", "2021", "--check"])
        .args(rust)
        .status()
        .expect("rustfmt runs");
    assert!(status.success());
}

/// The same controls in another order read the same values.
#[test]
fn controls_are_read_by_id_in_any_order() {
    use surface_docs_site::template::Selection;
    const FIRST: [Control; 2] = [toggle("error"), toggle("disabled")];
    const SECOND: [Control; 2] = [toggle("disabled"), toggle("error")];
    for (controls, values) in [(&FIRST, [0, 1]), (&SECOND, [1, 0])] {
        let story = story(controls);
        let selection = Selection::new(values.to_vec(), 0, false);
        assert_eq!(selection.chosen(&story, "disabled"), 1);
        assert_eq!(selection.chosen(&story, "error"), 0);
    }
}

#[test]
fn a_preview_that_reads_an_unknown_control_fails() {
    const CONTROLS: [Control; 1] = [toggle("disabled")];
    let good = "let a = selection.chosen(Self::STORY, \"disabled\");";
    check::reads(&story(&CONTROLS), good).unwrap();
    let bad = "let a = selection.chosen(\n    Self::STORY,\n    \"sparkle\",\n);";
    names_story(
        &check::reads(&story(&CONTROLS), bad).unwrap_err(),
        "sparkle",
    );
}

#[test]
fn raw_html_of_docs_and_doc_comments_shows_as_text() {
    let out = docs::markup(
        "docs/material-web/demo.md",
        "Takes Vec<u8> and <b>bold</b>.\n\n<script>x()</script>\n",
    );
    for tag in ["<u8>", "<b>", "<script>"] {
        assert!(!out.contains(tag), "{out}");
    }
    assert!(out.contains("Vec&lt;u8&gt;"), "{out}");
    assert!(out.contains("&lt;script&gt;"), "{out}");
    assert_eq!(table::inline("A Vec<u8>."), "A Vec&lt;u8&gt;.");
    assert_eq!(table::inline("`Vec<u8>`"), "<code>Vec&lt;u8&gt;</code>");
}

#[test]
fn absolute_links_stay_as_they_are() {
    for link in [
        "http://example.com/a",
        "https://example.com/a",
        "mailto:a@example.com",
    ] {
        let out = docs::markup("docs/material-web/demo.md", &format!("[x]({link})"));
        assert!(out.contains(&format!("href=\"{link}\"")), "{out}");
    }
    let out = docs::markup("docs/material-web/demo.md", "<a@example.com>");
    assert!(out.contains("href=\"mailto:a@example.com\""), "{out}");
}

const HIDDEN: &str = "
pub struct DemoOptions<'a> {
    pub id: &'a str,
    #[doc(hidden)]
    pub internal: bool,
    #[cfg(test)]
    pub probe: bool,
}
impl<'a> DemoOptions<'a> {
    pub fn label(mut self, label: &'a str) -> DemoOptions<'a> { self }
    pub fn on_key(mut self, on_key: Box<dyn Fn(u8)>) -> Self { self }
    pub fn pair(mut self, name: &'a str, value: (u8, Option<u16>)) -> Self { self }
    pub fn other(mut self) -> Other<'a> { todo!() }
    #[doc(hidden)]
    pub fn secret(mut self, a: u8) -> Self { self }
    #[cfg(test)]
    pub fn fake(mut self, a: u8) -> Self { self }
}
#[cfg(test)]
impl DemoOptions<'_> {
    pub fn only_in_tests(mut self, a: u8) -> Self { self }
}
#[cfg(test)]
pub fn demo_for_tests(o: DemoOptions) -> View<M> { todo!() }
#[doc(hidden)]
pub fn demo_hidden(o: DemoOptions) -> View<M> { todo!() }
";

#[test]
fn the_option_reader_leaves_out_hidden_and_test_items() {
    let fields = options(HIDDEN);
    let found: Vec<(&str, &str)> = fields
        .iter()
        .map(|f| (f.name.as_str(), f.ty.as_str()))
        .collect();
    assert_eq!(
        found,
        [
            ("id", "&'a str"),
            // A setter that returns its own concrete type counts.
            ("label", "&'a str"),
            ("on_key", "Box<dyn Fn(u8)>"),
            // Several arguments show their types.
            ("pair", "&'a str, (u8, Option<u16>)"),
        ]
    );
    assert!(source::builders(&["DemoOptions"], &sources(HIDDEN)).is_empty());
    let rows = table::build("demo", &fields, &[], &[]).unwrap();
    check::table_complete("demo", &rows, &["DemoOptions"], &sources(HIDDEN)).unwrap();
}

#[test]
fn a_preview_that_holds_a_control_id_in_a_variable_fails() {
    const CONTROLS: [Control; 1] = [toggle("disabled")];
    let preview = "let a = selection.chosen(Self::STORY, name);";
    names_story(
        &check::reads(&story(&CONTROLS), preview).unwrap_err(),
        "variable",
    );
}

#[test]
fn a_story_folder_without_a_preview_fails() {
    names_story(&check::preview("demo", None).unwrap_err(), "preview.rs");
    assert_eq!(check::preview("demo", Some("x".into())).unwrap(), "x");
}

#[test]
fn a_story_whose_family_is_not_in_the_family_table_fails() {
    let error = check::listed(&story(&[]), &["other"]).unwrap_err();
    names_story(&error, "family table");
    check::listed(&story(&[]), &["other", "demo"]).unwrap();
}
