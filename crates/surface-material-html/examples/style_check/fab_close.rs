//! fab-close: the close button of the FAB menu (issue 509, item 12). The rules
//! are in `docs/material-web/actions-extended.md`, "FAB menu behavior and
//! keyboard". The name of the button and the keys are in
//! `scripts/lib/fab-close.mjs`.

use surface_material_html::{
    fab_menu, ButtonAction, FabMenuItem, FabMenuOptions, FabPalette, Node, Plain,
};
use surface_material_tokens::MaterialSymbol;

use crate::case::{role, Action, Check, Expect, Family, Rule, DENSE, FORCED, SCHEMES};

const SHAPE: Rule = Rule::met("FAB menu: an open toggle is a circle with a 20 px icon");
const COLOR: Rule = Rule::met("FAB menu: an open toggle has the strong color of its family");
const CLOSED: Rule = Rule::met("FAB menu: a closed toggle looks as a FAB");
const DENSITY: Rule = Rule::met("FAB menu: the close button has the size of the closed FAB");

/// Id, palette and the color family of the open button.
const PALETTES: &[(&str, FabPalette, &str)] = &[
    (
        "fabc-primary-container",
        FabPalette::PrimaryContainer,
        "primary",
    ),
    ("fabc-primary", FabPalette::Primary, "primary"),
    (
        "fabc-secondary-container",
        FabPalette::SecondaryContainer,
        "secondary",
    ),
    ("fabc-secondary", FabPalette::Secondary, "secondary"),
    (
        "fabc-tertiary-container",
        FabPalette::TertiaryContainer,
        "tertiary",
    ),
    ("fabc-tertiary", FabPalette::Tertiary, "tertiary"),
    ("fabc-surface", FabPalette::Surface, "primary"),
];

const PLACE: &str = "surface-fab-menu { margin-block-start: 90px; margin-inline-start: 40px; }";

fn menu(id: &'static str, palette: FabPalette, open: bool) -> Node<Plain> {
    fab_menu(
        FabMenuOptions::<Plain>::new(id, "Actions", MaterialSymbol::Edit)
            .palette(palette)
            .entry(FabMenuItem::new(
                "Copy",
                MaterialSymbol::Add,
                ButtonAction::Script,
            ))
            .open(open),
    )
    .expect("a valid FAB menu")
}

pub fn family() -> Family {
    let mut f = Family::new("fab-close");

    let open: Vec<Node<Plain>> = PALETTES
        .iter()
        .map(|(id, palette, _)| menu(id, *palette, true))
        .collect();
    f.page_with_css("fabc-open", PLACE, &open);
    for (id, _, color) in PALETTES {
        let toggle = format!("#{id} .sm-fab-menu__toggle");
        for (part, prop, value) in [
            ("fill", "background-color", role(color)),
            ("ink", "color", role(&format!("on-{color}"))),
        ] {
            f.check(
                Check::new(
                    COLOR,
                    format!("{id}-{part}"),
                    "fabc-open",
                    toggle.clone(),
                    Expect::color(prop, value),
                )
                .modes(SCHEMES),
            );
        }
    }

    let toggle = "#fabc-primary-container .sm-fab-menu__toggle";
    let icon = "#fabc-primary-container .sm-fab-menu__icon-close svg";
    for (id, selector, expect) in [
        ("width", toggle, Expect::px("rect.width", 56.0)),
        ("height", toggle, Expect::px("rect.height", 56.0)),
        ("corner", toggle, Expect::px("border-top-left-radius", 28.0)),
        ("icon", icon, Expect::px("rect.width", 20.0)),
    ] {
        f.check(Check::new(
            SHAPE,
            format!("open-{id}"),
            "fabc-open",
            selector,
            expect,
        ));
    }
    for (id, expect) in [
        ("edge", Expect::px("border-top-width", 1.0)),
        ("corner", Expect::px("border-top-left-radius", 28.0)),
    ] {
        f.check(
            Check::new(
                SHAPE,
                format!("open-forced-{id}"),
                "fabc-open",
                toggle,
                expect,
            )
            .modes(FORCED),
        );
    }
    f.check(
        Check::new(
            DENSITY,
            "open-dense",
            "fabc-open",
            toggle,
            Expect::px("rect.width", 48.0),
        )
        .modes(&[DENSE]),
    );

    f.page_with_css(
        "fabc-closed",
        PLACE,
        &[
            menu("fabc-shut", FabPalette::PrimaryContainer, false),
            menu("fabc-shut-2", FabPalette::SecondaryContainer, false),
            menu("fabc-shut-3", FabPalette::TertiaryContainer, false),
        ],
    );
    for (id, color) in [("fabc-shut-2", "secondary"), ("fabc-shut-3", "tertiary")] {
        f.check(
            Check::new(
                CLOSED,
                format!("{id}-fill"),
                "fabc-closed",
                format!("#{id} .sm-fab-menu__toggle"),
                Expect::color("background-color", role(&format!("{color}-container"))),
            )
            .modes(SCHEMES),
        );
    }
    let shut = "#fabc-shut .sm-fab-menu__toggle";
    for (id, selector, expect) in [
        ("corner", shut, Expect::px("border-top-left-radius", 16.0)),
        (
            "icon",
            "#fabc-shut .sm-fab-menu__icon-open svg",
            Expect::px("rect.width", 24.0),
        ),
        (
            "fill",
            shut,
            Expect::color("background-color", role("primary-container")),
        ),
    ] {
        f.check(Check::new(
            CLOSED,
            format!("closed-{id}"),
            "fabc-closed",
            selector,
            expect,
        ));
    }
    // Opened by the script, not by the server.
    f.check(
        Check::new(
            SHAPE,
            "clicked-corner",
            "fabc-closed",
            shut,
            Expect::px("border-top-left-radius", 28.0),
        )
        .before(Action::Click("#fabc-shut .sm-fab-menu__toggle")),
    );
    f
}
