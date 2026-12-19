//! dialog: the "Material rules" table of `docs/material-web/dialog.md`.
//! Escape, the `close` event on upgrade and the sampled fade are in
//! `scripts/elements-js-probe.mjs`.

use surface_material_html::{
    button, dialog, extended_fab, list, menu, switch, text_field, tooltip, ButtonAction,
    ButtonAppearance, ButtonOptions, DialogOptions, Element, ExtendedFabOptions, FabSize, Href,
    ListItem, ListItemAction, ListOptions, MenuItem, MenuItemAction, MenuOptions, Node, Plain,
    SubmitAction, SwitchOptions, TextFieldOptions, TooltipOptions,
};
use surface_material_tokens::{components::dialog as tokens, MaterialSymbol};

use crate::case::{
    role, Action, Check, Expect, Family, Mode, Relation, Rule, State, DARK, FORCED, LIGHT, NARROW,
    RTL, SCHEMES,
};

const CONTAINER: Rule =
    Rule::met("Container: surface-container-high, corner 28, width 280 to 560, padding 24");
const TYPE: Rule = Rule::met("Type and color: headline, text, icon and actions");
const MODAL: Rule = Rule::met("Modal when the server renders it open");
const NO_SCRIPT: Rule = Rule::met("Without the script nothing changes");
const SCROLL: Rule = Rule::met("Scrolling: only the supporting text and body scroll");
const LONG: Rule = Rule::met("Long text: a long word breaks, no sideways scroll, actions wrap");
const ORDER: Rule = Rule::met("Right-to-left: header, text and action order mirror");
const FORCED_RULE: Rule = Rule::met("Forced colors: edge 2 in CanvasText, no shadow");
const EXIT: Rule = Rule::met("Exit motion: surface and backdrop fade out");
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
    focus_cases(&mut family);
    inside_cases(&mut family);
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

const FOCUS: Rule =
    Rule::met("Contract, pillar 5: first focus on autofocus, else the first control");
const START: Rule = Rule::met("Scrolling: focus keeps the start of the text in view");
const SCROLL_TAB: Rule = Rule::met("Scrolling: the text is reached with Tab and shows its ring");
const INSIDE: Rule = Rule::met("In a dialog: popups, rings and labels are not cut off");

const CONTENT: &str = "#dlg .sm-dialog__content";
const OPEN: &str = "#opener";

/// A closed dialog and the button that opens it.
fn triggered(id: &'static str, options: DialogOptions<'static, Plain>, family: &mut Family) {
    let opener = button(
        ButtonOptions::new("opener", "Open", ButtonAction::Submit(SubmitAction::new()))
            .data("data-sm-dialog-open", "dlg"),
    )
    .expect("a valid button");
    family.page(id, &[opener, build(options.open(false))]);
}

fn field(id: &str, label: &str, autofocus: bool) -> Node<Plain> {
    let options = TextFieldOptions::new(id, id, label).autofocus(autofocus);
    text_field(options).expect("a valid text field")
}

fn lines(count: usize) -> Vec<Node<Plain>> {
    (0..count)
        .map(|_| paragraph("This removes the item from the list for all members of the team."))
        .collect()
}

fn long_actions() -> DialogOptions<'static, Plain> {
    base().body(lines(40))
}

fn long_field() -> DialogOptions<'static, Plain> {
    let mut body = lines(1);
    body.push(field("first", "Reason", false));
    body.extend(lines(40));
    base().body(body)
}

