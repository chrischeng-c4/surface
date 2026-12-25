//! Text that wraps at words (decision 0010): what layout asks the measurer and
//! what the display list carries.

use std::collections::BTreeMap;
use surface::{
    ExtendedDisplayList, ExtendedPaintOp, InteractionState, LayoutEngine, MicroDom, Node, NodeId,
    PaintOp, Role, Style, TextAlignment, TextMeasurer, TextStyle, TextWrap, WrappedMeasure,
    WrappedTextPaint,
};

const LONG: &str = "General settings for the whole application";

/// Ten pixels for each character. It does not override `measure_wrapped`.
struct Fixed;

impl TextMeasurer for Fixed {
    fn measure(&mut self, text: &str, size: f32, width: Option<f32>) -> (f32, f32) {
        let line = text.chars().count() as f32 * 10.;
        let limit = width.unwrap_or(line).max(1.);
        (line.min(limit), (line / limit).ceil().max(1.) * size * 1.5)
    }
}

/// Records each wrapped measure and answers with one line.
#[derive(Default)]
struct Recording {
    wrapped: Vec<(String, TextWrap, Option<f32>)>,
}

impl TextMeasurer for Recording {
    fn measure(&mut self, text: &str, size: f32, width: Option<f32>) -> (f32, f32) {
        Fixed.measure(text, size, width)
    }
    fn measure_wrapped(
        &mut self,
        text: &str,
        style: &TextStyle,
        wrap: TextWrap,
        width: Option<f32>,
    ) -> WrappedMeasure {
        self.wrapped.push((text.to_owned(), wrap, width));
        WrappedMeasure::new(width.unwrap_or(10.), style.line_height_px(), true)
    }
}

fn label(node: Node) -> Node {
    node.text(LONG)
        .styled(Style::column().width(surface::Length::Px(100.)))
}

fn text_node() -> Node {
    label(Node::new(Role::Text, LONG).id("label"))
}

/// The line height of the style of these nodes.
fn node_line() -> f32 {
    Style::column().text_style().line_height_px()
}

fn dom(node: Node) -> (MicroDom, NodeId) {
    let mut dom = MicroDom::new(Node::new(Role::Group, "").styled(Style::column()));
    let root = dom.root();
    let id = dom.append(root, node).unwrap();
    (dom, id)
}

fn height(node: Node, measurer: &mut impl TextMeasurer) -> f32 {
    let (dom, id) = dom(node);
    let computed = LayoutEngine::default()
        .compute(&dom, 400., 400., measurer)
        .unwrap();
    computed.nodes[id.index()].bounds.height
}

fn paint(node: Node) -> (ExtendedDisplayList, MicroDom) {
    let (dom, _) = dom(node);
    let computed = LayoutEngine::default()
        .compute(&dom, 400., 400., &mut Fixed)
        .unwrap();
    let list = ExtendedDisplayList::compile_with_interaction(
        &dom,
        &computed,
        None,
        &BTreeMap::new(),
        InteractionState::default(),
    );
    (list, dom)
}

fn wrapped(list: &ExtendedDisplayList) -> Vec<&WrappedTextPaint> {
    list.ops()
        .iter()
        .filter_map(|op| match op {
            ExtendedPaintOp::WrappedText(text) => Some(text),
            _ => None,
        })
        .collect()
}

#[test]
fn layout_measures_an_opted_in_node_with_its_wrap() {
    let wrap = TextWrap::words().max_lines(2);
    let mut measurer = Recording::default();
    let measured = height(text_node().text_wrap(wrap), &mut measurer);
    assert!(
        measurer
            .wrapped
            .iter()
            .any(|(text, got, width)| text == LONG && *got == wrap && *width == Some(100.)),
        "{:?}",
        measurer.wrapped
    );
    assert_eq!(measured, node_line());
}

#[test]
fn layout_does_not_ask_for_wrapped_measure_without_the_option() {
    let mut measurer = Recording::default();
    height(text_node(), &mut measurer);
    assert!(measurer.wrapped.is_empty());
}

#[test]
fn the_default_measure_keeps_the_height_within_the_line_limit() {
    let style = TextStyle::new(14.);
    let line = style.line_height_px();
    let one = Fixed.measure_wrapped(LONG, &style, TextWrap::words().max_lines(1), Some(100.));
    assert_eq!(one.height, line);
    assert!(one.cut);
    let free = Fixed.measure_wrapped(LONG, &style, TextWrap::words(), Some(100.));
    assert_eq!(free.height, Fixed.measure_text(LONG, &style, Some(100.)).1);
    assert!(!free.cut);
    assert_eq!(
        height(
            text_node().text_wrap(TextWrap::words().max_lines(2)),
            &mut Fixed
        ),
        2. * node_line()
    );
}

#[test]
fn a_new_wrap_is_measured_again() {
    let lines = |limit| dom(text_node().text_wrap(TextWrap::words().max_lines(limit)));
    let (first, id) = lines(1);
    let (second, _) = lines(3);
    let mut engine = LayoutEngine::default();
    let one = engine.compute(&first, 400., 400., &mut Fixed).unwrap();
    let three = engine.compute(&second, 400., 400., &mut Fixed).unwrap();
    assert_eq!(
        three.nodes[id.index()].bounds.height,
        3. * one.nodes[id.index()].bounds.height
    );
}

#[test]
fn paint_carries_the_whole_text_with_the_wrap_and_the_alignment() {
    let wrap = TextWrap::words().max_lines(1);
    let (list, _) = paint(
        text_node()
            .text_wrap(wrap)
            .text_alignment(TextAlignment::Center),
    );
    let runs = wrapped(&list);
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].wrap(), wrap);
    assert_eq!(runs[0].alignment(), Some(TextAlignment::Center));
    assert!(matches!(
        runs[0].run(),
        PaintOp::Text { text, .. } | PaintOp::StyledText { text, .. } if text == LONG
    ));
}

#[test]
fn a_reader_keeps_the_whole_text() {
    let (dom, id) = dom(text_node().text_wrap(TextWrap::words().max_lines(1)));
    let node = dom.get(id).unwrap();
    assert_eq!(node.text_value(), Some(LONG));
    assert_eq!(node.name(), LONG);
    let json = serde_json::to_value(node).unwrap();
    assert_eq!(json["text"], LONG);
    let restored: Node = serde_json::from_value(json).unwrap();
    assert_eq!(restored.text_wrap_mode(), node.text_wrap_mode());
}

#[test]
fn text_without_the_option_paints_as_before() {
    let (list, _) = paint(text_node());
    assert!(wrapped(&list).is_empty());
}

#[test]
fn a_text_input_ignores_the_option() {
    let input = label(Node::new(Role::TextInput, "Name").id("name"));
    let wrapping = input.clone().text_wrap(TextWrap::words().max_lines(1));
    assert_eq!(wrapping.text_wrap_mode(), None);
    assert_eq!(paint(wrapping).0, paint(input).0);
}

#[test]
fn a_node_stays_within_its_size_budget() {
    // Above 1024 bytes a `Vec` of nodes starts with one element, not four.
    #[cfg(target_pointer_width = "64")]
    {
        let size = std::mem::size_of::<Node>();
        assert!(size <= 1024, "Node is {size} bytes");
    }
}
