//! The HTML of a text field with a counter, in full (issue 619).

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use surface_material_html::render::render_node;
use surface_material_html::*;

const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";

fn options() -> TextFieldOptions<'static, Plain> {
    TextFieldOptions::new("t", "t", "Name")
}

fn over() -> TextFieldCounterOptions<'static> {
    TextFieldCounterOptions::new(2).over_limit_error("Too long")
}

#[track_caller]
fn check(options: TextFieldOptions<'_, Plain>, expected: &str) {
    assert_eq!(render_node(&text_field(options).unwrap()), expected);
}

#[test]
fn count() {
    check(
        options().value("ab").counter(5),
        concat!(
            r#"<surface-text-field class="sm-text-field-host">"#,
            r#"<div class="sm-text-field sm-text-field--outlined">"#,
            r#"<div class="sm-text-field__face">"#,
            r#"<input id="t" class="sm-text-field__input" type="text" name="t" value="ab" placeholder=" " aria-describedby="t-count">"#,
            r#"<label class="sm-text-field__label" for="t">Name</label>"#,
            r#"<span class="sm-text-field__outline" aria-hidden="true">"#,
            r#"<span class="sm-text-field__notch">Name</span>"#,
            r#"</span>"#,
            r#"</div>"#,
            r#"<div class="sm-text-field__below">"#,
            r#"<p id="t-count" class="sm-text-field__count" data-sm-counter="5">2/5</p>"#,
            r#"</div>"#,
            r#"</div>"#,
            r#"</surface-text-field>"#,
        ),
    );
}

#[test]
fn over_limit_error() {
    check(
        options().value("abc").counter_options(over()),
        concat!(
            r#"<surface-text-field class="sm-text-field-host">"#,
            r#"<div class="sm-text-field sm-text-field--outlined sm-text-field--error sm-text-field--over-limit">"#,
            r#"<div class="sm-text-field__face">"#,
            r#"<input id="t" class="sm-text-field__input" type="text" name="t" value="abc" placeholder=" " aria-invalid="true" aria-describedby="t-support t-count">"#,
            r#"<label class="sm-text-field__label" for="t">Name</label>"#,
            r#"<span class="sm-text-field__outline" aria-hidden="true">"#,
            r#"<span class="sm-text-field__notch">Name</span>"#,
            r#"</span>"#,
            r#"</div>"#,
            r#"<div class="sm-text-field__below">"#,
            r#"<p id="t-support" class="sm-text-field__support">Too long</p>"#,
            r#"<p id="t-count" class="sm-text-field__count sm-text-field__count--error" data-sm-counter="2">3/2</p>"#,
            r#"</div>"#,
            r#"</div>"#,
            r#"</surface-text-field>"#,
        ),
    );
}

#[test]
fn over_limit_without_message() {
    check(
        options().value("abc").counter(2),
        concat!(
            r#"<surface-text-field class="sm-text-field-host">"#,
            r#"<div class="sm-text-field sm-text-field--outlined sm-text-field--over-limit">"#,
            r#"<div class="sm-text-field__face">"#,
            r#"<input id="t" class="sm-text-field__input" type="text" name="t" value="abc" placeholder=" " aria-describedby="t-count">"#,
            r#"<label class="sm-text-field__label" for="t">Name</label>"#,
            r#"<span class="sm-text-field__outline" aria-hidden="true">"#,
            r#"<span class="sm-text-field__notch">Name</span>"#,
            r#"</span>"#,
            r#"</div>"#,
            r#"<div class="sm-text-field__below">"#,
            r#"<p id="t-count" class="sm-text-field__count sm-text-field__count--error" data-sm-counter="2">3/2</p>"#,
            r#"</div>"#,
            r#"</div>"#,
            r#"</surface-text-field>"#,
        ),
    );
}

#[test]
fn disabled() {
    check(
        options()
            .value("abc")
            .counter_options(over())
            .disabled(true),
        concat!(
            r#"<surface-text-field class="sm-text-field-host">"#,
            r#"<div class="sm-text-field sm-text-field--outlined sm-text-field--disabled">"#,
            r#"<div class="sm-text-field__face">"#,
            r#"<input id="t" class="sm-text-field__input" type="text" name="t" value="abc" placeholder=" " disabled aria-describedby="t-count">"#,
            r#"<label class="sm-text-field__label" for="t">Name</label>"#,
            r#"<span class="sm-text-field__outline" aria-hidden="true">"#,
            r#"<span class="sm-text-field__notch">Name</span>"#,
            r#"</span>"#,
            r#"</div>"#,
            r#"<div class="sm-text-field__below">"#,
            r#"<p id="t-count" class="sm-text-field__count" data-sm-counter="2">3/2</p>"#,
            r#"</div>"#,
            r#"</div>"#,
            r#"</surface-text-field>"#,
        ),
    );
}

#[test]
fn password() {
    check(
        options()
            .kind(TextFieldKind::Password)
            .value("abc")
            .counter_options(over()),
        concat!(
            r#"<surface-text-field class="sm-text-field-host">"#,
            r#"<div class="sm-text-field sm-text-field--outlined">"#,
            r#"<div class="sm-text-field__face">"#,
            r#"<input id="t" class="sm-text-field__input" type="password" name="t" value="" placeholder=" " aria-describedby="t-count">"#,
            r#"<label class="sm-text-field__label" for="t">Name</label>"#,
            r#"<span class="sm-text-field__outline" aria-hidden="true">"#,
            r#"<span class="sm-text-field__notch">Name</span>"#,
            r#"</span>"#,
            r#"</div>"#,
            r#"<div class="sm-text-field__below">"#,
            r#"<p id="t-count" class="sm-text-field__count" data-sm-counter="2">0/2</p>"#,
            r#"</div>"#,
            r#"</div>"#,
            r#"</surface-text-field>"#,
        ),
    );
}

