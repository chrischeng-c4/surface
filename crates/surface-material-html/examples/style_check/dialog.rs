//! dialog: the "Material rules" table of `docs/material-web/dialog.md`.
//! Escape, the `close` event on upgrade and the sampled fade are in
//! `scripts/elements-js-probe.mjs`.

use surface_material_html::{
    button, dialog, ButtonAction, ButtonAppearance, ButtonOptions, DialogOptions, Element, Node,
    Plain, SubmitAction,
};
use surface_material_tokens::{components::dialog as tokens, MaterialSymbol};

use crate::case::{
    role, Action, Check, Expect, Family, Mode, Relation, Rule, DARK, FORCED, LIGHT, NARROW, RTL,
    SCHEMES,
};

const CONTAINER: Rule =
    Rule::met("Container: surface-container-high, corner 28, width 280 to 560, padding 24");
const TYPE: Rule = Rule::met("Type and color: headline, text, icon and actions");
const MODAL: Rule = Rule::planned("Modal when the server renders it open");
const NO_SCRIPT: Rule = Rule::met("Without the script nothing changes");
const SCROLL: Rule = Rule::planned("Scrolling: only the supporting text and body scroll");
const LONG: Rule = Rule::planned("Long text: a long word breaks, no sideways scroll, actions wrap");
const ORDER: Rule = Rule::met("Right-to-left: header, text and action order mirror");
const FORCED_RULE: Rule = Rule::planned("Forced colors: edge 2 in CanvasText, no shadow");
const EXIT: Rule = Rule::planned("Exit motion: surface and backdrop fade out");
const EXIT_REDUCED: Rule = Rule::met("Exit motion: none under reduced motion");
const WINDOW: Rule = Rule::met("Narrow window: 16 from each side at 390 wide");

const SURFACE: &str = "#dlg .sm-dialog__surface";

fn text_button(id: &str, label: &str) -> Node<Plain> {
    let action = ButtonAction::Submit(SubmitAction::new());
    button(
        ButtonOptions::new(id, label, action)
            .appearance(ButtonAppearance::Text)
            .data("data-sm-dialog-close", "cancel"),
    )
    .expect("a valid button")
}

fn paragraph(text: &str) -> Node<Plain> {
    Element::new("p").text(text.to_owned()).into_node()
}

fn base() -> DialogOptions<'static, Plain> {
    DialogOptions::new("dlg", "Delete item?")
        .open(true)
        .supporting_text("This cannot be undone.")
        .action(vec![text_button("cancel", "Cancel")])
        .action(vec![text_button("ok", "Delete")])
}

fn build(options: DialogOptions<'_, Plain>) -> Node<Plain> {
    dialog(options).expect("a valid dialog")
}

fn pages(family: &mut Family) {
    family.page("dialog-basic", &[build(base())]);
    family.page_without_script("dialog-static", &[build(base())]);
    family.page(
        "dialog-icon",
        &[build(base().icon(MaterialSymbol::Delete).body(vec![
            paragraph("Shared links to the item stop working at once."),
        ]))],
    );
    let many: Vec<Node<Plain>> = (0..40)
        .map(|_| paragraph("This removes the item from the list for all members of the team."))
        .collect();
    family.page(
        "dialog-scroll",
        &[build(base().icon(MaterialSymbol::Delete).body(many))],
    );
    let word = "Donaudampfschifffahrtsgesellschaftskapit\u{e4}nsm\u{fc}tzenhalterbefestigung";
    let url = "https://example.com/aVeryLongPathWithoutASingleBreakInItAnywhereAtAll0123456789";
    family.page(
        "dialog-long",
        &[build(
            DialogOptions::new("dlg", word)
                .open(true)
                .supporting_text(url)
                .body(vec![paragraph(url)])
                .action(vec![text_button("a1", "Keep the item in the list for now")])
                .action(vec![text_button("a2", "Move the item to the archive")])
                .action(vec![text_button("a3", "Delete the item from the list")]),
        )],
    );
}

