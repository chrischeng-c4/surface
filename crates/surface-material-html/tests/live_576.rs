//! Issue 576: a reactive host binds live values to the options of a component.
//!
//! `Reactive` keeps each binding. [`now`] shows the tree as a page would be at
//! this moment, so that it can be compared with the tree of fixed options.

use std::panic::{RefUnwindSafe, UnwindSafe};
use std::sync::{Arc, Mutex};

use surface_material_html::{
    baseline_button, bottom_sheet, button, checkbox, chip, dialog, nav_drawer, progress_indicator,
    radio, render_node, select, side_sheet, switch, text_field, validate_tree,
    BaselineButtonOptions, BottomSheetOptions, ButtonAction, ButtonOptions, CheckboxOptions,
    CheckboxState, ChipAction, ChipKind, ChipOptions, ChipRemoveAction, DialogOptions, Element,
    ElementBinding, Host, Href, Live, NavDestination, NavDrawerOptions, NavDrawerSection, Node,
    Plain, ProgressIndicatorOptions, ProgressShape, RadioOptions, SelectOptions, SheetKind,
    SideSheetOptions, SubmitAction, SwitchOptions, TextFieldCounterOptions, TextFieldEditability,
    TextFieldKind, TextFieldLines, TextFieldOptions, Value,
};
use surface_material_tokens::MaterialSymbol;

// ---------------------------------------------------------------------------
// The hosts
// ---------------------------------------------------------------------------

struct Reactive;

enum Part {
    Element(Element<Reactive>, Vec<ElementBinding>),
    Text(Live<String>),
}

impl Host for Reactive {
    type Slot = Part;
    type Handler = &'static str;

    fn bind_element(element: Element<Self>, bindings: Vec<ElementBinding>) -> Node<Self> {
        assert!(!bindings.is_empty(), "an element without a binding");
        Node::Slot(Part::Element(element, bindings))
    }

    fn bind_text(text: Live<String>) -> Node<Self> {
        Node::Slot(Part::Text(text))
    }
}

/// A host from before issue 576: it has only the two types.
struct Old;

impl Host for Old {
    type Slot = ();
    type Handler = ();
}

/// A value that a test changes, and a live view of it.
fn signal<T: Clone + Send + 'static>(first: T) -> (impl Fn(T), Live<T>) {
    let cell = Arc::new(Mutex::new(first));
    let read = cell.clone();
    (
        move |next| *cell.lock().unwrap() = next,
        Live::new(move || read.lock().unwrap().clone()),
    )
}

fn text(value: &str) -> Option<String> {
    Some(value.to_owned())
}

/// The tree at this moment.
fn now(node: &Node<Reactive>) -> Node<Plain> {
    match node {
        Node::Element(element) => Node::Element(copy(element)),
        Node::Text(text) => Node::Text(text.clone()),
        Node::Slot(Part::Text(text)) => Node::text(text.get()),
        Node::Slot(Part::Element(element, bindings)) => {
            let mut element = copy(element);
            for binding in bindings {
                write(&mut element, binding);
            }
            Node::Element(element)
        }
    }
}

fn copy(element: &Element<Reactive>) -> Element<Plain> {
    let mut out = Element::new(element.tag);
    out.attributes = element.attributes.clone();
    out.children = element.children.iter().map(now).collect();
    out
}

fn put(element: &mut Element<Plain>, name: &'static str, value: Option<Value>) {
    let at = element.attributes.iter().position(|(key, _)| key == name);
    match (at, value) {
        (Some(at), Some(value)) => element.attributes[at].1 = value,
        (Some(at), None) => drop(element.attributes.remove(at)),
        (None, Some(value)) => element.attributes.push((name.into(), value)),
        (None, None) => {}
    }
}

