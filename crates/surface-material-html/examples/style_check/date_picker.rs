//! Today, the month title and the years of a date picker: the "Behavior and
//! keyboard" table of `docs/material-web/pickers.md`. The runner sets the date
//! of the browser to 2026-12-10.

use surface_material_html::{date_picker, CalendarDate, DatePickerOptions, Node, Plain};
use surface_material_tokens::typography::TypeRole;

use crate::case::{role, role_at, Action, Check, Expect, Family, Rule, State, FORCED, SCHEMES};

const TODAY: Rule = Rule::met("Today: a 1 px primary outline and primary number");
const SELECTED: Rule = Rule::met("Today selected: a selected day keeps its fill");
const TITLE: Rule = Rule::met("Month title: a button in Title Small with a state layer and a ring");
const YEARS: Rule = Rule::met("Year selection: 3 in a row, the selected year filled");
const FORCED_TODAY: Rule = Rule::met("Forced colors: today has a 1 px ButtonText edge");
const FORCED_YEAR: Rule = Rule::met("Forced colors: the selected year is Highlight");
const NO_SCRIPT: Rule =
    Rule::met("Without the script: no calendar toggle and no arrow on the title");

const DAY: &str = "[data-sm-date=\"2026-12-10\"]";
const TITLE_BUTTON: &str = ".sm-date-picker__title";
const YEAR: &str = ".sm-date-picker__year--selected";
const OTHER_YEAR: &str = ".sm-date-picker__year:not(.sm-date-picker__year--selected)";

fn day(day: u8) -> CalendarDate {
    CalendarDate::new(2026, 12, day).expect("valid date")
}

fn node(id: &'static str, value: u8, open: bool) -> Vec<Node<Plain>> {
    let options = DatePickerOptions::<Plain>::new(id, "d", "Date")
        .value(day(value))
        .today(day(10))
        .open(open);
    date_picker(options).into_iter().collect()
}

pub fn family() -> Family {
    let mut f = Family::new("date-picker");
    f.page("date-today", &node("today", 16, true));
    f.page("date-today-selected", &node("both", 10, true));
    f.page_without_script("date-plain", &node("plain", 16, false));
    for (name, expect) in [
        ("edge", Expect::color("border-top-color", role("primary"))),
        ("edge-width", Expect::px("border-top-width", 1.0)),
        ("number", Expect::color("color", role("primary"))),
        ("size", Expect::px("rect.width", 40.0)),
    ] {
        f.check(Check::new(TODAY, name, "date-today", DAY, expect).modes(SCHEMES));
    }
    for (name, expect) in [
        (
            "both-fill",
            Expect::color("background-color", role("primary")),
        ),
        ("both-number", Expect::color("color", role("on-primary"))),
        (
            "both-edge",
            Expect::color("border-top-color", "transparent"),
        ),
    ] {
        f.check(Check::new(SELECTED, name, "date-today-selected", DAY, expect).modes(SCHEMES));
    }
    for (name, expect) in [
        ("title-type", Expect::Type(TypeRole::TitleSmall)),
        ("title-height", Expect::at_least("rect.height", 36.0)),
        ("title-color", Expect::color("color", role("on-surface"))),
    ] {
        f.check(Check::new(TITLE, name, "date-today", TITLE_BUTTON, expect).modes(SCHEMES));
    }
    for (name, state, opacity) in [
        ("title-hover", State::Hover, 0.08),
        ("title-focus", State::Focus, 0.1),
    ] {
        let expect = Expect::color("background-color", role_at("on-surface", opacity));
        f.check(
            Check::new(TITLE, name, "date-today", TITLE_BUTTON, expect)
                .state(state)
                .modes(SCHEMES),
        );
    }
    f.check(
        Check::new(
            TITLE,
            "title-ring",
            "date-today",
            TITLE_BUTTON,
            Expect::color("outline-color", role("secondary")),
        )
        .state(State::Focus)
        .modes(SCHEMES),
    );
    f.check(
        Check::new(
            TITLE,
            "title-open-icon",
            "date-today",
            ".sm-date-picker__title svg",
            Expect::Style {
                prop: "rotate",
                equals: "180deg",
            },
        )
        .before(Action::Click(TITLE_BUTTON)),
    );
    for (name, selector, expect) in [
        ("year-type", YEAR, Expect::Type(TypeRole::BodyLarge)),
        ("year-height", YEAR, Expect::px("rect.height", 40.0)),
        (
            "year-fill",
            YEAR,
            Expect::color("background-color", role("primary")),
        ),
        (
            "year-number",
            YEAR,
            Expect::color("color", role("on-primary")),
        ),
        (
            "year-other",
            OTHER_YEAR,
            Expect::color("color", role("on-surface")),
        ),
    ] {
        f.check(
            Check::new(YEARS, name, "date-today", selector, expect)
                .before(Action::Click(TITLE_BUTTON))
                .modes(SCHEMES),
        );
    }
    for (name, page, selector, prop, value) in [
        ("today", "date-today", DAY, "border-top-color", "ButtonText"),
        (
            "today-selected",
            "date-today-selected",
            DAY,
            "border-top-color",
            "ButtonText",
        ),
        (
            "today-selected-fill",
            "date-today-selected",
            DAY,
            "background-color",
            "Highlight",
        ),
    ] {
        f.check(
            Check::new(
                FORCED_TODAY,
                name,
                page,
                selector,
                Expect::color(prop, value),
            )
            .modes(FORCED),
        );
    }
    for (name, page) in [
        ("today-width", "date-today"),
        ("today-selected-width", "date-today-selected"),
    ] {
        f.check(
            Check::new(
                FORCED_TODAY,
                name,
                page,
                DAY,
                Expect::px("border-top-width", 1.0),
            )
            .modes(FORCED),
        );
    }
    for (name, prop, value) in [
        ("year-forced-fill", "background-color", "Highlight"),
        ("year-forced-number", "color", "HighlightText"),
    ] {
        f.check(
            Check::new(
                FORCED_YEAR,
                name,
                "date-today",
                YEAR,
                Expect::color(prop, value),
            )
            .before(Action::Click(TITLE_BUTTON))
            .modes(FORCED),
        );
    }
    f.check(Check::new(
        NO_SCRIPT,
        "title-icon",
        "date-plain",
        ".sm-date-picker__title-icon",
        Expect::Style {
            prop: "display",
            equals: "none",
        },
    ));
    f.check(Check::new(
        NO_SCRIPT,
        "toggle",
        "date-plain",
        ".sm-date-picker__toggle",
        Expect::Style {
            prop: "display",
            equals: "none",
        },
    ));
    f
}
