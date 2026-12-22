//! The clock face of a time picker in the normal colors: the "Behavior and
//! keyboard" table of `docs/material-web/pickers.md`. Forced colors and
//! right-to-left are in their own families.

use surface_material_html::{
    time_picker, Node, Plain, TimeClockFormat, TimePickerMode, TimePickerOptions,
};
use surface_material_tokens::typography::TypeRole;

use crate::case::{role, role_at, Check, Expect, Family, Rule, DENSE, SCHEMES};

const FACE: Rule = Rule::met("Dial face: a round 256 px face, 224 when dense");
const COLORS: Rule = Rule::met("Dial face: primary hand and handle, on-primary under it");
const OFF: Rule = Rule::met("Dial off: numbers at 38 percent, hand and handle at 12");

const DIAL: &str = ".sm-time-picker__dial";
const HAND: &str = ".sm-time-picker__dial-hand";
const HANDLE: &str = ".sm-time-picker__dial-handle";
const MARK: &str = ".sm-time-picker__dial-mark";
const INNER: &str = ".sm-time-picker__dial-mark--inner";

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
    f
}