fn write(element: &mut Element<Plain>, binding: &ElementBinding) {
    match binding {
        ElementBinding::Attribute { name, value } => {
            put(element, name, value.get().map(|v| Value::Text(v.into())));
        }
        ElementBinding::Flag { name, on } => put(element, name, Some(Value::Flag(on.get()))),
        ElementBinding::Class { name, on } => {
            assert!(!name.contains(' '), "one class: {name}");
            let mut classes = tokens(element, "class");
            classes.retain(|class| class != name);
            if on.get() {
                classes.push((*name).to_owned());
            }
            put(
                element,
                "class",
                Some(Value::Text(classes.join(" ").into())),
            );
        }
        ElementBinding::Value(value) if element.tag == "textarea" => {
            let value = value.get();
            element.children = Vec::new();
            if !value.is_empty() {
                element.children.push(Node::text(value));
            }
        }
        ElementBinding::Value(value) => {
            put(element, "value", Some(Value::Text(value.get().into())));
        }
        ElementBinding::Checked(on) => put(element, "checked", Some(Value::Flag(on.get()))),
        other => panic!("a binding this host does not know: {other:?}"),
    }
}

fn tokens(element: &Element<Plain>, name: &str) -> Vec<String> {
    element
        .attributes
        .iter()
        .find_map(|(key, value)| match value {
            Value::Text(text) if key == name => {
                Some(text.split_whitespace().map(str::to_owned).collect())
            }
            _ => None,
        })
        .unwrap_or_default()
}

/// The parts that a live option writes at once with `hidden`.
const LATE_PARTS: [&str; 7] = [
    "sm-text-field__below",
    "sm-text-field__support",
    "sm-select__below",
    "sm-select__support",
    "sm-checkbox__support",
    "sm-chip__check",
    "sm-chip__icon",
];

/// Whether an absent flag means the same as `false`.
fn is_off_when_absent(name: &str) -> bool {
    matches!(
        name,
        "aria-invalid" | "aria-disabled" | "checked" | "disabled" | "hidden" | "open"
    )
}

fn has_text(element: &Element<Plain>) -> bool {
    element.children.iter().any(|child| match child {
        Node::Element(element) => has_text(element),
        Node::Text(text) => !text.is_empty(),
        Node::Slot(_) => true,
    })
}

fn is_hidden(element: &Element<Plain>) -> bool {
    element
        .attributes
        .iter()
        .any(|(name, value)| name == "hidden" && *value == Value::Flag(true))
}

/// The HTML without what a user cannot notice: the late parts that are hidden,
/// a state that is off, references to a hidden part, and the order of the
/// attributes and classes. A hidden line must be empty.
fn meaning(root: &Node<Plain>) -> String {
    fn hidden_ids(node: &Node<Plain>, out: &mut Vec<String>) {
        if let Node::Element(element) = node {
            if is_hidden(element) {
                out.extend(tokens(element, "id"));
            }
            for child in &element.children {
                hidden_ids(child, out);
            }
        }
    }
    fn strip(node: &Node<Plain>, gone: &[String]) -> Option<Node<Plain>> {
        let element = match node {
            Node::Element(element) => element,
            Node::Text(text) => return Some(Node::Text(text.clone())),
            Node::Slot(_) => panic!("no test here fills a slot"),
        };
        let class = tokens(element, "class");
        if is_hidden(element) && class.iter().any(|c| LATE_PARTS.contains(&c.as_str())) {
            assert!(
                element.tag == "svg" || !has_text(element),
                "a hidden line with a text"
            );
            return None;
        }
        let mut out = Element::new(element.tag);
        for (name, value) in &element.attributes {
            let value = match value {
                // `aria-pressed` and `data-*` keep their `false`: it has a meaning.
                Value::Flag(false) if is_off_when_absent(name) => continue,
                Value::Text(_) if name == "class" || name == "aria-describedby" => {
                    let mut list = tokens(element, name);
                    list.retain(|token| !gone.contains(token));
                    if name == "class" {
                        list.sort();
                    }
                    if list.is_empty() {
                        continue;
                    }
                    Value::Text(list.join(" ").into())
                }
                other => other.clone(),
            };
            out.attributes.push((name.clone(), value));
        }
        out.attributes.sort_by(|a, b| a.0.cmp(&b.0));
        out.children = element
            .children
            .iter()
            .filter_map(|child| strip(child, gone))
            .collect();
        Some(Node::Element(out))
    }
    let mut gone = Vec::new();
    hidden_ids(root, &mut gone);
    render_node(&strip(root, &gone).expect("a root"))
}

/// The live tree means the same as the fixed one now, and it is valid HTML.
#[track_caller]
fn same(live: &Node<Reactive>, fixed: Option<Node<Plain>>) {
    let live = now(live);
    assert_eq!(meaning(&live), meaning(&fixed.expect("fixed options")));
    assert_eq!(validate_tree(&live), Ok(()));
}