pub fn family() -> Family {
    let mut family = Family::new("dialog");
    pages(&mut family);
    container_cases(&mut family);
    type_cases(&mut family);
    modal_cases(&mut family);
    scroll_cases(&mut family);
    long_cases(&mut family);
    mode_cases(&mut family);
    family
}

fn container_cases(family: &mut Family) {
    let page = "dialog-basic";
    family.check(
        Check::new(
            CONTAINER,
            "container-color",
            page,
            SURFACE,
            Expect::color("background-color", role("surface-container-high")),
        )
        .modes(SCHEMES),
    );
    for (id, expect) in [
        (
            "corner",
            Expect::px("border-top-left-radius", tokens::CORNER_RADIUS),
        ),
        ("padding-top", Expect::px("padding-top", tokens::PADDING)),
        ("padding-side", Expect::px("padding-left", tokens::PADDING)),
        (
            "min-width",
            Expect::at_least("rect.width", tokens::MIN_WIDTH),
        ),
    ] {
        family.check(Check::new(CONTAINER, id, page, SURFACE, expect));
    }
    family.check(Check::new(
        CONTAINER,
        "max-width",
        "dialog-scroll",
        SURFACE,
        Expect::Length {
            prop: "rect.width",
            px: tokens::MAX_WIDTH,
            op: "max",
        },
    ));
}

fn type_cases(family: &mut Family) {
    let page = "dialog-icon";
    let parts: [(&str, &str, &str); 4] = [
        ("headline", ".sm-dialog__headline", "on-surface"),
        ("supporting", ".sm-dialog__supporting", "on-surface-variant"),
        ("icon", ".sm-dialog__icon", "secondary"),
        ("action", "#ok", "primary"),
    ];
    for (id, selector, name) in parts {
        family.check(
            Check::new(
                TYPE,
                format!("{id}-color"),
                page,
                selector,
                Expect::color("color", role(name)),
            )
            .modes(SCHEMES),
        );
    }
    for (id, selector, role) in [
        (
            "headline-type",
            ".sm-dialog__headline",
            tokens::TITLE_TYPE_ROLE,
        ),
        (
            "supporting-type",
            ".sm-dialog__supporting",
            tokens::BODY_TYPE_ROLE,
        ),
    ] {
        family.check(Check::new(TYPE, id, page, selector, Expect::Type(role)));
    }
    family.check(Check::new(
        TYPE,
        "icon-size",
        page,
        ".sm-dialog__icon svg",
        Expect::px("rect.width", tokens::ICON_SIZE),
    ));
}

fn modal_cases(family: &mut Family) {
    let page = "dialog-basic";
    family.check(Check::new(
        MODAL,
        "modal",
        page,
        "#dlg",
        Expect::Matches(":modal"),
    ));
    family.check(Check::new(
        MODAL,
        "focus-inside",
        page,
        "#dlg",
        Expect::Matches(":focus-within"),
    ));
    family.check(
        Check::new(
            MODAL,
            "backdrop",
            page,
            "#dlg",
            Expect::color(
                "background-color",
                "color-mix(in srgb, var(--md-sys-color-scrim) 32%, transparent)",
            ),
        )
        .pseudo("::backdrop"),
    );
    family.check(Check::new(
        NO_SCRIPT,
        "no-script-in-place",
        "dialog-static",
        "#dlg",
        Expect::Matches(":not(:modal)"),
    ));
    family.check(Check::new(
        NO_SCRIPT,
        "no-script-shown",
        "dialog-static",
        "#dlg",
        Expect::Style {
            prop: "display",
            equals: "block",
        },
    ));
}

