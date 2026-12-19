//! text-field: the "Material rules" table of `docs/material-web/text-field.md`.

use surface_material_html::{text_field, Node, Plain, TextFieldAppearance, TextFieldOptions};
use surface_material_tokens::{
    components::{state, text_field as tokens},
    MaterialSymbol,
};

use crate::case::{
    role, role_at, Action, Check, Expect, Family, Mode, Relation, Rule, State, DENSE, FORCED,
    FORCED_LIGHT, LIGHT, NARROW, RTL, SCHEMES,
};

const FACE: Rule = Rule::met("Face: 56 min, corner 4, side padding 16");
const NOTCH: Rule = Rule::met("Outline and floating label: no line crosses the text");
const WIDTH: Rule = Rule::met("Border width: 1 at rest, 3 on focus");
const FOCUS_HOVER: Rule = Rule::met("Focus with hover: focus colors stay under the pointer");
const START: Rule = Rule::met("Text start with a leading icon: 52");
const AFFIX: Rule = Rule::met("Prefix and suffix: hidden while the label rests");
const TRAILING: Rule = Rule::met("Trailing icon, invalid: error; hover on-error-container");
const TRAILING_DISABLED: Rule = Rule::met("Trailing icon, disabled: on-surface 38%");
const TYPE: Rule = Rule::met("Label and value: Body Large; floating label Body Small");
const LONG: Rule = Rule::met("Long label: one line, ellipsis; notch at most face less 24");
const MIRROR: Rule = Rule::met("Right-to-left: icons, affixes, label and notch mirror");
const FORCED_RULE: Rule = Rule::met("Forced colors: edge 1, focus 3, disabled GrayText");
const HIT: Rule = Rule::met("Hit area: the whole face places the caret; 48 min on touch");

const LONG_LABEL: &str = "A very long label that does not fit in one line of an outlined field";

fn field(id: &'static str, label: &'static str) -> TextFieldOptions<'static, Plain> {
    TextFieldOptions::new(id, id, label)
}

fn page(family: &mut Family, id: &'static str, options: TextFieldOptions<'static, Plain>) {
    let node: Vec<Node<Plain>> = text_field(options).into_iter().collect();
    family.page(id, &node);
}

fn pages(family: &mut Family) {
    page(family, "tf-empty", field("tf-empty", "Name"));
    page(family, "tf-value", field("tf-value", "Name").value("Ada"));
    page(
        family,
        "tf-filled",
        field("tf-filled", "Name")
            .value("Ada")
            .appearance(TextFieldAppearance::Filled),
    );
    page(
        family,
        "tf-error",
        field("tf-error", "Name")
            .value("Ada")
            .error("Not valid")
            .leading_icon(MaterialSymbol::Search)
            .trailing_icon(MaterialSymbol::Error),
    );
    page(
        family,
        "tf-disabled",
        field("tf-disabled", "Name")
            .value("Ada")
            .disabled(true)
            .trailing_icon(MaterialSymbol::Search),
    );
    page(
        family,
        "tf-icons",
        field("tf-icons", "Name")
            .leading_icon(MaterialSymbol::Search)
            .trailing_icon(MaterialSymbol::Close),
    );
    page(
        family,
        "tf-affix",
        field("tf-affix", "Price")
            .leading_icon(MaterialSymbol::Search)
            .prefix("$", "dollars")
            .suffix("kg", "kilograms"),
    );
    page(
        family,
        "tf-affix-value",
        field("tf-affix-value", "Price")
            .value("12")
            .prefix("$", "dollars")
            .suffix("kg", "kilograms"),
    );
    page(
        family,
        "tf-affix-above",
        field("tf-affix-above", "Price")
            .label_above(true)
            .prefix("$", "dollars"),
    );
    page(family, "tf-long", field("tf-long", LONG_LABEL).value("x"));
}

const LABEL: &str = "~ .sm-text-field__label";
const OUTLINE: &str = "~ .sm-text-field__outline";

fn label(id: &str) -> String {
    format!("#{id} {LABEL}")
}

