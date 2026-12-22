//! Issue 542: a button of a plain server page that does not send a form.
//! `scripts/lib/script-action.mjs` presses each button of the fixture inside a
//! form. Run with `UPDATE_FIXTURES=1` only when the markup changes on purpose.

use surface_material_html::{
    button, button_group, extended_fab, fab, fab_menu, icon_button, menu, render_node,
    segmented_button, split_button, validate_tree, ButtonAction, ButtonGroupItem,
    ButtonGroupOptions, ButtonOptions, ExtendedFabOptions, FabMenuItem, FabMenuOptions, FabOptions,
    IconButtonOptions, MenuEntry, MenuItem, MenuItemAction, MenuOptions, Node, Plain,
    SegmentAction, SegmentItem, SegmentedButtonOptions, SplitButtonOptions, SubmitAction,
};
use surface_material_tokens::MaterialSymbol;

const ICON: MaterialSymbol = MaterialSymbol::Edit;

/// One of each builder, each button with the action that `action` makes.
fn components(
    action: impl Fn() -> ButtonAction<Plain>,
    segment: impl Fn() -> SegmentAction<Plain>,
    entry: impl Fn() -> MenuItemAction<Plain>,
) -> Vec<(&'static str, Node<Plain>)> {
    let trigger = button(ButtonOptions::new("m-trigger", "More", action())).expect("trigger");
    let menu_options = MenuOptions::new("m", vec![trigger]).label("More");
    let item = || MenuEntry::Item(MenuItem::new("Copy", entry()));
    vec![
        ("button", button(ButtonOptions::new("b", "Copy", action()))),
        (
            "icon-button",
            icon_button(IconButtonOptions::new("i", "Copy", ICON, action())),
        ),
        ("fab", fab(FabOptions::new("f", "Copy", ICON, action()))),
        (
            "extended-fab",
            extended_fab(ExtendedFabOptions::new("e", "Copy", action())),
        ),
        (
            "fab-menu",
            fab_menu(
                FabMenuOptions::new("fm", "New", ICON).entry(FabMenuItem::new(
                    "Copy",
                    ICON,
                    action(),
                )),
            ),
        ),
        (
            "split-button",
            split_button(SplitButtonOptions::new("s", "Copy", action()).entries([item()])),
        ),
        (
            "button-group",
            button_group(
                ButtonGroupOptions::new("g", "Edit")
                    .item(ButtonGroupItem::new("g-a", "Copy", action()))
                    .item(ButtonGroupItem::new("g-b", "Cut", action())),
            ),
        ),
        (
            "segmented",
            segmented_button(
                SegmentedButtonOptions::new("sg", "View")
                    .segment(SegmentItem::new("sg-a", "Day", segment()).selected(true))
                    .segment(SegmentItem::new("sg-b", "Week", segment())),
            ),
        ),
        ("menu", menu(menu_options.entries([item()]))),
    ]
    .into_iter()
    .map(|(name, node)| (name, node.unwrap_or_else(|| panic!("a valid {name}"))))
    .collect()
}

fn script() -> Vec<(&'static str, Node<Plain>)> {
    components(
        || ButtonAction::Script,
        || SegmentAction::Script,
        || MenuItemAction::Script,
    )
}

#[test]
fn a_script_action_writes_a_button_that_sends_no_form() {
    for (name, node) in script() {
        validate_tree(&node).unwrap_or_else(|errors| panic!("{name}: {errors:?}"));
        let html = render_node(&node);
        assert!(!html.contains("type=\"submit\""), "{name}: {html}");
        assert_eq!(
            html.matches("<button ").count(),
            html.matches("type=\"button\"").count(),
            "{name}: {html}"
        );
        for absent in ["<a ", " href=", " name=", " value=", " onclick="] {
            assert!(!html.contains(absent), "{name}: {absent} in {html}");
        }
    }
}

#[test]
fn it_is_the_markup_of_submit_with_another_type() {
    let submit = components(
        || ButtonAction::Submit(SubmitAction::new()),
        || SegmentAction::Submit(SubmitAction::new()),
        || MenuItemAction::Submit(SubmitAction::new()),
    );
    for ((name, submit), (_, script)) in submit.into_iter().zip(script()) {
        assert_eq!(
            render_node(&submit).replace("type=\"submit\"", "type=\"button\""),
            render_node(&script),
            "{name}"
        );
    }
}

#[test]
fn a_script_button_can_be_a_toggle_and_disabled() {
    let options = ButtonOptions::<Plain>::new("b", "Pin", ButtonAction::Script)
        .checked(true)
        .disabled(true)
        .data("data-sm-dialog-open", "d");
    let html = render_node(&button(options).expect("valid button"));
    for part in [
        "type=\"button\"",
        "aria-pressed=\"true\"",
        " disabled",
        "data-sm-dialog-open=\"d\"",
    ] {
        assert!(html.contains(part), "no {part} in {html}");
    }
}

#[test]
fn the_browser_fixture_is_the_markup_of_the_builders() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/script_action_542.html"
    );
    let fixture: String = script()
        .iter()
        .map(|(name, node)| {
            format!(
                "<section data-case=\"{name}\">{}</section>\n",
                render_node(node)
            )
        })
        .collect();
    if std::env::var_os("UPDATE_FIXTURES").is_some() {
        std::fs::write(path, &fixture).expect("write the fixture");
    }
    assert_eq!(std::fs::read_to_string(path).unwrap_or_default(), fixture);
}
