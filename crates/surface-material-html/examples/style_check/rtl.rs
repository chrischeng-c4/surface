//! Right-to-left of the families of issue 508, and the mirrored symbols of
//! `docs/md3-ux-contract.md`. Rules that say "guard" were met before.

use surface_material_html::{
    badge, banner, button, carousel, date_picker, icon_button, icon_node, linear_progress, list,
    nav_bar, nav_drawer, nav_rail, segmented_button, side_sheet, slider, snackbar, switch,
    time_picker, top_app_bar, BadgeOptions, BannerOptions, ButtonAction, ButtonOptions,
    CalendarDate, CarouselItem, CarouselOptions, DatePickerOptions, Element, Href,
    IconButtonOptions, IconSource, ListItem, ListOptions, NavBarOptions, NavDestination,
    NavDrawerOptions, NavDrawerSection, NavRailOptions, Node, Plain, ProgressIndicatorOptions,
    SegmentAction, SegmentItem, SegmentedButtonOptions, SideSheetEdge, SideSheetOptions,
    SliderOptions, SnackbarOptions, SubmitAction, SwitchOptions, TimeClockFormat, TimePickerMode,
    TimePickerOptions, TopAppBarOptions,
};
use surface_material_tokens::MaterialSymbol;

use crate::case::{
    role, Check, Expect, Family, Mode, Relation, Rule, State, FORCED_DARK, FORCED_LIGHT, LIGHT, RTL,
};

const SYMBOL: Rule = Rule::met("Right-to-left: a directional symbol mirrors");
const STILL: Rule = Rule::met("Right-to-left, guard: other symbols do not mirror");
const CHEVRON: Rule = Rule::met("Right-to-left: previous and next chevrons mirror");
const SHEET: Rule = Rule::met("Right-to-left: an end sheet sits left, a start sheet right");
const TIME: Rule = Rule::met("Right-to-left: hour, minute and number grid stay left-to-right");
const TRACK: Rule = Rule::met("Right-to-left: the active part starts at the right");
const COUNT: Rule = Rule::met("Right-to-left: a count such as 999+ keeps its order");
const OWN: Rule = Rule::met("Right-to-left: a part follows its own direction, also dir=auto");
const GUARD: Rule = Rule::met("Right-to-left, guard: order and sides mirror");

/// The symbols of the list, and whether they mirror.
const MIRRORED: [(MaterialSymbol, &str); 11] = [
    (MaterialSymbol::ArrowBack, "rt-back"),
    (MaterialSymbol::ArrowForward, "rt-forward"),
    (MaterialSymbol::ChevronLeft, "rt-left"),
    (MaterialSymbol::ChevronRight, "rt-right"),
    (MaterialSymbol::Send, "rt-send"),
    (MaterialSymbol::Undo, "rt-undo"),
    (MaterialSymbol::Redo, "rt-redo"),
    (MaterialSymbol::OpenInNew, "rt-open"),
    (MaterialSymbol::List, "rt-list"),
    (MaterialSymbol::Sort, "rt-sort"),
    (MaterialSymbol::Label, "rt-label"),
];
/// Symbols with two different sides that must stay.
const PLAIN: [(MaterialSymbol, &str); 4] = [
    (MaterialSymbol::Help, "rt-help"),
    (MaterialSymbol::PlayArrow, "rt-play"),
    (MaterialSymbol::VolumeUp, "rt-volume"),
    (MaterialSymbol::Login, "rt-login"),
];

const BIG: &str = "svg { inline-size: 96px; block-size: 96px; display: block; }";

fn nodes(node: Option<Node<Plain>>) -> Vec<Node<Plain>> {
    vec![node.expect("a valid component")]
}

fn boxed(id: &'static str, dir: Option<&'static str>, children: Vec<Node<Plain>>) -> Node<Plain> {
    let mut div = Element::new("div").attr("id", id);
    if let Some(dir) = dir {
        div.push_attr("dir", dir);
    }
    for child in children {
        div.push_child(child);
    }
    div.into_node()
}

fn icon(id: &'static str, source: IconSource) -> Node<Plain> {
    boxed(id, None, vec![icon_node(&source, None)])
}

