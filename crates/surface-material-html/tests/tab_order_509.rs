//! Issue 509: the Tab order that the server writes for lists, menus, split
//! buttons, FAB menus, segmented buttons, button groups and search suggestions.
//!
//! `tests/fixtures/tab_order_509.html` is this output.
//! `scripts/elements-js-probe.mjs` presses Tab on it, with and without the
//! script. Set `UPDATE_FIXTURES=1` to write the file again.

use surface_material_html::*;
use surface_material_tokens::MaterialSymbol;

fn submit() -> ButtonAction<Plain> {
    ButtonAction::Submit(SubmitAction::new())
}

fn href(to: &str) -> Href {
    Href::new(to).expect("a safe href")
}

fn link_row<'a>(id: &'a str, headline: &'a str) -> ListItem<'a, Plain> {
    ListItem::new(id, headline).action(ListItemAction::Link(href("#x")))
}

fn actions_list() -> Node<Plain> {
    let more = Element::new("button")
        .attr("type", "button")
        .attr("id", "la-more")
        .text("More")
        .into_node();
    list(
        ListOptions::new("la", "Actions")
            .item(link_row("la-1", "One").trailing(vec![more]))
            .item(link_row("la-off", "Off").disabled(true))
            .item(ListItem::new("la-2", "Two").action(ListItemAction::Submit(SubmitAction::new())))
            .item(
                ListItem::new("la-3", "Three")
                    .action(ListItemAction::Submit(SubmitAction::new()))
                    .disabled(true),
            )
            .item(link_row("la-4", "Four")),
    )
    .expect("a list")
}

fn options_list() -> Node<Plain> {
    list(
        ListOptions::new("ls", "Choices")
            .selection(ListSelection::Single)
            .item(ListItem::new("ls-1", "One"))
            .item(ListItem::new("ls-2", "Two").selected(true))
            .item(ListItem::new("ls-off", "Off").disabled(true))
            .item(link_row("ls-4", "Four")),
    )
    .expect("a list")
}

fn menu_items<'a>(prefix: &'static str) -> Vec<MenuItem<'a, Plain>> {
    let item = |label: &'a str, key: &'static str, action| {
        MenuItem::new(label, action).data("data-key", format!("{prefix}-{key}"))
    };
    let act = || MenuItemAction::Submit(SubmitAction::new());
    vec![
        item("Edit", "1", act()),
        item("Archive", "off", act()).disabled(true),
        item("Open", "2", MenuItemAction::Link(href("#x"))),
        item("Blocked", "offlink", MenuItemAction::Link(href("#x"))).disabled(true),
        item("Share", "3", act()),
    ]
}

fn trigger(id: &'static str) -> Vec<Node<Plain>> {
    vec![Element::new("button")
        .attr("type", "button")
        .attr("id", id)
        .text("Menu")
        .into_node()]
}

fn menu_of(open: bool) -> Node<Plain> {
    let mut options = MenuOptions::new("mn", trigger("mn-trigger")).open(open);
    for item in menu_items("mn") {
        options = options.item(item);
    }
    menu(options).expect("a menu")
}

fn split_button_of(open: bool) -> Node<Plain> {
    let mut options = SplitButtonOptions::new("sp", "Save", submit()).open(open);
    for item in menu_items("sp") {
        options = options.item(item);
    }
    split_button(options).expect("a split button")
}

fn fab_menu_of(open: bool) -> Node<Plain> {
    let entry = |label: &'static str, key: &'static str, action| {
        FabMenuItem::new(label, MaterialSymbol::Add, action).data("data-key", key)
    };
    fab_menu(
        FabMenuOptions::new("fm", "Create", MaterialSymbol::Add)
            .open(open)
            .entry(entry("Document", "fm-1", submit()))
            .entry(entry("Folder", "fm-off", submit()).disabled(true))
            .entry(entry("Link", "fm-2", ButtonAction::Link(href("#x"))))
            .entry(entry("Upload", "fm-3", submit())),
    )
    .expect("a FAB menu")
}

fn segmented(id: &'static str, selection: SegmentedSelection) -> Node<Plain> {
    let ids: [&'static str; 4] = match id {
        "sg" => ["sg-1", "sg-2", "sg-off", "sg-4"],
        _ => ["sm-1", "sm-2", "sm-off", "sm-4"],
    };
    let item = |id, label| SegmentItem::new(id, label, SegmentAction::Submit(SubmitAction::new()));
    segmented_button(
        SegmentedButtonOptions::new(id, "Mode")
            .selection(selection)
            .segment(item(ids[0], "A"))
            .segment(item(ids[1], "B").selected(true))
            .segment(item(ids[2], "C").disabled(true))
            .segment(item(ids[3], "D")),
    )
    .expect("a segmented button")
}

fn group() -> Node<Plain> {
    button_group(
        ButtonGroupOptions::new("bg", "Align")
            .selection(ButtonGroupSelection::Single)
            .item(ButtonGroupItem::new("bg-1", "Left", submit()))
            .item(ButtonGroupItem::new("bg-off", "Off", submit()).disabled(true))
            .item(ButtonGroupItem::new("bg-2", "Center", submit()).selected(true))
            .item(ButtonGroupItem::new(
                "bg-3",
                "Right",
                ButtonAction::Link(href("#x")),
            ))
            .item(
                ButtonGroupItem::new("bg-offlink", "No", ButtonAction::Link(href("#x")))
                    .disabled(true),
            ),
    )
    .expect("a button group")
}