fn outline(id: &str) -> String {
    format!("#{id} {OUTLINE}")
}

fn face(id: &str) -> String {
    format!(".sm-text-field__face:has(> #{id})")
}

pub fn family() -> Family {
    let mut family = Family::new("text-field");
    pages(&mut family);
    face_cases(&mut family);
    notch_cases(&mut family);
    focus_cases(&mut family);
    autofill_cases(&mut family);
    start_cases(&mut family);
    adornment_cases(&mut family);
    forced_cases(&mut family);
    hit_cases(&mut family);
    family
}

fn face_cases(f: &mut Family) {
    let face_empty = face("tf-empty");
    f.check(Check::new(
        FACE,
        "face-height",
        "tf-empty",
        &face_empty,
        Expect::px("rect.height", tokens::FACE_MIN_HEIGHT),
    ));
    f.check(Check::new(
        FACE,
        "face-corner",
        "tf-empty",
        &face_empty,
        Expect::px("border-top-left-radius", tokens::CORNER_RADIUS),
    ));
    f.check(Check::new(
        FACE,
        "face-padding",
        "tf-empty",
        "#tf-empty",
        Expect::px("content.left", 16.0 + tokens::SIDE_PADDING),
    ));
    f.check(Check::new(
        TYPE,
        "value-type",
        "tf-value",
        "#tf-value",
        Expect::Type(tokens::VALUE_TYPE_ROLE),
    ));
    f.check(Check::new(
        TYPE,
        "label-rest-type",
        "tf-empty",
        label("tf-empty"),
        Expect::Type(tokens::VALUE_TYPE_ROLE),
    ));
    f.check(Check::new(
        TYPE,
        "label-float-type",
        "tf-value",
        label("tf-value"),
        Expect::Type(tokens::FLOATING_LABEL_TYPE_ROLE),
    ));
}

fn notch_cases(f: &mut Family) {
    let text = label("tf-value");
    f.check(Check::new(
        NOTCH,
        "label-no-fill",
        "tf-value",
        &text,
        Expect::Style {
            prop: "background-color",
            equals: "rgba(0, 0, 0, 0)",
        },
    ));
    // Points on the outline, inside the start padding of the floating label
    // (12 to 16 px of 280): no glyph is there, whatever the font.
    f.check(
        Check::new(
            NOTCH,
            "no-line-behind-label",
            "tf-value",
            outline("tf-value"),
            Expect::Pixels {
                points: &[(0.047, 0.005), (0.053, 0.005)],
                value: role("surface"),
                differs: false,
            },
        )
        .modes(SCHEMES),
    );
    for (id, pseudo) in [("edge-before", "::before"), ("edge-after", "::after")] {
        f.check(
            Check::new(
                NOTCH,
                id,
                "tf-value",
                outline("tf-value"),
                Expect::color("border-top-color", role("outline")),
            )
            .pseudo(pseudo),
        );
    }
    f.check(Check::new(
        NOTCH,
        "notch-open",
        "tf-value",
        format!("{} > .sm-text-field__notch", outline("tf-value")),
        Expect::px("border-top-width", 0.0),
    ));
    let long = format!("{} > .sm-text-field__notch", outline("tf-long"));
    f.check(Check::new(
        LONG,
        "long-notch-width",
        "tf-long",
        &long,
        Expect::Length {
            prop: "rect.width",
            px: 280.0 - 24.0,
            op: "max",
        },
    ));
    f.check(Check::new(
        LONG,
        "long-ellipsis",
        "tf-long",
        label("tf-long"),
        Expect::Style {
            prop: "text-overflow",
            equals: "ellipsis",
        },
    ));
    f.check(Check::new(
        LONG,
        "long-one-line",
        "tf-long",
        label("tf-long"),
        Expect::Length {
            prop: "rect.height",
            px: 16.0,
            op: "max",
        },
    ));
    f.check(
        Check::new(
            LONG,
            "long-label-inside",
            "tf-long",
            label("tf-long"),
            Expect::Length {
                prop: "rect.width",
                px: 280.0 - 24.0,
                op: "max",
            },
        )
        .modes(&[NARROW]),
    );
}