fn check(
    f: &mut Family,
    rule: Rule,
    id: impl Into<String>,
    page: &'static str,
    selector: impl Into<String>,
    mode: Mode,
    expect: Expect,
) {
    f.check(Check::new(rule, id, page, selector, expect).modes(&[mode]));
}

fn facing(mirrored: bool) -> Expect {
    Expect::Facing { mirrored }
}

fn left_of(other: &'static str) -> Expect {
    Expect::Position {
        relation: Relation::LeftOf,
        other,
    }
}

fn symbols(f: &mut Family) {
    let all: Vec<Node<Plain>> = MIRRORED
        .into_iter()
        .chain(PLAIN)
        .map(|(symbol, id)| icon(id, symbol.into()))
        .chain([
            icon("rt-filled", IconSource::SymbolFilled(MaterialSymbol::Label)),
            icon(
                "rt-custom",
                IconSource::custom_path(MaterialSymbol::ArrowBack.outlined_path()),
            ),
        ])
        .collect();
    f.page_with_css("rtl-symbols", BIG, &all);
    for (_, id) in MIRRORED
        .into_iter()
        .chain([(MaterialSymbol::Label, "rt-filled")])
    {
        let svg = format!("#{id} svg");
        check(f, SYMBOL, id, "rtl-symbols", &*svg, RTL, facing(true));
        check(
            f,
            STILL,
            format!("{id}-ltr"),
            "rtl-symbols",
            &*svg,
            LIGHT,
            facing(false),
        );
    }
    for (_, id) in PLAIN
        .into_iter()
        .chain([(MaterialSymbol::ArrowBack, "rt-custom")])
    {
        check(
            f,
            STILL,
            id,
            "rtl-symbols",
            format!("#{id} svg"),
            RTL,
            facing(false),
        );
    }

    // A part with its own direction inside a page of the other direction.
    let back = || icon_node::<Plain>(&MaterialSymbol::ArrowBack.into(), None);
    f.page_with_css(
        "rtl-nested",
        BIG,
        &[
            boxed("own-ltr", Some("ltr"), vec![back()]),
            boxed("own-rtl", Some("rtl"), vec![back()]),
            boxed(
                "twice",
                Some("rtl"),
                vec![boxed("twice-inner", Some("rtl"), vec![back()])],
            ),
        ],
    );
    check(
        f,
        SYMBOL,
        "own-ltr-in-rtl",
        "rtl-nested",
        "#own-ltr svg",
        RTL,
        facing(false),
    );
    check(
        f,
        SYMBOL,
        "own-rtl-in-ltr",
        "rtl-nested",
        "#own-rtl svg",
        LIGHT,
        facing(true),
    );
    check(
        f,
        SYMBOL,
        "mirrors-once",
        "rtl-nested",
        "#twice svg",
        RTL,
        facing(true),
    );

    // A caller's symbol in a component.
    let back = IconButtonOptions::new(
        "rt-ib",
        "Back",
        MaterialSymbol::ArrowBack,
        ButtonAction::Submit(SubmitAction::new()),
    );
    let send = ButtonOptions::new("rt-btn", "Send", ButtonAction::Submit(SubmitAction::new()))
        .leading_icon(MaterialSymbol::Send);
    let bar = TopAppBarOptions::new("rt-bar", "Files").leading(vec![icon_button::<Plain>(
        IconButtonOptions::new(
            "rt-lead",
            "Back",
            MaterialSymbol::ArrowBack,
            ButtonAction::Submit(SubmitAction::new()),
        ),
    )
    .expect("a valid component")]);
    f.page("rtl-caller", &nodes(icon_button(back)));
    f.page("rtl-button", &nodes(button(send)));
    f.page("rtl-app-bar", &nodes(top_app_bar(bar)));
    check(
        f,
        SYMBOL,
        "icon-button",
        "rtl-caller",
        "#rt-ib svg",
        RTL,
        facing(true),
    );
    check(
        f,
        SYMBOL,
        "icon-button-forced",
        "rtl-caller",
        "#rt-ib svg",
        Mode {
            rtl: true,
            ..FORCED_LIGHT
        },
        facing(true),
    );
    check(
        f,
        SYMBOL,
        "button-icon",
        "rtl-button",
        "#rt-btn svg",
        RTL,
        facing(true),
    );
    check(
        f,
        GUARD,
        "button-icon-side",
        "rtl-button",
        "#rt-btn svg",
        RTL,
        Expect::Position {
            relation: Relation::Start,
            other: "#rt-btn .sm-button__label",
        },
    );
    check(
        f,
        SYMBOL,
        "back-arrow",
        "rtl-app-bar",
        "#rt-lead svg",
        RTL,
        facing(true),
    );
    check(
        f,
        GUARD,
        "app-bar-lead",
        "rtl-app-bar",
        ".sm-app-bar__title",
        RTL,
        left_of("#rt-lead"),
    );
    f.page_without_script(
        "rtl-no-script",
        &nodes(icon_button(IconButtonOptions::new(
            "rt-ns",
            "Back",
            MaterialSymbol::ArrowBack,
            ButtonAction::Submit(SubmitAction::new()),
        ))),
    );
    check(
        f,
        SYMBOL,
        "without-script",
        "rtl-no-script",
        "#rt-ns svg",
        RTL,
        facing(true),
    );
}

