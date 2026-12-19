//! `View::on_modifiers_change` and `Runtime::dispatch_modifiers` (issue #497).
//! Headless: a fixed-metric measurer, no window.
use surface::{Length, Node, Rect, Role, Style, TextMeasurer};
use surface_app::{
    Application, CursorStyle, Event, ImeEvent, Modifiers, PointerButton, PointerInput,
    PointerModifiers, PointerPhase, Runtime, View,
};

struct Metrics;
impl TextMeasurer for Metrics {
    fn measure(&mut self, text: &str, size: f32, _: Option<f32>) -> (f32, f32) {
        (text.len() as f32 * size * 0.5, size * 1.25)
    }
}

const META: Modifiers = Modifiers {
    shift: false,
    control: false,
    alt: false,
    meta: true,
};
const NONE: Modifiers = Modifiers {
    shift: false,
    control: false,
    alt: false,
    meta: false,
};
/// Inside "term", inside "term" over its child, inside "side", and nowhere.
const TERM: (f32, f32) = (150., 90.);
const CHILD: (f32, f32) = (15., 15.);
const SIDE: (f32, f32) = (20., 130.);
const EMPTY: (f32, f32) = (350., 250.);

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    Mods(&'static str, PointerModifiers),
    Raw,
    OpenModal,
    Remove,
    Disable,
}

