use crate::story::*;

pub const STORY: Story = Story {
    family: "progress-indicators",
    lede: "A progress indicator shows how far an operation has come, or that it is still running.",
    forms: Forms::Both,
    doc: Some((
        "docs/material-web/progress.md",
        Some("Progress Indicator (`progress_indicator`)"),
    )),
    types: Types {
        canvas: &["ProgressIndicatorOptions", "ProgressIndicatorColors"],
        html: &["ProgressIndicatorOptions"],
        other: &["ProgressIndicatorThickness"],
    },
    controls: &[
        Control {
            id: "type",
            label: "Type",
            form: None,
            default: 0,
            values: &[
                Value {
                    label: "Linear",
                    html: None,
                    canvas: None,
                },
                Value {
                    label: "Circular",
                    html: Some(Line {
                        code: "let options = options.kind(ProgressKind::Circular);",
                        uses: &["ProgressKind"],
                    }),
                    canvas: Some(Line {
                        code: "//@ call theme.circular_progress_indicator(options)",
                        uses: &[],
                    }),
                },
            ],
        },
        Control {
            id: "shape",
            label: "Shape",
            form: None,
            default: 0,
            values: &[
                Value {
                    label: "Flat",
                    html: None,
                    canvas: None,
                },
                Value {
                    label: "Wavy",
                    html: Some(Line {
                        code: "let options = options.shape(ProgressShape::Wavy);",
                        uses: &["ProgressShape"],
                    }),
                    canvas: Some(Line {
                        code: "options.shape = ProgressShape::Wavy;",
                        uses: &[],
                    }),
                },
            ],
        },
        Control {
            id: "progress",
            label: "Progress",
            form: None,
            default: 1,
            values: &[
                Value {
                    label: "25%",
                    html: Some(Line {
                        code: "let options = options.value(0.25);",
                        uses: &[],
                    }),
                    canvas: Some(Line {
                        code: "options.state = ProgressState::Determinate(0.25);",
                        uses: &[],
                    }),
                },
                Value {
                    label: "65%",
                    html: Some(Line {
                        code: "let options = options.value(0.65);",
                        uses: &[],
                    }),
                    canvas: Some(Line {
                        code: "options.state = ProgressState::Determinate(0.65);",
                        uses: &[],
                    }),
                },
                Value {
                    label: "100%",
                    html: Some(Line {
                        code: "let options = options.value(1.0);",
                        uses: &[],
                    }),
                    canvas: Some(Line {
                        code: "options.state = ProgressState::Determinate(1.);",
                        uses: &[],
                    }),
                },
                Value {
                    label: "Indeterminate",
                    html: None,
                    canvas: None,
                },
            ],
        },
    ],
};
