use crate::story::*;

pub const STORY: Story = Story {
    family: "switch",
    lede: "A switch turns one setting on or off.",
    forms: Forms::Both,
    doc: Some(("docs/material-web/selection.md", Some("Switch"))),
    types: Types {
        canvas: &["SwitchOptions"],
        html: &["SwitchOptions"],
        other: &[],
    },
    controls: &[
        Control {
            id: "value",
            label: "Selected",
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
                        code: "let options = options.checked(true);",
                        uses: &[],
                    }),
                    canvas: None,
                },
            ],
        },
        Control {
            id: "icons",
            label: "Icons",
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
                        code: "let options = options.icons(true);",
                        uses: &[],
                    }),
                    canvas: Some(Line {
                        code: "options.icons = SwitchIcons::Both {\n        unselected: MaterialSymbol::Close.icon(),\n        selected: MaterialSymbol::Check.icon(),\n    };",
                        uses: &["MaterialSymbol"],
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
                        code: "let options = options.supporting_text(\"Connects to saved networks\");",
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
                        code: "options.state.disabled = true;",
                        uses: &[],
                    }),
                },
            ],
        },
    ],
};
