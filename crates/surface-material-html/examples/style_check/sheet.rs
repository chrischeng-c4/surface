//! sheet: the handle of a bottom sheet that closes by its scrim is a button
//! (issue 509). Forced colors are in `forced_colors.rs`; clicks, keys and drags
//! are in `scripts/lib/sheet.mjs`.

use surface_material_html::{bottom_sheet, BottomSheetOptions, Node, Plain};

use crate::case::{
    role, role_at, Check, Expect, Family, Relation, Rule, State, DARK, LIGHT, NARROW, RTL, SCHEMES,
    TOUCH,
};

const BUTTON: Rule = Rule::met("Handle: a button 64 wide, centered, with a full corner");
const STATES: Rule = Rule::met("Handle: hover 8 percent, press 10 percent of on-surface-variant");
const FOCUS: Rule = Rule::met("Handle: the focus ring is drawn inside, offset -3");
const OTHER: Rule = Rule::met("Other sheets: the strip stays as it is");
const NO_SCRIPT: Rule = Rule::met("Without the script: the handle button is not shown");

const HANDLE: &str = "#bs button.sm-sheet__handle-wrap";
const PILL: &str = "#bs .sm-sheet__handle";

fn sheet(scrim: bool) -> Node<Plain> {
    bottom_sheet(
        BottomSheetOptions::new("bs", "Filter")
            .open(true)
            .close_on_backdrop(scrim),
    )
    .expect("a valid sheet")
}

fn style(prop: &'static str, equals: &'static str) -> Expect {
    Expect::Style { prop, equals }
}

pub fn family() -> Family {
    let mut f = Family::new("sheet");
    f.page("sheet-handle", &[sheet(true)]);
    f.page("sheet-strip", &[sheet(false)]);
    f.page_without_script("sheet-static", &[sheet(true)]);

    let handle = |rule, id: &str, expect| Check::new(rule, id, "sheet-handle", HANDLE, expect);
    f.check(handle(
        BUTTON,
        "sheet-handle-width",
        Expect::px("rect.width", 64.0),
    ));
    f.check(handle(
        BUTTON,
        "sheet-handle-height",
        Expect::px("rect.height", 32.0),
    ));
    f.check(
        handle(
            BUTTON,
            "sheet-handle-touch",
            Expect::at_least("rect.height", 32.0),
        )
        .modes(&[TOUCH]),
    );
    f.check(
        handle(
            BUTTON,
            "sheet-handle-center",
            Expect::Position {
                relation: Relation::CenteredInline,
                other: "#bs .sm-sheet__surface",
            },
        )
        .modes(&[LIGHT, RTL, NARROW]),
    );
    f.check(handle(
        BUTTON,
        "sheet-handle-border",
        Expect::px("border-top-width", 0.0),
    ));
    f.check(handle(
        BUTTON,
        "sheet-handle-corner",
        style("border-top-left-radius", "9999px"),
    ));
    f.check(handle(
        BUTTON,
        "sheet-handle-cursor",
        style("cursor", "grab"),
    ));
    f.check(handle(
        BUTTON,
        "sheet-handle-touch-action",
        style("touch-action", "none"),
    ));
    f.check(
        handle(
            BUTTON,
            "sheet-handle-rest",
            style("background-color", "rgba(0, 0, 0, 0)"),
        )
        .modes(SCHEMES),
    );
    f.check(Check::new(
        BUTTON,
        "sheet-pill-width",
        "sheet-handle",
        PILL,
        Expect::px("rect.width", 32.0),
    ));

    for (id, state, opacity) in [
        ("sheet-handle-hover", State::Hover, 0.08),
        ("sheet-handle-press", State::Pressed, 0.1),
    ] {
        f.check(
            handle(
                STATES,
                id,
                Expect::color("background-color", role_at("on-surface-variant", opacity)),
            )
            .state(state)
            .modes(&[LIGHT, DARK]),
        );
    }

    for (id, expect) in [
        (
            "sheet-ring-color",
            Expect::color("outline-color", role("secondary")),
        ),
        ("sheet-ring-width", Expect::px("outline-width", 3.0)),
        ("sheet-ring-offset", Expect::px("outline-offset", -3.0)),
        ("sheet-ring-style", style("outline-style", "solid")),
        ("sheet-ring-shown", Expect::Unclipped { margin: 0.0 }),
    ] {
        f.check(handle(FOCUS, id, expect).state(State::Focus).modes(SCHEMES));
    }

    f.check(Check::new(
        OTHER,
        "sheet-strip-hidden",
        "sheet-strip",
        "#bs .sm-sheet__handle-wrap",
        Expect::Matches("div[aria-hidden]"),
    ));
    f.check(Check::new(
        OTHER,
        "sheet-strip-height",
        "sheet-strip",
        "#bs .sm-sheet__handle-wrap",
        Expect::px("rect.height", 32.0),
    ));
    f.check(Check::new(
        NO_SCRIPT,
        "sheet-static-handle",
        "sheet-static",
        HANDLE,
        style("display", "none"),
    ));
    f
}
