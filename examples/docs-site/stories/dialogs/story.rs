use crate::story::*;

pub const STORY: Story = Story {
    family: "dialogs",
    lede: "A dialog presents a modal decision or focused content.",
    forms: Forms::Both,
    doc: Some(("docs/material-web/dialog.md", None)),
    types: Types {
        canvas: &[
            "BasicDialogOptions",
            "BasicDialogContent",
            "BasicDialogConfirmOptions",
        ],
        html: &["DialogOptions"],
        other: &["FullScreenDialogOptions"],
    },
    controls: &[
        Control {
            id: "icon",
            label: "Icon",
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
                        code: "let options = options.icon(surface_material_tokens::symbols::MaterialSymbol::Delete);",
                        uses: &[],
                    }),
                    canvas: Some(Line {
                        code: "options.icon = Some(\"!\");",
                        uses: &[],
                    }),
                },
            ],
        },
        Control {
            id: "supporting",
            label: "Supporting text",
            form: None,
            default: 1,
            values: &[
                Value {
                    label: "Off",
                    html: None,
                    canvas: None,
                },
                Value {
                    label: "On",
                    html: Some(Line {
                        code: "let options = options.supporting_text(\"This cannot be undone.\");",
                        uses: &[],
                    }),
                    canvas: Some(Line {
                        code: "options.supporting = Some(\"This cannot be undone.\");",
                        uses: &[],
                    }),
                },
            ],
        },
        Control {
            id: "actions",
            label: "Actions",
            form: None,
            default: 1,
            values: &[
                Value {
                    label: "One",
                    html: Some(Line {
                        code: "actions.remove(0);",
                        uses: &[],
                    }),
                    canvas: Some(Line {
                        code: "content.cancel = None;",
                        uses: &[],
                    }),
                },
                Value {
                    label: "Two",
                    html: None,
                    canvas: None,
                },
            ],
        },
        Control {
            id: "backdrop",
            label: "Backdrop closes",
            form: None,
            default: 1,
            values: &[
                Value {
                    label: "Off",
                    html: Some(Line {
                        code: "let options = options.close_on_backdrop(false);",
                        uses: &[],
                    }),
                    canvas: Some(Line {
                        code: "options.dismissal = ModalDismissal::Escape;",
                        uses: &[],
                    }),
                },
                Value {
                    label: "On",
                    html: None,
                    canvas: None,
                },
            ],
        },
        Control {
            id: "style",
            label: "Confirm style",
            form: Some(Form::Canvas),
            default: 0,
            values: &[
                Value {
                    label: "Text",
                    html: None,
                    canvas: None,
                },
                Value {
                    label: "Filled",
                    html: None,
                    canvas: Some(Line {
                        code: "confirm.style = BasicDialogConfirmStyle::Filled;",
                        uses: &[],
                    }),
                },
            ],
        },
        Control {
            id: "confirm",
            label: "Confirm disabled",
            form: Some(Form::Canvas),
            default: 0,
            values: &[
                Value {
                    label: "Off",
                    html: None,
                    canvas: None,
                },
                Value {
                    label: "On",
                    html: None,
                    canvas: Some(Line {
                        code: "confirm.disabled = true;",
                        uses: &[],
                    }),
                },
            ],
        },
    ],
};
