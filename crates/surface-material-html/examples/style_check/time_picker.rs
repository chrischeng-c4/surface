//! The clock face and the columns of a time picker: the "Behavior and
//! keyboard" table of `docs/material-web/pickers.md`. The dial in
//! forced colors and right-to-left is in those families.

use surface_material_html::{
    time_picker, Node, Plain, TimeClockFormat, TimePickerMode, TimePickerOptions,
};
use surface_material_tokens::typography::TypeRole;

use crate::case::{role, role_at, Check, Expect, Family, Rule, DENSE, FORCED, SCHEMES};

const FACE: Rule = Rule::met("Dial face: a round 256 px face, 224 when dense");
const COLORS: Rule = Rule::met("Dial face: primary hand and handle, on-primary under it");
const OFF: Rule = Rule::met("Dial off: numbers at 38 percent, hand and handle at 12");

const COLUMN_RULE: Rule = Rule::met("Columns: 88 px, three rows of 56, the value filled");
const COLUMN_OFF: Rule = Rule::met("Columns off: 38 percent text, 12 percent fill");
const COLUMN_FORCED: Rule = Rule::met("Columns, forced colors: Highlight, GrayText when off");

const HOURS: &str = "[data-sm-time-column=\"hour\"]";
const PERIODS: &str = "[data-sm-time-column=\"period\"]";
const ROW: &str = ".sm-scroll-field__option";
const VALUE: &str = "[data-sm-time-column] .sm-scroll-field__option--active";
const DIAL: &str = ".sm-time-picker__dial";
const HAND: &str = ".sm-time-picker__dial-hand";
const HANDLE: &str = ".sm-time-picker__dial-handle";
const MARK: &str = ".sm-time-picker__dial-mark";
const INNER: &str = ".sm-time-picker__dial-mark--inner";

fn columns(id: &'static str, disabled: bool) -> Vec<Node<Plain>> {
    let options = TimePickerOptions::<Plain>::new(id, "t", "Time")
        .mode(TimePickerMode::Scroll)
        .format(TimeClockFormat::Hour12)
        .time(1, 30)
        .disabled(disabled);
    time_picker(options).into_iter().collect()
}

fn column_cases(f: &mut Family) {
    f.page("time-columns", &columns("cols", false));
    f.page("time-columns-off", &columns("cols-off", true));
    for (name, selector, expect) in [
        ("column-width", HOURS, Expect::px("rect.width", 88.0)),
        ("column-period", PERIODS, Expect::px("rect.width", 72.0)),
        ("column-height", HOURS, Expect::px("rect.height", 170.0)),
        ("column-row", ROW, Expect::px("rect.height", 56.0)),
    ] {
        f.check(Check::new(
            COLUMN_RULE,
            name,
            "time-columns",
            selector,
            expect,
        ));
    }
    f.check(
        Check::new(
            COLUMN_RULE,
            "column-dense",
            "time-columns",
            ROW,
            Expect::px("rect.height", 44.0),
        )
        .modes(&[DENSE]),
    );
    let off = |opacity| role_at("on-surface", opacity);
    for (rule, page, name, selector, prop, color) in [
        (
            COLUMN_RULE,
            "time-columns",
            "column-fill",
            VALUE,
            "background-color",
            role("secondary-container"),
        ),
        (
            COLUMN_RULE,
            "time-columns",
            "column-text",
            VALUE,
            "color",
            role("on-secondary-container"),
        ),
        (
            COLUMN_OFF,
            "time-columns-off",
            "column-off-edge",
            HOURS,
            "border-top-color",
            off(0.38),
        ),
        (
            COLUMN_OFF,
            "time-columns-off",
            "column-off-back",
            HOURS,
            "background-color",
            off(0.12),
        ),
        (
            COLUMN_OFF,
            "time-columns-off",
            "column-off-fill",
            VALUE,
            "background-color",
            off(0.12),
        ),
        (
            COLUMN_OFF,
            "time-columns-off",
            "column-off-text",
            VALUE,
            "color",
            off(0.38),
        ),
    ] {
        f.check(Check::new(rule, name, page, selector, Expect::color(prop, color)).modes(SCHEMES));
    }
    for (page, name, selector, prop, color) in [
        (
            "time-columns",
            "column-forced-fill",
            VALUE,
            "background-color",
            "Highlight",
        ),
        (
            "time-columns",
            "column-forced-text",
            VALUE,
            "color",
            "HighlightText",
        ),
        (
            "time-columns",
            "column-forced-edge",
            HOURS,
            "border-top-color",
            "CanvasText",
        ),
        (
            "time-columns-off",
            "column-forced-off-text",
            VALUE,
            "color",
            "GrayText",
        ),
        (
            "time-columns-off",
            "column-forced-off-fill",
            VALUE,
            "background-color",
            "Canvas",
        ),
        (
            "time-columns-off",
            "column-forced-off-row",
            ROW,
            "color",
            "GrayText",
        ),
        (
            "time-columns-off",
            "column-forced-off-edge",
            HOURS,
            "border-top-color",
            "GrayText",
        ),
    ] {
        f.check(
            Check::new(
                COLUMN_FORCED,
                name,
                page,
                selector,
                Expect::color(prop, color),
            )
            .modes(FORCED),
        );
    }
}

