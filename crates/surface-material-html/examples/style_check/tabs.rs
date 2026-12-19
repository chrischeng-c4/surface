//! tabs: the "Material rules" table of `docs/material-web/tabs.md`. Arrow keys
//! are in `scripts/elements-js-probe.mjs`.

use surface_material_html::{tabs, Element, Node, Plain, TabItem, TabsAppearance, TabsOptions};
use surface_material_tokens::{
    components::{state, tabs as tokens},
    MaterialSymbol,
};

use crate::case::{
    role, role_at, Action, Check, Expect, Family, Mode, Relation, Rule, State, DENSE, FORCED,
    LIGHT, NARROW, RTL, SCHEMES,
};

const HEIGHT: Rule = Rule::met("Height: 48");
const HEIGHT_ICON: Rule = Rule::planned("Height: 64 with icon and label");
const PRIMARY: Rule = Rule::planned(
    "Primary indicator: content width less 2 on each side, at least 24; 3 high, top corners 3",
);
const SECONDARY: Rule = Rule::met("Secondary indicator: the full tab width, 2 high");
const DIVIDER: Rule = Rule::planned("Divider: 1 in outline-variant");
const COLORS: Rule = Rule::met("Colors: active primary, inactive on-surface-variant at rest");
const COLORS_STATE: Rule = Rule::planned("Colors: inactive on-surface under hover, focus or press");
const LAYERS: Rule = Rule::planned("State layers: hover 8%, focus 10%, pressed 10%");
const FOCUS_HOVER: Rule =
    Rule::planned("Focus with hover: ring 3 inside the tab, layer at the focus opacity");
const DISABLED: Rule = Rule::met("Disabled: on-surface 38%, no layer");
const LONG: Rule = Rule::met("Long labels: one line; the row scrolls, the page does not at 390");
const ORDER: Rule = Rule::met("Right-to-left: order mirrors");
const FORCED_RULE: Rule =
    Rule::planned("Forced colors: indicator Highlight, divider CanvasText, disabled GrayText");

const ACTIVE: &str = "#t-tab-one";
const INACTIVE: &str = "#t-tab-two";
const DISABLED_TAB: &str = "#t-tab-off";

fn panel() -> Vec<Node<Plain>> {
    vec![Element::new("p").text("Panel".to_owned()).into_node()]
}

fn item(id: &'static str, label: &'static str) -> TabItem<'static, Plain> {
    TabItem::new(id, label, panel())
}

fn build(appearance: TabsAppearance, items: Vec<TabItem<'static, Plain>>) -> Node<Plain> {
    tabs(
        TabsOptions::new("t", "Settings")
            .appearance(appearance)
            .tabs(items),
    )
    .expect("valid tabs")
}

fn standard() -> Vec<TabItem<'static, Plain>> {
    vec![
        item("one", "General"),
        item("two", "Billing").badge("2"),
        item("off", "Team").disabled(true),
    ]
}

fn pages(family: &mut Family) {
    family.page(
        "tabs-primary",
        &[build(TabsAppearance::Primary, standard())],
    );
    family.page(
        "tabs-secondary",
        &[build(TabsAppearance::Secondary, standard())],
    );
    family.page(
        "tabs-icon",
        &[build(
            TabsAppearance::Primary,
            vec![
                item("one", "Home").icon(MaterialSymbol::Home),
                item("two", "Person").icon(MaterialSymbol::Person),
            ],
        )],
    );
    family.page(
        "tabs-tiny",
        &[build(
            TabsAppearance::Primary,
            vec![item("one", "i"), item("two", "j")],
        )],
    );
    family.page(
        "tabs-long",
        &[build(
            TabsAppearance::Primary,
            vec![
                item("one", "Notification preferences"),
                item("two", "Billing and invoices history"),
                item("three", "Members of the organization"),
            ],
        )],
    );
}

pub fn family() -> Family {
    let mut family = Family::new("tabs");
    pages(&mut family);
    size_cases(&mut family);
    indicator_cases(&mut family);
    color_cases(&mut family);
    layer_cases(&mut family);
    mode_cases(&mut family);
    family
}

