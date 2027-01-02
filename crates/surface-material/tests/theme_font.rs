//! Every text painted by `surface-material` follows `Theme::with_type_families` (issue #674).

use std::sync::LazyLock;
use surface::{
    Color, ExtendedPaintOp, FontFamily, Node, PaintOp, Rect, Role, Style, TextCluster, TextLayout,
    TextMeasurer, TextStyle,
};
use surface_app::{
    AnimationFrame, Application, DisplayContrast, Event, FrameInput, FramePress,
    InputAnimationUpdate, Runtime, SystemColorPair, SystemContrastColors, View,
};
use surface_material::{
    shape::LayoutDirection, typography::TypeFamilies, AppBarContent, AppBarKind, AppBarOptions,
    AppBarSearchEntryOptions, AppBarTitleAlignment, BannerAction, BannerOptions,
    BaselineSegmentedButtonOptions, BaselineSegmentedItem, BaselineSegmentedSelection,
    BasicDialogConfirmOptions, BasicDialogContent, BasicDialogOptions, BottomSheetContent,
    BottomSheetHeights, BottomSheetOptions, BottomSheetPresentation, BottomSheetState,
    ButtonGroupAppearance, ButtonGroupItem, ButtonGroupKind, ButtonGroupMotion, ButtonGroupOptions,
    ButtonGroupSelection, ButtonGroupShape, ButtonGroupSize, ButtonGroupWidth, CardAction,
    CardContent, CardInteraction, CardKind, CarouselItem, CarouselKind, CarouselLayout,
    CarouselOptions, CarouselOrientation, CarouselState, CheckValue, ChipContent, ChipKind,
    ChipOptions, ChipStyle, ChoiceState, CivilDate, ClockFormat, ColorScheme, CommandMenuEntry,
    CommandMenuItem, DataTableColumn, DataTableOptions, DataTableRow, DateBounds, DateInputFormat,
    DateInputOrder, DateInputSeparator, DatePickerConstraints, DatePickerLabels, DatePickerLayout,
    DatePickerLocale, DatePickerMode, DatePickerOptions, DatePickerSession, DateRangeConstraints,
    DateRangeMode, DateRangePickerLabels, DateRangePickerOptions, DateRangePickerSession, Density,
    DialMode, DialState, DockedDatePickerEvent, DockedDatePickerLabels, DockedDatePickerOptions,
    DockedDatePickerState, ExpressiveFabAppearance, ExpressiveFabContent, ExpressiveFabElevation,
    ExpressiveFabOptions, ExpressiveFabSize, ExtendedFabAppearance, ExtendedFabContent,
    ExtendedFabMotion, ExtendedFabOptions, ExtendedFabSize, FabColor, FabMenuAppearance,
    FabMenuContent, FabMenuItem, FabMenuMotion, FabMenuMotionTarget, FabMenuOptions,
    FabMenuPresentation, FabSize, FlexibleNavigationBarOptions, FullScreenDialogOptions, ListItem,
    ListLines, ListMode, ListOptions, ListStyle, ListTrailing, MaterialCardOptions, MenuAnchor,
    MenuAtOptions, NavigationRailItem, OutlinedTextFieldOptions, RangeSliderOptions,
    RangeSliderThumb, RichListItem, ScrollFieldOptions, ScrollFieldRange, ScrollFieldSize,
    ScrollFieldState, SearchOpenerOptions, SearchOverlayContent, SearchOverlayOptions, SearchStyle,
    SegmentPosition, SelectMeasurement, SelectOption, SelectOptions, SideSheetContent,
    SideSheetEdge, SideSheetOptions, SideSheetPresentation, SideSheetStyle, SplitButtonAppearance,
    SplitButtonContent, SplitButtonLeading, SplitButtonMotion, SplitButtonOptions, SplitButtonSize,
    StandardNavigationDrawerOptions, StandardSliderMode, StandardSliderOptions, StandardSliderSize,
    TabActivation, TabBarKind, TabBarLayout, TabBarMotion, TabBarOptions, TabItem, TargetMode,
    Theme, TimeDialLabels, TimeDialOptions, TimeInputLabels, TimeInputLocale, TimeInputOptions,
    TimeInputPresentation, TimeInputSession, TimeScrollLabels, TimeScrollMode, TimeScrollOptions,
    TimeScrollState, ToolbarButtonOptions, ToolbarContent, ToolbarKind, ToolbarOptions,
    ToolbarPalette, ToolbarVisibility, TooltipOptions, VectorIcon, VerticalStandardSliderPlacement,
    Weekday, WideNavigationRailMode,
};

static TEST_FONTS: LazyLock<TypeFamilies> = LazyLock::new(|| {
    TypeFamilies::new(
        FontFamily::Named("TestBrand".into()),
        FontFamily::Named("TestPlain".into()),
    )
});

static OVERRIDE_FONT: LazyLock<FontFamily> = LazyLock::new(|| FontFamily::Named("Special".into()));
static APP_FONT: LazyLock<FontFamily> = LazyLock::new(|| FontFamily::Named("AppOwned".into()));

fn brand() -> FontFamily {
    TEST_FONTS.brand.clone()
}

fn plain() -> FontFamily {
    TEST_FONTS.plain.clone()
}

fn system_colors() -> SystemContrastColors {
    SystemContrastColors::new(
        SystemColorPair {
            background: Color(1, 2, 3, 255),
            foreground: Color(240, 241, 242, 255),
        },
        SystemColorPair {
            background: Color(10, 11, 12, 255),
            foreground: Color(220, 221, 222, 255),
        },
        SystemColorPair {
            background: Color(40, 41, 42, 255),
            foreground: Color(250, 251, 252, 255),
        },
    )
    .with_disabled_text(Color(70, 71, 72, 255))
    .with_field(SystemColorPair {
        background: Color(80, 81, 82, 255),
        foreground: Color(200, 201, 202, 255),
    })
}

fn forced_contrast() -> DisplayContrast {
    DisplayContrast::Forced(system_colors())
}

struct Metrics;

impl TextMeasurer for Metrics {
    fn measure(&mut self, text: &str, size: f32, _: Option<f32>) -> (f32, f32) {
        (text.len() as f32 * size * 0.5, size * 1.5)
    }
}

struct App {
    theme: Theme,
    build: fn(&Theme) -> View<()>,
}

impl Application for App {
    type Message = ();

    fn update(&mut self, _: ()) {}

    fn view(&self) -> View<()> {
        View::new(Node::new(Role::Window, "Test").styled(Style::column()))
            .children([(self.build)(&self.theme)])
    }
}

fn push_paint_op(out: &mut Vec<(String, FontFamily)>, op: &PaintOp) {
    match op {
        PaintOp::Text { text, .. } | PaintOp::EditableText { text, .. } => {
            out.push((text.clone(), FontFamily::Default));
        }
        PaintOp::StyledText { text, style, .. } => {
            out.push((text.clone(), style.family.clone()));
        }
        _ => {}
    }
}

fn collect_ops(frame: &surface::ExtendedDisplayList) -> Vec<(String, FontFamily)> {
    let mut out = Vec::new();
    for op in frame.ops() {
        match op {
            ExtendedPaintOp::Legacy(legacy) => push_paint_op(&mut out, legacy),
            ExtendedPaintOp::AlignedText(aligned) => push_paint_op(&mut out, aligned.run()),
            ExtendedPaintOp::WrappedText(wrapped) => push_paint_op(&mut out, wrapped.run()),
            ExtendedPaintOp::RichText(rich) => {
                for span in &rich.spans {
                    let family = if span.monospace {
                        FontFamily::Named("monospace".into())
                    } else {
                        rich.style.family.clone()
                    };
                    out.push((span.text.clone(), family));
                }
            }
            _ => {}
        }
    }
    out
}

fn painted_text(theme: Theme, build: fn(&Theme) -> View<()>) -> Vec<(String, FontFamily)> {
    let mut runtime = Runtime::new(App { theme, build }).unwrap();
    let frame = runtime.render_extended(640., 900., &mut Metrics).unwrap();
    collect_ops(&frame)
}

fn painted_text_focused(
    theme: Theme,
    focus_id: &str,
    build: fn(&Theme) -> View<()>,
) -> Vec<(String, FontFamily)> {
    let mut runtime = Runtime::new(App { theme, build }).unwrap();
    let _ = runtime.render_extended(640., 900., &mut Metrics).unwrap();
    let node_id = runtime.dom().by_id(focus_id).expect("focus node exists");
    let rect = runtime.computed().unwrap().nodes[node_id.index()].bounds;
    runtime
        .dispatch(Event::PointerDown {
            x: rect.x + rect.width / 2.,
            y: rect.y + rect.height / 2.,
        })
        .unwrap();
    let frame = runtime.render_extended(640., 900., &mut Metrics).unwrap();
    collect_ops(&frame)
}

const PLAIN: ChoiceState = ChoiceState {
    selected: false,
    disabled: false,
};

fn icon() -> VectorIcon {
    VectorIcon::new([[2., 2.], [22., 2.], [12., 22.]]).unwrap()
}

fn date_locale() -> DatePickerLocale<'static> {
    DatePickerLocale {
        direction: LayoutDirection::LeftToRight,
        first_weekday: Weekday::Sunday,
        input_format: DateInputFormat {
            order: DateInputOrder::YearMonthDay,
            separator: DateInputSeparator::Slash,
        },
        format_hint: "YYYY/MM/DD",
        weekday_short: ["S", "M", "T", "W", "T", "F", "S"],
        weekday_full: [
            "Sunday",
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
        ],
        month_title: &|month| format!("{}-{:02}", month.year(), month.month()),
        date_headline: &|value| value.to_string(),
        date_name: &|value| value.to_string(),
        error_text: &|error| format!("{error:?}"),
    }
}

