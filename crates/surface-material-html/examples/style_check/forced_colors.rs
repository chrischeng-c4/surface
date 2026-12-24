//! Forced colors of the families of issue 508, and the disabled look in normal
//! colors of the FAB menu, search and scroll field. The tables are in
//! `docs/material-web/`; the shared rules are in `docs/md3-ux-contract.md`.

use surface_material_html::{
    banner, bottom_sheet, button, button_group, card, carousel, checkbox, chip, circular_progress,
    date_picker, date_range_picker, divider, extended_fab, fab, fab_menu, icon_button, list,
    loading_indicator, nav_bar, nav_drawer, nav_rail, radio_group, scroll_field, search,
    segmented_button, select, slider, split_button, table, time_picker, toolbar, BannerOptions,
    BottomSheetOptions, ButtonAction, ButtonGroupItem, ButtonGroupOptions, ButtonOptions,
    CalendarDate, CardContent, CardOptions, CarouselItem, CarouselOptions, CheckboxOptions,
    ChipOptions, ChipRemoveAction, DatePickerOptions, DateRangePickerOptions, DividerOptions,
    Element, ExtendedFabOptions, FabMenuItem, FabMenuOptions, FabOptions, Href, IconButtonOptions,
    ListItem, ListItemAction, ListOptions, ListSelection, ListStyle, LoadingIndicatorKind,
    LoadingIndicatorOptions, MenuItem, MenuItemAction, NavBarOptions, NavDestination,
    NavDrawerOptions, NavDrawerSection, NavRailOptions, Node, Plain, ProgressIndicatorOptions,
    RadioGroupOptions, RadioOption, ScrollChoice, ScrollFieldKind, ScrollFieldOptions,
    SearchOptions, SearchSuggestion, SearchSuggestionAction, SegmentAction, SegmentItem,
    SegmentedButtonOptions, SelectAppearance, SelectOptions, SliderOptions, SplitButtonOptions,
    SubmitAction, TableColumn, TableOptions, TableRow, TimeClockFormat, TimePickerMode,
    TimePickerOptions, ToolbarOptions,
};

use surface_material_tokens::MaterialSymbol;

use crate::case::{role_at, Action, Check, Expect, Family, Relation, Rule, State, FORCED, SCHEMES};

const SELECTED: Rule =
    Rule::met("Selected, forced colors: HighlightText on Highlight, no backplate");
const RANGE: Rule = Rule::met("Range, forced colors: a Highlight line above and below");
const DISABLED: Rule = Rule::met("Disabled, forced colors: GrayText");
const EDGE: Rule = Rule::met("Forced colors: the part has an edge or a fill");
const SLIDER: Rule = Rule::met("Slider, forced colors: the active part is visible");
const CIRCULAR: Rule = Rule::met("Circular, forced colors: Highlight value, no track ring");
const LOOK: Rule = Rule::met("Disabled in normal colors: on-surface 38 % and 12 %");
const MET_DISABLED: Rule = Rule::met("Disabled, forced colors: GrayText");
const SLOT: Rule = Rule::met("Selected row: slot content stays readable");
const RING: Rule = Rule::met("Selected row, forced colors: a HighlightText focus ring");
const BOTH: Rule = Rule::met("Selected and disabled: no fill, GrayText, still told apart");
const RING_OUTER: Rule = Rule::met("Selected, forced colors: a CanvasText focus ring");
const ONCE: Rule = Rule::met("Disabled, forced colors: GrayText is not dimmed again");
const EXTRA: Rule = Rule::met("Forced colors: ring, stops and edges in system colors");
const HANDLE_RING: Rule = Rule::met("Sheet handle, forced colors: a CanvasText focus ring");
const GRID_RING: Rule = Rule::met("Table grid, forced colors: the focused cell has a ring");
const MET_EDGE: Rule = Rule::met("Forced colors: an edge in a system color");

fn submit() -> ButtonAction<Plain> {
    ButtonAction::Submit(SubmitAction::new())
}

fn check(
    f: &mut Family,
    rule: Rule,
    id: impl Into<String>,
    page: &'static str,
    selector: impl Into<String>,
    expect: Expect,
) {
    f.check(Check::new(rule, id, page, selector, expect).modes(FORCED));
}

/// The rows of a selected part: computed values and the pixels of its text.
fn selected(f: &mut Family, id: &str, page: &'static str, selector: &str, text: bool) {
    for (part, expect) in [
        (
            "adjust",
            Expect::Style {
                prop: "forced-color-adjust",
                equals: "none",
            },
        ),
        ("color", Expect::color("color", "HighlightText")),
        ("fill", Expect::color("background-color", "Highlight")),
    ] {
        check(f, SELECTED, format!("{id}-{part}"), page, selector, expect);
    }
    if text {
        check(
            f,
            SELECTED,
            format!("{id}-pixels"),
            page,
            selector,
            Expect::Glyphs {
                fill: "Highlight",
                ink: "HighlightText",
            },
        );
    }
}

fn highlight_text(f: &mut Family, id: &str, page: &'static str, selector: &str) {
    check(
        f,
        SELECTED,
        id,
        page,
        selector,
        Expect::color("color", "HighlightText"),
    );
}

fn gray(f: &mut Family, rule: Rule, id: &str, page: &'static str, selector: &str) {
    check(
        f,
        rule,
        id,
        page,
        selector,
        Expect::color("color", "GrayText"),
    );
}

fn gray_edge(f: &mut Family, rule: Rule, id: &str, page: &'static str, selector: &str) {
    check(
        f,
        rule,
        format!("{id}-edge"),
        page,
        selector,
        Expect::color("border-left-color", "GrayText"),
    );
    check(
        f,
        rule,
        format!("{id}-edge-width"),
        page,
        selector,
        Expect::at_least("border-left-width", 1.0),
    );
}

fn nodes(node: Option<Node<Plain>>) -> Vec<Node<Plain>> {
    vec![node.expect("a valid component")]
}

fn join<const N: usize>(parts: [Vec<Node<Plain>>; N]) -> Vec<Node<Plain>> {
    parts.into_iter().flatten().collect()
}

