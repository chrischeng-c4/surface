//! Issue 642: states that a rule of a style or a variant hid.

use surface_material_html::{
    button_group, checkbox, ButtonAction, ButtonGroupItem, ButtonGroupKind, ButtonGroupOptions,
    CheckboxOptions, Href, Node, Plain,
};

use crate::case::{Check, Expect, Family, Rule, FORCED, SCHEMES};

const GROUP: Rule = Rule::met("Connected button group: a selected item has full corners");
const MIXED: Rule = Rule::met("Disabled mixed checkbox, forced colors: GrayText");

pub fn family() -> Family {
    let mut family = Family::new("state-rules");
    connected_group(&mut family);
    disabled_mixed_checkbox(&mut family);
    family
}

/// A link has no `aria-pressed`, so only the selected class says the state.
fn connected_group(family: &mut Family) {
    let item = |id, label| {
        let href = Href::new("#go").expect("a valid href");
        ButtonGroupItem::new(id, label, ButtonAction::Link(href))
    };
    let options = ButtonGroupOptions::new("cg", "Views")
        .kind(ButtonGroupKind::Connected)
        .item(item("first", "Day"))
        .item(item("mid", "Week").selected(true))
        .item(item("last", "Month"));
    let node: Node<Plain> = button_group(options).expect("a valid group");
    family.page("state-connected-group", &[node]);
    for corner in ["border-top-left-radius", "border-bottom-right-radius"] {
        family.check(
            Check::new(
                GROUP,
                format!("selected-{corner}"),
                "state-connected-group",
                "#mid",
                Expect::px(corner, 9999.0),
            )
            .modes(SCHEMES),
        );
    }
}

/// Without the script the input is not `:indeterminate`; the root class says it.
fn disabled_mixed_checkbox(family: &mut Family) {
    let options = CheckboxOptions::new("mix", "v", "All")
        .indeterminate(true)
        .disabled(true);
    let node: Node<Plain> = checkbox(options).expect("a valid checkbox");
    family.page_without_script("state-mixed-off", &[node]);
    for prop in ["background-color", "border-top-color"] {
        family.check(
            Check::new(
                MIXED,
                format!("mixed-disabled-{prop}"),
                "state-mixed-off",
                ".sm-checkbox__box",
                Expect::color(prop, "GrayText"),
            )
            .modes(FORCED),
        );
    }
}