#[test]
fn joined_emoji() {
    check(
        options().value(FAMILY).counter_options(over()),
        concat!(
            r#"<surface-text-field class="sm-text-field-host">"#,
            r#"<div class="sm-text-field sm-text-field--outlined">"#,
            r#"<div class="sm-text-field__face">"#,
            r#"<input id="t" class="sm-text-field__input" type="text" name="t" value="👨‍👩‍👧‍👦" placeholder=" " aria-describedby="t-count">"#,
            r#"<label class="sm-text-field__label" for="t">Name</label>"#,
            r#"<span class="sm-text-field__outline" aria-hidden="true">"#,
            r#"<span class="sm-text-field__notch">Name</span>"#,
            r#"</span>"#,
            r#"</div>"#,
            r#"<div class="sm-text-field__below">"#,
            r#"<p id="t-count" class="sm-text-field__count" data-sm-counter="2">1/2</p>"#,
            r#"</div>"#,
            r#"</div>"#,
            r#"</surface-text-field>"#,
        ),
    );
}

#[test]
fn live_value() {
    check(
        options()
            .counter_options(over())
            .live_value(Live::fixed("abc".to_owned())),
        concat!(
            r#"<surface-text-field class="sm-text-field-host">"#,
            r#"<div class="sm-text-field sm-text-field--outlined sm-text-field--error sm-text-field--over-limit">"#,
            r#"<div class="sm-text-field__face">"#,
            r#"<input id="t" class="sm-text-field__input" type="text" name="t" value="abc" placeholder=" " aria-invalid="true" aria-describedby="t-support t-count">"#,
            r#"<label class="sm-text-field__label" for="t">Name</label>"#,
            r#"<span class="sm-text-field__outline" aria-hidden="true">"#,
            r#"<span class="sm-text-field__notch">Name</span>"#,
            r#"</span>"#,
            r#"</div>"#,
            r#"<div class="sm-text-field__below">"#,
            r#"<p id="t-support" class="sm-text-field__support">Too long</p>"#,
            r#"<p id="t-count" class="sm-text-field__count sm-text-field__count--error" data-sm-counter="2">3/2</p>"#,
            r#"</div>"#,
            r#"</div>"#,
            r#"</surface-text-field>"#,
        ),
    );
}

#[test]
fn blank_message() {
    check(
        options()
            .value("abc")
            .counter_options(TextFieldCounterOptions::new(2).over_limit_error(" ")),
        concat!(
            r#"<surface-text-field class="sm-text-field-host">"#,
            r#"<div class="sm-text-field sm-text-field--outlined sm-text-field--over-limit">"#,
            r#"<div class="sm-text-field__face">"#,
            r#"<input id="t" class="sm-text-field__input" type="text" name="t" value="abc" placeholder=" " aria-describedby="t-count">"#,
            r#"<label class="sm-text-field__label" for="t">Name</label>"#,
            r#"<span class="sm-text-field__outline" aria-hidden="true">"#,
            r#"<span class="sm-text-field__notch">Name</span>"#,
            r#"</span>"#,
            r#"</div>"#,
            r#"<div class="sm-text-field__below">"#,
            r#"<p id="t-count" class="sm-text-field__count sm-text-field__count--error" data-sm-counter="2">3/2</p>"#,
            r#"</div>"#,
            r#"</div>"#,
            r#"</surface-text-field>"#,
        ),
    );
}

#[test]
fn own_error_wins() {
    check(
        options()
            .value("abc")
            .error("Wrong")
            .supporting_text("Help")
            .counter_options(over()),
        concat!(
            r#"<surface-text-field class="sm-text-field-host">"#,
            r#"<div class="sm-text-field sm-text-field--outlined sm-text-field--error sm-text-field--over-limit">"#,
            r#"<div class="sm-text-field__face">"#,
            r#"<input id="t" class="sm-text-field__input" type="text" name="t" value="abc" placeholder=" " aria-invalid="true" aria-describedby="t-support t-count">"#,
            r#"<label class="sm-text-field__label" for="t">Name</label>"#,
            r#"<span class="sm-text-field__outline" aria-hidden="true">"#,
            r#"<span class="sm-text-field__notch">Name</span>"#,
            r#"</span>"#,
            r#"</div>"#,
            r#"<div class="sm-text-field__below">"#,
            r#"<p id="t-support" class="sm-text-field__support">Wrong</p>"#,
            r#"<p id="t-count" class="sm-text-field__count sm-text-field__count--error" data-sm-counter="2">3/2</p>"#,
            r#"</div>"#,
            r#"</div>"#,
            r#"</surface-text-field>"#,
        ),
    );
}

fn hash(value: impl Hash) -> u64 {
    let mut state = DefaultHasher::new();
    value.hash(&mut state);
    state.finish()
}

#[test]
fn the_derives_see_the_public_fields_only() {
    // `new` in a `const` item is a part of the API.
    const OVER: TextFieldCounterOptions = TextFieldCounterOptions::new(2);
    let first = OVER.over_limit_error("Too long");
    let second = over();
    assert_eq!(first, second);
    assert_eq!(hash(first), hash(second));
    assert_ne!(first, OVER);
    assert_ne!(
        first,
        TextFieldCounterOptions::new(3).over_limit_error("Too long")
    );
    assert_eq!(
        format!("{first:?}"),
        r#"TextFieldCounterOptions { max_graphemes: 2, over_limit_error: Some("Too long") }"#
    );
}
