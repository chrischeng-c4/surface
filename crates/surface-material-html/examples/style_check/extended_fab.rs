//! extended-fab: the "Material rules" table of `docs/material-web/actions-extended.md`.

use surface_material_html::{
    extended_fab, ButtonAction, ExtendedFabOptions, FabSize, Node, Plain, SubmitAction,
};
use surface_material_tokens::{components::fab as tokens, typography::TypeRole, MaterialSymbol};

use crate::case::{
    Check, Expect, Family, Mode, Relation, Rule, DENSE, FORCED, LIGHT, NARROW, RTL, SCHEMES,
};

const MEDIUM: Rule = Rule::planned("Medium: 80, corner 20, icon 28, side 26, gap 12, Title Large");
const LARGE: Rule = Rule::planned("Large: 96, corner 28, icon 36, side 28, gap 16, Headline Small");
const DENSITY: Rule = Rule::planned("Density: medium not under 68, large not under 84");
const COLLAPSED: Rule = Rule::planned("Collapsed: a square of the height with the size's icon");
const LONG: Rule = Rule::planned("Long label wraps inside the face and the face grows");
const TYPE: Rule = Rule::planned("Shared: type role of the label");
const STANDARD: Rule = Rule::met("The standard size does not change");

const LONG_LABEL: &str =
    "Create a new conversation with everyone in your organization and their guests";

fn page(family: &mut Family, id: &'static str, label: &'static str, size: FabSize, expanded: bool) {
    let node: Vec<Node<Plain>> = extended_fab(
        ExtendedFabOptions::new(id, label, ButtonAction::Submit(SubmitAction::new()))
            .icon(MaterialSymbol::Add)
            .size(size)
            .expanded(expanded),
    )
    .into_iter()
    .collect();
    family.page(id, &node);
}

pub fn family() -> Family {
    let mut f = Family::new("extended-fab");
    page(&mut f, "fab-std", "Compose", FabSize::Standard, true);
    page(&mut f, "fab-medium", "Compose", FabSize::Medium, true);
    page(&mut f, "fab-large", "Compose", FabSize::Large, true);
    page(
        &mut f,
        "fab-medium-small",
        "Compose",
        FabSize::Medium,
        false,
    );
    page(&mut f, "fab-large-small", "Compose", FabSize::Large, false);
    page(&mut f, "fab-long", LONG_LABEL, FabSize::Large, true);
    sized(
        &mut f,
        MEDIUM,
        "fab-medium",
        [
            tokens::MEDIUM_SIZE,
            tokens::MEDIUM_CORNER_RADIUS,
            tokens::MEDIUM_ICON_SIZE,
            tokens::EXTENDED_MEDIUM_PADDING_INLINE,
            tokens::EXTENDED_MEDIUM_GAP,
        ],
        tokens::EXTENDED_MEDIUM_TYPE_ROLE,
    );
    sized(
        &mut f,
        LARGE,
        "fab-large",
        [
            tokens::LARGE_SIZE,
            tokens::LARGE_CORNER_RADIUS,
            tokens::LARGE_ICON_SIZE,
            tokens::EXTENDED_LARGE_PADDING_INLINE,
            tokens::EXTENDED_LARGE_GAP,
        ],
        tokens::EXTENDED_LARGE_TYPE_ROLE,
    );
    for (name, page, height) in [
        ("medium", "fab-medium", tokens::MEDIUM_MIN_VISUAL_HEIGHT),
        ("large", "fab-large", tokens::LARGE_MIN_VISUAL_HEIGHT),
    ] {
        f.check(
            Check::new(
                DENSITY,
                format!("{name}-dense"),
                page,
                format!("#{page}"),
                Expect::px("rect.height", height),
            )
            .modes(&[DENSE]),
        );
    }
    for (name, page, size, icon) in [
        (
            "medium",
            "fab-medium-small",
            tokens::MEDIUM_SIZE,
            tokens::MEDIUM_ICON_SIZE,
        ),
        (
            "large",
            "fab-large-small",
            tokens::LARGE_SIZE,
            tokens::LARGE_ICON_SIZE,
        ),
    ] {
        let face = format!("#{page}");
        for (id, prop) in [("width", "rect.width"), ("height", "rect.height")] {
            f.check(
                Check::new(
                    COLLAPSED,
                    format!("collapsed-{name}-{id}"),
                    page,
                    &face,
                    Expect::px(prop, size),
                )
                .modes(&[LIGHT, RTL]),
            );
        }
        f.check(Check::new(
            COLLAPSED,
            format!("collapsed-{name}-icon"),
            page,
            format!("{face} .sm-fab__icon"),
            Expect::px("rect.width", icon),
        ));
    }
    long_cases(&mut f);
    standard_cases(&mut f);
    f
}

