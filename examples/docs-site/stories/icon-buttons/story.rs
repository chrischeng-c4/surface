use crate::story::*;

/// Toggle off and Toggle on make the same canvas code: the state is the
/// `selected` argument of the sample.
const CANVAS_TOGGLE: Line = Line {
    code: "if let MaterialIcon::Command(off) = icon {\n        let on = MaterialSymbol::Favorite.filled();\n        icon = MaterialIcon::Toggle {\n            checked: selected,\n            off,\n            on,\n        };\n    }",
    uses: &[],
};

pub const STORY: Story = Story {
    family: "icon-buttons",
    lede: "An icon button runs one action, or turns one option on or off, with an icon and no visible label.",
    forms: Forms::Both,
    doc: Some((
        "docs/material-web/actions-extended.md",
        Some("Icon Button (`<surface-icon-button>`)"),
    )),
    types: Types {
        canvas: &["IconButtonOptions"],
        html: &["IconButtonOptions"],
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
                    label: "Standard",
                    html: None,
                    canvas: None,
                },
                Value {
                    label: "Filled",
                    html: Some(Line {
                        code: "let options = options.appearance(IconButtonAppearance::Filled);",
                        uses: &["IconButtonAppearance"],
                    }),
                    canvas: Some(Line {
                        code: "options.kind = IconButtonKind::Filled;",
                        uses: &[],
                    }),
                },
                Value {
                    label: "Tonal",
                    html: Some(Line {
                        code: "let options = options.appearance(IconButtonAppearance::Tonal);",
                        uses: &["IconButtonAppearance"],
                    }),
                    canvas: Some(Line {
                        code: "options.kind = IconButtonKind::Tonal;",
                        uses: &[],
                    }),
                },
                Value {
                    label: "Outlined",
                    html: Some(Line {
                        code: "let options = options.appearance(IconButtonAppearance::Outlined);",
                        uses: &["IconButtonAppearance"],
                    }),
                    canvas: Some(Line {
                        code: "options.kind = IconButtonKind::Outlined;",
                        uses: &[],
                    }),
                },
            ],
        },
        Control {
            id: "type",
            label: "Type",
            form: None,
            default: 0,
            values: &[
                Value {
                    label: "Command",
                    html: None,
                    canvas: None,
                },
                Value {
                    label: "Toggle off",
                    html: Some(Line {
                        code: "let filled = IconSource::SymbolFilled(MaterialSymbol::Favorite);\n    let options = options.selected_icon(filled);\n    let options = options.selected(false).data(\"data-sm-toggle\", \"client\");",
                        uses: &[],
                    }),
                    canvas: Some(CANVAS_TOGGLE),
                },
                Value {
                    label: "Toggle on",
                    html: Some(Line {
                        code: "let filled = IconSource::SymbolFilled(MaterialSymbol::Favorite);\n    let options = options.selected_icon(filled);\n    let options = options.selected(true).data(\"data-sm-toggle\", \"client\");",
                        uses: &[],
                    }),
                    canvas: Some(CANVAS_TOGGLE),
                },
            ],
        },
        Control {
            id: "size",
            label: "Size",
            form: None,
            default: 1,
            values: &[
                Value {
                    label: "Extra small",
                    html: Some(Line {
                        code: "let options = options.size(IconButtonSize::ExtraSmall);",
                        uses: &["IconButtonSize"],
                    }),
                    canvas: Some(Line {
                        code: "options.size = IconButtonSize::ExtraSmall;",
                        uses: &[],
                    }),
                },
                Value {
                    label: "Small",
                    html: None,
                    canvas: None,
                },
                Value {
                    label: "Medium",
                    html: Some(Line {
                        code: "let options = options.size(IconButtonSize::Medium);",
                        uses: &["IconButtonSize"],
                    }),
                    canvas: Some(Line {
                        code: "options.size = IconButtonSize::Medium;",
                        uses: &[],
                    }),
                },
                Value {
                    label: "Large",
                    html: Some(Line {
                        code: "let options = options.size(IconButtonSize::Large);",
                        uses: &["IconButtonSize"],
                    }),
                    canvas: Some(Line {
                        code: "options.size = IconButtonSize::Large;",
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