fn size_cases(family: &mut Family) {
    for (rule, id, page, mode, height) in [
        (HEIGHT, "height", "tabs-primary", LIGHT, tokens::HEIGHT),
        (
            HEIGHT,
            "height-dense",
            "tabs-primary",
            DENSE,
            tokens::MIN_VISUAL_HEIGHT,
        ),
        (
            HEIGHT_ICON,
            "height-icon",
            "tabs-icon",
            LIGHT,
            tokens::ICON_LABEL_HEIGHT,
        ),
        (
            HEIGHT_ICON,
            "height-icon-dense",
            "tabs-icon",
            DENSE,
            tokens::ICON_LABEL_MIN_VISUAL_HEIGHT,
        ),
    ] {
        family.check(
            Check::new(rule, id, page, ACTIVE, Expect::px("rect.height", height)).modes(&[mode]),
        );
    }
}

fn indicator_cases(family: &mut Family) {
    let indicator = "#t-tab-one .sm-tabs__indicator";
    let content = "#t-tab-one .sm-tabs__content";
    for (suffix, page) in [("label", "tabs-primary"), ("icon", "tabs-icon")] {
        for (part, prop) in [("left", "left"), ("right", "right")] {
            family.check(
                Check::new(
                    PRIMARY,
                    format!("indicator-{suffix}-inset-{part}"),
                    page,
                    indicator,
                    Expect::px(prop, tokens::PRIMARY_INDICATOR_INSET),
                )
                .modes(&[LIGHT, RTL]),
            );
        }
        family.check(Check::new(
            PRIMARY,
            format!("indicator-{suffix}-under-content"),
            page,
            indicator,
            Expect::Position {
                relation: Relation::Inside,
                other: content,
            },
        ));
    }
    family.check(Check::new(
        PRIMARY,
        "indicator-minimum",
        "tabs-tiny",
        indicator,
        Expect::px("rect.width", tokens::PRIMARY_INDICATOR_MIN_WIDTH),
    ));
    for (id, expect) in [
        (
            "indicator-height",
            Expect::px("rect.height", tokens::PRIMARY_INDICATOR_HEIGHT),
        ),
        (
            "indicator-corner",
            Expect::px(
                "border-top-left-radius",
                tokens::PRIMARY_INDICATOR_CORNER_RADIUS,
            ),
        ),
        (
            "indicator-color",
            Expect::color("background-color", role("primary")),
        ),
    ] {
        family.check(Check::new(PRIMARY, id, "tabs-primary", indicator, expect));
    }
    for (id, expect) in [
        ("secondary-left", Expect::px("left", 0.0)),
        ("secondary-right", Expect::px("right", 0.0)),
        (
            "secondary-height",
            Expect::px("rect.height", tokens::SECONDARY_INDICATOR_HEIGHT),
        ),
    ] {
        family.check(Check::new(
            SECONDARY,
            id,
            "tabs-secondary",
            indicator,
            expect,
        ));
    }
}

fn color_cases(family: &mut Family) {
    family.check(
        Check::new(
            DIVIDER,
            "divider-color",
            "tabs-primary",
            ".sm-tabs__list",
            Expect::color("border-bottom-color", role("outline-variant")),
        )
        .modes(SCHEMES),
    );
    family.check(Check::new(
        DIVIDER,
        "divider-width",
        "tabs-primary",
        ".sm-tabs__list",
        Expect::px("border-bottom-width", 1.0),
    ));
    for (id, page, selector, name) in [
        ("active-color", "tabs-primary", ACTIVE, "primary"),
        (
            "secondary-active-color",
            "tabs-secondary",
            ACTIVE,
            "on-surface",
        ),
        (
            "inactive-color",
            "tabs-primary",
            INACTIVE,
            "on-surface-variant",
        ),
    ] {
        family.check(
            Check::new(
                COLORS,
                id,
                page,
                selector,
                Expect::color("color", role(name)),
            )
            .modes(SCHEMES),
        );
    }
    for (id, at) in [
        ("inactive-hover-color", State::Hover),
        ("inactive-pressed-color", State::Pressed),
    ] {
        family.check(
            Check::new(
                COLORS_STATE,
                id,
                "tabs-primary",
                INACTIVE,
                Expect::color("color", role("on-surface")),
            )
            .state(at)
            .modes(SCHEMES),
        );
    }
}

