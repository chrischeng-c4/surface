//! values-581: the five values of issue 581 that come from Google's component
//! tokens. The "Material rules" tables of `docs/material-web/` have one row for
//! each.
//!
//! The expected numbers are written here as Google's token files have them, at
//! the commit that `cargo xtask material-tokens` pins. So a case does not pass
//! because a constant and the style sheet are wrong together. Two are
//! exceptions. The app bar case states what `ACTION_GAP` means, and
//! `material-tokens` compares that constant with Google's. The bubble cases
//! have the token table of Google's spec page, which differs from Compose's
//! token file.

use surface_material_html::{
    date_picker, extended_fab, icon_button, nav_rail, slider, top_app_bar, ButtonAction,
    CalendarDate, DatePickerOptions, ExtendedFabOptions, Href, IconButtonOptions, NavDestination,
    NavRailOptions, Node, Plain, SliderOptions, SubmitAction, TopAppBarOptions,
};
use surface_material_tokens::{
    components::{app_bar, icon_button as icon_button_tokens},
    typography::TypeRole,
    MaterialSymbol,
};

use crate::case::{Action, Check, Expect, Family, Rule};

const FAB: Rule = Rule::met("Small extended FAB: 8 between icon and label");
const WEEKDAY: Rule = Rule::met("Date picker: weekday names in Body Large");
const NARROW_TEXT: Rule =
    Rule::met("Date picker: at 200% text the weekday names fit a panel of 288");
const BUBBLE: Rule = Rule::met("Slider: the value bubble at 14/20, weight 400, spacing 0.5");
const RAIL: Rule = Rule::met("Navigation rail: 4 between destinations");
const APP_BAR: Rule = Rule::met("App bar: ACTION_GAP is the gap between the 48 targets");

const WEEKDAY_CELL: &str = ".sm-date-picker__weekday";
const SURFACE: &str = ".sm-date-picker__surface";
/// The root font size is what the text size setting of a browser changes. The
/// type roles are in rem, so the text is laid out at 200%.
const TEXT_200: &str = "html { font-size: 200%; }";
/// The panel is the window less 32, so this window gives a panel of 288.
const WINDOW: u32 = 320;
/// A panel of 288 less its padding of 20 on each side.
const CONTENT: f32 = 248.0;

fn nodes(node: Option<Node<Plain>>) -> Vec<Node<Plain>> {
    vec![node.expect("a valid component")]
}

fn submit() -> ButtonAction<Plain> {
    ButtonAction::Submit(SubmitAction::new())
}

fn picker(id: &'static str) -> Vec<Node<Plain>> {
    let day = CalendarDate::new(2026, 12, 16).expect("valid date");
    nodes(date_picker(
        DatePickerOptions::<Plain>::new(id, "d", "Date")
            .value(day)
            .open(true),
    ))
}

fn action(id: &'static str, label: &'static str) -> Vec<Node<Plain>> {
    nodes(icon_button(IconButtonOptions::new(
        id,
        label,
        MaterialSymbol::Add,
        submit(),
    )))
}

pub fn family() -> Family {
    let mut f = Family::new("values-581");

    f.page(
        "v581-fab",
        &nodes(extended_fab(
            ExtendedFabOptions::new("v581-compose", "Compose", submit()).icon(MaterialSymbol::Add),
        )),
    );
    f.check(Check::new(
        FAB,
        "fab-gap",
        "v581-fab",
        "#v581-compose",
        Expect::px("column-gap", 8.0),
    ));

    f.page("v581-date", &picker("v581-day"));
    f.check(Check::new(
        WEEKDAY,
        "weekday-type",
        "v581-date",
        WEEKDAY_CELL,
        Expect::Type(TypeRole::BodyLarge),
    ));
    f.page_with_css("v581-date-200", TEXT_200, &picker("v581-large"));
    let narrow = |id: &'static str, selector: &'static str, expect: Expect| {
        Check::new(NARROW_TEXT, id, "v581-date-200", selector, expect)
            .before(Action::Resize(WINDOW))
    };
    f.check(narrow(
        "panel-width",
        SURFACE,
        Expect::px("rect.width", 288.0),
    ));
    f.check(narrow(
        "weekday-type-200",
        WEEKDAY_CELL,
        Expect::Type(TypeRole::BodyLarge),
    ));
    // The table is as wide as the panel inside its padding, and grows past that
    // only when its names do not fit.
    f.check(narrow(
        "grid-width",
        ".sm-date-picker__grid",
        Expect::Length {
            prop: "rect.width",
            px: CONTENT,
            op: "max",
        },
    ));

    f.page(
        "v581-slider",
        &nodes(slider::<Plain>(
            SliderOptions::new("v581-volume", "v", "Volume").value(40.0),
        )),
    );
    // No type role is 14/20 with weight 400 and letter spacing 0.5, and a
    // `length` allows 0.5, so each part is compared exactly.
    for (id, prop, equals) in [
        ("bubble-size", "font-size", "14px"),
        ("bubble-line-height", "line-height", "20px"),
        ("bubble-weight", "font-weight", "400"),
        ("bubble-spacing", "letter-spacing", "0.5px"),
    ] {
        f.check(Check::new(
            BUBBLE,
            id,
            "v581-slider",
            ".sm-slider__bubble",
            Expect::Style { prop, equals },
        ));
    }

    let destination = |id: &'static str| {
        NavDestination::new(
            id,
            "Inbox",
            Href::new("#inbox").expect("a valid href"),
            MaterialSymbol::Add,
        )
    };
    f.page(
        "v581-rail",
        &nodes(nav_rail(
            NavRailOptions::new("v581-nav", "Main")
                .destination(destination("v581-a"))
                .destination(destination("v581-b")),
        )),
    );
    f.check(Check::new(
        RAIL,
        "rail-gap",
        "v581-rail",
        ".sm-nav-rail__list",
        Expect::px("row-gap", 4.0),
    ));

    f.page(
        "v581-app-bar",
        &nodes(top_app_bar(
            TopAppBarOptions::new("v581-bar", "Files")
                .actions(vec![action("v581-add", "Add"), action("v581-more", "More")]),
        )),
    );
    // Two targets of 48 side by side show their buttons of 40 this far apart,
    // and ACTION_GAP more.
    f.check(Check::new(
        APP_BAR,
        "action-gap",
        "v581-app-bar",
        ".sm-app-bar__actions",
        Expect::px(
            "column-gap",
            app_bar::CONTROL_SIZE - icon_button_tokens::HEIGHT + app_bar::ACTION_GAP,
        ),
    ));
    f
}
