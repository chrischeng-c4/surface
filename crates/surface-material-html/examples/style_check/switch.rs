//! switch: the "Material rules" table of `docs/material-web/selection.md`.

use surface_material_html::{switch, Node, Plain, SwitchOptions};
use surface_material_tokens::components::{state, switch as tokens};

use crate::case::{
    role, role_at, Check, Expect, Family, Relation, Rule, State, FORCED, LIGHT, NARROW, RTL,
    SCHEMES, TOUCH,
};

const SIZES: Rule = Rule::met("Track 52 x 32, outline 2; handle 16 off, 24 on");
const PRESSED: Rule = Rule::met("Pressed handle 28; reduced motion: only the 100 ms opacity fade");
const LAYER: Rule = Rule::met("State layer: 40 round, on the handle, 8/10/10%");
const HANDLE: Rule =
    Rule::met("Handle on hover, focus, pressed: on-surface-variant, primary-container");
const REST: Rule = Rule::met("Rest colors");
const DISABLED: Rule = Rule::met("Disabled colors, off and on");
const BOTH: Rule = Rule::met("Focus with hover: ring stays, focus opacity");
const MIRROR: Rule = Rule::met("Right-to-left: the handle travels the other way");
const MIRROR_LAYER: Rule = Rule::met("Right-to-left: the layer travels with the handle");
const FORCED_ON: Rule = Rule::met("Forced colors: off ButtonText, on Highlight");
const FORCED_DISABLED: Rule = Rule::met("Forced colors: disabled GrayText");
const LONG: Rule = Rule::met("Long label wraps; control keeps 52 x 32");
const HIT: Rule = Rule::met("Hit area: control and label toggle; 48 on touch");

const LONG_LABEL: &str = "Receive a weekly summary of everything that changed in your projects, including anAddressWithoutAnySpaceThatMustBreak";

fn page(family: &mut Family, id: &'static str, options: SwitchOptions<'static, Plain>) {
    let node: Vec<Node<Plain>> = switch(options).into_iter().collect();
    family.page(id, &node);
}

fn options(id: &'static str) -> SwitchOptions<'static, Plain> {
    SwitchOptions::new(id, id, "Wi-Fi")
}

fn track(id: &str) -> String {
    format!("#{id} + .sm-switch__track")
}

fn thumb(id: &str) -> String {
    format!("#{id} + .sm-switch__track > .sm-switch__thumb")
}

pub fn family() -> Family {
    let mut f = Family::new("switch");
    page(&mut f, "sw-off", options("sw-off"));
    page(&mut f, "sw-on", options("sw-on").checked(true));
    page(&mut f, "sw-off-dis", options("sw-off-dis").disabled(true));
    page(
        &mut f,
        "sw-on-dis",
        options("sw-on-dis").checked(true).disabled(true),
    );
    page(
        &mut f,
        "sw-long",
        SwitchOptions::new("sw-long", "sw-long", LONG_LABEL),
    );
    size_cases(&mut f);
    state_cases(&mut f);
    color_cases(&mut f);
    direction_cases(&mut f);
    forced_cases(&mut f);
    long_cases(&mut f);
    f
}

fn size_cases(f: &mut Family) {
    for (id, page, d) in [
        ("off", "sw-off", tokens::THUMB_OFF_DIAMETER),
        ("on", "sw-on", tokens::THUMB_ON_DIAMETER),
    ] {
        f.check(Check::new(
            SIZES,
            format!("handle-{id}"),
            page,
            thumb(page),
            Expect::px("width", d),
        ));
        f.check(
            Check::new(
                PRESSED,
                format!("pressed-{id}"),
                page,
                thumb(page),
                Expect::px("width", tokens::THUMB_PRESSED_DIAMETER),
            )
            .state(State::Pressed)
            .target(format!("#{page}")),
        );
    }
    f.check(Check::new(
        SIZES,
        "track-width",
        "sw-off",
        track("sw-off"),
        Expect::px("rect.width", tokens::TRACK_WIDTH),
    ));
    f.check(Check::new(
        SIZES,
        "track-height",
        "sw-off",
        track("sw-off"),
        Expect::px("rect.height", tokens::TRACK_HEIGHT),
    ));
    f.check(Check::new(
        SIZES,
        "track-outline",
        "sw-off",
        track("sw-off"),
        Expect::px("border-top-width", tokens::TRACK_OUTLINE_WIDTH),
    ));
    f.check(Check::new(
        PRESSED,
        "reduced-motion",
        "sw-off",
        thumb("sw-off"),
        Expect::Style {
            prop: "transition-property",
            equals: "opacity",
        },
    ));
    f.check(Check::new(
        PRESSED,
        "reduced-motion-duration",
        "sw-off",
        thumb("sw-off"),
        Expect::Style {
            prop: "transition-duration",
            equals: "0.1s",
        },
    ));
}

fn state_cases(f: &mut Family) {
    let layer = |id: String, page: &'static str, expect: Expect, at: State| {
        Check::new(LAYER, id, page, thumb(page), expect)
            .pseudo("::before")
            .state(at)
            .target(format!("#{page}"))
    };
    for (on, page, color, handle, offset) in [
        ("off", "sw-off", "on-surface", "on-surface-variant", -12.0),
        ("on", "sw-on", "primary", "primary-container", -8.0),
    ] {
        f.check(layer(
            format!("layer-{on}-size"),
            page,
            Expect::px("width", tokens::STATE_LAYER_SIZE),
            State::Hover,
        ));
        f.check(layer(
            format!("layer-{on}-center"),
            page,
            Expect::px("left", offset),
            State::Hover,
        ));
        f.check(layer(
            format!("layer-{on}-rest"),
            page,
            Expect::Style {
                prop: "opacity",
                equals: "0",
            },
            State::Rest,
        ));
        for (name, at, opacity) in [
            ("hover", State::Hover, "0.08"),
            ("focus", State::Focus, "0.1"),
            ("pressed", State::Pressed, "0.1"),
        ] {
            f.check(layer(
                format!("layer-{on}-{name}"),
                page,
                Expect::Style {
                    prop: "opacity",
                    equals: opacity,
                },
                at,
            ));
            f.check(
                layer(
                    format!("layer-{on}-{name}-color"),
                    page,
                    Expect::color("background-color", role(color)),
                    at,
                )
                .modes(&[LIGHT]),
            );
            f.check(
                Check::new(
                    HANDLE,
                    format!("handle-{on}-{name}"),
                    page,
                    thumb(page),
                    Expect::color("background-color", role(handle)),
                )
                .state(at)
                .target(format!("#{page}")),
            );
        }
    }
    f.check(layer(
        "layer-disabled".into(),
        "sw-off-dis",
        Expect::Style {
            prop: "opacity",
            equals: "0",
        },
        State::Hover,
    ));
    f.check(
        Check::new(
            BOTH,
            "both-opacity",
            "sw-off",
            thumb("sw-off"),
            Expect::Style {
                prop: "opacity",
                equals: "0.1",
            },
        )
        .pseudo("::before")
        .state(State::FocusHover)
        .target("#sw-off"),
    );
    f.check(
        Check::new(
            BOTH,
            "both-ring",
            "sw-off",
            track("sw-off"),
            Expect::px("outline-width", 3.0),
        )
        .state(State::FocusHover)
        .target("#sw-off"),
    );
}

