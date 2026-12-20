use crate::story::*;

pub const STORY: Story = Story {
    family: "tabs",
    lede: "Tabs organize related views into switchable panels.",
    forms: Forms::Both,
    doc: Some(("docs/material-web/tabs.md", None)),
    types: Types {
        canvas: &["TabBarOptions", "TabItem"],
        html: &["TabsOptions", "TabItem"],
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
                    label: "Primary",
                    html: None,
                    canvas: None,
                },
                Value {
                    label: "Secondary",
                    html: Some(Line {
                        code: "let options = options.appearance(TabsAppearance::Secondary);",
                        uses: &["TabsAppearance"],
                    }),
                    canvas: Some(Line {
                        code: "options.kind = TabBarKind::Secondary;",
                        uses: &[],
                    }),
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
                        code: "let general = general.icon(surface_material_tokens::symbols::MaterialSymbol::Settings);\n    let billing = billing.icon(surface_material_tokens::symbols::MaterialSymbol::Mail);\n    let team = team.icon(surface_material_tokens::symbols::MaterialSymbol::Person);",
                        uses: &[],
                    }),
                    canvas: Some(Line {
                        code: "general.icon = Some(MaterialSymbol::Settings.icon().clone());\n    billing.icon = Some(MaterialSymbol::Mail.icon().clone());\n    team.icon = Some(MaterialSymbol::Person.icon().clone());",
                        uses: &["MaterialSymbol"],
                    }),
                },
            ],
        },
        Control {
            id: "disabled",
            label: "Disabled tab",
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
                        code: "let team = team.disabled(true);",
                        uses: &[],
                    }),
                    canvas: Some(Line {
                        code: "team.disabled = true;",
                        uses: &[],
                    }),
                },
            ],
        },
        Control {
            id: "badge",
            label: "Badge",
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
                        code: "let billing = billing.badge(\"2\");",
                        uses: &[],
                    }),
                    canvas: None,
                },
            ],
        },
        Control {
            id: "activation",
            label: "Activation",
            form: Some(Form::Canvas),
            default: 0,
            values: &[
                Value {
                    label: "Manual",
                    html: None,
                    canvas: None,
                },
                Value {
                    label: "Automatic",
                    html: None,
                    canvas: Some(Line {
                        code: "options.activation = TabActivation::Automatic;",
                        uses: &[],
                    }),
                },
            ],
        },
    ],
};