fn sized(f: &mut Family, rule: Rule, page: &'static str, numbers: [f32; 5], role: TypeRole) {
    let [height, corner, icon, side, gap] = numbers;
    let face = format!("#{page}");
    let modes = [LIGHT, NARROW, RTL];
    f.check(
        Check::new(
            rule,
            format!("{page}-height"),
            page,
            &face,
            Expect::px("rect.height", height),
        )
        .modes(&modes),
    );
    f.check(Check::new(
        rule,
        format!("{page}-corner"),
        page,
        &face,
        Expect::px("border-top-left-radius", corner),
    ));
    f.check(Check::new(
        rule,
        format!("{page}-icon"),
        page,
        format!("{face} .sm-fab__icon"),
        Expect::px("rect.width", icon),
    ));
    f.check(Check::new(
        rule,
        format!("{page}-side"),
        page,
        &face,
        Expect::px("padding-left", side),
    ));
    f.check(Check::new(
        rule,
        format!("{page}-side-end"),
        page,
        &face,
        Expect::px("padding-right", side),
    ));
    f.check(Check::new(
        rule,
        format!("{page}-gap"),
        page,
        &face,
        Expect::px("column-gap", gap),
    ));
    f.check(Check::new(
        rule,
        format!("{page}-type"),
        page,
        format!("{face} .sm-fab__label"),
        Expect::Type(role),
    ));
}

fn long_cases(f: &mut Family) {
    let narrow_rtl = Mode {
        rtl: true,
        ..NARROW
    };
    let modes = [NARROW, narrow_rtl];
    f.check(
        Check::new(
            LONG,
            "long-grows",
            "fab-long",
            "#fab-long",
            Expect::at_least("rect.height", 112.0),
        )
        .modes(&modes),
    );
    f.check(
        Check::new(
            LONG,
            "long-label-inside",
            "fab-long",
            "#fab-long .sm-fab__label",
            Expect::Position {
                relation: Relation::Inside,
                other: "#fab-long",
            },
        )
        .modes(&modes),
    );
    f.check(
        Check::new(
            LONG,
            "long-scroll",
            "fab-long",
            "#fab-long",
            Expect::NoSidewaysScroll,
        )
        .modes(&modes),
    );
    f.check(
        Check::new(
            LONG,
            "long-page",
            "fab-long",
            "html",
            Expect::NoSidewaysScroll,
        )
        .modes(&modes),
    );
}

fn standard_cases(f: &mut Family) {
    let face = "#fab-std";
    f.check(Check::new(
        STANDARD,
        "std-height",
        "fab-std",
        face,
        Expect::px("rect.height", tokens::EXTENDED_HEIGHT),
    ));
    f.check(Check::new(
        STANDARD,
        "std-side",
        "fab-std",
        face,
        Expect::px("padding-left", tokens::EXTENDED_PADDING_INLINE),
    ));
    f.check(Check::new(
        STANDARD,
        "std-gap",
        "fab-std",
        face,
        Expect::px("column-gap", tokens::EXTENDED_GAP),
    ));
    f.check(Check::new(
        TYPE,
        "std-type",
        "fab-std",
        "#fab-std .sm-fab__label",
        Expect::Type(tokens::EXTENDED_TYPE_ROLE),
    ));
    f.check(
        Check::new(
            STANDARD,
            "std-contrast",
            "fab-std",
            face,
            Expect::Contrast(4.5),
        )
        .modes(SCHEMES),
    );
    f.check(
        Check::new(
            STANDARD,
            "std-forced",
            "fab-std",
            face,
            Expect::color("border-top-color", "ButtonText"),
        )
        .modes(FORCED),
    );
}
