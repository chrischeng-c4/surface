//! Issue 653: a scrollbar is painted in the `foreground` of the node that
//! clips. Every Material component that scrolls inside must give that node the
//! content color of the surface under the bar, in light, dark and forced
//! colors. A bar must also stay off the content.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use surface::{
    scrollbar_layout, Color, Insets, Length, Node, NodeId, PaintOp, Rect, Role, ScrollbarPaint,
    Style, TextMeasurer,
};
use surface_app::{
    AnimationFrame, Application, DisplayContrast, Event, FrameInput, FramePress,
    InputAnimationUpdate, ModalDismissal, Runtime, SystemColorPair, SystemContrastColors, View,
};
use surface_material::{
    shape::LayoutDirection, AdaptiveNavigationScaffoldOptions, AppBarSearchContent,
    AppBarSearchOptions, BaselineSegmentedButtonOptions, BaselineSegmentedItem,
    BaselineSegmentedSelection, BasicDialogContent, BasicDialogOptions, BottomSheetContent,
    BottomSheetHeights, BottomSheetOptions, BottomSheetPresentation, ButtonGroupAppearance,
    ButtonGroupItem, ButtonGroupKind, ButtonGroupOptions, ButtonGroupOverflow,
    ButtonGroupSelection, ButtonGroupShape, ButtonGroupSize, ButtonGroupWidth, ChoiceState,
    CivilDate, CommandMenuEntry, CommandMenuItem, CommandMenuMeasurement, CommandMenuOptions,
    DataTableColumn, DataTableOptions, DataTableRow, DateBounds, DateInputFormat, DateInputOrder,
    DateInputSeparator, DatePickerConstraints, DatePickerLabels, DatePickerLayout,
    DatePickerLocale, DatePickerMode, DatePickerOptions, DatePickerSession, DateRangeConstraints,
    DateRangeMode, DateRangePickerLabels, DateRangePickerOptions, DateRangePickerSession, Density,
    DialMode, DialState, DockedDatePickerLabels, DockedDatePickerOptions, DockedDatePickerState,
    FabMenuAppearance, FabMenuContent, FabMenuItem, FabMenuMotion, FabMenuMotionTarget,
    FabMenuOptions, FabMenuPresentation, FullScreenDialogOptions, MenuAnchor, MenuAtOptions,
    ModalNavigationDrawerOptions, ModalWideNavigationRailOptions, NavigationBarDestination,
    NavigationDrawerItem, NavigationRailItem, ScrollFieldModalOptions, ScrollFieldPopupOptions,
    SearchOverlayContent, SearchOverlayOptions, SearchStyle, SelectMeasurement, SelectOption,
    SelectOptions, SideSheetContent, SideSheetEdge, SideSheetOptions, SideSheetPresentation,
    SideSheetStyle, SplitButtonAppearance, SplitButtonContent, SplitButtonLeading, SplitButtonMenu,
    SplitButtonMenuItem, SplitButtonMotion, SplitButtonOptions, SplitButtonSize,
    StandardNavigationDrawerOptions, TabActivation, TabBarKind, TabBarLayout, TabBarMotion,
    TabBarOptions, TabItem, Theme, TimeDialLabels, TimeDialOptions, TimeInputLabels,
    TimeInputLocale, TimeInputOptions, TimeInputPresentation, TimeInputSession, TimeOfDay,
    TimeScrollLabels, TimeScrollMode, TimeScrollOptions, TimeScrollState, TooltipOptions,
    TooltipSide, VectorIcon, VerticalCommandMenuGroup, VerticalMenuPalette, Weekday,
    WideNavigationRailMode,
};

struct Metrics;
impl TextMeasurer for Metrics {
    fn measure(&mut self, text: &str, size: f32, width: Option<f32>) -> (f32, f32) {
        let natural = text.chars().count() as f32 * size * 0.6;
        let width = width.unwrap_or(natural).max(1.);
        let lines = (natural / width).ceil().max(1.);
        (natural.min(width), size * 1.5 * lines)
    }
}

const CANVAS: SystemColorPair = SystemColorPair {
    background: Color(1, 2, 3, 255),
    foreground: Color(240, 241, 242, 255),
};
const BUTTON: SystemColorPair = SystemColorPair {
    background: Color(10, 11, 12, 255),
    foreground: Color(220, 221, 222, 255),
};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    Light,
    Dark,
    Forced,
}
const MODES: [Mode; 3] = [Mode::Light, Mode::Dark, Mode::Forced];

#[derive(Clone)]
struct Cx {
    mode: Mode,
    viewport: (f32, f32),
    measurement: CommandMenuMeasurement,
    motions: std::rc::Rc<std::cell::RefCell<Motions>>,
}

/// The motion state that the split button and the FAB menu read their anchor
/// from.
struct Motions {
    split: SplitButtonMotion,
    fab: FabMenuMotion,
}

impl Cx {
    /// The theme of a component that takes the system colors as an argument.
    fn theme(&self) -> Theme {
        match self.mode {
            Mode::Light => Theme::light(),
            Mode::Dark | Mode::Forced => Theme::dark(),
        }
    }
    /// The theme of a component with no such argument.
    fn plain(&self) -> Theme {
        match self.mode {
            Mode::Forced => Theme::from_forced_colors(
                (CANVAS.background, CANVAS.foreground),
                (BUTTON.background, BUTTON.foreground),
                true,
            ),
            _ => self.theme(),
        }
    }
    fn system(&self) -> Option<SystemContrastColors> {
        (self.mode == Mode::Forced).then(|| SystemContrastColors::new(CANVAS, BUTTON, BUTTON))
    }
    fn contrast(&self) -> DisplayContrast {
        self.system()
            .map_or(DisplayContrast::Normal, DisplayContrast::Forced)
    }
    fn screen(&self) -> Rect {
        Rect::new(0., 0., self.viewport.0, self.viewport.1)
    }
}

#[derive(Clone, Copy)]
enum Ink {
    OnSurface,
    Tooltip,
    Vibrant,
}

impl Ink {
    fn color(self, cx: &Cx) -> Color {
        let colors = cx.plain().colors;
        match (self, cx.mode) {
            (Ink::Tooltip, _) => colors.inverse_on_surface,
            // An accent surface keeps its own content color. Under forced
            // colors it is the button face, so that color is `ButtonText`.
            (Ink::Vibrant, _) => colors.on_tertiary_container,
            (_, Mode::Forced) => CANVAS.foreground,
            (Ink::OnSurface, _) => colors.on_surface,
        }
    }
}

type Build = Box<dyn Fn(&Cx) -> View<()>>;

struct Case {
    name: &'static str,
    viewport: (f32, f32),
    ink: Ink,
    /// Scroll nodes that must really scroll, so a case cannot pass by not
    /// overflowing.
    ids: &'static [&'static str],
    /// Clipping nodes that no window size here makes overflow. Their color
    /// is read by ID all the same.
    still: &'static [&'static str],
    /// The component is the root, so it gets the size of the window.
    root: bool,
    build: Build,
}

fn case(
    name: &'static str,
    viewport: (f32, f32),
    ids: &'static [&'static str],
    build: impl Fn(&Cx) -> View<()> + 'static,
) -> Case {
    Case {
        name,
        viewport,
        ink: Ink::OnSurface,
        ids,
        still: &[],
        root: false,
        build: Box::new(build),
    }
}

impl Case {
    fn still(mut self, ids: &'static [&'static str]) -> Self {
        self.still = ids;
        self
    }
    fn root(mut self) -> Self {
        self.root = true;
        self
    }
    fn ink(mut self, ink: Ink) -> Self {
        self.ink = ink;
        self
    }
}

struct App {
    cx: Cx,
    root: bool,
    build: std::rc::Rc<Build>,
}