fn chevrons(f: &mut Family) {
    let slide = |id: &'static str| CarouselItem::new(id, id, vec![Node::Text(id.into())]);
    let slides = CarouselOptions::new("rc", "Photos")
        .item(slide("rc-one"))
        .item(slide("rc-two"));
    f.page("rtl-carousel", &nodes(carousel(slides)));
    let date = DatePickerOptions::new("rd", "d", "Date")
        .value(CalendarDate {
            year: 2026,
            month: 12,
            day: 16,
        })
        .display_month(2026, 12)
        .open(true);
    f.page("rtl-date", &nodes(date_picker(date)));
    for (id, page, selector) in [
        (
            "carousel-prev",
            "rtl-carousel",
            "[data-sm-carousel-prev] svg",
        ),
        (
            "carousel-next",
            "rtl-carousel",
            "[data-sm-carousel-next] svg",
        ),
        ("date-prev", "rtl-date", "[data-sm-date-prev] svg"),
        ("date-next", "rtl-date", "[data-sm-date-next] svg"),
    ] {
        check(f, CHEVRON, id, page, selector, RTL, facing(true));
    }
    check(
        f,
        GUARD,
        "carousel-order",
        "rtl-carousel",
        "#rc-two",
        RTL,
        left_of("#rc-one"),
    );
    check(
        f,
        GUARD,
        "date-grid",
        "rtl-date",
        "[data-sm-date=\"2026-12-02\"]",
        RTL,
        left_of("[data-sm-date=\"2026-12-01\"]"),
    );
}

fn sheets(f: &mut Family) {
    let standard = |id: &'static str, edge: SideSheetEdge| {
        let mut sheet = SideSheetOptions::standard(id, "Filters");
        sheet.edge = edge;
        side_sheet::<Plain>(sheet).expect("a valid component")
    };
    let modal = |id: &'static str, edge: SideSheetEdge| {
        let mut sheet = SideSheetOptions::new(id, "Filters");
        sheet.edge = edge;
        sheet.open = true;
        side_sheet::<Plain>(sheet).expect("a valid component")
    };
    f.page("rtl-sheet-end", &[standard("se", SideSheetEdge::End)]);
    f.page("rtl-sheet-start", &[standard("ss", SideSheetEdge::Start)]);
    f.page("rtl-sheet-modal-end", &[modal("me", SideSheetEdge::End)]);
    f.page(
        "rtl-sheet-modal-start",
        &[modal("ms", SideSheetEdge::Start)],
    );
    f.page(
        "rtl-sheet-own",
        &[boxed(
            "own",
            Some("ltr"),
            vec![standard("so", SideSheetEdge::End)],
        )],
    );
    let left = || Expect::Length {
        prop: "rect.left",
        px: 16.0,
        op: "max",
    };
    let right = || Expect::at_least("rect.left", 100.0);
    for (id, page, selector, rtl_left) in [
        ("sheet-end", "rtl-sheet-end", "#se", true),
        ("sheet-start", "rtl-sheet-start", "#ss", false),
        ("sheet-modal-end", "rtl-sheet-modal-end", "#me", true),
        ("sheet-modal-start", "rtl-sheet-modal-start", "#ms", false),
    ] {
        let (rtl, ltr) = if rtl_left {
            (left(), right())
        } else {
            (right(), left())
        };
        check(f, SHEET, id, page, selector, RTL, rtl);
        check(f, GUARD, format!("{id}-ltr"), page, selector, LIGHT, ltr);
    }
    check(
        f,
        SHEET,
        "sheet-own-ltr",
        "rtl-sheet-own",
        "#so",
        RTL,
        right(),
    );
    check(
        f,
        GUARD,
        "sheet-close",
        "rtl-sheet-end",
        "#se .sm-sheet__close",
        RTL,
        left_of("#se .sm-sheet__headline"),
    );
}

