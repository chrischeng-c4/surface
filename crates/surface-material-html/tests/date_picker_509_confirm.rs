//! Issue 509, item 10: `confirm` on the modal and range builders, with OK,
//! Cancel and the input mode, in the server HTML.

use surface_material_html::{
    date_picker, date_range_picker, render_node, CalendarDate, DatePickerOptions,
    DateRangePickerOptions, Node, Plain,
};

fn date(year: i32, month: u8, day: u8) -> CalendarDate {
    CalendarDate::new(year, month, day).expect("valid date")
}

fn html(node: Option<Node<Plain>>) -> String {
    render_node(&node.expect("valid picker"))
}

/// The start tag that holds `marker`.
fn tag<'a>(html: &'a str, marker: &str) -> &'a str {
    let at = html
        .find(marker)
        .unwrap_or_else(|| panic!("no {marker} in {html}"));
    let start = html[..at].rfind('<').expect("tag start");
    &html[start..at + html[at..].find('>').expect("tag end")]
}

fn modal() -> DatePickerOptions<'static, Plain> {
    DatePickerOptions::new("m", "d", "Date").display_month(2027, 3)
}

fn range() -> DateRangePickerOptions<'static, Plain> {
    DateRangePickerOptions::new("r", "from", "to", "Stay").display_month(2027, 3)
}

fn ok_is_disabled(html: &str) -> bool {
    tag(html, "data-sm-date-confirm").contains(" disabled")
}

#[test]
fn confirm_false_is_the_default() {
    for (plain, off) in [
        (
            html(date_picker(modal())),
            html(date_picker(modal().confirm(false))),
        ),
        (
            html(date_range_picker(range())),
            html(date_range_picker(range().confirm(false))),
        ),
    ] {
        assert_eq!(plain, off);
        for part in [
            "data-sm-date-confirm",
            "data-sm-date-mode",
            "data-sm-date-field",
            ">Cancel<",
        ] {
            assert!(!plain.contains(part), "{part}");
        }
    }
}

#[test]
fn the_texts_change_nothing_without_confirm() {
    let texts = modal()
        .confirm_label("Ja")
        .cancel_label("Nein")
        .input_mode_label("a")
        .calendar_mode_label("b")
        .input_title("c")
        .empty_date_error("d")
        .incomplete_date_error("e")
        .min_date_error("f")
        .max_date_error("g");
    assert_eq!(html(date_picker(modal())), html(date_picker(texts)));
    assert_eq!(
        html(date_range_picker(range())),
        html(date_range_picker(range().end_before_start_error("h")))
    );
}

#[test]
fn the_footer_has_cancel_and_ok() {
    for html in [
        html(date_picker(modal().confirm(true).value(date(2027, 3, 9)))),
        html(date_range_picker(
            range()
                .confirm(true)
                .range(Some(date(2027, 3, 9)), Some(date(2027, 3, 12))),
        )),
    ] {
        let cancel = html.find(">Cancel</button>").expect("Cancel");
        let ok = html.find(">OK</button>").expect("OK");
        assert!(cancel < ok, "Cancel comes first");
        assert!(tag(&html, "data-sm-date-close").contains("type=\"button\""));
        assert!(tag(&html, "data-sm-date-confirm").contains("type=\"button\""));
        assert!(!html.contains(">Close<"), "{html}");
        assert!(!ok_is_disabled(&html), "{html}");
    }
}

#[test]
fn ok_is_disabled_until_the_dates_are_complete_and_allowed() {
    let single = |options| ok_is_disabled(&html(date_picker(options)));
    let pair = |start, end| {
        ok_is_disabled(&html(date_range_picker(
            range()
                .confirm(true)
                .min(date(2027, 3, 5))
                .max(date(2027, 3, 25))
                .range(start, end),
        )))
    };
    assert!(single(modal().confirm(true)));
    assert!(single(
        modal()
            .confirm(true)
            .value(date(2027, 3, 1))
            .min(date(2027, 3, 5))
    ));
    assert!(single(
        modal()
            .confirm(true)
            .value(date(2027, 3, 30))
            .max(date(2027, 3, 25))
    ));
    let (start, end) = (Some(date(2027, 3, 9)), Some(date(2027, 3, 12)));
    assert!(pair(None, None));
    assert!(pair(start, None));
    assert!(pair(None, end));
    assert!(pair(Some(date(2027, 3, 1)), end));
    assert!(pair(start, Some(date(2027, 3, 30))));
    assert!(!pair(start, end));
    assert!(!pair(start, start));
}

#[test]
fn a_year_over_9999_cannot_be_confirmed() {
    // A date field of a form and a server take four digits.
    let html = html(date_picker(modal().confirm(true).value(date(10000, 1, 1))));
    assert!(ok_is_disabled(&html), "{html}");
}

#[test]
fn the_labels_are_options() {
    let html = html(date_picker(
        modal()
            .confirm(true)
            .confirm_label("Ja & ok")
            .cancel_label("<Nein>")
            .input_mode_label("Text")
            .calendar_mode_label("Kalender")
            .input_title("Datum eingeben")
            .empty_date_error("leer")
            .incomplete_date_error("halb")
            .min_date_error("ab {date}")
            .max_date_error("bis {date}"),
    ));
    assert!(html.contains(">Ja &amp; ok</button>"), "{html}");
    assert!(html.contains(">&lt;Nein&gt;</button>"), "{html}");
    let mode = tag(&html, "data-sm-date-mode=");
    assert!(mode.contains("aria-label=\"Text\""), "{mode}");
    assert!(mode.contains("data-sm-label-input=\"Text\""), "{mode}");
    assert!(
        mode.contains("data-sm-label-calendar=\"Kalender\""),
        "{mode}"
    );
    assert!(html.contains(">Datum eingeben</span>"), "{html}");
    let fields = tag(&html, "data-sm-error-empty");
    for text in ["leer", "halb", "ab {date}", "bis {date}"] {
        assert!(fields.contains(&format!("=\"{text}\"")), "{fields}");
    }
}

