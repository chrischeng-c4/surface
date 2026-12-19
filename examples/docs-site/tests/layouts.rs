//! The places of the template that no story of this change uses: more than 7
//! controls, one form only and no optional part (issue 489).

use surface_docs_site::{
    meta::{Meta, Shown},
    story::*,
    template::{self, Demo, PageText, Selection},
};
use surface_material_html::{button, ButtonAction, ButtonOptions, Node, Plain, SubmitAction};

fn node(_: usize) -> Node<Plain> {
    button::<Plain>(ButtonOptions::new(
        "demo",
        "Demo",
        ButtonAction::Submit(SubmitAction::new()),
    ))
    .expect("valid")
}

const VALUES: [Value; 2] = [
    Value {
        label: "Off",
        html: None,
        canvas: None,
    },
    Value {
        label: "On",
        html: None,
        canvas: None,
    },
];
const fn control(id: &'static str) -> Control {
    Control {
        id,
        label: "Extra",
        form: None,
        default: 0,
        values: &VALUES,
    }
}
const CONTROLS: [Control; 6] = [
    control("a"),
    control("b"),
    control("c"),
    control("d"),
    control("e"),
    control("f"),
];

const TYPES: Types = Types {
    canvas: &[],
    html: &[],
    other: &[],
};
static MANY: Story = Story {
    family: "buttons",
    lede: "A demo.",
    forms: Forms::Only(Form::Html, "the story has no canvas version"),
    doc: None,
    types: TYPES,
    controls: &CONTROLS,
};
static FEW: Story = Story {
    family: "buttons",
    lede: "A demo.",
    forms: Forms::Only(Form::Html, "the story has no canvas version"),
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
static TEXT: PageText = PageText::new("Demo");

fn render(story: &'static Story) -> String {
    template::component(&Demo {
        story,
        meta: &META,
        text: &TEXT,
        html: &["fn demo() {}"; 256],
        canvas: &[],
        node: Some(node),
    })
}

#[test]
fn many_controls_take_the_full_width() {
    assert!(render(&MANY).contains("class=\"card pg many\""));
    assert!(render(&FEW).contains("class=\"card pg\""));
}

#[test]
fn a_page_with_one_form_says_why() {
    let page = render(&FEW);
    assert!(page.contains("This page has the HTML version only."));
    assert!(page.contains("because the story has no canvas version."));
    assert!(!page.contains("<canvas"));
    assert!(!page.contains("WebGPU canvas"));
}

#[test]
fn parts_without_a_source_are_left_out() {
    let page = render(&FEW);
    for id in ["states", "sizes", "usage", "opts", "others"] {
        assert!(!page.contains(&format!("id=\"{id}\"")), "{id}");
    }
    assert!(page.contains("id=\"try\""));
    assert!(page.contains("id=\"code\""));
}

#[test]
fn the_selection_of_a_story_starts_at_its_defaults() {
    let selection = Selection::of(&MANY);
    assert_eq!(selection.values, [0; 6]);
    assert_eq!((selection.density, selection.dark), (0, false));
}
