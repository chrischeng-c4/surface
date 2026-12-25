//! Issue 511: canvas menus follow Material 3. The rules are in
//! `docs/material.md`, "Command menus", "Material rules".

use surface::{
    Color, DisplayList, Insets, InteractionState, LayoutEngine, Length, MicroDom, Node, NodeId,
    PaintOp, Rect, Role, ScrollbarPaint, ScrollbarPaintEntry, Style, TextMeasurer, TextStyle,
};
use surface_app::{Application, Runtime, View};
use surface_material::{shape::LayoutDirection, ChoiceState, MenuAtOptions, Theme};
use surface_wgpu::TextSystem;

struct App {
    dark: bool,
    direction: LayoutDirection,
    shortcut: &'static str,
}

impl Application for App {
    type Message = ();
    fn update(&mut self, _: ()) {}
    fn view(&self) -> View<()> {
        let theme = theme(self.dark);
        let state = |selected, disabled| ChoiceState { selected, disabled };
        let mut options = MenuAtOptions::new("menu", "Menu", (20., 20.));
        options.direction = self.direction;
        theme.page([theme.menu_at_with_options(
            options,
            [
                theme.menu_item_with(
                    "a",
                    "Cut",
                    Some("X"),
                    Some(self.shortcut),
                    state(false, false),
                    (),
                ),
                theme.menu_item_with(
                    "b",
                    "Copy",
                    Some("Y"),
                    Some("Ctrl+C"),
                    state(false, true),
                    (),
                ),
                theme.menu_item("c", "Paste", false, ()),
                theme.menu_item("d", "Delete", true, ()),
            ],
            (),
        )])
    }
}

fn theme(dark: bool) -> Theme {
    if dark {
        Theme::dark()
    } else {
        Theme::light()
    }
}

fn render(dark: bool, direction: LayoutDirection, shortcut: &'static str) -> Runtime<App> {
    let mut runtime = Runtime::new(App {
        dark,
        direction,
        shortcut,
    })
    .unwrap();
    runtime
        .render(600., 400., &mut TextSystem::default())
        .unwrap();
    runtime
}

fn ltr(dark: bool) -> Runtime<App> {
    render(dark, LayoutDirection::LeftToRight, "Ctrl+X")
}

fn id(runtime: &Runtime<App>, name: &str) -> NodeId {
    runtime.dom().by_id(name).unwrap()
}

fn node<'a>(runtime: &'a Runtime<App>, name: &str) -> &'a Node {
    runtime.dom().get(id(runtime, name)).unwrap()
}

fn bounds(runtime: &Runtime<App>, node: NodeId) -> Rect {
    runtime.computed().unwrap().nodes[node.index()].bounds
}

/// The text child of the row `row` that reads `text`.
fn part(runtime: &Runtime<App>, row: &str, text: &str) -> NodeId {
    runtime
        .dom()
        .children(id(runtime, row))
        .find(|child| runtime.dom().get(*child).unwrap().name() == text)
        .unwrap_or_else(|| panic!("no {text:?} in {row}"))
}

fn alpha(Color(r, g, b, _): Color, a: u8) -> Color {
    Color(r, g, b, a)
}

#[test]
fn a_point_menu_uses_surface_container() {
    for dark in [false, true] {
        let runtime = ltr(dark);
        assert_eq!(
            node(&runtime, "menu").style().background,
            theme(dark).colors.surface_container,
            "dark={dark}"
        );
    }
}

#[test]
fn a_disabled_row_is_on_surface_at_38_percent() {
    for dark in [false, true] {
        let runtime = ltr(dark);
        let disabled = alpha(theme(dark).colors.on_surface, 97);
        for (row, text) in [("b", "Y"), ("b", "Copy"), ("b", "Ctrl+C"), ("d", "Delete")] {
            let child = part(&runtime, row, text);
            assert_eq!(
                runtime.dom().get(child).unwrap().style().foreground,
                disabled,
                "{row} {text} dark={dark}"
            );
        }
    }
}

