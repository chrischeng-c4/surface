//! Issue 509, item 11: the row selection keys and the `grid` option of the HTML
//! table. `tests/fixtures/table_grid_509.html` is the output of `cases` here,
//! and `scripts/lib/table-grid.mjs` drives it with real keys in a browser. Set
//! `UPDATE_FIXTURES=1` to write the file again.

use surface_material_html::*;

type Cell = Vec<Node<Plain>>;

fn text(content: &'static str) -> Cell {
    vec![Node::text(content)]
}

fn input(kind: &'static str, id: &'static str) -> Element<Plain> {
    Element::new("input")
        .attr("type", kind)
        .attr("id", id)
        .attr("name", id)
        .attr("aria-label", id)
}

fn check(id: &'static str) -> Cell {
    vec![input("checkbox", id).into_node()]
}

fn off(id: &'static str) -> Cell {
    vec![input("checkbox", id).flag("disabled", true).into_node()]
}

fn button_node(id: &'static str) -> Node<Plain> {
    Element::new("button")
        .attr("type", "button")
        .attr("id", id)
        .text(id)
        .into_node()
}

fn act(id: &'static str) -> Cell {
    vec![button_node(id)]
}

fn link(id: &'static str) -> Cell {
    vec![Element::new("a")
        .attr("id", id)
        .attr("href", "#x")
        .text(id)
        .into_node()]
}

/// A default table: selection keys only. Row 2 has a disabled checkbox and row
/// 3 has none.
fn rows() -> Option<Node<Plain>> {
    table(
        TableOptions::new("rw", "Files")
            .selectable(true)
            .column(TableColumn::new("name", "Name"))
            .column(TableColumn::new("open", "Open"))
            .row(TableRow::new("rw-1", [text("One"), link("rw-l1")]).selection(check("rw-c1")))
            .row(TableRow::new("rw-2", [text("Two"), link("rw-l2")]).selection(off("rw-c2")))
            .row(TableRow::new("rw-3", [text("Three"), link("rw-l3")]))
            .row(TableRow::new("rw-4", [text("Four"), link("rw-l4")]).selection(check("rw-c4")))
            .row(TableRow::new("rw-5", [text("Five"), link("rw-l5")]).selection(check("rw-c5"))),
    )
}

/// A grid with each kind of cell.
fn grid() -> TableOptions<'static, Plain> {
    let note = |id| vec![input("text", id).attr("value", "abc").into_node()];
    let tools = |a, b| vec![button_node(a), button_node(b)];
    let row = |id, name, owner, act_id, note_id, a, b| {
        TableRow::new(
            id,
            [
                text(name),
                text(owner),
                act(act_id),
                note(note_id),
                tools(a, b),
            ],
        )
    };
    TableOptions::new("gr", "Projects")
        .grid(true)
        .selectable(true)
        .column(TableColumn::new("name", "Name"))
        .column(TableColumn::new("owner", "Owner").header_slot(act("gr-sort")))
        .column(TableColumn::new("act", "Action"))
        .column(TableColumn::new("note", "Note"))
        .column(TableColumn::new("tools", "Tools"))
        .row(
            row("gr-1", "Report", "Ana", "gr-a1", "gr-n1", "gr-x1", "gr-y1")
                .selection(check("gr-c1")),
        )
        .row(
            row("gr-2", "Budget", "Ben", "gr-a2", "gr-n2", "gr-x2", "gr-y2")
                .selection(off("gr-c2")),
        )
        .row(
            row("gr-3", "Plan", "Chen", "gr-a3", "gr-n3", "gr-x3", "gr-y3")
                .selection(check("gr-c3")),
        )
}

