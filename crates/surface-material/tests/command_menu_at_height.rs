//! A command menu at a point is as high as its rows. In a window that is too
//! low for them it scrolls, and it shows that.

use surface::{Color, DisplayList, Length, Node, PaintOp, Rect, Role, Style, TextSpan, TextStyle};
use surface_app::{
    AnimationFrame, AnimationUpdate, Application, EditKey, Event, Key, KeyPress, Modifiers,
    Runtime, ScrollbarVisibility, View,
};
use surface_material::{
    shape::LayoutDirection, CommandMenuEntry, CommandMenuItem, CommandMenuMeasurement,
    CommandMenuOptions, Density, MenuAnchor, MenuAtOptions, MenuTypeahead, Theme, VectorIcon,
};
use surface_wgpu::TextSystem;

const WINDOW: (f32, f32) = (800., 600.);
/// Too low for the five rows of [`LONG`].
const LOW: (f32, f32) = (320., 184.);
const POINT: (f32, f32) = (20., 20.);
const BAR: f32 = 10.;

const PAIR: &[(&str, &str)] = &[("settings", "Workspace settings"), ("close", "Close")];
const LONG: &[(&str, &str)] = &[
    ("settings", "Workspace settings"),
    ("rename", "Rename"),
    ("duplicate", "Duplicate"),
    ("share", "Share"),
    ("close", "Close"),
];
/// The rows that the `fold` row shows.
const MORE: &[(&str, &str)] = &[
    ("rename", "Rename"),
    ("duplicate", "Duplicate"),
    ("share", "Share"),
];
const SHORT: &[(&str, &str)] = &[("open", "Open"), ("copy", "Copy"), ("close", "Close")];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Form {
    Plain,
    Typeahead,
    /// The overlay with a measured anchor, a 40 by 24 trigger at the point.
    Overlay,
}

#[derive(Clone)]
enum Message {
    Choose(&'static str),
    Nothing,
}

#[derive(Clone)]
struct App {
    form: Form,
    point: (f32, f32),
    window: (f32, f32),
    rows: &'static [(&'static str, &'static str)],
    density: Density,
    direction: LayoutDirection,
    width: f32,
    /// A row with the ID `fold` shows or hides [`MORE`].
    fold: bool,
    unfolded: bool,
    /// Each row has a trailing icon.
    icons: bool,
    chosen: Option<&'static str>,
}

impl App {
    fn new(rows: &'static [(&'static str, &'static str)]) -> Self {
        Self {
            form: Form::Plain,
            point: POINT,
            window: WINDOW,
            rows,
            density: Density::Standard,
            direction: LayoutDirection::LeftToRight,
            width: 120.,
            fold: false,
            unfolded: false,
            icons: false,
            chosen: None,
        }
    }
}

fn entry<M>(id: &'static str, label: &'static str, on_press: M) -> CommandMenuEntry<'static, M> {
    CommandMenuEntry::Item(CommandMenuItem {
        id,
        label,
        leading_icon: None,
        trailing_icon: None,
        disabled: false,
        on_press,
    })
}

impl Application for App {
    type Message = Message;

    fn update(&mut self, message: Message) {
        if let Message::Choose(id) = message {
            if id == "fold" {
                self.unfolded = !self.unfolded;
            }
            self.chosen = Some(id);
        }
    }

    fn view(&self) -> View<Message> {
        let mut options = MenuAtOptions::new("menu", "Actions", self.point);
        options.viewport = Some(self.window);
        options.preferred_width = self.width;
        options.density = Some(self.density);
        options.direction = self.direction;
        let fold = self.fold.then_some(("fold", "More"));
        let more = if self.unfolded { MORE } else { &[] };
        let entries: Vec<_> = fold
            .iter()
            .chain(self.rows)
            .chain(more)
            .map(|&(id, label)| {
                let mut entry = entry(id, label, Message::Choose(id));
                if let CommandMenuEntry::Item(item) = &mut entry {
                    item.trailing_icon = self.icons.then(|| {
                        VectorIcon::new([[3., 3.], [21., 3.], [21., 21.], [3., 21.]]).unwrap()
                    });
                }
                entry
            })
            .collect();
        let theme = Theme::dark();
        let menu = match self.form {
            Form::Plain => theme.command_menu_at(options, entries, Message::Nothing),
            Form::Typeahead => theme.command_menu_at_with_typeahead(
                options,
                entries,
                |_| Message::Nothing,
                Message::Nothing,
            ),
            Form::Overlay => theme.command_menu_overlay_with_typeahead_state(
                options,
                MenuAnchor::from_rect(
                    Rect::new(self.point.0, self.point.1, 40., 24.),
                    Rect::new(0., 0., self.window.0, self.window.1),
                ),
                entries,
                &MenuTypeahead::shared(),
                |_| Message::Nothing,
                Message::Nothing,
            ),
        };
        View::new(
            Node::new(Role::Window, "App").styled(Style::column().height(Length::Percent(1.))),
        )
        .children([menu])
    }
}