/// The ops that a row gains in `state` over the frame at rest.
fn gained(
    runtime: &Runtime<App>,
    focused: Option<NodeId>,
    interaction: InteractionState,
) -> Vec<PaintOp> {
    let dom = runtime.dom();
    let computed = runtime.computed().unwrap();
    let compile = |focused, interaction| {
        DisplayList::compile_attributed_with_scrollbars(
            dom,
            computed,
            focused,
            &Default::default(),
            interaction,
            &ScrollbarPaint::default(),
        )
        .0
        .ops
    };
    let rest = compile(None, InteractionState::default());
    let mut ops = compile(focused, interaction);
    ops.retain(|op| !rest.contains(op));
    ops
}

fn fill_color(op: &PaintOp) -> Option<Color> {
    match op {
        PaintOp::Quad { color, .. } | PaintOp::Shape { color, .. } => Some(*color),
        _ => None,
    }
}

#[test]
fn a_row_has_the_md3_state_layers_in_its_label_color() {
    for dark in [false, true] {
        let runtime = ltr(dark);
        for row in ["a", "c"] {
            let target = id(&runtime, row);
            let ink = theme(dark).on_container;
            for (what, focused, interaction, opacity) in [
                (
                    "hover",
                    None,
                    InteractionState {
                        hovered: Some(target),
                        pressed: None,
                    },
                    20,
                ),
                ("focus", Some(target), InteractionState::default(), 26),
                (
                    "press",
                    None,
                    InteractionState {
                        hovered: Some(target),
                        pressed: Some(target),
                    },
                    26,
                ),
            ] {
                let fills: Vec<_> = gained(&runtime, focused, interaction)
                    .iter()
                    .filter_map(fill_color)
                    .collect();
                assert_eq!(fills, [alpha(ink, opacity)], "{row} {what} dark={dark}");
            }
        }
    }
}

#[test]
fn an_enabled_row_has_a_press_ripple() {
    let runtime = ltr(false);
    for (row, ripple) in [("a", true), ("b", false), ("c", true), ("d", false)] {
        assert_eq!(node(&runtime, row).has_press_ripple(), ripple, "{row}");
    }
}

#[test]
fn the_focus_ring_of_a_row_is_secondary_and_3_wide() {
    for dark in [false, true] {
        let runtime = ltr(dark);
        for row in ["a", "c"] {
            let rings: Vec<_> = gained(
                &runtime,
                Some(id(&runtime, row)),
                InteractionState::default(),
            )
            .into_iter()
            .filter_map(|op| match op {
                PaintOp::Stroke { color, width, .. }
                | PaintOp::ShapeStroke { color, width, .. } => Some((color, width)),
                _ => None,
            })
            .collect();
            assert_eq!(
                rings,
                [(theme(dark).colors.secondary, 3.)],
                "{row} dark={dark}"
            );
        }
    }
}

#[test]
fn rows_reach_the_sides_of_the_menu() {
    for direction in [LayoutDirection::LeftToRight, LayoutDirection::RightToLeft] {
        let runtime = render(false, direction, "Ctrl+X");
        let menu = bounds(&runtime, id(&runtime, "menu"));
        for row in ["a", "b", "c", "d"] {
            let row = bounds(&runtime, id(&runtime, row));
            assert_eq!((row.x, row.width), (menu.x, menu.width), "{direction:?}");
        }
        assert_eq!(bounds(&runtime, id(&runtime, "a")).y, menu.y + 8.);
    }
}

#[test]
fn a_right_to_left_menu_mirrors_its_rows() {
    let runtime = render(false, LayoutDirection::RightToLeft, "Ctrl+X");
    let row = bounds(&runtime, id(&runtime, "a"));
    let x = |text| bounds(&runtime, part(&runtime, "a", text));
    let (leading, label, trailing) = (x("X"), x("Cut"), x("Ctrl+X"));
    assert_eq!(leading.x + leading.width, row.x + row.width - 12.);
    assert!(label.x + label.width <= leading.x, "{label:?} {leading:?}");
    assert_eq!(trailing.x, row.x + 12.);
}