fn dial(id: &'static str, disabled: bool) -> Vec<Node<Plain>> {
    let options = TimePickerOptions::<Plain>::new(id, "t", "Time")
        .mode(TimePickerMode::Dial)
        .format(TimeClockFormat::Hour24)
        .time(9, 30)
        .disabled(disabled);
    time_picker(options).into_iter().collect()
}

pub fn family() -> Family {
    let mut f = Family::new("time-picker");
    f.page("time-dial", &dial("on", false));
    f.page("time-dial-off", &dial("off", true));
    for (name, selector, expect) in [
        ("width", DIAL, Expect::px("rect.width", 256.0)),
        ("height", DIAL, Expect::px("rect.height", 256.0)),
        ("handle", HANDLE, Expect::px("rect.width", 48.0)),
    ] {
        f.check(Check::new(FACE, name, "time-dial", selector, expect));
    }
    f.check(
        Check::new(
            FACE,
            "dense",
            "time-dial",
            DIAL,
            Expect::px("rect.width", 224.0),
        )
        .modes(&[DENSE]),
    );
    f.check(Check::new(
        FACE,
        "type",
        "time-dial",
        MARK,
        Expect::Type(TypeRole::BodyLarge),
    ));
    f.check(Check::new(
        FACE,
        "type-inner",
        "time-dial",
        INNER,
        Expect::Type(TypeRole::BodyMedium),
    ));
    for (name, selector, prop, color) in [
        (
            "face",
            DIAL,
            "background-color",
            "surface-container-highest",
        ),
        ("hand", HAND, "stroke", "primary"),
        ("handle", HANDLE, "fill", "primary"),
        ("number", MARK, "fill", "on-surface"),
        (
            "covered",
            ".sm-time-picker__dial-covered",
            "fill",
            "on-primary",
        ),
    ] {
        f.check(
            Check::new(
                COLORS,
                name,
                "time-dial",
                selector,
                Expect::color(prop, role(color)),
            )
            .modes(SCHEMES),
        );
    }
    for (name, selector, prop, opacity) in [
        ("hand", HAND, "stroke", 0.12),
        ("handle", HANDLE, "fill", 0.12),
        ("number", MARK, "fill", 0.38),
    ] {
        f.check(
            Check::new(
                OFF,
                name,
                "time-dial-off",
                selector,
                Expect::color(prop, role_at("on-surface", opacity)),
            )
            .modes(SCHEMES),
        );
    }
    column_cases(&mut f);
    f
}
