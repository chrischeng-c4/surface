use crate::story::*;

pub const STORY: Story = Story {
    family: "checkbox",
    lede: "A checkbox selects one or more options, or shows a mixed state.",
    forms: Forms::Both,
    doc: Some(("docs/material-web/checkbox.md", None)),
    types: Types {
        canvas: &["CheckboxOptions"],
        html: &["CheckboxOptions"],
        other: &[],
    },
    controls: &[
        Control {
            id: "value",
            label: "Value",
            form: None,
            default: 0,
            values: &[
                Value {
                    label: "Unchecked",
                    html: None,
                    canvas: None,
                },
                Value {
                    label: "Checked",
                    html: Some(Line {
                        code: "let options = options.state(CheckboxState::Checked);",
                        uses: &["CheckboxState"],
                    }),
                    canvas: None,
                },
                Value {
                    label: "Mixed",
                    html: Some(Line {
                        code: "let options = options.state(CheckboxState::Indeterminate);",
                        uses: &["CheckboxState"],
                    }),
                    canvas: None,
                },
            ],
        },
        Control {
            id: "error",
            label: "Error",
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
                        code: "let options = options.error(\"Accept the terms to continue\");",
                        uses: &[],
                    }),
                    canvas: Some(Line {
                        code: "options.error = true;\n    options.error_description = Some(\"terms-error\");",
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
                        code: "let options = options.supporting_text(\"Required to continue\");",
                        uses: &[],
                    }),
                    canvas: None,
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
                        code: "options.disabled = true;",
                        uses: &[],
                    }),
                },
            ],
        },
    ],
};
