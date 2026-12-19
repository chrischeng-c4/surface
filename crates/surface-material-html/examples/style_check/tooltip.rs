//! tooltip: the "Material rules" table of `docs/material-web/containment-extended.md`.

use surface_material_html::{
    button, tooltip, ButtonAction, ButtonOptions, Node, Plain, SubmitAction, TooltipOptions,
    TooltipPlacement,
};
use surface_material_tokens::components::tooltip as tokens;

use crate::case::{role, Check, Expect, Family, Rule, FORCED, LIGHT, NARROW, RTL, SCHEMES};

const WIDTH: Rule = Rule::planned("Width: as the text, 40 to 320, at most window less 32");
const LONG: Rule = Rule::planned("Long text wraps inside the box; long words break");
const TYPE: Rule = Rule::planned("Shared: type role Body Small");
const BOX: Rule =
    Rule::met("Box: inverse-surface, inverse-on-surface, corner 4, padding 8 and 4, 24 min");

const SENTENCE: &str = "Archive this conversation and every reply in it, so that the inbox shows only what still needs an answer from you today";
const WORD: &str =
    "https://example.com/aVeryLongPathWithoutASingleBreakInItAnywhereAtAllAndStillGoingOnAndOn";

fn page(family: &mut Family, id: &'static str, text: &'static str) {
    let trigger: Vec<Node<Plain>> = button(ButtonOptions::new(
        "go",
        "Archive",
        ButtonAction::Submit(SubmitAction::new()),
    ))
    .into_iter()
    .collect();
    let node: Vec<Node<Plain>> = tooltip(
        TooltipOptions::new(id, trigger, text)
            .placement(TooltipPlacement::Bottom)
            .open(true),
    )
    .into_iter()
    .collect();
    family.page(id, &node);
}

pub fn family() -> Family {
    let mut f = Family::new("tooltip");
    page(&mut f, "tip-short", "Archive");
    page(&mut f, "tip-long", SENTENCE);
    page(&mut f, "tip-word", WORD);
    let short = "#tip-short-tip";
    f.check(Check::new(
        WIDTH,
        "short-min",
        "tip-short",
        short,
        Expect::at_least("rect.width", tokens::MIN_WIDTH),
    ));
    f.check(Check::new(
        WIDTH,
        "short-hugs",
        "tip-short",
        short,
        Expect::Length {
            prop: "rect.width",
            px: 70.0,
            op: "max",
        },
    ));
    for (id, page) in [("long", "tip-long"), ("word", "tip-word")] {
        let popup = format!("#{page}-tip");
        let modes = [LIGHT, NARROW, RTL];
        f.check(
            Check::new(
                WIDTH,
                format!("{id}-max"),
                page,
                &popup,
                Expect::Length {
                    prop: "rect.width",
                    px: tokens::MAX_WIDTH,
                    op: "max",
                },
            )
            .modes(&modes),
        );
        f.check(
            Check::new(
                LONG,
                format!("{id}-inside"),
                page,
                &popup,
                Expect::NoSidewaysScroll,
            )
            .modes(&modes),
        );
        f.check(
            Check::new(
                LONG,
                format!("{id}-grows"),
                page,
                &popup,
                Expect::at_least("rect.height", 40.0),
            )
            .modes(&modes),
        );
    }
    f.check(
        Check::new(
            BOX,
            "background",
            "tip-short",
            short,
            Expect::color("background-color", role("inverse-surface")),
        )
        .modes(SCHEMES),
    );
    f.check(
        Check::new(
            BOX,
            "text",
            "tip-short",
            short,
            Expect::color("color", role("inverse-on-surface")),
        )
        .modes(SCHEMES),
    );
    f.check(Check::new(BOX, "contrast", "tip-short", short, Expect::Contrast(4.5)).modes(SCHEMES));
    f.check(Check::new(
        BOX,
        "corner",
        "tip-short",
        short,
        Expect::px("border-top-left-radius", tokens::PLAIN_CORNER_RADIUS),
    ));
    f.check(Check::new(
        BOX,
        "padding-inline",
        "tip-short",
        short,
        Expect::px("padding-left", tokens::PLAIN_PADDING_INLINE),
    ));
    f.check(Check::new(
        BOX,
        "padding-block",
        "tip-short",
        short,
        Expect::px("padding-top", tokens::PLAIN_PADDING_BLOCK),
    ));
    f.check(Check::new(
        BOX,
        "height",
        "tip-short",
        short,
        Expect::at_least("rect.height", tokens::PLAIN_MIN_HEIGHT),
    ));
    f.check(Check::new(
        TYPE,
        "type",
        "tip-short",
        short,
        Expect::Type(tokens::PLAIN_TYPE_ROLE),
    ));
    f.check(
        Check::new(
            BOX,
            "forced",
            "tip-short",
            short,
            Expect::color("border-top-color", "CanvasText"),
        )
        .modes(FORCED),
    );
    f
}