/// The browser filled an empty field: the label floats, as for a value.
fn autofill_cases(f: &mut Family) {
    let autofill = |check: Check, input: &str| check.state(State::Autofill).target(input);
    f.check(autofill(
        Check::new(
            NOTCH,
            "autofill-label-type",
            "tf-empty",
            label("tf-empty"),
            Expect::Type(tokens::FLOATING_LABEL_TYPE_ROLE),
        ),
        "#tf-empty",
    ));
    f.check(autofill(
        Check::new(
            NOTCH,
            "autofill-notch-open",
            "tf-empty",
            format!("{} > .sm-text-field__notch", outline("tf-empty")),
            Expect::at_least("rect.width", 30.0),
        ),
        "#tf-empty",
    ));
    // The same point shows no line. Chrome paints the input with its own
    // autofill color there, so the case compares with the line color.
    f.check(autofill(
        Check::new(
            NOTCH,
            "autofill-no-line",
            "tf-empty",
            outline("tf-empty"),
            Expect::Pixels {
                points: &[(0.047, 0.005), (0.053, 0.005)],
                value: role("outline"),
                differs: true,
            },
        ),
        "#tf-empty",
    ));
    for (id, selector) in [
        ("autofill-prefix", ".sm-text-field__prefix"),
        ("autofill-suffix", ".sm-text-field__suffix"),
    ] {
        f.check(autofill(
            Check::new(
                AFFIX,
                id,
                "tf-affix",
                selector,
                Expect::Style {
                    prop: "opacity",
                    equals: "1",
                },
            ),
            "#tf-affix",
        ));
    }
}

fn focus_cases(f: &mut Family) {
    for (at, name) in [(State::Focus, "focus"), (State::FocusHover, "focus-hover")] {
        let rule = if name == "focus" { NOTCH } else { FOCUS_HOVER };
        f.check(
            Check::new(
                rule,
                format!("{name}-outline"),
                "tf-value",
                outline("tf-value"),
                Expect::color("border-top-color", role("primary")),
            )
            .pseudo("::before")
            .state(at)
            .target("#tf-value")
            .modes(SCHEMES),
        );
        f.check(
            Check::new(
                rule,
                format!("{name}-label"),
                "tf-value",
                label("tf-value"),
                Expect::color("color", role("primary")),
            )
            .state(at)
            .target("#tf-value"),
        );
        f.check(
            Check::new(
                rule,
                format!("{name}-filled-line"),
                "tf-filled",
                face("tf-filled"),
                Expect::color("background-color", role("primary")),
            )
            .pseudo("::after")
            .state(at)
            .target("#tf-filled"),
        );
        f.check(
            Check::new(
                rule,
                format!("{name}-error-outline"),
                "tf-error",
                outline("tf-error"),
                Expect::color("border-top-color", role("error")),
            )
            .pseudo("::before")
            .state(at)
            .target("#tf-error"),
        );
    }
    for (id, px, at) in [
        ("rest-width", tokens::BORDER_WIDTH_REST, State::Rest),
        ("focus-width", tokens::BORDER_WIDTH_FOCUSED, State::Focus),
    ] {
        f.check(
            Check::new(
                WIDTH,
                id,
                "tf-filled",
                face("tf-filled"),
                Expect::px("height", px),
            )
            .pseudo("::after")
            .state(at)
            .target("#tf-filled"),
        );
        f.check(
            Check::new(
                NOTCH,
                format!("{id}-outlined"),
                "tf-value",
                outline("tf-value"),
                Expect::px("border-top-width", px),
            )
            .pseudo("::before")
            .state(at)
            .target("#tf-value"),
        );
    }
}

