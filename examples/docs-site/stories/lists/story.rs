use crate::story::*;

pub const STORY: Story = Story {
    family: "lists",
    lede: "A list shows rows of related content, which can run an action or be selected.",
    forms: Forms::Both,
    doc: Some((
        "docs/material-web/containment-extended.md",
        Some("List (`<surface-list>`)"),
    )),
    types: Types {
        canvas: &["ListOptions", "ListItem"],
        html: &["ListOptions", "ListItem"],
        other: &[
            "MultiSelectListOptions",
            "ExpandableListOptions",
            "MediaListOptions",
            "MultiActionListOptions",
            "ReorderableListOptions",
        ],
    },
    controls: &[
Control {
 id: "style",
 label: "Style",
 form: None,
 default: 0,
 values: &[
Value {
 label: "Standard",
 html: None,
 canvas: None,
 },
Value {
 label: "Segmented",
 html: Some(Line {
 code: "let options = options.style(ListStyle::Segmented);",
 uses: &["ListStyle"],
 }),
 canvas: Some(Line {
 code: "options.style = ListStyle::Segmented;",
 uses: &[],
 }),
 },
],
 },
Control {
 id: "mode",
 label: "Mode",
 form: None,
 default: 0,
 values: &[
Value {
 label: "Passive",
 html: None,
 canvas: None,
 },
Value {
 label: "Action",
 html: Some(Line {
 code: "let profile = profile.action(ListItemAction::Submit(SubmitAction::new()));\n    let messages = messages.action(ListItemAction::Submit(SubmitAction::new()));\n    let preferences = preferences.action(ListItemAction::Submit(SubmitAction::new()));",
 uses: &["ListItemAction", "SubmitAction"],
 }),
 canvas: Some(Line {
 code: "options.mode = ListMode::Action;",
 uses: &[],
 }),
 },
Value {
 label: "Single select",
 html: Some(Line {
 code: "let options = options.selection(ListSelection::Single);\n    let profile = profile.selected(true);",
 uses: &["ListSelection"],
 }),
 canvas: Some(Line {
 code: "options.mode = ListMode::SingleSelect {\n        selected_id: [\"profile\", \"messages\", \"preferences\"]\n            .into_iter()\n            .find(|id| selected(id)),\n    };",
 uses: &[],
 }),
 },
Value {
 label: "Multi select",
 html: Some(Line {
 code: "let options = options.selection(ListSelection::Multiple);\n    let profile = profile.selected(true);\n    let messages = messages.selected(true);",
 uses: &["ListSelection"],
 }),
 canvas: Some(Line {
 code: "//@ call theme.multi_select_list(\n        MultiSelectListOptions {\n            id: options.id,\n            name: options.name,\n            style: options.style,\n            direction: options.direction,\n            is_selected: selected,\n        },\n        [profile, messages, preferences],\n    )",
 uses: &["MultiSelectListOptions"],
 }),
 },
],
 },
Control {
 id: "lines",
 label: "Lines",
 form: None,
 default: 0,
 values: &[
Value {
 label: "One",
 html: None,
 canvas: None,
 },
Value {
 label: "Two",
 html: Some(Line {
 code: "let profile = profile.supporting_text(\"Name and photo\");\n    let messages = messages.supporting_text(\"From your team\");\n    let preferences = preferences.supporting_text(\"Language and theme\");",
 uses: &[],
 }),
 canvas: Some(Line {
 code: "profile.lines = ListLines::Two;\n    profile.supporting = Some(\"Name and photo\");\n    messages.lines = ListLines::Two;\n    messages.supporting = Some(\"From your team\");\n    preferences.lines = ListLines::Two;\n    preferences.supporting = Some(\"Language and theme\");",
 uses: &[],
 }),
 },
Value {
 label: "Three",
 html: Some(Line {
 code: "let profile = profile.supporting_text(\"Name and photo\");\n    let profile = profile.overline(\"Account\");\n    let messages = messages.supporting_text(\"From your team\");\n    let messages = messages.overline(\"Account\");\n    let preferences = preferences.supporting_text(\"Language and theme\");\n    let preferences = preferences.overline(\"Account\");",
 uses: &[],
 }),
 canvas: Some(Line {
 code: "profile.lines = ListLines::Three;\n    profile.overline = Some(\"Account\");\n    profile.supporting = Some(\"Name and photo\");\n    messages.lines = ListLines::Three;\n    messages.overline = Some(\"Account\");\n    messages.supporting = Some(\"From your team\");\n    preferences.lines = ListLines::Three;\n    preferences.overline = Some(\"Account\");\n    preferences.supporting = Some(\"Language and theme\");",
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
 code: "let profile = profile.leading(icon(MaterialSymbol::Person));\n    let messages = messages.leading(icon(MaterialSymbol::Mail));\n    let preferences = preferences.leading(icon(MaterialSymbol::Settings));",
 uses: &[],
 }),
 canvas: Some(Line {
 code: "profile.leading = Some(MaterialSymbol::Person.icon());\n    messages.leading = Some(MaterialSymbol::Mail.icon());\n    preferences.leading = Some(MaterialSymbol::Settings.icon());",
 uses: &["MaterialSymbol"],
 }),
 },
],
 },
Control {
 id: "disabled",
 label: "Disabled row",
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
 code: "let preferences = preferences.disabled(true);",
 uses: &[],
 }),
 canvas: Some(Line {
 code: "preferences.disabled = true;",
 uses: &[],
 }),
 },
],
 },
],
};
