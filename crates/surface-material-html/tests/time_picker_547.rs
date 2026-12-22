//! Issue 547: the markup that the script and the style sheet of the time picker
//! rely on. `scripts/lib/time-picker.mjs` runs the fixture in a browser. Run
//! with `UPDATE_FIXTURES=1` only when the markup changes on purpose.

use surface_material_html::{
    render_node, time_picker, Density, Plain, TimeClockFormat, TimePickerMode, TimePickerOptions,
};

fn html(options: TimePickerOptions<'_, Plain>) -> String {
    render_node(&time_picker(options).expect("valid picker"))
}

fn options(id: &'static str) -> TimePickerOptions<'static, Plain> {
    TimePickerOptions::new(id, id, "Start")
}

fn tag<'a>(html: &'a str, id: &str) -> &'a str {
    let at = html.find(&format!("id=\"{id}\"")).expect("the id");
    let start = html[..at].rfind('<').expect("a tag");
    &html[start..start + html[start..].find('>').expect("its end")]
}

fn fixture() -> String {
    [
        ("day", options("day").time(9, 30)),
        (
            "half",
            options("half").format(TimeClockFormat::Hour12).time(9, 30),
        ),
        ("empty", options("empty")),
        (
            "need",
            options("need")
                .format(TimeClockFormat::Hour12)
                .required(true)
                .supporting_text("Opening time"),
        ),
        (
            "off",
            options("off")
                .format(TimeClockFormat::Hour12)
                .time(9, 30)
                .disabled(true),
        ),
        (
            "dial",
            options("dial").mode(TimePickerMode::Dial).time(9, 30),
        ),
        (
            "face",
            options("face")
                .mode(TimePickerMode::Dial)
                .format(TimeClockFormat::Hour12)
                .time(19, 24),
        ),
        (
            "dense",
            options("dense")
                .mode(TimePickerMode::Dial)
                .format(TimeClockFormat::Hour12)
                .density(Density::Dense)
                .time(19, 24),
        ),
        ("bare", options("bare").mode(TimePickerMode::Dial)),
        (
            "cols",
            options("cols")
                .mode(TimePickerMode::Scroll)
                .format(TimeClockFormat::Hour12)
                .time(19, 24),
        ),
        (
            "colday",
            options("colday").mode(TimePickerMode::Scroll).time(9, 5),
        ),
        ("colnone", options("colnone").mode(TimePickerMode::Scroll)),
        (
            "coloff",
            options("coloff")
                .mode(TimePickerMode::Scroll)
                .time(9, 30)
                .disabled(true),
        ),
        (
            "still",
            options("still")
                .mode(TimePickerMode::Dial)
                .time(9, 30)
                .disabled(true),
        ),
    ]
    .into_iter()
    .map(|(case, options)| {
        format!(
            "<section data-case=\"{case}\">{}</section>\n",
            html(options)
        )
    })
    .collect()
}

#[test]
fn the_browser_fixture_is_the_markup_of_the_builder() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/time_picker_547.html"
    );
    if std::env::var_os("UPDATE_FIXTURES").is_some() {
        std::fs::write(path, fixture()).expect("write the fixture");
    }
    assert_eq!(std::fs::read_to_string(path).unwrap_or_default(), fixture());
}

#[test]
fn a_time_with_no_value_shows_no_number() {
    let html = html(options("t"));
    for id in ["t-hour", "t-minute"] {
        let field = tag(&html, id);
        assert!(field.contains("placeholder=\"--\""), "{field}");
        assert!(!field.contains(" value="), "{field}");
        assert!(!field.contains("aria-valuenow"), "{field}");
    }
    assert!(!tag(&html, "t-native").contains(" value="));
}

#[test]
fn the_fields_carry_the_state_of_the_hidden_input() {
    let html = html(options("t").time(9, 5).required(true).error("Closed then"));
    for id in ["t-hour", "t-minute"] {
        let field = tag(&html, id);
        assert!(field.contains("aria-invalid=\"true\""), "{field}");
        assert!(field.contains("aria-describedby=\"t-support\""), "{field}");
    }
    assert!(tag(&html, "t-hour").contains("aria-required=\"true\""));
    assert!(tag(&html, "t-hour").contains("value=\"09\""));
    assert!(tag(&html, "t-minute").contains("value=\"05\""));
}