fn buttons(f: &mut Family) {
    let checked = ButtonOptions::new("b-on", "Saved", submit())
        .checked(true)
        .leading_icon(MaterialSymbol::Check);
    let off = ButtonOptions::new("b-off", "Save", submit()).disabled(true);
    f.page(
        "fc-button",
        &join([nodes(button(checked)), nodes(button(off))]),
    );
    selected(f, "button", "fc-button", "#b-on", true);
    highlight_text(f, "button-icon", "fc-button", "#b-on svg");
    gray(f, MET_DISABLED, "button-disabled", "fc-button", "#b-off");
    gray_edge(f, MET_DISABLED, "button-disabled", "fc-button", "#b-off");

    let icon =
        IconButtonOptions::new("i-off", "Edit", MaterialSymbol::Edit, submit()).disabled(true);
    f.page("fc-icon-button", &nodes(icon_button(icon)));
    gray(
        f,
        MET_DISABLED,
        "icon-button-disabled",
        "fc-icon-button",
        "#i-off",
    );

    let segment =
        |id, label| SegmentItem::new(id, label, SegmentAction::Submit(SubmitAction::new()));
    let segments = SegmentedButtonOptions::new("seg", "Range")
        .segment(segment("s-on", "Day").selected(true))
        .segment(segment("s-off", "Week").disabled(true));
    f.page("fc-segmented", &nodes(segmented_button(segments)));
    selected(f, "segmented", "fc-segmented", "#s-on", true);
    highlight_text(
        f,
        "segmented-icon",
        "fc-segmented",
        "#s-on .sm-segmented__check",
    );
    gray(
        f,
        MET_DISABLED,
        "segmented-disabled",
        "fc-segmented",
        "#s-off",
    );

    let item = |id, label| ButtonGroupItem::new(id, label, submit());
    let group = ButtonGroupOptions::new("grp", "Actions")
        .item(
            item("g-on", "New")
                .selected(true)
                .icon(MaterialSymbol::Edit),
        )
        .item(item("g-off", "Share").disabled(true))
        .item(item("g-on-off", "Print").selected(true).disabled(true));
    f.page("fc-group", &nodes(button_group(group)));
    selected(f, "group", "fc-group", "#g-on", true);
    highlight_text(f, "group-icon", "fc-group", "#g-on svg");
    for (name, id) in [
        ("group-disabled", "#g-off"),
        ("group-disabled-selected", "#g-on-off"),
    ] {
        gray(f, DISABLED, name, "fc-group", id);
        gray_edge(f, DISABLED, name, "fc-group", id);
    }

    let split = SplitButtonOptions::new("sp", "Send", submit())
        .item(MenuItem::new(
            "Later",
            MenuItemAction::Submit(SubmitAction::new()),
        ))
        .disabled(true);
    f.page("fc-split", &nodes(split_button(split)));
    for part in ["leading", "trailing"] {
        let selector = format!(".sm-split-button__{part}");
        gray(f, DISABLED, &format!("split-{part}"), "fc-split", &selector);
        gray_edge(f, DISABLED, &format!("split-{part}"), "fc-split", &selector);
    }

    let plain = FabOptions::new("fab-off", "Edit", MaterialSymbol::Edit, submit()).disabled(true);
    let wide = ExtendedFabOptions::new("xfab-off", "Compose", submit())
        .icon(MaterialSymbol::Edit)
        .disabled(true);
    f.page(
        "fc-fab",
        &join([nodes(fab(plain)), nodes(extended_fab(wide))]),
    );
    for (name, id) in [("fab", "#fab-off"), ("extended-fab", "#xfab-off")] {
        gray(f, DISABLED, name, "fc-fab", id);
        gray(
            f,
            DISABLED,
            &format!("{name}-icon"),
            "fc-fab",
            &format!("{id} svg"),
        );
        gray_edge(f, DISABLED, name, "fc-fab", id);
    }
}

fn fab_menus(f: &mut Family) {
    let menu = FabMenuOptions::new("fm", "Actions", MaterialSymbol::Edit)
        .entry(FabMenuItem::new("Upload", MaterialSymbol::Edit, submit()))
        .entry(FabMenuItem::new("Rename", MaterialSymbol::Edit, submit()).disabled(true))
        .entry(
            FabMenuItem::new(
                "Open",
                MaterialSymbol::Edit,
                ButtonAction::Link(Href::new("#go").expect("a valid href")),
            )
            .disabled(true),
        )
        .open(true);
    f.page_with_css(
        "fc-fab-menu",
        "surface-fab-menu { margin-block-start: 260px; margin-inline-start: 200px; }",
        &nodes(fab_menu(menu)),
    );
    for (kind, selector) in [
        (
            "button",
            ".sm-fab-menu__item:nth-child(2) > .sm-fab-menu__action",
        ),
        (
            "link",
            ".sm-fab-menu__item:nth-child(3) > .sm-fab-menu__action",
        ),
    ] {
        let label = format!("{selector} .sm-fab-menu__action-label");
        let icon = format!("{selector} svg");
        for (part, target, expect) in [
            (
                "fill",
                selector.to_owned(),
                Expect::color("background-color", role_at("on-surface", 0.12)),
            ),
            (
                "shadow",
                selector.to_owned(),
                Expect::Style {
                    prop: "box-shadow",
                    equals: "none",
                },
            ),
            (
                "label",
                label,
                Expect::color("color", role_at("on-surface", 0.38)),
            ),
            (
                "icon",
                icon.clone(),
                Expect::color("color", role_at("on-surface", 0.38)),
            ),
        ] {
            f.check(
                Check::new(
                    LOOK,
                    format!("fab-menu-{kind}-{part}"),
                    "fc-fab-menu",
                    target,
                    expect,
                )
                .modes(SCHEMES),
            );
        }
        f.check(
            Check::new(
                LOOK,
                format!("fab-menu-{kind}-hover"),
                "fc-fab-menu",
                selector,
                Expect::color("background-color", role_at("on-surface", 0.12)),
            )
            .state(State::Hover),
        );
        gray(
            f,
            DISABLED,
            &format!("fab-menu-{kind}"),
            "fc-fab-menu",
            selector,
        );
        gray(
            f,
            DISABLED,
            &format!("fab-menu-{kind}-forced-icon"),
            "fc-fab-menu",
            &icon,
        );
        gray_edge(
            f,
            DISABLED,
            &format!("fab-menu-{kind}"),
            "fc-fab-menu",
            selector,
        );
    }
}

