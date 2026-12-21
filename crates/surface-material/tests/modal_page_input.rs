//! Which overlays keep wheel and touch input from a page around the canvas
//! (issue 509). Dialogs, sheets and drawers do. Menus and popups do not.

use surface::{Insets, Length, Node, Rect, Role, Style, TextMeasurer};
use surface_app::{
    AnimationFrame, Application, FrameInput, FramePress, InputAnimationUpdate, Runtime, View,
};
use surface_material::{
    shape::LayoutDirection, CivilDate, DateBounds, DateInputFormat, DateInputOrder,
    DateInputSeparator, DatePickerConstraints, DatePickerLocale, DockedDatePickerEvent,
    DockedDatePickerLabels, DockedDatePickerOptions, DockedDatePickerState, FabMenuContent,
    FabMenuItem, FabMenuMotion, FabMenuMotionTarget, FabMenuOptions, FabMenuPresentation,
    FullScreenDialogOptions, MenuAnchor, SelectMeasurement, SelectOption, SelectOptions, Theme,
    VectorIcon, Weekday,
};

const WIDTH: f32 = 800.;
const HEIGHT: f32 = 600.;

struct Metrics;

impl TextMeasurer for Metrics {
    fn measure(&mut self, text: &str, size: f32, _: Option<f32>) -> (f32, f32) {
        (text.chars().count() as f32 * size * 0.6, size * 1.4)
    }
}

type Build = fn(&Theme, &FabMenuMotion) -> View<()>;

struct App {
    build: Build,
    /// The floating FAB menu measures its trigger here.
    motion: FabMenuMotion,
}

impl Application for App {
    type Message = ();

    fn update(&mut self, (): ()) {}

    fn view(&self) -> View<()> {
        let built = (self.build)(&Theme::light(), &self.motion);
        View::new(Node::new(Role::Window, "Test")).children([built])
    }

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
                    id: "fab",
                    open: true,
                    item_ids: &["one"],
                },
            ),
            suppress_touch_activation: false,
        }
    }
}

fn holds_the_page(build: Build) -> bool {
    let mut runtime = Runtime::new(App {
        build,
        motion: FabMenuMotion::new(true),
    })
    .unwrap();
    // Some overlays open after the first layout has measured their anchor.
    for frame in 0..3 {
        runtime.set_time(f64::from(frame) * 16.);
        runtime.render(WIDTH, HEIGHT, &mut Metrics).unwrap();
    }
    let opened = [
        "menu",
        "region-option-eu",
        "one",
        "docked-popup",
        "dialog",
        "full",
        "sheet",
        "drawer",
    ];
    assert!(
        opened.iter().any(|id| runtime.dom().by_id(id).is_some()),
        "the overlay did not open"
    );
    runtime.has_open_modal()
}

fn row(theme: &Theme) -> View<()> {
    theme.menu_item("item", "Item", false, ())
}

fn anchor() -> Rect {
    Rect::new(20., 20., 280., 56.)
}

fn menu(theme: &Theme, _: &FabMenuMotion) -> View<()> {
    theme.menu_at("menu", "Menu", (40., 40.), [row(theme)], ())
}

fn select(theme: &Theme, _: &FabMenuMotion) -> View<()> {
    let anchor =
        MenuAnchor::from_rect(anchor(), Rect::new(0., 0., WIDTH, HEIGHT)).expect("anchor fits");
    theme.select(
        SelectOptions::new("region", "Region").with_open(true),
        [SelectOption::new("eu", "Europe")],
        (),
        |_| (),
        (),
        &SelectMeasurement::new().with_anchor(anchor),
    )
}

fn fab_menu(theme: &Theme, motion: &FabMenuMotion, presentation: FabMenuPresentation) -> View<()> {
    let glyph = VectorIcon::new([[2., 3.], [21., 3.], [12., 22.]]).unwrap();
    theme.fab_menu(
        FabMenuOptions {
            id: "fab",
            open_label: "Open",
            close_label: "Close",
            menu_label: "Create",
            presentation,
            appearance: Default::default(),
            size: Default::default(),
            direction: LayoutDirection::LeftToRight,
            viewport: Rect::new(0., 0., WIDTH, HEIGHT),
            open: true,
            disabled: false,
            restore_focus_to: None,
        },
        FabMenuContent {
            icon: glyph,
            items: vec![FabMenuItem {
                id: "one",
                label: "One",
                icon: None,
                disabled: false,
                on_press: (),
            }],
            on_toggle: (),
            on_dismiss: (),
        },
        motion,
    )
}