/// `Plain` writes the first values of live options as the fixed ones.
#[track_caller]
fn first_html(live: Option<Node<Plain>>, fixed: Option<Node<Plain>>) {
    let (live, fixed) = (live.expect("live"), fixed.expect("fixed"));
    assert_eq!(render_node(&live), render_node(&fixed));
    assert_eq!(validate_tree(&live), Ok(()));
}

/// All bindings of the tree, with the tag of their element.
fn bindings(node: &Node<Reactive>) -> Vec<(&'static str, &ElementBinding)> {
    let mut out = Vec::new();
    let element = match node {
        Node::Element(element) => element,
        Node::Slot(Part::Element(element, bindings)) => {
            out.extend(bindings.iter().map(|binding| (element.tag, binding)));
            element
        }
        _ => return out,
    };
    out.extend(element.children.iter().flat_map(bindings));
    out
}

fn script<H: Host>() -> ButtonAction<H> {
    ButtonAction::Script
}

fn link<H: Host>() -> ButtonAction<H> {
    ButtonAction::Link(Href::new("/go").unwrap())
}

// ---------------------------------------------------------------------------
// The types
// ---------------------------------------------------------------------------

#[test]
fn a_live_value_reads_the_present_value() {
    let (set, live) = signal(1);
    let copy = live.clone();
    set(2);
    assert_eq!((live.get(), copy.get()), (2, 2));
    assert_eq!(Live::fixed("a").get(), "a");
    // Equal means the same source, not the same value.
    assert_eq!(live, copy);
    assert_ne!(Live::fixed(1), Live::fixed(1));
    assert!(format!("{live:?}").starts_with("Live"));
}

#[test]
fn trees_and_options_go_to_another_thread() {
    fn moves<T: Send + Sync + UnwindSafe + RefUnwindSafe>() {}
    moves::<Live<String>>();
    moves::<ElementBinding>();
    moves::<Value>();
    moves::<Node<Plain>>();
    moves::<ButtonOptions<'static, Plain>>();
    moves::<TextFieldOptions<'static, Plain>>();
    moves::<ProgressIndicatorOptions<'static>>();
    moves::<Node<Reactive>>();
}

#[test]
fn an_old_host_gets_the_first_values() {
    let (set, live) = signal(true);
    let node = button::<Old>(ButtonOptions::new("b", "Go", script()).live_disabled(live)).unwrap();
    let Node::Element(host) = &node else {
        panic!("an element")
    };
    let Node::Element(control) = &host.children[0] else {
        panic!("an element")
    };
    let off = ("disabled".into(), Value::Flag(true));
    assert!(control.attributes.contains(&off));
    set(false);
    assert!(control.attributes.contains(&off));
}

#[test]
fn a_reactive_host_gets_no_binding_without_a_live_option() {
    let nodes = [
        button::<Reactive>(ButtonOptions::new("b", "Go", script()).disabled(true)),
        text_field(TextFieldOptions::new("t", "t", "Name").error("No")),
        checkbox(CheckboxOptions::new("c", "c", "Yes").checked(true)),
        chip(ChipOptions::new("k", "Tag").selected(true)),
        dialog(DialogOptions::new("d", "Title").open(true)),
        progress_indicator(ProgressIndicatorOptions::new("p", "Load").value(0.5)),
    ];
    for node in nodes {
        assert!(bindings(&node.unwrap()).is_empty());
    }
}

// ---------------------------------------------------------------------------
// The components
// ---------------------------------------------------------------------------

