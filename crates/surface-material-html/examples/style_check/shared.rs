//! The shared rules of `docs/md3-ux-contract.md` that need the same check in
//! more than one family: contrast, and the hit area on touch. The cases use the
//! pages of the families, so this module comes after them in the list.

use surface_material_tokens::components::state;

use crate::case::{Check, Expect, Family, Mode, Rule, DENSE, FORCED, SCHEMES, TOUCH};

const CONTRAST: Rule = Rule::met("Shared: labels and actions are at least 4.5:1");
const FORCED_RULE: Rule = Rule::met("Shared: forced colors, disabled uses GrayText");
const HIT: Rule = Rule::met("Shared: hit area at least 48 x 48 on touch");

/// Id, page and element of an enabled label or action.
const TEXTS: &[(&str, &str, &str)] = &[
    (
        "field-label",
        "tf-value",
        "#tf-value ~ .sm-text-field__label",
    ),
    ("field-value", "tf-value", "#tf-value"),
    ("field-error", "tf-error", ".sm-text-field__support"),
    ("switch-label", "sw-off", ".sm-switch__label"),
    ("dialog-headline", "dialog-basic", ".sm-dialog__headline"),
    ("dialog-text", "dialog-basic", ".sm-dialog__supporting"),
    ("dialog-action", "dialog-basic", "#ok"),
    ("menu-item", "menu-basic", ".sm-menu__item-label"),
    (
        "menu-trailing",
        "menu-basic",
        ".sm-menu__item-trailing-text",
    ),
    ("tab-active", "tabs-primary", "#t-tab-one .sm-tabs__label"),
    ("tab-inactive", "tabs-primary", "#t-tab-two .sm-tabs__label"),
    ("list-headline", "list-basic", "#one .sm-list__headline"),
    ("list-supporting", "list-basic", "#one .sm-list__supporting"),
];

/// Id, page, the element whose box is tested and the control that it runs.
const TARGETS: &[(&str, &str, &str, &str)] = &[
    ("dialog-action", "dialog-basic", "#ok", "#ok"),
    ("dialog-short-action", "dialog-basic", "#cancel", "#cancel"),
    (
        "menu-item",
        "menu-basic",
        ".sm-menu__item",
        ".sm-menu__item",
    ),
    ("tab", "tabs-primary", "#t-tab-one", "#t-tab-one"),
    (
        "list-row",
        "list-basic",
        "#one .sm-list__row",
        "#one .sm-list__action",
    ),
    ("tooltip-trigger", "tip-short", "#go", "#go"),
];

pub fn family() -> Family {
    let mut family = Family::new("shared");
    for (id, page, selector) in TEXTS {
        family.check(
            Check::new(
                CONTRAST,
                format!("contrast-{id}"),
                page,
                *selector,
                Expect::Contrast(4.5),
            )
            .modes(SCHEMES),
        );
    }
    family.check(
        Check::new(
            FORCED_RULE,
            "forced-list-disabled",
            "list-basic",
            "#off .sm-list__headline",
            Expect::color("color", "GrayText"),
        )
        .modes(FORCED),
    );
    let dense_touch = Mode {
        touch: true,
        ..DENSE
    };
    for (id, page, selector, control) in TARGETS {
        family.check(
            Check::new(
                HIT,
                format!("hit-{id}"),
                page,
                *selector,
                Expect::Hit {
                    control,
                    min: Some(state::MIN_TOUCH_TARGET),
                },
            )
            .modes(&[TOUCH, dense_touch]),
        );
    }
    family
}