fn lists(f: &mut Family) {
    for (page, style) in [
        ("fc-list", ListStyle::Standard),
        ("fc-list-segmented", ListStyle::Segmented),
        ("fc-list-expressive", ListStyle::Expressive),
    ] {
        let id = match style {
            ListStyle::Segmented => "ls",
            ListStyle::Expressive => "le",
            _ => "ld",
        };
        let row = ListItem::new("pick", "Reports")
            .supporting_text("Updated")
            .leading(vec![surface_material_html::icon_node(
                &MaterialSymbol::Edit.into(),
                None,
            )])
            .selected(true);
        let options = ListOptions::new(id, "Files")
            .style(style)
            .selection(ListSelection::Single)
            .item(row)
            .item(ListItem::new("other", "Notes"));
        f.page_with_css(page, ICON_SIZE, &nodes(list(options)));
        let selector = ".sm-list__item--selected";
        selected(f, page, page, selector, false);
        for part in ["headline", "supporting"] {
            let text = format!("{selector} .sm-list__{part}");
            highlight_text(f, &format!("{page}-{part}"), page, &text);
            check(
                f,
                SELECTED,
                format!("{page}-{part}-pixels"),
                page,
                text,
                Expect::Glyphs {
                    fill: "Highlight",
                    ink: "HighlightText",
                },
            );
        }
        highlight_text(f, &format!("{page}-icon"), page, &format!("{selector} svg"));
        f.check(
            Check::new(
                SELECTED,
                format!("{page}-hover"),
                page,
                selector,
                Expect::color("background-color", "Highlight"),
            )
            .state(State::Hover)
            .modes(FORCED),
        );
    }
}

fn searches(f: &mut Family) {
    let open = SearchOptions::new("se", "q", "Search")
        .suggestion(
            SearchSuggestion::new(
                "se-one",
                "Reports",
                SearchSuggestionAction::Link(Href::new("#go").expect("a valid href")),
            )
            .supporting_text("Folder")
            .leading_icon(MaterialSymbol::Edit),
        )
        .open(true);
    f.page("fc-search", &nodes(search(open)));
    let active = ".sm-search__option--active";
    for (part, selector, expect) in [
        (
            "adjust",
            active.to_owned(),
            Expect::Style {
                prop: "forced-color-adjust",
                equals: "none",
            },
        ),
        (
            "fill",
            active.to_owned(),
            Expect::color("background-color", "Highlight"),
        ),
        (
            "label",
            format!("{active} .sm-search__option-label"),
            Expect::color("color", "HighlightText"),
        ),
        (
            "supporting",
            format!("{active} .sm-search__option-supporting"),
            Expect::color("color", "HighlightText"),
        ),
        (
            "icon",
            format!("{active} svg"),
            Expect::color("color", "HighlightText"),
        ),
        (
            "pixels",
            format!("{active} .sm-search__option-label"),
            Expect::Glyphs {
                fill: "Highlight",
                ink: "HighlightText",
            },
        ),
    ] {
        f.check(
            Check::new(
                SELECTED,
                format!("search-{part}"),
                "fc-search",
                selector,
                expect,
            )
            .before(Action::Click("#se-input"))
            .before(Action::Press("ArrowDown"))
            .modes(FORCED),
        );
    }

    let off = |id, value| {
        nodes(search(
            SearchOptions::new(id, "q", "Search")
                .placeholder("Search files")
                .value(value)
                .disabled(true),
        ))
    };
    f.page("fc-search-off", &off("so", "Reports"));
    f.page("fc-search-empty", &off("sn", ""));
    let text = Expect::color("color", role_at("on-surface", 0.38));
    for (id, page, selector, pseudo) in [
        ("leading", "fc-search-off", ".sm-search__leading svg", None),
        ("text", "fc-search-off", "#so-input", None),
        ("clear", "fc-search-off", ".sm-search__clear svg", None),
        (
            "placeholder",
            "fc-search-empty",
            "#sn-input",
            Some("::placeholder"),
        ),
    ] {
        let Expect::Color { value, .. } = &text else {
            unreachable!()
        };
        let mut look = Check::new(
            LOOK,
            format!("search-disabled-{id}"),
            page,
            selector,
            Expect::color("color", value.clone()),
        )
        .modes(SCHEMES);
        let mut forced = Check::new(
            DISABLED,
            format!("search-forced-{id}"),
            page,
            selector,
            Expect::color("color", "GrayText"),
        )
        .modes(FORCED);
        if let Some(pseudo) = pseudo {
            look = look.pseudo(pseudo);
            forced = forced.pseudo(pseudo);
        }
        f.check(look);
        f.check(forced);
    }
    let bar = ".sm-search__bar";
    for state in [State::Rest, State::Hover] {
        let id = if matches!(state, State::Hover) {
            "hover"
        } else {
            "rest"
        };
        f.check(
            Check::new(
                LOOK,
                format!("search-disabled-bar-{id}"),
                "fc-search-off",
                bar,
                Expect::color("background-color", role_at("on-surface", 0.12)),
            )
            .state(state)
            .modes(SCHEMES),
        );
    }
    gray_edge(f, DISABLED, "search-bar", "fc-search-off", bar);
}