#[derive(Default)]
struct App {
    log: Vec<(&'static str, PointerModifiers)>,
    modal: bool,
    removed: bool,
    disabled: bool,
    /// The raw handler consumes pointer events.
    raw: bool,
    /// The terminal has no stable ID.
    anonymous: bool,
    /// Both handlers return `None`.
    decline: bool,
}

fn boxed(role: Role, name: &str, width: f32, height: f32) -> Node {
    Node::new(role, name).styled(
        Style::column()
            .width(Length::Px(width))
            .height(Length::Px(height)),
    )
}

impl Application for App {
    type Message = Msg;
    fn update(&mut self, message: Msg) {
        match message {
            Msg::Mods(name, input) => self.log.push((name, input)),
            Msg::Raw => {}
            Msg::OpenModal => self.modal = true,
            Msg::Remove => self.removed = true,
            Msg::Disable => self.disabled = true,
        }
    }
    fn view(&self) -> View<Msg> {
        let mut children = Vec::new();
        if !self.removed {
            let mut node = boxed(Role::Group, "Terminal", 200., 100.);
            // A focusable node needs a stable ID.
            if !self.anonymous {
                node = node.id("term").tab_index(0);
            }
            if self.disabled {
                node = node.disabled(true);
            }
            let (raw, decline) = (self.raw, self.decline);
            let hot = self
                .log
                .last()
                .is_some_and(|(_, m)| m.position.is_some() && m.modifiers.meta);
            let mut term = View::new(node)
                .on_modifiers_change(move |m| (!decline).then_some(Msg::Mods("term", m)))
                .on_pointer_input(move |_| raw.then_some(Msg::Raw))
                .children([View::new(
                    boxed(Role::Button, "Child", 40., 20.).id("child"),
                )]);
            if hot {
                term = term.cursor(CursorStyle::Pointer);
            }
            children.push(term);
        }
        children.push(
            View::new(boxed(Role::Group, "Side", 200., 50.).id("side"))
                .on_modifiers_change(|m| Some(Msg::Mods("side", m))),
        );
        if self.modal {
            children.push(
                View::new(boxed(Role::Dialog, "Modal", 100., 50.).id("modal")).modal(Msg::Raw),
            );
        }
        View::new(Node::new(Role::Window, "App").styled(Style::column().padding(10.)))
            .children(children)
    }
}

fn render(runtime: &mut Runtime<App>) {
    runtime.render(400., 300., &mut Metrics).unwrap();
}
fn start(app: App) -> Runtime<App> {
    let mut runtime = Runtime::new(app).unwrap();
    render(&mut runtime);
    runtime
}
fn move_to(runtime: &mut Runtime<App>, (x, y): (f32, f32)) {
    runtime.dispatch(Event::PointerMove { x, y }).unwrap();
    render(runtime);
}
fn mods(runtime: &mut Runtime<App>, modifiers: Modifiers) -> bool {
    let changed = runtime.dispatch_modifiers(modifiers).unwrap();
    render(runtime);
    changed
}
fn raw(runtime: &mut Runtime<App>, phase: PointerPhase, position: (f32, f32)) {
    runtime
        .dispatch_pointer_input(PointerInput {
            phase,
            button: (phase != PointerPhase::Move).then_some(PointerButton::Primary),
            position,
            bounds: Rect::default(),
            modifiers: NONE,
            click_count: u8::from(phase == PointerPhase::Down),
        })
        .unwrap();
    render(runtime);
}
/// The calls as (node, has a position, meta held).
fn calls(runtime: &Runtime<App>) -> Vec<(&'static str, bool, bool)> {
    let log = &runtime.app().log;
    log.iter()
        .map(|(name, m)| (*name, m.position.is_some(), m.modifiers.meta))
        .collect()
}

#[test]
fn each_key_press_and_release_reaches_the_node_without_a_move() {
    let mut runtime = start(App::default());
    move_to(&mut runtime, TERM);
    let keys = [
        Modifiers {
            shift: true,
            ..NONE
        },
        Modifiers {
            control: true,
            ..NONE
        },
        Modifiers { alt: true, ..NONE },
        META,
    ];
    for key in keys {
        for state in [key, NONE] {
            assert!(mods(&mut runtime, state));
            let (name, got) = *runtime.app().log.last().unwrap();
            assert_eq!(name, "term");
            assert_eq!(got.modifiers, state);
            assert_eq!(got.position, Some(TERM));
            assert_eq!((got.bounds.x, got.bounds.y), (10., 10.));
            assert_eq!((got.bounds.width, got.bounds.height), (200., 100.));
        }
    }
    assert_eq!(runtime.app().log.len(), 8);
}

#[test]
fn an_unchanged_state_sends_nothing() {
    let mut runtime = start(App::default());
    move_to(&mut runtime, TERM);
    assert!(!mods(&mut runtime, NONE));
    assert!(mods(&mut runtime, META));
    assert!(!mods(&mut runtime, META));
    assert_eq!(calls(&runtime).len(), 1);
}

#[test]
fn blur_with_a_key_held_sends_empty_modifiers_once() {
    let mut runtime = start(App::default());
    move_to(&mut runtime, TERM);
    mods(&mut runtime, META);
    runtime.window_deactivated().unwrap();
    render(&mut runtime);
    runtime.window_deactivated().unwrap();
    // The key was released in another window.
    runtime.window_activated().unwrap();
    render(&mut runtime);
    assert!(!mods(&mut runtime, NONE));
    assert_eq!(
        calls(&runtime),
        [("term", true, true), ("term", true, false)]
    );
}

#[test]
fn blur_with_no_key_held_sends_nothing() {
    let mut runtime = start(App::default());
    move_to(&mut runtime, TERM);
    runtime.dispatch(Event::Blur).unwrap();
    assert_eq!(calls(&runtime), []);
}

#[test]
fn a_pointer_outside_or_over_another_node_calls_no_handler() {
    let mut runtime = start(App::default());
    assert!(!mods(&mut runtime, META));
    move_to(&mut runtime, EMPTY);
    assert!(!mods(&mut runtime, NONE));
    assert_eq!(calls(&runtime), []);
}

#[test]
fn entry_with_a_key_held_makes_no_call() {
    let mut runtime = start(App::default());
    mods(&mut runtime, META);
    move_to(&mut runtime, TERM);
    assert!(!mods(&mut runtime, META));
    assert_eq!(calls(&runtime), []);
}

#[test]
fn the_cursor_follows_the_update_without_a_move() {
    let mut runtime = start(App::default());
    move_to(&mut runtime, TERM);
    assert_eq!(runtime.cursor_at(TERM.0, TERM.1), CursorStyle::Default);
    mods(&mut runtime, META);
    assert_eq!(runtime.cursor_at(TERM.0, TERM.1), CursorStyle::Pointer);
    mods(&mut runtime, NONE);
    assert_eq!(runtime.cursor_at(TERM.0, TERM.1), CursorStyle::Default);
}

#[test]
fn a_call_during_composition_keeps_the_composition() {
    #[derive(Default)]
    struct Field {
        calls: usize,
        text: Vec<String>,
    }
    impl Application for Field {
        /// `None` for a modifier call, else the new text of the field.
        type Message = Option<String>;
        fn update(&mut self, message: Option<String>) {
            match message {
                Some(text) => self.text.push(text),
                None => self.calls += 1,
            }
        }
        fn view(&self) -> View<Option<String>> {
            View::new(
                Node::new(Role::TextInput, "Field").id("field").styled(
                    Style::column()
                        .width(Length::Px(200.))
                        .height(Length::Px(40.)),
                ),
            )
            .on_input(Some)
            .on_modifiers_change(|_| Some(None))
        }
    }
    let mut runtime = Runtime::new(Field::default()).unwrap();
    runtime.render(400., 300., &mut Metrics).unwrap();
    runtime
        .dispatch(Event::PointerDown { x: 5., y: 5. })
        .unwrap();
    runtime.dispatch(Event::PointerUp { x: 5., y: 5. }).unwrap();
    runtime.dispatch(Event::Ime(ImeEvent::Begin)).unwrap();
    runtime
        .dispatch(Event::Ime(ImeEvent::Preedit {
            text: "ni".into(),
            selection: None,
        }))
        .unwrap();
    runtime.render(400., 300., &mut Metrics).unwrap();
    let before = runtime.input_snapshot().unwrap().value;
    assert!(runtime.dispatch_modifiers(META).unwrap());
    runtime.render(400., 300., &mut Metrics).unwrap();
    assert_eq!(runtime.app().calls, 1);
    assert_eq!(runtime.input_snapshot().unwrap().value, before);
    runtime
        .dispatch(Event::Ime(ImeEvent::Commit("你".into())))
        .unwrap();
    assert_eq!(runtime.app().text, ["你"]);
}

#[test]
fn a_child_counts_as_over_the_node() {
    let mut runtime = start(App::default());
    move_to(&mut runtime, CHILD);
    mods(&mut runtime, META);
    move_to(&mut runtime, TERM);
    assert_eq!(calls(&runtime), [("term", true, true)]);
}

#[test]
fn a_declined_call_does_not_fall_through() {
    let mut runtime = start(App {
        decline: true,
        ..App::default()
    });
    move_to(&mut runtime, TERM);
    assert!(!mods(&mut runtime, META));
    assert_eq!(calls(&runtime), []);
}

#[test]
fn leaving_the_node_sends_one_call_with_no_position() {
    for raw_handler in [false, true] {
        let mut runtime = start(App {
            raw: raw_handler,
            ..App::default()
        });
        raw(&mut runtime, PointerPhase::Move, TERM);
        mods(&mut runtime, META);
        raw(&mut runtime, PointerPhase::Move, SIDE);
        raw(&mut runtime, PointerPhase::Move, (30., 130.));
        assert_eq!(
            calls(&runtime),
            [("term", true, true), ("term", false, true)],
            "raw handler: {raw_handler}"
        );
    }
}

#[test]
fn leaving_the_window_sends_the_call_with_no_key_held_too() {
    let mut runtime = start(App::default());
    move_to(&mut runtime, TERM);
    runtime.dispatch(Event::PointerLeave).unwrap();
    runtime.dispatch(Event::PointerLeave).unwrap();
    assert_eq!(calls(&runtime), [("term", false, false)]);
}

#[test]
fn leave_after_blur_still_arrives() {
    let mut runtime = start(App::default());
    move_to(&mut runtime, TERM);
    mods(&mut runtime, META);
    runtime.window_deactivated().unwrap();
    render(&mut runtime);
    runtime.dispatch(Event::PointerLeave).unwrap();
    assert_eq!(
        calls(&runtime),
        [
            ("term", true, true),
            ("term", true, false),
            ("term", false, false)
        ]
    );
}

#[test]
fn a_node_without_a_stable_id_gets_no_leave_call() {
    let mut runtime = start(App {
        anonymous: true,
        ..App::default()
    });
    move_to(&mut runtime, TERM);
    mods(&mut runtime, META);
    move_to(&mut runtime, EMPTY);
    assert_eq!(calls(&runtime), [("term", true, true)]);
}

#[test]
fn a_modal_that_covers_the_node_ends_in_a_leave_call() {
    let mut runtime = start(App::default());
    move_to(&mut runtime, TERM);
    runtime.queue().post(Msg::OpenModal);
    runtime.wake().unwrap();
    render(&mut runtime);
    mods(&mut runtime, META);
    assert_eq!(calls(&runtime), [("term", false, true)]);
}

#[test]
fn a_disabled_node_gets_the_leave_call_only() {
    let mut runtime = start(App::default());
    move_to(&mut runtime, TERM);
    runtime.queue().post(Msg::Disable);
    runtime.wake().unwrap();
    render(&mut runtime);
    mods(&mut runtime, META);
    mods(&mut runtime, NONE);
    assert_eq!(calls(&runtime), [("term", false, true)]);
}

#[test]
fn a_removed_node_gets_no_call() {
    let mut runtime = start(App::default());
    move_to(&mut runtime, TERM);
    runtime.queue().post(Msg::Remove);
    runtime.wake().unwrap();
    render(&mut runtime);
    mods(&mut runtime, META);
    assert!(calls(&runtime).iter().all(|call| call.0 != "term"));
}

#[test]
fn a_raw_capture_keeps_the_calls_until_release() {
    let mut runtime = start(App {
        raw: true,
        ..App::default()
    });
    raw(&mut runtime, PointerPhase::Down, TERM);
    raw(&mut runtime, PointerPhase::Move, SIDE);
    mods(&mut runtime, META);
    raw(&mut runtime, PointerPhase::Up, SIDE);
    assert_eq!(
        calls(&runtime),
        [("term", true, true), ("term", false, true)]
    );
    assert_eq!(runtime.app().log[0].1.position, Some(SIDE));
}

#[test]
fn touch_alone_makes_no_call() {
    let mut runtime = start(App::default());
    let (x, y) = TERM;
    runtime.dispatch_touch(Event::PointerDown { x, y }).unwrap();
    assert!(!mods(&mut runtime, META));
    assert_eq!(calls(&runtime), []);
}

#[test]
fn a_geometry_change_waits_for_the_next_move() {
    let mut runtime = start(App::default());
    move_to(&mut runtime, TERM);
    runtime.pointer_geometry_changed().unwrap();
    render(&mut runtime);
    assert!(!mods(&mut runtime, META));
    move_to(&mut runtime, TERM);
    assert!(mods(&mut runtime, NONE));
    assert_eq!(calls(&runtime), [("term", true, false)]);
}

#[test]
fn a_change_before_the_next_frame_still_reaches_the_node() {
    let mut runtime = start(App::default());
    move_to(&mut runtime, TERM);
    // Output arrives and rebuilds the view. No frame yet.
    runtime.queue().post(Msg::Raw);
    runtime.wake().unwrap();
    assert!(runtime.dispatch_modifiers(META).unwrap());
    assert_eq!(calls(&runtime), [("term", true, true)]);
}

#[test]
fn moves_between_frames_send_no_false_leave() {
    let mut runtime = start(App::default());
    move_to(&mut runtime, TERM);
    runtime.queue().post(Msg::Raw);
    runtime.wake().unwrap();
    let (x, y) = TERM;
    runtime.dispatch(Event::PointerMove { x, y }).unwrap();
    assert_eq!(calls(&runtime), []);
}

/// The modifier handler is on a container, the raw handler on its child.
#[derive(Default)]
struct Nested(Vec<(bool, bool)>);
impl Application for Nested {
    type Message = Option<PointerModifiers>;
    fn update(&mut self, message: Option<PointerModifiers>) {
        self.0
            .extend(message.map(|m| (m.position.is_some(), m.modifiers.meta)));
    }
    fn view(&self) -> View<Option<PointerModifiers>> {
        let child = View::new(boxed(Role::Group, "Grid", 100., 50.).id("grid"))
            .on_pointer_input(|_| Some(None));
        let term = View::new(boxed(Role::Group, "Terminal", 200., 100.).id("term"))
            .on_modifiers_change(|m| Some(Some(m)))
            .children([child]);
        let knob = View::new(boxed(Role::Group, "Knob", 100., 50.).id("knob"))
            .on_pointer_input(|_| Some(None));
        View::new(Node::new(Role::Window, "App").styled(Style::column())).children([term, knob])
    }
}
fn nested(down: (f32, f32), over: (f32, f32)) -> Vec<(bool, bool)> {
    let mut runtime = Runtime::new(Nested::default()).unwrap();
    runtime.render(400., 300., &mut Metrics).unwrap();
    for (phase, position) in [(PointerPhase::Down, down), (PointerPhase::Move, over)] {
        runtime
            .dispatch_pointer_input(PointerInput {
                phase,
                button: Some(PointerButton::Primary),
                position,
                bounds: Rect::default(),
                modifiers: NONE,
                click_count: 1,
            })
            .unwrap();
        runtime.render(400., 300., &mut Metrics).unwrap();
    }
    runtime.dispatch_modifiers(META).unwrap();
    runtime.app().0.clone()
}

#[test]
fn a_capture_by_a_child_counts_for_its_handler_ancestor() {
    assert_eq!(nested((10., 10.), (20., 20.)), [(true, true)]);
}

/// A capture owns the pointer: a node outside it gets no pointer events and
/// no modifier calls.
#[test]
fn a_capture_elsewhere_keeps_the_calls_from_the_node_under_the_pointer() {
    assert_eq!(nested((10., 120.), (20., 20.)), []);
}
