use crate::story::*;

pub const STORY: Story = Story {
    family: "menus",
    lede: "A menu displays a temporary list of actions anchored to a trigger control.",
    forms: Forms::Both,
    doc: Some(("docs/material-web/menu.md", None)),
    types: Types {
        canvas: &["CommandMenuOptions", "CommandMenuItem"],
        html: &["MenuOptions", "MenuItem"],
        other: &[],
    },
    controls: &[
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
                        code: "let edit = edit.leading_icon(surface_material_tokens::symbols::MaterialSymbol::Edit);\n    let duplicate =\n        duplicate.leading_icon(surface_material_tokens::symbols::MaterialSymbol::ContentCopy);\n    let delete = delete.leading_icon(surface_material_tokens::symbols::MaterialSymbol::Delete);",
                        uses: &[],
                    }),
                    canvas: Some(Line {
                        code: "edit.leading_icon = Some(MaterialSymbol::Edit.icon().clone());\n    duplicate.leading_icon = Some(MaterialSymbol::ContentCopy.icon().clone());\n    delete.leading_icon = Some(MaterialSymbol::Delete.icon().clone());",
                        uses: &["MaterialSymbol"],
                    }),
                },
            ],
        },
        Control {
            id: "divider",
            label: "Divider",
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
                        code: "let divider = divider.or(Some(MenuEntry::Divider));",
                        uses: &[],
                    }),
                    canvas: Some(Line {
                        code: "let divider = divider.or(Some(CommandMenuEntry::Separator { id: \"separator\" }));",
                        uses: &[],
                    }),
                },
            ],
        },
        Control {
            id: "disabled",
            label: "Disabled item",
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
                        code: "let duplicate = duplicate.disabled(true);",
                        uses: &[],
                    }),
                    canvas: Some(Line {
                        code: "duplicate.disabled = true;",
                        uses: &[],
                    }),
                },
            ],
        },
        Control {
            id: "placement",
            label: "Placement",
            form: Some(Form::Html),
            default: 0,
            values: &[
                Value {
                    label: "Bottom start",
                    html: None,
                    canvas: None,
                },
                Value {
                    label: "Bottom end",
                    html: Some(Line {
                        code: "let options = options.placement(MenuPlacement::BottomEnd);",
                        uses: &["MenuPlacement"],
                    }),
                    canvas: None,
                },
                Value {
                    label: "Top start",
                    html: Some(Line {
                        code: "let options = options.placement(MenuPlacement::TopStart);",
                        uses: &["MenuPlacement"],
                    }),
                    canvas: None,
                },
                Value {
                    label: "Top end",
                    html: Some(Line {
                        code: "let options = options.placement(MenuPlacement::TopEnd);",
                        uses: &["MenuPlacement"],
                    }),
                    canvas: None,
                },
            ],
        },
        Control {
            id: "shortcut",
            label: "Shortcut text",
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
                        code: "let edit = edit.trailing_text(\"Ctrl+E\");\n    let duplicate = duplicate.trailing_text(\"Ctrl+D\");\n    let delete = delete.trailing_text(\"Del\");",
                        uses: &[],
                    }),
                    canvas: None,
                },
            ],
        },
    ],
};