fn scroll_fields(f: &mut Family) {
    let numeric = |id, disabled| {
        let kind = ScrollFieldKind::Numeric {
            min: 0,
            max: 4,
            step: 1,
            value: 2,
            unit: Some("min"),
        };
        let mut options = ScrollFieldOptions::new(id, "m", "Minutes", kind);
        options.disabled = disabled;
        options.supporting_text = Some("Pick one");
        nodes(scroll_field(options))
    };
    f.page("fc-scroll", &numeric("sf", false));
    f.page("fc-scroll-off", &numeric("so-n", true));
    let mut choices = ScrollFieldOptions::new(
        "so-c",
        "c",
        "Size",
        ScrollFieldKind::Choices {
            options: vec![
                ScrollChoice::new("s", "Small"),
                ScrollChoice::new("l", "Large"),
            ],
            selected_id: None,
        },
    );
    choices.disabled = true;
    f.page("fc-scroll-choice", &nodes(scroll_field(choices)));
    selected(
        f,
        "scroll",
        "fc-scroll",
        ".sm-scroll-field__option--active",
        true,
    );

    let content = role_at("on-surface", 0.38);
    let fill = role_at("on-surface", 0.12);
    let active = ".sm-scroll-field__option--active";
    for (id, page, selector, prop, value) in [
        (
            "label",
            "fc-scroll-off",
            ".sm-scroll-field__label",
            "color",
            &content,
        ),
        (
            "body",
            "fc-scroll-off",
            ".sm-scroll-field__body",
            "background-color",
            &fill,
        ),
        (
            "edge",
            "fc-scroll-off",
            ".sm-scroll-field__body",
            "border-left-color",
            &content,
        ),
        ("value", "fc-scroll-off", "#so-n", "color", &content),
        ("select", "fc-scroll-choice", "#so-c", "color", &content),
        (
            "unit",
            "fc-scroll-off",
            ".sm-scroll-field__unit",
            "color",
            &content,
        ),
        (
            "support",
            "fc-scroll-off",
            ".sm-scroll-field__support",
            "color",
            &content,
        ),
        (
            "step",
            "fc-scroll-off",
            ".sm-scroll-field__step--dec svg",
            "color",
            &content,
        ),
        (
            "wheel",
            "fc-scroll-off",
            ".sm-scroll-field__wheel",
            "background-color",
            &fill,
        ),
        (
            "wheel-edge",
            "fc-scroll-off",
            ".sm-scroll-field__wheel",
            "border-left-color",
            &content,
        ),
        (
            "option",
            "fc-scroll-off",
            ".sm-scroll-field__option",
            "color",
            &content,
        ),
        (
            "active-fill",
            "fc-scroll-off",
            active,
            "background-color",
            &fill,
        ),
        ("active-color", "fc-scroll-off", active, "color", &content),
    ] {
        f.check(
            Check::new(
                LOOK,
                format!("scroll-disabled-{id}"),
                page,
                selector,
                Expect::color(prop, value.clone()),
            )
            .modes(SCHEMES),
        );
    }
    f.check(Check::new(
        LOOK,
        "scroll-disabled-select-opacity",
        "fc-scroll-choice",
        "#so-c",
        Expect::Style {
            prop: "opacity",
            equals: "1",
        },
    ));
    f.check(
        Check::new(
            LOOK,
            "scroll-disabled-step-hover",
            "fc-scroll-off",
            ".sm-scroll-field__step--dec",
            Expect::color("background-color", "transparent"),
        )
        .state(State::Hover),
    );
    for (id, page, selector) in [
        ("label", "fc-scroll-off", ".sm-scroll-field__label"),
        ("value", "fc-scroll-off", "#so-n"),
        ("select", "fc-scroll-choice", "#so-c"),
        ("unit", "fc-scroll-off", ".sm-scroll-field__unit"),
        ("support", "fc-scroll-off", ".sm-scroll-field__support"),
        ("step", "fc-scroll-off", ".sm-scroll-field__step--dec svg"),
        ("option", "fc-scroll-off", ".sm-scroll-field__option"),
        ("active", "fc-scroll-off", active),
    ] {
        gray(f, DISABLED, &format!("scroll-forced-{id}"), page, selector);
    }
    for (id, selector) in [
        ("body", ".sm-scroll-field__body"),
        ("wheel", ".sm-scroll-field__wheel"),
        ("active", active),
    ] {
        gray_edge(
            f,
            DISABLED,
            &format!("scroll-{id}"),
            "fc-scroll-off",
            selector,
        );
    }
}

fn day(day: u8) -> CalendarDate {
    CalendarDate {
        year: 2026,
        month: 12,
        day,
    }
}

fn pickers(f: &mut Family) {
    let range = DateRangePickerOptions::new("dr", "from", "to", "Stay")
        .range(Some(day(16)), Some(day(22)))
        .display_month(2026, 12)
        .open(true);
    f.page("fc-date", &nodes(date_range_picker(range)));
    selected(f, "date", "fc-date", "[data-sm-date=\"2026-12-16\"]", true);
    let cell = ".sm-date-picker__cell:has(> [data-sm-date=\"2026-12-18\"])";
    for side in ["top", "bottom"] {
        let (color, width) = match side {
            "top" => ("border-top-color", "border-top-width"),
            _ => ("border-bottom-color", "border-bottom-width"),
        };
        check(
            f,
            RANGE,
            format!("range-{side}"),
            "fc-date",
            cell,
            Expect::color(color, "Highlight"),
        );
        check(
            f,
            RANGE,
            format!("range-{side}-width"),
            "fc-date",
            cell,
            Expect::px(width, 1.0),
        );
    }
    let off = DatePickerOptions::new("dd", "d", "Date")
        .value(day(16))
        .min(day(10))
        .display_month(2026, 12)
        .open(true);
    f.page("fc-date-off", &nodes(date_picker(off)));
    gray(
        f,
        MET_DISABLED,
        "date-day",
        "fc-date-off",
        "[data-sm-date=\"2026-12-02\"]",
    );

    let dial = TimePickerOptions::new("tp", "t", "Time")
        .mode(TimePickerMode::Dial)
        .format(TimeClockFormat::Hour12)
        .time(15, 30)
        .open(true);
    f.page("fc-time", &nodes(time_picker(dial)));
    selected(
        f,
        "period",
        "fc-time",
        ".sm-time-picker__period-btn--active",
        true,
    );
    // The face is a drawing: `fill` and `stroke` are its colors.
    for (part, selector, prop, color) in [
        (
            "handle",
            ".sm-time-picker__dial-handle",
            "fill",
            "Highlight",
        ),
        ("hand", ".sm-time-picker__dial-hand", "stroke", "Highlight"),
        (
            "covered",
            ".sm-time-picker__dial-covered",
            "fill",
            "HighlightText",
        ),
        ("number", ".sm-time-picker__dial-mark", "fill", "CanvasText"),
        (
            "edge",
            ".sm-time-picker__dial",
            "border-top-color",
            "CanvasText",
        ),
    ] {
        check(
            f,
            SELECTED,
            format!("dial-{part}"),
            "fc-time",
            selector,
            Expect::color(prop, color),
        );
    }
    check(
        f,
        SELECTED,
        "dial-pixels",
        "fc-time",
        ".sm-time-picker__dial-mark--active",
        glyphs("Highlight", "HighlightText"),
    );
}