/// A runtime after one frame, and that frame.
fn start(app: App) -> (Runtime<App>, TextSystem, DisplayList) {
    let mut text = TextSystem::default();
    let window = app.window;
    let mut runtime = Runtime::new(app).unwrap();
    let list = runtime.render(window.0, window.1, &mut text).unwrap();
    (runtime, text, list)
}

fn frame(runtime: &mut Runtime<App>, text: &mut TextSystem) -> DisplayList {
    let window = runtime.app().window;
    runtime.render(window.0, window.1, text).unwrap()
}

fn bounds<A: Application>(runtime: &Runtime<A>, id: &str) -> Rect {
    let node = runtime.dom().by_id(id).unwrap();
    runtime.computed().unwrap().nodes[node.index()].bounds
}

fn assert_inside(inner: Rect, outer: Rect, what: &str) {
    assert!(
        inner.y >= outer.y - 0.01 && inner.y + inner.height <= outer.y + outer.height + 0.01,
        "{what}: {inner:?} is cut by {outer:?}"
    );
}

/// The track and the thumb that the runtime painted for a scrollbar in the
/// On Surface color of the dark theme.
fn scrollbar(list: &DisplayList) -> Vec<Rect> {
    let Color(red, green, blue, _) = Theme::dark().colors.on_surface;
    list.ops
        .iter()
        .filter_map(|op| match op {
            PaintOp::Quad {
                rect,
                radius,
                color: Color(r, g, b, _),
                ..
            } if (*r, *g, *b) == (red, green, blue) && *radius == BAR / 2. => Some(*rect),
            _ => None,
        })
        .collect()
}

#[test]
fn a_menu_with_a_wrapped_label_is_as_high_as_its_rows() {
    for form in [Form::Plain, Form::Typeahead] {
        let (runtime, _, _) = start(App {
            form,
            ..App::new(PAIR)
        });
        let menu = bounds(&runtime, "menu");
        assert!(bounds(&runtime, "settings").height > 48., "the label wraps");
        assert_eq!(menu.height, 136., "{form:?}");
        assert_inside(bounds(&runtime, "close"), menu, "the last row");
    }
}

#[test]
fn a_menu_with_a_wrapped_label_opens_above_when_its_rows_do_not_fit_below() {
    // Below the point there is room for two one-line rows (112), not for the
    // wrapped one (136).
    for form in [Form::Plain, Form::Typeahead] {
        let point = (20., 460.);
        let (runtime, _, _) = start(App {
            form,
            point,
            ..App::new(PAIR)
        });
        let menu = bounds(&runtime, "menu");
        assert!(
            menu.y + menu.height <= point.1,
            "{form:?}: {menu:?} is not above the point"
        );
        assert_inside(bounds(&runtime, "close"), menu, "the last row");
    }
}

#[test]
fn an_overlay_with_an_anchor_is_placed_with_the_height_of_its_rows() {
    let point = (20., 430.);
    let (runtime, _, _) = start(App {
        form: Form::Overlay,
        point,
        ..App::new(PAIR)
    });
    let menu = bounds(&runtime, "menu");
    assert_eq!(menu.height, 136.);
    assert!(
        menu.y + menu.height <= point.1,
        "{menu:?} is not above the trigger"
    );
}

#[test]
fn a_menu_with_one_line_for_each_entry_is_as_high_as_its_rows_at_each_density() {
    for (density, height) in [
        (Density::Standard, 160.),
        (Density::Comfortable, 144.),
        (Density::Compact, 128.),
        // Three rows of 40 and 4 above and below them.
        (Density::Dense, 128.),
    ] {
        let (runtime, _, list) = start(App {
            density,
            width: 240.,
            ..App::new(SHORT)
        });
        let menu = bounds(&runtime, "menu");
        assert_eq!(menu, Rect::new(20., 25., 240., height), "{density:?}");
        assert_inside(bounds(&runtime, "close"), menu, "the last row");
        assert!(
            scrollbar(&list).is_empty(),
            "{density:?}: it does not scroll"
        );
    }
}