impl Application for App {
    type Message = ();
    fn update(&mut self, _: ()) {}
    fn view(&self) -> View<()> {
        // A bounded height, so a component that is in the flow can overflow.
        if self.root {
            return (self.build)(&self.cx);
        }
        let window = Style::column().height(Length::Px(self.cx.viewport.1));
        View::new(Node::new(Role::Window, "Test").styled(window)).children([(self.build)(&self.cx)])
    }
    fn animation_frame_with_press_detail(
        &mut self,
        frame: AnimationFrame<'_>,
        input: FrameInput<'_>,
        pressed: Option<&str>,
        press: Option<FramePress<'_>>,
        hovered: Option<&str>,
    ) -> InputAnimationUpdate {
        let mut update = self.cx.measurement.advance("menu", "trigger", &frame);
        let motions = &mut *self.cx.motions.borrow_mut();
        let split = motions
            .split
            .advance("split", &frame, &input, pressed, true);
        let items = names("item", 6);
        let fab = motions.fab.advance(
            &frame,
            &input,
            press,
            hovered,
            FabMenuMotionTarget {
                id: "fab",
                open: true,
                item_ids: &items,
            },
        );
        update.rebuild |= split.rebuild | fab.rebuild;
        update.request_next |= split.request_next | fab.request_next;
        InputAnimationUpdate {
            animation: update,
            suppress_touch_activation: false,
        }
    }
}

fn run(build: std::rc::Rc<Build>, mode: Mode, viewport: (f32, f32), root: bool) -> Runtime<App> {
    let mut runtime = Runtime::new(App {
        cx: Cx {
            mode,
            viewport,
            measurement: CommandMenuMeasurement::default(),
            motions: std::rc::Rc::new(std::cell::RefCell::new(Motions {
                split: SplitButtonMotion::new(true),
                fab: FabMenuMotion::new(true),
            })),
        },
        build,
        root,
    })
    .unwrap();
    for _ in 0..5 {
        runtime
            .render_extended(viewport.0, viewport.1, &mut Metrics)
            .unwrap();
    }
    runtime
}

/// Every node that has a scrollbar.
fn scrollers(runtime: &Runtime<App>) -> Vec<NodeId> {
    let computed = runtime.computed().expect("layout");
    let metrics = ScrollbarPaint::default().metrics;
    runtime
        .dom()
        .iter()
        .map(|(id, _)| id)
        .filter(|id| scrollbar_layout(runtime.dom(), computed, *id, metrics).is_some())
        .collect()
}

fn label(runtime: &Runtime<App>, id: NodeId) -> String {
    let node = runtime.dom().get(id).unwrap();
    match node.stable_id() {
        Some(stable) => stable.to_owned(),
        None => {
            let parent = node
                .parent()
                .and_then(|parent| runtime.dom().get(parent).unwrap().stable_id());
            format!("(no id, {:?}, child of {parent:?})", node.role())
        }
    }
}

// ---- content ----

fn lines(count: usize) -> Vec<View<()>> {
    (0..count)
        .map(|i| {
            View::new(
                Node::new(Role::Text, "A body line")
                    .id(format!("line-{i}"))
                    .text("A body line")
                    .styled(Style::column().height(Length::Px(56.)).shrink(0.)),
            )
        })
        .collect()
}

fn tall() -> View<()> {
    View::new(
        Node::new(Role::Group, "").styled(Style::column().height(Length::Px(2000.)).shrink(0.)),
    )
}

fn column(id: &str) -> View<()> {
    View::new(Node::new(Role::Group, "").id(id).styled(Style::column())).children(lines(30))
}

fn names(prefix: &str, count: usize) -> Vec<&'static str> {
    (0..count)
        .map(|i| &*Box::leak(format!("{prefix}-{i}").into_boxed_str()))
        .collect()
}

fn icon() -> VectorIcon {
    VectorIcon::new([[2., 2.], [22., 2.], [12., 22.]]).unwrap()
}

fn entries() -> Vec<CommandMenuEntry<'static, ()>> {
    names("item", 30)
        .into_iter()
        .map(|id| {
            CommandMenuEntry::Item(CommandMenuItem {
                id,
                label: "Command",
                leading_icon: Some(icon()),
                trailing_icon: Some(icon()),
                disabled: false,
                on_press: (),
            })
        })
        .collect()
}

fn anchored_options(direction: LayoutDirection) -> CommandMenuOptions<'static> {
    CommandMenuOptions {
        id: "menu",
        label: "Commands",
        trigger_id: "trigger",
        open: true,
        direction,
        preferred_width: 240.,
        restore_focus_to: None,
    }
}

fn rail_items(count: usize) -> Vec<View<()>> {
    let icon = icon();
    let theme = Theme::light();
    names("dest", count)
        .into_iter()
        .map(|id| {
            theme.navigation_rail_item_with_icon(NavigationRailItem {
                id,
                label: "Place",
                accessible_name: id,
                icon: &icon,
                state: ChoiceState::default(),
                message: (),
            })
        })
        .collect()
}

fn drawer_items(theme: &Theme, colors: Option<SystemContrastColors>) -> Vec<View<()>> {
    let icon = icon();
    names("dest", 20)
        .into_iter()
        .map(|id| {
            let item = NavigationDrawerItem {
                id,
                label: "Place",
                accessible_name: id,
                icon: &icon,
                direction: LayoutDirection::LeftToRight,
                state: ChoiceState::default(),
                message: (),
            };
            match colors {
                Some(c) => theme.navigation_drawer_item_with_system_colors(item, c),
                None => theme.navigation_drawer_item_with_icon(item),
            }
        })
        .collect()
}

// ---- dates and times ----

fn date(year: u16, month: u8, day: u8) -> CivilDate {
    CivilDate::new(year, month, day).unwrap()
}

fn constraints() -> DatePickerConstraints<'static> {
    DatePickerConstraints {
        bounds: DateBounds::new(date(1, 1, 1), date(9999, 12, 31)).unwrap(),
        allowed_date: None,
    }
}

fn locale() -> DatePickerLocale<'static> {
    DatePickerLocale {
        direction: LayoutDirection::LeftToRight,
        first_weekday: Weekday::Sunday,
        input_format: DateInputFormat {
            order: DateInputOrder::YearMonthDay,
            separator: DateInputSeparator::Slash,
        },
        format_hint: "YYYY/MM/DD",
        weekday_short: ["M", "T", "W", "T", "F", "S", "S"],
        weekday_full: ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
        month_title: &|month| format!("{}-{}", month.year(), month.month()),
        date_headline: &|value| value.to_string(),
        date_name: &|value| value.to_string(),
        error_text: &|error| format!("{error:?}"),
    }
}

const DATE_LABELS: DatePickerLabels<'static> = DatePickerLabels {
    title: "Select date",
    input_name: "Date",
    previous_month: "Previous",
    next_month: "Next",
    choose_year: "Year",
    edit_mode: "Input",
    calendar_mode: "Calendar",
    confirm: "OK",
    cancel: "Cancel",
    save: "Save",
    close: "Close",
};

const DOCKED_LABELS: DockedDatePickerLabels<'static> = DockedDatePickerLabels {
    input_name: "Date",
    calendar: "Calendar",
    previous_month: "Previous",
    next_month: "Next",
    choose_month: "Month",
    choose_year: "Year",
    month_name: &|month| format!("{}", month.month()),
};

const TIME_LABELS: TimeInputLabels<'static> = TimeInputLabels {
    hour: "Hour",
    minute: "Minute",
    period: "Period",
    hour_hint: "Hour",
    minute_hint: "Minute",
    confirm: "OK",
    cancel: "Cancel",
    error_text: &|_, _, _| "Invalid".into(),
};

const SCROLL_LABELS: TimeScrollLabels<'static> = TimeScrollLabels {
    use_input: "Input",
    use_scroll: "Scroll",
    unfit: "No room",
    unset: "Unset",
};