#[test]
fn the_default_texts_and_a_blank_one() {
    let single = html(date_picker(modal().confirm(true).confirm_label(" ")));
    let pair = html(date_range_picker(range().confirm(true)));
    assert!(
        single.contains(">OK</button>"),
        "a blank label is the default"
    );
    let mode = tag(&single, "data-sm-date-mode=");
    assert!(mode.contains("aria-label=\"Switch to text input\""));
    assert!(mode.contains("data-sm-label-calendar=\"Switch to calendar\""));
    assert!(single.contains(">Enter date</span>"), "{single}");
    assert!(pair.contains(">Enter dates</span>"), "{pair}");
    let fields = tag(&pair, "data-sm-error-empty");
    for text in [
        "Enter a date",
        "Enter a complete date",
        "Choose a date from {date}.",
        "Choose a date up to {date}.",
        "Choose an end date on or after the start date.",
    ] {
        assert!(fields.contains(text), "{fields}");
    }
    assert!(!single.contains("data-sm-error-order"), "{single}");
}

#[test]
fn the_fields_have_no_name_no_form_and_are_hidden() {
    let single = html(date_picker(
        modal()
            .confirm(true)
            .value(date(2027, 3, 9))
            .min(date(2027, 3, 1))
            .max(date(2027, 3, 30))
            .required(true),
    ));
    assert!(tag(&single, "class=\"sm-date-picker__fields\"").contains(" hidden"));
    let field = tag(&single, "data-sm-date-field=\"date\"");
    for part in [
        "type=\"date\"",
        "form=\"\"",
        "value=\"2027-03-09\"",
        "min=\"2027-03-01\"",
        "max=\"2027-03-30\"",
        "id=\"m-field\"",
    ] {
        assert!(field.contains(part), "{part}: {field}");
    }
    assert!(!field.contains(" name="), "{field}");
    assert!(!field.contains("required"), "{field}");
    assert!(single.contains("for=\"m-field\">Date</label>"), "{single}");
    assert!(single.contains("id=\"m-field-error\""), "{single}");
    // The native input stays the one with the name.
    assert_eq!(single.matches(" name=").count(), 1);

    let pair = html(date_range_picker(range().confirm(true)));
    assert!(tag(&pair, "data-sm-date-field=\"start\"").contains("id=\"r-field-start\""));
    assert!(tag(&pair, "data-sm-date-field=\"end\"").contains("id=\"r-field-end\""));
    assert!(pair.contains("for=\"r-field-start\">Stay start</label>"));
    assert!(pair.contains("for=\"r-field-end\">Stay end</label>"));
    assert_eq!(pair.matches(" name=").count(), 2);
}

#[test]
fn no_inline_style_and_no_fixed_close_text() {
    for html in [
        html(date_picker(modal().confirm(true))),
        html(date_range_picker(range().confirm(true))),
    ] {
        assert!(!html.contains("style="), "{html}");
    }
}

/// The pickers of `scripts/lib/date-picker-confirm.mjs`.
fn fixture() -> String {
    let server = date(2026, 3, 10);
    let single = |id: &'static str| {
        DatePickerOptions::<Plain>::new(id, id, "Date")
            .today(server)
            .confirm(true)
    };
    let pair = |id: &'static str, from: &'static str, to: &'static str| {
        DateRangePickerOptions::<Plain>::new(id, from, to, "Stay")
            .today(server)
            .confirm(true)
    };
    let value = date(2027, 3, 20);
    let cases: Vec<(&str, Option<Node<Plain>>)> = vec![
        (
            "plain",
            date_picker(
                DatePickerOptions::<Plain>::new("plain", "plain", "Date")
                    .today(server)
                    .value(value),
            ),
        ),
        (
            "ok",
            date_picker(
                single("ok")
                    .value(value)
                    .min(date(2027, 3, 5))
                    .max(date(2027, 4, 25)),
            ),
        ),
        ("none", date_picker(single("none").display_month(2027, 3))),
        (
            "pair",
            date_range_picker(
                pair("pair", "from", "to")
                    .range(Some(date(2027, 3, 18)), Some(date(2027, 3, 24)))
                    .min(date(2027, 2, 1))
                    .max(date(2027, 5, 31)),
            ),
        ),
        (
            "blank",
            date_range_picker(pair("blank", "a", "b").display_month(2026, 12)),
        ),
        (
            "open",
            date_picker(single("served").value(value).open(true)),
        ),
        ("sept", date_picker(single("sept").value(date(2027, 9, 15)))),
        (
            "plainpair",
            date_range_picker(
                DateRangePickerOptions::<Plain>::new("plainpair", "in", "out", "Stay")
                    .today(server)
                    .range(Some(date(2027, 9, 18)), Some(date(2027, 9, 24))),
            ),
        ),
        (
            "german",
            date_picker(
                single("german")
                    .value(value)
                    .max(date(2027, 3, 25))
                    .confirm_label("Fertig")
                    .cancel_label("Abbrechen")
                    .input_mode_label("Tippen")
                    .calendar_mode_label("Kalender")
                    .input_title("Datum eingeben")
                    .max_date_error("Bis {date}"),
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
        "/tests/fixtures/date_picker_509_confirm.html"
    );
    if std::env::var_os("UPDATE_FIXTURES").is_some() {
        std::fs::write(path, fixture()).expect("write the fixture");
    }
    let file = std::fs::read_to_string(path).unwrap_or_default();
    assert_eq!(file, fixture(), "run with UPDATE_FIXTURES=1");
}
