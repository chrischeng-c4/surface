use crate::story::*;

pub const STORY: Story = Story {
    family: "text-fields",
    lede: "A text field takes one line or several lines of text.",
    forms: Forms::Both,
    doc: Some(("docs/material-web/text-field.md", None)),
    types: Types {
        canvas: &["OutlinedTextFieldOptions"],
        html: &["TextFieldOptions"],
        other: &["TextFieldOptions"],
    },
    controls: &[
        Control {
            id: "appearance",
            label: "Appearance",
            form: None,
            default: 0,
            values: &[
                Value {
                    label: "Outlined",
                    html: None,
                    canvas: None,
                },
                Value {
                    label: "Filled",
                    html: Some(Line {
                        code: "let options = options.appearance(TextFieldAppearance::Filled);",
                        uses: &["TextFieldAppearance"],
                    }),
                    canvas: Some(Line {
                        code: "//@ call theme\n        .filled_text_field(options, on_input)\n        .expect(\"valid text field\")",
                        uses: &[],
                    }),
                },
            ],
        },
        Control {
            id: "editing",
            label: "Editing",
            form: None,
            default: 0,
            values: &[
                Value {
                    label: "Editable",
                    html: None,
                    canvas: None,
                },
                Value {
                    label: "Read-only",
                    html: Some(Line {
                        code: "let options = options.readonly(true);",
                        uses: &[],
                    }),
                    canvas: Some(Line {
                        code: "options.editability = TextFieldEditability::ReadOnly;",
                        uses: &[],
                    }),
                },
                Value {
                    label: "Disabled",
                    html: Some(Line {
                        code: "let options = options.disabled(true);",
                        uses: &[],
                    }),
                    canvas: Some(Line {
                        code: "options.editability = TextFieldEditability::Disabled;",
                        uses: &[],
                    }),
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
                        code: "let options = options.error(\"Enter a valid email address\");",
                        uses: &[],
                    }),
                    canvas: Some(Line {
                        code: "options.error = Some(\"Enter a valid email address\");",
                        uses: &[],
                    }),
                },
            ],
        },
        Control {
            id: "supporting",
            label: "Supporting text",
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
                        code: "let options = options.supporting_text(\"We reply here.\");",
                        uses: &[],
                    }),
                    canvas: Some(Line {
                        code: "options.supporting_text = Some(\"We reply here.\");",
                        uses: &[],
                    }),
                },
            ],
        },
        Control {
            id: "required",
            label: "Required",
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
                        code: "let options = options.required(true);",
                        uses: &[],
                    }),
                    canvas: None,
                },
            ],
        },
    ],
};