const DIAL_LABELS: TimeDialLabels<'static> = TimeDialLabels {
    use_input: "Input",
    use_dial: "Dial",
    unfit: "No room",
    value_name: &|_, digits, _| digits.into(),
};

fn time_locale() -> TimeInputLocale<'static> {
    TimeInputLocale::new("AM", "PM", ":")
}

fn time_session() -> TimeInputSession {
    TimeInputSession::new(
        TimeOfDay::new(9, 30),
        surface_material::ClockFormat::TwelveHour,
        time_locale(),
    )
}

fn time_options(cx: &Cx) -> TimeInputOptions<'static> {
    TimeInputOptions {
        id: "time",
        title: "Select time",
        labels: &TIME_LABELS,
        locale: time_locale(),
        direction: LayoutDirection::LeftToRight,
        presentation: TimeInputPresentation::Modal,
        viewport: cx.screen(),
        disabled: false,
        restore_focus_to: None,
    }
}

// ---- cases ----

fn dialog_options<'a>(cx: &Cx, direction: LayoutDirection) -> BasicDialogOptions<'a> {
    BasicDialogOptions {
        id: "d",
        label: "Rename",
        heading: Some("Rename"),
        supporting: Some("Supporting text"),
        icon: None,
        window_size: cx.viewport,
        preferred_width: 360.,
        direction,
        dismissal: ModalDismissal::EscapeOrOutside,
        alert: false,
        initial_focus: None,
        restore_focus_to: Some("opener"),
    }
}

fn basic_dialog(cx: &Cx, direction: LayoutDirection, body: usize) -> View<()> {
    cx.theme()
        .basic_dialog_with_display_contrast(
            dialog_options(cx, direction),
            BasicDialogContent {
                extra: lines(body),
                confirm: ("Save", ()),
                cancel: Some(("Cancel", ())),
                on_dismiss: (),
            },
            cx.contrast(),
        )
        .expect("dialog")
}

fn command_menu_at(cx: &Cx, direction: LayoutDirection) -> View<()> {
    cx.plain().command_menu_at(
        MenuAtOptions::new("menu", "Commands", (20., 20.))
            .with_viewport(cx.viewport.0, cx.viewport.1)
            .with_direction(direction),
        entries(),
        (),
    )
}

fn anchored_menu(cx: &Cx, direction: LayoutDirection, density: Density) -> View<()> {
    let theme = cx.theme().with_density(density);
    let trigger = theme.button("trigger", "Open", ());
    theme.command_menu_with_display_contrast(
        anchored_options(direction),
        cx.contrast(),
        trigger,
        entries(),
        (),
        &cx.measurement,
    )
}

fn vertical_menu(cx: &Cx, palette: VerticalMenuPalette) -> View<()> {
    let theme = cx.plain();
    let trigger = theme.button("trigger", "Open", ());
    theme.vertical_command_menu(
        anchored_options(LayoutDirection::LeftToRight),
        palette,
        trigger,
        [VerticalCommandMenuGroup {
            id: "group",
            label: None,
            items: names("item", 30)
                .into_iter()
                .map(|id| CommandMenuItem {
                    id,
                    label: "Command",
                    leading_icon: None,
                    trailing_icon: None,
                    disabled: false,
                    on_press: (),
                })
                .collect(),
        }],
        (),
        &cx.measurement,
    )
}

fn pickers() -> Vec<Case> {
    let mut cases = Vec::new();
    for (name, mode) in [
        ("date picker, year", DatePickerMode::Year),
        ("date picker, calendar", DatePickerMode::Calendar),
    ] {
        cases.push(
            case(name, (320., 420.), &["picker-body"], move |cx| {
                let session = DatePickerSession::new(
                    Some(date(2024, 2, 28)),
                    date(2024, 2, 29),
                    constraints(),
                    &locale(),
                    mode,
                );
                let options = DatePickerOptions {
                    id: "picker",
                    today: date(2024, 2, 29),
                    constraints: constraints(),
                    locale: &locale(),
                    labels: &DATE_LABELS,
                    layout: DatePickerLayout::Adaptive,
                    viewport: cx.screen(),
                    restore_focus_to: None,
                };
                match cx.system() {
                    Some(c) => {
                        cx.theme()
                            .date_picker_with_system_colors(options, &session, |_| (), c)
                    }
                    None => cx.theme().date_picker(options, &session, |_| ()),
                }
            })
            .still(&["picker"]),
        );
    }
    // A narrow picker scrolls its month grid sideways.
    cases.push(case(
        "date picker, narrow grid",
        (260., 640.),
        &["picker-grid-scroll"],
        |cx| {
            let session = DatePickerSession::new(
                None,
                date(2024, 2, 29),
                constraints(),
                &locale(),
                DatePickerMode::Calendar,
            );
            let options = DatePickerOptions {
                id: "picker",
                today: date(2024, 2, 29),
                constraints: constraints(),
                locale: &locale(),
                labels: &DATE_LABELS,
                layout: DatePickerLayout::Adaptive,
                viewport: cx.screen(),
                restore_focus_to: None,
            };
            match cx.system() {
                Some(c) => cx
                    .theme()
                    .date_picker_with_system_colors(options, &session, |_| (), c),
                None => cx.theme().date_picker(options, &session, |_| ()),
            }
        },
    ));
    cases.push(
        case("docked date picker", (320., 300.), &["docked-body"], |cx| {
            let mut state = DockedDatePickerState::new(
                Some(date(2024, 2, 28)),
                date(2024, 2, 29),
                constraints(),
                &locale(),
            );
            state.apply(
                surface_material::DockedDatePickerEvent::ToggleCalendar,
                date(2024, 2, 29),
                constraints(),
                &locale(),
            );
            let options = DockedDatePickerOptions {
                id: "docked",
                today: date(2024, 2, 29),
                viewport: cx.screen(),
                anchor: Some(Rect::new(16., 16., 280., 56.)),
                constraints: constraints(),
                locale: &locale(),
                labels: &DOCKED_LABELS,
                restore_focus_to: None,
            };
            match cx.system() {
                Some(c) => {
                    cx.theme()
                        .docked_date_picker_with_system_colors(options, &state, |_| (), c)
                }
                None => cx.theme().docked_date_picker(options, &state, |_| ()),
            }
        })
        .still(&["docked-header"]),
    );
    cases.push(
        case("date range picker", (320., 420.), &["range-body"], |cx| {
            let policy = DateRangeConstraints {
                dates: constraints(),
                allowed_span: None,
            };
            let session = DateRangePickerSession::new(
                None,
                date(2024, 2, 29),
                policy,
                &locale(),
                DateRangeMode::Calendar,
            );
            let labels = DateRangePickerLabels {
                title: "Range",
                start: "Start",
                end: "End",
                edit_mode: "Input",
                calendar_mode: "Calendar",
                save: "Save",
                close: "Close",
                previous_month: "Previous",
                next_month: "Next",
                calendar: "Calendar",
                summary: &|start, end| format!("{start:?} {end:?}"),
                day_name: &|date, _| date.to_string(),
                pair_error: &|error| format!("{error:?}"),
            };
            let loc = locale();
            let options = DateRangePickerOptions {
                id: "range",
                today: date(2024, 2, 29),
                constraints: policy,
                locale: &loc,
                labels: &labels,
                viewport: cx.screen(),
                restore_focus_to: None,
            };
            match cx.system() {
                Some(c) => {
                    cx.theme()
                        .date_range_picker_with_system_colors(options, &session, |_| (), c)
                }
                None => cx.theme().date_range_picker(options, &session, |_| ()),
            }
        })
        .still(&["range"]),
    );
    cases.push(case("time input", (320., 220.), &["time-body"], |cx| {
        let session = time_session();
        match cx.system() {
            Some(c) => {
                cx.theme()
                    .time_input_with_system_colors(time_options(cx), &session, |_| (), c)
            }
            None => cx.theme().time_input(time_options(cx), &session, |_| ()),
        }
    }));
    cases.push(case(
        "time input, baseline",
        (320., 220.),
        &["time-body"],
        |cx| {
            let session = time_session();
            match cx.system() {
                Some(c) => cx.theme().time_input_baseline_with_system_colors(
                    time_options(cx),
                    2.,
                    &session,
                    |_| (),
                    c,
                ),
                None => cx
                    .theme()
                    .time_input_baseline(time_options(cx), 2., &session, |_| ()),
            }
        },
    ));
    cases.push(case("time scroll", (320., 200.), &["time-body"], |cx| {
        let state = TimeScrollState::new(time_session(), TimeScrollMode::Scroll, true);
        let options = TimeScrollOptions {
            input: time_options(cx),
            labels: &SCROLL_LABELS,
            text_scale: 1.,
        };
        match cx.system() {
            Some(c) => cx
                .theme()
                .time_scroll_with_system_colors(options, &state, |_| (), c),
            None => cx.theme().time_scroll(options, &state, |_| ()),
        }
    }));
    // The wheels and, with system colors, their lanes.
    for (name, still) in [
        (
            "time scroll, wheels",
            &["time-hour-wheel", "time-minute-wheel"] as &[&str],
        ),
        (
            "time scroll, lanes, forced",
            &["time-hour-wheel-lane", "time-minute-wheel-lane"],
        ),
    ] {
        cases.push(
            case(name, (320., 360.), &[], |cx| {
                let state = TimeScrollState::new(time_session(), TimeScrollMode::Scroll, true);
                let options = TimeScrollOptions {
                    input: time_options(cx),
                    labels: &SCROLL_LABELS,
                    text_scale: 1.,
                };
                match cx.system() {
                    Some(c) => {
                        cx.theme()
                            .time_scroll_with_system_colors(options, &state, |_| (), c)
                    }
                    None => cx.theme().time_scroll(options, &state, |_| ()),
                }
            })
            .still(still),
        );
    }
    for (name, baseline) in [("time dial", false), ("time dial, baseline", true)] {
        cases.push(
            case(name, (360., 800.), &[], move |cx| {
                let state = DialState::new(time_session(), DialMode::Dial, true);
                let options = TimeDialOptions {
                    input: time_options(cx),
                    labels: &DIAL_LABELS,
                    text_scale: 1.,
                };
                let theme = cx.theme();
                match (cx.system(), baseline) {
                    (Some(c), true) => {
                        theme.time_dial_baseline_with_system_colors(options, &state, |_| (), c)
                    }
                    (Some(c), false) => {
                        theme.time_dial_with_system_colors(options, &state, |_| (), c)
                    }
                    (None, true) => theme.time_dial_baseline(options, &state, |_| ()),
                    (None, false) => theme.time_dial(options, &state, |_| ()),
                }
            })
            .still(&["time-dial-controls"]),
        );
    }
    cases
}