#[test]
fn a_menu_in_a_low_window_shows_from_the_first_frame_that_it_scrolls() {
    for form in [Form::Plain, Form::Typeahead, Form::Overlay] {
        let (runtime, _, list) = start(App {
            form,
            window: LOW,
            ..App::new(LONG)
        });
        let menu = bounds(&runtime, "menu");
        assert_eq!((menu.y, menu.height), (8., 168.), "{form:?}");
        let bar = scrollbar(&list);
        assert_eq!(bar.len(), 2, "{form:?}: a track and a thumb");
        assert_eq!(bar[0], Rect::new(menu.x + menu.width - BAR, 8., BAR, 168.));
        // 168 of 280 are in view.
        assert!((bar[1].height - 100.8).abs() < 0.01, "{:?}", bar[1]);
        assert_eq!(bar[1].y, 8.);
    }
}

#[test]
fn the_scrollbar_of_a_menu_does_not_fade_out() {
    let (mut runtime, mut text, _) = start(App {
        window: LOW,
        ..App::new(LONG)
    });
    for time in [0., 500., 5_000.] {
        runtime.set_time(time);
        let list = frame(&mut runtime, &mut text);
        assert_eq!(scrollbar(&list).len(), 2, "at {time} ms");
    }
    assert!(!runtime.needs_frame(), "a bar at rest asks for no frames");
}

#[test]
fn an_application_that_hides_all_scrollbars_hides_the_one_of_a_menu() {
    let (mut runtime, mut text, _) = start(App {
        window: LOW,
        ..App::new(LONG)
    });
    runtime.set_scrollbar_visibility(ScrollbarVisibility::Never);
    assert!(scrollbar(&frame(&mut runtime, &mut text)).is_empty());
}

#[test]
fn the_end_key_reaches_the_last_row_of_a_menu_in_a_low_window() {
    for form in [Form::Plain, Form::Typeahead] {
        let (mut runtime, mut text, _) = start(App {
            form,
            window: LOW,
            ..App::new(LONG)
        });
        runtime
            .dispatch(Event::Edit {
                key: EditKey::End,
                extend: false,
                by_word: false,
            })
            .unwrap();
        frame(&mut runtime, &mut text);
        let list = frame(&mut runtime, &mut text);
        assert_eq!(runtime.focused(), Some("close"), "{form:?}");
        let menu = bounds(&runtime, "menu");
        assert_inside(bounds(&runtime, "close"), menu, "the focused row");
        let thumb = scrollbar(&list)[1];
        assert!(thumb.y > menu.y, "the thumb moved: {thumb:?}");
    }
}

/// The bar is 10 dp wide, and a row at Compact or Dense has 8 dp of padding.
#[test]
fn no_label_or_icon_ends_below_the_scrollbar_at_any_density() {
    for density in [
        Density::Standard,
        Density::Comfortable,
        Density::Compact,
        Density::Dense,
    ] {
        for direction in [LayoutDirection::LeftToRight, LayoutDirection::RightToLeft] {
            let (runtime, _, list) = start(App {
                window: LOW,
                density,
                direction,
                icons: true,
                ..App::new(LONG)
            });
            assert_eq!(scrollbar(&list).len(), 2, "{density:?}");
            let menu = bounds(&runtime, "menu");
            let bar_left = menu.x + menu.width - BAR;
            for id in ["settings-label", "settings-trailing"] {
                let part = bounds(&runtime, id);
                assert!(
                    part.x + part.width <= bar_left + 0.01,
                    "{density:?} {direction:?} {id}: {part:?} ends after {bar_left}"
                );
            }
        }
    }
}

#[test]
fn a_row_beside_the_scrollbar_can_be_pressed_and_no_label_ends_below_it() {
    for direction in [LayoutDirection::LeftToRight, LayoutDirection::RightToLeft] {
        let (mut runtime, mut text, _) = start(App {
            window: LOW,
            direction,
            ..App::new(LONG)
        });
        let menu = bounds(&runtime, "menu");
        let bar_left = menu.x + menu.width - BAR;
        for id in ["settings-label", "rename-label"] {
            let label = bounds(&runtime, id);
            assert!(label.x + label.width <= bar_left, "{id}: {label:?}");
        }
        let row = bounds(&runtime, "rename");
        let (x, y) = (bar_left - 1., row.y + row.height / 2.);
        runtime.dispatch(Event::PointerDown { x, y }).unwrap();
        runtime.dispatch(Event::PointerUp { x, y }).unwrap();
        frame(&mut runtime, &mut text);
        assert_eq!(runtime.app().chosen, Some("rename"), "{direction:?}");
    }
}