fn start_cases(f: &mut Family) {
    // The body padding is 16; the field is 280 wide; the RTL page is 800 wide.
    let ltr = 16.0 + tokens::LEADING_ICON_INSET;
    let rtl = 800.0 - ltr;
    f.check(Check::new(
        START,
        "value-start",
        "tf-icons",
        "#tf-icons",
        Expect::px("content.left", ltr),
    ));
    f.check(
        Check::new(
            START,
            "value-start-rtl",
            "tf-icons",
            "#tf-icons",
            Expect::px("content.right", rtl),
        )
        .modes(&[RTL]),
    );
    f.check(Check::new(
        MIRROR,
        "label-start",
        "tf-icons",
        label("tf-icons"),
        Expect::px("rect.left", ltr),
    ));
    f.check(
        Check::new(
            MIRROR,
            "label-start-rtl",
            "tf-icons",
            label("tf-icons"),
            Expect::px("rect.right", rtl),
        )
        .modes(&[RTL]),
    );
    f.check(Check::new(
        START,
        "prefix-start",
        "tf-affix",
        ".sm-text-field__prefix",
        Expect::px("rect.left", ltr),
    ));
    f.check(
        Check::new(
            MIRROR,
            "leading-before-label",
            "tf-icons",
            ".sm-text-field__icon--leading",
            Expect::Position {
                relation: Relation::Start,
                other: ".sm-text-field__label",
            },
        )
        .modes(&[LIGHT, RTL]),
    );
    f.check(
        Check::new(
            MIRROR,
            "trailing-after-label",
            "tf-icons",
            ".sm-text-field__icon--trailing",
            Expect::Position {
                relation: Relation::End,
                other: ".sm-text-field__label",
            },
        )
        .modes(&[LIGHT, RTL]),
    );
}

fn adornment_cases(f: &mut Family) {
    for (id, selector) in [
        ("prefix", ".sm-text-field__prefix"),
        ("suffix", ".sm-text-field__suffix"),
    ] {
        for (suffix, page, at, opacity) in [
            ("hidden", "tf-affix", State::Rest, "0"),
            ("shown-focus", "tf-affix", State::Focus, "1"),
            ("shown-value", "tf-affix-value", State::Rest, "1"),
        ] {
            let mut check = Check::new(
                AFFIX,
                format!("{id}-{suffix}"),
                page,
                selector,
                Expect::Style {
                    prop: "opacity",
                    equals: opacity,
                },
            )
            .state(at);
            if suffix == "shown-focus" {
                check = check.target("#tf-affix");
            }
            f.check(check);
        }
    }
    f.check(Check::new(
        AFFIX,
        "prefix-above",
        "tf-affix-above",
        ".sm-text-field__prefix",
        Expect::Style {
            prop: "opacity",
            equals: "1",
        },
    ));
    f.check(Check::new(
        AFFIX,
        "prefix-in-tree",
        "tf-affix",
        ".sm-text-field__prefix",
        Expect::Style {
            prop: "visibility",
            equals: "visible",
        },
    ));
    let trailing = ".sm-text-field__icon--trailing";
    f.check(
        Check::new(
            TRAILING,
            "invalid-trailing",
            "tf-error",
            trailing,
            Expect::color("color", role("error")),
        )
        .modes(SCHEMES),
    );
    f.check(
        Check::new(
            TRAILING,
            "invalid-trailing-hover",
            "tf-error",
            trailing,
            Expect::color("color", role("on-error-container")),
        )
        .state(State::Hover)
        .target("#tf-error")
        .modes(SCHEMES),
    );
    f.check(
        Check::new(
            TRAILING,
            "invalid-trailing-focus-hover",
            "tf-error",
            trailing,
            Expect::color("color", role("error")),
        )
        .state(State::FocusHover)
        .target("#tf-error"),
    );
    f.check(Check::new(
        TRAILING,
        "invalid-leading",
        "tf-error",
        ".sm-text-field__icon--leading",
        Expect::color("color", role("on-surface-variant")),
    ));
    f.check(Check::new(
        TRAILING_DISABLED,
        "disabled-trailing",
        "tf-disabled",
        trailing,
        Expect::color("color", role_at("on-surface", 0.38)),
    ));
    for (id, selector) in [("long-scroll", "html"), ("affix-scroll", "html")] {
        let page = if id == "long-scroll" {
            "tf-long"
        } else {
            "tf-affix-value"
        };
        f.check(
            Check::new(MIRROR, id, page, selector, Expect::NoSidewaysScroll).modes(&[NARROW, RTL]),
        );
    }
}

