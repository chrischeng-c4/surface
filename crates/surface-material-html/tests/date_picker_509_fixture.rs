//! The markup of the date picker cases of `scripts/elements-js-probe.mjs`.
//! `scripts/lib/date-picker.mjs` reads `tests/fixtures/date_picker_509.html`;
//! this test keeps the file equal to the builders. Run it with
//! `UPDATE_FIXTURES=1` to write the file again.

use surface_material_html::{
    date_picker, date_range_picker, docked_date_picker, render_node, CalendarDate,
    DatePickerOptions, DateRangePickerOptions, DockedDatePickerOptions, Node, Plain,
};

fn date(year: i32, month: u8, day: u8) -> CalendarDate {
    CalendarDate::new(year, month, day).expect("valid date")
}

fn fixture() -> String {
    // A server date that is not the date of the browser in the probe.
    let server = date(2026, 3, 10);
    let modal = |id: &'static str| DatePickerOptions::<Plain>::new(id, id, "Date").today(server);
    let cases: Vec<(&str, Option<Node<Plain>>)> = vec![
        ("follow", date_picker(modal("follow"))),
        ("open", date_picker(modal("open").open(true))),
        (
            "value",
            date_picker(modal("value").value(date(2027, 3, 20))),
        ),
        (
            "bounded",
            date_picker(
                modal("bounded")
                    .min(date(2027, 1, 10))
                    .max(date(2027, 1, 20)),
            ),
        ),
        (
            "empty",
            date_picker(modal("empty").min(date(2030, 6, 1)).max(date(2030, 6, 30))),
        ),
        ("past", date_picker(modal("past").max(date(2020, 3, 15)))),
        (
            "one-year",
            date_picker(
                modal("oneyear")
                    .value(date(2027, 5, 5))
                    .min(date(2027, 2, 10))
                    .max(date(2027, 11, 20)),
            ),
        ),
        (
            "leap",
            docked_date_picker(
                DockedDatePickerOptions::<Plain>::new("leap", "leap", "Date")
                    .value(date(2024, 2, 29))
                    .today(server),
            ),
        ),
        (
            "range",
            date_range_picker(
                DateRangePickerOptions::<Plain>::new("range", "from", "to", "Stay")
                    .min(date(2026, 12, 5))
                    .max(date(2027, 1, 20))
                    .display_month(2026, 12)
                    .today(server),
            ),
        ),
    ];
    cases
        .into_iter()
        .map(|(name, node)| {
            format!(
                "<section data-case=\"{name}\">{}</section>\n",
                render_node(&node.expect("valid picker"))
            )
        })
        .collect()
}

#[test]
fn the_probe_fixture_is_what_the_builders_write() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/date_picker_509.html"
    );
    if std::env::var_os("UPDATE_FIXTURES").is_some() {
        std::fs::write(path, fixture()).expect("write the fixture");
    }
    let file = std::fs::read_to_string(path).unwrap_or_default();
    assert_eq!(file, fixture(), "run with UPDATE_FIXTURES=1");
}
