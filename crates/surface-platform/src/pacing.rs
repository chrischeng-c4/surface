//! The steps of a redraw that reach for the GPU and the display, and when a
//! redraw waits for them (issue 585). See "When the GPU is late" and "Waiting
//! for a drawable" in `docs/architecture.md`.
#[cfg(not(target_arch = "wasm32"))]
use std::time::{Duration, Instant};
#[cfg(not(target_arch = "wasm32"))]
use surface::{ComputedDom, TextMeasurer};
#[cfg(not(target_arch = "wasm32"))]
use surface_app::{AppError, Application, Event, Runtime};

/// The GPU and the surface of the window. Only `configure` may block.
pub(crate) trait Screen {
    type Frame;
    /// The configured size. `None` after the display said that the surface must
    /// be configured again.
    fn size(&self) -> Option<(u32, u32)>;
    /// False while the GPU is late. `configure`: the size must change first.
    fn admit(&mut self, configure: bool) -> bool;
    /// Drop a drawable of the old size. False while a request is open: the
    /// surface must not be configured then.
    fn release(&mut self) -> bool;
    fn configure(&mut self, size: (u32, u32));
    /// Ask the display for a drawable.
    #[cfg(not(target_arch = "wasm32"))]
    fn display(&mut self) -> Wait;
    /// The next drawable, or `None` when it is not there yet.
    fn frame(&mut self) -> Option<Self::Frame>;
}

/// The frame to draw now, or `None` when only the GPU work is skipped. A
/// redraw follows then. The surface is configured at most once, for a new size
/// or because the display asked for it.
pub(crate) fn next_frame<S: Screen>(screen: &mut S, size: (u32, u32)) -> Option<S::Frame> {
    let configured = screen.size() == Some(size);
    let frame = frame_of(screen, size)?;
    if configured && screen.size().is_none() {
        // The answer was an error, so no drawable is in use.
        return frame_of(screen, size);
    }
    Some(frame)
}

fn frame_of<S: Screen>(screen: &mut S, size: (u32, u32)) -> Option<S::Frame> {
    let configure = screen.size() != Some(size);
    if !screen.admit(configure) || (configure && !screen.release()) {
        return None;
    }
    if configure {
        screen.configure(size);
    }
    screen.frame()
}

/// Whether a redraw can show a frame.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wait {
    Ready,
    /// A drawable should come within this time. Only macOS waits for one.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    For(Duration),
    /// Nobody knows when.
    Late,
}

/// What a redraw that starts now can expect.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn next_wait<S: Screen>(screen: &mut S, size: (u32, u32)) -> Wait {
    let configure = screen.size() != Some(size);
    if !screen.admit(configure) {
        Wait::Late
    } else if configure && screen.release() {
        Wait::Ready
    } else {
        screen.display()
    }
}

/// The time between two redraws that cannot show a frame: about 60 a second,
/// as for the held wakes of a hidden window.
#[cfg(not(target_arch = "wasm32"))]
const PACE: Duration = Duration::from_micros(16_667);

/// The redraw that waits for the GPU or the display.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
pub(crate) struct PutOff {
    until: Option<Instant>,
    skipped: Option<Instant>,
}

#[cfg(not(target_arch = "wasm32"))]
impl PutOff {
    /// True when the redraw that starts now must wait. The GPU, the display or
    /// `poll` asks for it again.
    pub(crate) fn begin(&mut self, wait: Wait, now: Instant) -> bool {
        self.until = match wait {
            Wait::For(left) => Some(now + left),
            Wait::Late => self.skipped.map(|at| at + PACE).filter(|at| *at > now),
            Wait::Ready => None,
        };
        self.until.is_some()
    }

    /// A redraw ran without the GPU work.
    pub(crate) fn skipped(&mut self, now: Instant) {
        self.skipped = Some(now);
    }

    pub(crate) fn waits(&self) -> bool {
        self.until.is_some()
    }

    /// How long the event loop may sleep. Calls `redraw` when the time is up.
    pub(crate) fn poll(&mut self, now: Instant, redraw: impl FnOnce()) -> Option<Duration> {
        let left = self.until?.saturating_duration_since(now);
        if !left.is_zero() {
            return Some(left);
        }
        self.until = None;
        redraw();
        None
    }
}

