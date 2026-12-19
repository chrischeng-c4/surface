//! menu: the "Material rules" table of `docs/material-web/menu.md`.

use surface_material_html::{
    button, menu, ButtonAction, ButtonAppearance, ButtonOptions, Href, MenuItem, MenuItemAction,
    MenuOptions, Node, Plain,
};
use surface_material_tokens::{
    components::{menu as tokens, state},
    MaterialSymbol,
};

use crate::case::{
    role, role_at, Action, Check, Expect, Family, Mode, Relation, Rule, State, DENSE, FORCED,
    LIGHT, NARROW, RTL, SCHEMES,
};

const CONTAINER: Rule =
    Rule::met("Container: surface-container, corner 4, level 2, padding 8 top and bottom");
const WIDTH: Rule = Rule::met("Width: as the longest item, 112 to 280");
const ITEM: Rule = Rule::met("Item: 48 high, side padding 12, gap 12, icon 24, Label Large");
const TRAILING: Rule = Rule::met("Item: trailing text Label Medium on-surface-variant");
const LABEL: Rule =
    Rule::met("Long label: one line up to the maximum width; a short word is never split");
const LAYERS: Rule = Rule::met("State layers: on-surface, hover 8%, focus 10%, pressed 10%");
const FOCUS_HOVER: Rule =
    Rule::met("Focus with hover: ring 3 inside the item, layer at the focus opacity");
const DISABLED: Rule = Rule::met("Disabled: on-surface 38%, no layer");
const ORDER: Rule = Rule::met("Right-to-left: the list opens from the start edge");
const FORCED_RULE: Rule =
    Rule::met("Forced colors: list edge CanvasText, disabled GrayText, focus ring visible");

const EDGE: Rule = Rule::met("Window edge: the open list stays inside the window");

const LIST: &str = "#m-list";
const FIRST: &str = "#m-list > .sm-menu__item:nth-of-type(1)";
const SECOND: &str = "#m-list > .sm-menu__item:nth-of-type(2)";

fn link() -> MenuItemAction<Plain> {
    MenuItemAction::Link(Href::new("#go").expect("a valid href"))
}

fn trigger() -> Vec<Node<Plain>> {
    let options = ButtonOptions::new(
        "trigger",
        "\u{22ee}",
        ButtonAction::Link(Href::new("#t").expect("a valid href")),
    )
    .appearance(ButtonAppearance::Outlined);
    button(options).into_iter().collect()
}

fn build(items: Vec<MenuItem<'static, Plain>>) -> Node<Plain> {
    let mut options = MenuOptions::new("m", trigger()).open(true);
    for item in items {
        options = options.item(item);
    }
    menu(options).expect("a valid menu")
}

fn pages(family: &mut Family) {
    family.page(
        "menu-basic",
        &[build(vec![
            MenuItem::new("Edit", link())
                .leading_icon(MaterialSymbol::Edit)
                .trailing_text("Ctrl+E"),
            MenuItem::new("Duplicate", link()),
            MenuItem::new("Delete", link()).disabled(true),
        ])],
    );
    family.page(
        "menu-short",
        &[build(vec![
            MenuItem::new("Copy", link()),
            MenuItem::new("Cut", link()),
        ])],
    );
    family.page(
        "menu-long",
        &[build(vec![
            MenuItem::new("Edit", link()),
            MenuItem::new("Move to another folder", link()),
        ])],
    );
    family.page(
        "menu-very-long",
        &[build(vec![
            MenuItem::new(
                "Move the selected items to the archive folder of this shared team workspace",
                link(),
            ),
            MenuItem::new(
                "aVeryLongLabelWithoutASingleBreakInItAnywhereAtAll0123456789",
                link(),
            ),
        ])],
    );
}

pub fn family() -> Family {
    let mut family = Family::new("menu");
    pages(&mut family);
    container_cases(&mut family);
    width_cases(&mut family);
    item_cases(&mut family);
    state_cases(&mut family);
    mode_cases(&mut family);
    edge_cases(&mut family);
    family
}

