use crate::story::*;

pub const STORY: Story = Story {
    family: "select",
    lede: "A select takes one value from a list that opens on press.",
    forms: Forms::Both,
    doc: Some(("docs/material-web/selection.md", Some("Select"))),
    types: Types {
        canvas: &["SelectOptions", "SelectOption"],
        html: &["SelectOptions", "SelectOption"],
        other: &[],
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
                        code: "let options = options.appearance(SelectAppearance::Filled);",
                        uses: &["SelectAppearance"],
                    }),
                    canvas: Some(Line {
                        code: "options.appearance = SelectAppearance::Filled;",
                        uses: &["SelectAppearance"],
                    }),
                },
            ],
        },
        Control {
            id: "value",
            label: "Value",
            form: None,
            default: 0,
            values: &[
                Value {
                    label: "None",
                    html: None,
                    canvas: None,
                },
                // The canvas takes the value from the application.
                Value {
                    label: "Weekly",
                    html: Some(Line {
                        code: "let options = options.selected_value(\"weekly\");",
                        uses: &[],
                    }),
                    canvas: None,
                },
            ],
        },
        Control {
            id: "supporting",
            label: "Supporting line",
            form: None,
            default: 0,
            values: &[
                Value {
                    label: "None",
                    html: None,
                    canvas: None,
                },
                Value {
                    label: "Supporting text",
                    html: Some(Line {
                        code: "let options = options.supporting_text(\"Sent by email.\");",
                        uses: &[],
                    }),
                    canvas: Some(Line {
                        code: "options.supporting_text = Some(\"Sent by email.\");",
                        uses: &[],
                    }),
                },
                Value {
                    label: "Error",
                    html: Some(Line {
                        code: "let options = options.error(\"Choose a report period\");",
                        uses: &[],
                    }),
                    canvas: Some(Line {
                        code: "options.error = Some(\"Choose a report period\");",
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
                        code: "options.disabled = true;",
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
                        code: "let monthly = monthly.disabled(true);",
                        uses: &[],
                    }),
                    canvas: Some(Line {
                        code: "monthly.disabled = true;",
                        uses: &[],
                    }),
                },
            ],
        },
        Control {
            id: "icon",
            label: "Leading icon",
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
                        code: "let options =\n        options.leading_icon(surface_material_tokens::symbols::MaterialSymbol::CalendarToday);",
                        uses: &[],
                    }),
                    canvas: None,
                },
            ],
        },
    ],
};