fn forced_cases(f: &mut Family) {
    let edge = |id: &'static str,
                page: &'static str,
                pseudo,
                prop,
                value: &str,
                at: State,
                f: &mut Family| {
        f.check(
            Check::new(
                FORCED_RULE,
                id,
                page,
                outline(page),
                Expect::color(prop, value),
            )
            .pseudo(pseudo)
            .state(at)
            .target(format!("#{page}"))
            .modes(&[FORCED_LIGHT]),
        );
    };
    edge(
        "forced-edge",
        "tf-value",
        "::before",
        "border-top-color",
        "CanvasText",
        State::Rest,
        f,
    );
    edge(
        "forced-edge-after",
        "tf-value",
        "::after",
        "border-top-color",
        "CanvasText",
        State::Rest,
        f,
    );
    edge(
        "forced-focus",
        "tf-value",
        "::before",
        "border-top-color",
        "CanvasText",
        State::Focus,
        f,
    );
    edge(
        "forced-disabled",
        "tf-disabled",
        "::before",
        "border-top-color",
        "GrayText",
        State::Rest,
        f,
    );
    for (id, px, at) in [
        ("forced-width", 1.0, State::Rest),
        ("forced-focus-width", 3.0, State::Focus),
    ] {
        f.check(
            Check::new(
                FORCED_RULE,
                id,
                "tf-value",
                outline("tf-value"),
                Expect::px("border-top-width", px),
            )
            .pseudo("::before")
            .state(at)
            .target("#tf-value")
            .modes(FORCED),
        );
    }
    f.check(
        Check::new(
            FORCED_RULE,
            "forced-open",
            "tf-value",
            face("tf-value"),
            Expect::px("border-top-width", 0.0),
        )
        .modes(FORCED),
    );
    f.check(
        Check::new(
            FORCED_RULE,
            "forced-filled-edge",
            "tf-filled",
            face("tf-filled"),
            Expect::color("border-top-color", "CanvasText"),
        )
        .modes(FORCED),
    );
    // Only the label shows the text; the notch copy stays unseen.
    f.check(
        Check::new(
            FORCED_RULE,
            "forced-notch-text",
            "tf-value",
            format!("{} > .sm-text-field__notch", outline("tf-value")),
            Expect::Style {
                prop: "color",
                equals: "rgba(0, 0, 0, 0)",
            },
        )
        .modes(FORCED),
    );
}

fn hit_cases(f: &mut Family) {
    for (id, page) in [("hit-plain", "tf-empty"), ("hit-icons", "tf-icons")] {
        let control: &'static str = if page == "tf-empty" {
            "#tf-empty"
        } else {
            "#tf-icons"
        };
        f.check(
            Check::new(
                HIT,
                id,
                page,
                face(page),
                Expect::Hit { control, min: None },
            )
            .modes(&[LIGHT, RTL]),
        );
    }
    for (id, page, part) in [
        ("click-prefix", "tf-affix-value", "#tf-affix-value-prefix"),
        ("click-suffix", "tf-affix-value", "#tf-affix-value-suffix"),
        (
            "click-trailing-icon",
            "tf-icons",
            "#tf-icons ~ .sm-text-field__icon--trailing",
        ),
    ] {
        let input: &'static str = if page == "tf-icons" {
            "#tf-icons"
        } else {
            "#tf-affix-value"
        };
        f.check(
            Check::new(HIT, id, page, input, Expect::Matches(":focus"))
                .before(Action::Click(part))
                .modes(&[LIGHT, RTL]),
        );
    }
    let dense_touch = Mode {
        touch: true,
        ..DENSE
    };
    f.check(
        Check::new(
            HIT,
            "touch-height",
            "tf-empty",
            face("tf-empty"),
            Expect::Length {
                prop: "rect.height",
                px: state::MIN_TOUCH_TARGET,
                op: "min",
            },
        )
        .modes(&[dense_touch]),
    );
}