/// Whether an event can need the place of the nodes. Typed text does not, and a
/// layout between two events of an input method can end the composition.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn needs_layout(event: &Event) -> bool {
    !matches!(
        event,
        Event::Text(_)
            | Event::Backspace
            | Event::Ime(_)
            | Event::ImeFor { .. }
            | Event::InputValue { .. }
    )
}

/// Handle one input. `needs_layout`: it can need the place of the nodes. A change of the
/// state drops the layout, a new window size makes it old, and a redraw that is
/// put off makes no new one: input would hit nothing, or the wrong node. `size`
/// is the window in logical pixels.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn input<A: Application, T>(
    put_off: &PutOff,
    needs_layout: bool,
    runtime: &mut Runtime<A>,
    size: (f32, f32),
    text: &mut impl TextMeasurer,
    action: impl FnOnce(&mut Runtime<A>) -> Result<T, AppError>,
) -> Result<T, AppError> {
    let current = |layout: &ComputedDom| (layout.viewport.width, layout.viewport.height) == size;
    if needs_layout && put_off.waits() && !runtime.computed().is_some_and(current) {
        runtime.render_extended(size.0, size.1, text)?;
    }
    action(runtime)
}

#[cfg(test)]
mod tests {
    use super::{input, needs_layout, next_frame, next_wait, PutOff, Screen, Wait};
    use std::time::{Duration, Instant};
    use surface::{GridRole, Length, Node, Role, Style, TextMeasurer};
    use surface_app::{
        Application, EditKey, Event, ImeEvent, Modifiers, PointerButton, PointerInput,
        PointerPhase, Queue, Runtime, ScrollInput, View,
    };

    const OLD: (u32, u32) = (64, 64);
    const NEW: (u32, u32) = (96, 64);
    /// The answer of an outdated surface.
    const BROKEN: (u32, u32) = (0, 0);

    /// Notes each call. `late`: the GPU has frames to finish. `open`: the
    /// display owes a drawable.
    struct Stand {
        size: (u32, u32),
        /// How many drawables come with the answer "configure again".
        outdated: u32,
        broken: bool,
        late: bool,
        /// A frame is in flight: enough for one more, not for a configure.
        in_flight: bool,
        open: bool,
        calls: Vec<&'static str>,
    }
    fn stand(late: bool, open: bool) -> Stand {
        Stand {
            size: OLD,
            outdated: 0,
            broken: false,
            late,
            in_flight: false,
            open,
            calls: Vec::new(),
        }
    }
    impl Screen for Stand {
        type Frame = (u32, u32);
        fn size(&self) -> Option<(u32, u32)> {
            (!self.broken).then_some(self.size)
        }
        fn admit(&mut self, configure: bool) -> bool {
            let busy = self.late || (configure && self.in_flight);
            !busy
        }
        fn release(&mut self) -> bool {
            self.calls.push("release");
            !self.open
        }
        fn configure(&mut self, size: (u32, u32)) {
            let idle = !self.open && !self.late && !self.in_flight;
            assert!(idle, "configure would block");
            self.calls.push("configure");
            self.size = size;
            self.broken = false;
        }
        fn display(&mut self) -> Wait {
            self.calls.push("display");
            if self.open {
                Wait::For(Duration::from_millis(100))
            } else {
                Wait::Ready
            }
        }
        fn frame(&mut self) -> Option<(u32, u32)> {
            self.calls.push("frame");
            if self.outdated > 0 {
                self.outdated -= 1;
                self.broken = true;
                return Some(BROKEN);
            }
            (!self.open).then_some(self.size)
        }
    }

    #[test]
    fn a_new_size_is_configured_before_its_drawable() {
        let mut screen = stand(false, false);
        assert_eq!(next_frame(&mut screen, NEW), Some(NEW));
        assert_eq!(screen.calls, ["release", "configure", "frame"]);
        screen.calls.clear();
        assert_eq!(next_frame(&mut screen, NEW), Some(NEW));
        assert_eq!(screen.calls, ["frame"]);
    }

    #[test]
    fn many_sizes_before_a_frame_configure_once_with_the_last_one() {
        let mut screen = stand(true, false);
        let sizes: Vec<_> = (1..=20).map(|step| (64 + step, 64)).collect();
        for &size in &sizes {
            assert_eq!(next_wait(&mut screen, size), Wait::Late);
            assert_eq!(next_frame(&mut screen, size), None);
        }
        screen.late = false;
        let last = sizes[19];
        for _ in 0..2 {
            assert_eq!(next_wait(&mut screen, last), Wait::Ready);
            assert_eq!(next_frame(&mut screen, last), Some(last));
        }
        let configures = screen.calls.iter().filter(|call| **call == "configure");
        assert_eq!(configures.count(), 1);
    }