fn focus_cases(family: &mut Family) {
    family.page("dialog-long-field", &[build(long_field())]);
    family.page(
        "dialog-autofocus",
        &[build(base().body(vec![
            field("first", "Reason", false),
            field("second", "Note", true),
        ]))],
    );
    family.page(
        "dialog-no-control",
        &[build(
            DialogOptions::new("dlg", "Terms")
                .open(true)
                .supporting_text("Read all of it.")
                .body(lines(40)),
        )],
    );
    triggered("dialog-actions-trigger", long_actions(), family);
    triggered("dialog-field-trigger", long_field(), family);

    for (id, page, control, by_trigger) in [
        ("actions-server", "dialog-scroll", "#cancel", false),
        ("actions-trigger", "dialog-actions-trigger", "#cancel", true),
        ("field-server", "dialog-long-field", "#first", false),
        ("field-trigger", "dialog-field-trigger", "#first", true),
        ("autofocus", "dialog-autofocus", "#second", false),
        ("no-control", "dialog-no-control", "#dlg", false),
    ] {
        let expect = if control == "#dlg" {
            Expect::Matches(":focus-within")
        } else {
            Expect::Matches(":focus")
        };
        let mut focused = Check::new(FOCUS, format!("focus-{id}"), page, control, expect);
        let mut start = Check::new(
            START,
            format!("start-{id}"),
            page,
            "#dlg .sm-dialog__supporting",
            Expect::Unclipped { margin: 0.0 },
        );
        if by_trigger {
            focused = focused.before(Action::Click(OPEN));
            start = start.before(Action::Click(OPEN));
        }
        family.check(focused);
        family.check(start);
    }
    family.check(
        Check::new(
            SCROLL_TAB,
            "tab-ring",
            "dialog-scroll",
            CONTENT,
            Expect::Style {
                prop: "outline-style",
                equals: "solid",
            },
        )
        .state(State::Focus),
    );
}

fn link() -> MenuItemAction<Plain> {
    MenuItemAction::Link(Href::new("#go").expect("a valid href"))
}

fn outlined(id: &str, label: &str) -> Node<Plain> {
    let action = ButtonAction::Submit(SubmitAction::new());
    button(ButtonOptions::new(id, label, action).appearance(ButtonAppearance::Outlined))
        .expect("a valid button")
}

fn tip(id: &'static str, trigger: &'static str) -> Node<Plain> {
    tooltip(TooltipOptions::new(
        id,
        vec![outlined(trigger, "Help")],
        "For all",
    ))
    .expect("a valid tooltip")
}

fn drop_down(id: &'static str, trigger: &'static str) -> Node<Plain> {
    let mut options = MenuOptions::new(id, vec![outlined(trigger, "More")]);
    for label in ["Archive", "Duplicate", "Move to another folder", "Share"] {
        options = options.item(MenuItem::new(label, link()));
    }
    menu(options).expect("a valid menu")
}