#[test]
fn button_disabled() {
    for on in [false, true] {
        first_html(
            button(ButtonOptions::new("b", "Go", script()).live_disabled(Live::fixed(on))),
            button(ButtonOptions::new("b", "Go", script()).disabled(on)),
        );
        first_html(
            button(ButtonOptions::new("b", "Go", link()).live_disabled(Live::fixed(on))),
            button(ButtonOptions::new("b", "Go", link()).disabled(on)),
        );
        first_html(
            baseline_button(
                BaselineButtonOptions::new("b", "Go", script()).live_disabled(Live::fixed(on)),
            ),
            baseline_button(BaselineButtonOptions::new("b", "Go", script()).disabled(on)),
        );
    }

    let (set, live) = signal(false);
    let action = ButtonAction::Command("go");
    let plain = button(ButtonOptions::new("b", "Go", action).live_disabled(live.clone())).unwrap();
    let to_page =
        button(ButtonOptions::new("b", "Go", link()).live_disabled(live.clone())).unwrap();
    let base = baseline_button(BaselineButtonOptions::new("b", "Go", script()).live_disabled(live))
        .unwrap();
    for on in [false, true, false] {
        set(on);
        same(
            &plain,
            button(ButtonOptions::new("b", "Go", script()).disabled(on)),
        );
        same(
            &to_page,
            button(ButtonOptions::new("b", "Go", link()).disabled(on)),
        );
        same(
            &base,
            baseline_button(BaselineButtonOptions::new("b", "Go", script()).disabled(on)),
        );
    }
}

#[test]
fn a_live_option_wins_over_the_fixed_one() {
    let html = |node: Option<Node<Plain>>| render_node(&node.unwrap());
    let live = || Live::fixed(false);
    let before = ButtonOptions::new("b", "Go", script()).live_disabled(live());
    assert!(!html(button(before.disabled(true))).contains("disabled"));
    let options = || CheckboxOptions::new("c", "c", "Yes");
    let mixed = options().state(CheckboxState::Indeterminate);
    first_html(checkbox(mixed.live_checked(live())), checkbox(options()));
}

fn field<'a, H: Host>(lines: TextFieldLines) -> TextFieldOptions<'a, H> {
    TextFieldOptions::new("t", "t", "Name").lines(lines)
}

#[test]
fn text_field_first_html() {
    for lines in [
        TextFieldLines::SingleLine,
        TextFieldLines::Multiline(3),
        TextFieldLines::Grow,
    ] {
        first_html(
            text_field(
                field(lines)
                    .live_value(Live::fixed("a <b>".to_owned()))
                    .live_error(Live::fixed(text("No \"x\" & y")))
                    .live_supporting_text(Live::fixed(text("Help"))),
            ),
            text_field(
                field(lines)
                    .value("a <b>")
                    .error("No \"x\" & y")
                    .supporting_text("Help"),
            ),
        );
        first_html(
            text_field(
                field(lines)
                    .live_disabled(Live::fixed(true))
                    .live_supporting_text(Live::fixed(text("Help"))),
            ),
            text_field(field(lines).disabled(true).supporting_text("Help")),
        );
        // No message can come, so there is no hidden line.
        first_html(
            text_field(field(lines).live_disabled(Live::fixed(false))),
            text_field(field(lines)),
        );
    }
}

