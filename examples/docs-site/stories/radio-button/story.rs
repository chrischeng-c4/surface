use crate::story::*;

pub const STORY: Story = Story {
    family: "radio-button",
    lede: "Radio buttons select one option from a named group.",
    forms: Forms::Both,
    doc: Some((
        "docs/material-web/selection.md",
        Some("Radio and Radio Group"),
    )),
    types: Types {
        canvas: &["RadioGroupOptions", "RadioOptions"],
        html: &["RadioGroupOptions", "RadioOption"],
        other: &["RadioOptions"],
    },
    controls: &[
        Control {
            id: "value",
            label: "Selected",
            form: None,
            default: 0,
            values: &[
                Value {
                    label: "Standard",
                    html: Some(Line {
                        code: "let options = options.selected_value(\"standard\");",
                        uses: &[],
                    }),
                    canvas: None,
                },
                Value {
                    label: "Express",
                    html: Some(Line {
                        code: "let options = options.selected_value(\"express\");",
                        uses: &[],
                    }),
                    canvas: None,
                },
                Value {
                    label: "None",
                    html: None,
                    canvas: None,
                },
            ],
        },
        Control {
            id: "orientation",
            label: "Orientation",
            form: None,
            default: 0,
            values: &[
                Value {
                    label: "Vertical",
                    html: None,
                    canvas: None,
                },
                Value {
                    label: "Horizontal",
                    html: Some(Line {
                        code: "let options = options.orientation(RadioOrientation::Horizontal);",
                        uses: &["RadioOrientation"],
                    }),
                    canvas: Some(Line {
                        code: "options.layout = RadioGroupLayout::Horizontal;",
                        uses: &[],
                    }),
                },
            ],
        },
        Control {
            id: "option",
            label: "Disabled option",
            form: None,
            default: 0,
            values: &[
                Value {
                    label: "Off",
                    html: None,
                    canvas: None,
                },
                Value {
                    label: "On",
                    html: Some(Line {
                        code: "let express = express.disabled(true);",
                        uses: &[],
                    }),
                    canvas: Some(Line {
                        code: "express.state.disabled = true;",
                        uses: &[],
                    }),
                },
            ],
        },
        Control {
            id: "disabled",
            label: "Disabled",
            form: None,
            default: 0,
            values: &[
                Value {
                    label: "Off",
                    html: None,
                    canvas: None,
                },
                Value {
                    label: "On",
                    html: Some(Line {
                        code: "let options = options.disabled(true);",
                        uses: &[],
                    }),
                    canvas: Some(Line {
                        code: "standard.state.disabled = true;\n    express.state.disabled = true;\n    pickup.state.disabled = true;",
                        uses: &[],
                    }),
                },
            ],
        },
        Control {
            id: "supporting",
            label: "Supporting text",
            form: Some(Form::Html),
            default: 0,
            values: &[
                Value {
                    label: "Off",
                    html: None,
                    canvas: None,
                },
                Value {
                    label: "On",
                    html: Some(Line {
                        code:
                            "let options = options.supporting_text(\"You can change this later.\");",
                        uses: &[],
                    }),
                    canvas: None,
                },
            ],
        },
        Control {
            id: "error",
            label: "Error",
            form: Some(Form::Html),
            default: 0,
            values: &[
                Value {
                    label: "Off",
                    html: None,
                    canvas: None,
                },
                Value {
                    label: "On",
                    html: Some(Line {
                        code: "let options = options.error(\"Choose a delivery option\");",
                        uses: &[],
                    }),
                    canvas: None,
                },
            ],
        },
    ],
};
