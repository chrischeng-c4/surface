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
            .step(0.5)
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

/// `min`, `max`, `step`, the value given and the value that the browser shows.
/// The probe of the elements (`scripts/lib/slider.mjs`) has the same table.
const STEPS: &[(f64, f64, Option<f64>, f64, &str)] = &[
    (0.0, 100.0, Some(5.0), 42.0, "40"),
    (0.0, 100.0, Some(5.0), 42.5, "45"),
    (10.0, 60.0, Some(20.0), 45.0, "50"),
    (0.0, 100.0, Some(30.0), 100.0, "90"),
    (-1.0, 1.0, Some(0.1), -0.35, "-0.3"),
    (0.0, 1.0, Some(0.1), 0.3, "0.3"),
    (-2.0, 2.0, None, -0.5, "0"),
    (0.5, 10.0, None, 3.0, "3.5"),
];

#[test]
fn the_text_of_the_server_is_of_the_value_at_a_step() {
    for &(min, max, step, value, shown) in STEPS {
        let mut options = options()
            .range(min, max)
            .value(value)
            .value_format("v={value}");
        options.step = step;
        let html = html(options);
        let case = format!("{min}..{max} by {step:?} at {value}: {html}");
        assert!(
            html.contains(&format!(r#"aria-valuetext="v={shown}""#)),
            "{case}"
        );
        assert!(html.contains(&format!(">v={shown}</output>")), "{case}");
    }
}

#[test]
fn the_bubble_and_the_stops_are_of_the_value_at_a_step() {
    let html = html(options().step(20.0).value(52.0));
    // The attribute stays as given: the browser moves it.
    assert!(html.contains(r#"value="52""#));
    assert!(html.contains(">60</output>"));
    assert!(html.contains(r#"sm-slider__stop--active" data-sm-stop-value="60""#));
}