fn forms(f: &mut Family) {
    let chips = join([
        nodes(chip(ChipOptions::new("c-off", "Draft").disabled(true))),
        nodes(chip(
            ChipOptions::new("c-on-off", "Final")
                .selected(true)
                .disabled(true),
        )),
        nodes(chip(
            ChipOptions::new("c-rm", "Tag")
                .remove(ChipRemoveAction::Submit(SubmitAction::new()))
                .disabled(true),
        )),
    ]);
    f.page("fc-chip", &chips);
    for (name, selector) in [
        ("chip", ".sm-chip:nth-of-type(1)"),
        ("chip-selected", "#c-on-off"),
        ("chip-removable", ".sm-chip--removable"),
    ] {
        let selector = if name == "chip" { "#c-off" } else { selector };
        gray(f, DISABLED, name, "fc-chip", selector);
        gray_edge(f, DISABLED, name, "fc-chip", selector);
    }
    gray(f, DISABLED, "chip-remove", "fc-chip", ".sm-chip__remove");

    let radios = RadioGroupOptions::new("rg", "plan", "Plan")
        .option(RadioOption::new("r-on", "a", "Annual"))
        .option(RadioOption::new("r-off", "m", "Monthly"))
        .selected_value("a")
        .disabled(true);
    f.page("fc-radio", &nodes(radio_group(radios)));
    for (name, id) in [("radio-selected", "r-on"), ("radio", "r-off")] {
        check(
            f,
            DISABLED,
            format!("{name}-circle"),
            "fc-radio",
            format!("#{id} + .sm-radio__circle"),
            Expect::color("border-top-color", "GrayText"),
        );
        gray(
            f,
            DISABLED,
            &format!("{name}-label"),
            "fc-radio",
            &format!("label[for=\"{id}\"]"),
        );
    }
    check(
        f,
        DISABLED,
        "radio-selected-dot",
        "fc-radio",
        "#r-on + .sm-radio__circle .sm-radio__dot",
        Expect::color("background-color", "GrayText"),
    );

    for (page, id, appearance) in [
        ("fc-select", "so-o", SelectAppearance::Outlined),
        ("fc-select-filled", "so-f", SelectAppearance::Filled),
    ] {
        let mut options = SelectOptions::new(id, "region", "Region")
            .option("a", "Asia")
            .selected_value("a");
        options.appearance = appearance;
        options.disabled = true;
        options.leading_icon = Some(MaterialSymbol::Edit.into());
        f.page(page, &nodes(select(options)));
        gray(
            f,
            DISABLED,
            &format!("{page}-value"),
            page,
            &format!("#{id}"),
        );
        for part in ["label", "arrow", "icon"] {
            gray(
                f,
                DISABLED,
                &format!("{page}-{part}"),
                page,
                &format!(".sm-select__{part}"),
            );
        }
    }
    gray_edge(
        f,
        DISABLED,
        "select-outline",
        "fc-select",
        ".sm-select__outline",
    );
    gray_edge(
        f,
        DISABLED,
        "select-face",
        "fc-select-filled",
        ".sm-select__face",
    );

    let range = |id, disabled| {
        let mut options = SliderOptions::new(id, "v", "Volume").value(40.0);
        options.disabled = disabled;
        nodes(slider(options))
    };
    f.page("fc-slider", &range("sl", false));
    f.page("fc-slider-off", &range("sl-off", true));
    for (page, id, color, edge, rule) in [
        ("fc-slider", "#sl", "Highlight", "CanvasText", SLIDER),
        ("fc-slider-off", "#sl-off", "GrayText", "GrayText", DISABLED),
    ] {
        // Active part, handle above the track, and the edge of the inactive part.
        for (part, points, value) in [
            ("active", &[(0.1, 0.5), (0.3, 0.5)][..], color),
            ("handle", &[(0.4, 0.1), (0.4, 0.9)][..], color),
            ("edge", &[(0.7, 0.24), (0.9, 0.24)][..], edge),
        ] {
            check(
                f,
                rule,
                format!("{page}-{part}"),
                page,
                id,
                Expect::Pixels {
                    points,
                    value: value.to_owned(),
                    differs: false,
                },
            );
        }
    }

    let mut box_options = CheckboxOptions::new("cb", "v", "Accept");
    box_options.disabled = true;
    f.page("fc-checkbox", &nodes(checkbox(box_options)));
    gray(
        f,
        MET_DISABLED,
        "checkbox-label",
        "fc-checkbox",
        ".sm-checkbox__label",
    );
}