fn date_labels() -> DatePickerLabels<'static> {
    DatePickerLabels {
        title: "Select date",
        input_name: "Date",
        previous_month: "Previous",
        next_month: "Next",
        choose_year: "Year",
        edit_mode: "Edit",
        calendar_mode: "Calendar",
        confirm: "OK",
        cancel: "Cancel",
        save: "Save",
        close: "Close",
    }
}

fn time_labels() -> TimeInputLabels<'static> {
    TimeInputLabels {
        hour: "Hour",
        minute: "Minute",
        period: "Period",
        hour_hint: "HH",
        minute_hint: "MM",
        confirm: "OK",
        cancel: "Cancel",
        error_text: &|_, _, _| "Invalid".into(),
    }
}

fn time_locale() -> TimeInputLocale<'static> {
    TimeInputLocale::new("AM", "PM", ":")
}

type ComponentCase = (&'static str, fn(&Theme) -> View<()>);

fn pure_graphic_components() -> Vec<ComponentCase> {
    vec![
        ("expressive_fab", |t| {
            t.expressive_fab(
                ExpressiveFabOptions {
                    id: "c",
                    name: "Add",
                    size: ExpressiveFabSize::Regular,
                    appearance: ExpressiveFabAppearance::Primary,
                    elevation: ExpressiveFabElevation::Standard,
                    visible: true,
                    disabled: false,
                    restore_focus_to: None,
                },
                ExpressiveFabContent {
                    icon: icon(),
                    on_press: (),
                },
                &surface_material::ExpressiveFabMotion::default(),
            )
        }),
        ("carousel", |t| {
            let options = CarouselOptions {
                id: "carousel",
                name: "Projects",
                kind: CarouselKind::MultiBrowse,
                orientation: CarouselOrientation::Horizontal,
                direction: LayoutDirection::LeftToRight,
                viewport: (320., 184.),
                preferred_item_extent: 176.,
                reduced_motion: false,
            };
            let layout = CarouselLayout::new(options, &[1.; 3]);
            let items = (0..3)
                .map(|index| CarouselItem {
                    id: format!("item-{index}"),
                    label: format!("Item {index}"),
                    aspect_ratio: 1.,
                    content: View::new(Node::new(Role::Group, "")),
                    on_activate: (),
                    disabled: false,
                })
                .collect();
            t.carousel(options, &layout, &CarouselState::default(), items, |_| ())
        }),
    ]
}

fn themed_components() -> Vec<ComponentCase> {
    vec![
        ("heading", |t| t.heading("c", "Heading")),
        ("text", |t| t.text("c", "Body text")),
        ("status", |t| t.status("c", "Status text")),
        ("text_field", |t| t.text_field("c", "Name", "Value", |_| ())),
        ("button", |t| {
            t.button_with("c", "Go", surface_material::ButtonKind::Filled, false, ())
        }),
        ("button_group", |t| {
            t.button_group(
                ButtonGroupOptions {
                    id: "c",
                    name: "Align",
                    kind: ButtonGroupKind::Standard,
                    size: ButtonGroupSize::Medium,
                    shape: ButtonGroupShape::Round,
                    direction: LayoutDirection::LeftToRight,
                    selection: ButtonGroupSelection::Commands,
                    available_width: 400.,
                    appearance: ButtonGroupAppearance::Tonal,
                },
                [ButtonGroupItem {
                    id: "a",
                    label: "Left",
                    icon: None,
                    icon_only: false,
                    appearance: None,
                    width: ButtonGroupWidth::Intrinsic,
                    toggle: false,
                    disabled: false,
                    on_press: (),
                }],
                &ButtonGroupMotion::default(),
                None,
            )
        }),
        ("baseline_segmented_button", |t| {
            t.baseline_segmented_button(
                BaselineSegmentedButtonOptions {
                    id: "c",
                    name: "View",
                    available_width: 400.,
                    direction: LayoutDirection::LeftToRight,
                    text_scale: 1.,
                    selection: BaselineSegmentedSelection::Single("a"),
                },
                [
                    BaselineSegmentedItem {
                        id: "a",
                        label: Some("Day"),
                        name: None,
                        icon: None,
                        disabled: false,
                        on_activate: (),
                    },
                    BaselineSegmentedItem {
                        id: "b",
                        label: Some("Week"),
                        name: None,
                        icon: None,
                        disabled: false,
                        on_activate: (),
                    },
                ],
            )
            .unwrap()
        }),
        ("fab", |t| {
            t.fab(
                "c",
                "Add",
                "+",
                FabSize::Regular,
                FabColor::Primary,
                false,
                (),
            )
        }),
        ("extended_fab", |t| {
            t.extended_fab(
                ExtendedFabOptions {
                    id: "c",
                    label: "Add",
                    name: None,
                    size: ExtendedFabSize::Small,
                    appearance: ExtendedFabAppearance::Primary,
                    elevation: ExpressiveFabElevation::Standard,
                    direction: LayoutDirection::LeftToRight,
                    available_width: 400.,
                    visible: true,
                    disabled: false,
                    restore_focus_to: None,
                },
                ExtendedFabContent {
                    icon: Some(icon()),
                    on_press: (),
                },
                &ExtendedFabMotion::default(),
            )
        }),
        ("fab_menu", |t| {
            t.fab_menu(
                FabMenuOptions {
                    id: "c",
                    open_label: "Open",
                    close_label: "Close",
                    menu_label: "Actions",
                    presentation: FabMenuPresentation::NativeFloating,
                    appearance: FabMenuAppearance::Primary,
                    size: ExpressiveFabSize::Regular,
                    direction: LayoutDirection::LeftToRight,
                    viewport: Rect::new(0., 0., 640., 480.),
                    open: true,
                    disabled: false,
                    restore_focus_to: None,
                },
                FabMenuContent {
                    icon: icon(),
                    items: vec![FabMenuItem {
                        id: "m1",
                        label: "Compose",
                        icon: Some(icon()),
                        disabled: false,
                        on_press: (),
                    }],
                    on_toggle: (),
                    on_dismiss: (),
                },
                &FabMenuMotion::default(),
            )
        }),
        ("split_button", |t| {
            t.split_button(
                SplitButtonOptions {
                    id: "c",
                    size: SplitButtonSize::Medium,
                    appearance: SplitButtonAppearance::Filled,
                    direction: LayoutDirection::LeftToRight,
                    available_width: 400.,
                    open: false,
                    leading_disabled: false,
                    trailing_disabled: false,
                    restore_focus_to: None,
                },
                SplitButtonContent {
                    leading: SplitButtonLeading::Text("Export"),
                    trailing_label: "Options",
                    on_primary: (),
                    on_toggle: (),
                    menu: None,
                },
                &SplitButtonMotion::default(),
            )
        }),
        ("checkbox", |t| {
            t.checkbox_with("c", "Check", CheckValue::Unchecked, false, ())
        }),
        ("radio", |t| t.radio("c", "Radio", PLAIN, ())),
        ("switch", |t| t.switch("c", "Switch", PLAIN, ())),
        ("standard_slider", |t| {
            View::new(Node::new(Role::Group, "").styled(Style::column().padding(80.))).children([t
                .standard_slider(
                    StandardSliderOptions {
                        id: "c",
                        name: "Volume",
                        min: 0.,
                        max: 100.,
                        value: 50.,
                        mode: StandardSliderMode::Continuous { keyboard_step: 1. },
                        size: StandardSliderSize::Small,
                        direction: LayoutDirection::LeftToRight,
                        disabled: false,
                        engaged: true,
                        value_label: Some("50"),
                    },
                    |_| (),
                )
                .unwrap()])
        }),
        ("segment", |t| {
            t.segment("c", "Day", SegmentPosition::Only, PLAIN, ())
        }),
        ("tab", |t| t.tab("c", "Tab", PLAIN, ())),
        ("tab_bar", |t| {
            t.tab_bar(
                TabBarOptions {
                    id: "c",
                    name: "Tabs",
                    kind: TabBarKind::Primary,
                    layout: TabBarLayout::Fixed,
                    direction: LayoutDirection::LeftToRight,
                    available_width: 400.,
                    text_scale: 1.,
                    selected: Some("t1"),
                    activation: TabActivation::Automatic,
                },
                [
                    TabItem {
                        id: "t1",
                        label: "One",
                        name: None,
                        icon: None,
                        disabled: false,
                        panel_id: "p1",
                        on_select: (),
                    },
                    TabItem {
                        id: "t2",
                        label: "Two",
                        name: None,
                        icon: None,
                        disabled: false,
                        panel_id: "p2",
                        on_select: (),
                    },
                ],
                &TabBarMotion::default(),
                |_| (),
            )
            .unwrap()
        }),
        ("chip", |t| {
            t.chip("c", "Chip", ChipKind::Assist, PLAIN, (), None)
        }),
        ("snackbar", |t| {
            t.snackbar("c", "Saved", Some(("Undo", ())), Some(("Close", ())))
        }),
        ("badge", |t| t.badge("c", "3 unread", Some("3"))),
        ("banner", |t| {
            t.banner(
                BannerOptions::new("c", "Update ready").with_title("Notice"),
                [BannerAction::new("ok", "Update", ())],
                None,
            )
        }),
        ("plain_tooltip", |t| {
            t.plain_tooltip(TooltipOptions {
                id: "c",
                text: "More info",
                title: None,
                anchor: Rect::new(100., 100., 40., 40.),
                viewport: Rect::new(0., 0., 640., 480.),
                preferred: surface_material::TooltipSide::Below,
                direction: LayoutDirection::LeftToRight,
                caret: false,
                restore_focus_to: "a",
                measured_size: Some((120., 40.)),
            })
        }),
        ("rich_tooltip", |t| {
            t.rich_tooltip(
                TooltipOptions {
                    id: "c",
                    text: "Detailed help",
                    title: Some("Title"),
                    anchor: Rect::new(100., 100., 40., 40.),
                    viewport: Rect::new(0., 0., 640., 480.),
                    preferred: surface_material::TooltipSide::Below,
                    direction: LayoutDirection::LeftToRight,
                    caret: false,
                    restore_focus_to: "a",
                    measured_size: Some((200., 80.)),
                },
                None,
            )
        }),
        ("data_table", |t| {
            t.data_table(
                DataTableOptions::new("c", "Items"),
                [DataTableColumn::new("name", "Name")],
                [DataTableRow::new("r1", vec!["Alpha"])],
            )
        }),
        ("material_card", |t| {
            t.material_card(
                MaterialCardOptions {
                    id: "c",
                    name: "Card",
                    kind: CardKind::Filled,
                    direction: LayoutDirection::LeftToRight,
                    disabled: false,
                    interaction: CardInteraction::Rest,
                    restore_focus_to: None,
                },
                CardContent {
                    title: Some("Card title"),
                    subtitle: Some("Subtitle"),
                    supporting: Some("Supporting"),
                    media: None,
                    body: None,
                },
                [],
            )
        }),
        ("material_action_card", |t| {
            t.material_action_card(
                MaterialCardOptions {
                    id: "c",
                    name: "Open",
                    kind: CardKind::Filled,
                    direction: LayoutDirection::LeftToRight,
                    disabled: false,
                    interaction: CardInteraction::Rest,
                    restore_focus_to: None,
                },
                CardContent {
                    title: Some("Open"),
                    subtitle: None,
                    supporting: None,
                    media: None,
                    body: None,
                },
                CardAction::Press(()),
            )
        }),
        ("app_bar_medium_flexible", |t| {
            t.app_bar(
                AppBarOptions {
                    id: "c",
                    title: "Inbox",
                    subtitle: Some("3 unread"),
                    kind: AppBarKind::MediumFlexible,
                    direction: LayoutDirection::LeftToRight,
                    collapse: 0.,
                    scrolled: false,
                },
                AppBarContent {
                    leading: None,
                    actions: vec![],
                    search: None,
                },
            )
        }),
        ("app_bar_search_entry", |t| {
            t.app_bar_search_entry_with_options(
                AppBarSearchEntryOptions {
                    id: "c",
                    label: "Search mail",
                    visible_label: "Search",
                    direction: LayoutDirection::LeftToRight,
                    alignment: AppBarTitleAlignment::Start,
                    scrolled: false,
                },
                DisplayContrast::Normal,
                (),
            )
        }),
        ("toolbar", |t| {
            t.toolbar(
                ToolbarOptions {
                    id: "c",
                    name: "Tools",
                    kind: ToolbarKind::Docked,
                    palette: ToolbarPalette::Standard,
                    direction: LayoutDirection::LeftToRight,
                    visibility: ToolbarVisibility::Expanded,
                    restore_focus_to: "c",
                },
                ToolbarContent {
                    leading: vec![],
                    core: vec![t.toolbar_button(
                        ToolbarButtonOptions {
                            id: "b1",
                            label: "Add",
                            icon: "+",
                            palette: ToolbarPalette::Standard,
                            selected: None,
                            disabled: false,
                        },
                        (),
                    )],
                    trailing: vec![],
                    fab: None,
                },
            )
        }),
        ("navigation_bar_item", |t| {
            t.navigation_bar_item("c", "Home", "H", PLAIN, ())
        }),
        ("flexible_navigation_bar", |t| {
            let ic = icon();
            t.flexible_navigation_bar(
                FlexibleNavigationBarOptions {
                    id: "c",
                    name: "Nav",
                    available_width: 400.,
                    direction: LayoutDirection::LeftToRight,
                },
                [
                    NavigationRailItem {
                        id: "n1",
                        label: "Home",
                        accessible_name: "",
                        icon: &ic,
                        state: ChoiceState {
                            selected: true,
                            disabled: false,
                        },
                        message: (),
                    },
                    NavigationRailItem {
                        id: "n2",
                        label: "Mail",
                        accessible_name: "",
                        icon: &ic,
                        state: PLAIN,
                        message: (),
                    },
                    NavigationRailItem {
                        id: "n3",
                        label: "More",
                        accessible_name: "",
                        icon: &ic,
                        state: PLAIN,
                        message: (),
                    },
                ],
            )
            .unwrap()
        }),
        ("navigation_rail_item", |t| {
            t.navigation_rail_item("c", "Home", "H", PLAIN, ())
        }),
        ("wide_navigation_rail_expanded", |t| {
            let ic = icon();
            t.wide_navigation_rail(
                "c",
                "Nav",
                WideNavigationRailMode::Expanded,
                None,
                [t.wide_navigation_rail_item_with_icon(
                    WideNavigationRailMode::Expanded,
                    LayoutDirection::LeftToRight,
                    NavigationRailItem {
                        id: "w1",
                        label: "Inbox",
                        accessible_name: "",
                        icon: &ic,
                        state: PLAIN,
                        message: (),
                    },
                )],
            )
        }),
        ("navigation_drawer_item", |t| {
            t.navigation_drawer_item("c", "Home", "H", PLAIN, ())
        }),
        ("standard_navigation_drawer", |t| {
            t.standard_navigation_drawer_sheet(
                StandardNavigationDrawerOptions {
                    id: "c",
                    navigation_name: "Nav",
                    headline: Some("Mail"),
                    direction: LayoutDirection::LeftToRight,
                },
                [t.navigation_drawer_item("d1", "Inbox", "I", PLAIN, ())],
            )
        }),
        ("navigation_drawer_section_heading", |t| {
            t.navigation_drawer_section_heading("Mail", LayoutDirection::LeftToRight)
        }),
        ("menu_item", |t| t.menu_item("c", "Copy", false, ())),
        ("menu_item_with", |t| {
            t.menu_item_with("c", "Copy", Some("C"), Some("Ctrl+C"), PLAIN, ())
        }),
        ("command_menu", |t| {
            t.command_menu_at(
                MenuAtOptions::new("c", "Commands", (20., 20.)).with_viewport(640., 480.),
                [CommandMenuEntry::Item(CommandMenuItem {
                    id: "i1",
                    label: "Rename",
                    leading_icon: None,
                    trailing_icon: None,
                    disabled: false,
                    on_press: (),
                })],
                (),
            )
        }),
        ("select_open", |t| {
            let meas = SelectMeasurement::new().with_anchor(MenuAnchor {
                trigger: Rect::new(20., 20., 240., 56.),
                viewport: Rect::new(0., 0., 640., 480.),
            });
            t.select(
                SelectOptions::new("c", "Fruit")
                    .with_placeholder("Pick")
                    .with_supporting_text("Helper")
                    .with_selected(Some("a"))
                    .with_open(true),
                [
                    SelectOption::new("a", "Apple"),
                    SelectOption::new("b", "Pear"),
                ],
                (),
                |_| (),
                (),
                &meas,
            )
        }),
        ("search_overlay_opener", |t| {
            t.search_overlay_opener(
                SearchOpenerOptions {
                    id: "c",
                    label: "Search",
                    query: "",
                    allocation_width: 320.,
                    style: SearchStyle::Contained,
                    direction: LayoutDirection::LeftToRight,
                    expanded: false,
                },
                (),
                DisplayContrast::Normal,
            )
        }),
        ("search_overlay_open", |t| {
            t.search_overlay(
                SearchOverlayOptions {
                    id: "c",
                    open: true,
                    title: "Search",
                    input_label: "Query",
                    placeholder: Some("Find items"),
                    results_label: "Results",
                    back_label: "Back",
                    clear_label: "Clear",
                    query: "abc",
                    style: SearchStyle::Contained,
                    direction: LayoutDirection::LeftToRight,
                    viewport: Rect::new(0., 0., 640., 480.),
                    anchor: Some(Rect::new(20., 20., 320., 56.)),
                    preferred_docked_height: None,
                    restore_focus_to: None,
                    results_status: None,
                },
                SearchOverlayContent {
                    results: View::new(Node::new(Role::Group, "")),
                    first_result: None,
                    on_submit: (),
                    on_clear: (),
                    on_close: (),
                },
                |_| (),
            )
            .unwrap()
        }),
        ("list_standard", |t| {
            t.list(
                ListOptions {
                    id: "c",
                    name: "List",
                    style: ListStyle::Standard,
                    mode: ListMode::Passive,
                    direction: LayoutDirection::LeftToRight,
                },
                [ListItem {
                    id: "r1",
                    headline: "Row",
                    supporting: Some("Support"),
                    overline: Some("Over"),
                    leading: None,
                    trailing: None,
                    lines: ListLines::Three,
                    disabled: false,
                    on_activate: None,
                }],
            )
        }),
        ("basic_dialog", |t| {
            t.basic_dialog(
                BasicDialogOptions {
                    id: "c",
                    label: "Confirm",
                    heading: Some("Delete?"),
                    supporting: Some("This cannot be undone."),
                    icon: None,
                    window_size: (640., 480.),
                    preferred_width: 320.,
                    direction: LayoutDirection::LeftToRight,
                    dismissal: surface_app::ModalDismissal::EscapeOrOutside,
                    alert: false,
                    initial_focus: None,
                    restore_focus_to: None,
                },
                BasicDialogContent {
                    extra: Vec::new(),
                    confirm: ("Delete", ()),
                    cancel: Some(("Cancel", ())),
                    on_dismiss: (),
                },
            )
            .unwrap()
        }),
        ("basic_dialog_with_confirm", |t| {
            t.basic_dialog_with_confirm(
                BasicDialogOptions {
                    id: "c",
                    label: "Confirm",
                    heading: Some("Save?"),
                    supporting: Some("Changes will be written."),
                    icon: None,
                    window_size: (640., 480.),
                    preferred_width: 320.,
                    direction: LayoutDirection::LeftToRight,
                    dismissal: surface_app::ModalDismissal::EscapeOrOutside,
                    alert: false,
                    initial_focus: None,
                    restore_focus_to: None,
                },
                BasicDialogContent {
                    extra: Vec::new(),
                    confirm: ("Save", ()),
                    cancel: Some(("Cancel", ())),
                    on_dismiss: (),
                },
                BasicDialogConfirmOptions::default(),
            )
            .unwrap()
        }),
        ("full_screen_dialog", |t| {
            t.full_screen_dialog(
                FullScreenDialogOptions {
                    id: "c",
                    title: "New event",
                    body_label: "Details",
                    close_label: "Close",
                    action_label: "Save",
                    action_disabled: false,
                    initial_focus: None,
                    restore_focus_to: None,
                    viewport: Rect::new(0., 0., 400., 700.),
                    direction: LayoutDirection::LeftToRight,
                },
                View::new(Node::new(Role::Group, "")),
                (),
                (),
            )
            .unwrap()
        }),
        ("side_sheet", |t| {
            t.side_sheet(
                SideSheetOptions {
                    id: "c",
                    title: "Filters",
                    close_label: "Close",
                    restore_focus_to: "a",
                    presentation: SideSheetPresentation::StandardOverlay,
                    style: SideSheetStyle::Docked,
                    edge: SideSheetEdge::End,
                    direction: LayoutDirection::LeftToRight,
                },
                true,
                SideSheetContent {
                    body: View::new(Node::new(Role::Group, "")),
                    panel: View::new(Node::new(Role::Group, "")),
                    on_dismiss: (),
                },
            )
        }),
        ("date_picker_calendar", |t| {
            let locale = date_locale();
            let labels = date_labels();
            let today = CivilDate::new(2024, 2, 15).unwrap();
            let constraints = DatePickerConstraints {
                bounds: DateBounds::new(
                    CivilDate::new(2020, 1, 1).unwrap(),
                    CivilDate::new(2030, 12, 31).unwrap(),
                )
                .unwrap(),
                allowed_date: None,
            };
            let session = DatePickerSession::new(
                Some(today),
                today,
                constraints,
                &locale,
                DatePickerMode::Calendar,
            );
            t.date_picker(
                DatePickerOptions {
                    id: "c",
                    today,
                    constraints,
                    locale: &locale,
                    labels: &labels,
                    layout: DatePickerLayout::Dialog,
                    viewport: Rect::new(0., 0., 640., 800.),
                    restore_focus_to: None,
                },
                &session,
                |_| (),
            )
        }),
        ("date_range_picker_calendar", |t| {
            let locale = date_locale();
            let today = CivilDate::new(2024, 2, 15).unwrap();
            let bounds = DateBounds::new(
                CivilDate::new(2020, 1, 1).unwrap(),
                CivilDate::new(2030, 12, 31).unwrap(),
            )
            .unwrap();
            let constraints = DateRangeConstraints {
                dates: DatePickerConstraints {
                    bounds,
                    allowed_date: None,
                },
                allowed_span: None,
            };
            let labels = DateRangePickerLabels {
                title: "Select range",
                start: "Start",
                end: "End",
                edit_mode: "Edit",
                calendar_mode: "Calendar",
                save: "Save",
                close: "Close",
                previous_month: "Previous",
                next_month: "Next",
                calendar: "Calendar",
                summary: &|_, _| "Feb 15".into(),
                day_name: &|d, _| d.to_string(),
                pair_error: &|_| "Invalid range".into(),
            };
            let session = DateRangePickerSession::new(
                None,
                today,
                constraints,
                &locale,
                DateRangeMode::Calendar,
            );
            t.date_range_picker(
                DateRangePickerOptions {
                    id: "c",
                    today,
                    constraints,
                    locale: &locale,
                    labels: &labels,
                    viewport: Rect::new(0., 0., 640., 800.),
                    restore_focus_to: None,
                },
                &session,
                |_| (),
            )
        }),
        ("docked_date_picker", |t| {
            let locale = date_locale();
            let today = CivilDate::new(2024, 2, 15).unwrap();
            let constraints = DatePickerConstraints {
                bounds: DateBounds::new(
                    CivilDate::new(2020, 1, 1).unwrap(),
                    CivilDate::new(2030, 12, 31).unwrap(),
                )
                .unwrap(),
                allowed_date: None,
            };
            let labels = DockedDatePickerLabels {
                input_name: "Date",
                calendar: "Calendar",
                previous_month: "Previous",
                next_month: "Next",
                choose_month: "Month",
                choose_year: "Year",
                month_name: &|m| format!("{}", m.month()),
            };
            let mut state = DockedDatePickerState::new(Some(today), today, constraints, &locale);
            let _ = state.apply(
                DockedDatePickerEvent::ToggleCalendar,
                today,
                constraints,
                &locale,
            );
            t.docked_date_picker(
                DockedDatePickerOptions {
                    id: "c",
                    today,
                    constraints,
                    locale: &locale,
                    labels: &labels,
                    anchor: Some(Rect::new(20., 20., 260., 56.)),
                    viewport: Rect::new(0., 0., 640., 800.),
                    restore_focus_to: None,
                },
                &state,
                |_| (),
            )
        }),
        ("time_input", |t| {
            let labels = time_labels();
            let locale = time_locale();
            let state = TimeInputSession::new(None, ClockFormat::TwelveHour, locale);
            t.time_input(
                TimeInputOptions {
                    id: "c",
                    title: "Enter time",
                    labels: &labels,
                    locale,
                    direction: LayoutDirection::LeftToRight,
                    presentation: TimeInputPresentation::Modal,
                    viewport: Rect::new(0., 0., 640., 800.),
                    disabled: false,
                    restore_focus_to: None,
                },
                &state,
                |_| (),
            )
        }),
        ("time_dial", |t| {
            let labels = time_labels();
            let dial_labels = TimeDialLabels {
                use_input: "Input",
                use_dial: "Dial",
                unfit: "Too small",
                value_name: &|_, v, _| v.to_owned(),
            };
            let locale = time_locale();
            let input = TimeInputSession::new(None, ClockFormat::TwelveHour, locale);
            let state = DialState::new(input, DialMode::Dial, true);
            t.time_dial(
                TimeDialOptions {
                    input: TimeInputOptions {
                        id: "c",
                        title: "Pick time",
                        labels: &labels,
                        locale,
                        direction: LayoutDirection::LeftToRight,
                        presentation: TimeInputPresentation::Modal,
                        viewport: Rect::new(0., 0., 640., 800.),
                        disabled: false,
                        restore_focus_to: None,
                    },
                    labels: &dial_labels,
                    text_scale: 1.,
                },
                &state,
                |_| (),
            )
        }),
        ("time_scroll", |t| {
            let labels = time_labels();
            let scroll_labels = TimeScrollLabels {
                use_input: "Input",
                use_scroll: "Scroll",
                unfit: "Too small",
                unset: "Unset",
            };
            let locale = time_locale();
            let input = TimeInputSession::new(None, ClockFormat::TwelveHour, locale);
            let state = TimeScrollState::new(input, TimeScrollMode::Scroll, true);
            t.time_scroll(
                TimeScrollOptions {
                    input: TimeInputOptions {
                        id: "c",
                        title: "Scroll time",
                        labels: &labels,
                        locale,
                        direction: LayoutDirection::LeftToRight,
                        presentation: TimeInputPresentation::Modal,
                        viewport: Rect::new(0., 0., 640., 800.),
                        disabled: false,
                        restore_focus_to: None,
                    },
                    labels: &scroll_labels,
                    text_scale: 1.,
                },
                &state,
                |_| (),
            )
        }),
        ("scroll_field", |t| {
            let range = ScrollFieldRange::new(1, 12, 1).unwrap();
            let state = ScrollFieldState::new(range, 6).unwrap();
            t.scroll_field(
                ScrollFieldOptions {
                    id: "c",
                    label: "Month",
                    size: ScrollFieldSize::Medium,
                    height: 200.,
                    available_width: 300.,
                    available_height: 300.,
                    text_scale: 1.,
                    direction: LayoutDirection::LeftToRight,
                    disabled: false,
                    hint: Some("Scroll"),
                    use_input: "Input",
                    use_scroll: "Scroll",
                    error_text: &|_| "Invalid".into(),
                    value_text: &|v| v.to_string(),
                },
                &state,
                |_| (),
            )
        }),
        ("outlined_text_field_empty", |t| {
            let mut opts = OutlinedTextFieldOptions::new("c", "Label", "");
            opts.placeholder = Some("Hint");
            opts.supporting_text = Some("Helper");
            t.outlined_text_field(opts, |_| ()).unwrap()
        }),
        ("outlined_text_field_value", |t| {
            let mut opts = OutlinedTextFieldOptions::new("c", "Label", "Typed");
            opts.supporting_text = Some("Helper");
            t.outlined_text_field(opts, |_| ()).unwrap()
        }),
    ]
}

#[test]
fn theme_remains_copy_and_preserves_type_families() {
    fn assert_copy<T: Copy>() {}
    assert_copy::<Theme>();

    let base = Theme::light().with_type_families(&TEST_FONTS);
    assert_eq!(base.type_families, Some(&*TEST_FONTS));

    let derived = base
        .with_color_scheme(ColorScheme::from_seed(Color::rgb(20, 120, 180), true), true)
        .with_density(Density::Compact)
        .with_target_mode(TargetMode::Pointer)
        .with_coarse_pointer(false)
        .with_motion_scheme(surface_material::motion::MotionScheme::Standard);
    assert_eq!(derived.type_families, Some(&*TEST_FONTS));

    let mut synced = derived;
    synced.sync_derived_colors();
    assert_eq!(synced.type_families, Some(&*TEST_FONTS));
}

#[test]
fn all_components_follow_theme_type_families_and_keep_default_without_call() {
    let themed = Theme::light().with_type_families(&TEST_FONTS);
    let plain_theme = Theme::light();
    let mut failures = Vec::new();
    for (name, build) in themed_components() {
        let with_font = painted_text(themed, build);
        let defaults: Vec<_> = with_font
            .iter()
            .filter(|(text, family)| !text.is_empty() && *family == FontFamily::Default)
            .collect();
        if !defaults.is_empty() {
            failures.push(format!("{name}: default font used by {defaults:?}"));
        }
        let without_font = painted_text(plain_theme, build);
        let non_defaults: Vec<_> = without_font
            .iter()
            .filter(|(_, family)| *family != FontFamily::Default)
            .collect();
        if !non_defaults.is_empty() {
            failures.push(format!("{name}: without call used {non_defaults:?}"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn forced_colors_components_preserve_type_families() {
    let themed = Theme::light().with_type_families(&TEST_FONTS);

    // Run each forced-contrast component through the runtime.
    let chip_ops = painted_text(themed, |t| {
        t.chip_with_options_and_display_contrast(
            ChipOptions {
                id: "c",
                label: "Filter",
                accessible_name: None,
                direction: LayoutDirection::LeftToRight,
                text_scale: 1.,
                max_width: 300.,
                disabled: false,
            },
            ChipContent::Filter {
                style: ChipStyle::Flat,
                leading: None,
                selected: false,
                show_checkmark: false,
                message: (),
                trailing: None,
            },
            forced_contrast(),
        )
        .unwrap()
    });
    assert!(
        chip_ops
            .iter()
            .all(|(t, f)| t.is_empty() || *f != FontFamily::Default),
        "forced chip lost type_families: {chip_ops:?}"
    );
    let date_ops = painted_text(themed, |t| {
        let locale = date_locale();
        let labels = date_labels();
        let today = CivilDate::new(2024, 2, 15).unwrap();
        let constraints = DatePickerConstraints {
            bounds: DateBounds::new(
                CivilDate::new(2020, 1, 1).unwrap(),
                CivilDate::new(2030, 12, 31).unwrap(),
            )
            .unwrap(),
            allowed_date: None,
        };
        let session = DatePickerSession::new(
            Some(today),
            today,
            constraints,
            &locale,
            DatePickerMode::Calendar,
        );
        t.date_picker_with_system_colors(
            DatePickerOptions {
                id: "c",
                today,
                constraints,
                locale: &locale,
                labels: &labels,
                layout: DatePickerLayout::Dialog,
                viewport: Rect::new(0., 0., 640., 800.),
                restore_focus_to: None,
            },
            &session,
            |_| (),
            system_colors(),
        )
    });
    assert!(
        date_ops
            .iter()
            .all(|(t, f)| t.is_empty() || *f != FontFamily::Default),
        "forced date picker lost type_families: {date_ops:?}"
    );
    let time_ops = painted_text(themed, |t| {
        let labels = time_labels();
        let locale = time_locale();
        let state = TimeInputSession::new(None, ClockFormat::TwelveHour, locale);
        t.time_input_with_system_colors(
            TimeInputOptions {
                id: "c",
                title: "Enter time",
                labels: &labels,
                locale,
                direction: LayoutDirection::LeftToRight,
                presentation: TimeInputPresentation::Modal,
                viewport: Rect::new(0., 0., 640., 800.),
                disabled: false,
                restore_focus_to: None,
            },
            &state,
            |_| (),
            system_colors(),
        )
    });
    assert!(
        time_ops
            .iter()
            .all(|(t, f)| t.is_empty() || *f != FontFamily::Default),
        "forced time input lost type_families: {time_ops:?}"
    );
    let search_ops = painted_text(themed, |t| {
        t.search_overlay_with_display_contrast(
            SearchOverlayOptions {
                id: "c",
                open: true,
                title: "Search",
                input_label: "Query",
                placeholder: Some("Find"),
                results_label: "Results",
                back_label: "Back",
                clear_label: "Clear",
                query: "hi",
                style: SearchStyle::Contained,
                direction: LayoutDirection::LeftToRight,
                viewport: Rect::new(0., 0., 640., 480.),
                anchor: Some(Rect::new(20., 20., 320., 56.)),
                preferred_docked_height: None,
                restore_focus_to: None,
                results_status: None,
            },
            SearchOverlayContent {
                results: View::new(Node::new(Role::Group, "")),
                first_result: None,
                on_submit: (),
                on_clear: (),
                on_close: (),
            },
            |_| (),
            forced_contrast(),
        )
        .unwrap()
    });
    assert!(
        search_ops
            .iter()
            .all(|(t, f)| t.is_empty() || *f != FontFamily::Default),
        "forced search overlay lost type_families: {search_ops:?}"
    );
}

#[test]
fn special_overrides_win_and_placeholder_uses_plain() {
    let themed = Theme::light().with_type_families(&TEST_FONTS);
    let plain_theme = Theme::light();

    // Text field with value font override: value uses Special, placeholder/label/helper use Plain.
    let empty_ops = painted_text_focused(themed, "c", |t| {
        let mut opts = OutlinedTextFieldOptions::new("c", "Label", "");
        opts.placeholder = Some("Hint");
        opts.supporting_text = Some("Helper");
        t.outlined_text_field_with_submit_and_font(opts, &OVERRIDE_FONT, |_| (), || None)
            .unwrap()
    });
    assert!(
        empty_ops
            .iter()
            .any(|(text, f)| text == "Hint" && *f == plain()),
        "empty placeholder should use Plain: {empty_ops:?}"
    );
    assert!(
        empty_ops
            .iter()
            .any(|(text, f)| text == "Label" && *f == plain()),
        "label should use Plain: {empty_ops:?}"
    );

    let empty_default_ops = painted_text_focused(plain_theme, "c", |t| {
        let mut opts = OutlinedTextFieldOptions::new("c", "Label", "");
        opts.placeholder = Some("Hint");
        t.outlined_text_field_with_submit_and_font(opts, &OVERRIDE_FONT, |_| (), || None)
            .unwrap()
    });
    assert!(
        empty_default_ops
            .iter()
            .any(|(text, f)| text == "Hint" && *f == FontFamily::Default),
        "without theme font, placeholder should stay Default: {empty_default_ops:?}"
    );

    let filled_ops = painted_text(themed, |t| {
        let mut opts = OutlinedTextFieldOptions::new("c", "Label", "Typed");
        opts.supporting_text = Some("Helper");
        t.outlined_text_field_with_submit_and_font(opts, &OVERRIDE_FONT, |_| (), || None)
            .unwrap()
    });
    assert!(
        filled_ops
            .iter()
            .any(|(text, f)| text == "Typed" && *f == *OVERRIDE_FONT),
        "value override should win: {filled_ops:?}"
    );
    assert!(
        filled_ops
            .iter()
            .any(|(text, f)| text == "Helper" && *f == plain()),
        "helper should use Plain: {filled_ops:?}"
    );

    // Basic dialog supporting font override wins; heading uses Brand, confirm action uses Plain.
    let dialog_ops = painted_text(themed, |t| {
        t.basic_dialog_with_supporting_font(
            BasicDialogOptions {
                id: "c",
                label: "Confirm",
                heading: Some("Title"),
                supporting: Some("Body"),
                icon: None,
                window_size: (640., 480.),
                preferred_width: 320.,
                direction: LayoutDirection::LeftToRight,
                dismissal: surface_app::ModalDismissal::EscapeOrOutside,
                alert: false,
                initial_focus: None,
                restore_focus_to: None,
            },
            BasicDialogContent {
                extra: Vec::new(),
                confirm: ("OK", ()),
                cancel: Some(("Cancel", ())),
                on_dismiss: (),
            },
            &OVERRIDE_FONT,
        )
        .unwrap()
    });
    assert!(
        dialog_ops
            .iter()
            .any(|(text, f)| text == "Title" && *f == brand()),
        "dialog heading should use Brand: {dialog_ops:?}"
    );
    assert!(
        dialog_ops
            .iter()
            .any(|(text, f)| text == "Body" && *f == *OVERRIDE_FONT),
        "supporting override should win: {dialog_ops:?}"
    );
    assert!(
        dialog_ops
            .iter()
            .any(|(text, f)| text == "OK" && *f == plain()),
        "dialog action should use Plain: {dialog_ops:?}"
    );

    // List headline override wins for the chosen row only.
    let list_ops = painted_text(themed, |t| {
        t.list_with_headline_fonts(
            ListOptions {
                id: "c",
                name: "List",
                style: ListStyle::Standard,
                mode: ListMode::Passive,
                direction: LayoutDirection::LeftToRight,
            },
            [
                ListItem {
                    id: "r1",
                    headline: "Custom",
                    supporting: Some("Support"),
                    overline: None,
                    leading: None,
                    trailing: None,
                    lines: ListLines::Two,
                    disabled: false,
                    on_activate: None,
                },
                ListItem {
                    id: "r2",
                    headline: "PlainRow",
                    supporting: None,
                    overline: None,
                    leading: None,
                    trailing: None,
                    lines: ListLines::One,
                    disabled: false,
                    on_activate: None,
                },
            ],
            |id| (id == "r1").then(|| OVERRIDE_FONT.clone()),
        )
    });
    assert!(
        list_ops
            .iter()
            .any(|(text, f)| text == "Custom" && *f == *OVERRIDE_FONT),
        "list headline override should win: {list_ops:?}"
    );
    assert!(
        list_ops
            .iter()
            .any(|(text, f)| text == "PlainRow" && *f == plain()),
        "other list row should use Plain: {list_ops:?}"
    );
    assert!(
        list_ops
            .iter()
            .any(|(text, f)| text == "Support" && *f == plain()),
        "list supporting text should use Plain: {list_ops:?}"
    );
}

#[test]
fn app_provided_text_keeps_its_own_style() {
    let themed = Theme::light().with_type_families(&TEST_FONTS);
    let ops = painted_text(themed, |t| {
        t.action_card(
            "c",
            "Open",
            CardKind::Filled,
            false,
            (),
            [View::new(
                Node::new(Role::Text, "CustomApp")
                    .id("app")
                    .text("CustomApp")
                    .styled(Style::default().font_family(APP_FONT.clone())),
            )],
        )
    });
    assert!(
        ops.iter()
            .any(|(text, f)| text == "CustomApp" && *f == *APP_FONT),
        "app-provided text should keep its own family: {ops:?}"
    );
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FontRole {
    Brand,
    Plain,
}

impl FontRole {
    fn family(self) -> FontFamily {
        match self {
            Self::Brand => brand(),
            Self::Plain => plain(),
        }
    }
}

/// Review round 1 (issue #674, item 1): every text emitted by sliders,
/// removable input chip, text field validation live status, and interactive
/// list trailing badge description must follow Plain (never Default).
#[test]
fn round1_remaining_components_follow_plain_font() {
    let themed = Theme::light().with_type_families(&TEST_FONTS);
    let plain_theme = Theme::light();
    type RoleCase<'a> = (&'a str, &'a [(&'a str, FontRole)], fn(&Theme) -> View<()>);
    let cases: &[RoleCase<'_>] = &[
        ("vertical_slider", &[("50", FontRole::Plain)], |t| {
            t.vertical_standard_slider(
                StandardSliderOptions {
                    id: "c",
                    name: "Volume",
                    min: 0.,
                    max: 100.,
                    value: 50.,
                    mode: StandardSliderMode::Continuous { keyboard_step: 1. },
                    size: StandardSliderSize::Small,
                    direction: LayoutDirection::LeftToRight,
                    disabled: false,
                    engaged: true,
                    value_label: Some("50"),
                },
                VerticalStandardSliderPlacement {
                    height: 200.,
                    label_room: 80.,
                },
                |_| (),
            )
            .unwrap()
        }),
        ("range_slider", &[("20", FontRole::Plain)], |t| {
            View::new(Node::new(Role::Group, "").styled(Style::column().padding(80.))).children([t
                .range_slider(
                    RangeSliderOptions {
                        id: "c",
                        name: "Range",
                        lower_name: "Min",
                        upper_name: "Max",
                        min: 0.,
                        max: 100.,
                        lower: 20.,
                        upper: 80.,
                        mode: StandardSliderMode::Continuous { keyboard_step: 1. },
                        size: StandardSliderSize::Small,
                        direction: LayoutDirection::LeftToRight,
                        disabled: false,
                        engaged: Some(RangeSliderThumb::Lower),
                        lower_label: Some("20"),
                        upper_label: Some("80"),
                    },
                    |_| (),
                )
                .unwrap()])
        }),
        (
            "chip_input_with_remove",
            &[("Tag", FontRole::Plain), ("×", FontRole::Plain)],
            |t| t.chip("c", "Tag", ChipKind::Input, PLAIN, (), Some(())),
        ),
        (
            "outlined_text_field_error",
            &[("Label", FontRole::Plain), ("Required", FontRole::Plain)],
            |t| {
                let mut opts = OutlinedTextFieldOptions::new("c", "Label", "");
                opts.error = Some("Required");
                t.outlined_text_field(opts, |_| ()).unwrap()
            },
        ),
        (
            "list_interactive_with_badge",
            &[
                ("Row", FontRole::Plain),
                ("3", FontRole::Plain),
                ("3 unread", FontRole::Plain),
            ],
            |t| {
                t.rich_list(
                    ListOptions {
                        id: "c",
                        name: "List",
                        style: ListStyle::Standard,
                        mode: ListMode::Action,
                        direction: LayoutDirection::LeftToRight,
                    },
                    [RichListItem::new(ListItem {
                        id: "r1",
                        headline: "Row",
                        supporting: None,
                        overline: None,
                        leading: None,
                        trailing: None,
                        lines: ListLines::One,
                        disabled: false,
                        on_activate: Some(()),
                    })
                    .with_trailing(ListTrailing::Badge {
                        accessible_name: "3 unread",
                        label: Some("3"),
                    })],
                )
            },
        ),
        ("toolbar_with_button", &[("+", FontRole::Plain)], |t| {
            t.toolbar(
                ToolbarOptions {
                    id: "c",
                    name: "Tools",
                    kind: ToolbarKind::Docked,
                    palette: ToolbarPalette::Standard,
                    direction: LayoutDirection::LeftToRight,
                    visibility: ToolbarVisibility::Expanded,
                    restore_focus_to: "c",
                },
                ToolbarContent {
                    leading: vec![],
                    core: vec![t.toolbar_button(
                        ToolbarButtonOptions {
                            id: "b1",
                            label: "Add",
                            icon: "+",
                            palette: ToolbarPalette::Standard,
                            selected: None,
                            disabled: false,
                        },
                        (),
                    )],
                    trailing: vec![],
                    fab: None,
                },
            )
        }),
        (
            "bottom_sheet",
            &[("Sheet", FontRole::Brand), ("×", FontRole::Plain)],
            |t| {
                t.bottom_sheet_layout(
                    BottomSheetOptions {
                        id: "c",
                        title: "Sheet",
                        handle_label: "Expand",
                        close_label: "Close",
                        restore_focus_to: "a",
                        presentation: BottomSheetPresentation::Standard,
                        heights: BottomSheetHeights::new(200., 400.),
                    },
                    BottomSheetState::Peek,
                    BottomSheetContent {
                        body: View::new(Node::new(Role::Group, "")),
                        panel: View::new(Node::new(Role::Group, "")),
                        on_toggle: (),
                        on_dismiss: (),
                    },
                )
            },
        ),
        (
            "filled_text_field",
            &[
                ("Label", FontRole::Plain),
                ("Typed", FontRole::Plain),
                ("Helper", FontRole::Plain),
            ],
            |t| {
                let mut opts = OutlinedTextFieldOptions::new("c", "Label", "Typed");
                opts.supporting_text = Some("Helper");
                t.filled_text_field(opts, |_| ()).unwrap()
            },
        ),
    ];

    let mut failures = Vec::new();
    for (name, expected, build) in cases {
        let with_font = painted_text(themed, *build);
        for (text, role) in *expected {
            let matches: Vec<_> = with_font.iter().filter(|(t, _)| t == text).collect();
            if matches.is_empty() {
                failures.push(format!(
                    "{name}: expected text {text:?} was not painted: {with_font:?}"
                ));
            } else if matches.iter().any(|(_, f)| *f != role.family()) {
                failures.push(format!(
                    "{name}: text {text:?} expected {:?}, got {matches:?}",
                    role.family()
                ));
            }
        }
        let defaults: Vec<_> = with_font
            .iter()
            .filter(|(text, family)| !text.is_empty() && *family == FontFamily::Default)
            .collect();
        if !defaults.is_empty() {
            failures.push(format!("{name}: default font used by {defaults:?}"));
        }
        let without_font = painted_text(plain_theme, *build);
        let non_defaults: Vec<_> = without_font
            .iter()
            .filter(|(_, family)| *family != FontFamily::Default)
            .collect();
        if !non_defaults.is_empty() {
            failures.push(format!("{name}: without call used {non_defaults:?}"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Review round 1 (issue #674, item 2): when a text field sets both
/// `value_font` and `Theme::with_type_families`, right-aligned placeholder
/// measurement must use Plain (the painted family), not `value_font`.
#[test]
fn round1_right_aligned_placeholder_measures_with_plain_family() {
    struct WidthMetrics;
    impl WidthMetrics {
        fn advance(style: &TextStyle) -> f32 {
            if style.family == *OVERRIDE_FONT {
                20.
            } else if style.family == plain() {
                8.
            } else {
                12.
            }
        }
    }
    impl TextMeasurer for WidthMetrics {
        fn measure(&mut self, text: &str, size: f32, _: Option<f32>) -> (f32, f32) {
            (text.chars().count() as f32 * size * 0.5, size * 1.5)
        }
        fn measure_text(&mut self, text: &str, style: &TextStyle, _: Option<f32>) -> (f32, f32) {
            (
                text.chars().count() as f32 * Self::advance(style),
                style.line_height_px(),
            )
        }
        fn text_layout_styled(
            &mut self,
            text: &str,
            style: &TextStyle,
            _: Option<f32>,
        ) -> TextLayout {
            let adv = Self::advance(style);
            let h = style.line_height_px();
            let mut x = 0.;
            let clusters = text
                .char_indices()
                .map(|(i, ch)| {
                    let c = TextCluster {
                        bytes: i..i + ch.len_utf8(),
                        bounds: Rect::new(x, 0., adv, h),
                        rtl: false,
                    };
                    x += adv;
                    c
                })
                .collect();
            TextLayout {
                clusters,
                line_height: h,
                text_len: text.len(),
                height: h,
            }
        }
    }

    let hint_scroll = |theme: Theme, use_override: bool| {
        let mut rt = Runtime::new(App {
            theme,
            build: if use_override {
                |t| {
                    let mut opts = OutlinedTextFieldOptions::new("c", "Label", "");
                    opts.placeholder = Some("Hint");
                    opts.direction = LayoutDirection::RightToLeft;
                    t.outlined_text_field_with_submit_and_font(
                        opts,
                        &OVERRIDE_FONT,
                        |_| (),
                        || None,
                    )
                    .unwrap()
                }
            } else {
                |t| {
                    let mut opts = OutlinedTextFieldOptions::new("c", "Label", "");
                    opts.placeholder = Some("Hint");
                    opts.direction = LayoutDirection::RightToLeft;
                    t.outlined_text_field_with_submit_and_font(
                        opts,
                        &TEST_FONTS.plain,
                        |_| (),
                        || None,
                    )
                    .unwrap()
                }
            },
        })
        .unwrap();
        let _ = rt.render_extended(400., 300., &mut WidthMetrics).unwrap();
        let node_id = rt.dom().by_id("c").unwrap();
        let rect = rt.computed().unwrap().nodes[node_id.index()].bounds;
        rt.dispatch(Event::PointerDown {
            x: rect.x + rect.width / 2.,
            y: rect.y + rect.height / 2.,
        })
        .unwrap();
        let frame = rt.render_extended(400., 300., &mut WidthMetrics).unwrap();
        frame
            .ops()
            .iter()
            .find_map(|op| match op {
                ExtendedPaintOp::Legacy(PaintOp::StyledText {
                    text,
                    style,
                    scroll,
                    ..
                }) if text == "Hint" => Some((style.family.clone(), *scroll)),
                _ => None,
            })
            .expect("placeholder Hint painted")
    };

    let themed = Theme::light().with_type_families(&TEST_FONTS);
    let (actual_family, actual_scroll) = hint_scroll(themed, true);
    let (expected_family, expected_scroll) = hint_scroll(themed, false);
    assert_eq!(actual_family, plain());
    assert_eq!(expected_family, plain());
    assert_eq!(
        actual_scroll, expected_scroll,
        "placeholder scroll mismatch: override={actual_scroll:?}, plain={expected_scroll:?}"
    );
}

/// Review round 1 (issue #674, item 3): forced-colors chip must keep its
/// existing Standard-density height when `with_type_families` is not called.
#[test]
fn round1_forced_colors_compact_chip_keeps_existing_geometry() {
    let build = |t: &Theme| {
        t.chip_with_options_and_display_contrast(
            ChipOptions {
                id: "c",
                label: "Filter",
                accessible_name: None,
                direction: LayoutDirection::LeftToRight,
                text_scale: 1.,
                max_width: 300.,
                disabled: false,
            },
            ChipContent::Filter {
                style: ChipStyle::Flat,
                leading: None,
                selected: false,
                show_checkmark: false,
                message: (),
                trailing: None,
            },
            forced_contrast(),
        )
        .unwrap()
    };
    let height_of = |theme: Theme| {
        let mut rt = Runtime::new(App { theme, build }).unwrap();
        let _ = rt.render_extended(400., 200., &mut Metrics).unwrap();
        let id = rt.dom().by_id("c").unwrap();
        rt.computed().unwrap().nodes[id.index()].bounds.height
    };
    let standard = height_of(Theme::light());
    let compact = height_of(Theme::light().with_density(Density::Compact));
    assert_eq!(
        compact, standard,
        "forced-colors compact chip changed height without with_type_families: compact={compact}, standard={standard}"
    );
}

/// Review round 1 (issue #674, item 4): `TabBarOptions::fit_labels_for_theme`
/// must measure both tab labels and inline badges with the theme's Plain family.
#[test]
fn round1_tab_bar_fit_labels_for_theme_uses_plain_family() {
    struct FamilyWidthMetrics;
    impl FamilyWidthMetrics {
        fn char_width(style: &TextStyle) -> f32 {
            if style.family == plain() {
                12.
            } else {
                6.
            }
        }
    }
    impl TextMeasurer for FamilyWidthMetrics {
        fn measure(&mut self, text: &str, size: f32, _: Option<f32>) -> (f32, f32) {
            (text.chars().count() as f32 * size * 0.5, size * 1.5)
        }
        fn measure_text(&mut self, text: &str, style: &TextStyle, _: Option<f32>) -> (f32, f32) {
            (
                text.chars().count() as f32 * Self::char_width(style),
                style.line_height_px(),
            )
        }
    }

    let themed = Theme::light().with_type_families(&TEST_FONTS);
    let label_items = [
        surface_material::BadgedTabItem {
            item: TabItem {
                id: "t1",
                label: "AlphaBeta",
                name: None,
                icon: None,
                disabled: false,
                panel_id: "p1",
                on_select: (),
            },
            badge: surface_material::BadgeContent::Hidden,
        },
        surface_material::BadgedTabItem {
            item: TabItem {
                id: "t2",
                label: "One",
                name: None,
                icon: None,
                disabled: false,
                panel_id: "p2",
                on_select: (),
            },
            badge: surface_material::BadgeContent::Hidden,
        },
    ];
    let opts = TabBarOptions {
        id: "c",
        name: "Tabs",
        kind: TabBarKind::Primary,
        layout: TabBarLayout::Fixed,
        direction: LayoutDirection::LeftToRight,
        available_width: 220.,
        text_scale: 1.,
        selected: Some("t1"),
        activation: TabActivation::Automatic,
    };
    let default_fit = opts
        .fit_labels(&label_items, &mut FamilyWidthMetrics)
        .unwrap();
    let themed_fit = opts
        .fit_labels_for_theme(&themed, &label_items, &mut FamilyWidthMetrics)
        .unwrap();
    assert_eq!(default_fit.layout, TabBarLayout::Fixed);
    assert_eq!(themed_fit.layout, TabBarLayout::Scrollable);

    // Inline badge width must also follow Plain.
    let badge_items = [
        surface_material::BadgedTabItem {
            item: TabItem {
                id: "t1",
                label: "Tab",
                name: None,
                icon: None,
                disabled: false,
                panel_id: "p1",
                on_select: (),
            },
            badge: surface_material::BadgeContent::Label("99999"),
        },
        surface_material::BadgedTabItem {
            item: TabItem {
                id: "t2",
                label: "Tab",
                name: None,
                icon: None,
                disabled: false,
                panel_id: "p2",
                on_select: (),
            },
            badge: surface_material::BadgeContent::Hidden,
        },
    ];
    let badge_default = opts
        .fit_labels(&badge_items, &mut FamilyWidthMetrics)
        .unwrap();
    let badge_themed = opts
        .fit_labels_for_theme(&themed, &badge_items, &mut FamilyWidthMetrics)
        .unwrap();
    assert_eq!(badge_default.layout, TabBarLayout::Fixed);
    assert_eq!(badge_themed.layout, TabBarLayout::Scrollable);
}

/// Review round 1 (issue #674, item 5): representative texts on every major
/// component must actually paint and carry the exact Brand or Plain role.
#[test]
fn round1_representative_texts_match_brand_and_plain_roles() {
    let themed = Theme::light().with_type_families(&TEST_FONTS);
    let checks: &[(&str, &[(&str, FontRole)])] = &[
        ("heading", &[("Heading", FontRole::Brand)]),
        ("text", &[("Body text", FontRole::Plain)]),
        ("status", &[("Status text", FontRole::Plain)]),
        ("text_field", &[("Value", FontRole::Plain)]),
        ("button", &[("Go", FontRole::Plain)]),
        ("button_group", &[("Left", FontRole::Plain)]),
        (
            "baseline_segmented_button",
            &[("Day", FontRole::Plain), ("Week", FontRole::Plain)],
        ),
        ("fab", &[("+", FontRole::Plain)]),
        ("extended_fab", &[("Add", FontRole::Plain)]),
        ("split_button", &[("Export", FontRole::Plain)]),
        ("checkbox", &[("Check", FontRole::Plain)]),
        ("radio", &[("Radio", FontRole::Plain)]),
        ("switch", &[("Switch", FontRole::Plain)]),
        ("standard_slider", &[("50", FontRole::Plain)]),
        ("segment", &[("Day", FontRole::Plain)]),
        ("tab", &[("Tab", FontRole::Plain)]),
        (
            "tab_bar",
            &[("One", FontRole::Plain), ("Two", FontRole::Plain)],
        ),
        ("chip", &[("Chip", FontRole::Plain)]),
        (
            "snackbar",
            &[("Saved", FontRole::Plain), ("Undo", FontRole::Plain)],
        ),
        ("badge", &[("3", FontRole::Plain)]),
        (
            "banner",
            &[
                ("Notice", FontRole::Plain),
                ("Update ready", FontRole::Plain),
                ("Update", FontRole::Plain),
            ],
        ),
        ("plain_tooltip", &[("More info", FontRole::Plain)]),
        (
            "rich_tooltip",
            &[
                ("Title", FontRole::Plain),
                ("Detailed help", FontRole::Plain),
            ],
        ),
        (
            "data_table",
            &[("Name", FontRole::Plain), ("Alpha", FontRole::Plain)],
        ),
        (
            "material_card",
            &[
                ("Card title", FontRole::Brand),
                ("Subtitle", FontRole::Plain),
                ("Supporting", FontRole::Plain),
            ],
        ),
        ("material_action_card", &[("Open", FontRole::Brand)]),
        (
            "app_bar_medium_flexible",
            &[("Inbox", FontRole::Brand), ("3 unread", FontRole::Plain)],
        ),
        ("app_bar_search_entry", &[("Search", FontRole::Plain)]),
        ("toolbar", &[("+", FontRole::Plain)]),
        ("navigation_bar_item", &[("Home", FontRole::Plain)]),
        ("flexible_navigation_bar", &[("Home", FontRole::Plain)]),
        ("navigation_rail_item", &[("Home", FontRole::Plain)]),
        (
            "wide_navigation_rail_expanded",
            &[("Inbox", FontRole::Plain)],
        ),
        ("navigation_drawer_item", &[("Home", FontRole::Plain)]),
        (
            "standard_navigation_drawer",
            &[("Mail", FontRole::Plain), ("Inbox", FontRole::Plain)],
        ),
        (
            "navigation_drawer_section_heading",
            &[("Mail", FontRole::Plain)],
        ),
        ("menu_item", &[("Copy", FontRole::Plain)]),
        (
            "menu_item_with",
            &[("Copy", FontRole::Plain), ("Ctrl+C", FontRole::Plain)],
        ),
        ("command_menu", &[("Rename", FontRole::Plain)]),
        (
            "select_open",
            &[
                ("Fruit", FontRole::Plain),
                ("Apple", FontRole::Plain),
                ("Pear", FontRole::Plain),
            ],
        ),
        ("search_overlay_opener", &[("Search", FontRole::Plain)]),
        ("search_overlay_open", &[("abc", FontRole::Plain)]),
        (
            "list_standard",
            &[
                ("Row", FontRole::Plain),
                ("Support", FontRole::Plain),
                ("Over", FontRole::Plain),
            ],
        ),
        (
            "basic_dialog",
            &[
                ("Delete?", FontRole::Brand),
                ("This cannot be undone.", FontRole::Plain),
                ("Delete", FontRole::Plain),
                ("Cancel", FontRole::Plain),
            ],
        ),
        (
            "basic_dialog_with_confirm",
            &[
                ("Save?", FontRole::Brand),
                ("Changes will be written.", FontRole::Plain),
                ("Save", FontRole::Plain),
                ("Cancel", FontRole::Plain),
            ],
        ),
        (
            "full_screen_dialog",
            &[("New event", FontRole::Brand), ("Save", FontRole::Plain)],
        ),
        ("side_sheet", &[("Filters", FontRole::Brand)]),
        (
            "date_picker_calendar",
            &[
                ("Select date", FontRole::Plain),
                ("2024-02-15", FontRole::Brand),
                ("15", FontRole::Plain),
                ("OK", FontRole::Plain),
                ("Cancel", FontRole::Plain),
            ],
        ),
        (
            "date_range_picker_calendar",
            &[("Feb 15", FontRole::Brand), ("Save", FontRole::Plain)],
        ),
        (
            "docked_date_picker",
            &[("2024", FontRole::Plain), ("15", FontRole::Plain)],
        ),
        (
            "time_input",
            &[
                (":", FontRole::Brand),
                ("HH", FontRole::Plain),
                ("MM", FontRole::Plain),
                ("AM", FontRole::Plain),
                ("OK", FontRole::Plain),
                ("Cancel", FontRole::Plain),
            ],
        ),
        (
            "time_dial",
            &[
                (":", FontRole::Brand),
                ("AM", FontRole::Plain),
                ("OK", FontRole::Plain),
                ("Cancel", FontRole::Plain),
            ],
        ),
        (
            "time_scroll",
            &[
                (":", FontRole::Brand),
                ("AM", FontRole::Plain),
                ("OK", FontRole::Plain),
                ("Cancel", FontRole::Plain),
            ],
        ),
        (
            "scroll_field",
            &[("Month", FontRole::Plain), ("6", FontRole::Brand)],
        ),
        (
            "outlined_text_field_empty",
            &[("Label", FontRole::Plain), ("Helper", FontRole::Plain)],
        ),
        (
            "outlined_text_field_value",
            &[
                ("Label", FontRole::Plain),
                ("Typed", FontRole::Plain),
                ("Helper", FontRole::Plain),
            ],
        ),
    ];
    let components = themed_components();
    let mut failures = Vec::new();
    // Every entry in `themed_components()` (except `fab_menu`, which has a
    // dedicated retained-motion test below) must have role assertions.
    for (name, _) in &components {
        if *name != "fab_menu" && !checks.iter().any(|(checked, _)| checked == name) {
            failures.push(format!("{name}: missing from role checks"));
        }
    }
    for (name, expected) in checks {
        let (_, build) = components
            .iter()
            .find(|(n, _)| n == name)
            .unwrap_or_else(|| panic!("missing component {name}"));
        let ops = painted_text(themed, *build);
        for (text, role) in *expected {
            let matches: Vec<_> = ops.iter().filter(|(t, _)| t == text).collect();
            if matches.is_empty() {
                failures.push(format!(
                    "{name}: expected text {text:?} missing from {ops:?}"
                ));
            } else if matches.iter().any(|(_, f)| *f != role.family()) {
                failures.push(format!(
                    "{name}: text {text:?} expected {:?}, got {matches:?}",
                    role.family()
                ));
            }
        }
    }
    for (name, build) in pure_graphic_components() {
        let ops = painted_text(themed, build);
        let non_empty: Vec<_> = ops.iter().filter(|(t, _)| !t.is_empty()).collect();
        if !non_empty.is_empty() {
            failures.push(format!(
                "{name}: listed as pure graphic but painted text {non_empty:?}"
            ));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Review round 2 (issue #674, item 1): open `fab_menu` with retained motion
/// and room above the anchor so the visible `m1-label` paints with Plain.
#[test]
fn round2_fab_menu_open_paints_visible_label_with_plain_font() {
    struct FabMenuApp {
        theme: Theme,
        motion: FabMenuMotion,
    }
    impl Application for FabMenuApp {
        type Message = ();
        fn update(&mut self, _: ()) {}
        fn observes_frame_input(&self) -> bool {
            true
        }
        fn animation_frame_with_press_detail(
            &mut self,
            frame: AnimationFrame<'_>,
            input: FrameInput<'_>,
            _: Option<&str>,
            press: Option<FramePress<'_>>,
            hovered: Option<&str>,
        ) -> InputAnimationUpdate {
            InputAnimationUpdate {
                animation: self.motion.advance(
                    &frame,
                    &input,
                    press,
                    hovered,
                    FabMenuMotionTarget {
                        id: "c",
                        open: true,
                        item_ids: &["m1"],
                    },
                ),
                suppress_touch_activation: false,
            }
        }
        fn view(&self) -> View<()> {
            let menu = self.theme.fab_menu(
                FabMenuOptions {
                    id: "c",
                    open_label: "Open",
                    close_label: "Close",
                    menu_label: "Actions",
                    presentation: FabMenuPresentation::NativeFloating,
                    appearance: FabMenuAppearance::Primary,
                    size: ExpressiveFabSize::Regular,
                    direction: LayoutDirection::LeftToRight,
                    viewport: Rect::new(0., 0., 640., 480.),
                    open: true,
                    disabled: false,
                    restore_focus_to: None,
                },
                FabMenuContent {
                    icon: icon(),
                    items: vec![FabMenuItem {
                        id: "m1",
                        label: "Compose",
                        icon: Some(icon()),
                        disabled: false,
                        on_press: (),
                    }],
                    on_toggle: (),
                    on_dismiss: (),
                },
                &self.motion,
            );
            let placed = View::new(
                Node::new(Role::Group, "").styled(
                    Style::column()
                        .width(surface::Length::Px(56.))
                        .height(surface::Length::Px(56.))
                        .fixed(surface::Insets {
                            left: surface::Length::Px(520.),
                            top: surface::Length::Px(380.),
                            ..surface::Insets::default()
                        }),
                ),
            )
            .children([menu]);
            View::new(Node::new(Role::Window, "Test")).children([placed])
        }
    }

    let run = |theme: Theme| {
        let mut rt = Runtime::new(FabMenuApp {
            theme,
            motion: FabMenuMotion::default(),
        })
        .unwrap();
        rt.set_reduced_motion(true);
        let mut frame = rt.render_extended(640., 480., &mut Metrics).unwrap();
        for t in [0., 16., 32., 48.] {
            rt.set_time(t);
            frame = rt.render_extended(640., 480., &mut Metrics).unwrap();
        }
        assert!(
            rt.dom().by_id("m1-label").is_some(),
            "visible fab menu item label m1-label must be mounted"
        );
        collect_ops(&frame)
    };

    let themed_ops = run(Theme::light().with_type_families(&TEST_FONTS));
    let compose_ops: Vec<_> = themed_ops.iter().filter(|(t, _)| t == "Compose").collect();
    assert!(
        !compose_ops.is_empty(),
        "visible Compose label must paint: {themed_ops:?}"
    );
    assert!(
        compose_ops.iter().all(|(_, f)| *f == plain()),
        "all Compose labels must use Plain: {compose_ops:?}"
    );

    let default_ops = run(Theme::light());
    assert!(
        default_ops.iter().all(|(_, f)| *f == FontFamily::Default),
        "without with_type_families, fab menu must stay Default: {default_ops:?}"
    );
}

/// Review round 2 (issue #674, item 1): docked date picker opened via
/// `ToggleCalendar` mounts the calendar popup and paints its text with Plain.
#[test]
fn round2_docked_date_picker_open_calendar_mounts_and_uses_plain() {
    let build = |t: &Theme| {
        let locale = date_locale();
        let today = CivilDate::new(2024, 2, 15).unwrap();
        let constraints = DatePickerConstraints {
            bounds: DateBounds::new(
                CivilDate::new(2020, 1, 1).unwrap(),
                CivilDate::new(2030, 12, 31).unwrap(),
            )
            .unwrap(),
            allowed_date: None,
        };
        let labels = DockedDatePickerLabels {
            input_name: "Date",
            calendar: "Calendar",
            previous_month: "Previous",
            next_month: "Next",
            choose_month: "Month",
            choose_year: "Year",
            month_name: &|m| format!("{}", m.month()),
        };
        let mut state = DockedDatePickerState::new(Some(today), today, constraints, &locale);
        let _ = state.apply(
            DockedDatePickerEvent::ToggleCalendar,
            today,
            constraints,
            &locale,
        );
        t.docked_date_picker(
            DockedDatePickerOptions {
                id: "c",
                today,
                constraints,
                locale: &locale,
                labels: &labels,
                anchor: Some(Rect::new(20., 20., 260., 56.)),
                viewport: Rect::new(0., 0., 640., 800.),
                restore_focus_to: None,
            },
            &state,
            |_| (),
        )
    };

    let mut rt = Runtime::new(App {
        theme: Theme::light().with_type_families(&TEST_FONTS),
        build,
    })
    .unwrap();
    let frame = rt.render_extended(640., 800., &mut Metrics).unwrap();
    assert!(
        rt.dom().by_id("c-year").is_some(),
        "docked date picker calendar popup year selector c-year must be mounted"
    );
    let ops = collect_ops(&frame);
    let years: Vec<_> = ops.iter().filter(|(t, _)| t == "2024").collect();
    assert!(
        !years.is_empty() && years.iter().all(|(_, f)| *f == plain()),
        "year 2024 must paint with Plain: {years:?}"
    );
    assert!(
        ops.iter()
            .all(|(t, f)| t.is_empty() || *f != FontFamily::Default),
        "docked date picker calendar must not use Default: {ops:?}"
    );
}
