//! fab-close: the close button of the FAB menu (issue 509, item 12). The rules
//! are in `docs/material-web/actions-extended.md`, "FAB menu behavior and
//! keyboard". The name of the button and the keys are in
//! `scripts/lib/fab-close.mjs`.

use surface_material_html::{
    fab_menu, ButtonAction, FabMenuItem, FabMenuOptions, FabPalette, Node, Plain,
};
use surface_material_tokens::MaterialSymbol;

use crate::case::{role, Action, Check, Expect, Family, Mode, Rule, DENSE, FORCED, LIGHT, SCHEMES};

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

const DENSE_1: Mode = Mode {
    density: Some(-1),
    ..LIGHT
};
const DENSE_2: Mode = Mode {
    density: Some(-2),
    ..LIGHT
};

/// The rules of `docs/consuming.md` that keep the look of v0.22.0.
const OLD_LOOK: &str = r#"
.sm-fab-menu__toggle[aria-expanded="true"] { --sm-fab-radius: var(--md-sys-shape-corner-large, 16px); --sm-fab-icon-size: 24px; }
.sm-fab-menu__toggle.sm-fab--primary-container[aria-expanded="true"]:not(:disabled, [aria-disabled="true"]) { --sm-fab-bg: var(--md-sys-color-primary-container); --sm-fab-color: var(--md-sys-color-on-primary-container); }
.sm-fab-menu__toggle.sm-fab--secondary-container[aria-expanded="true"]:not(:disabled, [aria-disabled="true"]) { --sm-fab-bg: var(--md-sys-color-secondary-container); --sm-fab-color: var(--md-sys-color-on-secondary-container); }
.sm-fab-menu__toggle.sm-fab--tertiary-container[aria-expanded="true"]:not(:disabled, [aria-disabled="true"]) { --sm-fab-bg: var(--md-sys-color-tertiary-container); --sm-fab-color: var(--md-sys-color-on-tertiary-container); }
.sm-fab-menu__toggle.sm-fab--surface[aria-expanded="true"]:not(:disabled, [aria-disabled="true"]) { --sm-fab-bg: var(--md-sys-color-surface-container-high); --sm-fab-color: var(--md-sys-color-primary); }
"#;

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
    for (mode, name, size) in [
        (DENSE_1, "1", 52.0),
        (DENSE_2, "2", 48.0),
        (DENSE, "3", 48.0),
    ] {
        for (side, rect) in [("width", "rect.width"), ("height", "rect.height")] {
            f.check(
                Check::new(
                    DENSITY,
                    format!("open-dense-{name}-{side}"),
                    "fabc-open",
                    toggle,
                    Expect::px(rect, size),
                )
                .modes(&[mode]),
            );
        }
    }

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

    f.page_with_css(
        "fabc-old-look",
        &format!("{PLACE}{OLD_LOOK}"),
        &[
            menu("fabc-old-1", FabPalette::PrimaryContainer, true),
            menu("fabc-old-2", FabPalette::SecondaryContainer, true),
            menu("fabc-old-3", FabPalette::TertiaryContainer, true),
            menu("fabc-old-4", FabPalette::Surface, true),
        ],
    );
    for (id, fill, color) in [
        ("fabc-old-1", "primary-container", "on-primary-container"),
        (
            "fabc-old-2",
            "secondary-container",
            "on-secondary-container",
        ),
        ("fabc-old-3", "tertiary-container", "on-tertiary-container"),
        ("fabc-old-4", "surface-container-high", "primary"),
    ] {
        let toggle = format!("#{id} .sm-fab-menu__toggle");
        for (name, expect) in [
            ("fill", Expect::color("background-color", role(fill))),
            ("color", Expect::color("color", role(color))),
            ("corner", Expect::px("border-top-left-radius", 16.0)),
        ] {
            f.check(
                Check::new(
                    CLOSED,
                    format!("{id}-{name}"),
                    "fabc-old-look",
                    toggle.clone(),
                    expect,
                )
                .modes(SCHEMES),
            );
        }
        f.check(Check::new(
            CLOSED,
            format!("{id}-icon"),
            "fabc-old-look",
            format!("#{id} .sm-fab-menu__icon-close svg"),
            Expect::px("rect.width", 24.0),
        ));
    }
    f
}
