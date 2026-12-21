//! Issue 509, item 9: today, the month with no value and the year selection
//! title, in the server HTML of the three date picker builders.

use surface_material_html::{
    date_picker, date_range_picker, docked_date_picker, render_node, CalendarDate,
    DatePickerOptions, DateRangePickerOptions, DockedDatePickerOptions, Node, Plain,
};

fn date(year: i32, month: u8, day: u8) -> CalendarDate {
    CalendarDate::new(year, month, day).expect("valid date")
}

fn html(node: Option<Node<Plain>>) -> String {
    render_node(&node.expect("valid picker"))
}

/// The start tag of the day button of `iso`.
fn day_tag<'a>(html: &'a str, iso: &str) -> &'a str {
    let at = html
        .find(&format!("data-sm-date=\"{iso}\""))
        .unwrap_or_else(|| panic!("no day {iso} in {html}"));
    let start = html[..at].rfind('<').expect("tag start");
    &html[start..at + html[at..].find('>').expect("tag end")]
}

fn modal() -> DatePickerOptions<'static, Plain> {
    DatePickerOptions::new("m", "d", "Date")
}

fn docked() -> DockedDatePickerOptions<'static, Plain> {
    DockedDatePickerOptions::new("k", "d", "Date")
}

fn range() -> DateRangePickerOptions<'static, Plain> {
    DateRangePickerOptions::new("r", "from", "to", "Stay")
}

/// The three builders with `today`.
fn with_today(today: CalendarDate) -> [String; 3] {
    [
        html(date_picker(modal().today(today))),
        html(docked_date_picker(docked().today(today))),
        html(date_range_picker(range().today(today))),
    ]
}

#[test]
fn today_is_marked_by_all_three_builders() {
    for html in with_today(date(2027, 3, 9)) {
        assert!(html.contains("data-sm-today=\"2027-03-09\""), "{html}");
        let tag = day_tag(&html, "2027-03-09");
        assert!(tag.contains("sm-date-picker__day--today"), "{tag}");
        assert!(tag.contains("aria-current=\"date\""), "{tag}");
        assert_eq!(html.matches("aria-current").count(), 1);
    }
}

#[test]
fn no_today_option_means_no_mark() {
    for html in [
        html(date_picker(modal().display_month(2027, 3))),
        html(docked_date_picker(docked().display_month(2027, 3))),
        html(date_range_picker(range().display_month(2027, 3))),
    ] {
        assert!(!html.contains("data-sm-today"), "{html}");
        assert!(!html.contains("aria-current"), "{html}");
        assert!(!html.contains("__day--today"), "{html}");
    }
}

#[test]
fn a_selected_day_that_is_today_has_both_marks() {
    let html = html(date_picker(
        modal().value(date(2027, 3, 9)).today(date(2027, 3, 9)),
    ));
    let tag = day_tag(&html, "2027-03-09");
    assert!(tag.contains("sm-date-picker__day--selected"), "{tag}");
    assert!(tag.contains("sm-date-picker__day--today"), "{tag}");
}

#[test]
fn a_month_with_no_value_is_the_month_of_today() {
    for html in with_today(date(2031, 7, 4)) {
        assert!(html.contains(">July 2031<"), "{html}");
        assert!(html.contains("data-sm-follows-today"), "{html}");
    }
}

#[test]
fn a_value_or_display_month_wins_over_today() {
    let today = date(2031, 7, 4);
    for html in [
        html(date_picker(modal().value(date(2027, 3, 9)).today(today))),
        html(docked_date_picker(
            docked().display_month(2027, 3).today(today),
        )),
        html(date_range_picker(
            range().range(None, Some(date(2027, 3, 9))).today(today),
        )),
    ] {
        assert!(html.contains(">March 2027<"), "{html}");
        assert!(!html.contains("data-sm-follows-today"), "{html}");
    }
}

#[test]
fn a_month_of_today_outside_the_bounds_gives_the_nearest_month_inside() {
    let today = date(2027, 3, 9);
    // `min` after the month of today, then `max` before it.
    for (min, max, title, stop) in [
        (
            date(2030, 6, 12),
            date(2030, 8, 1),
            "June 2030",
            "2030-06-12",
        ),
        (
            date(2020, 1, 1),
            date(2020, 3, 15),
            "March 2020",
            "2020-03-01",
        ),
    ] {
        for html in [
            html(date_picker(modal().today(today).min(min).max(max))),
            html(docked_date_picker(docked().today(today).min(min).max(max))),
            html(date_range_picker(range().today(today).min(min).max(max))),
        ] {
            assert!(html.contains(&format!(">{title}<")), "{html}");
            assert!(html.contains("data-sm-follows-today"), "{html}");
            assert!(day_tag(&html, stop).contains("tabindex=\"0\""), "{html}");
        }
    }
    // A value and `display_month` stay, also outside the bounds.
    let html = html(date_picker(
        modal()
            .today(today)
            .min(date(2030, 6, 12))
            .display_month(2027, 3),
    ));
    assert!(html.contains(">March 2027<"), "{html}");
}

#[test]
fn the_tab_stop_is_the_selected_day_then_today_then_the_first_enabled() {
    let stop = |options: DatePickerOptions<'static, Plain>, iso: &str| {
        let html = html(date_picker(options));
        assert!(
            day_tag(&html, iso).contains("tabindex=\"0\""),
            "{iso}: {html}"
        );
        assert_eq!(html.matches("tabindex=\"0\"").count(), 1);
    };
    let today = date(2027, 3, 9);
    stop(modal().value(date(2027, 3, 20)).today(today), "2027-03-20");
    stop(modal().today(today), "2027-03-09");
    // Today is disabled: the first enabled day.
    stop(modal().today(today).min(date(2027, 3, 12)), "2027-03-12");
    // The selected day is in another month.
    stop(
        modal()
            .value(date(2027, 4, 1))
            .display_month(2027, 3)
            .today(today),
        "2027-03-09",
    );
}

#[test]
fn a_disabled_today_keeps_its_mark() {
    let html = html(date_picker(
        modal().today(date(2027, 3, 9)).min(date(2027, 3, 12)),
    ));
    let tag = day_tag(&html, "2027-03-09");
    assert!(tag.contains("aria-current=\"date\""), "{tag}");
    assert!(tag.contains("disabled"), "{tag}");
}

#[test]
fn the_month_title_is_a_button_with_a_live_text() {
    for html in with_today(date(2027, 3, 9)) {
        assert!(
            html.contains(
                "<div class=\"sm-date-picker__heading\" aria-live=\"polite\">\
                 <button type=\"button\" class=\"sm-date-picker__title\" aria-expanded=\"false\" data-sm-date-years"
            ),
            "{html}"
        );
        assert!(
            html.contains("class=\"sm-date-picker__month-label\""),
            "{html}"
        );
        assert!(html.contains("class=\"sm-date-picker__body\""), "{html}");
        assert!(!html.contains("style="), "{html}");
    }
}
