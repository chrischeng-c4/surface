//! Issue 549: the markup of the elements whose inner part an application may
//! replace. `tests/fixtures/replaced_container_549.html` is this output, and
//! `scripts/lib/replaced-container.mjs` replaces the parts in a browser. The
//! lists, menus and button groups come from `tab_order_509.html`. Set
//! `UPDATE_FIXTURES=1` to write the file again.

use surface_material_html::*;
use surface_material_tokens::MaterialSymbol;

fn submit() -> SubmitAction {
    SubmitAction::new()
}

fn href(to: &str) -> Href {
    Href::new(to).expect("a safe href")
}

fn push(id: &'static str, label: &'static str) -> Vec<Node<Plain>> {
    vec![button(ButtonOptions::new(
        id,
        label,
        ButtonAction::Submit(submit()),
    ))
    .expect("a button")]
}

fn text(content: &'static str) -> Vec<Node<Plain>> {
    vec![Node::text(content)]
}

fn field(id: &'static str) -> Vec<Node<Plain>> {
    vec![Element::new("input")
        .attr("id", id)
        .attr("aria-label", id)
        .into_node()]
}

fn check(id: &'static str) -> Vec<Node<Plain>> {
    vec![Element::new("input")
        .attr("type", "checkbox")
        .attr("id", id)
        .attr("aria-label", id)
        .into_node()]
}

fn destination(id: &'static str, label: &'static str) -> NavDestination<'static> {
    NavDestination::new(id, label, href("#x"), MaterialSymbol::Home)
}

/// Name and markup of each element.
fn cases() -> Vec<(&'static str, Option<Node<Plain>>)> {
    vec![
        ("button", push("bt", "Save").pop()),
        (
            "icon-button",
            icon_button(IconButtonOptions::new(
                "ib",
                "Add",
                MaterialSymbol::Add,
                ButtonAction::Submit(submit()),
            )),
        ),
        (
            "card",
            card(
                CardOptions::new("cd").press(CardButtonAction::Submit(submit())),
                CardContent::new().title("Card"),
            ),
        ),
        (
            "text-field",
            text_field(TextFieldOptions::new("tf", "tf", "Name").counter(20)),
        ),
        (
            "checkbox",
            checkbox(CheckboxOptions::new("cb", "cb", "All").indeterminate(true)),
        ),
        (
            "slider",
            slider(
                SliderOptions::new("sl", "sl", "Volume")
                    .value(40.0)
                    .value_format("{value} percent"),
            ),
        ),
        (
            "tabs",
            tabs(
                TabsOptions::new("tb", "Parts")
                    .tab(TabItem::new("tb-1", "One", text("First")))
                    .tab(TabItem::new("tb-2", "Two", text("Second")))
                    .tab(TabItem::new("tb-off", "Off", text("None")).disabled(true))
                    .tab(TabItem::new("tb-4", "Four", text("Fourth"))),
            ),
        ),
        (
            "toolbar",
            toolbar(
                ToolbarOptions::new("tl", "Tools")
                    .item(push("tl-1", "Cut"))
                    .item(push("tl-2", "Copy"))
                    .item(push("tl-3", "Paste")),
            ),
        ),
        (
            "carousel",
            carousel(
                CarouselOptions::new("cr", "Pictures")
                    .show_controls(true)
                    .item(CarouselItem::new("cr-1", "One", text("1")))
                    .item(CarouselItem::new("cr-2", "Two", text("2")))
                    .item(CarouselItem::new("cr-3", "Three", text("3"))),
            ),
        ),
        (
            "table",
            table(
                TableOptions::new("ta", "People")
                    .selectable(true)
                    .select_all(check("ta-all"))
                    .column(TableColumn::new("name", "Name"))
                    .row(TableRow::new("ta-1", [text("Ann")]).selection(check("ta-c1")))
                    .row(TableRow::new("ta-2", [text("Bob")]).selection(check("ta-c2"))),
            ),
        ),
        (
            "table-grid",
            table(
                TableOptions::new("tg", "People")
                    .grid(true)
                    .selectable(true)
                    .select_all(check("tg-all"))
                    .column(TableColumn::new("name", "Name"))
                    .row(TableRow::new("tg-1", [text("Ann")]).selection(check("tg-c1")))
                    .row(TableRow::new("tg-2", [text("Bob")]).selection(check("tg-c2"))),
            ),
        ),
        (
            "tooltip",
            tooltip(TooltipOptions::new("tt", push("tt-b", "Copy"), "Copy link")),
        ),
        (
            "dialog",
            dialog(
                DialogOptions::new("dg", "Rename")
                    .body(field("dg-name"))
                    .action(push("dg-ok", "OK")),
            ),
        ),
        (
            "sheet",
            bottom_sheet(
                BottomSheetOptions::new("sh", "Filter")
                    .body(field("sh-name"))
                    .action(push("sh-ok", "Apply")),
            ),
        ),
        (
            "sheet-standard",
            side_sheet(SideSheetOptions::standard("st", "Details").body(field("st-name"))),
        ),
        (
            "drawer",
            nav_drawer(
                NavDrawerOptions::modal("dr", "Main").section(NavDrawerSection::new([
                    destination("dr-1", "Home"),
                    destination("dr-2", "Files").active(true),
                ])),
            ),
        ),
        (
            "snackbar",
            snackbar(
                SnackbarOptions::new("sb", "Saved.")
                    .dismissible(true)
                    .timeout_ms(400),
            ),
        ),
    ]
}

#[test]
fn the_probe_fixture_is_the_builder_output() {
    let mut html = String::new();
    for (name, node) in cases() {
        let node = node.unwrap_or_else(|| panic!("{name} is rejected"));
        validate_tree(&node).expect("a valid tree");
        html.push_str(&format!(
            "<section data-case=\"{name}\">{}</section>\n",
            render_node(&node)
        ));
    }
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/replaced_container_549.html"
    );
    if std::env::var_os("UPDATE_FIXTURES").is_some() {
        std::fs::write(path, &html).expect("the fixture is written");
    }
    let saved = std::fs::read_to_string(path).unwrap_or_default();
    assert_eq!(saved, html, "run the test with UPDATE_FIXTURES=1");
}
