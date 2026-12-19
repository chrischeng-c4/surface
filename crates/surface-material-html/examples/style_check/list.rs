//! list: the "Material rules" table of `docs/material-web/containment-extended.md`.
//! Tab stops, disabled clicks and disclosure rows are in
//! `scripts/elements-js-probe.mjs`.

use surface_material_html::{
    button, list, ButtonAction, ButtonAppearance, ButtonOptions, Href, ListItem, ListItemAction,
    ListOptions, ListStyle, Node, Plain, SubmitAction,
};
use surface_material_tokens::components::state;

use crate::case::{
    role, Check, Expect, Family, Mode, Rule, State, DENSE, LIGHT, NARROW, RTL, SCHEMES,
};

const ROW: Rule = Rule::planned("Row hit area: a click anywhere on a row runs its action");
const SLOT: Rule = Rule::met("Row hit area: a slot control keeps its own click");
const RING: Rule = Rule::planned("Focus ring: 3 around the whole row, also under the pointer");
const NESTED: Rule = Rule::planned("Nested rows: the hit area ends at the row");
const DISABLED: Rule = Rule::met("Disabled: no part of the row activates");

fn link() -> ListItemAction<Plain> {
    ListItemAction::Link(Href::new("#go").expect("a valid href"))
}

fn submit() -> ListItemAction<Plain> {
    ListItemAction::Submit(SubmitAction::new())
}

fn small(id: &str) -> Vec<Node<Plain>> {
    let options = ButtonOptions::new(id, "Go", ButtonAction::Submit(SubmitAction::new()))
        .appearance(ButtonAppearance::Text);
    button(options).into_iter().collect()
}

fn text(value: &str) -> Vec<Node<Plain>> {
    vec![Node::text(value.to_owned())]
}

fn build(style: ListStyle, items: Vec<ListItem<'static, Plain>>) -> Node<Plain> {
    list(ListOptions::new("l", "People").style(style).items(items)).expect("a valid list")
}

fn standard() -> Vec<ListItem<'static, Plain>> {
    vec![
        ListItem::new("one", "Ada Lovelace")
            .supporting_text("Owner")
            .leading(text("A"))
            .trailing(text("Admin"))
            .action(link()),
        ListItem::new("two", "Alan Turing")
            .supporting_text("Editor")
            .leading(text("T"))
            .action(submit()),
        ListItem::new("ctl", "Grace Hopper")
            .leading(small("lead"))
            .trailing(small("trail"))
            .action(link()),
        ListItem::new("off", "Kurt G\u{f6}del")
            .supporting_text("Left")
            .disabled(true)
            .action(link()),
    ]
}

fn pages(family: &mut Family) {
    family.page("list-basic", &[build(ListStyle::Standard, standard())]);
    family.page("list-segmented", &[build(ListStyle::Segmented, standard())]);
    family.page(
        "list-nested",
        &[build(
            ListStyle::Standard,
            vec![ListItem::new("parent", "Team")
                .supporting_text("Two people")
                .action(link())
                .expanded(true)
                .child(vec![build_child()])],
        )],
    );
}

fn build_child() -> Node<Plain> {
    list(ListOptions::new("lc", "Members").item(ListItem::new("child", "Member").action(link())))
        .expect("a valid list")
}

pub fn family() -> Family {
    let mut family = Family::new("list");
    pages(&mut family);
    hit_cases(&mut family);
    ring_cases(&mut family);
    nested_cases(&mut family);
    disabled_cases(&mut family);
    family
}

fn row(id: &str) -> String {
    format!("#{id} > .sm-list__row")
}

fn action(id: &str) -> &'static str {
    match id {
        "one" => "#one .sm-list__action",
        "two" => "#two .sm-list__action",
        "ctl" => "#ctl .sm-list__action",
        _ => "#off .sm-list__action",
    }
}

fn hit(control: &'static str) -> Expect {
    Expect::Hit { control, min: None }
}

/// A small box at the center, inside the round corners of a button.
fn inner(control: &'static str) -> Expect {
    Expect::Hit {
        control,
        min: Some(16.0),
    }
}

fn hit_cases(family: &mut Family) {
    let narrow_rtl = Mode {
        rtl: true,
        ..NARROW
    };
    let modes: &[Mode] = &[LIGHT, RTL, narrow_rtl, DENSE];
    for (name, id) in [("link", "one"), ("submit", "two")] {
        family.check(
            Check::new(
                ROW,
                format!("{name}-row"),
                "list-basic",
                row(id),
                hit(action(id)),
            )
            .modes(modes),
        );
        family.check(Check::new(
            ROW,
            format!("{name}-leading"),
            "list-basic",
            format!("#{id} .sm-list__leading"),
            hit(action(id)),
        ));
    }
    family.check(Check::new(
        ROW,
        "trailing-content",
        "list-basic",
        "#one .sm-list__trailing",
        hit(action("one")),
    ));
    family.check(Check::new(
        ROW,
        "segmented-row",
        "list-segmented",
        row("one"),
        hit(action("one")),
    ));
    for (id, control) in [("slot-leading", "#lead"), ("slot-trailing", "#trail")] {
        family.check(Check::new(SLOT, id, "list-basic", control, inner(control)).modes(modes));
    }
}

fn ring_cases(family: &mut Family) {
    let page = "list-basic";
    let selector = "#one .sm-list__action";
    for (suffix, at) in [("focus", State::Focus), ("focus-hover", State::FocusHover)] {
        for (part, expect) in [
            (
                "width",
                Expect::px("outline-width", state::FOCUS_RING_WIDTH),
            ),
            (
                "inside",
                Expect::px("outline-offset", -state::FOCUS_RING_WIDTH),
            ),
            ("color", Expect::color("outline-color", role("secondary"))),
            (
                "style",
                Expect::Style {
                    prop: "outline-style",
                    equals: "solid",
                },
            ),
        ] {
            family.check(
                Check::new(
                    RING,
                    format!("{suffix}-ring-{part}"),
                    page,
                    selector,
                    expect,
                )
                .pseudo("::after")
                .state(at),
            );
        }
        // The ring is painted at the edges of the whole row.
        family.check(
            Check::new(
                RING,
                format!("{suffix}-ring-painted"),
                page,
                row("one"),
                Expect::Pixels {
                    points: &[(0.002, 0.5), (0.998, 0.5), (0.5, 0.02), (0.5, 0.98)],
                    value: role("secondary"),
                    differs: false,
                },
            )
            .target(selector)
            .state(at)
            .modes(SCHEMES),
        );
        family.check(
            Check::new(
                RING,
                format!("{suffix}-no-inner-ring"),
                page,
                selector,
                Expect::Style {
                    prop: "outline-style",
                    equals: "none",
                },
            )
            .state(at),
        );
    }
}

fn nested_cases(family: &mut Family) {
    family.check(Check::new(
        NESTED,
        "child-row",
        "list-nested",
        "#child > .sm-list__row",
        hit("#child .sm-list__action"),
    ));
}

fn disabled_cases(family: &mut Family) {
    family.check(Check::new(
        DISABLED,
        "disabled-opacity",
        "list-basic",
        "#off",
        Expect::Style {
            prop: "opacity",
            equals: "0.38",
        },
    ));
}
