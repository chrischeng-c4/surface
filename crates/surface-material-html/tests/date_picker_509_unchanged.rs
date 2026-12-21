//! Issue 509, item 10: without `confirm` the three builders write the same
//! bytes as before. `tests/fixtures/date_picker_509_unchanged.html` was
//! written by the code before that option existed. Run with
//! `UPDATE_FIXTURES=1` only when the markup changes on purpose.

use surface_material_html::{
    date_picker, date_range_picker, docked_date_picker, render_node, CalendarDate,
    DatePickerOptions, DateRangePickerOptions, DockedDatePickerOptions, Node, Plain,
};

fn date(year: i32, month: u8, day: u8) -> CalendarDate {
    CalendarDate::new(year, month, day).expect("valid date")
}

fn markup() -> String {
    let nodes: [Option<Node<Plain>>; 5] = [
        date_picker(
            DatePickerOptions::new("m", "d", "Date")
                .value(date(2027, 3, 9))
                .min(date(2027, 3, 1))
                .max(date(2027, 4, 30))
                .today(date(2027, 3, 10))
                .required(true)
                .supporting_text("Help"),
        ),
        date_picker(
            DatePickerOptions::new("o", "d", "Date")
                .display_month(2027, 3)
                .open(true)
                .error("Wrong"),
        ),
        date_range_picker(
            DateRangePickerOptions::new("r", "from", "to", "Stay")
                .range(Some(date(2027, 3, 9)), Some(date(2027, 3, 12)))
                .open(true),
        ),
        date_range_picker(
            DateRangePickerOptions::new("x", "from", "to", "Stay")
                .display_month(2027, 3)
                .disabled(true),
        ),
        docked_date_picker(
            DockedDatePickerOptions::new("k", "d", "Date")
                .value(date(2027, 3, 9))
                .open(true),
        ),
    ];
    nodes
        .into_iter()
        .map(|node| format!("{}\n", render_node(&node.expect("valid picker"))))
        .collect()
}

#[test]
fn without_confirm_the_markup_is_the_same_byte_for_byte() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/date_picker_509_unchanged.html"
    );
    if std::env::var_os("UPDATE_FIXTURES").is_some() {
        std::fs::write(path, markup()).expect("write the fixture");
    }
    let file = std::fs::read_to_string(path).unwrap_or_default();
    assert_eq!(file, markup());
}