fn cases() -> Vec<Case> {
    use LayoutDirection::LeftToRight as Ltr;
    let mut cases = vec![
        case("basic dialog", (400., 360.), &["d-body"], |cx| {
            basic_dialog(cx, Ltr, 20)
        }),
        case("command menu at a point", (400., 300.), &["menu"], |cx| {
            command_menu_at(cx, Ltr)
        }),
        case("anchored command menu", (400., 300.), &["menu"], |cx| {
            anchored_menu(cx, Ltr, Density::Standard)
        }),
        case(
            "vertical menu, standard",
            (400., 300.),
            &["menu-viewport"],
            |cx| vertical_menu(cx, VerticalMenuPalette::Standard),
        ),
        case(
            "vertical menu, vibrant",
            (400., 300.),
            &["menu-viewport"],
            |cx| vertical_menu(cx, VerticalMenuPalette::Vibrant),
        )
        .ink(Ink::Vibrant),
        case("menu_at", (400., 300.), &["m"], |cx| {
            let theme = cx.plain();
            let items: Vec<_> = names("item", 30)
                .into_iter()
                .map(|id| theme.menu_item(id, "Row", false, ()))
                .collect();
            theme.menu_at("m", "Menu", (20., 20.), items, ())
        }),
        case("dialog", (400., 300.), &["d"], |cx| {
            cx.plain().dialog("d", "Title", lines(20), [], ())
        }),
        case("dialog_with", (400., 300.), &["d"], |cx| {
            cx.plain()
                .dialog_with("d", None, "Title", "Text", lines(20), [], ())
        }),
        case("modal bottom sheet (components)", (400., 300.), &[], |cx| {
            cx.plain().modal_bottom_sheet("s", "Sheet", lines(30), ())
        })
        .still(&["s"]),
        case("navigation rail, forced", (400., 200.), &["rail"], |cx| {
            let items = rail_items(12);
            match cx.system() {
                Some(c) => cx
                    .theme()
                    .navigation_rail_with_system_colors("rail", "Rail", items, c),
                // The rail clips only with system colors.
                None => View::new(Node::new(Role::Group, "").id("rail")),
            }
        })
        .root(),
        case("page", (400., 300.), &["surface-page"], |cx| {
            cx.plain().page(lines(20))
        })
        .root(),
        case("full screen dialog", (360., 400.), &["f-body"], |cx| {
            let options = FullScreenDialogOptions {
                id: "f",
                title: "Title",
                body_label: "Body",
                close_label: "Close",
                action_label: "Save",
                action_disabled: false,
                initial_focus: None,
                restore_focus_to: None,
                viewport: cx.screen(),
                direction: Ltr,
            };
            cx.theme()
                .full_screen_dialog_with_display_contrast(
                    options,
                    column("contents"),
                    (),
                    (),
                    cx.contrast(),
                )
                .expect("full screen dialog")
        }),
        case(
            "bottom sheet layout",
            (400., 400.),
            &["sheet-content"],
            |cx| {
                let options = BottomSheetOptions {
                    id: "sheet",
                    title: "Sheet",
                    handle_label: "Resize",
                    close_label: "Close",
                    restore_focus_to: "opener",
                    presentation: BottomSheetPresentation::Standard,
                    heights: BottomSheetHeights::new(200., 300.),
                };
                let placed =
                    options.with_placement(surface_material::BottomSheetPlacement::Attached);
                let placed = match cx.system() {
                    Some(c) => placed.with_system_colors(c),
                    None => placed,
                };
                cx.theme().bottom_sheet_layout_with_placement(
                    placed,
                    surface_material::BottomSheetState::Expanded,
                    BottomSheetContent {
                        body: View::new(Node::new(Role::Group, "")),
                        panel: column("contents"),
                        on_toggle: (),
                        on_dismiss: (),
                    },
                )
            },
        )
        .still(&["sheet"]),
        case("side sheet", (600., 300.), &["side-content"], |cx| {
            let options = SideSheetOptions {
                id: "side",
                title: "Sheet",
                close_label: "Close",
                restore_focus_to: "opener",
                presentation: SideSheetPresentation::Modal,
                style: SideSheetStyle::Docked,
                edge: SideSheetEdge::End,
                direction: Ltr,
            };
            cx.theme().side_sheet_with_motion_and_display_contrast(
                options,
                true,
                &surface_material::SideSheetMotion::new(true),
                SideSheetContent {
                    body: View::new(Node::new(Role::Group, "")),
                    panel: column("contents"),
                    on_dismiss: (),
                },
                cx.contrast(),
                |_, _| (),
            )
        })
        .still(&["side"]),
        case(
            "modal navigation drawer",
            (600., 300.),
            &["nav-navigation"],
            |cx| {
                let options = ModalNavigationDrawerOptions {
                    id: "nav",
                    name: "Drawer",
                    navigation_name: "Places",
                    close_name: "Close",
                    direction: Ltr,
                };
                let theme = cx.theme();
                let items = drawer_items(&theme, cx.system());
                match cx.system() {
                    Some(c) => {
                        theme.modal_navigation_drawer_with_system_colors(options, items, (), c)
                    }
                    None => theme.modal_navigation_drawer_with_direction(options, items, ()),
                }
            },
        ),
        case(
            "standard navigation drawer",
            (600., 300.),
            &["drawer"],
            |cx| {
                let options = StandardNavigationDrawerOptions {
                    id: "drawer",
                    navigation_name: "Places",
                    headline: Some("Places"),
                    direction: Ltr,
                };
                let theme = cx.theme();
                let items = drawer_items(&theme, cx.system());
                match cx.system() {
                    Some(c) => {
                        theme.standard_navigation_drawer_sheet_with_system_colors(options, items, c)
                    }
                    None => theme.standard_navigation_drawer_sheet(options, items),
                }
            },
        ),
        case(
            "wide navigation rail",
            (600., 300.),
            &["wide-scroll"],
            |cx| {
                let theme = cx.theme();
                let mode = WideNavigationRailMode::Collapsed;
                match cx.system() {
                    Some(c) => theme.scrollable_wide_navigation_rail_with_system_colors(
                        "wide",
                        "Rail",
                        mode,
                        None,
                        rail_items(12),
                        c,
                    ),
                    None => theme.scrollable_wide_navigation_rail(
                        "wide",
                        "Rail",
                        mode,
                        None,
                        rail_items(12),
                    ),
                }
            },
        )
        .root(),
        case(
            "modal wide navigation rail",
            (600., 300.),
            &["wm-navigation"],
            |cx| {
                let options = ModalWideNavigationRailOptions {
                    id: "wm",
                    name: "Rail",
                    navigation_name: "Places",
                    close_name: "Close",
                    direction: Ltr,
                };
                let theme = cx.theme();
                match cx.system() {
                    Some(c) => theme.modal_wide_navigation_rail_with_system_colors(
                        options,
                        rail_items(12),
                        (),
                        c,
                    ),
                    None => theme.modal_wide_navigation_rail(options, rail_items(12), ()),
                }
            },
        ),
        case(
            "adaptive navigation scaffold",
            (900., 300.),
            &["scaffold-content"],
            |cx| {
                let icon = icon();
                let items = names("dest", 4).into_iter().map(|id| NavigationRailItem {
                    id,
                    label: "Place",
                    accessible_name: id,
                    icon: &icon,
                    state: ChoiceState::default(),
                    message: (),
                });
                cx.plain()
                    .adaptive_navigation_scaffold(
                        AdaptiveNavigationScaffoldOptions {
                            id: "scaffold",
                            navigation_id: "scaffold-nav",
                            name: "Places",
                            available_width: 900.,
                            available_height: 300.,
                            direction: Ltr,
                        },
                        column("contents"),
                        items,
                    )
                    .expect("scaffold")
            },
        ),
        case(
            "adaptive navigation scaffold, bar contrast",
            (400., 300.),
            &["scaffold-content"],
            |cx| {
                let icon = icon();
                let items = names("dest", 4)
                    .into_iter()
                    .map(|id| NavigationBarDestination {
                        item: NavigationRailItem {
                            id,
                            label: "Place",
                            accessible_name: id,
                            icon: &icon,
                            state: ChoiceState::default(),
                            message: (),
                        },
                        selected_icon: None,
                        badge: None,
                    });
                cx.theme()
                    .adaptive_navigation_scaffold_with_bar_contrast(
                        AdaptiveNavigationScaffoldOptions {
                            id: "scaffold",
                            navigation_id: "scaffold-nav",
                            name: "Places",
                            available_width: 400.,
                            available_height: 300.,
                            direction: Ltr,
                        },
                        column("contents"),
                        items,
                        cx.system(),
                    )
                    .expect("scaffold")
            },
        ),
        case("select", (400., 200.), &["region-menu"], |cx| {
            let anchor =
                MenuAnchor::from_rect(Rect::new(20., 20., 280., 56.), cx.screen()).unwrap();
            cx.plain().select(
                SelectOptions::new("region", "Region").with_open(true),
                names("item", 30)
                    .into_iter()
                    .map(|id| SelectOption::new(id, "Region")),
                (),
                |_| (),
                (),
                &SelectMeasurement::new().with_anchor(anchor),
            )
        }),
        case("search overlay", (400., 300.), &["search-results"], |cx| {
            let options = SearchOverlayOptions {
                id: "search",
                open: true,
                title: "Search",
                input_label: "Query",
                placeholder: None,
                results_label: "Results",
                back_label: "Back",
                clear_label: "Clear",
                query: "",
                style: SearchStyle::Contained,
                direction: Ltr,
                viewport: cx.screen(),
                anchor: Some(Rect::new(16., 16., 360., 56.)),
                preferred_docked_height: None,
                restore_focus_to: None,
                results_status: None,
            };
            cx.theme()
                .search_overlay_with_display_contrast(
                    options,
                    SearchOverlayContent {
                        results: column("contents"),
                        first_result: None,
                        on_submit: (),
                        on_clear: (),
                        on_close: (),
                    },
                    |_| (),
                    cx.contrast(),
                )
                .expect("search overlay")
        }),
        case("app bar search", (400., 300.), &["bar-results"], |cx| {
            cx.plain().app_bar_search_view(
                AppBarSearchOptions {
                    id: "bar",
                    title: "Search",
                    input_label: "Query",
                    close_label: "Close",
                    clear_label: "Clear",
                    query: "",
                    direction: Ltr,
                },
                AppBarSearchContent {
                    results: column("contents"),
                    on_close: (),
                    on_clear: (),
                },
                |_| (),
            )
        }),
        case("scroll field popup", (400., 300.), &["popup-body"], |cx| {
            let options = ScrollFieldPopupOptions {
                id: "popup",
                label: "Custom",
                body_id: "popup-body",
                close_id: "popup-close",
                close_label: "Close",
                restore_focus_to: "opener",
                anchor: Rect::new(20., 20., 120., 48.),
                viewport: cx.screen(),
                direction: Ltr,
                preferred_size: (280., 240.),
            };
            cx.plain()
                .scroll_field_popup(options, tall(), ())
                .expect("popup")
        }),
        case("scroll field modal", (400., 300.), &["modal-body"], |cx| {
            let options = ScrollFieldModalOptions {
                id: "modal",
                label: "Custom",
                body_label: "Values",
                cancel_label: "Cancel",
                save_label: "Save",
                initial_focus: None,
                restore_focus_to: Some("opener"),
                viewport: cx.screen(),
                direction: Ltr,
                preferred_size: (280., 260.),
                minimum_body_height: 80.,
                text_scale: 1.,
            };
            cx.plain()
                .scroll_field_modal(options, tall(), (), ())
                .expect("modal")
        }),
        case("split button menu", (400., 200.), &["split-menu"], |cx| {
            let options = SplitButtonOptions {
                id: "split",
                size: SplitButtonSize::Small,
                appearance: SplitButtonAppearance::Filled,
                direction: Ltr,
                available_width: 300.,
                open: true,
                leading_disabled: false,
                trailing_disabled: false,
                restore_focus_to: None,
            };
            let content = SplitButtonContent {
                leading: SplitButtonLeading::Text("Export"),
                trailing_label: "Options",
                on_primary: (),
                on_toggle: (),
                menu: Some(SplitButtonMenu {
                    label: "Formats",
                    on_dismiss: (),
                    items: names("item", 20)
                        .into_iter()
                        .map(|id| SplitButtonMenuItem {
                            id,
                            label: "Format",
                            icon: None,
                            disabled: false,
                            on_press: (),
                        })
                        .collect(),
                }),
            };
            let motions = cx.motions.borrow();
            match cx.system() {
                Some(c) => {
                    cx.theme()
                        .split_button_with_system_colors(options, content, &motions.split, c)
                }
                None => cx.theme().split_button(options, content, &motions.split),
            }
        }),
        case(
            "button group strip",
            (200., 200.),
            &["group-viewport"],
            |cx| button_group(cx, false),
        ),
        case(
            "button group overflow menu",
            (300., 200.),
            &["group-menu"],
            |cx| button_group(cx, true),
        ),
        case("baseline segmented button", (200., 200.), &["seg"], |cx| {
            let ids = names("seg", 5);
            let items = ids.iter().map(|id| BaselineSegmentedItem {
                id,
                label: Some("A long segment"),
                name: None,
                icon: None,
                disabled: false,
                on_activate: (),
            });
            cx.plain()
                .baseline_segmented_button(
                    BaselineSegmentedButtonOptions {
                        id: "seg",
                        name: "Segments",
                        available_width: 200.,
                        direction: Ltr,
                        text_scale: 1.,
                        selection: BaselineSegmentedSelection::Single(ids[0]),
                    },
                    items,
                )
                .expect("segmented button")
        }),
        case("scrollable tab bar", (300., 200.), &["tabs-scroll"], |cx| {
            let items =
                names("tab", 10)
                    .into_iter()
                    .zip(names("panel", 10))
                    .map(|(id, panel_id)| TabItem {
                        id,
                        label: "A long tab label",
                        name: None,
                        icon: None,
                        disabled: false,
                        panel_id,
                        on_select: (),
                    });
            cx.theme()
                .tab_bar_with_display_contrast(
                    TabBarOptions {
                        id: "tabs",
                        name: "Tabs",
                        kind: TabBarKind::Primary,
                        layout: TabBarLayout::Scrollable,
                        direction: Ltr,
                        available_width: 300.,
                        text_scale: 1.,
                        selected: Some("tab-0"),
                        activation: TabActivation::Manual,
                    },
                    items,
                    &TabBarMotion::default(),
                    |_| (),
                    cx.contrast(),
                )
                .expect("tab bar")
        }),
        case("fab menu", (360., 240.), &["fab-list"], |cx| {
            let options = FabMenuOptions {
                id: "fab",
                open_label: "Open",
                close_label: "Close",
                menu_label: "Create",
                presentation: FabMenuPresentation::NativeFloating,
                appearance: FabMenuAppearance::Primary,
                size: surface_material::ExpressiveFabSize::Regular,
                direction: Ltr,
                viewport: cx.screen(),
                open: true,
                disabled: false,
                restore_focus_to: None,
            };
            let content = FabMenuContent {
                icon: icon(),
                items: names("item", 6)
                    .into_iter()
                    .map(|id| FabMenuItem {
                        id,
                        label: "Create",
                        icon: Some(icon()),
                        disabled: false,
                        on_press: (),
                    })
                    .collect(),
                on_toggle: (),
                on_dismiss: (),
            };
            let motions = cx.motions.borrow();
            let fab = match cx.system() {
                Some(c) => {
                    cx.theme()
                        .fab_menu_with_system_colors(options, content, &motions.fab, c)
                }
                None => cx.theme().fab_menu(options, content, &motions.fab),
            };
            // The list opens above its button, so the button is at the bottom.
            let corner = Style::column().fixed(Insets {
                left: Length::Px(cx.viewport.0 - 72.),
                top: Length::Px(cx.viewport.1 - 72.),
                ..Insets::default()
            });
            View::new(Node::new(Role::Group, "").styled(corner)).children([fab])
        }),
        case("rich tooltip", (360., 160.), &["tip-content"], |cx| {
            let theme = cx.plain();
            let action = theme.button("tip-action", "Action", ());
            theme.rich_tooltip(tooltip_options(cx), Some(action))
        }),
        // Not interactive, so its scroll node has no ID.
        case("plain tooltip", (360., 160.), &[], |cx| {
            cx.plain().plain_tooltip(tooltip_options(cx))
        })
        .ink(Ink::Tooltip),
        case("data table", (500., 300.), &["table"], |cx| {
            let columns = ["a", "b", "c"].map(|id| DataTableColumn::new(id, id).with_width(160.));
            let rows = names("row", 30)
                .into_iter()
                .map(|id| DataTableRow::new(id, ["one", "two", "three"]));
            cx.plain()
                .data_table(DataTableOptions::new("table", "Table"), columns, rows)
        })
        .root(),
    ];
    cases.extend(pickers());
    cases
}

