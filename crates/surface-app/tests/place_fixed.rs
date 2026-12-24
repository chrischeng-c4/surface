//! A fixed node can be placed after layout, and a scroll area can keep its
//! scrollbar visible.

use surface::{Color, DisplayList, Insets, Length, Node, PaintOp, Rect, Role, Style, TextMeasurer};
use surface_app::{Application, Runtime, View};

const WINDOW: (f32, f32) = (300., 200.);
const INK: Color = Color::rgb(20, 30, 40);

/// The tree has no text.
struct NoText;

impl TextMeasurer for NoText {
    fn measure(&mut self, _: &str, _: f32, _: Option<f32>) -> (f32, f32) {
        (0., 0.)
    }
}

type Place = fn((f32, f32), Rect) -> Rect;

#[derive(Clone, Copy)]
struct App {
    fixed: bool,
    rows: usize,
    persistent: bool,
    place: Option<Place>,
}

impl Application for App {
    type Message = ();
    fn update(&mut self, _: ()) {}
    fn view(&self) -> View<()> {
        let mut style = Style::column().width(Length::Px(100.)).clip(true);
        style.foreground = INK;
        if self.fixed {
            style = style.fixed(Insets {
                left: Length::Px(10.),
                top: Length::Px(10.),
                ..Insets::default()
            });
        }
        let mut panel = Node::new(Role::Group, "Panel").id("panel").styled(style);
        if let Some(place) = self.place {
            panel = panel.place_fixed(place);
        }
        if self.persistent {
            panel = panel.persistent_scrollbar();
        }
        let rows = (0..self.rows).map(|row| {
            View::new(
                Node::new(Role::Group, "")
                    .id(format!("row-{row}"))
                    .styled(Style::column().height(Length::Px(40.))),
            )
        });
        // The rows are in one child, so a low panel does not shrink them.
        let content = View::new(Node::new(Role::Group, "").styled(Style::column())).children(rows);
        View::new(
            Node::new(Role::Window, "App").styled(Style::column().height(Length::Percent(1.))),
        )
        .children([View::new(panel).children([content])])
    }
}

/// At the bottom right corner of the window, at most 100 high.
fn corner(size: (f32, f32), viewport: Rect) -> Rect {
    let height = size.1.min(100.);
    Rect::new(
        viewport.width - size.0,
        viewport.height - height,
        size.0,
        height,
    )
}

fn app() -> App {
    App {
        fixed: true,
        rows: 2,
        persistent: false,
        place: Some(corner),
    }
}

fn start(app: App) -> (Runtime<App>, DisplayList) {
    let mut text = NoText;
    let mut runtime = Runtime::new(app).unwrap();
    let list = runtime.render(WINDOW.0, WINDOW.1, &mut text).unwrap();
    (runtime, list)
}

fn bounds(runtime: &Runtime<App>, id: &str) -> Rect {
    let node = runtime.dom().by_id(id).unwrap();
    runtime.computed().unwrap().nodes[node.index()].bounds
}

fn bars(list: &DisplayList) -> usize {
    list.ops
        .iter()
        .filter(|op| {
            matches!(op, PaintOp::Quad { radius, color: Color(20, 30, 40, _), .. } if *radius == 5.)
        })
        .count()
}

#[test]
fn a_fixed_node_is_placed_from_the_size_that_layout_gave_it() {
    let (runtime, _) = start(app());
    assert_eq!(bounds(&runtime, "panel"), Rect::new(200., 120., 100., 80.));
    assert_eq!(bounds(&runtime, "row-1"), Rect::new(200., 160., 100., 40.));
}

#[test]
fn a_placed_node_can_be_lower_than_its_content() {
    let (runtime, _) = start(App { rows: 4, ..app() });
    assert_eq!(bounds(&runtime, "panel"), Rect::new(200., 100., 100., 100.));
    assert_eq!(bounds(&runtime, "row-3").y, 220.);
}

#[test]
fn a_node_in_the_flow_is_not_placed() {
    let (runtime, _) = start(App {
        fixed: false,
        ..app()
    });
    assert_eq!(bounds(&runtime, "panel").y, 0.);
}

#[test]
fn a_placement_that_is_not_finite_is_an_error() {
    let mut text = NoText;
    let mut runtime = Runtime::new(App {
        place: Some(|_, _| Rect::new(f32::NAN, 0., 10., 10.)),
        ..app()
    })
    .unwrap();
    assert!(runtime.render(WINDOW.0, WINDOW.1, &mut text).is_err());
}

#[test]
fn a_persistent_scrollbar_is_painted_without_any_scrolling() {
    let (_, list) = start(App {
        rows: 4,
        persistent: true,
        ..app()
    });
    assert_eq!(bars(&list), 2, "a track and a thumb");
    let (_, list) = start(App { rows: 4, ..app() });
    assert_eq!(bars(&list), 0, "other scrollbars show when they are used");
}

#[test]
fn a_persistent_scrollbar_is_not_painted_when_the_content_fits() {
    let (_, list) = start(App {
        persistent: true,
        ..app()
    });
    assert_eq!(bars(&list), 0);
}
