//! Issue 547: the markup that the script and the style sheet of the time picker
//! rely on. `scripts/lib/time-picker.mjs` runs the fixture in a browser. Run
//! with `UPDATE_FIXTURES=1` only when the markup changes on purpose.

use surface_material_html::{
    render_node, time_picker, Plain, TimeClockFormat, TimePickerMode, TimePickerOptions,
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
