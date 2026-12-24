use crate::story::*;

pub const STORY: Story = Story {
    family: "cards",
    lede: "A card groups content about one subject.",
    forms: Forms::Both,
    doc: Some(("docs/material-web/card.md", None)),
    types: Types {
        canvas: &["MaterialCardOptions", "CardContent"],
        html: &["CardOptions", "CardContent"],
        other: &[],
    },
    controls: &[
        Control {
            id: "kind",
            label: "Kind",
            form: None,
            default: 2,
            values: &[
                Value {
                    label: "Elevated",
                    html: Some(Line {
                        code: "let options = options.kind(CardKind::Elevated);",
                        uses: &["CardKind"],
                    }),
                    canvas: Some(Line {
                        code: "options.kind = CardKind::Elevated;",
                        uses: &[],
                    }),
                },
                Value {
                    label: "Filled",
                    html: Some(Line {
                        code: "let options = options.kind(CardKind::Filled);",
                        uses: &["CardKind"],
                    }),
                    canvas: Some(Line {
                        code: "options.kind = CardKind::Filled;",
                        uses: &[],
                    }),
                },
                Value {
                    label: "Outlined",
                    html: None,
                    canvas: None,
                },
            ],
        },
        Control {
            id: "use",
            label: "Use",
            form: None,
            default: 0,
            values: &[
                Value {
                    label: "Passive",
                    html: None,
                    canvas: None,
                },
                Value {
                    label: "With actions",
                    html: Some(Line {
                        code: "let content = content.action(vec![share_button()]);",
                        uses: &[],
                    }),
                    canvas: Some(Line {
                        code: "//@ call theme.material_card(options, content, [share_button(&theme, on_press)])",
                        uses: &[],
                    }),
                },
                Value {
                    label: "Link",
                    html: Some(Line {
                        code: "let options = options.link(Href::new(\"#trip\").expect(\"valid link\"));",
                        uses: &["Href"],
                    }),
                    canvas: None,
                },
                Value {
                    label: "Press",
                    html: Some(Line {
                        code: "let options = options.press(CardButtonAction::Submit(SubmitAction::new()));",
                        uses: &["CardButtonAction", "SubmitAction"],
                    }),
                    canvas: Some(Line {
                        code: "//@ call theme.material_action_card(options, content, CardAction::Press(on_press))",
                        uses: &["CardAction"],
                    }),
                },
                Value {
                    label: "Toggle",
                    html: Some(Line {
                        code: "let options = options.toggle(false, CardButtonAction::Submit(SubmitAction::new()));",
                        uses: &["CardButtonAction", "SubmitAction"],
                    }),
                    canvas: Some(Line {
                        code: "//@ call theme.material_action_card(\n        options,\n        content,\n        CardAction::Toggle {\n            checked: selected,\n            on_toggle: on_press,\n        },\n    )",
                        uses: &["CardAction"],
                    }),
                },
                Value {
                    label: "Selected",
                    html: Some(Line {
                        code: "let options = options.toggle(true, CardButtonAction::Submit(SubmitAction::new()));",
                        uses: &["CardButtonAction", "SubmitAction"],
                    }),
                    canvas: Some(Line {
                        code: "//@ call theme.material_action_card(\n        options,\n        content,\n        CardAction::Toggle {\n            checked: selected,\n            on_toggle: on_press,\n        },\n    )",
                        uses: &["CardAction"],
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
                        code: "let content = content.supporting(\"Temples, food and the old harbor.\");",
                        uses: &[],
                    }),
                    canvas: Some(Line {
                        code: "content.supporting = Some(\"Temples, food and the old harbor.\");",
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
    ],
};