fn destination(id: &'static str) -> NavDestination<'static> {
    NavDestination::new(
        id,
        "Alerts",
        Href::new("#go").expect("a valid href"),
        MaterialSymbol::Edit,
    )
}

fn navigation(f: &mut Family) {
    let items = |prefix: [&'static str; 2]| {
        [
            destination(prefix[0]).badge("3"),
            destination(prefix[1]).disabled(true),
        ]
    };
    let mut bar = NavBarOptions::new("nb", "Main");
    for item in items(["nb-a", "nb-b"]) {
        bar = bar.destination(item);
    }
    f.page("fc-nav-bar", &nodes(nav_bar(bar)));
    let mut rail = NavRailOptions::new("nr", "Main");
    for item in items(["nr-a", "nr-b"]) {
        rail = rail.destination(item);
    }
    f.page("fc-nav-rail", &nodes(nav_rail(rail)));
    let drawer = NavDrawerOptions::modal("nd", "Main")
        .open(true)
        .section(NavDrawerSection::new(items(["nd-a", "nd-b"])));
    f.page("fc-drawer", &nodes(nav_drawer(drawer)));

    for (page, block, link, rule) in [
        ("fc-nav-bar", "nav-bar", "#nb-b", DISABLED),
        ("fc-nav-rail", "nav-rail", "#nr-b", DISABLED),
        ("fc-drawer", "drawer", "#nd-b", DISABLED),
    ] {
        gray(f, rule, &format!("{block}-disabled"), page, link);
        gray(
            f,
            rule,
            &format!("{block}-disabled-icon"),
            page,
            &format!("{link} svg"),
        );
        gray(
            f,
            rule,
            &format!("{block}-disabled-label"),
            page,
            &format!("{link} .sm-{block}__label"),
        );
    }
    for (page, block, link) in [
        ("fc-nav-bar", "nav-bar", "#nb-a"),
        ("fc-nav-rail", "nav-rail", "#nr-a"),
    ] {
        let badge = format!("{link} .sm-{block}__badge--label");
        for (part, expect) in [
            (
                "adjust",
                Expect::Style {
                    prop: "forced-color-adjust",
                    equals: "none",
                },
            ),
            ("edge", Expect::color("border-top-color", "CanvasText")),
            ("edge-width", Expect::at_least("border-top-width", 1.0)),
            ("fill", Expect::color("background-color", "Canvas")),
            ("color", Expect::color("color", "CanvasText")),
        ] {
            check(
                f,
                EDGE,
                format!("{block}-badge-{part}"),
                page,
                badge.clone(),
                expect,
            );
        }
        let icon = match block {
            "nav-bar" => "#nb-a .sm-nav-bar__icon",
            _ => "#nr-a .sm-nav-rail__icon",
        };
        check(
            f,
            EDGE,
            format!("{block}-badge-clear"),
            page,
            badge,
            Expect::Position {
                relation: Relation::PastCenter,
                other: icon,
            },
        );
    }
    check(
        f,
        EDGE,
        "drawer-modal-edge",
        "fc-drawer",
        ".sm-drawer__panel",
        Expect::color("border-right-color", "CanvasText"),
    );
    check(
        f,
        EDGE,
        "drawer-modal-edge-width",
        "fc-drawer",
        ".sm-drawer__panel",
        Expect::px("border-right-width", 1.0),
    );
}

fn surfaces(f: &mut Family) {
    let sheet = BottomSheetOptions::new("bs", "Options")
        .open(true)
        .show_drag_handle(true);
    f.page("fc-sheet", &nodes(bottom_sheet(sheet)));
    check(
        f,
        EDGE,
        "sheet-handle",
        "fc-sheet",
        ".sm-sheet__handle",
        Expect::Pixels {
            points: &[(0.3, 0.5), (0.5, 0.5), (0.7, 0.5)],
            value: "CanvasText".to_owned(),
            differs: false,
        },
    );
    ring_in(
        f,
        HANDLE_RING,
        "sheet-handle",
        "fc-sheet",
        "#bs button.sm-sheet__handle-wrap",
        None,
        "CanvasText",
    );
    check(
        f,
        MET_EDGE,
        "sheet-edge",
        "fc-sheet",
        ".sm-sheet__surface",
        Expect::color("border-top-color", "CanvasText"),
    );

    let contained =
        LoadingIndicatorOptions::new("ld-c", "Loading").kind(LoadingIndicatorKind::Contained);
    f.page("fc-loading", &nodes(loading_indicator(contained)));
    check(
        f,
        EDGE,
        "loading-edge",
        "fc-loading",
        "#ld-c",
        Expect::color("border-top-color", "CanvasText"),
    );
    check(
        f,
        EDGE,
        "loading-edge-width",
        "fc-loading",
        "#ld-c",
        Expect::px("border-top-width", 1.0),
    );

    let ring = ProgressIndicatorOptions::circular("pc", "Upload").value(0.4);
    f.page("fc-circular", &nodes(circular_progress(ring)));
    check(
        f,
        CIRCULAR,
        "circular-value",
        "fc-circular",
        ".sm-progress__indicator-circle",
        Expect::color("stroke", "Highlight"),
    );
    check(
        f,
        CIRCULAR,
        "circular-track",
        "fc-circular",
        ".sm-progress__track-circle",
        Expect::Style {
            prop: "stroke",
            equals: "none",
        },
    );

    f.page(
        "fc-banner",
        &nodes(banner(BannerOptions::new("bn", "Saved"))),
    );
    check(
        f,
        MET_EDGE,
        "banner-edge",
        "fc-banner",
        "#bn",
        Expect::color("border-top-color", "CanvasText"),
    );
    let tools = ToolbarOptions::new("tb", "Format").items(vec![nodes(icon_button(
        IconButtonOptions::new("tb-a", "Edit", MaterialSymbol::Edit, submit()),
    ))]);
    f.page("fc-toolbar", &nodes(toolbar(tools)));
    check(
        f,
        MET_EDGE,
        "toolbar-edge",
        "fc-toolbar",
        "#tb",
        Expect::color("border-top-color", "CanvasText"),
    );
}

/// Families with nothing to change in issue 508. Their edges stay.
fn unchanged(f: &mut Family) {
    let cell = |text: &str| vec![Node::text(text.to_owned())];
    let data = TableOptions::new("tbl", "Files")
        .column(TableColumn::new("name", "Name"))
        .row(TableRow::new("r1", [cell("Reports")]).selected(true));
    f.page("fc-table", &nodes(table(data)));
    check(
        f,
        MET_EDGE,
        "table-edge",
        "fc-table",
        ".sm-table",
        Expect::color("border-top-color", "CanvasText"),
    );

    let slides = CarouselOptions::new("cr", "Photos")
        .item(CarouselItem::new("one", "One", cell("One")))
        .item(CarouselItem::new("two", "Two", cell("Two")));
    f.page("fc-carousel", &nodes(carousel(slides)));
    check(
        f,
        MET_EDGE,
        "carousel-edge",
        "fc-carousel",
        ".sm-carousel__item",
        Expect::color("border-top-color", "CanvasText"),
    );

    f.page("fc-divider", &nodes(divider(DividerOptions::new())));
    check(
        f,
        MET_EDGE,
        "divider-line",
        "fc-divider",
        ".sm-divider",
        Expect::color("background-color", "CanvasText"),
    );

    let content = CardContent::new().title("Plan").supporting("Monthly");
    f.page("fc-card", &nodes(card(CardOptions::new("cd"), content)));
    check(
        f,
        MET_EDGE,
        "card-edge",
        "fc-card",
        "#cd",
        Expect::color("border-top-color", "CanvasText"),
    );
}

const ICON_SIZE: &str = ".sm-list__leading svg { inline-size: 24px; block-size: 24px; }";

fn glyphs(fill: &'static str, ink: &'static str) -> Expect {
    Expect::Glyphs { fill, ink }
}

fn element(
    tag: &'static str,
    attrs: &[(&'static str, &'static str)],
    child: Node<Plain>,
) -> Node<Plain> {
    let mut element = Element::new(tag);
    for (name, value) in attrs {
        element = element.attr(*name, *value);
    }
    element.child(child).into_node()
}

/// Controls and content in the slots of a selected row.
fn slots(f: &mut Family) {
    let edit = IconButtonOptions::new("slot-icon", "Edit", MaterialSymbol::Edit, submit());
    let open = ButtonOptions::new("slot-button", "Open", submit());
    let link = element(
        "a",
        &[("href", "#go"), ("id", "slot-link")],
        element("span", &[], Node::text("Help".to_owned())),
    );
    let own = element(
        "svg",
        &[
            ("id", "slot-svg"),
            ("viewBox", "0 0 2 2"),
            ("width", "24"),
            ("height", "24"),
            ("fill", "currentColor"),
        ],
        element("path", &[("d", "M0 0h1v2H0z")], Node::text(String::new())),
    );
    let row = ListItem::new("slots", "Reports")
        .selected(true)
        .leading(vec![own])
        .trailing(join([
            nodes(icon_button(edit)),
            nodes(button(open)),
            vec![link],
            nodes(checkbox(CheckboxOptions::new("slot-check", "c", "Keep"))),
        ]));
    let options = ListOptions::new("lx", "Files")
        .selection(ListSelection::Single)
        .item(row);
    f.page("fc-list-slots", &nodes(list(options)));
    for (id, selector, expect) in [
        (
            "icon-color",
            "#slot-icon svg",
            Expect::color("color", "ButtonText"),
        ),
        (
            "icon-pixels",
            "#slot-icon svg",
            glyphs("ButtonFace", "ButtonText"),
        ),
        (
            "button-color",
            "#slot-button span",
            Expect::color("color", "ButtonText"),
        ),
        (
            "button-pixels",
            "#slot-button",
            glyphs("ButtonFace", "ButtonText"),
        ),
        (
            "link-color",
            "#slot-link span",
            Expect::color("color", "LinkText"),
        ),
        ("link-pixels", "#slot-link", glyphs("Canvas", "LinkText")),
        (
            "svg-color",
            "#slot-svg",
            Expect::color("color", "HighlightText"),
        ),
        (
            "svg-pixels",
            "#slot-svg",
            glyphs("Highlight", "HighlightText"),
        ),
        (
            "checkbox-label",
            ".sm-checkbox__label",
            Expect::color("color", "CanvasText"),
        ),
    ] {
        check(
            f,
            SLOT,
            format!("slot-{id}"),
            "fc-list-slots",
            selector,
            expect,
        );
    }
}

fn ring(
    f: &mut Family,
    id: &str,
    page: &'static str,
    selector: &str,
    pseudo: Option<&'static str>,
) {
    ring_in(f, RING, id, page, selector, pseudo, "HighlightText");
}

fn ring_in(
    f: &mut Family,
    rule: Rule,
    id: &str,
    page: &'static str,
    selector: &str,
    pseudo: Option<&'static str>,
    color: &'static str,
) {
    for (part, expect) in [
        ("color", Expect::color("outline-color", color)),
        ("width", Expect::px("outline-width", 3.0)),
        (
            "style",
            Expect::Style {
                prop: "outline-style",
                equals: "solid",
            },
        ),
    ] {
        let mut case = Check::new(rule, format!("{id}-ring-{part}"), page, selector, expect)
            .state(State::Focus)
            .modes(FORCED);
        if let Some(pseudo) = pseudo {
            case = case.pseudo(pseudo);
        }
        f.check(case);
    }
}

fn rings(f: &mut Family) {
    ring(f, "list-row", "fc-list", ".sm-list__item--selected", None);
    let row = ListItem::new("linked", "Reports")
        .selected(true)
        .action(ListItemAction::Link(
            Href::new("#go").expect("a valid href"),
        ));
    f.page(
        "fc-list-linked",
        &nodes(list(ListOptions::new("lk", "Files").item(row))),
    );
    ring(
        f,
        "list-action",
        "fc-list-linked",
        "#linked .sm-list__action",
        Some("::after"),
    );
    // Issue 509: the focused cell of a table grid.
    let grid = TableOptions::new("tg", "Files")
        .grid(true)
        .column(TableColumn::new("name", "Name"))
        .row(TableRow::new("tg-1", [vec![Node::text("Reports")]]));
    f.page("fc-table-grid", &nodes(table(grid)));
    ring_in(
        f,
        GRID_RING,
        "table-cell",
        "fc-table-grid",
        "#tg th",
        None,
        "CanvasText",
    );
}

/// The ring of a selected part is drawn outside its fill, on the canvas. A
/// scroll field option takes no focus, so it has no ring to check.
fn outer_rings(f: &mut Family) {
    for (id, page, selector) in [
        ("button", "fc-button", "#b-on"),
        ("segmented", "fc-segmented", "#s-on"),
        ("date-day", "fc-date", "[data-sm-date=\"2026-12-16\"]"),
        ("period", "fc-time", ".sm-time-picker__period-btn--active"),
    ] {
        for (part, expect) in [
            ("color", Expect::color("outline-color", "CanvasText")),
            (
                "style",
                Expect::Style {
                    prop: "outline-style",
                    equals: "solid",
                },
            ),
        ] {
            f.check(
                Check::new(
                    RING_OUTER,
                    format!("{id}-outer-ring-{part}"),
                    page,
                    selector,
                    expect,
                )
                .state(State::Focus)
                .modes(FORCED),
            );
        }
    }
}

/// The one edge that tells a selected, disabled part from the others.
fn inner_edge(f: &mut Family, id: &str, page: &'static str, selector: &str) {
    for (part, expect) in [
        ("color", Expect::color("outline-color", "GrayText")),
        ("width", Expect::px("outline-width", 1.0)),
        (
            "style",
            Expect::Style {
                prop: "outline-style",
                equals: "solid",
            },
        ),
    ] {
        check(f, BOTH, format!("{id}-mark-{part}"), page, selector, expect);
    }
}

fn gray_part(f: &mut Family, id: &str, page: &'static str, selector: &str, text: Option<&str>) {
    check(
        f,
        BOTH,
        format!("{id}-fill"),
        page,
        selector,
        Expect::color("background-color", "Canvas"),
    );
    gray(f, BOTH, &format!("{id}-color"), page, selector);
    if let Some(text) = text {
        check(
            f,
            BOTH,
            format!("{id}-pixels"),
            page,
            text,
            glyphs("Canvas", "GrayText"),
        );
    }
}

fn selected_and_disabled(f: &mut Family) {
    let checked = ButtonOptions::new("x-button", "Saved", submit())
        .checked(true)
        .disabled(true);
    f.page("fc-both-button", &nodes(button(checked)));
    gray_part(
        f,
        "both-button",
        "fc-both-button",
        "#x-button",
        Some("#x-button"),
    );
    // Its shape tells it apart: a checked round button has square corners.
    check(
        f,
        BOTH,
        "both-button-shape",
        "fc-both-button",
        "#x-button",
        Expect::px("border-top-left-radius", 12.0),
    );

    let icon = IconButtonOptions::new("x-icon", "Edit", MaterialSymbol::Edit, submit())
        .selected(true)
        .disabled(true);
    f.page("fc-both-icon", &nodes(icon_button(icon)));
    gray_part(
        f,
        "both-icon",
        "fc-both-icon",
        "#x-icon",
        Some("#x-icon svg"),
    );
    check(
        f,
        BOTH,
        "both-icon-shape",
        "fc-both-icon",
        "#x-icon",
        Expect::px("border-top-left-radius", 12.0),
    );
    gray_edge(f, BOTH, "both-icon", "fc-both-icon", "#x-icon");

    let segment =
        |id, label| SegmentItem::new(id, label, SegmentAction::Submit(SubmitAction::new()));
    for (page, id, other, checked) in [
        ("fc-both-segmented", "x-seg", "x-seg-2", true),
        ("fc-both-segmented-plain", "x-plain", "x-plain-2", false),
    ] {
        let options = SegmentedButtonOptions::new(if checked { "sg1" } else { "sg2" }, "Range")
            .show_check(checked)
            .segment(segment(id, "Day").selected(true).disabled(true))
            .segment(segment(other, "Week").disabled(true));
        f.page(page, &nodes(segmented_button(options)));
        let selector = format!("#{id}");
        gray_part(f, page, page, &selector, Some(&selector));
        gray_edge(f, BOTH, page, page, &format!("#{other}"));
        if checked {
            gray(
                f,
                BOTH,
                "both-segmented-check",
                page,
                &format!("#{id} .sm-segmented__check"),
            );
        } else {
            inner_edge(f, page, page, &selector);
        }
    }

    // The group of `fc-group` has a selected item that is disabled.
    gray_part(f, "both-group", "fc-group", "#g-on-off", Some("#g-on-off"));
    inner_edge(f, "both-group", "fc-group", "#g-on-off");

    let date = DatePickerOptions::new("xd", "d", "Date")
        .value(day(5))
        .min(day(10))
        .display_month(2026, 12)
        .open(true);
    f.page("fc-both-date", &nodes(date_picker(date)));
    let selector = "[data-sm-date=\"2026-12-05\"]";
    gray_part(f, "both-date", "fc-both-date", selector, Some(selector));
    inner_edge(f, "both-date", "fc-both-date", selector);

    let dial = TimePickerOptions::new("xt", "t", "Time")
        .mode(TimePickerMode::Dial)
        .format(TimeClockFormat::Hour12)
        .time(15, 30)
        .disabled(true)
        .open(true);
    f.page("fc-both-time", &nodes(time_picker(dial)));
    let selector = ".sm-time-picker__period-btn--active";
    gray_part(f, "both-period", "fc-both-time", selector, Some(selector));
    inner_edge(f, "both-period", "fc-both-time", selector);
    // The handle is an outline around the number.
    for (part, selector, prop) in [
        ("mark", ".sm-time-picker__dial-handle", "stroke"),
        ("hand", ".sm-time-picker__dial-hand", "stroke"),
        ("color", ".sm-time-picker__dial-mark--active", "fill"),
        ("edge", ".sm-time-picker__dial", "border-top-color"),
    ] {
        check(
            f,
            BOTH,
            format!("both-dial-{part}"),
            "fc-both-time",
            selector,
            Expect::color(prop, "GrayText"),
        );
    }
    check(
        f,
        BOTH,
        "both-dial-pixels",
        "fc-both-time",
        ".sm-time-picker__dial-mark--active",
        glyphs("Canvas", "GrayText"),
    );

    let row = ListItem::new("x-row", "Reports")
        .selected(true)
        .disabled(true);
    let options = ListOptions::new("xl", "Files")
        .selection(ListSelection::Single)
        .item(row);
    f.page("fc-both-list", &nodes(list(options)));
    let selector = "#x-row";
    gray_part(
        f,
        "both-list",
        "fc-both-list",
        selector,
        Some("#x-row .sm-list__headline"),
    );
    inner_edge(f, "both-list", "fc-both-list", selector);
}

/// Disabled with a fade in normal colors, and the parts beside the rows.
fn extras(f: &mut Family) {
    for (id, page, selector) in [
        ("nav-bar", "fc-nav-bar", "#nb-b"),
        ("date-day", "fc-date-off", "[data-sm-date=\"2026-12-02\"]"),
    ] {
        check(
            f,
            ONCE,
            format!("{id}-opacity"),
            page,
            selector,
            Expect::Style {
                prop: "opacity",
                equals: "1",
            },
        );
    }
    f.check(
        Check::new(
            EXTRA,
            "slider-ring",
            "fc-slider",
            "#sl",
            Expect::color("outline-color", "CanvasText"),
        )
        .state(State::Focus)
        .modes(FORCED),
    );
    let stops = SliderOptions::new("st", "v", "Steps")
        .value(50.0)
        .step(25.0);
    f.page("fc-slider-stops", &nodes(slider(stops)));
    for (id, selector, color) in [
        (
            "stop",
            ".sm-slider__stop:not(.sm-slider__stop--active)",
            "CanvasText",
        ),
        ("stop-active", ".sm-slider__stop--active", "HighlightText"),
    ] {
        check(
            f,
            EXTRA,
            format!("slider-{id}"),
            "fc-slider-stops",
            selector,
            Expect::color("background-color", color),
        );
    }
    // 40 % of a ring, clockwise from the top: 20 % is painted, 70 % is not.
    for (id, points, differs) in [
        ("value", &[(0.896, 0.371)][..], false),
        ("rest", &[(0.104, 0.629)][..], true),
    ] {
        check(
            f,
            EXTRA,
            format!("circular-pixels-{id}"),
            "fc-circular",
            "#pc svg",
            Expect::Pixels {
                points,
                value: "Highlight".to_owned(),
                differs,
            },
        );
    }
}

pub fn family() -> Family {
    let mut f = Family::new("forced-colors");
    buttons(&mut f);
    fab_menus(&mut f);
    lists(&mut f);
    searches(&mut f);
    scroll_fields(&mut f);
    pickers(&mut f);
    forms(&mut f);
    navigation(&mut f);
    surfaces(&mut f);
    unchanged(&mut f);
    slots(&mut f);
    rings(&mut f);
    outer_rings(&mut f);
    selected_and_disabled(&mut f);
    extras(&mut f);
    f
}