    #[test]
    fn an_outdated_surface_is_configured_once_and_the_frame_is_drawn() {
        let mut screen = stand(false, false);
        screen.outdated = 1;
        assert_eq!(next_frame(&mut screen, OLD), Some(OLD));
        assert_eq!(screen.calls, ["frame", "release", "configure", "frame"]);
        screen.calls.clear();
        assert_eq!(next_frame(&mut screen, OLD), Some(OLD));
        assert_eq!(screen.calls, ["frame"]);
    }

    #[test]
    fn a_redraw_configures_an_outdated_surface_at_most_once() {
        for (size, first) in [(OLD, "frame"), (NEW, "release")] {
            let mut screen = stand(false, false);
            screen.outdated = 2;
            assert_eq!(next_frame(&mut screen, size), Some(BROKEN));
            let configures = |screen: &Stand| {
                let calls = screen.calls.iter();
                calls.filter(|call| **call == "configure").count()
            };
            assert_eq!(configures(&screen), 1);
            assert_eq!(screen.calls[0], first);
            // The next redraw goes on from there.
            screen.outdated = 0;
            assert_eq!(next_frame(&mut screen, size), Some(size));
            assert_eq!(configures(&screen), 2);
        }
    }

    /// The stand panics when it is configured while a frame is in flight.
    #[test]
    fn an_outdated_surface_waits_for_the_frames_in_flight() {
        let mut screen = stand(false, false);
        screen.outdated = 1;
        screen.in_flight = true;
        assert_eq!(next_frame(&mut screen, OLD), None);
        assert_eq!(next_wait(&mut screen, OLD), Wait::Late);
        assert_eq!(screen.calls, ["frame"]);
        screen.in_flight = false;
        assert_eq!(next_wait(&mut screen, OLD), Wait::Ready);
        assert_eq!(next_frame(&mut screen, OLD), Some(OLD));
    }

    #[test]
    fn a_new_size_waits_for_the_open_request() {
        let mut screen = stand(false, true);
        assert_eq!(next_frame(&mut screen, NEW), None);
        assert_eq!(screen.calls, ["release"]);
        assert_eq!(screen.size, OLD);
    }

    #[test]
    fn a_late_gpu_asks_the_display_for_nothing() {
        for size in [OLD, NEW] {
            let mut screen = stand(true, false);
            assert_eq!(next_wait(&mut screen, size), Wait::Late);
            assert_eq!(next_frame(&mut screen, size), None);
            assert!(screen.calls.is_empty(), "{:?}", screen.calls);
        }
    }

    #[test]
    fn a_new_size_asks_for_no_drawable_of_the_old_size() {
        let mut screen = stand(false, false);
        assert_eq!(next_wait(&mut screen, NEW), Wait::Ready);
        assert_eq!(screen.calls, ["release"]);
        let mut screen = stand(false, true);
        assert!(matches!(next_wait(&mut screen, NEW), Wait::For(_)));
    }

    /// A button that counts its presses. A wake or a press changes the view.
    #[derive(Default)]
    struct Counter {
        presses: u32,
        wakes: u32,
        views: std::cell::Cell<u32>,
    }
    impl Application for Counter {
        type Message = ();
        fn update(&mut self, (): ()) {
            self.presses += 1;
        }
        fn wake(&mut self) {
            self.wakes += 1;
        }
        fn view(&self) -> View<()> {
            self.views.set(self.views.get() + 1);
            let text = format!("Add {} {}", self.presses, self.wakes);
            let button = Node::new(Role::Button, &text)
                .id("add")
                .styled(Style::default().height(Length::Px(48.)));
            View::new(Node::new(Role::Window, "test").styled(Style::column()))
                .children([View::new(button).on_press(())])
        }
    }
    struct Text;
    impl TextMeasurer for Text {
        fn measure(&mut self, text: &str, _: f32, _: Option<f32>) -> (f32, f32) {
            (text.len() as f32, 16.)
        }
    }
    const WINDOW: (f32, f32) = (100., 140.);
    const DOWN: Event = Event::PointerDown { x: 20., y: 20. };
    const UP: Event = Event::PointerUp { x: 20., y: 20. };

