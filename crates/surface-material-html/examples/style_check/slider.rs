//! slider bubble: the "Material rules" table of
//! `docs/material-web/inputs-extended.md`.

use surface_material_html::{slider, Node, Plain, SliderOptions};

use crate::case::{Check, Expect, Family, Relation, Rule, LIGHT, NARROW, RTL};

const PLACE: Rule = Rule::met("Bubble place: over the handle, inside the control, no scroll");
const NO_SCRIPT: Rule = Rule::met("Without the script: the bubble is not shown");

fn node(id: &'static str, value: f64) -> Vec<Node<Plain>> {
    let options = SliderOptions::new(id, "v", "Volume")
        .value(value)
        .value_format("{value} percent of the shared disk");
    slider::<Plain>(options).into_iter().collect()
}

pub fn family() -> Family {
    let mut f = Family::new("slider");
    f.page("slider-mid", &node("mid", 50.0));
    f.page("slider-high", &node("high", 100.0));
    f.page("slider-low", &node("low", 0.0));
    f.page_without_script("slider-plain", &node("plain", 50.0));
    let modes = [LIGHT, NARROW, RTL];
    f.check(
        Check::new(
            PLACE,
            "centered",
            "slider-mid",
            ".sm-slider__bubble",
            Expect::Position {
                relation: Relation::CenteredInline,
                other: "#mid",
            },
        )
        .modes(&modes),
    );
    for (id, page) in [("high", "slider-high"), ("low", "slider-low")] {
        // The bubble stands above the control: the probe of the elements checks
        // that it stays between the ends of the track.
        f.check(
            Check::new(
                PLACE,
                format!("{id}-unclipped"),
                page,
                ".sm-slider__bubble",
                Expect::Unclipped { margin: 0.0 },
            )
            .modes(&modes),
        );
        f.check(
            Check::new(
                PLACE,
                format!("{id}-scroll"),
                page,
                "html",
                Expect::NoSidewaysScroll,
            )
            .modes(&modes),
        );
    }
    f.check(Check::new(
        NO_SCRIPT,
        "hidden",
        "slider-plain",
        ".sm-slider__bubble",
        Expect::Style {
            prop: "display",
            equals: "none",
        },
    ));
    f
}