/// Text only, no selection column.
fn plain(id: &'static str) -> TableOptions<'static, Plain> {
    TableOptions::new(id, "Plain")
        .grid(true)
        .column(TableColumn::new("name", "Name"))
        .column(TableColumn::new("owner", "Owner"))
        .column(TableColumn::new("state", "State"))
}

fn plain_rows() -> Option<Node<Plain>> {
    table(
        plain("pl")
            .row(TableRow::new(
                "pl-1",
                [text("Report"), text("Ana"), text("Open")],
            ))
            .row(TableRow::new(
                "pl-2",
                [text("Budget"), text("Ben"), text("Closed")],
            ))
            .row(TableRow::new(
                "pl-3",
                [text("Plan"), text("Chen"), text("Open")],
            )),
    )
}

/// Controls that use the arrow keys themselves, and a menu button.
fn arrows() -> Option<Node<Plain>> {
    let select = vec![Element::new("select")
        .attr("id", "ar-s")
        .attr("aria-label", "ar-s")
        .child(Element::new("option").text("A").into_node())
        .child(Element::new("option").text("B").into_node())
        .into_node()];
    let popup = vec![Element::new("button")
        .attr("type", "button")
        .attr("id", "ar-m")
        .attr("aria-haspopup", "menu")
        .text("Menu")
        .into_node()];
    let radios = vec![input("radio", "ar-r").into_node()];
    table(
        TableOptions::new("ar", "Arrows")
            .grid(true)
            .column(TableColumn::new("s", "Select"))
            .column(TableColumn::new("m", "Menu"))
            .column(TableColumn::new("r", "Radio"))
            .row(TableRow::new("ar-1", [select, popup, radios])),
    )
}

/// The select-all control is disabled, so the stop is the next control.
fn disabled_first() -> Option<Node<Plain>> {
    table(
        TableOptions::new("df", "First")
            .grid(true)
            .select_all(off("df-all"))
            .column(TableColumn::new("name", "Name"))
            .row(TableRow::new("df-1", [text("One")]).selection(check("df-c1"))),
    )
}

/// Columns wider than the window, and enough rows to scroll down.
fn wide() -> Option<Node<Plain>> {
    const COLUMNS: [&str; 8] = ["a", "b", "c", "d", "e", "f", "g", "h"];
    const ROWS: [&str; 12] = [
        "w1", "w2", "w3", "w4", "w5", "w6", "w7", "w8", "w9", "w10", "w11", "w12",
    ];
    let mut options = TableOptions::new("wd", "Wide").grid(true);
    for id in COLUMNS {
        options = options.column(TableColumn::new(id, id));
    }
    for id in ROWS {
        options = options.row(TableRow::new(
            id,
            COLUMNS.map(|_| text("A long value here")),
        ));
    }
    table(options)
}

fn cases() -> Vec<(&'static str, Option<Node<Plain>>)> {
    vec![
        ("rows", rows()),
        ("grid", table(grid())),
        ("grid-plain", plain_rows()),
        ("grid-empty", table(plain("em").empty_text("Nothing here"))),
        (
            "grid-one",
            table(plain("on").row(TableRow::new(
                "on-1",
                [text("Report"), text("Ana"), text("Open")],
            ))),
        ),
        ("grid-arrows", arrows()),
        ("grid-disabled-first", disabled_first()),
        ("grid-wide", wide()),
    ]
}

fn render(node: Option<Node<Plain>>) -> String {
    render_node(&node.expect("a valid table"))
}

fn open_tag<'a>(html: &'a str, start: &str) -> &'a str {
    let from = html.find(start).expect("the tag");
    &html[from..from + html[from..].find('>').expect("the end of the tag")]
}

#[test]
fn a_table_is_not_a_grid_by_default() {
    let html = render(rows());
    assert!(!html.contains("data-sm-grid"), "{html}");
    assert!(open_tag(&html, "<div id=\"rw\"").contains(r#"tabindex="0""#));
}

#[test]
fn the_grid_option_marks_the_scroll_region_only() {
    let html = render(table(grid()));
    assert!(open_tag(&html, "<div id=\"gr\"").contains("data-sm-grid"));
    assert_eq!(html.matches("data-sm-grid").count(), 1);
}

#[test]
fn grid_false_writes_nothing() {
    let html = render(table(grid().grid(false)));
    assert!(!html.contains("data-sm-grid"));
}

/// Without the script the table is a native one.
#[test]
fn the_server_html_of_a_grid_is_a_native_table() {
    let html = render(table(grid()));
    assert!(!html.contains(r#"role="grid""#));
    assert!(!html.contains("aria-multiselectable"));
    assert!(!html.contains("tabindex=\"-1\""));
    assert!(open_tag(&html, "<div id=\"gr\"").contains(r#"tabindex="0""#));
    assert!(!html.contains("style="));
}

#[test]
fn the_browser_fixture_is_the_output_of_the_builder() {
    let html: String = cases()
        .into_iter()
        .map(|(name, node)| format!("<section data-case=\"{name}\">{}</section>\n", render(node)))
        .collect();
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/table_grid_509.html"
    );
    if std::env::var_os("UPDATE_FIXTURES").is_some() {
        std::fs::write(path, &html).expect("write the fixture");
    }
    let saved = std::fs::read_to_string(path).unwrap_or_default();
    assert_eq!(saved, html, "run the test with UPDATE_FIXTURES=1");
}