fn inside_cases(family: &mut Family) {
    family.page(
        "dialog-controls",
        &[build(base().body(vec![
            field("name", "Name", false),
            switch(SwitchOptions::new("wifi", "wifi", "Notify the team")).expect("a valid switch"),
            list(
                ListOptions::new("people", "People").item(
                    ListItem::new("ada", "Ada Lovelace").action(ListItemAction::Link(
                        Href::new("#ada").expect("a valid href"),
                    )),
                ),
            )
            .expect("a valid list"),
            extended_fab(
                ExtendedFabOptions::new(
                    "add",
                    "Add a person",
                    ButtonAction::Submit(SubmitAction::new()),
                )
                .size(FabSize::Medium),
            )
            .expect("a valid FAB"),
            outlined("plain", "Details"),
        ]))],
    );
    // A first button, so that Tab reaches the tooltip trigger.
    family.page(
        "dialog-popups",
        &[build(base().body(vec![
            outlined("before", "Details"),
            tip("tip", "tip-trigger"),
            drop_down("m", "menu-trigger"),
        ]))],
    );
    family.page(
        "dialog-action-popups",
        &[build(
            base()
                .action(vec![tip("tip", "tip-trigger")])
                .action(vec![drop_down("m", "menu-trigger")]),
        )],
    );
    // No supporting text: the trigger is at the top of the scroll box.
    let mut scrolling = vec![outlined("before", "Details"), tip("tip", "tip-trigger")];
    scrolling.extend(lines(40));
    let no_supporting = DialogOptions::new("dlg", "Delete item?")
        .open(true)
        .body(scrolling)
        .action(vec![text_button("cancel", "Cancel")]);
    family.page("dialog-scroll-tip", &[build(no_supporting)]);

    family.page(
        "dialog-scroll-menu",
        &[build(
            long_actions().action(vec![drop_down("m", "menu-trigger")]),
        )],
    );
    for (id, page) in [
        ("tooltip-body", "dialog-popups"),
        ("tooltip-actions", "dialog-action-popups"),
        ("tooltip-scrolling", "dialog-scroll-tip"),
    ] {
        family.check(
            Check::new(
                INSIDE,
                id,
                page,
                "#tip-tip",
                Expect::Unclipped { margin: 0.0 },
            )
            .state(State::Focus)
            .target("#tip-trigger")
            .modes(&[LIGHT, NARROW]),
        );
    }
    for (id, page) in [
        ("menu-body", "dialog-popups"),
        ("menu-actions", "dialog-action-popups"),
        ("menu-actions-scrolling", "dialog-scroll-menu"),
    ] {
        family.check(
            Check::new(
                INSIDE,
                id,
                page,
                "#m-list",
                Expect::Unclipped { margin: 0.0 },
            )
            .before(Action::Click("#menu-trigger"))
            .modes(&[LIGHT, NARROW]),
        );
    }
    // A wide list at a trigger in the middle of a dialog that scrolls.
    let mut wide = vec![menu(
        MenuOptions::new("m", vec![outlined("menu-trigger", "More")]).item(MenuItem::new(
            "Move the selected items to the archive folder of this shared team workspace",
            MenuItemAction::Link(Href::new("#move").expect("a valid href")),
        )),
    )
    .expect("a valid menu")];
    wide.extend(lines(40));
    family.page_with_css(
        "dialog-wide-menu",
        ".sm-dialog__content .sm-menu { margin-inline-start: 150px; }",
        &[build(base().body(wide))],
    );
    family.check(
        Check::new(
            INSIDE,
            "menu-wide-scrolling",
            "dialog-wide-menu",
            "#m-list",
            Expect::Unclipped { margin: 0.0 },
        )
        .before(Action::Click("#menu-trigger"))
        .modes(&[
            LIGHT,
            NARROW,
            Mode {
                rtl: true,
                ..NARROW
            },
        ]),
    );
    // The end padding is room for the scroll bar; the margin takes it back.
    for (id, prop, equals) in [
        ("scrollbar-room", "padding-right", "16px"),
        ("scrollbar-text-place", "margin-right", "-16px"),
    ] {
        family.check(Check::new(
            SCROLL,
            id,
            "dialog-scroll-tip",
            "#dlg .sm-dialog__content",
            Expect::Style { prop, equals },
        ));
    }
    let page = "dialog-controls";
    family.check(Check::new(
        INSIDE,
        "field-label",
        page,
        "#name ~ .sm-text-field__label",
        Expect::Unclipped { margin: 0.0 },
    ));
    family.check(
        Check::new(
            INSIDE,
            "field-label-background",
            page,
            "#name ~ .sm-text-field__label",
            Expect::Style {
                prop: "background-color",
                equals: "rgba(0, 0, 0, 0)",
            },
        )
        .modes(SCHEMES),
    );
    // 5: ring gap 2 and width 3. 4: the 40 state layer past the handle.
    for (id, selector, target, margin) in [
        ("switch-layer", "#dlg .sm-switch__control", "#wifi", 4.0),
        ("fab-ring", "#add", "#add", 5.0),
        ("button-ring", "#plain", "#plain", 5.0),
        (
            "list-ring",
            "#ada .sm-list__row",
            "#ada .sm-list__action",
            0.0,
        ),
    ] {
        family.check(
            Check::new(INSIDE, id, page, selector, Expect::Unclipped { margin })
                .state(State::Focus)
                .target(target),
        );
    }
}