fn color_cases(f: &mut Family) {
    let rows: [(Rule, &str, &'static str, String, &'static str, String); 9] = [
        (
            REST,
            "off-track",
            "sw-off",
            track("sw-off"),
            "background-color",
            role("surface-container-highest"),
        ),
        (
            REST,
            "off-outline",
            "sw-off",
            track("sw-off"),
            "border-top-color",
            role("outline"),
        ),
        (
            REST,
            "off-handle",
            "sw-off",
            thumb("sw-off"),
            "background-color",
            role("outline"),
        ),
        (
            REST,
            "on-track",
            "sw-on",
            track("sw-on"),
            "background-color",
            role("primary"),
        ),
        (
            REST,
            "on-handle",
            "sw-on",
            thumb("sw-on"),
            "background-color",
            role("on-primary"),
        ),
        (
            DISABLED,
            "off-dis-outline",
            "sw-off-dis",
            track("sw-off-dis"),
            "border-top-color",
            role_at("on-surface", 0.12),
        ),
        (
            DISABLED,
            "off-dis-handle",
            "sw-off-dis",
            thumb("sw-off-dis"),
            "background-color",
            role_at("on-surface", 0.38),
        ),
        (
            DISABLED,
            "on-dis-track",
            "sw-on-dis",
            track("sw-on-dis"),
            "background-color",
            role_at("on-surface", 0.12),
        ),
        (
            DISABLED,
            "on-dis-handle",
            "sw-on-dis",
            thumb("sw-on-dis"),
            "background-color",
            role("surface"),
        ),
    ];
    for (rule, id, page, selector, prop, value) in rows {
        let modes = if id.contains("dis") {
            &SCHEMES[..1]
        } else {
            SCHEMES
        };
        f.check(Check::new(rule, id, page, selector, Expect::color(prop, value)).modes(modes));
    }
}