fn scroll_cases(family: &mut Family) {
    let page = "dialog-scroll";
    let modes: &[Mode] = &[LIGHT, NARROW];
    for (id, selector) in [
        ("headline-in-view", ".sm-dialog__headline"),
        ("icon-in-view", ".sm-dialog__icon"),
        ("actions-in-view", ".sm-dialog__actions"),
    ] {
        family.check(
            Check::new(
                SCROLL,
                id,
                page,
                selector,
                Expect::Position {
                    relation: Relation::Inside,
                    other: SURFACE,
                },
            )
            .modes(modes),
        );
    }
    family.check(Check::new(
        SCROLL,
        "surface-does-not-scroll",
        page,
        SURFACE,
        Expect::Style {
            prop: "overflow-y",
            equals: "hidden",
        },
    ));
    family.check(Check::new(
        SCROLL,
        "content-scrolls",
        page,
        ".sm-dialog__content",
        Expect::Style {
            prop: "overflow-y",
            equals: "auto",
        },
    ));
}

fn long_cases(family: &mut Family) {
    let page = "dialog-long";
    let narrow_rtl = Mode {
        rtl: true,
        ..NARROW
    };
    let modes: &[Mode] = &[LIGHT, NARROW, narrow_rtl];
    for (id, selector) in [
        ("surface-scroll", SURFACE),
        ("content-scroll", ".sm-dialog__content"),
    ] {
        family.check(Check::new(LONG, id, page, selector, Expect::NoSidewaysScroll).modes(modes));
    }
    for (id, selector) in [
        ("headline-inside", ".sm-dialog__headline"),
        ("supporting-inside", ".sm-dialog__supporting"),
        ("first-action-inside", "#a1"),
        ("last-action-inside", "#a3"),
    ] {
        family.check(
            Check::new(
                LONG,
                id,
                page,
                selector,
                Expect::Position {
                    relation: Relation::Inside,
                    other: SURFACE,
                },
            )
            .modes(modes),
        );
    }
    family.check(
        Check::new(
            LONG,
            "actions-wrap",
            page,
            "#a1",
            Expect::Position {
                relation: Relation::Apart,
                other: "#a3",
            },
        )
        .modes(modes),
    );
}

fn mode_cases(family: &mut Family) {
    let page = "dialog-basic";
    family.check(
        Check::new(
            ORDER,
            "action-order",
            page,
            "#ok",
            Expect::Position {
                relation: Relation::End,
                other: "#cancel",
            },
        )
        .modes(&[LIGHT, RTL]),
    );
    family.check(
        Check::new(
            ORDER,
            "text-direction",
            page,
            ".sm-dialog__headline",
            Expect::Style {
                prop: "direction",
                equals: "rtl",
            },
        )
        .modes(&[RTL]),
    );
    for (id, expect) in [
        ("forced-edge-width", Expect::px("border-top-width", 2.0)),
        (
            "forced-edge-color",
            Expect::color("border-top-color", "CanvasText"),
        ),
        (
            "forced-shadow",
            Expect::Style {
                prop: "box-shadow",
                equals: "none",
            },
        ),
    ] {
        family.check(Check::new(FORCED_RULE, id, page, SURFACE, expect).modes(FORCED));
    }
    let motion = Mode {
        motion: true,
        ..LIGHT
    };
    let dark_motion = Mode {
        motion: true,
        ..DARK
    };
    family.check(
        Check::new(
            EXIT,
            "closing-still-shown",
            page,
            "#dlg",
            Expect::Style {
                prop: "display",
                equals: "block",
            },
        )
        .before(Action::Click("#cancel"))
        .modes(&[motion, dark_motion]),
    );
    family.check(
        Check::new(
            EXIT_REDUCED,
            "closed-at-once",
            page,
            "#dlg",
            Expect::Style {
                prop: "display",
                equals: "none",
            },
        )
        .before(Action::Click("#cancel")),
    );
    for (id, expect) in [
        ("left", Expect::at_least("rect.left", 16.0)),
        (
            "right",
            Expect::Length {
                prop: "rect.right",
                px: 390.0 - 16.0,
                op: "max",
            },
        ),
    ] {
        family.check(
            Check::new(WINDOW, format!("narrow-{id}"), page, SURFACE, expect).modes(&[NARROW]),
        );
    }
}
