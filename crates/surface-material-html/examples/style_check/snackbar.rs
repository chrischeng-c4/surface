//! Snackbar: the "Material rules" table of `docs/material-web/feedback.md` and
//! the shared rules of `docs/md3-ux-contract.md`. This module is the example
//! for the other families.

use surface_material_html::{
    button, snackbar, ButtonAction, ButtonAppearance, ButtonOptions, Href, Node, Plain,
    SnackbarOptions, SubmitAction,
};
use surface_material_tokens::components::{snackbar as tokens, state};

use crate::case::{
    role, Check, Expect, Family, Mode, Relation, Rule, State, DENSE, FORCED, LIGHT, NARROW, RTL,
    SCHEMES, TOUCH,
};

const ACTION: Rule = Rule::planned("Action label: inverse-primary, Label Large, at least 4.5:1");
const ACTION_RING: Rule = Rule::planned("Action focus ring: inverse-primary");
const DISMISS_RING: Rule = Rule::met("Action focus ring: as on the dismiss button");
const CONTAINER: Rule =
    Rule::met("Container and message: inverse-surface, inverse-on-surface, corner 4");
const FORCED_RULE: Rule = Rule::met("Forced colors: action and message use system colors");
const ACTION_TYPE: Rule = Rule::met("Action label: Label Large");
const SIZE: Rule = Rule::met("Contract, pillar 2: 48 high, 36 at density -3, 288 wide at least");
const LONG: Rule = Rule::met("Shared: long text stays inside; no sideways scroll at 390");
const ORDER: Rule = Rule::met("Shared: right-to-left mirrors the order");
const CLOSED: Rule = Rule::met("A closed snackbar is not shown");
const HIT: Rule = Rule::planned("Shared: hit area at least 48 x 48 on touch");

const ACTIONS: [(&str, &str); 2] = [("action", "#undo"), ("link", "#view")];

fn action(id: &str, label: &str, action: ButtonAction<Plain>) -> Vec<Node<Plain>> {
    let options = ButtonOptions::new(id, label, action).appearance(ButtonAppearance::Text);
    button(options).into_iter().collect()
}

fn pages(family: &mut Family) {
    let undo = action("undo", "Undo", ButtonAction::Submit(SubmitAction::new()));
    family.page(
        "snackbar-action",
        &[snackbar(
            SnackbarOptions::new("sb", "Conversation archived")
                .action(undo)
                .dismissible(true),
        )
        .expect("a valid snackbar")],
    );
    let view = action(
        "view",
        "View",
        ButtonAction::Link(Href::new("/archive").expect("a valid href")),
    );
    family.page(
        "snackbar-link",
        &[
            snackbar(SnackbarOptions::new("sb", "Photo saved").action(view))
                .expect("a valid snackbar"),
        ],
    );
    let retry = action("undo", "Retry", ButtonAction::Submit(SubmitAction::new()));
    family.page(
        "snackbar-long",
        &[snackbar(
            SnackbarOptions::new(
                "sb",
                "The upload of https://example.com/aVeryLongPathWithoutASingleBreakInItAnywhereAtAll\
                 failed because the connection closed before the server answered",
            )
            .action(retry)
            .dismissible(true),
        )
        .expect("a valid snackbar")],
    );
    family.page(
        "snackbar-closed",
        &[snackbar(SnackbarOptions::new("sb", "Hidden").open(false)).expect("a valid snackbar")],
    );
}

pub fn family() -> Family {
    let mut family = Family::new("snackbar");
    pages(&mut family);
    for (name, selector) in ACTIONS {
        action_cases(&mut family, name, selector);
    }
    container_cases(&mut family);
    forced_cases(&mut family);
    shared_cases(&mut family);
    family
}

fn page_of(name: &str) -> &'static str {
    if name == "link" {
        "snackbar-link"
    } else {
        "snackbar-action"
    }
}

fn action_cases(family: &mut Family, name: &'static str, selector: &'static str) {
    let page = page_of(name);
    let primary = || Expect::color("color", role("inverse-primary"));
    let ids: [(&str, State); 4] = [
        ("color", State::Rest),
        ("color-hover", State::Hover),
        ("color-focus", State::Focus),
        ("color-pressed", State::Pressed),
    ];
    for (suffix, at) in ids {
        let id = format!("{name}-{suffix}");
        family.check(
            Check::new(ACTION, id, page, selector, primary())
                .state(at)
                .modes(SCHEMES),
        );
    }
    // The state layer is the `::before` of the button, in its own color.
    let layers: [(&str, State, &str); 3] = [
        ("layer-hover", State::Hover, "0.08"),
        ("layer-focus", State::Focus, "0.1"),
        ("layer-pressed", State::Pressed, "0.1"),
    ];
    for (suffix, at, opacity) in layers {
        family.check(
            Check::new(
                ACTION,
                format!("{name}-{suffix}-color"),
                page,
                selector,
                Expect::color("background-color", role("inverse-primary")),
            )
            .pseudo("::before")
            .state(at)
            .modes(SCHEMES),
        );
        family.check(
            Check::new(
                Rule::met("Shared: state layer opacity"),
                format!("{name}-{suffix}-opacity"),
                page,
                selector,
                Expect::Style {
                    prop: "opacity",
                    equals: opacity,
                },
            )
            .pseudo("::before")
            .state(at),
        );
    }
    family.check(Check::new(
        ACTION_TYPE,
        format!("{name}-type"),
        page,
        selector,
        Expect::Type(tokens::ACTION_TYPE_ROLE),
    ));
    family.check(
        Check::new(
            ACTION,
            format!("{name}-contrast"),
            page,
            selector,
            Expect::Contrast(4.5),
        )
        .modes(SCHEMES),
    );
    for (suffix, expect) in [
        (
            "ring-color",
            Expect::color("outline-color", role("inverse-primary")),
        ),
        (
            "ring-width",
            Expect::px("outline-width", state::FOCUS_RING_WIDTH),
        ),
    ] {
        family.check(
            Check::new(
                ACTION_RING,
                format!("{name}-{suffix}"),
                page,
                selector,
                expect,
            )
            .state(State::Focus)
            .modes(SCHEMES),
        );
    }
}