fn long_menu(open: bool) -> Node<Plain> {
    let mut options = MenuOptions::new("m", trigger()).open(open);
    options = options.item(MenuItem::new(
        "Move the selected items to the archive folder of this shared team workspace",
        link(),
    ));
    menu(options).expect("a valid menu")
}

/// Menus whose start side has no room. The list is 280 wide.
fn edge_cases(family: &mut Family) {
    // The trigger ends at the end edge of the page (16 of body padding).
    const AT_END: &str = "body { display: flex; flex-direction: column; align-items: flex-end; }";
    family.page_with_css("menu-end-edge", AT_END, &[long_menu(true)]);
    family.page_with_css("menu-end-edge-closed", AT_END, &[long_menu(false)]);
    // At 390, neither side of this trigger has room for 280.
    family.page_with_css(
        "menu-middle",
        ".sm-menu { margin-inline-start: 170px; }",
        &[long_menu(true)],
    );
    // Fits at 800 and no longer at 560.
    family.page_with_css(
        "menu-resize",
        ".sm-menu { margin-inline-start: 384px; }",
        &[long_menu(true)],
    );
    let narrow_rtl = Mode {
        rtl: true,
        ..NARROW
    };
    let inside = |family: &mut Family,
                  id: &str,
                  page: &'static str,
                  before: Option<Action>,
                  modes: &[Mode]| {
        for (part, selector, expect) in [
            ("inside", LIST, Expect::Unclipped { margin: 8.0 }),
            ("no-scroll", "html", Expect::NoSidewaysScroll),
        ] {
            let mut check =
                Check::new(EDGE, format!("{id}-{part}"), page, selector, expect).modes(modes);
            check = match before {
                Some(Action::Click(selector)) => check.before(Action::Click(selector)),
                Some(Action::Resize(width)) => check.before(Action::Resize(width)),
                _ => check,
            };
            family.check(check);
        }
    };
    let both = [LIGHT, RTL];
    inside(family, "open-at-edge", "menu-end-edge", None, &both);
    inside(
        family,
        "clicked-at-edge",
        "menu-end-edge-closed",
        Some(Action::Click("#trigger")),
        &both,
    );
    inside(
        family,
        "no-side-fits",
        "menu-middle",
        None,
        &[NARROW, narrow_rtl],
    );
    inside(
        family,
        "resized",
        "menu-resize",
        Some(Action::Resize(560)),
        &both,
    );
    // Aligned to the other side of the trigger: the end edges meet.
    for (id, page, before) in [
        ("open-other-side", "menu-end-edge", None),
        (
            "clicked-other-side",
            "menu-end-edge-closed",
            Some("#trigger"),
        ),
    ] {
        for (suffix, prop, px, mode) in [
            ("", "rect.right", 800.0 - 16.0, LIGHT),
            ("-rtl", "rect.left", 16.0, RTL),
        ] {
            let mut check = Check::new(
                EDGE,
                format!("{id}{suffix}"),
                page,
                LIST,
                Expect::px(prop, px),
            )
            .modes(&[mode]);
            if let Some(trigger) = before {
                check = check.before(Action::Click(trigger));
            }
            family.check(check);
        }
    }
}

fn container_cases(family: &mut Family) {
    let page = "menu-basic";
    family.check(
        Check::new(
            CONTAINER,
            "container-color",
            page,
            LIST,
            Expect::color("background-color", role("surface-container")),
        )
        .modes(SCHEMES),
    );
    for (id, expect) in [
        (
            "corner",
            Expect::px("border-top-left-radius", tokens::CORNER_RADIUS),
        ),
        (
            "padding-top",
            Expect::px("padding-top", tokens::CONTAINER_PADDING_BLOCK),
        ),
        (
            "padding-bottom",
            Expect::px("padding-bottom", tokens::CONTAINER_PADDING_BLOCK),
        ),
    ] {
        family.check(Check::new(CONTAINER, id, page, LIST, expect));
    }
}