fn time(f: &mut Family) {
    let dial = TimePickerOptions::new("rtp", "t", "Time")
        .mode(TimePickerMode::Dial)
        .format(TimeClockFormat::Hour12)
        .time(14, 30)
        .open(true);
    f.page("rtl-time", &nodes(time_picker(dial)));
    for (id, selector, other) in [
        ("time-hour", "#rtp-hour", ".sm-time-picker__colon"),
        ("time-minute", ".sm-time-picker__colon", "#rtp-minute"),
        (
            "time-dial",
            "[data-sm-dial-value=\"1\"]",
            "[data-sm-dial-value=\"2\"]",
        ),
        (
            "time-dial-row",
            "[data-sm-dial-value=\"5\"]",
            "[data-sm-dial-value=\"6\"]",
        ),
    ] {
        check(f, TIME, id, "rtl-time", selector, RTL, left_of(other));
    }
    check(
        f,
        TIME,
        "time-native",
        "rtl-time",
        "#rtp-native",
        RTL,
        Expect::Style {
            prop: "direction",
            equals: "ltr",
        },
    );
    check(
        f,
        GUARD,
        "time-period",
        "rtl-time",
        ".sm-time-picker__period",
        RTL,
        left_of("#rtp-hour"),
    );
    check(
        f,
        GUARD,
        "time-period-ltr",
        "rtl-time",
        "#rtp-minute",
        LIGHT,
        left_of(".sm-time-picker__period"),
    );
}

fn sliders(f: &mut Family) {
    let range = |id: &'static str| {
        slider::<Plain>(SliderOptions::new(id, "v", "Volume").value(30.0))
            .expect("a valid component")
    };
    let mut steps = SliderOptions::new("rs-steps", "v", "Volume").value(30.0);
    steps.step = Some(25.0);
    f.page("rtl-slider", &[range("rs")]);
    f.page(
        "rtl-slider-own-ltr",
        &[boxed("sl-ltr", Some("ltr"), vec![range("rs-ltr")])],
    );
    f.page(
        "rtl-slider-own-rtl",
        &[boxed("sl-rtl", Some("rtl"), vec![range("rs-rtl")])],
    );
    f.page("rtl-slider-stops", &nodes(slider::<Plain>(steps)));
    // The ends of the track: the active end and the inactive end.
    const LEFT: &[(f32, f32)] = &[(0.1, 0.5)];
    const RIGHT: &[(f32, f32)] = &[(0.9, 0.5)];
    let forced = Mode {
        rtl: true,
        ..FORCED_LIGHT
    };
    for (id, page, selector, mode, mirrored) in [
        ("track", "rtl-slider", "#rs", RTL, true),
        ("track-ltr", "rtl-slider", "#rs", LIGHT, false),
        ("track-own-ltr", "rtl-slider-own-ltr", "#rs-ltr", RTL, false),
        (
            "track-own-rtl",
            "rtl-slider-own-rtl",
            "#rs-rtl",
            LIGHT,
            true,
        ),
        ("track-forced", "rtl-slider", "#rs", forced, true),
        ("track-forced-ltr", "rtl-slider", "#rs", FORCED_LIGHT, false),
        (
            "track-forced-dark",
            "rtl-slider",
            "#rs",
            Mode {
                rtl: true,
                ..FORCED_DARK
            },
            true,
        ),
    ] {
        let (active, rest) = if mirrored {
            (RIGHT, LEFT)
        } else {
            (LEFT, RIGHT)
        };
        let (on, off) = if mode.forced {
            ("Highlight".to_owned(), "Canvas".to_owned())
        } else {
            (role("primary"), role("secondary-container"))
        };
        let rule = if mirrored { TRACK } else { GUARD };
        for (part, points, value) in [("active", active, on), ("inactive", rest, off)] {
            check(
                f,
                rule,
                format!("{id}-{part}"),
                page,
                selector,
                mode,
                Expect::Pixels {
                    points,
                    value,
                    differs: false,
                },
            );
        }
    }
    check(
        f,
        GUARD,
        "stops-order",
        "rtl-slider-stops",
        ".sm-slider__stop:last-child",
        RTL,
        left_of(".sm-slider__stop:first-child"),
    );
}