    fn shown() -> (Runtime<Counter>, Text, PutOff) {
        let mut runtime = Runtime::new(Counter::default()).unwrap();
        let mut text = Text;
        runtime
            .render_extended(WINDOW.0, WINDOW.1, &mut text)
            .unwrap();
        let mut put_off = PutOff::default();
        assert!(put_off.begin(Wait::For(Duration::from_secs(1)), Instant::now()));
        (runtime, text, put_off)
    }

    #[test]
    fn a_tap_works_while_the_redraw_after_a_change_is_put_off() {
        let (mut runtime, mut text, put_off) = shown();
        let mut send = |runtime: &mut Runtime<Counter>, event| {
            input(
                &put_off,
                needs_layout(&event),
                runtime,
                WINDOW,
                &mut text,
                |r| r.dispatch(event),
            )
            .unwrap()
        };
        // The app changes between the press and the release, and before a press.
        send(&mut runtime, DOWN);
        runtime.wake().unwrap();
        assert!(
            runtime.computed().is_none(),
            "the change dropped the layout"
        );
        send(&mut runtime, UP);
        assert_eq!(runtime.app().presses, 1);
        // The press itself changed the view: a second tap follows at once.
        send(&mut runtime, DOWN);
        send(&mut runtime, UP);
        assert_eq!(runtime.app().presses, 2);
    }

    #[test]
    fn a_press_keeps_the_focus_of_its_control_while_the_redraw_is_put_off() {
        let (mut runtime, mut text, put_off) = shown();
        let mut send = |runtime: &mut Runtime<Counter>, event| {
            input(
                &put_off,
                needs_layout(&event),
                runtime,
                WINDOW,
                &mut text,
                |r| r.dispatch(event),
            )
            .unwrap()
        };
        send(&mut runtime, DOWN);
        send(&mut runtime, UP);
        let focused = runtime.focused().map(str::to_owned);
        assert_eq!(focused.as_deref(), Some("add"));
        send(&mut runtime, DOWN);
        assert_eq!(runtime.focused(), Some("add"));
    }

    #[test]
    fn input_makes_no_layout_that_is_not_needed() {
        let (mut runtime, mut text, mut put_off) = shown();
        let hover = Event::PointerMove { x: 20., y: 20. };
        // A new layout has new nodes, made while the old ones are still there.
        let nodes = |r: &Runtime<Counter>| r.computed().map(|layout| layout.nodes.as_ptr());
        let shown = nodes(&runtime);
        assert!(shown.is_some());
        input(&put_off, true, &mut runtime, WINDOW, &mut text, |r| {
            assert_eq!(nodes(r), shown, "the layout was current");
            r.dispatch(hover.clone())
        })
        .unwrap();
        // Without a redraw that is put off, the next redraw is near.
        runtime.wake().unwrap();
        put_off.begin(Wait::Ready, Instant::now());
        input(&put_off, true, &mut runtime, WINDOW, &mut text, |r| {
            assert!(r.computed().is_none());
            r.dispatch(hover)
        })
        .unwrap();
    }

    #[derive(Clone)]
    enum Msg {
        Edit(String),
        Composed(Option<surface_app::Composition>),
        Touch,
        Raw,
    }
    /// A field, a button, a control with raw pointer input and a list.
    #[derive(Default)]
    struct Form {
        queue: Option<Queue<Msg>>,
        text: String,
        touches: u32,
        raws: u32,
        /// A wake asks for the focus of the button.
        ask: bool,
        /// The composed text that the application heard of. `None` is the end.
        composed: Vec<Option<String>>,
    }
    impl Application for Form {
        type Message = Msg;
        fn attach_queue(&mut self, queue: Queue<Msg>) {
            self.queue = Some(queue);
        }
        fn update(&mut self, message: Msg) {
            match message {
                Msg::Edit(text) => self.text = text,
                Msg::Composed(now) => self.composed.push(now.map(|now| now.text)),
                Msg::Touch => self.touches += 1,
                Msg::Raw => self.raws += 1,
            }
        }
        fn wake(&mut self) {
            if let (true, Some(queue)) = (self.ask, &self.queue) {
                queue.focus("button");
            }
        }
        fn view(&self) -> View<Msg> {
            let node = |role, id: &str, height| {
                Node::new(role, id)
                    .id(id)
                    .styled(Style::default().height(Length::Px(height)))
            };
            let field = node(Role::TextInput, "field", 20.).text(&self.text);
            let list = Style::column().height(Length::Px(40.)).clip(true);
            View::new(Node::new(Role::Window, "form").styled(Style::column())).children([
                View::new(field)
                    .on_input(Msg::Edit)
                    .on_composition(Msg::Composed),
                View::new(node(Role::Button, "button", 20.)).on_press(Msg::Touch),
                View::new(node(Role::Button, "raw", 20.))
                    .on_pointer_input(|i| (i.phase == PointerPhase::Down).then_some(Msg::Raw)),
                View::new(Node::new(Role::Group, "list").id("list").styled(list))
                    .children([View::new(node(Role::Group, "long", 400.))]),
            ])
        }
    }
    const RAW: PointerInput = PointerInput {
        phase: PointerPhase::Down,
        button: Some(PointerButton::Primary),
        position: (5., 50.),
        bounds: surface::Rect {
            x: 0.,
            y: 0.,
            width: 0.,
            height: 0.,
        },
        modifiers: Modifiers {
            shift: false,
            control: false,
            alt: false,
            meta: false,
        },
        click_count: 1,
    };
    fn form(ask: bool) -> (Runtime<Form>, PutOff) {
        let mut runtime = Runtime::new(Form {
            ask,
            ..Form::default()
        })
        .unwrap();
        runtime
            .render_extended(WINDOW.0, WINDOW.1, &mut Text)
            .unwrap();
        let mut put_off = PutOff::default();
        assert!(put_off.begin(Wait::For(Duration::from_secs(1)), Instant::now()));
        (runtime, put_off)
    }

