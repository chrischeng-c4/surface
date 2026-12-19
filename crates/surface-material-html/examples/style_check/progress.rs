//! progress: the "Material rules" table of `docs/material-web/progress.md`.

use surface_material_html::{linear_progress, Node, Plain, ProgressIndicatorOptions};
use surface_material_tokens::components::progress as tokens;

use crate::case::{
    role, Action, Check, Expect, Family, Mode, Relation, Rule, FORCED, LIGHT, RTL, SCHEMES,
};

const LINEAR: Rule = Rule::planned("Linear: 4 high, round ends, primary on secondary-container");
const MIRROR: Rule =
    Rule::planned("Right-to-left: fills from the right; the bar stays in the track");
const FORCED_RULE: Rule = Rule::planned("Forced colors: Highlight value inside a CanvasText edge");
const HEIGHT: Rule = Rule::met("Linear: 4 high");

fn page(family: &mut Family, id: &'static str, options: ProgressIndicatorOptions<'static>) {
    let node: Vec<Node<Plain>> = linear_progress(options).into_iter().collect();
    family.page(id, &node);
}

pub fn family() -> Family {
    let mut f = Family::new("progress");
    page(
        &mut f,
        "pg-value",
        ProgressIndicatorOptions::new("pg-value", "Upload").value(0.4),
    );
    page(
        &mut f,
        "pg-busy",
        ProgressIndicatorOptions::new("pg-busy", "Loading"),
    );
    let native = "#pg-value > .sm-progress__native";
    f.check(Check::new(
        HEIGHT,
        "height",
        "pg-value",
        "#pg-value",
        Expect::px("rect.height", tokens::LINEAR_TRACK_HEIGHT),
    ));
    f.check(Check::new(
        LINEAR,
        "native-look",
        "pg-value",
        native,
        Expect::Style {
            prop: "appearance",
            equals: "none",
        },
    ));
    f.check(
        Check::new(
            LINEAR,
            "value-color",
            "pg-value",
            native,
            Expect::Pixels {
                points: &[(0.1, 0.5), (0.3, 0.5)],
                value: role("primary"),
                differs: false,
            },
        )
        .modes(SCHEMES),
    );
    f.check(
        Check::new(
            LINEAR,
            "track-color",
            "pg-value",
            native,
            Expect::Pixels {
                points: &[(0.6, 0.5), (0.9, 0.5)],
                value: role("secondary-container"),
                differs: false,
            },
        )
        .modes(SCHEMES),
    );
    // The end of the value is round: its top corner shows the track.
    f.check(Check::new(
        LINEAR,
        "round-ends",
        "pg-value",
        native,
        Expect::Pixels {
            points: &[(0.3999, 0.01)],
            value: role("primary"),
            differs: true,
        },
    ));
    f.check(
        Check::new(
            LINEAR,
            "busy-bar",
            "pg-busy",
            ".sm-progress__bar",
            Expect::color("background-color", role("primary")),
        )
        .modes(SCHEMES),
    );
    f.check(
        Check::new(
            MIRROR,
            "rtl-value",
            "pg-value",
            native,
            Expect::Pixels {
                points: &[(0.9, 0.5), (0.7, 0.5)],
                value: role("primary"),
                differs: false,
            },
        )
        .modes(&[RTL]),
    );
    f.check(
        Check::new(
            MIRROR,
            "rtl-track",
            "pg-value",
            native,
            Expect::Pixels {
                points: &[(0.1, 0.5), (0.4, 0.5)],
                value: role("secondary-container"),
                differs: false,
            },
        )
        .modes(&[RTL]),
    );
    let moving = Mode {
        motion: true,
        ..LIGHT
    };
    let moving_rtl = Mode {
        motion: true,
        ..RTL
    };
    f.check(
        Check::new(
            MIRROR,
            "busy-inside",
            "pg-busy",
            ".sm-progress__bar",
            Expect::Position {
                relation: Relation::Inside,
                other: "#pg-busy",
            },
        )
        .before(Action::Seek(490))
        .modes(&[moving, moving_rtl]),
    );
    f.check(
        Check::new(
            FORCED_RULE,
            "forced-value",
            "pg-value",
            native,
            Expect::Pixels {
                points: &[(0.1, 0.5), (0.3, 0.5)],
                value: "Highlight".into(),
                differs: false,
            },
        )
        .modes(FORCED),
    );
    f.check(
        Check::new(
            FORCED_RULE,
            "forced-rest",
            "pg-value",
            native,
            Expect::Pixels {
                points: &[(0.6, 0.5), (0.9, 0.5)],
                value: "Highlight".into(),
                differs: true,
            },
        )
        .modes(FORCED),
    );
    f.check(
        Check::new(
            FORCED_RULE,
            "forced-edge",
            "pg-value",
            "#pg-value",
            Expect::color("border-top-color", "CanvasText"),
        )
        .modes(FORCED),
    );
    f.check(
        Check::new(
            FORCED_RULE,
            "forced-bar",
            "pg-busy",
            ".sm-progress__bar",
            Expect::color("background-color", "Highlight"),
        )
        .modes(FORCED),
    );
    f
}