fn container_cases(family: &mut Family) {
    let page = "snackbar-action";
    let colors: [(&str, &str, &str, &str); 3] = [
        ("container", "#sb", "background-color", "inverse-surface"),
        (
            "message-color",
            ".sm-snackbar__message",
            "color",
            "inverse-on-surface",
        ),
        (
            "dismiss-color",
            ".sm-snackbar__dismiss",
            "color",
            "inverse-on-surface",
        ),
    ];
    for (id, selector, prop, name) in colors {
        family.check(
            Check::new(
                CONTAINER,
                id,
                page,
                selector,
                Expect::color(prop, role(name)),
            )
            .modes(SCHEMES),
        );
    }
    family.check(Check::new(
        CONTAINER,
        "corner",
        page,
        "#sb",
        Expect::px("border-top-left-radius", tokens::CORNER_RADIUS),
    ));
    family.check(Check::new(
        CONTAINER,
        "message-type",
        page,
        ".sm-snackbar__message",
        Expect::Type(tokens::MESSAGE_TYPE_ROLE),
    ));
    family.check(
        Check::new(
            CONTAINER,
            "message-contrast",
            page,
            ".sm-snackbar__message",
            Expect::Contrast(4.5),
        )
        .modes(SCHEMES),
    );
    family.check(
        Check::new(
            DISMISS_RING,
            "dismiss-ring",
            page,
            ".sm-snackbar__dismiss",
            Expect::color("outline-color", role("inverse-primary")),
        )
        .state(State::Focus)
        .modes(SCHEMES),
    );
    for (id, mode, height) in [
        ("height", LIGHT, tokens::SINGLE_LINE_HEIGHT),
        ("height-dense", DENSE, tokens::MIN_VISUAL_HEIGHT),
    ] {
        family.check(
            Check::new(SIZE, id, page, "#sb", Expect::px("min-height", height)).modes(&[mode]),
        );
    }
    family.check(Check::new(
        SIZE,
        "min-width",
        page,
        "#sb",
        Expect::at_least("rect.width", tokens::MIN_WIDTH),
    ));
    family.check(Check::new(
        CLOSED,
        "closed",
        "snackbar-closed",
        "#sb",
        Expect::Style {
            prop: "display",
            equals: "none",
        },
    ));
}

fn forced_cases(family: &mut Family) {
    let colors: [(&str, &str, &str, &str, &str); 5] = [
        (
            "forced-message",
            "snackbar-action",
            ".sm-snackbar__message",
            "color",
            "CanvasText",
        ),
        (
            "forced-action",
            "snackbar-action",
            "#undo",
            "color",
            "CanvasText",
        ),
        (
            "forced-link",
            "snackbar-link",
            "#view",
            "color",
            "CanvasText",
        ),
        (
            "forced-edge",
            "snackbar-action",
            "#sb",
            "border-top-color",
            "CanvasText",
        ),
        (
            "forced-container",
            "snackbar-action",
            "#sb",
            "background-color",
            "Canvas",
        ),
    ];
    for (id, page, selector, prop, system) in colors {
        family.check(
            Check::new(FORCED_RULE, id, page, selector, Expect::color(prop, system)).modes(FORCED),
        );
    }
    family.check(
        Check::new(
            FORCED_RULE,
            "forced-edge-width",
            "snackbar-action",
            "#sb",
            Expect::px("border-top-width", 1.0),
        )
        .modes(FORCED),
    );
}

fn shared_cases(family: &mut Family) {
    let page = "snackbar-long";
    let narrow_rtl = Mode {
        rtl: true,
        ..NARROW
    };
    let widths: &[Mode] = &[LIGHT, NARROW, narrow_rtl];
    family.check(
        Check::new(LONG, "page-scroll", page, "html", Expect::NoSidewaysScroll).modes(widths),
    );
    family
        .check(Check::new(LONG, "box-scroll", page, "#sb", Expect::NoSidewaysScroll).modes(widths));
    for (id, selector) in [
        ("message-inside", ".sm-snackbar__message"),
        ("action-inside", "#undo"),
        ("dismiss-inside", ".sm-snackbar__dismiss"),
    ] {
        family.check(
            Check::new(
                LONG,
                id,
                page,
                selector,
                Expect::Position {
                    relation: Relation::Inside,
                    other: "#sb",
                },
            )
            .modes(widths),
        );
    }
    for (id, selector, other) in [
        ("action-after-message", "#undo", ".sm-snackbar__message"),
        ("dismiss-after-action", ".sm-snackbar__dismiss", "#undo"),
    ] {
        family.check(
            Check::new(
                ORDER,
                id,
                "snackbar-action",
                selector,
                Expect::Position {
                    relation: Relation::End,
                    other,
                },
            )
            .modes(&[LIGHT, RTL]),
        );
    }
    for (id, selector) in [
        ("action-hit", "#undo"),
        ("dismiss-hit", ".sm-snackbar__dismiss"),
    ] {
        family.check(
            Check::new(
                HIT,
                id,
                "snackbar-action",
                selector,
                Expect::Hit {
                    control: selector,
                    min: Some(state::MIN_TOUCH_TARGET),
                },
            )
            .modes(&[TOUCH]),
        );
    }
}