fn floating_fab_menu(theme: &Theme, motion: &FabMenuMotion) -> View<()> {
    let corner = Style::column()
        .width(Length::Px(56.))
        .height(Length::Px(56.))
        .fixed(Insets {
            left: Length::Px(WIDTH - 80.),
            top: Length::Px(HEIGHT - 80.),
            ..Insets::default()
        });
    View::new(Node::new(Role::Group, "").styled(corner)).children([fab_menu(
        theme,
        motion,
        FabMenuPresentation::NativeFloating,
    )])
}

fn web_fab_menu(theme: &Theme, motion: &FabMenuMotion) -> View<()> {
    fab_menu(theme, motion, FabMenuPresentation::WebAnchored)
}

fn docked_date_picker(theme: &Theme, _: &FabMenuMotion) -> View<()> {
    let date = |day| CivilDate::new(2024, 2, day).unwrap();
    let constraints = DatePickerConstraints {
        bounds: DateBounds::new(date(1), date(29)).unwrap(),
        allowed_date: None,
    };
    let locale = DatePickerLocale {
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
    };
    let mut state = DockedDatePickerState::new(Some(date(2)), date(2), constraints, &locale);
    state.apply(
        DockedDatePickerEvent::ToggleCalendar,
        date(2),
        constraints,
        &locale,
    );
    theme.docked_date_picker(
        DockedDatePickerOptions {
            id: "docked",
            today: date(2),
            viewport: Rect::new(0., 0., WIDTH, HEIGHT),
            anchor: Some(anchor()),
            constraints,
            locale: &locale,
            labels: &DockedDatePickerLabels {
                input_name: "Date",
                calendar: "Calendar",
                previous_month: "Previous",
                next_month: "Next",
                choose_month: "Month",
                choose_year: "Year",
                month_name: &|month| month.month().to_string(),
            },
            restore_focus_to: None,
        },
        &state,
        |_| (),
    )
}

fn dialog(theme: &Theme, _: &FabMenuMotion) -> View<()> {
    theme.dialog("dialog", "Title", [], [], ())
}

fn dialog_with_menu(theme: &Theme, motion: &FabMenuMotion) -> View<()> {
    theme.dialog("dialog", "Title", [menu(theme, motion)], [], ())
}

fn full_screen_dialog(theme: &Theme, _: &FabMenuMotion) -> View<()> {
    theme
        .full_screen_dialog(
            FullScreenDialogOptions {
                id: "full",
                title: "Title",
                body_label: "Body",
                close_label: "Close",
                action_label: "Save",
                action_disabled: false,
                initial_focus: None,
                restore_focus_to: None,
                viewport: Rect::new(0., 0., WIDTH, HEIGHT),
                direction: LayoutDirection::LeftToRight,
            },
            View::new(Node::new(Role::Group, "Body")),
            (),
            (),
        )
        .expect("the viewport fits")
}

fn bottom_sheet(theme: &Theme, _: &FabMenuMotion) -> View<()> {
    theme.modal_bottom_sheet("sheet", "Sheet", [row(theme)], ())
}

fn drawer(theme: &Theme, _: &FabMenuMotion) -> View<()> {
    theme.modal_navigation_drawer("drawer", "Drawer", [row(theme)], ())
}

#[test]
fn dialogs_sheets_and_drawers_keep_the_page_input() {
    for (name, build) in [
        ("dialog", dialog as Build),
        ("menu in a dialog", dialog_with_menu),
        ("full-screen dialog", full_screen_dialog),
        ("bottom sheet", bottom_sheet),
        ("drawer", drawer),
    ] {
        assert!(holds_the_page(build), "{name}");
    }
}

#[test]
fn menus_and_popups_leave_the_page_input() {
    let kept: Vec<_> = [
        ("menu", menu as Build),
        ("select", select),
        ("floating FAB menu", floating_fab_menu),
        ("web FAB menu", web_fab_menu),
        ("docked date picker", docked_date_picker),
    ]
    .into_iter()
    .filter(|(_, build)| holds_the_page(*build))
    .map(|(name, _)| name)
    .collect();
    assert!(kept.is_empty(), "these keep the page input: {kept:?}");
}
