use crate::story::*;

pub const STORY: Story = Story {
    family: "buttons",
    lede: "A button runs one action: it submits a form, follows a link or calls a handler.",
    forms: Forms::Both,
    doc: Some(("docs/material-web/button.md", None)),
    types: Types {
        canvas: &["ButtonOptions"],
        html: &["ButtonOptions"],
        other: &["BaselineButtonOptions"],
    },
    controls: &[
        Control {
            id: "variant",
            label: "Variant",
            form: None,
            default: 1,
            values: &[
                Value {
                    label: "Elevated",
                    html: Some(Line {
                        code: "let options = options.appearance(ButtonAppearance::Elevated);",
                        uses: &["ButtonAppearance"],
                    }),
                    canvas: Some(Line {
                        code: "options.appearance = ButtonAppearance::Elevated;",
                        uses: &["ButtonAppearance"],
                    }),
                },
                Value {
                    label: "Filled",
                    html: None,
                    canvas: None,
                },
                Value {
                    label: "Tonal",
                    html: Some(Line {
                        code: "let options = options.appearance(ButtonAppearance::Tonal);",
                        uses: &["ButtonAppearance"],
                    }),
                    canvas: Some(Line {
                        code: "options.appearance = ButtonAppearance::Tonal;",
                        uses: &["ButtonAppearance"],
                    }),
                },
                Value {
                    label: "Outlined",
                    html: Some(Line {
                        code: "let options = options.appearance(ButtonAppearance::Outlined);",
                        uses: &["ButtonAppearance"],
                    }),
                    canvas: Some(Line {
                        code: "options.appearance = ButtonAppearance::Outlined;",
                        uses: &["ButtonAppearance"],
                    }),
                },
                Value {
                    label: "Text",
                    html: Some(Line {
                        code: "let options = options.appearance(ButtonAppearance::Text);",
                        uses: &["ButtonAppearance"],
                    }),
                    canvas: Some(Line {
                        code: "options.appearance = ButtonAppearance::Text;",
                        uses: &["ButtonAppearance"],
                    }),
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
                        code: "let options = options.size(ButtonSize::ExtraSmall);",
                        uses: &["ButtonSize"],
                    }),
                    canvas: Some(Line {
                        code: "options.size = ButtonSize::ExtraSmall;",
                        uses: &["ButtonSize"],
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
                        code: "let options = options.size(ButtonSize::Medium);",
                        uses: &["ButtonSize"],
                    }),
                    canvas: Some(Line {
                        code: "options.size = ButtonSize::Medium;",
                        uses: &["ButtonSize"],
                    }),
                },
                Value {
                    label: "Large",
                    html: Some(Line {
                        code: "let options = options.size(ButtonSize::Large);",
                        uses: &["ButtonSize"],
                    }),
                    canvas: Some(Line {
                        code: "options.size = ButtonSize::Large;",
                        uses: &["ButtonSize"],
                    }),
                },
                Value {
                    label: "Extra large",
                    html: Some(Line {
                        code: "let options = options.size(ButtonSize::ExtraLarge);",
                        uses: &["ButtonSize"],
                    }),
                    canvas: Some(Line {
                        code: "options.size = ButtonSize::ExtraLarge;",
                        uses: &["ButtonSize"],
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
                    label: "Round",
                    html: None,
                    canvas: None,
                },
                Value {
                    label: "Square",
                    html: Some(Line {
                        code: "let options = options.shape(ButtonShape::Square);",
                        uses: &["ButtonShape"],
                    }),
                    canvas: Some(Line {
                        code: "options.shape = ButtonShape::Square;",
                        uses: &["ButtonShape"],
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
