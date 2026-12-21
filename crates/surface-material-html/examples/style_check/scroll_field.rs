//! The column of a scroll field: the "Behavior and keyboard" table of
//! `docs/material-web/inputs-extended.md`.

use surface_material_html::{scroll_field, Node, Plain, ScrollFieldKind, ScrollFieldOptions};

use crate::case::{Check, Expect, Family, Rule};

const COLUMN: Rule = Rule::met("Scroll field column: the page does not move at its ends");
const DISABLED: Rule = Rule::met("Scroll field column, disabled: no scroll selection");
const NO_SCRIPT: Rule = Rule::met("Without the script: no column and no step buttons");

fn node(id: &'static str, disabled: bool) -> Vec<Node<Plain>> {
    let kind = ScrollFieldKind::Numeric {
        min: 0,
        max: 100,
        step: 1,
        value: 50,
        unit: None,
    };
    let options = ScrollFieldOptions::<Plain>::new(id, "v", "Minutes", kind).disabled(disabled);
    scroll_field(options).into_iter().collect()
}

pub fn family() -> Family {
    let mut f = Family::new("scroll-field");
    f.page("scroll-on", &node("on", false));
    f.page("scroll-off", &node("off", true));
    f.page_without_script("scroll-plain", &node("plain", false));
    for (rule, name, page, selector, prop, equals) in [
        (
            COLUMN,
            "overscroll",
            "scroll-on",
            ".sm-scroll-field__wheel",
            "overscroll-behavior-y",
            "contain",
        ),
        (
            COLUMN,
            "scrollbar",
            "scroll-on",
            ".sm-scroll-field__wheel",
            "scrollbar-width",
            "none",
        ),
        (
            COLUMN,
            "shown",
            "scroll-on",
            ".sm-scroll-field__wheel",
            "display",
            "flex",
        ),
        (
            DISABLED,
            "overflow",
            "scroll-off",
            ".sm-scroll-field__wheel",
            "overflow-y",
            "hidden",
        ),
        (
            NO_SCRIPT,
            "column",
            "scroll-plain",
            ".sm-scroll-field__wheel",
            "display",
            "none",
        ),
        (
            NO_SCRIPT,
            "previous",
            "scroll-plain",
            ".sm-scroll-field__step--dec",
            "display",
            "none",
        ),
        (
            NO_SCRIPT,
            "next",
            "scroll-plain",
            ".sm-scroll-field__step--inc",
            "display",
            "none",
        ),
    ] {
        f.check(Check::new(
            rule,
            name,
            page,
            selector,
            Expect::Style { prop, equals },
        ));
    }
    f
}