#[test]
fn trailing_text_is_label_medium() {
    let runtime = ltr(false);
    let child = part(&runtime, "a", "Ctrl+X");
    let style = runtime.dom().get(child).unwrap().style();
    assert_eq!(
        (style.font_size, style.font_weight, style.letter_spacing),
        (12., 500, 0.5)
    );
}

/// The order of a shortcut is the order of its keys. It does not follow the
/// direction of the menu. A trailing text in an Arabic or Hebrew script keeps
/// its own direction.
#[test]
fn a_shortcut_keeps_its_order_in_a_right_to_left_menu() {
    let mut text = TextSystem::default();
    for shortcut in ["⌘C", "Ctrl+C", "⇧⌘1", "⌘1"] {
        let runtime = render(false, LayoutDirection::RightToLeft, shortcut);
        let child = part(&runtime, "a", shortcut);
        let style: TextStyle = runtime.dom().get(child).unwrap().style().text_style();
        let layout = text.text_layout_styled(shortcut, &style, None);
        let mut drawn = layout.clusters.clone();
        drawn.sort_by(|a, b| a.bounds.x.total_cmp(&b.bounds.x));
        let drawn: String = drawn.iter().map(|c| &shortcut[c.bytes.clone()]).collect();
        assert_eq!(drawn, shortcut);
    }
}

/// A fixed node is painted above the bar of a scroll area around it, so its
/// ring keeps the full width.
#[test]
fn the_focus_ring_of_a_fixed_node_is_not_cut_by_a_scrollbar() {
    let mut area = Node::new(Role::Group, "Area")
        .id("area")
        .styled(
            Style::column()
                .width(Length::Px(200.))
                .height(Length::Px(100.))
                .clip(true),
        )
        .persistent_scrollbar();
    let mut dom = MicroDom::new(Node::new(Role::Window, "Demo"));
    area = area.tab_index(-1);
    let area = dom.append(dom.root(), area).unwrap();
    let block = Style::column().height(Length::Px(400.)).shrink(0.);
    dom.append(area, Node::new(Role::Group, "").styled(block))
        .unwrap();
    let inset = Insets {
        left: Length::Px(150.),
        top: Length::Px(10.),
        right: Length::Auto,
        bottom: Length::Auto,
    };
    let fixed = Node::new(Role::Button, "Add")
        .tab_index(0)
        .focus_color(Color(0, 0, 0, 255))
        .focus_outline_width(3.)
        .styled(
            Style::column()
                .fixed(inset)
                .width(Length::Px(80.))
                .height(Length::Px(40.)),
        );
    let fixed = dom.append(area, fixed).unwrap();
    let computed = LayoutEngine::default()
        .compute(&dom, 400., 300., &mut TextSystem::default())
        .unwrap();
    let mut scrollbars = ScrollbarPaint::default();
    scrollbars.bars.insert(
        area,
        ScrollbarPaintEntry {
            alpha: 255,
            ..Default::default()
        },
    );
    let ops = DisplayList::compile_with_scrollbars(
        &dom,
        &computed,
        Some(fixed),
        &Default::default(),
        InteractionState::default(),
        &scrollbars,
    )
    .ops;
    let ring = ops
        .iter()
        .find_map(|op| match op {
            PaintOp::Stroke { rect, .. } | PaintOp::ShapeStroke { rect, .. } => Some(*rect),
            _ => None,
        })
        .expect("a focus ring");
    assert_eq!(ring.width, 80.);
}

/// A leading icon has a 24 dp place, so a narrow glyph does not move the label
/// of its row to the side.
#[test]
fn a_leading_icon_has_a_24_dp_place_beside_the_label() {
    for direction in [LayoutDirection::LeftToRight, LayoutDirection::RightToLeft] {
        let runtime = render(false, direction, "Ctrl+X");
        for (row, glyph, text) in [("a", "X", "Cut"), ("b", "Y", "Copy")] {
            let icon = bounds(&runtime, part(&runtime, row, glyph));
            let label = bounds(&runtime, part(&runtime, row, text));
            // From the start of the icon to the start of the label: 24 dp of
            // icon and 12 dp of space.
            let step = match direction {
                LayoutDirection::LeftToRight => label.x - icon.x,
                LayoutDirection::RightToLeft => icon.x + icon.width - (label.x + label.width),
            };
            assert!(
                (step - 36.).abs() < 0.5,
                "{row} {direction:?}: {step} {icon:?} {label:?}"
            );
        }
    }
}