fn direction_cases(f: &mut Family) {
    // Body padding 16, page 800 wide, track 52.
    for (id, page, ltr, rtl) in [("off", "sw-off", 24.0, 760.0), ("on", "sw-on", 40.0, 736.0)] {
        f.check(Check::new(
            MIRROR,
            format!("handle-x-{id}"),
            page,
            thumb(page),
            Expect::px("rect.left", ltr),
        ));
        f.check(
            Check::new(
                MIRROR,
                format!("handle-x-{id}-rtl"),
                page,
                thumb(page),
                Expect::px("rect.left", rtl),
            )
            .modes(&[RTL]),
        );
    }
    // Pressed, the 28 handle keeps its center: 16 from the start when off,
    // 36 when on.
    for (id, page, ltr, rtl) in [("off", "sw-off", 18.0, 754.0), ("on", "sw-on", 38.0, 734.0)] {
        for (suffix, left, mode) in [("", ltr, LIGHT), ("-rtl", rtl, RTL)] {
            f.check(
                Check::new(
                    MIRROR,
                    format!("pressed-x-{id}{suffix}"),
                    page,
                    thumb(page),
                    Expect::px("rect.left", left),
                )
                .state(State::Pressed)
                .target(format!("#{page}"))
                .modes(&[mode]),
            );
        }
    }
    f.check(
        Check::new(
            MIRROR_LAYER,
            "layer-rtl",
            "sw-off",
            thumb("sw-off"),
            Expect::px("left", -12.0),
        )
        .pseudo("::before")
        .state(State::Hover)
        .target("#sw-off")
        .modes(&[RTL]),
    );
}

fn forced_cases(f: &mut Family) {
    let rows: [(Rule, &str, &'static str, String, &'static str, &str); 9] = [
        (
            FORCED_ON,
            "forced-off-edge",
            "sw-off",
            track("sw-off"),
            "border-top-color",
            "ButtonText",
        ),
        (
            FORCED_ON,
            "forced-off-handle",
            "sw-off",
            thumb("sw-off"),
            "background-color",
            "ButtonText",
        ),
        (
            FORCED_ON,
            "forced-on-edge",
            "sw-on",
            track("sw-on"),
            "border-top-color",
            "Highlight",
        ),
        (
            FORCED_ON,
            "forced-on-handle",
            "sw-on",
            thumb("sw-on"),
            "background-color",
            "Highlight",
        ),
        (
            FORCED_DISABLED,
            "forced-off-dis-edge",
            "sw-off-dis",
            track("sw-off-dis"),
            "border-top-color",
            "GrayText",
        ),
        (
            FORCED_DISABLED,
            "forced-off-dis-handle",
            "sw-off-dis",
            thumb("sw-off-dis"),
            "background-color",
            "GrayText",
        ),
        (
            FORCED_DISABLED,
            "forced-on-dis-edge",
            "sw-on-dis",
            track("sw-on-dis"),
            "border-top-color",
            "GrayText",
        ),
        (
            FORCED_DISABLED,
            "forced-on-dis-handle",
            "sw-on-dis",
            thumb("sw-on-dis"),
            "background-color",
            "GrayText",
        ),
        (
            FORCED_DISABLED,
            "forced-dis-label",
            "sw-off-dis",
            ".sm-switch__label".to_string(),
            "color",
            "GrayText",
        ),
    ];
    for (rule, id, page, selector, prop, value) in rows {
        let modes = if id.contains("dis") {
            &FORCED[..1]
        } else {
            FORCED
        };
        f.check(Check::new(rule, id, page, selector, Expect::color(prop, value)).modes(modes));
    }
}

fn long_cases(f: &mut Family) {
    f.check(
        Check::new(
            LONG,
            "long-wraps",
            "sw-long",
            ".sm-switch__label",
            Expect::at_least("rect.height", 48.0),
        )
        .modes(&[NARROW]),
    );
    f.check(
        Check::new(
            LONG,
            "long-scroll",
            "sw-long",
            "html",
            Expect::NoSidewaysScroll,
        )
        .modes(&[NARROW]),
    );
    f.check(
        Check::new(
            LONG,
            "long-track-width",
            "sw-long",
            track("sw-long"),
            Expect::px("rect.width", tokens::TRACK_WIDTH),
        )
        .modes(&[NARROW]),
    );
    f.check(
        Check::new(
            LONG,
            "long-beside",
            "sw-long",
            ".sm-switch__label",
            Expect::Position {
                relation: Relation::End,
                other: ".sm-switch__control",
            },
        )
        .modes(&[NARROW]),
    );
    for (id, selector, control) in [
        ("hit-control", ".sm-switch__control", "#sw-off"),
        ("hit-label", ".sm-switch__label", ".sm-switch__label"),
    ] {
        f.check(Check::new(
            HIT,
            id,
            "sw-off",
            selector,
            Expect::Hit { control, min: None },
        ));
    }
    f.check(
        Check::new(
            HIT,
            "hit-touch",
            "sw-off",
            ".sm-switch__control",
            Expect::Hit {
                control: "#sw-off",
                min: Some(state::MIN_TOUCH_TARGET),
            },
        )
        .modes(&[TOUCH]),
    );
}
