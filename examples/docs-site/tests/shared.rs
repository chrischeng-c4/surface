//! The parts of the shared template that the batch 1 pages need (issue 488):
//! control lines beyond options, an overlay, the runtime queue, unique IDs in
//! state cards and the style sheet of a source file. Small fixtures stand for
//! the stories.

// Each test file uses a part of the build checks.
#[allow(dead_code)]
#[path = "../build/mod.rs"]
mod checks;
mod story {
    pub use surface_docs_site::story::*;
}

use std::path::Path;

use checks::{check, code};
use story::*;
use surface::{Node as Dom, Role, Style, TextMeasurer};
use surface_app::{Queue, Runtime, View};
use surface_docs_site::{
    meta::{Meta, Shown},
    scene::{Scene, StoryApp},
    template::{self, Demo, Overlay, PageText, Selection, State},
};
use surface_material_html::{Element, Node, Plain};

const BASE: &str = "use demo_crate::{DemoOptions};

pub fn demo() -> Node {
    let options = DemoOptions::new(\"demo\");
    let content = Content::new();
    let actions: Vec<u8> = vec![1, 2];
    let confirm = Confirm::default();
    let entry = Entry::new();
    //@ options
    //@ call
    demo_with(options, content, actions, confirm, entry)
        .expect(\"valid\")
}
";

const fn line(code: &'static str) -> Line {
    Line { code, uses: &[] }
}

fn copy(lines: &[&'static str]) -> String {
    let lines: Vec<Line> = lines.iter().map(|code| line(code)).collect();
    code::copy(BASE, "demo_crate", &lines.iter().collect::<Vec<_>>(), &[])
}

#[test]
fn a_line_changes_content_items_and_a_second_struct() {
    let out = copy(&[
        "content.cancel = None;",
        "actions.remove(0);",
        "confirm.style = Style::Filled;",
        "entry = entry.icon(\"x\");",
    ]);
    for text in [
        "    let mut content = Content::new();\n",
        "    let mut actions: Vec<u8> = vec![1, 2];\n",
        "    let mut confirm = Confirm::default();\n",
        "    let mut entry = Entry::new();\n",
        "    content.cancel = None;\n",
        "    actions.remove(0);\n",
        "    confirm.style = Style::Filled;\n",
    ] {
        assert!(out.contains(text), "{text}\n{out}");
    }
    // Nothing assigns to it, so it stays without `mut`.
    assert!(out.contains("    let options = DemoOptions::new"), "{out}");
    assert!(!out.contains("//@"), "{out}");
    // A read, a comparison or a shadow is not a change.
    let same = copy(&[
        "let entry = entry.icon(\"x\");",
        "options.check(content == actions);",
    ]);
    assert!(!same.contains("mut "), "{same}");
}

#[test]
fn a_line_replaces_the_builder_call() {
    let out = copy(&["//@ call other_with(options)\n        .expect(\"valid\")"]);
    assert!(
        out.contains("    other_with(options)\n        .expect(\"valid\")\n}\n"),
        "{out}"
    );
    assert!(!out.contains("demo_with"), "{out}");
    assert!(!out.contains("//@"), "{out}");
    // Without such a line the call stays.
    assert!(copy(&[]).contains("    demo_with(options, content"));
}

fn story_of(controls: &'static [Control]) -> Story {
    Story {
        family: "demo",
        lede: "A demo.",
        forms: Forms::Both,
        doc: None,
        types: Types {
            canvas: &[],
            html: &[],
            other: &[],
        },
        controls,
    }
}

macro_rules! controls {
    ($($code:literal),+) => {{
        const CONTROLS: &[Control] = &[$(Control {
            id: $code,
            label: "A",
            form: None,
            default: 0,
            values: &[Value { label: "On", html: None, canvas: Some(line($code)) }],
        }),+];
        CONTROLS
    }};
}

#[test]
fn a_line_that_changes_nothing_fails() {
    for good in [
        controls!("content.cancel = None;"),
        controls!("options.disabled = true;"),
        controls!("//@ call other_with(options)"),
    ] {
        check::changes(&story_of(good), Form::Canvas, BASE).unwrap();
    }
    let error = check::changes(
        &story_of(controls!("nothing.here = 1;")),
        Form::Canvas,
        BASE,
    )
    .unwrap_err();
    assert!(error.contains("story `demo`"), "{error}");
    assert!(error.contains("changes nothing"), "{error}");
}

#[test]
fn a_call_line_needs_the_marker_and_one_control() {
    let call = story_of(controls!("//@ call other_with(options)"));
    let error =
        check::changes(&call, Form::Canvas, &BASE.replace("    //@ call\n", "")).unwrap_err();
    assert!(error.contains("//@ call"), "{error}");
    let two = story_of(controls!("//@ call one()", "//@ call two()"));
    let error = check::changes(&two, Form::Canvas, BASE).unwrap_err();
    assert!(error.contains("one control"), "{error}");
}

#[test]
fn the_style_sheet_of_a_source_file_is_found() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (source, css) in [
        (
            "crates/surface-material-html/src/text_field.rs",
            "text-field",
        ),
        (
            "crates/surface-material-html/src/icon_button.rs",
            "icon-button",
        ),
        ("crates/surface-material-html/src/checkbox.rs", "checkbox"),
    ] {
        let found = code::style(source);
        assert_eq!(
            found,
            format!("crates/surface-material-html/assets/css/{css}.css")
        );
        assert!(root.join(found).is_file(), "{source}");
    }
}

fn element(tag: &'static str, attrs: &[(&'static str, &'static str)]) -> Element<Plain> {
    attrs
        .iter()
        .fold(Element::new(tag), |element, (name, value)| {
            element.attr(*name, *value)
        })
}

fn component(open: bool) -> Node<Plain> {
    let mut dialog = element("dialog", &[("id", "demo"), ("class", "sm-x")]);
    if open {
        dialog.push_flag("open", true);
    }
    dialog
        .child(element("h2", &[("id", "demo-title")]).text("T").into_node())
        .into_node()
}

fn closed(_: usize) -> Node<Plain> {
    component(false)
}

fn open(_: usize) -> Node<Plain> {
    component(true)
}

fn trigger(_: &Selection) -> Node<Plain> {
    element("button", &[("data-sm-dialog-open", "demo")])
        .text("Delete item")
        .into_node()
}

/// A picture with references to several IDs, and a panel that takes the Tab key.
fn card(_: usize) -> Node<Plain> {
    let tab = element(
        "button",
        &[("id", "t"), ("aria-controls", "p"), ("class", "sm-x")],
    );
    let panel = element(
        "div",
        &[
            ("id", "p"),
            ("aria-labelledby", "t"),
            ("aria-describedby", "s c"),
            ("tabindex", "0"),
        ],
    );
    element("div", &[("class", "sm-x")])
        .child(tab.into_node())
        .child(panel.into_node())
        .into_node()
}

const TYPES: Types = Types {
    canvas: &[],
    html: &[],
    other: &[],
};
static STORY: Story = Story {
    family: "demo",
    lede: "A demo.",
    forms: Forms::Only(Form::Html, "the fixture has no canvas version"),
    doc: None,
    types: TYPES,
    controls: &[],
};
static META: Meta = Meta {
    rows: &[],
    builders: &[],
    shown: &[Shown {
        form: Form::Html,
        name: "demo",
        returns: "Option<Node<H>>",
        file: "crates/demo.rs",
    }],
    doc: None,
    styles: &[],
};
static OVERLAY: PageText = PageText {
    overlay: Some(Overlay {
        open,
        trigger: Some(trigger),
        trigger_note: "",
    }),
    ..PageText::new("Demo")
};
static OWN_TRIGGER: PageText = PageText {
    overlay: Some(Overlay {
        open,
        trigger: None,
        trigger_note: "",
    }),
    ..PageText::new("Demo")
};
static CARDS: PageText = PageText {
    states: &[State::new("Focus", "A card.", &[])],
    ..PageText::new("Demo")
};

fn render(text: &'static PageText, node: fn(usize) -> Node<Plain>) -> String {
    template::component(&Demo {
        story: &STORY,
        meta: &META,
        text,
        html: &["fn demo() {}"; 4],
        canvas: &[],
        node: Some(node),
    })
}

/// The content of the HTML preview, and of the first preview template.
fn parts(page: &str) -> (&str, &str) {
    let preview = page.split_once("id=\"html-preview\"").unwrap().1;
    let preview = preview.split_once('>').unwrap().1;
    let preview = preview.split_once("<p class=\"pnote\"").unwrap().0;
    let template = page.split_once("<template data-preview=\"\">").unwrap().1;
    (preview, template.split_once("</template>").unwrap().0)
}

#[test]
fn an_overlay_page_shows_the_trigger_and_keeps_the_component_closed() {
    let page = render(&OVERLAY, closed);
    let (preview, template) = parts(&page);
    let (script, noscript) = preview.split_once("<noscript>").unwrap();
    assert!(script.contains("<div class=\"ovtrig\"><button"), "{script}");
    assert!(script.contains("<dialog"), "{script}");
    assert!(
        !script.contains(" open>") && !script.contains(" open "),
        "{script}"
    );
    // Without a script: the open form in place, and only that.
    let noscript = noscript.split_once("</noscript>").unwrap().0;
    assert!(noscript.contains(".ovjs{display:none}"), "{noscript}");
    assert!(noscript.contains("<dialog id=\"demo-open\""), "{noscript}");
    assert!(noscript.contains(" open"), "{noscript}");
    // The script picks from these.
    assert!(
        template.contains("<div class=\"ovtrig\"><button"),
        "{template}"
    );
    assert!(template.contains("<dialog id=\"demo\""), "{template}");
    assert!(!template.contains("noscript"), "{template}");
    assert!(page.contains("class=\"m3 pbody ov\""), "{page}");
}

#[test]
fn an_overlay_without_a_trigger_holds_its_own() {
    let page = render(&OWN_TRIGGER, closed);
    let (preview, template) = parts(&page);
    assert!(!preview.contains("ovtrig"), "{preview}");
    assert!(preview.contains("<noscript>"), "{preview}");
    assert!(!template.contains("ovtrig"), "{template}");
}

#[test]
fn a_page_without_an_overlay_stays_as_it_was() {
    let page = render(&CARDS, closed);
    assert!(!page.contains("ovjs"));
    assert!(!page.contains("pbody ov"));
}

#[test]
fn state_cards_rename_every_reference() {
    let page = render(&CARDS, card);
    let states = page.split_once("statesrow\">").unwrap().1;
    let states = states.split_once("</section>").unwrap().0;
    for text in [
        "id=\"t-focus\"",
        "aria-controls=\"p-focus\"",
        "id=\"p-focus\"",
        "aria-labelledby=\"t-focus\"",
        "aria-describedby=\"s-focus c-focus\"",
    ] {
        assert!(states.contains(text), "{text}\n{states}");
    }
    assert!(!states.contains("tabindex=\"0\""), "{states}");
}

#[derive(Default)]
struct Fixture {
    size: (f32, f32),
    queue: Option<Queue<()>>,
}

impl Scene for Fixture {
    type Message = ();
    const STORY: &'static Story = &STORY;

    fn attach_queue(&mut self, queue: Queue<()>) {
        self.queue = Some(queue);
    }

    fn resize(&mut self, width: f32, height: f32) -> bool {
        self.size = (width, height);
        true
    }

    fn live(&self, _: &Selection) -> View<()> {
        let text = format!("{}x{}", self.size.0, self.size.1);
        View::new(
            Dom::new(Role::Text, "live")
                .id("live")
                .text(text)
                .styled(Style::column()),
        )
    }

    fn fixed(&self, _: &Selection, _: &str, _: bool) -> Option<View<()>> {
        None
    }
}

struct Fonts;

impl TextMeasurer for Fonts {
    fn measure(&mut self, text: &str, font: f32, _: Option<f32>) -> (f32, f32) {
        (text.chars().count() as f32 * font * 0.6, font * 1.5)
    }
}

#[test]
fn a_scene_gets_the_queue_and_the_size_of_its_canvas() {
    let mut runtime = Runtime::new(StoryApp::<Fixture>::default()).unwrap();
    assert!(runtime.app().scene.queue.is_some());
    runtime.render_extended(360., 420., &mut Fonts).unwrap();
    assert_eq!(runtime.app().scene.size, (360., 420.));
}

#[test]
fn a_scene_without_fixed_components_has_no_divider_or_pair_row() {
    let mut runtime = Runtime::new(StoryApp::<Fixture>::default()).unwrap();
    runtime.render_extended(360., 420., &mut Fonts).unwrap();
    let dom = runtime.dom();
    assert!(dom.by_id("live").is_some());
    let tree = format!("{dom:?}");
    for name in ["Divider", "Fixed states"] {
        assert!(!tree.contains(name), "{name}: {tree}");
    }
}

/// A helper above the sample function, with a binding of the same name.
const HELPED: &str = "use demo_crate::{DemoOptions};

fn helper() -> Content {
    let content = Content::new();
    content
}

pub fn demo() -> Node {
    let content = helper();
    //@ options
    demo_with(content)
}
";

#[test]
fn the_sample_function_is_the_one_with_the_marker() {
    let item = check::sample("demo", "html.rs", HELPED).unwrap();
    assert_eq!(item.sig.ident, "demo");
    for text in [
        "fn demo() {}\n",
        "pub fn demo() {}\n//@ options\nfn helper() {}\n",
    ] {
        let text = text.replace("pub fn demo() {}\n//@", "//@");
        let error = check::sample("demo", "html.rs", &text).err().unwrap();
        assert!(error.contains("story `demo`: html.rs"), "{error}");
        assert!(error.contains("`pub fn`"), "{error}");
    }
    let line = line("content.cancel = None;");
    let out = code::copy(HELPED, "demo_crate", &[&line], &[]);
    assert!(out.contains("    let mut content = helper();\n"), "{out}");
    assert!(out.contains("    let content = Content::new();\n"), "{out}");
}

/// A row of 100 characters is not what rustfmt writes.
#[test]
fn a_wrapped_import_is_as_rustfmt_writes_it() {
    let (a, b) = ("A".repeat(45), "B".repeat(48));
    let out = code::copy(BASE, "demo_crate", &[], &[&a, &b]);
    let use_lines = out.split("};").next().unwrap();
    for row in use_lines.lines() {
        assert!(row.len() <= 99, "{}: {row}", row.len());
    }
}

/// Names that all fit on one row may fill 100 characters.
#[test]
fn one_row_of_imports_may_fill_the_width() {
    // `DemoOptions` is there already: with it, the row has 100 characters.
    let name = "A".repeat(82);
    let out = code::copy(BASE, "demo_crate", &[], &[&name]);
    let row = format!("\n    {name}, DemoOptions,\n}};");
    assert!(out.contains(&row), "{out}");
}

#[derive(Default)]
struct Captioned;

impl Scene for Captioned {
    type Message = ();
    const STORY: &'static Story = &STORY;
    const CAPTIONS: [&'static str; 2] = ["Enabled", "With a disabled tab"];

    fn live(&self, _: &Selection) -> View<()> {
        View::new(Dom::new(Role::Group, "live"))
    }

    fn fixed(&self, _: &Selection, id: &str, _: bool) -> Option<View<()>> {
        Some(View::new(Dom::new(Role::Group, "fixed").id(id)))
    }
}

#[test]
fn a_story_sets_the_captions_of_the_pair() {
    let mut runtime = Runtime::new(StoryApp::<Captioned>::default()).unwrap();
    runtime.render_extended(360., 420., &mut Fonts).unwrap();
    let tree = format!("{:?}", runtime.dom());
    assert!(tree.contains("With a disabled tab"), "{tree}");
    assert!(!tree.contains("\"Disabled\""), "{tree}");
}

/// The server writes the height that the scene asks for at the default values.
#[test]
fn an_overlay_pane_is_as_high_as_its_scene() {
    let buttons = &surface_docs_site::demos::DEMOS[0];
    let page = template::component(&Demo {
        story: buttons.story,
        meta: buttons.meta,
        text: &OVERLAY,
        html: buttons.html,
        canvas: buttons.canvas,
        node: buttons.node,
    });
    let selection = Selection::of(buttons.story);
    let height = surface_docs_site::demos::layout(buttons.story.family, &selection, 360.)
        .unwrap()
        .height;
    let style = format!("<div class=\"panes\" style=\"--ov:{height}px\">");
    assert!(page.contains(&style), "{style}");
    assert!(!render(&CARDS, closed).contains("--ov"));
}