    #[test]
    fn touch_wheel_and_raw_input_work_while_the_redraw_is_put_off() {
        let (mut runtime, put_off) = form(false);
        let text = &mut Text;
        for event in [
            Event::PointerDown { x: 5., y: 30. },
            Event::PointerUp { x: 5., y: 30. },
        ] {
            runtime.wake().unwrap();
            input(&put_off, true, &mut runtime, WINDOW, text, |r| {
                r.dispatch_touch(event)
            })
            .unwrap();
        }
        assert_eq!(runtime.app().touches, 1);
        runtime.wake().unwrap();
        let wheel = ScrollInput {
            position: (5., 80.),
            delta: (0., 10.),
            modifiers: Modifiers::default(),
        };
        assert!(input(&put_off, true, &mut runtime, WINDOW, text, |r| {
            r.dispatch_scroll_input(wheel)
        })
        .unwrap());
        runtime.wake().unwrap();
        input(&put_off, true, &mut runtime, WINDOW, text, |r| {
            r.try_pointer_input(RAW)
        })
        .unwrap();
        assert_eq!(runtime.app().raws, 1);
    }

    /// Two buttons in one row of a grid, as in a chip group.
    #[derive(Default)]
    struct Chips;
    impl Application for Chips {
        type Message = ();
        fn update(&mut self, (): ()) {}
        fn view(&self) -> View<()> {
            let grid = |role, name: &str, style: Style| {
                Node::new(Role::Group, name)
                    .id(name)
                    .grid_role(role)
                    .styled(style)
            };
            let chip = |id: &str| {
                let size = Style::default()
                    .width(Length::Px(20.))
                    .height(Length::Px(20.));
                let button = Node::new(Role::Button, id).id(id).styled(size);
                let cell = grid(GridRole::GridCell, &format!("{id} cell"), Style::default());
                View::new(cell).children([View::new(button).on_press(())])
            };
            let row = grid(GridRole::Row, "row", Style::row());
            let chips = grid(GridRole::Grid, "chips", Style::column());
            View::new(Node::new(Role::Window, "test").styled(Style::column())).children([
                View::new(chips)
                    .children([View::new(row).children([chip("a"), chip("b")])])
                    .roving_grid(),
            ])
        }
    }

    #[test]
    fn an_arrow_key_moves_in_a_grid_while_the_redraw_is_put_off() {
        let mut runtime = Runtime::new(Chips).unwrap();
        let text = &mut Text;
        runtime
            .render_extended(WINDOW.0, WINDOW.1, &mut *text)
            .unwrap();
        runtime
            .dispatch(Event::PointerDown { x: 5., y: 10. })
            .unwrap();
        runtime
            .dispatch(Event::PointerUp { x: 5., y: 10. })
            .unwrap();
        assert_eq!(runtime.focused(), Some("a"));
        let mut put_off = PutOff::default();
        assert!(put_off.begin(Wait::For(Duration::from_secs(1)), Instant::now()));
        runtime.wake().unwrap();
        let right = Event::Edit {
            key: EditKey::Right,
            extend: false,
            by_word: false,
        };
        input(
            &put_off,
            needs_layout(&right),
            &mut runtime,
            WINDOW,
            text,
            |r| r.dispatch(right),
        )
        .unwrap();
        assert_eq!(runtime.focused(), Some("b"));
    }