/// A row that folds adds and removes rows while the menu is open.
#[test]
fn the_height_follows_rows_that_a_menu_shows_and_hides_while_it_is_open() {
    for form in [Form::Plain, Form::Typeahead, Form::Overlay] {
        let (mut runtime, mut text, _) = start(App {
            form,
            fold: true,
            ..App::new(PAIR)
        });
        let closed = bounds(&runtime, "menu");
        assert_eq!(closed.height, 184., "{form:?}");
        for expected in [328., 184.] {
            let row = bounds(&runtime, "fold");
            let (x, y) = (row.x + row.width / 2., row.y + row.height / 2.);
            runtime.dispatch(Event::PointerDown { x, y }).unwrap();
            runtime.dispatch(Event::PointerUp { x, y }).unwrap();
            frame(&mut runtime, &mut text);
            assert_eq!(bounds(&runtime, "menu").height, expected, "{form:?}");
        }
    }
}

struct Anchored {
    rows: &'static [(&'static str, &'static str)],
    measurement: CommandMenuMeasurement,
}

impl Application for Anchored {
    type Message = bool;

    fn update(&mut self, unfolded: bool) {
        self.rows = if unfolded { LONG } else { PAIR };
    }

    fn animation_frame(&mut self, frame: AnimationFrame<'_>) -> AnimationUpdate {
        self.measurement.advance("menu", "trigger", &frame)
    }

    fn view(&self) -> View<bool> {
        let entries = self
            .rows
            .iter()
            .map(|&(id, label)| entry(id, label, self.rows.len() == PAIR.len()));
        let trigger = View::new(
            Node::new(Role::Button, "Actions")
                .id("trigger")
                .styled(Style::row().width(Length::Px(120.)).height(Length::Px(48.))),
        );
        let menu = Theme::dark().command_menu(
            CommandMenuOptions {
                id: "menu",
                label: "Actions",
                trigger_id: "trigger",
                open: true,
                direction: LayoutDirection::LeftToRight,
                preferred_width: 120.,
                restore_focus_to: None,
            },
            trigger,
            entries,
            false,
            &self.measurement,
        );
        View::new(
            Node::new(Role::Window, "App").styled(Style::column().height(Length::Percent(1.))),
        )
        .children([menu])
    }
}

#[test]
fn a_button_menu_with_a_measurement_follows_rows_that_come_and_go() {
    let mut text = TextSystem::default();
    let mut runtime = Runtime::new(Anchored {
        rows: PAIR,
        measurement: CommandMenuMeasurement::default(),
    })
    .unwrap();
    let mut settle = |runtime: &mut Runtime<Anchored>| {
        for _ in 0..5 {
            runtime.render(WINDOW.0, WINDOW.1, &mut text).unwrap();
        }
    };
    settle(&mut runtime);
    for (first, height) in [("settings", 136.), ("settings", 280.), ("settings", 136.)] {
        assert_eq!(bounds(&runtime, "menu").height, height);
        let row = bounds(&runtime, first);
        let (x, y) = (row.x + row.width / 2., row.y + row.height / 2.);
        runtime.dispatch(Event::PointerDown { x, y }).unwrap();
        runtime.dispatch(Event::PointerUp { x, y }).unwrap();
        settle(&mut runtime);
    }
}

/// Counts the text measurements that layout asks for.
struct Counting {
    text: TextSystem,
    calls: usize,
}

impl surface::TextMeasurer for Counting {
    fn measure(&mut self, text: &str, font_size: f32, width: Option<f32>) -> (f32, f32) {
        self.calls += 1;
        self.text.measure(text, font_size, width)
    }
    fn measure_text(&mut self, text: &str, style: &TextStyle, width: Option<f32>) -> (f32, f32) {
        self.calls += 1;
        self.text.measure_text(text, style, width)
    }
    fn measure_spans(
        &mut self,
        spans: &[TextSpan],
        style: &TextStyle,
        width: Option<f32>,
    ) -> (f32, f32) {
        self.calls += 1;
        self.text.measure_spans(spans, style, width)
    }
}

