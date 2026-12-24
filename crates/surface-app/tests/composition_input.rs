//! `View::on_composition`: the text that an input method composes and its
//! marked range (issue #600).
use std::{
    cell::{Cell, RefCell},
    ops::Range,
    rc::Rc,
};
use surface::{Length, Node, Role, Style, TextMeasurer};
use surface_app::{
    Appearance, Application, Composition, EditKey, Event, ImeEvent, PointerInput, PointerPhase,
    Queue, Runtime, TextOptions, View,
};

/// What the application heard, in order.
#[derive(Clone, Debug, PartialEq)]
enum Heard {
    /// The field, the text, the marked range and the range it will replace.
    Composed(&'static str, String, Option<(usize, usize)>, Range<usize>),
    Ended(&'static str),
    Input(&'static str, String),
    Press(&'static str),
}
use Heard::{Ended, Input, Press};

#[derive(Clone, Debug)]
enum Msg {
    /// The number of the view whose handler sent it.
    Composed(&'static str, Option<Composition>, usize),
    Input(&'static str, String),
    Press(&'static str),
    Change(Change),
}

type Change = fn(&mut App);

#[derive(Clone, Copy, Default, PartialEq)]
enum Field {
    #[default]
    Shown,
    Removed,
    Parked,
    Disabled,
    ReadOnly,
    /// The view has the field, but not the handler.
    Unheard,
}

struct App {
    queue: Rc<RefCell<Option<Queue<Msg>>>>,
    heard: RefCell<Vec<Heard>>,
    /// The number of the view that sent the last end.
    end_from: usize,
    value: String,
    other: String,
    field: Field,
    limit: Option<usize>,
    modal: bool,
    /// The answer to `Some` and to `None`.
    on_text: Change,
    on_end: Change,
    /// A change that the next hook of the host makes.
    on_host: Cell<Option<Change>>,
    views: Rc<Cell<usize>>,
}

fn nothing(_: &mut App) {}

impl Default for App {
    fn default() -> Self {
        Self {
            queue: Rc::default(),
            heard: RefCell::default(),
            end_from: 0,
            value: String::new(),
            other: String::new(),
            field: Field::Shown,
            limit: None,
            modal: false,
            on_text: nothing,
            on_end: nothing,
            on_host: Cell::default(),
            views: Rc::default(),
        }
    }
}

impl Application for App {
    type Message = Msg;

    fn attach_queue(&mut self, queue: Queue<Msg>) {
        *self.queue.borrow_mut() = Some(queue);
    }

    fn update(&mut self, message: Msg) {
        match message {
            Msg::Composed(id, Some(now), _) => {
                self.heard.borrow_mut().push(Heard::Composed(
                    id,
                    now.text,
                    now.selection,
                    now.replacement,
                ));
                (self.on_text)(self);
            }
            Msg::Composed(id, None, view) => {
                self.heard.borrow_mut().push(Ended(id));
                self.end_from = view;
                (self.on_end)(self);
            }
            Msg::Input(id, value) => {
                self.heard.borrow_mut().push(Input(id, value.clone()));
                match id {
                    "name" => self.value = value,
                    _ => self.other = value,
                }
            }
            Msg::Press(id) => self.heard.borrow_mut().push(Press(id)),
            Msg::Change(change) => change(self),
        }
    }

    fn viewport_changed(&mut self, _: f32, _: f32) -> bool {
        self.on_host.take().is_some_and(|change| {
            change(self);
            true
        })
    }

    fn appearance_changed(&mut self, _: Appearance) -> bool {
        self.on_host.take().is_some_and(|change| {
            change(self);
            true
        })
    }

    fn view(&self) -> View<Msg> {
        let number = self.views.get() + 1;
        self.views.set(number);
        let mut children = Vec::new();
        if self.field != Field::Removed {
            let field = View::new(
                row(Role::TextInput, "name")
                    .text(&self.value)
                    .disabled(self.field == Field::Disabled),
            )
            .on_input(|value| Msg::Input("name", value))
            .text_options(TextOptions {
                read_only: self.field == Field::ReadOnly,
                max_graphemes: self.limit,
                ..TextOptions::default()
            });
            let field = match self.field {
                Field::Unheard => field,
                _ => field.on_composition(move |now| Msg::Composed("name", now, number)),
            };
            children.push(if self.field == Field::Parked {
                field.parked()
            } else {
                field
            });
        }
        children.extend([
            View::new(row(Role::TextInput, "other").text(&self.other))
                .on_input(|value| Msg::Input("other", value))
                .on_composition(move |now| Msg::Composed("other", now, number)),
            View::new(row(Role::Button, "save")).on_press(Msg::Press("save")),
            View::new(row(Role::Button, "quiet")),
            View::new(row(Role::Button, "raw")).on_pointer_input(|input| {
                (input.phase == PointerPhase::Down).then_some(Msg::Press("raw"))
            }),
        ]);
        if self.modal {
            children.push(
                View::new(Node::new(Role::Dialog, "Dialog").id("dialog"))
                    .children([View::new(row(Role::Button, "ok")).on_press(Msg::Press("ok"))])
                    .modal(Msg::Press("dismiss")),
            );
        }
        View::new(Node::new(Role::Window, "Page").styled(Style::column())).children(children)
    }
}

fn row(role: Role, id: &str) -> Node {
    Node::new(role, id)
        .id(id)
        .styled(Style::default().height(Length::Px(24.)))
}

struct Metrics;
impl TextMeasurer for Metrics {
    fn measure(&mut self, text: &str, size: f32, _: Option<f32>) -> (f32, f32) {
        (text.chars().count() as f32 * size, size * 1.5)
    }
}

fn draw(runtime: &mut Runtime<App>) {
    runtime.render(400., 600., &mut Metrics).unwrap();
}

/// The field `name` has the focus and the caret at the end.
fn start(app: App) -> Runtime<App> {
    let mut runtime = Runtime::new(app).unwrap();
    draw(&mut runtime);
    runtime.activate("name").unwrap();
    draw(&mut runtime);
    runtime
}

fn preedit(runtime: &mut Runtime<App>, text: &str, selection: Option<(usize, usize)>) {
    let text = text.to_owned();
    ime(runtime, ImeEvent::Preedit { text, selection });
}

fn ime(runtime: &mut Runtime<App>, event: ImeEvent) {
    let id = runtime.focused().unwrap_or("name").to_owned();
    runtime.dispatch(Event::ImeFor { id, event }).unwrap();
}

fn change(runtime: &mut Runtime<App>, change: Change) {
    runtime.apply(Msg::Change(change)).unwrap();
}

/// What the application heard since the last call.
fn heard(runtime: &mut Runtime<App>) -> Vec<Heard> {
    runtime.app().heard.take()
}

fn composed(text: &str, selection: Option<(usize, usize)>) -> Heard {
    Heard::Composed("name", text.into(), selection, 0..0)
}

/// `ㄓㄨㄥ` is on the screen and the application knows it.
fn composing(app: App) -> Runtime<App> {
    let mut runtime = start(app);
    preedit(&mut runtime, "ㄓㄨㄥ", Some((9, 9)));
    draw(&mut runtime);
    assert_eq!(heard(&mut runtime), [composed("ㄓㄨㄥ", Some((9, 9)))]);
    runtime
}

fn center(runtime: &Runtime<App>, id: &str) -> (f32, f32) {
    let node = runtime.dom().by_id(id).unwrap();
    let bounds = runtime.computed().unwrap().nodes[node.index()].bounds;
    (bounds.x + bounds.width / 2., bounds.y + bounds.height / 2.)
}

#[test]
fn each_change_of_the_text_or_its_range_sends_one_message() {
    let mut runtime = start(App::default());
    let steps = [
        ("ㄓ", Some((3, 3))),
        ("ㄓㄨ", Some((6, 6))),
        ("ㄓㄨㄥ", Some((9, 9))),
        ("中", Some((3, 3))),
        // The input method marks a part, moves the mark and hides its cursor.
        ("中文", Some((0, 3))),
        ("中文", Some((3, 6))),
        ("中文", None),
    ];
    for (text, selection) in steps {
        preedit(&mut runtime, text, selection);
        assert_eq!(heard(&mut runtime), [composed(text, selection)]);
        preedit(&mut runtime, text, selection);
        assert_eq!(heard(&mut runtime), [], "the same state twice: {text}");
        // The field still composes, and nothing is confirmed.
        assert_eq!(runtime.editor("name").unwrap().display_value(), text);
        assert_eq!(runtime.app().value, "");
    }
}

#[test]
fn the_range_is_on_character_boundaries() {
    let mut runtime = start(App::default());
    preedit(&mut runtime, "中文", Some((1, 5)));
    assert_eq!(heard(&mut runtime), [composed("中文", Some((0, 3)))]);
    // Another range of the host that is the same after that is no change.
    preedit(&mut runtime, "中文", Some((2, 4)));
    assert_eq!(heard(&mut runtime), []);
    preedit(&mut runtime, "中文", Some((99, 99)));
    assert_eq!(heard(&mut runtime), [composed("中文", Some((6, 6)))]);
}

#[test]
fn the_message_names_the_part_of_the_value_that_the_text_replaces() {
    let mut runtime = start(App {
        value: "一二三".into(),
        ..App::default()
    });
    runtime
        .dispatch(Event::Select {
            anchor: 3,
            cursor: 6,
        })
        .unwrap();
    preedit(&mut runtime, "ㄦ", Some((3, 3)));
    assert_eq!(
        heard(&mut runtime),
        [Heard::Composed("name", "ㄦ".into(), Some((3, 3)), 3..6)]
    );
    // A frame between the two events of a native commit keeps the range.
    preedit(&mut runtime, "", None);
    draw(&mut runtime);
    ime(&mut runtime, ImeEvent::Commit("貳".into()));
    assert_eq!(
        heard(&mut runtime),
        [Ended("name"), Input("name", "一貳三".into())]
    );
    // The messages did not reset the field: undo still works.
    runtime
        .dispatch(Event::Edit {
            key: EditKey::Undo,
            extend: false,
            by_word: false,
        })
        .unwrap();
    assert_eq!(runtime.app().value, "一二三");
}

#[test]
fn a_confirmation_ends_the_composition_before_the_input() {
    let input = [Ended("name"), Input("name", "中".into())];

    // winit: an empty preedit, then the commit.
    let mut runtime = composing(App::default());
    preedit(&mut runtime, "", None);
    assert_eq!(heard(&mut runtime), [Ended("name")]);
    ime(&mut runtime, ImeEvent::Commit("中".into()));
    assert_eq!(heard(&mut runtime), input[1..]);

    // The same with frames between the two events.
    let mut runtime = start(App::default());
    preedit(&mut runtime, "ㄓㄨㄥ", None);
    preedit(&mut runtime, "", None);
    draw(&mut runtime);
    draw(&mut runtime);
    ime(&mut runtime, ImeEvent::Commit("中".into()));
    assert_eq!(heard(&mut runtime)[1..], input);

    // A browser: the commit alone. No view is built between the messages.
    let mut runtime = start(App::default());
    ime(&mut runtime, ImeEvent::Begin);
    preedit(&mut runtime, "ㄓㄨㄥ", Some((9, 9)));
    let views = runtime.app().views.get();
    ime(&mut runtime, ImeEvent::Commit("中".into()));
    assert_eq!(heard(&mut runtime)[1..], input);
    assert_eq!(runtime.app().views.get(), views + 1);
    let editor = runtime.editor("name").unwrap();
    assert_eq!((editor.value(), editor.selection().cursor), ("中", 3));
}

/// The events of `web_input.rs` for one Zhuyin composition in Chrome:
/// `compositionupdate` puts the cursor at the end, and the `input` after it
/// brings the caret of the text area.
#[test]
fn the_events_of_the_browser_bridge_send_one_message_for_each_state() {
    let mut runtime = start(App::default());
    ime(&mut runtime, ImeEvent::Begin);
    assert_eq!(heard(&mut runtime), [], "no text yet");
    for text in ["ㄓ", "ㄓㄨ", "ㄓㄨㄥ", "中"] {
        let end = Some((text.len(), text.len()));
        preedit(&mut runtime, text, end);
        preedit(&mut runtime, text, end);
        assert_eq!(heard(&mut runtime), [composed(text, end)]);
    }
    preedit(&mut runtime, "中文", Some((6, 6)));
    preedit(&mut runtime, "中文", Some((3, 3)));
    assert_eq!(
        heard(&mut runtime),
        [
            composed("中文", Some((6, 6))),
            composed("中文", Some((3, 3)))
        ]
    );
    ime(&mut runtime, ImeEvent::Commit("中文".into()));
    // The `input` after `compositionend` brings the same value.
    runtime
        .dispatch(Event::InputValue {
            value: "中文".into(),
            anchor: 6,
            cursor: 6,
        })
        .unwrap();
    assert_eq!(
        heard(&mut runtime),
        [Ended("name"), Input("name", "中文".into())]
    );
}

#[test]
fn a_confirmation_that_changes_nothing_only_ends_the_composition() {
    // The field is full.
    let mut runtime = composing(App {
        limit: Some(0),
        ..App::default()
    });
    ime(&mut runtime, ImeEvent::Commit("中".into()));
    assert_eq!(heard(&mut runtime), [Ended("name")]);
    assert_eq!(runtime.app().value, "");
}

#[test]
fn a_cancelled_composition_ends_once() {
    let ways: [fn(&mut Runtime<App>); 4] = [
        |r| ime(r, ImeEvent::Cancel),
        |r| preedit(r, "", None),
        // Escape while the runtime owns the key.
        |r| assert!(r.dispatch(Event::Cancel).unwrap()),
        // The browser tells of the deleted text and then of the end.
        |r| {
            preedit(r, "", Some((0, 0)));
            ime(r, ImeEvent::Cancel);
        },
    ];
    for (number, way) in ways.into_iter().enumerate() {
        let mut runtime = composing(App::default());
        way(&mut runtime);
        assert_eq!(heard(&mut runtime), [Ended("name")], "way {number}");
        ime(&mut runtime, ImeEvent::Cancel);
        runtime.dispatch(Event::Blur).unwrap();
        draw(&mut runtime);
        assert_eq!(heard(&mut runtime), [], "way {number}, again");
        assert_eq!(runtime.app().value, "");
    }
}

#[test]
fn a_deleted_text_that_starts_again_is_a_new_composition() {
    let mut runtime = composing(App::default());
    preedit(&mut runtime, "", None);
    preedit(&mut runtime, "ㄨ", None);
    assert_eq!(heard(&mut runtime), [Ended("name"), composed("ㄨ", None)]);
}

#[test]
fn a_composition_without_text_and_a_plain_commit_send_nothing() {
    let mut runtime = start(App::default());
    ime(&mut runtime, ImeEvent::Begin);
    preedit(&mut runtime, "", None);
    ime(&mut runtime, ImeEvent::Cancel);
    ime(&mut runtime, ImeEvent::Commit("😀".into()));
    runtime.dispatch(Event::Text("a".into())).unwrap();
    assert_eq!(
        heard(&mut runtime),
        [Input("name", "😀".into()), Input("name", "😀a".into())]
    );
}

#[test]
fn a_lost_focus_ends_the_composition_once() {
    type Way = fn(&mut Runtime<App>) -> bool;
    let ways: [(&str, Way); 8] = [
        ("blur", |r| r.dispatch(Event::Blur).unwrap()),
        ("window", |r| r.window_deactivated().unwrap()),
        ("tab", |r| {
            r.dispatch(Event::FocusNext { reverse: false }).unwrap()
        }),
        ("activate", |r| r.activate("quiet").unwrap()),
        ("other field", |r| r.activate("other").unwrap()),
        ("press", |r| {
            let (x, y) = center(r, "quiet");
            r.dispatch(Event::PointerDown { x, y }).unwrap()
        }),
        ("empty place", |r| {
            r.dispatch(Event::PointerDown { x: 399., y: 599. }).unwrap()
        }),
        // It has no menu, so only the end of the composition needs a frame.
        ("secondary press", |r| {
            let (x, y) = center(r, "quiet");
            r.dispatch(Event::SecondaryDown { x, y }).unwrap()
        }),
    ];
    for (name, way) in ways {
        let mut runtime = composing(App::default());
        assert!(way(&mut runtime), "{name}: a frame is needed");
        assert_eq!(heard(&mut runtime), [Ended("name")], "{name}");
        // A late event of the input method, the frame and the return.
        runtime
            .dispatch(Event::ImeFor {
                id: "name".into(),
                event: ImeEvent::Cancel,
            })
            .unwrap();
        draw(&mut runtime);
        runtime.window_deactivated().unwrap();
        runtime.window_activated().unwrap();
        draw(&mut runtime);
        assert_eq!(heard(&mut runtime), [], "{name}, again");
    }
}

#[test]
fn the_end_comes_before_the_message_of_the_control() {
    let mut runtime = composing(App::default());
    runtime.activate("save").unwrap();
    assert_eq!(heard(&mut runtime), [Ended("name"), Press("save")]);

    let mut runtime = composing(App::default());
    let position = center(&runtime, "raw");
    let down = PointerInput {
        phase: PointerPhase::Down,
        button: Some(surface_app::PointerButton::Primary),
        position,
        bounds: surface::Rect::new(0., 0., 0., 0.),
        modifiers: Default::default(),
        click_count: 1,
    };
    assert!(runtime.try_pointer_input(down).unwrap());
    assert_eq!(heard(&mut runtime), [Ended("name"), Press("raw")]);
}

#[test]
fn a_new_field_with_the_focus_composes_on_its_own() {
    let mut runtime = composing(App::default());
    runtime.activate("other").unwrap();
    preedit(&mut runtime, "ㄨ", Some((3, 3)));
    // A late event for the old field does not reach the new one.
    runtime
        .dispatch(Event::ImeFor {
            id: "name".into(),
            event: ImeEvent::Commit("中".into()),
        })
        .unwrap();
    ime(&mut runtime, ImeEvent::Commit("五".into()));
    assert_eq!(
        heard(&mut runtime),
        [
            Ended("name"),
            Heard::Composed("other", "ㄨ".into(), Some((3, 3)), 0..0),
            Ended("other"),
            Input("other", "五".into()),
        ]
    );
}

/// Each change of the view that ends a composition.
const TAKES_IT_AWAY: [(&str, Change); 6] = [
    ("removed", |app| app.field = Field::Removed),
    ("parked", |app| app.field = Field::Parked),
    ("disabled", |app| app.field = Field::Disabled),
    ("read-only", |app| app.field = Field::ReadOnly),
    ("behind a dialog", |app| app.modal = true),
    ("another value", |app| app.value = "新".into()),
];

#[test]
fn a_view_that_takes_the_field_away_ends_the_composition_once() {
    for (name, take) in TAKES_IT_AWAY {
        let mut runtime = composing(App::default());
        change(&mut runtime, take);
        assert_eq!(heard(&mut runtime), [Ended("name")], "{name}");
        change(&mut runtime, nothing);
        draw(&mut runtime);
        change(&mut runtime, |app| app.field = Field::Shown);
        draw(&mut runtime);
        assert_eq!(heard(&mut runtime), [], "{name}, again");
    }
}

/// These rebuilds do not come from a message.
#[test]
fn a_rebuild_of_the_host_ends_the_composition_too() {
    for (name, take) in TAKES_IT_AWAY {
        let mut runtime = composing(App::default());
        runtime.app().on_host.set(Some(take));
        runtime.render(500., 600., &mut Metrics).unwrap();
        assert_eq!(heard(&mut runtime), [Ended("name")], "{name}, new size");

        let mut runtime = composing(App::default());
        runtime.app().on_host.set(Some(take));
        assert!(runtime.appearance_changed(Appearance::Dark).unwrap());
        assert_eq!(heard(&mut runtime), [Ended("name")], "{name}, appearance");
    }
}

#[test]
fn the_last_view_with_the_handler_sends_the_end() {
    let mut runtime = composing(App::default());
    change(&mut runtime, nothing);
    let last = runtime.app().views.get();
    change(&mut runtime, |app| app.field = Field::Removed);
    assert_eq!(heard(&mut runtime), [Ended("name")]);
    assert_eq!(runtime.app().end_from, last);

    let mut runtime = composing(App::default());
    change(&mut runtime, nothing);
    let last = runtime.app().views.get();
    change(&mut runtime, |app| app.field = Field::Unheard);
    // It still composes. Nobody hears of a change, but of the end.
    preedit(&mut runtime, "中", None);
    assert_eq!(heard(&mut runtime), []);
    ime(&mut runtime, ImeEvent::Cancel);
    assert_eq!(heard(&mut runtime), [Ended("name")]);
    assert_eq!(runtime.app().end_from, last);
}

#[test]
fn frames_and_rebuilds_send_nothing() {
    let mut runtime = composing(App::default());
    for _ in 0..3 {
        change(&mut runtime, nothing);
        runtime.wake().unwrap();
        draw(&mut runtime);
        runtime
            .dispatch(Event::PointerMove { x: 5., y: 100. })
            .unwrap();
    }
    assert_eq!(heard(&mut runtime), []);
    assert!(runtime.editor("name").unwrap().is_composing());
}

#[test]
fn an_answer_with_another_value_ends_the_composition_and_makes_no_loop() {
    // The worst application: each message gives the field a new value.
    let grow: Change = |app| app.value.push('x');
    let mut runtime = start(App {
        on_text: grow,
        on_end: grow,
        ..App::default()
    });
    for text in ["ㄓ", "ㄓㄨ"] {
        let at = runtime.app().value.len();
        preedit(&mut runtime, text, None);
        let got = heard(&mut runtime);
        assert_eq!(got.len(), 2, "{got:?}");
        assert!(matches!(&got[0], Heard::Composed("name", t, None, _) if t == text));
        assert_eq!(got[1], Ended("name"));
        assert_eq!(runtime.app().value.len(), at + 2);
        draw(&mut runtime);
        assert_eq!(heard(&mut runtime), []);
    }
    // The commit still arrives once, in the new value.
    ime(&mut runtime, ImeEvent::Commit("中".into()));
    let got = heard(&mut runtime);
    assert!(
        matches!(&got[..], [Input("name", value)] if value.matches('中').count() == 1),
        "{got:?}"
    );
}

#[test]
fn an_answer_to_the_end_of_a_native_commit_keeps_the_confirmed_text() {
    let mut runtime = composing(App {
        on_end: |app| app.value = "新".into(),
        ..App::default()
    });
    preedit(&mut runtime, "", None);
    ime(&mut runtime, ImeEvent::Commit("中".into()));
    let got = heard(&mut runtime);
    assert_eq!(got[0], Ended("name"));
    assert!(
        matches!(&got[1..], [Input("name", value)] if value.contains('中') && value.contains('新')),
        "{got:?}"
    );
}

#[test]
fn an_answer_that_takes_the_handler_or_the_field_away_makes_no_loop() {
    // The handler goes with each text and comes back with each end.
    let mut runtime = start(App {
        on_text: |app| app.field = Field::Unheard,
        on_end: |app| app.field = Field::Shown,
        ..App::default()
    });
    preedit(&mut runtime, "ㄓ", None);
    preedit(&mut runtime, "ㄓㄨ", None);
    assert_eq!(heard(&mut runtime), [composed("ㄓ", None)]);
    ime(&mut runtime, ImeEvent::Cancel);
    assert_eq!(heard(&mut runtime), [Ended("name")]);

    let mut runtime = start(App {
        on_text: |app| app.field = Field::Parked,
        on_end: |app| app.field = Field::Shown,
        ..App::default()
    });
    preedit(&mut runtime, "ㄓ", None);
    assert_eq!(heard(&mut runtime), [composed("ㄓ", None), Ended("name")]);
    draw(&mut runtime);
    assert_eq!(heard(&mut runtime), []);
}

#[test]
fn a_field_that_gets_the_handler_hears_of_the_next_change() {
    let mut runtime = start(App {
        field: Field::Unheard,
        ..App::default()
    });
    preedit(&mut runtime, "ㄓ", None);
    change(&mut runtime, |app| app.field = Field::Shown);
    draw(&mut runtime);
    assert_eq!(heard(&mut runtime), []);
    preedit(&mut runtime, "ㄓㄨ", None);
    assert_eq!(heard(&mut runtime), [composed("ㄓㄨ", None)]);
}

#[test]
fn a_waiting_focus_request_still_waits_for_the_commit() {
    let mut runtime = composing(App {
        on_end: |app| app.queue.borrow().as_ref().unwrap().focus("save"),
        ..App::default()
    });
    preedit(&mut runtime, "", None);
    assert_eq!(runtime.focused(), Some("name"));
    ime(&mut runtime, ImeEvent::Commit("中".into()));
    assert_eq!(
        heard(&mut runtime),
        [Ended("name"), Input("name", "中".into())]
    );
    assert_eq!(runtime.focused(), Some("save"));
}

#[test]
fn a_field_without_the_handler_behaves_as_before() {
    let mut runtime = start(App {
        field: Field::Unheard,
        ..App::default()
    });
    let views = runtime.app().views.get();
    preedit(&mut runtime, "ㄓ", Some((3, 3)));
    preedit(&mut runtime, "中", Some((0, 3)));
    preedit(&mut runtime, "", None);
    assert_eq!(runtime.app().views.get(), views, "no rebuild");
    ime(&mut runtime, ImeEvent::Commit("中".into()));
    preedit(&mut runtime, "ㄨ", None);
    let views = runtime.app().views.get();
    runtime.dispatch(Event::Blur).unwrap();
    assert_eq!(runtime.app().views.get(), views, "no rebuild");
    assert_eq!(heard(&mut runtime), [Input("name", "中".into())]);
}
