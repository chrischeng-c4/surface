//! Issue 509: the value bubble of the HTML slider and its spoken value.

use surface_material_html::{render_node, slider, Plain, SliderOptions};

fn html(options: SliderOptions<'_, Plain>) -> String {
    render_node(&slider(options).expect("a valid slider"))
}

fn options() -> SliderOptions<'static, Plain> {
    SliderOptions::new("vol", "volume", "Volume").value(40.0)
}

#[test]
fn a_value_format_is_written_on_the_input_and_formats_the_server_value() {
    let html = html(options().value_format("{value} %"));
    assert!(html.contains(r#"data-sm-value-format="{value} %""#));
    assert!(html.contains(r#"aria-valuetext="40 %""#));
    assert!(html.contains(">40 %</output>"));
}

#[test]
fn each_placeholder_of_a_format_is_the_number() {
    let html = html(options().value_format("{value} of 100, {value}"));
    assert!(html.contains(r#"aria-valuetext="40 of 100, 40""#));
}

#[test]
fn a_format_uses_the_number_as_the_input_has_it() {
    let negative = html(
        options()
            .range(-2.0, 2.0)
            .value(-0.5)
            .value_format("{value} dB"),
    );
    assert!(negative.contains(">-0.5 dB</output>"));
    let clamped = html(options().value(400.0).value_format("{value} %"));
    assert!(clamped.contains(">100 %</output>"));
}

#[test]
fn a_format_takes_the_place_of_value_text() {
    let html = html(options().value_text("forty").value_format("{value} %"));
    assert!(!html.contains("forty"));
    assert!(html.contains(r#"aria-valuetext="40 %""#));
}

#[test]
fn a_blank_format_and_one_without_a_placeholder_are_ignored() {
    for format in ["", "   ", "percent"] {
        let html = html(options().value_text("forty").value_format(format));
        assert!(!html.contains("data-sm-value-format"), "{format:?}");
        assert!(html.contains(r#"aria-valuetext="forty""#), "{format:?}");
        assert!(html.contains(">forty</output>"), "{format:?}");
    }
}

#[test]
fn a_format_is_escaped() {
    let html = html(options().value_format(r#""><img> & {value}"#));
    assert!(!html.contains("<img>"));
    assert!(html.contains("&quot;&gt;&lt;img&gt; &amp; {value}"));
}

#[test]
fn a_format_shows_nothing_new_without_the_bubble_but_the_spoken_value() {
    let html = html(
        options()
            .show_value_indicator(false)
            .value_format("{value} %"),
    );
    assert!(!html.contains("sm-slider__bubble"));
    assert!(html.contains(r#"aria-valuetext="40 %""#));
}

#[test]
fn a_slider_has_no_format_and_no_style_attribute_by_default() {
    let html = html(options());
    assert!(!html.contains("data-sm-value-format"));
    assert!(!html.contains("aria-valuetext"));
    assert!(!html.contains("style="));
}