struct Commands;

impl Host for Commands {
    type Slot = ();
    type Handler = &'static str;
}

fn search_of<H: Host>(disabled: bool) -> Node<H> {
    search(
        SearchOptions::new("se", "q", "Search")
            .kind(SearchKind::View)
            .open(true)
            .disabled(disabled)
            .suggestion(SearchSuggestion::new(
                "se-1",
                "Link",
                SearchSuggestionAction::Link(href("#x")),
            ))
            .suggestion(SearchSuggestion::new(
                "se-2",
                "Submit",
                SearchSuggestionAction::Submit(SubmitAction::new()),
            )),
    )
    .expect("a search")
}

/// Name and markup of each family.
fn families() -> Vec<(&'static str, Node<Plain>)> {
    vec![
        ("list-actions", actions_list()),
        ("list-options", options_list()),
        ("menu", menu_of(true)),
        ("menu-closed", menu_of(false)),
        ("split-button", split_button_of(true)),
        ("split-button-closed", split_button_of(false)),
        ("fab-menu", fab_menu_of(true)),
        ("fab-menu-closed", fab_menu_of(false)),
        (
            "segmented-single",
            segmented("sg", SegmentedSelection::Single),
        ),
        (
            "segmented-multi",
            segmented("sm", SegmentedSelection::Multiple),
        ),
        ("button-group", group()),
        ("search", search_of(false)),
    ]
}

/// The opening tags of `html` that carry `class`.
fn tags<'a>(html: &'a str, class: &str) -> Vec<&'a str> {
    html.split('<')
        .map(|part| part.split('>').next().unwrap_or_default())
        .filter(|tag| {
            tag.split_once("class=\"")
                .and_then(|(_, rest)| rest.split_once('"'))
                .is_some_and(|(names, _)| names.split(' ').any(|n| n == class))
        })
        .collect()
}

fn assert_no_tabindex(node: &Node<Plain>, class: &str, count: usize) {
    let html = render_node(node);
    let found = tags(&html, class);
    assert_eq!(found.len(), count, "{html}");
    for tag in found {
        assert!(!tag.contains("tabindex"), "<{tag}>");
    }
}

#[test]
fn list_row_actions_have_no_tabindex() {
    assert_no_tabindex(&actions_list(), "sm-list__action", 5);
}

#[test]
fn enabled_options_without_an_action_are_tab_stops() {
    let html = render_node(&options_list());
    let rows = tags(&html, "sm-list__item");
    assert_eq!(rows.len(), 4, "{html}");
    assert!(rows[0].contains("tabindex=\"0\""), "{}", rows[0]);
    assert!(rows[1].contains("tabindex=\"0\""), "{}", rows[1]);
    // A disabled row and a row with its own action stay as they were.
    assert!(rows[2].contains("tabindex=\"-1\""), "{}", rows[2]);
    assert!(!rows[3].contains("tabindex"), "{}", rows[3]);
    assert_no_tabindex(&options_list(), "sm-list__action", 1);
}

#[test]
fn menu_items_have_no_tabindex() {
    assert_no_tabindex(&menu_of(true), "sm-menu__item", 5);
    assert_no_tabindex(&split_button_of(true), "sm-menu__item", 5);
}

#[test]
fn fab_menu_entries_have_no_tabindex() {
    assert_no_tabindex(&fab_menu_of(true), "sm-fab-menu__action", 4);
}

#[test]
fn segments_and_group_items_have_no_tabindex() {
    assert_no_tabindex(
        &segmented("sg", SegmentedSelection::Single),
        "sm-segmented__item",
        4,
    );
    assert_no_tabindex(
        &segmented("sm", SegmentedSelection::Multiple),
        "sm-segmented__item",
        4,
    );
    assert_no_tabindex(&group(), "sm-button-group__item", 5);
}

#[test]
fn search_suggestions_have_no_tabindex() {
    let html = render_node(&search_of::<Plain>(false));
    for class in ["sm-search__option-link", "sm-search__option-action"] {
        let found = tags(&html, class);
        assert_eq!(found.len(), 1, "{html}");
        assert!(!found[0].contains("tabindex"), "<{}>", found[0]);
    }
    let command = search(
        SearchOptions::<Commands>::new("sc", "q", "Search")
            .open(true)
            .suggestion(SearchSuggestion::new(
                "sc-1",
                "Run",
                SearchSuggestionAction::Command("run"),
            )),
    )
    .expect("a search");
    assert!(!format!("{command:?}").contains("tabindex"));
}

#[test]
fn suggestions_of_a_disabled_search_take_no_tab_stop() {
    let html = render_node(&search_of::<Plain>(true));
    for class in ["sm-search__option-link", "sm-search__option-action"] {
        assert!(tags(&html, class)[0].contains("tabindex=\"-1\""), "{html}");
    }
}

#[test]
fn the_probe_fixture_is_the_builder_output() {
    let mut html = String::new();
    for (name, node) in families() {
        validate_tree(&node).expect("a valid tree");
        html.push_str(&format!(
            "<section data-family=\"{name}\">{}</section>\n",
            render_node(&node)
        ));
    }
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/tab_order_509.html"
    );
    if std::env::var_os("UPDATE_FIXTURES").is_some() {
        std::fs::write(path, &html).expect("the fixture is written");
    }
    let saved = std::fs::read_to_string(path).unwrap_or_default();
    assert_eq!(saved, html, "run the test with UPDATE_FIXTURES=1");
}