fn button_group(cx: &Cx, menu: bool) -> View<()> {
    let ids = names("g", 12);
    let items = ids.iter().map(|id| ButtonGroupItem {
        id,
        label: "A long button",
        icon: None,
        icon_only: false,
        appearance: None,
        width: if menu {
            ButtonGroupWidth::Intrinsic
        } else {
            ButtonGroupWidth::Fixed(100.)
        },
        toggle: false,
        disabled: false,
        on_press: (),
    });
    let options = ButtonGroupOptions {
        id: "group",
        name: "Group",
        kind: if menu {
            ButtonGroupKind::Standard
        } else {
            ButtonGroupKind::Connected
        },
        size: ButtonGroupSize::Small,
        shape: ButtonGroupShape::Round,
        direction: LayoutDirection::LeftToRight,
        selection: ButtonGroupSelection::Single {
            selected: None,
            required: false,
        },
        available_width: cx.viewport.0,
        appearance: ButtonGroupAppearance::Filled,
    };
    let overflow = menu.then_some(ButtonGroupOverflow {
        label: "More",
        open: true,
        on_toggle: (),
        on_dismiss: (),
    });
    let motion = surface_material::ButtonGroupMotion::default();
    match cx.system() {
        Some(c) => cx
            .theme()
            .button_group_with_system_colors(options, items, &motion, overflow, c),
        None => cx.theme().button_group(options, items, &motion, overflow),
    }
}

