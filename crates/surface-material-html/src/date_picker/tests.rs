//! The clock: the month of a picker with no value, `display_month` or `today`.
//! These set the clock, so no result depends on the day of the machine.

use super::*;
use crate::{render_node, Plain};

fn month_at(seconds: Option<u64>) -> String {
    set_test_clock(seconds);
    let picker = date_picker::<Plain>(DatePickerOptions::new("m", "d", "Date")).expect("picker");
    let html = render_node(&picker);
    let at = html.find("data-sm-month=").expect("month label");
    let text = &html[at + html[at..].find('>').expect("tag end") + 1..];
    text[..text.find('<').expect("text end")].to_owned()
}

#[test]
fn the_server_month_is_the_utc_month_of_the_clock() {
    // 1970-01-01, the last second of 2026, the first of 2027, and leap days.
    assert_eq!(month_at(Some(0)), "January 1970");
    assert_eq!(month_at(Some(1_798_761_599)), "December 2026");
    assert_eq!(month_at(Some(1_798_761_600)), "January 2027");
    assert_eq!(month_at(Some(951_782_400)), "February 2000");
    assert_eq!(month_at(Some(1_709_251_199)), "February 2024");
    assert_eq!(month_at(Some(4_107_542_399)), "February 2100");
    assert_eq!(month_at(Some(4_107_542_400)), "March 2100");
}

#[test]
fn without_a_clock_the_constant_month_stays() {
    assert_eq!(month_at(None), "December 2026");
}

#[test]
fn the_month_of_the_clock_and_the_constant_stay_inside_the_bounds() {
    let month = |seconds: Option<u64>, year: i32| {
        set_test_clock(seconds);
        let bound = CalendarDate::new(year, 5, 5).expect("valid date");
        let options = DatePickerOptions::new("m", "d", "Date")
            .min(bound)
            .max(bound);
        let picker = date_picker::<Plain>(options).expect("picker");
        render_node(&picker)
    };
    assert!(month(Some(0), 2030).contains(">May 2030<"));
    assert!(month(None, 2020).contains(">May 2020<"));
}

#[test]
fn a_clock_draws_no_mark_for_today() {
    set_test_clock(Some(0));
    let picker = date_picker::<Plain>(DatePickerOptions::new("m", "d", "Date")).expect("picker");
    let html = render_node(&picker);
    assert!(!html.contains("aria-current"), "{html}");
}