fn width_cases(family: &mut Family) {
    let narrow_rtl = Mode {
        rtl: true,
        ..NARROW
    };
    let modes: &[Mode] = &[LIGHT, NARROW, narrow_rtl];
    family.check(Check::new(
        WIDTH,
        "short-is-minimum",
        "menu-short",
        LIST,
        Expect::px("rect.width", tokens::MIN_WIDTH),
    ));
    family.check(
        Check::new(
            WIDTH,
            "long-grows",
            "menu-long",
            LIST,
            Expect::at_least("rect.width", 170.0),
        )
        .modes(modes),
    );
    family.check(
        Check::new(
            WIDTH,
            "very-long-is-maximum",
            "menu-very-long",
            LIST,
            Expect::px("rect.width", tokens::MAX_WIDTH),
        )
        .modes(modes),
    );
    let line = tokens_line_height();
    family.check(
        Check::new(
            LABEL,
            "long-one-line",
            "menu-long",
            "#m-list > .sm-menu__item:nth-of-type(2) .sm-menu__item-label",
            Expect::px("rect.height", line),
        )
        .modes(modes),
    );
    family.check(Check::new(
        LABEL,
        "short-word-whole",
        "menu-short",
        "#m-list > .sm-menu__item:nth-of-type(1) .sm-menu__item-label",
        Expect::px("rect.height", line),
    ));
    family.check(
        Check::new(
            LABEL,
            "very-long-wraps",
            "menu-very-long",
            "#m-list > .sm-menu__item:nth-of-type(1) .sm-menu__item-label",
            Expect::at_least("rect.height", 2.0 * line),
        )
        .modes(modes),
    );
    for (id, selector) in [("list-scroll", LIST), ("page-scroll", "html")] {
        family.check(
            Check::new(
                LABEL,
                id,
                "menu-very-long",
                selector,
                Expect::NoSidewaysScroll,
            )
            .modes(modes),
        );
    }
}

fn tokens_line_height() -> f32 {
    surface_material_tokens::typography::LABEL_LARGE.line_height
}

fn item_cases(family: &mut Family) {
    let page = "menu-basic";
    for (id, expect) in [
        (
            "padding-left",
            Expect::px("padding-left", tokens::ITEM_PADDING_INLINE),
        ),
        (
            "padding-right",
            Expect::px("padding-right", tokens::ITEM_PADDING_INLINE),
        ),
        ("gap", Expect::px("column-gap", tokens::ITEM_GAP)),
        ("type", Expect::Type(tokens::LABEL_TYPE_ROLE)),
    ] {
        family.check(Check::new(ITEM, id, page, FIRST, expect));
    }
    family.check(Check::new(
        ITEM,
        "height",
        "menu-short",
        FIRST,
        Expect::px("rect.height", tokens::ITEM_HEIGHT),
    ));
    family.check(Check::new(
        WIDTH,
        "item-with-trailing-text-one-row",
        page,
        FIRST,
        Expect::px("rect.height", tokens::ITEM_HEIGHT),
    ));
    family.check(
        Check::new(
            ITEM,
            "height-dense",
            "menu-short",
            FIRST,
            Expect::px("rect.height", tokens::ITEM_HEIGHT - 12.0),
        )
        .modes(&[DENSE]),
    );
    family.check(Check::new(
        ITEM,
        "icon",
        page,
        ".sm-menu__item-icon",
        Expect::px("rect.width", tokens::ICON_SIZE),
    ));
    family.check(
        Check::new(
            ITEM,
            "label-color",
            page,
            SECOND,
            Expect::color("color", role("on-surface")),
        )
        .modes(SCHEMES),
    );
    family.check(Check::new(
        TRAILING,
        "trailing-type",
        page,
        ".sm-menu__item-trailing-text",
        Expect::Type(tokens::SHORTCUT_TYPE_ROLE),
    ));
    family.check(
        Check::new(
            TRAILING,
            "trailing-color",
            page,
            ".sm-menu__item-trailing-text",
            Expect::color("color", role("on-surface-variant")),
        )
        .modes(SCHEMES),
    );
}