fn layer_cases(family: &mut Family) {
    let page = "tabs-primary";
    for (id, selector, at, opacity, name) in [
        ("active-hover", ACTIVE, State::Hover, "0.08", "primary"),
        ("active-pressed", ACTIVE, State::Pressed, "0.1", "primary"),
        ("active-focus", ACTIVE, State::Focus, "0.1", "primary"),
        (
            "inactive-hover",
            INACTIVE,
            State::Hover,
            "0.08",
            "on-surface",
        ),
        (
            "inactive-pressed",
            INACTIVE,
            State::Pressed,
            "0.1",
            "on-surface",
        ),
    ] {
        family.check(
            Check::new(
                LAYERS,
                format!("{id}-opacity"),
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
        family.check(
            Check::new(
                LAYERS,
                format!("{id}-color"),
                page,
                selector,
                Expect::color("background-color", role(name)),
            )
            .pseudo("::before")
            .state(at)
            .modes(SCHEMES),
        );
    }
    family.check(
        Check::new(
            FOCUS_HOVER,
            "focus-hover-layer",
            page,
            ACTIVE,
            Expect::Style {
                prop: "opacity",
                equals: "0.1",
            },
        )
        .pseudo("::before")
        .state(State::FocusHover),
    );
    for (id, expect) in [
        (
            "focus-hover-ring-width",
            Expect::px("outline-width", state::FOCUS_RING_WIDTH),
        ),
        (
            "focus-hover-ring-inside",
            Expect::px("outline-offset", -state::FOCUS_RING_WIDTH),
        ),
    ] {
        family.check(Check::new(FOCUS_HOVER, id, page, ACTIVE, expect).state(State::FocusHover));
    }
    family.check(
        Check::new(
            DISABLED,
            "disabled-color",
            page,
            DISABLED_TAB,
            Expect::color("color", role_at("on-surface", 0.38)),
        )
        .modes(SCHEMES),
    );
    family.check(
        Check::new(
            DISABLED,
            "disabled-no-layer",
            page,
            DISABLED_TAB,
            Expect::Style {
                prop: "opacity",
                equals: "0",
            },
        )
        .pseudo("::before")
        .state(State::Hover),
    );
}

fn mode_cases(family: &mut Family) {
    let narrow_rtl = Mode {
        rtl: true,
        ..NARROW
    };
    let modes: &[Mode] = &[NARROW, narrow_rtl];
    family.check(
        Check::new(
            LONG,
            "page-scroll",
            "tabs-long",
            "html",
            Expect::NoSidewaysScroll,
        )
        .modes(modes),
    );
    family.check(
        Check::new(
            LONG,
            "one-line",
            "tabs-long",
            "#t-tab-three .sm-tabs__label",
            Expect::px("rect.height", 20.0),
        )
        .modes(modes),
    );
    family.check(
        Check::new(
            ORDER,
            "order",
            "tabs-primary",
            INACTIVE,
            Expect::Position {
                relation: Relation::End,
                other: ACTIVE,
            },
        )
        .modes(&[LIGHT, RTL]),
    );
    for (id, selector, prop, system) in [
        (
            "forced-indicator",
            "#t-tab-one .sm-tabs__indicator",
            "background-color",
            "Highlight",
        ),
        (
            "forced-divider",
            ".sm-tabs__list",
            "border-bottom-color",
            "CanvasText",
        ),
        ("forced-disabled", DISABLED_TAB, "color", "GrayText"),
    ] {
        family.check(
            Check::new(
                FORCED_RULE,
                id,
                "tabs-primary",
                selector,
                Expect::color(prop, system),
            )
            .modes(FORCED),
        );
    }
    // Selecting with the keyboard keeps the indicator on the content.
    family.check(
        Check::new(
            PRIMARY,
            "indicator-after-arrow",
            "tabs-primary",
            "#t-tab-two .sm-tabs__indicator",
            Expect::color("background-color", role("primary")),
        )
        .before(Action::Press("Tab"))
        .before(Action::Press("ArrowRight")),
    );
}
