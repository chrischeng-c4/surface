//! A touch swipe on the scrim of a dismissible modal does not close it. A tap
//! does, as a click does in the HTML components (issue 509).
use surface::{Length, Node, Role, Style, TextMeasurer};
use surface_app::{Application, Event, Runtime, View};

struct App {
    open: bool,
}

impl Application for App {
    type Message = ();

    fn update(&mut self, (): ()) {
        self.open = false;
    }

    fn view(&self) -> View<()> {
        let root = View::new(Node::new(Role::Window, "Test").styled(Style::column()));
        let panel = self.open.then(|| {
            View::new(
                Node::new(Role::Dialog, "Panel").id("panel").styled(
                    Style::column()
                        .width(Length::Px(100.))
                        .height(Length::Px(100.)),
                ),
            )
            .modal(())
        });
        root.children(panel)
    }
}

struct Metrics;

impl TextMeasurer for Metrics {
    fn measure(&mut self, _: &str, _: f32, _: Option<f32>) -> (f32, f32) {
        (0., 0.)
    }
}

fn runtime() -> Runtime<App> {
    let mut runtime = Runtime::new(App { open: true }).unwrap();
    runtime.render(320., 400., &mut Metrics).unwrap();
    runtime
}

const PANEL: (f32, f32) = (50., 50.);
const SCRIM: (f32, f32) = (200., 300.);

/// Press at the first point, move through the others and release at the last.
fn open_after(touch: bool, path: &[(f32, f32)]) -> bool {
    let mut runtime = runtime();
    let mut send = |event| {
        if touch {
            runtime.dispatch_touch(event).unwrap();
        } else {
            runtime.dispatch(event).unwrap();
        }
    };
    let (x, y) = path[0];
    send(Event::PointerDown { x, y });
    for &(x, y) in &path[1..] {
        send(Event::PointerMove { x, y });
    }
    let (x, y) = path[path.len() - 1];
    send(Event::PointerUp { x, y });
    runtime.app().open
}

fn moved(by: f32) -> (f32, f32) {
    (SCRIM.0, SCRIM.1 - by)
}

#[test]
fn a_tap_on_the_scrim_closes_the_modal() {
    assert!(!open_after(true, &[SCRIM]));
    // A finger is never quite still.
    assert!(!open_after(true, &[SCRIM, moved(5.)]));
}

#[test]
fn a_swipe_on_the_scrim_keeps_the_modal() {
    assert!(open_after(true, &[SCRIM, moved(6.)]), "at the slop");
    assert!(open_after(true, &[SCRIM, moved(80.), moved(150.)]));
    assert!(open_after(true, &[SCRIM, (SCRIM.0 - 80., SCRIM.1)]));
}

#[test]
fn a_swipe_without_move_events_keeps_the_modal() {
    let mut runtime = runtime();
    let (x, y) = SCRIM;
    runtime.dispatch_touch(Event::PointerDown { x, y }).unwrap();
    runtime
        .dispatch_touch(Event::PointerUp { x, y: y - 150. })
        .unwrap();
    assert!(runtime.app().open);
}

#[test]
fn a_swipe_that_returns_to_its_start_keeps_the_modal() {
    assert!(open_after(true, &[SCRIM, moved(100.), SCRIM]));
}

#[test]
fn a_tap_after_a_swipe_closes_the_modal() {
    let mut runtime = runtime();
    let (x, y) = SCRIM;
    for event in [
        Event::PointerDown { x, y },
        Event::PointerMove { x, y: y - 100. },
        Event::PointerUp { x, y: y - 100. },
    ] {
        runtime.dispatch_touch(event).unwrap();
    }
    assert!(runtime.app().open);
    for event in [Event::PointerDown { x, y }, Event::PointerUp { x, y }] {
        runtime.dispatch_touch(event).unwrap();
    }
    assert!(!runtime.app().open);
}

#[test]
fn a_mouse_drag_on_the_scrim_still_closes_the_modal() {
    assert!(!open_after(false, &[SCRIM, moved(150.)]));
}

#[test]
fn a_press_on_the_panel_and_a_release_on_the_scrim_keeps_the_modal() {
    for touch in [false, true] {
        assert!(open_after(touch, &[PANEL, SCRIM]), "touch: {touch}");
    }
}