fn state_cases(family: &mut Family) {
    let page = "menu-basic";
    for (id, at, opacity) in [
        ("layer-hover", State::Hover, "0.08"),
        ("layer-pressed", State::Pressed, "0.1"),
    ] {
        family.check(
            Check::new(
                LAYERS,
                id,
                page,
                SECOND,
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
                SECOND,
                Expect::color("background-color", role("on-surface")),
            )
            .pseudo("::before")
            .state(at)
            .modes(SCHEMES),
        );
    }
    // Keyboard focus: Tab to the trigger, ArrowDown to the first item.
    let focus = |check: Check| {
        check
            .before(Action::Press("Tab"))
            .before(Action::Press("ArrowDown"))
    };
    for (id, at, rule) in [
        ("focus", State::Focus, LAYERS),
        ("focus-hover", State::FocusHover, FOCUS_HOVER),
    ] {
        family.check(focus(
            Check::new(
                rule,
                format!("{id}-layer"),
                page,
                FIRST,
                Expect::Style {
                    prop: "opacity",
                    equals: "0.1",
                },
            )
            .pseudo("::before")
            .state(at),
        ));
        for (part, expect) in [
            (
                "ring-width",
                Expect::px("outline-width", state::FOCUS_RING_WIDTH),
            ),
            (
                "ring-inside",
                Expect::px("outline-offset", -state::FOCUS_RING_WIDTH),
            ),
            (
                "ring-color",
                Expect::color("outline-color", role("secondary")),
            ),
        ] {
            family.check(focus(
                Check::new(rule, format!("{id}-{part}"), page, FIRST, expect).state(at),
            ));
        }
    }
    let disabled = "#m-list > .sm-menu__item[aria-disabled]";
    family.check(
        Check::new(
            DISABLED,
            "disabled-color",
            page,
            disabled,
            Expect::color("color", role_at("on-surface", 0.38)),
        )
        .modes(SCHEMES),
    );
    family.check(
        Check::new(
            DISABLED,
            "disabled-no-layer",
            page,
            disabled,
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
    let page = "menu-basic";
    // The page has 16 of padding, and the trigger starts at the start edge.
    family.check(Check::new(
        ORDER,
        "opens-from-left",
        page,
        LIST,
        Expect::px("rect.left", 16.0),
    ));
    family.check(
        Check::new(
            ORDER,
            "opens-from-right",
            page,
            LIST,
            Expect::px("rect.right", 800.0 - 16.0),
        )
        .modes(&[RTL]),
    );
    for (id, selector, relation) in [
        ("icon-at-start", ".sm-menu__item-icon", Relation::Start),
        (
            "trailing-at-end",
            ".sm-menu__item-trailing-text",
            Relation::End,
        ),
    ] {
        family.check(
            Check::new(
                ORDER,
                id,
                page,
                selector,
                Expect::Position {
                    relation,
                    other: "#m-list > .sm-menu__item:nth-of-type(1) .sm-menu__item-label",
                },
            )
            .modes(&[LIGHT, RTL]),
        );
    }
    let disabled = "#m-list > .sm-menu__item[aria-disabled]";
    for (id, selector, prop, system) in [
        ("forced-edge", LIST, "border-top-color", "CanvasText"),
        ("forced-disabled", disabled, "color", "GrayText"),
    ] {
        family.check(
            Check::new(FORCED_RULE, id, page, selector, Expect::color(prop, system)).modes(FORCED),
        );
    }
    family.check(
        Check::new(
            FORCED_RULE,
            "forced-ring",
            page,
            FIRST,
            Expect::px("outline-width", state::FOCUS_RING_WIDTH),
        )
        .before(Action::Press("Tab"))
        .before(Action::Press("ArrowDown"))
        .state(State::Focus)
        .modes(FORCED),
    );
}