fn tooltip_options(cx: &Cx) -> TooltipOptions<'static> {
    TooltipOptions {
        id: "tip",
        text: Box::leak("A long tooltip text. ".repeat(60).into_boxed_str()),
        title: None,
        anchor: Rect::new(100., 60., 48., 48.),
        viewport: cx.screen(),
        preferred: TooltipSide::Below,
        direction: LayoutDirection::LeftToRight,
        caret: false,
        restore_focus_to: "opener",
        measured_size: Some((200., 400.)),
    }
}

#[test]
fn every_scrollbar_has_the_content_color_of_its_surface() {
    let mut failures = Vec::new();
    for case in cases() {
        let build = std::rc::Rc::new(case.build);
        for mode in MODES {
            // The classic rail scrolls only with system colors.
            if case.name.ends_with(", forced") && mode != Mode::Forced {
                continue;
            }
            let runtime = run(build.clone(), mode, case.viewport, case.root);
            let cx = runtime.app().cx.clone();
            let expected = case.ink.color(&cx);
            let found = scrollers(&runtime);
            let where_ = format!("{} / {mode:?}", case.name);
            if found.is_empty() && case.still.is_empty() {
                failures.push(format!("{where_}: nothing scrolls"));
            }
            for id in case.ids {
                if !found.iter().any(|node| label(&runtime, *node) == *id) {
                    failures.push(format!("{where_}: `{id}` does not scroll"));
                }
            }
            let still = case.still.iter().map(|key| {
                let id = by_id(&runtime, key);
                assert!(runtime.dom().get(id).unwrap().style().clip, "{key}");
                id
            });
            for id in found.iter().copied().chain(still) {
                let actual = runtime.dom().get(id).unwrap().style().foreground;
                // The lane of a wheel is on the highlight color.
                let expected =
                    if mode == Mode::Forced && label(&runtime, id).ends_with("-wheel-lane") {
                        BUTTON.foreground
                    } else {
                        expected
                    };
                if (actual.0, actual.1, actual.2) != (expected.0, expected.1, expected.2) {
                    failures.push(format!(
                        "{where_}: `{}` paints its bar {actual:?}, expected {expected:?}",
                        label(&runtime, id)
                    ));
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} wrong places:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// The places that clip in each source. A new one must get a case above and
/// the color, or only trim, and then be counted here. `clip` rows only trim
/// motion, ripples, glyphs or a node that moves by its own state.
const CLIPS: &[(&str, usize, &str)] = &[
    (
        "adaptive_navigation_scaffold.rs",
        1,
        "scroll areas with cases",
    ),
    ("app_bar.rs", 2, "trim"),
    (
        "app_bar_search.rs",
        2,
        "scroll areas with cases; the rest trim",
    ),
    (
        "baseline_segmented_button.rs",
        3,
        "scroll areas with cases; the rest trim",
    ),
    (
        "basic_dialog.rs",
        2,
        "scroll areas with cases; the rest trim",
    ),
    (
        "bottom_sheet.rs",
        3,
        "scroll areas with cases; the rest trim",
    ),
    (
        "button_group.rs",
        2,
        "scroll areas with cases; the rest trim",
    ),
    ("card.rs", 1, "trim"),
    ("carousel.rs", 2, "trim"),
    ("carousel_layout.rs", 1, "trim"),
    (
        "command_menu.rs",
        1,
        "scroll areas with cases; the rest trim",
    ),
    (
        "command_menu/vertical.rs",
        1,
        "scroll areas with cases; the rest trim",
    ),
    ("components.rs", 6, "scroll areas with cases; the rest trim"),
    ("data_table.rs", 1, "scroll areas with cases"),
    (
        "date_picker.rs",
        2,
        "scroll areas with cases; the rest trim",
    ),
    (
        "date_picker/calendar_view.rs",
        3,
        "scroll areas with cases; the rest trim",
    ),
    (
        "date_range_picker.rs",
        2,
        "scroll areas with cases; the rest trim",
    ),
    ("divider.rs", 1, "trim"),
    (
        "docked_date_picker.rs",
        3,
        "scroll areas with cases; the rest trim",
    ),
    ("extended_fab.rs", 4, "trim"),
    ("fab_menu.rs", 3, "scroll areas with cases; the rest trim"),
    ("flexible_navigation_bar.rs", 1, "trim"),
    (
        "full_screen_dialog.rs",
        4,
        "scroll areas with cases; the rest trim",
    ),
    ("full_screen_dialog/motion.rs", 1, "trim"),
    ("icon.rs", 1, "trim"),
    ("lib.rs", 1, "scroll areas with cases"),
    ("list.rs", 2, "trim"),
    ("list/expansion.rs", 2, "trim"),
    ("loading_indicator.rs", 2, "trim"),
    (
        "navigation_drawer.rs",
        3,
        "scroll areas with cases; the rest trim",
    ),
    ("outlined_text_field.rs", 4, "trim"),
    ("progress_indicator/circular.rs", 1, "trim"),
    ("progress_indicator/linear.rs", 1, "trim"),
    ("scroll_field.rs", 1, "trim"),
    (
        "scroll_field/modal.rs",
        2,
        "scroll areas with cases; the rest trim",
    ),
    (
        "scroll_field/popup.rs",
        1,
        "scroll areas with cases; the rest trim",
    ),
    (
        "search_overlay.rs",
        2,
        "scroll areas with cases; the rest trim",
    ),
    ("select.rs", 1, "scroll areas with cases; the rest trim"),
    ("side_sheet.rs", 4, "scroll areas with cases; the rest trim"),
    ("snackbar.rs", 1, "trim"),
    (
        "split_button.rs",
        1,
        "scroll areas with cases; the rest trim",
    ),
    (
        "standard_navigation_drawer.rs",
        2,
        "scroll areas with cases; the rest trim",
    ),
    ("standard_slider/inset_icon.rs", 1, "trim"),
    ("tab_bar.rs", 1, "scroll areas with cases; the rest trim"),
    ("tab_bar/page_swipe.rs", 1, "trim"),
    ("time_dial.rs", 2, "scroll areas with cases; the rest trim"),
    ("time_input.rs", 3, "scroll areas with cases; the rest trim"),
    (
        "time_input/baseline.rs",
        1,
        "scroll areas with cases; the rest trim",
    ),
    (
        "time_scroll.rs",
        4,
        "scroll areas with cases; the rest trim",
    ),
    ("toolbar.rs", 2, "trim"),
    ("toolbar_motion.rs", 1, "trim"),
    ("tooltip.rs", 1, "scroll areas with cases; the rest trim"),
    ("tooltip_motion.rs", 1, "trim"),
    ("vector_icon.rs", 1, "trim"),
    (
        "wide_navigation_rail.rs",
        4,
        "scroll areas with cases; the rest trim",
    ),
    ("wide_navigation_rail/item_motion.rs", 1, "trim"),
];

#[test]
fn every_place_that_clips_is_accounted_for() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = BTreeMap::new();
    clips(&root, &root, &mut found);
    let expected: BTreeMap<String, usize> = CLIPS
        .iter()
        .map(|(file, count, _)| (file.to_string(), *count))
        .collect();
    assert_eq!(found, expected);
}

fn clips(root: &Path, dir: &Path, found: &mut BTreeMap<String, usize>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            if name != "tests" {
                clips(root, &path, found);
            }
        } else if name.ends_with(".rs") && !name.ends_with("tests.rs") {
            let count = std::fs::read_to_string(&path)
                .unwrap()
                .lines()
                .filter(|line| line.contains(".clip(") || line.contains("clip ="))
                .count();
            if count > 0 {
                let relative = path.strip_prefix(root).unwrap();
                found.insert(relative.to_string_lossy().replace('\\', "/"), count);
            }
        }
    }
}

// ---- the focus ring of a panel ----

#[test]
fn every_panel_shows_its_focus_ring_for_the_keyboard_only() {
    let mut failures = BTreeSet::new();
    let mut panels = 0;
    for case in cases() {
        let runtime = run(
            std::rc::Rc::new(case.build),
            Mode::Dark,
            case.viewport,
            case.root,
        );
        for (id, node) in runtime.dom().iter() {
            if matches!(node.role(), Role::Dialog | Role::Menu) {
                panels += 1;
                if !node.uses_keyboard_focus_feedback() {
                    failures.insert(format!("{}: `{}`", case.name, label(&runtime, id)));
                }
            }
        }
    }
    assert!(panels > 20, "only {panels} panels");
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A panel with nothing to focus inside takes the focus itself.
#[test]
fn a_click_on_a_panel_leaves_no_ring_and_the_keyboard_keeps_it() {
    let dialog: fn(&Cx) -> View<()> = |cx| cx.theme().dialog("p", "Title", lines(1), [], ());
    let sheet: fn(&Cx) -> View<()> = |cx| cx.theme().modal_bottom_sheet("p", "Sheet", lines(1), ());
    let drawer: fn(&Cx) -> View<()> = |cx| {
        cx.theme()
            .modal_navigation_drawer("p", "Places", lines(1), ())
    };
    for (name, build) in [("dialog", dialog), ("sheet", sheet), ("drawer", drawer)] {
        for mode in [Mode::Light, Mode::Dark] {
            let size = (600., 400.);
            let mut runtime = run(std::rc::Rc::new(Box::new(build)), mode, size, false);
            let ringed = |runtime: &mut Runtime<App>| {
                let panel = bounds(runtime, by_id(runtime, "p"));
                runtime
                    .render(size.0, size.1, &mut Metrics)
                    .unwrap()
                    .ops
                    .iter()
                    .any(|op| {
                        matches!(op, PaintOp::Stroke { rect, .. }
                            | PaintOp::ShapeStroke { rect, .. } if *rect == panel)
                    })
            };
            assert_eq!(runtime.focused(), Some("p"), "{name} {mode:?}");
            assert!(ringed(&mut runtime), "{name} {mode:?}: no keyboard ring");
            let panel = bounds(&runtime, by_id(&runtime, "p"));
            let (x, y) = (panel.x + 4., panel.y + panel.height - 4.);
            runtime.dispatch(Event::PointerDown { x, y }).unwrap();
            runtime.dispatch(Event::PointerUp { x, y }).unwrap();
            assert_eq!(runtime.focused(), Some("p"), "{name} {mode:?}");
            assert!(!ringed(&mut runtime), "{name} {mode:?}: ring after a click");
        }
    }
}

// ---- the space under the bar ----

fn bounds(runtime: &Runtime<App>, id: NodeId) -> Rect {
    runtime.computed().unwrap().nodes[id.index()].bounds
}

fn by_id(runtime: &Runtime<App>, key: &str) -> NodeId {
    runtime.dom().by_id(key).unwrap_or_else(|| panic!("{key}"))
}

fn descendants(runtime: &Runtime<App>, id: NodeId, out: &mut Vec<NodeId>) {
    for child in runtime.dom().children(id) {
        out.push(child);
        descendants(runtime, child, out);
    }
}

/// The content of `scroller` that reaches into the track of its vertical bar.
/// With `text_only`, only nodes that show text or an icon count, because a row
/// may reach under the bar.
fn under_the_bar(runtime: &Runtime<App>, scroller: &str, text_only: bool) -> Vec<String> {
    let scroller = by_id(runtime, scroller);
    let track = scrollbar_layout(
        runtime.dom(),
        runtime.computed().unwrap(),
        scroller,
        ScrollbarPaint::default().metrics,
    )
    .and_then(|layout| layout.vertical)
    .expect("a vertical bar")
    .track;
    let mut nodes = Vec::new();
    descendants(runtime, scroller, &mut nodes);
    let mut checked = 0;
    let found = nodes
        .into_iter()
        .filter(|id| {
            // Text, and icons: leaves with text, or with an icon box.
            let rect = bounds(runtime, *id);
            !text_only
                || runtime.dom().children(*id).next().is_none()
                    && (runtime.dom().get(*id).unwrap().text_value().is_some()
                        || rect.width == rect.height && (1. ..=24.).contains(&rect.width))
        })
        .inspect(|_| checked += 1)
        .filter_map(|id| {
            let rect = bounds(runtime, id);
            let right = rect.x + rect.width;
            (rect.width > 0. && right > track.x + 0.01).then(|| {
                format!(
                    "`{}` ends at {right}, the track starts at {}",
                    label(runtime, id),
                    track.x
                )
            })
        })
        .collect::<Vec<_>>();
    assert!(checked > 5, "only {checked} nodes checked");
    found
}

const DIRECTIONS: [LayoutDirection; 2] =
    [LayoutDirection::LeftToRight, LayoutDirection::RightToLeft];

fn space(direction: LayoutDirection, viewport: (f32, f32), body: usize) -> Runtime<App> {
    let build: Build = Box::new(move |cx| basic_dialog(cx, direction, body));
    run(std::rc::Rc::new(build), Mode::Dark, viewport, false)
}

#[test]
fn a_scrolling_basic_dialog_keeps_its_content_off_the_bar() {
    let mut failures = Vec::new();
    for direction in DIRECTIONS {
        let runtime = space(direction, (400., 360.), 20);
        failures.extend(
            under_the_bar(&runtime, "d-body", false)
                .into_iter()
                .map(|failure| format!("{direction:?}: {failure}")),
        );
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The room for the bar comes from the side padding of the dialog: the content
/// keeps its place and width.
#[test]
fn the_content_of_a_short_basic_dialog_does_not_move() {
    for direction in DIRECTIONS {
        let runtime = space(direction, (800., 600.), 1);
        let dialog = bounds(&runtime, by_id(&runtime, "d"));
        for key in ["d-supporting", "line-0", "d-heading"] {
            let rect = bounds(&runtime, by_id(&runtime, key));
            assert_eq!(
                (rect.x, rect.width),
                (dialog.x + 24., dialog.width - 48.),
                "{key} {direction:?}"
            );
        }
    }
}

/// An absolute child with `right: 0` ends where the content ends, and makes no
/// horizontal bar.
#[test]
fn an_absolute_child_of_a_basic_dialog_keeps_its_place() {
    for direction in DIRECTIONS {
        let build: Build = Box::new(move |cx| {
            let pin = Style::column()
                .absolute(Insets {
                    right: Length::Px(0.),
                    top: Length::Px(0.),
                    ..Insets::default()
                })
                .width(Length::Px(20.))
                .height(Length::Px(20.));
            let mut extra = lines(1);
            extra.push(View::new(Node::new(Role::Group, "").id("pin").styled(pin)));
            cx.theme()
                .basic_dialog_with_display_contrast(
                    dialog_options(cx, direction),
                    BasicDialogContent {
                        extra,
                        confirm: ("Save", ()),
                        cancel: None,
                        on_dismiss: (),
                    },
                    cx.contrast(),
                )
                .expect("dialog")
        });
        let runtime = run(std::rc::Rc::new(build), Mode::Dark, (800., 600.), false);
        let dialog = bounds(&runtime, by_id(&runtime, "d"));
        let pin = bounds(&runtime, by_id(&runtime, "pin"));
        assert_eq!(
            pin.x + pin.width,
            dialog.x + dialog.width - 24.,
            "{direction:?}"
        );
        assert!(
            !scrollers(&runtime).contains(&by_id(&runtime, "d-body")),
            "{direction:?}: the body scrolls"
        );
    }
}

fn dialog_with_extra(extra: fn() -> View<()>) -> Runtime<App> {
    let build: Build = Box::new(move |cx| {
        cx.theme()
            .basic_dialog_with_display_contrast(
                dialog_options(cx, LayoutDirection::LeftToRight),
                BasicDialogContent {
                    extra: vec![extra()],
                    confirm: ("Save", ()),
                    cancel: None,
                    on_dismiss: (),
                },
                cx.contrast(),
            )
            .expect("dialog")
    });
    run(std::rc::Rc::new(build), Mode::Dark, (800., 400.), false)
}

/// Content wider than the dialog can still be scrolled to.
#[test]
fn a_wide_child_of_a_basic_dialog_scrolls_sideways() {
    let runtime = dialog_with_extra(|| {
        let style = Style::column()
            .width(Length::Px(600.))
            .height(Length::Px(20.));
        View::new(Node::new(Role::Group, "").id("wide").styled(style))
    });
    assert!(scrollers(&runtime).contains(&by_id(&runtime, "d-body")));
}

/// A scroll area in the body keeps to the height of the body and scrolls by
/// itself.
#[test]
fn a_scroll_area_in_a_basic_dialog_keeps_to_the_body() {
    let runtime = dialog_with_extra(|| {
        let node = Node::new(Role::Group, "")
            .id("list")
            .shrink_to_fit_height()
            .styled(Style::column().clip(true));
        View::new(node).children(lines(60))
    });
    let body = bounds(&runtime, by_id(&runtime, "d-body"));
    let list = bounds(&runtime, by_id(&runtime, "list"));
    assert!(
        list.y + list.height <= body.y + body.height + 0.01,
        "{list:?} {body:?}"
    );
    assert!(scrollers(&runtime).contains(&by_id(&runtime, "list")));
}

#[test]
fn a_command_menu_keeps_its_text_and_icons_off_the_bar() {
    let mut failures = Vec::new();
    for direction in DIRECTIONS {
        let at: Build = Box::new(move |cx| command_menu_at(cx, direction));
        let anchored: Build = Box::new(move |cx| anchored_menu(cx, direction, Density::Standard));
        for (name, build) in [("at a point", at), ("anchored", anchored)] {
            let runtime = run(std::rc::Rc::new(build), Mode::Dark, (400., 300.), false);
            failures.extend(
                under_the_bar(&runtime, "menu", true)
                    .into_iter()
                    .map(|failure| format!("{name} {direction:?}: {failure}")),
            );
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