fn dial(id: &'static str) -> TimePickerOptions<'static, Plain> {
    options(id).mode(TimePickerMode::Dial)
}

fn dial_tag(html: &str) -> &str {
    let at = html.find("class=\"sm-time-picker__dial\"").expect("a dial");
    let start = html[..at].rfind('<').expect("a tag");
    &html[start..start + html[start..].find('>').expect("its end")]
}

#[test]
fn the_face_is_one_slider_that_reads_its_value() {
    for (options, wanted) in [
        (
            dial("a").format(TimeClockFormat::Hour12).time(19, 24),
            ["1", "12", "7", "Hour 7 of 12"],
        ),
        (dial("a").time(23, 0), ["0", "23", "23", "Hour 23"]),
        (dial("a"), ["0", "23", "0", "No time"]),
    ] {
        let html = html(options);
        let tag = dial_tag(&html);
        assert!(tag.contains("role=\"slider\""), "{tag}");
        assert!(tag.contains("aria-label=\"Hour\""), "{tag}");
        assert!(tag.contains("tabindex=\"0\""), "{tag}");
        let names = ["valuemin", "valuemax", "valuenow", "valuetext"];
        for (name, value) in names.into_iter().zip(wanted) {
            assert!(tag.contains(&format!("aria-{name}=\"{value}\"")), "{tag}");
        }
        assert!(!html.contains("role=\"option\""), "{html}");
    }
}

#[test]
fn the_numbers_of_the_face_are_hidden_from_a_screen_reader() {
    let html = html(dial("a").time(9, 30));
    let svg = &html[html.find("<svg").expect("a drawing")..html.find("</svg>").expect("its end")];
    assert!(svg.starts_with("<svg class=\"sm-time-picker__dial-face\" aria-hidden=\"true\""));
    let values = |group: &str| -> Vec<String> {
        let from = svg
            .find(&format!("id=\"a-dial-{group}\""))
            .expect("a group");
        let text = &svg[from..from + svg[from..].find("</g>").expect("its end")];
        text.split("data-sm-dial-value=\"")
            .skip(1)
            .map(|rest| {
                rest[rest.find('>').expect("a text") + 1..rest.find('<').expect("an end")]
                    .to_owned()
            })
            .collect()
    };
    let hours: Vec<String> = (0..24)
        .map(|h| {
            if h == 0 {
                "00".to_owned()
            } else {
                h.to_string()
            }
        })
        .collect();
    assert_eq!(values("hours"), hours);
    let minutes: Vec<String> = (0..12).map(|m| format!("{:02}", m * 5)).collect();
    assert_eq!(values("minutes"), minutes);
}

#[test]
fn a_disabled_face_has_no_tab_stop() {
    let html = html(dial("a").time(9, 30).disabled(true));
    let tag = dial_tag(&html);
    assert!(tag.contains("aria-disabled=\"true\""), "{tag}");
    assert!(!tag.contains("tabindex"), "{tag}");
}

#[test]
fn scroll_mode_has_columns_that_a_screen_reader_does_not_see() {
    let columns = |options: TimePickerOptions<'_, Plain>| -> Vec<(String, Vec<String>, String)> {
        let html = html(options.mode(TimePickerMode::Scroll));
        let from = html
            .find("<div class=\"sm-time-picker__columns\" aria-hidden=\"true\">")
            .expect("the columns");
        html[from..]
            .split("data-sm-time-column=\"")
            .skip(1)
            .map(|column| {
                let column = &column[..column.find("</ul>").expect("its end")];
                assert!(column.contains("tabindex=\"-1\""), "{column}");
                let rows = column
                    .split("<li ")
                    .skip(1)
                    .map(|row| {
                        row[row.find('>').expect("a text") + 1..row.find('<').expect("an end")]
                            .to_owned()
                    })
                    .collect();
                let active = column
                    .split("sm-scroll-field__option--active\" data-sm-scroll-value=\"")
                    .skip(1)
                    .map(|row| row[..row.find('"').expect("a value")].to_owned())
                    .collect();
                (
                    column[..column.find('"').expect("a name")].to_owned(),
                    rows,
                    active,
                )
            })
            .collect()
    };
    let minutes: Vec<String> = (0..60).map(|m| format!("{m:02}")).collect();
    let half = columns(options("a").format(TimeClockFormat::Hour12).time(19, 24));
    let hours: Vec<String> = (1..=12).map(|h| h.to_string()).collect();
    assert_eq!(
        half,
        [
            ("hour".to_owned(), hours, "7".to_owned()),
            ("minute".to_owned(), minutes.clone(), "24".to_owned()),
            (
                "period".to_owned(),
                vec!["AM".to_owned(), "PM".to_owned()],
                "pm".to_owned()
            ),
        ]
    );
    let day = columns(options("a"));
    assert_eq!(day.len(), 2);
    assert_eq!((day[0].1.len(), day[0].1[0].as_str()), (24, "00"));
    assert_eq!((day[0].2.as_str(), day[1].2.as_str()), ("", ""));
}