fn destination(id: &'static str) -> NavDestination<'static> {
    NavDestination::new(
        id,
        "Alerts",
        Href::new("#go").expect("a valid href"),
        MaterialSymbol::Edit,
    )
    .badge("999+")
}

fn badges(f: &mut Family) {
    f.page(
        "rtl-badge",
        &[boxed("bd", None, nodes(badge(BadgeOptions::label("999+"))))],
    );
    f.page(
        "rtl-badge-bar",
        &nodes(nav_bar(
            NavBarOptions::new("rnb", "Main")
                .destination(destination("rnb-a"))
                .destination(destination("rnb-b")),
        )),
    );
    f.page(
        "rtl-badge-rail",
        &nodes(nav_rail(
            NavRailOptions::new("rnr", "Main")
                .destination(destination("rnr-a"))
                .destination(destination("rnr-b")),
        )),
    );
    let drawer = NavDrawerOptions::modal("rnd", "Main")
        .open(true)
        .section(NavDrawerSection::new([destination("rnd-a")]));
    f.page("rtl-badge-drawer", &nodes(nav_drawer(drawer)));
    for (id, page, selector) in [
        ("badge", "rtl-badge", ".sm-badge--label"),
        ("badge-bar", "rtl-badge-bar", ".sm-nav-bar__badge--label"),
        ("badge-rail", "rtl-badge-rail", ".sm-nav-rail__badge--label"),
        ("badge-drawer", "rtl-badge-drawer", ".sm-drawer__badge"),
    ] {
        check(f, COUNT, id, page, selector, RTL, Expect::TextInOrder);
        check(
            f,
            GUARD,
            format!("{id}-ltr"),
            page,
            selector,
            LIGHT,
            Expect::TextInOrder,
        );
    }
    check(
        f,
        GUARD,
        "drawer-side",
        "rtl-badge-drawer",
        ".sm-drawer__panel",
        RTL,
        Expect::at_least("rect.left", 100.0),
    );
}

fn sides(f: &mut Family) {
    let segment = |id: &'static str, label: &'static str| {
        SegmentItem::new(id, label, SegmentAction::Submit(SubmitAction::new()))
    };
    let group = SegmentedButtonOptions::new("rseg", "Range")
        .segment(segment("rs-day", "Day"))
        .segment(segment("rs-week", "Week"));
    f.page("rtl-segmented", &nodes(segmented_button(group)));
    check(
        f,
        GUARD,
        "segmented-order",
        "rtl-segmented",
        "#rs-week",
        RTL,
        left_of("#rs-day"),
    );
    f.page(
        "rtl-banner",
        &nodes(banner(BannerOptions::new("rbn", "Saved"))),
    );
    check(
        f,
        GUARD,
        "banner-icon",
        "rtl-banner",
        "#rbn .sm-banner__content",
        RTL,
        left_of("#rbn .sm-banner__icon"),
    );
    let rows = ListOptions::new("rl", "Files").item(
        ListItem::new("rl-one", "Reports")
            .leading(vec![icon_node(&MaterialSymbol::Edit.into(), None)]),
    );
    f.page_with_css(
        "rtl-list",
        "svg { inline-size: 24px; block-size: 24px; }",
        &nodes(list(rows)),
    );
    check(
        f,
        GUARD,
        "list-leading",
        "rtl-list",
        ".sm-list__headline",
        RTL,
        left_of(".sm-list__leading"),
    );
}

/// Switch, snackbar dismiss and linear progress: the nearest `dir` decides, not
/// an ancestor further out.
fn own_direction(f: &mut Family) {
    // Checked, with icons, pressed. Handle positions as in the switch family:
    // body padding 16, page 800 wide.
    const PARTS: [(bool, bool, bool); 5] = [
        (false, false, false),
        (true, false, false),
        (false, true, false),
        (false, false, true),
        (true, false, true),
    ];
    for (page, dir, label, mode, ids, x) in [
        (
            "rtl-own-switch",
            "ltr",
            "Wi-Fi",
            RTL,
            [
                "swl-off",
                "swl-on",
                "swl-icons",
                "swl-press",
                "swl-press-on",
            ],
            [24.0, 40.0, 20.0, 18.0, 38.0],
        ),
        (
            "rtl-auto-switch",
            "auto",
            "\u{5e8}\u{5e9}\u{5ea}",
            LIGHT,
            [
                "swa-off",
                "swa-on",
                "swa-icons",
                "swa-press",
                "swa-press-on",
            ],
            [760.0, 736.0, 756.0, 754.0, 734.0],
        ),
    ] {
        let toggles = PARTS
            .into_iter()
            .zip(ids)
            .map(|((on, icons, _), id)| {
                let options = SwitchOptions::new(id, id, label).checked(on).icons(icons);
                // One block each, so that the switches do not share a line.
                Element::new("div")
                    .child(switch::<Plain>(options).expect("a valid switch"))
                    .into_node()
            })
            .collect();
        f.page(page, &[boxed("own", Some(dir), toggles)]);
        for ((_, _, pressed), (id, x)) in PARTS.into_iter().zip(ids.into_iter().zip(x)) {
            let thumb = format!("#{id} + .sm-switch__track > .sm-switch__thumb");
            let mut case =
                Check::new(OWN, id, page, thumb, Expect::px("rect.left", x)).modes(&[mode]);
            if pressed {
                case = case.state(State::Pressed).target(format!("#{id}"));
            }
            f.check(case);
        }
    }

    let notice = snackbar::<Plain>(SnackbarOptions::new("sbl", "Saved").dismissible(true))
        .expect("a valid snackbar");
    f.page(
        "rtl-own-snackbar",
        &[boxed("own", Some("ltr"), vec![notice])],
    );
    f.check(
        Check::new(
            OWN,
            "dismiss-own-ltr",
            "rtl-own-snackbar",
            ".sm-snackbar__dismiss",
            Expect::Style {
                prop: "translate",
                equals: "-50% -50%",
            },
        )
        .pseudo("::after")
        .modes(&[RTL]),
    );

    let busy = linear_progress::<Plain>(ProgressIndicatorOptions::linear("pgl", "Loading"))
        .expect("a valid progress");
    f.page("rtl-own-progress", &[boxed("own", Some("ltr"), vec![busy])]);
    let busy = linear_progress::<Plain>(ProgressIndicatorOptions::linear("pgr", "Loading"))
        .expect("a valid progress");
    f.page("rtl-progress-still", &[busy]);
    check(
        f,
        GUARD,
        "progress-still",
        "rtl-progress-still",
        ".sm-progress__bar",
        RTL,
        Expect::Style {
            prop: "animation-name",
            equals: "none",
        },
    );
    for (id, motion, name) in [
        ("progress-own-ltr", true, "sm-linear-indeterminate"),
        ("progress-own-ltr-still", false, "none"),
    ] {
        check(
            f,
            OWN,
            id,
            "rtl-own-progress",
            ".sm-progress__bar",
            Mode { motion, ..RTL },
            Expect::Style {
                prop: "animation-name",
                equals: name,
            },
        );
    }
}

pub fn family() -> Family {
    let mut f = Family::new("rtl");
    symbols(&mut f);
    chevrons(&mut f);
    sheets(&mut f);
    time(&mut f);
    sliders(&mut f);
    badges(&mut f);
    sides(&mut f);
    own_direction(&mut f);
    f
}