    #[test]
    fn typed_text_makes_no_layout() {
        let (mut runtime, put_off) = form(false);
        let text = &mut Text;
        runtime.wake().unwrap();
        for event in [Event::Text("a".into()), Event::Backspace] {
            input(
                &put_off,
                needs_layout(&event),
                &mut runtime,
                WINDOW,
                text,
                |r| {
                    assert!(r.computed().is_none());
                    r.dispatch(event)
                },
            )
            .unwrap();
        }
    }

    #[test]
    fn input_after_a_new_size_meets_the_layout_of_that_size() {
        let (mut runtime, put_off) = form(false);
        runtime.pointer_geometry_changed().unwrap();
        // Only the wider window has this place.
        let press = PointerInput {
            position: (150., 50.),
            ..RAW
        };
        input(&put_off, true, &mut runtime, (200., 140.), &mut Text, |r| {
            r.try_pointer_input(press)
        })
        .unwrap();
        assert_eq!(runtime.app().raws, 1);
    }

    /// winit sends an empty preedit and the text for one commit. A frame
    /// between them ends the wait of a focus request, and the text is lost.
    #[test]
    fn a_commit_keeps_its_text_while_the_redraw_is_put_off() {
        let (mut runtime, put_off) = form(true);
        let ime = |event| Event::ImeFor {
            id: "field".into(),
            event,
        };
        let preedit = |text: &str| {
            ime(ImeEvent::Preedit {
                text: text.into(),
                selection: None,
            })
        };
        let send = |runtime: &mut Runtime<Form>, event: Event| {
            let text = &mut Text;
            input(&put_off, needs_layout(&event), runtime, WINDOW, text, |r| {
                r.dispatch(event)
            })
            .unwrap()
        };
        send(&mut runtime, Event::PointerDown { x: 5., y: 10. });
        send(&mut runtime, Event::PointerUp { x: 5., y: 10. });
        assert_eq!(runtime.focused(), Some("field"));
        send(&mut runtime, preedit("ni"));
        runtime.wake().unwrap();
        assert_eq!(runtime.focused(), Some("field"), "the request waits");
        send(&mut runtime, preedit(""));
        send(&mut runtime, ime(ImeEvent::Commit("你".into())));
        assert_eq!(runtime.app().text, "你");
        // The messages built the view again, and the commit is still whole.
        assert_eq!(runtime.app().composed, [Some("ni".to_owned()), None]);
    }

    /// Redraws are asked for every 0.2 ms, as for an app with much output.
    fn runs_in_a_second(wait: Wait) -> u32 {
        let start = Instant::now();
        let mut put_off = PutOff::default();
        let mut runs = 0;
        for step in 0..5000 {
            let now = start + step * Duration::from_micros(200);
            put_off.poll(now, || {});
            if !put_off.begin(wait, now) {
                runs += 1;
                put_off.skipped(now);
            }
        }
        runs
    }

    #[test]
    fn redraws_without_a_frame_keep_a_pace() {
        let runs = runs_in_a_second(Wait::Late);
        assert!((50..=61).contains(&runs), "{runs} runs");
    }

    #[test]
    fn a_frame_that_can_be_shown_waits_for_no_pace() {
        let now = Instant::now();
        let mut put_off = PutOff::default();
        put_off.skipped(now);
        assert!(!put_off.begin(Wait::Ready, now));
        assert!(!put_off.waits());
    }

    #[test]
    fn a_redraw_that_is_put_off_runs_once_without_a_new_request() {
        let now = Instant::now();
        let mut put_off = PutOff::default();
        assert!(!put_off.begin(Wait::Late, now), "the first one runs");
        put_off.skipped(now);
        assert!(put_off.begin(Wait::Late, now), "the next one waits");
        let left = put_off.poll(now, || panic!("too early")).unwrap();
        let mut asked = 0;
        let then = now + left;
        assert_eq!(put_off.poll(then, || asked += 1), None);
        assert!(!put_off.begin(Wait::Late, then));
        assert_eq!(put_off.poll(then, || asked += 1), None);
        assert_eq!(asked, 1);
    }
}