#[test]
fn a_menu_that_does_not_scroll_is_not_laid_out_again_in_later_frames() {
    let mut measurer = Counting {
        text: TextSystem::default(),
        calls: 0,
    };
    let mut runtime = Runtime::new(App {
        width: 240.,
        ..App::new(SHORT)
    })
    .unwrap();
    let mut counts = Vec::new();
    for _ in 0..3 {
        measurer.calls = 0;
        runtime.render(WINDOW.0, WINDOW.1, &mut measurer).unwrap();
        counts.push(measurer.calls);
    }
    println!("text measurements in frames 1 to 3: {counts:?}");
    assert_eq!(&counts[1..], [0, 0], "frames 2 and 3 measure nothing");
}

/// The persistent scrollbar is drawn over the right side of a row. The focus
/// ring ends beside it (issue 511).
#[test]
fn the_focus_ring_of_a_row_ends_beside_the_scrollbar() {
    for direction in [LayoutDirection::LeftToRight, LayoutDirection::RightToLeft] {
        let (mut runtime, mut text, _) = start(App {
            window: LOW,
            direction,
            ..App::new(LONG)
        });
        runtime
            .dispatch(Event::Edit {
                key: EditKey::Down,
                extend: false,
                by_word: false,
            })
            .unwrap();
        frame(&mut runtime, &mut text);
        let list = frame(&mut runtime, &mut text);
        let row = bounds(&runtime, runtime.focused().unwrap());
        let bar_left = scrollbar(&list)[0].x;
        let ring = list
            .ops
            .iter()
            .find_map(|op| match op {
                PaintOp::Stroke {
                    rect, width: 3., ..
                }
                | PaintOp::ShapeStroke {
                    rect, width: 3., ..
                } => Some(*rect),
                _ => None,
            })
            .expect("a focus ring");
        assert_eq!(ring.x, row.x, "{direction:?}");
        assert_eq!(ring.x + ring.width, bar_left, "{direction:?}");
    }
}

fn press(runtime: &mut Runtime<App>, text: &mut TextSystem, key: EditKey) {
    runtime
        .dispatch(Event::Edit {
            key,
            extend: false,
            by_word: false,
        })
        .unwrap();
    frame(runtime, text);
    frame(runtime, text);
}

fn focused_row_is_inside(runtime: &Runtime<App>, what: &str) {
    let focused = runtime.focused().expect("a focused row");
    assert_inside(bounds(runtime, focused), bounds(runtime, "menu"), what);
}

/// Left by issue 601: each way to move the focus brings a hidden row into view.
#[test]
fn arrows_home_and_typeahead_bring_a_hidden_row_into_view() {
    let (mut runtime, mut text, _) = start(App {
        form: Form::Typeahead,
        window: LOW,
        ..App::new(LONG)
    });
    for _ in 1..LONG.len() {
        press(&mut runtime, &mut text, EditKey::Down);
        focused_row_is_inside(&runtime, "after Down");
    }
    assert_eq!(runtime.focused(), Some("close"));
    press(&mut runtime, &mut text, EditKey::Home);
    assert_eq!(runtime.focused(), Some("settings"));
    focused_row_is_inside(&runtime, "after Home");
    runtime
        .key(&KeyPress::new(
            Key::Character("c".into()),
            Modifiers::default(),
        ))
        .unwrap();
    frame(&mut runtime, &mut text);
    frame(&mut runtime, &mut text);
    assert_eq!(runtime.focused(), Some("close"));
    focused_row_is_inside(&runtime, "after typing");
}

/// Left by issue 601: a window that becomes lower or higher while the menu is
/// scrolled.
#[test]
fn a_scrolled_menu_follows_a_new_window_size() {
    let (mut runtime, mut text, _) = start(App {
        window: LOW,
        ..App::new(LONG)
    });
    press(&mut runtime, &mut text, EditKey::End);
    for (window, scrolls) in [(WINDOW, false), (LOW, true)] {
        runtime.set_viewport(window.0, window.1).unwrap();
        runtime.render(window.0, window.1, &mut text).unwrap();
        let list = runtime.render(window.0, window.1, &mut text).unwrap();
        let menu = bounds(&runtime, "menu");
        if !scrolls {
            // The menu keeps the window of its options.
            assert!(menu.height <= LOW.1, "{menu:?}");
        }
        assert_eq!(scrollbar(&list).len(), 2, "{window:?}");
        focused_row_is_inside(&runtime, "after a new size");
    }
}