/// A `menu_item` row shows focus only after keyboard or assistive focus, and
/// hover only for a mouse.
#[test]
fn a_row_shows_keyboard_focus_and_mouse_hover_only() {
    let runtime = ltr(false);
    for row in ["a", "c"] {
        let node = node(&runtime, row);
        assert!(node.uses_keyboard_focus_feedback(), "{row}");
        assert!(node.requires_mouse_for_hover(), "{row}");
    }
}

/// The focus stroke of `target` with a shown bar of `alpha` on `scroller`.
fn ring_beside(dom: &MicroDom, scroller: NodeId, target: NodeId, alpha: u8) -> Rect {
    let computed = LayoutEngine::default()
        .compute(dom, 400., 300., &mut TextSystem::default())
        .unwrap();
    let mut scrollbars = ScrollbarPaint::default();
    scrollbars.bars.insert(
        scroller,
        ScrollbarPaintEntry {
            alpha,
            ..Default::default()
        },
    );
    DisplayList::compile_with_scrollbars(
        dom,
        &computed,
        Some(target),
        &Default::default(),
        InteractionState::default(),
        &scrollbars,
    )
    .ops
    .iter()
    .find_map(|op| match op {
        PaintOp::Stroke { rect, .. } | PaintOp::ShapeStroke { rect, .. } => Some(*rect),
        _ => None,
    })
    .expect("a focus ring")
}

/// A 200 by 100 scroll area with a persistent bar over content 400 high.
fn scroll_area() -> (MicroDom, NodeId) {
    let mut dom = MicroDom::new(Node::new(Role::Window, "Demo"));
    let area = Node::new(Role::Group, "Area")
        .id("area")
        .tab_index(-1)
        .styled(
            Style::column()
                .width(Length::Px(200.))
                .height(Length::Px(100.))
                .clip(true),
        )
        .persistent_scrollbar();
    let area = dom.append(dom.root(), area).unwrap();
    (dom, area)
}

fn button(width: f32) -> Node {
    Node::new(Role::Button, "Add")
        .tab_index(0)
        .focus_color(Color(0, 0, 0, 255))
        .focus_outline_width(3.)
        .styled(
            Style::column()
                .width(Length::Px(width))
                .height(Length::Px(40.))
                .shrink(0.),
        )
}

fn tall() -> Node {
    Node::new(Role::Group, "").styled(Style::column().height(Length::Px(400.)).shrink(0.))
}

/// A faded bar is not painted, so it does not cut the ring.
#[test]
fn a_faded_scrollbar_does_not_cut_the_focus_ring() {
    let (mut dom, area) = scroll_area();
    let target = dom.append(area, button(200.)).unwrap();
    dom.append(area, tall()).unwrap();
    assert!(ring_beside(&dom, area, target, 255).width < 200.);
    assert_eq!(ring_beside(&dom, area, target, 0).width, 200.);
}

/// A node inside a fixed panel is painted above the bar of a scroll area
/// around the panel.
#[test]
fn a_scrollbar_outside_a_fixed_ancestor_does_not_cut_the_focus_ring() {
    let (mut dom, area) = scroll_area();
    let inset = Insets {
        left: Length::Px(150.),
        top: Length::Px(10.),
        right: Length::Auto,
        bottom: Length::Auto,
    };
    let panel = Node::new(Role::Group, "Panel").styled(
        Style::column()
            .fixed(inset)
            .width(Length::Px(80.))
            .height(Length::Px(40.)),
    );
    let panel = dom.append(area, panel).unwrap();
    let target = dom.append(panel, button(80.)).unwrap();
    dom.append(area, tall()).unwrap();
    assert_eq!(ring_beside(&dom, area, target, 255).width, 80.);
}