#[test]
fn a_field_without_a_message_writes_one_hidden_line() {
    let live = text_field(field::<Plain>(TextFieldLines::SingleLine).live_error(Live::fixed(None)))
        .unwrap();
    assert_eq!(validate_tree(&live), Ok(()));
    let html = render_node(&live);
    let line = concat!(
        r#"<div class="sm-text-field__below" hidden>"#,
        r#"<p id="t-support" class="sm-text-field__support" hidden></p></div>"#
    );
    assert!(html.contains(line), "{html}");
    let fixed = text_field(field::<Plain>(TextFieldLines::SingleLine)).unwrap();
    let rest = html
        .replace(line, "")
        .replace(r#" aria-describedby="t-support""#, "");
    assert_eq!(rest, render_node(&fixed));

    // The counter keeps the row.
    let counted = field::<Plain>(TextFieldLines::SingleLine).counter(9);
    let html = render_node(&text_field(counted.live_error(Live::fixed(None))).unwrap());
    assert!(html.contains(r#"<div class="sm-text-field__below"><p id="t-support""#));

    let css = include_str!("../assets/css/text-field.css");
    assert!(css.contains(".sm-text-field__below[hidden]"));
}

#[test]
fn text_field_changes() {
    for lines in [TextFieldLines::SingleLine, TextFieldLines::Multiline(2)] {
        let (disable, disabled) = signal(false);
        let (say, value) = signal(String::new());
        let (fail, error) = signal(None);
        let (help, supporting) = signal(None);
        let live = text_field(
            field::<Reactive>(lines)
                .live_disabled(disabled)
                .live_value(value)
                .live_error(error)
                .live_supporting_text(supporting)
                .on_input("typed"),
        )
        .unwrap();
        let steps = [
            (false, "", None, None),
            (false, "a", Some("Too short"), None),
            (false, "a", Some("Too short"), Some("Help")),
            // A blank error is no error.
            (false, "ab", Some(" "), Some("Help")),
            // A disabled field shows no error.
            (true, "ab", Some("Too short"), Some("Help")),
            (true, "", Some("Too short"), None),
            (false, "<i>", Some("<b> & \"c\""), Some("")),
            (false, "", None, None),
        ];
        for (off, words, wrong, hint) in steps {
            disable(off);
            say(words.to_owned());
            fail(wrong.map(str::to_owned));
            help(hint.map(str::to_owned));
            let mut fixed = field(lines).disabled(off).value(words);
            fixed.error = wrong;
            fixed.supporting_text = hint;
            same(&live, text_field(fixed));
        }
    }
}

#[test]
fn a_fixed_error_hides_while_the_field_is_disabled() {
    let (disable, disabled) = signal(true);
    let live = text_field(
        field::<Reactive>(TextFieldLines::SingleLine)
            .error("No")
            .live_disabled(disabled.clone()),
    )
    .unwrap();
    let list = select(
        SelectOptions::<Reactive>::new("s", "s", "Pick")
            .option("a", "A")
            .error("No")
            .supporting_text("Help")
            .live_disabled(disabled.clone()),
    )
    .unwrap();
    let mark = checkbox(
        CheckboxOptions::<Reactive>::new("c", "c", "Yes")
            .error("No")
            .live_disabled(disabled),
    )
    .unwrap();
    for off in [true, false, true] {
        disable(off);
        let fixed = field(TextFieldLines::SingleLine).error("No");
        same(&live, text_field(fixed.disabled(off)));
        same(
            &list,
            select(
                SelectOptions::new("s", "s", "Pick")
                    .option("a", "A")
                    .error("No")
                    .supporting_text("Help")
                    .disabled(off),
            ),
        );
        same(
            &mark,
            checkbox(
                CheckboxOptions::new("c", "c", "Yes")
                    .error("No")
                    .disabled(off),
            ),
        );
    }
}

#[test]
fn a_read_only_field_stays_read_only() {
    let (disable, disabled) = signal(false);
    let live = text_field(
        field::<Reactive>(TextFieldLines::SingleLine)
            .editability(TextFieldEditability::ReadOnly)
            .live_disabled(disabled),
    )
    .unwrap();
    for off in [false, true, false] {
        disable(off);
        let html = render_node(&now(&live));
        assert!(html.contains(" readonly"));
        assert_eq!(html.contains(" disabled"), off);
    }
}

#[test]
fn the_error_of_the_counter_follows_a_live_value() {
    let counter = TextFieldCounterOptions::new(2).over_limit_error("Too long");
    let (say, value) = signal("abc".to_owned());
    fn options<H: Host>(counter: TextFieldCounterOptions<'static>) -> TextFieldOptions<'static, H> {
        field(TextFieldLines::SingleLine).counter_options(counter)
    }
    let live = text_field(options(counter).live_value(value)).unwrap();
    same(&live, text_field(options(counter).value("abc")));
    say("ab".to_owned());
    let html = render_node(&now(&live));
    assert!(!html.contains("Too long") && !html.contains("sm-text-field--error"));
}

#[test]
fn the_error_of_the_counter_comes_back_when_the_live_error_goes() {
    let counter = TextFieldCounterOptions::new(2).over_limit_error("Too long");
    let (fail, error) = signal(text("Wrong"));
    let live = text_field(
        field::<Reactive>(TextFieldLines::SingleLine)
            .value("abc")
            .counter_options(counter)
            .live_error(error),
    )
    .unwrap();
    for (wrong, shown) in [
        (Some("Wrong"), "Wrong"),
        (None, "Too long"),
        (Some(" "), "Too long"),
        (Some("No"), "No"),
    ] {
        fail(wrong.map(str::to_owned));
        let fixed = field(TextFieldLines::SingleLine)
            .value("abc")
            .counter_options(counter)
            .error(shown);
        same(&live, text_field(fixed));
    }
}

#[test]
fn the_error_of_the_counter_waits_while_the_field_is_disabled() {
    fn options<H: Host>() -> TextFieldOptions<'static, H> {
        field(TextFieldLines::SingleLine)
            .value("abc")
            .counter_options(TextFieldCounterOptions::new(2).over_limit_error("Too long"))
    }
    let (disable, disabled) = signal(true);
    let live = text_field(options().live_disabled(disabled)).unwrap();
    for off in [true, false, true] {
        disable(off);
        let html = render_node(&now(&live));
        assert_eq!(html.contains("Too long"), !off);
        assert_eq!(html.contains("sm-text-field--error"), !off);
    }
}

#[test]
fn the_script_keeps_its_classes_and_the_counter() {
    // Issue 577 lets the counter follow the host. Until then it can be old.
    // The script writes `--over-limit` and the text of the counter, so no
    // binding may name them, and no binding may write the whole `class`.
    let live = text_field(
        field::<Reactive>(TextFieldLines::SingleLine)
            .counter(2)
            .live_value(Live::fixed("abc".to_owned()))
            .live_disabled(Live::fixed(false))
            .live_error(Live::fixed(None)),
    )
    .unwrap();
    let mut classes = Vec::new();
    for (_, binding) in bindings(&live) {
        match binding {
            ElementBinding::Class { name, .. } => classes.push(*name),
            ElementBinding::Attribute { name, .. } => assert_ne!(*name, "class"),
            _ => {}
        }
    }
    classes.sort_unstable();
    assert_eq!(classes, ["sm-text-field--disabled", "sm-text-field--error"]);
}

#[test]
fn a_password_is_never_in_the_html() {
    let secret = || Live::fixed("hunter2".to_owned());
    fn options<H: Host>() -> TextFieldOptions<'static, H> {
        field(TextFieldLines::SingleLine).kind(TextFieldKind::Password)
    }
    let counted = |o: TextFieldOptions<'static, Plain>| {
        text_field(o.counter(3).live_value(secret())).unwrap()
    };
    let html = render_node(&counted(options()));
    assert!(!html.contains("hunter2") && html.contains(r#"value="""#));
    assert!(html.contains("0/3"));
    // The host still gets the value, as a property.
    let live = text_field(options().live_value(secret())).unwrap();
    let found = bindings(&live);
    assert!(matches!(found[..], [("input", ElementBinding::Value(_))]));
}

#[test]
fn checkbox_switch_and_radio() {
    let (check, checked) = signal(false);
    let (disable, disabled) = signal(false);
    let mark = checkbox(
        CheckboxOptions::<Reactive>::new("c", "c", "Yes")
            .live_checked(checked.clone())
            .live_disabled(disabled.clone())
            .on_change("changed"),
    )
    .unwrap();
    let toggle = switch(
        SwitchOptions::<Reactive>::new("w", "w", "On")
            .supporting_text("Help")
            .live_checked(checked.clone())
            .live_disabled(disabled.clone()),
    )
    .unwrap();
    let dot = radio(
        RadioOptions::<Reactive>::new("r", "r", "1", "One")
            .live_checked(checked)
            .live_disabled(disabled),
    )
    .unwrap();
    for (on, off) in [(false, false), (true, false), (true, true), (false, true)] {
        check(on);
        disable(off);
        let (live_on, live_off) = (Live::fixed(on), Live::fixed(off));

        let fixed = || CheckboxOptions::new("c", "c", "Yes");
        same(&mark, checkbox(fixed().checked(on).disabled(off)));
        first_html(
            checkbox(
                fixed()
                    .live_checked(live_on.clone())
                    .live_disabled(live_off.clone()),
            ),
            checkbox(fixed().checked(on).disabled(off)),
        );

        let fixed = || SwitchOptions::new("w", "w", "On").supporting_text("Help");
        same(&toggle, switch(fixed().checked(on).disabled(off)));
        first_html(
            switch(
                fixed()
                    .live_checked(live_on.clone())
                    .live_disabled(live_off.clone()),
            ),
            switch(fixed().checked(on).disabled(off)),
        );

        let fixed = || RadioOptions::new("r", "r", "1", "One");
        same(&dot, radio(fixed().checked(on).disabled(off)));
        first_html(
            radio(fixed().live_checked(live_on).live_disabled(live_off)),
            radio(fixed().checked(on).disabled(off)),
        );
    }
    // The user can change these too, so the host writes the property.
    for node in [&mark, &toggle, &dot] {
        let checks = bindings(node).into_iter().filter(|(tag, binding)| {
            *tag == "input" && matches!(binding, ElementBinding::Checked(_))
        });
        assert_eq!(checks.count(), 1);
    }
}

#[test]
fn select_disabled_and_error() {
    fn options<H: Host>() -> SelectOptions<'static, H> {
        SelectOptions::new("s", "s", "Pick").option("a", "A")
    }
    let (disable, disabled) = signal(false);
    let (fail, error) = signal(None);
    let live = select(options().live_disabled(disabled).live_error(error)).unwrap();
    for (off, wrong) in [
        (false, None),
        (false, Some("Pick <one>")),
        (true, Some("Pick <one>")),
        (true, None),
    ] {
        disable(off);
        fail(wrong.map(str::to_owned));
        let mut fixed = options().disabled(off);
        fixed.error = wrong;
        same(&live, select(fixed));
    }
    first_html(
        select(options().live_error(Live::fixed(text("No")))),
        select(options().error("No")),
    );
    let html = render_node(&select(options().live_error(Live::fixed(None))).unwrap());
    assert!(html.contains(concat!(
        r#"<div class="sm-select__below" hidden>"#,
        r#"<p id="s-support" class="sm-select__support" hidden></p></div>"#
    )));
}

#[test]
fn chip_selected_and_disabled() {
    fn action<H: Host>(kind: usize) -> ChipAction<H> {
        match kind {
            0 => ChipAction::None,
            1 => ChipAction::Submit(SubmitAction::new()),
            _ => ChipAction::Link(Href::new("/go").unwrap()),
        }
    }
    fn options<H: Host>(case: (ChipKind, usize, bool, bool)) -> ChipOptions<'static, H> {
        let (kind, act, icon, remove) = case;
        let mut options = ChipOptions::new("k", "Tag").kind(kind).action(action(act));
        if icon {
            options = options.icon(MaterialSymbol::Search);
        }
        if remove {
            options = options.remove(ChipRemoveAction::Submit(SubmitAction::new()));
        }
        options
    }
    for kind in [ChipKind::Assist, ChipKind::Filter] {
        for act in 0..3 {
            for (icon, remove) in [(false, false), (true, false), (true, true)] {
                let case = (kind, act, icon, remove);
                let (choose, selected) = signal(false);
                let (disable, disabled) = signal(false);
                let live = chip(
                    options::<Reactive>(case)
                        .live_selected(selected)
                        .live_disabled(disabled),
                )
                .unwrap();
                for (on, off) in [(false, false), (true, false), (true, true), (false, true)] {
                    choose(on);
                    disable(off);
                    same(&live, chip(options(case).selected(on).disabled(off)));
                    // Only `disabled` is live here, so no hidden icon.
                    first_html(
                        chip(options(case).selected(on).live_disabled(Live::fixed(off))),
                        chip(options(case).selected(on).disabled(off)),
                    );
                }
            }
        }
    }
    let html = render_node(
        &chip::<Plain>(
            options((ChipKind::Filter, 1, true, false)).live_selected(Live::fixed(false)),
        )
        .unwrap(),
    );
    assert_eq!(html.matches("<svg").count(), 2);
    assert_eq!(html.matches(" hidden>").count(), 1);
    // `hidden` alone does not hide an SVG element.
    let css = include_str!("../assets/css/feedback.css");
    assert!(css.contains(".sm-chip__icon[hidden]"));
}

#[test]
fn dialog_drawer_and_sheets() {
    let sections = || {
        [NavDrawerSection::new([NavDestination::new(
            "home",
            "Home",
            Href::new("/").unwrap(),
            MaterialSymbol::Search,
        )])]
    };
    let (open, live) = signal(false);
    let window = dialog(DialogOptions::<Reactive>::new("d", "Title").live_open(live.clone()));
    let window = window.unwrap();
    for on in [false, true, false] {
        open(on);
        same(&window, dialog(DialogOptions::new("d", "Title").open(on)));
        first_html(
            dialog(DialogOptions::new("d", "Title").live_open(Live::fixed(on))),
            dialog(DialogOptions::new("d", "Title").open(on)),
        );
    }

    macro_rules! both_kinds {
        ($builder:ident, $options:expr, $live:expr) => {
            let node = $builder::<Reactive>($live.live_open(live.clone())).unwrap();
            for on in [false, true, false] {
                open(on);
                same(&node, $builder($options.open(on)));
                first_html(
                    $builder($options.live_open(Live::fixed(on))),
                    $builder($options.open(on)),
                );
            }
        };
    }
    both_kinds!(
        nav_drawer,
        NavDrawerOptions::new("n", "Menu").sections(sections()),
        NavDrawerOptions::new("n", "Menu").sections(sections())
    );
    both_kinds!(
        nav_drawer,
        NavDrawerOptions::modal("n", "Menu").sections(sections()),
        NavDrawerOptions::modal("n", "Menu").sections(sections())
    );
    for kind in [SheetKind::Modal, SheetKind::Standard] {
        both_kinds!(
            bottom_sheet,
            BottomSheetOptions::new("s", "Title").kind(kind),
            BottomSheetOptions::new("s", "Title").kind(kind)
        );
        both_kinds!(
            side_sheet,
            SideSheetOptions::new("s", "Title").kind(kind),
            SideSheetOptions::new("s", "Title").kind(kind)
        );
    }
}

#[test]
fn progress_value() {
    let forms = [
        ProgressIndicatorOptions::linear("p", "Load"),
        ProgressIndicatorOptions::circular("p", "Load"),
        ProgressIndicatorOptions::linear("p", "Load").shape(ProgressShape::Wavy),
        ProgressIndicatorOptions::circular("p", "Load").shape(ProgressShape::Wavy),
    ];
    for form in forms {
        let (set, value) = signal(0.0_f32);
        let live = progress_indicator::<Reactive>(form.clone().live_value(value)).unwrap();
        // A later value is clamped. One that is not finite counts as 0.
        for (given, shown) in [
            (0.0, 0.0),
            (0.42, 0.42),
            (1.0, 1.0),
            (7.0, 1.0),
            (-1.0, 0.0),
            (f32::NAN, 0.0),
        ] {
            set(given);
            same(&live, progress_indicator(form.clone().value(shown)));
        }
        first_html(
            progress_indicator(form.clone().live_value(Live::fixed(0.42))),
            progress_indicator(form.clone().value(0.42)),
        );
        // The first value has the rule of the fixed option.
        let wrong = form.live_value(Live::fixed(1.5));
        assert!(progress_indicator::<Plain>(wrong).is_none());
    }
}

// ---------------------------------------------------------------------------
// Escaping
// ---------------------------------------------------------------------------

#[test]
fn live_text_is_escaped_once() {
    let raw = r#"<img src=x onerror="a()"> & 'b' &amp;"#;
    let escaped = "&lt;img src=x onerror=&quot;a()&quot;&gt; &amp; &#39;b&#39; &amp;amp;";
    for lines in [TextFieldLines::SingleLine, TextFieldLines::Grow] {
        let options = || {
            field::<Plain>(lines)
                .live_value(Live::fixed(raw.to_owned()))
                .live_error(Live::fixed(text(raw)))
        };
        let node = text_field(options()).unwrap();
        assert_eq!(validate_tree(&node), Ok(()));
        let html = render_node(&node);
        assert_eq!(html.matches(escaped).count(), 2, "{html}");
        assert!(!html.contains("<img"));
    }
    // The binding itself holds the raw text.
    let (say, value) = signal(String::new());
    let (fail, error) = signal(None);
    let live = text_field(
        field::<Reactive>(TextFieldLines::SingleLine)
            .live_value(value)
            .live_error(error),
    )
    .unwrap();
    say(raw.to_owned());
    fail(text(raw));
    let html = render_node(&now(&live));
    assert_eq!(html.matches(escaped).count(), 2, "{html}");
    let raw_value = bindings(&live)
        .into_iter()
        .any(|(_, binding)| matches!(binding, ElementBinding::Value(v) if v.get() == raw));
    assert!(raw_value);
}

#[test]
fn validate_tree_reads_the_first_values() {
    let twice = || {
        text_field(field::<Plain>(TextFieldLines::SingleLine).live_error(Live::fixed(text("No"))))
            .unwrap()
    };
    let root = Element::new("div")
        .child(twice())
        .child(twice())
        .into_node();
    let errors = validate_tree(&root).unwrap_err();
    // The field and its support line.
    assert_eq!(errors.len(), 2, "{errors:?}");
}
