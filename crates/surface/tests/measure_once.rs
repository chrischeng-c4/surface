use std::collections::HashMap;
use surface::{
    Align, LayoutEngine, LayoutError, Length, MeasuredGroupLayout, MicroDom, Node, Rect, Role,
    Style, TextMeasurer, TextSpan, TextStyle, TextWrap, WrappedMeasure,
};

struct CountingMeasurer {
    char_width: f32,
    text_calls: HashMap<(String, Option<u32>), usize>,
    wrapped_calls: HashMap<(String, Option<u32>), usize>,
    spans_calls: HashMap<(String, Option<u32>), usize>,
    total_calls: usize,
}

impl CountingMeasurer {
    fn new(char_width: f32) -> Self {
        Self {
            char_width,
            text_calls: HashMap::new(),
            wrapped_calls: HashMap::new(),
            spans_calls: HashMap::new(),
            total_calls: 0,
        }
    }

    fn width_key(width: Option<f32>) -> Option<u32> {
        width.map(|w| {
            if w.is_nan() {
                f32::NAN.to_bits()
            } else {
                w.to_bits()
            }
        })
    }

    fn measure_simple(&self, text: &str, font_size: f32, width: Option<f32>) -> (f32, f32) {
        let raw_w = text.chars().count() as f32 * self.char_width;
        let line_h = font_size * 1.5;
        match width {
            Some(limit) if limit > 0. && raw_w > limit => {
                let lines = (raw_w / limit).ceil().max(1.);
                (limit, lines * line_h)
            }
            _ => (raw_w, line_h),
        }
    }
}

impl TextMeasurer for CountingMeasurer {
    fn measure(&mut self, text: &str, font_size: f32, width: Option<f32>) -> (f32, f32) {
        self.measure_simple(text, font_size, width)
    }

    fn measure_text(&mut self, text: &str, style: &TextStyle, width: Option<f32>) -> (f32, f32) {
        self.total_calls += 1;
        *self
            .text_calls
            .entry((text.to_owned(), Self::width_key(width)))
            .or_insert(0) += 1;
        self.measure_simple(text, style.font_size, width)
    }

    fn measure_wrapped(
        &mut self,
        text: &str,
        style: &TextStyle,
        wrap: TextWrap,
        width: Option<f32>,
    ) -> WrappedMeasure {
        self.total_calls += 1;
        *self
            .wrapped_calls
            .entry((text.to_owned(), Self::width_key(width)))
            .or_insert(0) += 1;
        let (w, h) = self.measure_simple(text, style.font_size, width);
        let limit = wrap.line_limit().map_or(f32::INFINITY, |lines| {
            f32::from(lines) * style.line_height_px()
        });
        WrappedMeasure::new(w, h.min(limit), h > limit + 0.5)
    }

    fn measure_spans(
        &mut self,
        spans: &[TextSpan],
        style: &TextStyle,
        width: Option<f32>,
    ) -> (f32, f32) {
        self.total_calls += 1;
        let joined: String = spans.iter().map(|s| s.text.as_str()).collect();
        *self
            .spans_calls
            .entry((joined.clone(), Self::width_key(width)))
            .or_insert(0) += 1;
        self.measure_simple(&joined, style.font_size, width)
    }
}

/// Build a nested container tree with row, column, scroll, `max_height`, and `grow`
/// matching the shape reported in issue #683.
fn nested_dom(depth: usize) -> MicroDom {
    let mut dom = MicroDom::new(
        Node::new(Role::Window, "Window").styled(Style::column().padding(8.).gap(6.)),
    );
    let mut parent = dom.root();
    for level in 0..depth {
        let style = match level % 4 {
            0 => Style::column().grow(1.).gap(4.).padding(4.),
            1 => Style::row().align(Align::Start).gap(8.).padding(4.),
            2 => {
                let mut s = Style::column().clip(true).gap(4.).padding(6.);
                s.scroll_y = 12.;
                s.max_height = Length::Px(480.);
                s
            }
            _ => Style::row().grow(1.).gap(6.).padding(4.),
        };
        let container = dom
            .append(
                parent,
                Node::new(Role::Group, format!("level-{level}")).styled(style),
            )
            .unwrap();
        if level + 1 == depth {
            dom.append(
                container,
                Node::new(Role::Text, "Leaf").text(format!("deep-plain-text-d{depth}")),
            )
            .unwrap();
            dom.append(
                container,
                Node::new(Role::Text, "Neighbour").text(format!("deep-neighbour-d{depth}")),
            )
            .unwrap();
            dom.append(
                container,
                Node::new(Role::Text, "Wrapped")
                    .text(format!(
                        "deep wrapped text with several words at depth {depth}"
                    ))
                    .text_wrap(TextWrap::words().max_lines(2)),
            )
            .unwrap();
            dom.append(
                container,
                Node::new(Role::Text, "Spans").text_spans(vec![
                    TextSpan::new(format!("span-a-d{depth} ")),
                    TextSpan::new("span-b"),
                ]),
            )
            .unwrap();
        }
        parent = container;
    }
    dom
}

#[test]
fn nested_containers_measure_each_node_and_width_once() {
    for depth in [2, 4, 6, 8] {
        let dom = nested_dom(depth);
        let mut measurer = CountingMeasurer::new(8.0);
        LayoutEngine::default()
            .compute(&dom, 1200., 800., &mut measurer)
            .unwrap();
        assert!(
            !measurer.text_calls.is_empty(),
            "depth {depth}: expected plain text measure calls"
        );
        assert!(
            !measurer.wrapped_calls.is_empty(),
            "depth {depth}: expected wrapped text measure calls"
        );
        assert!(
            !measurer.spans_calls.is_empty(),
            "depth {depth}: expected spans measure calls"
        );
        for ((text, width), count) in &measurer.text_calls {
            assert_eq!(
                *count, 1,
                "depth {depth}: plain text {text:?} at width {width:?} measured {count} times"
            );
        }
        for ((text, width), count) in &measurer.wrapped_calls {
            assert_eq!(
                *count, 1,
                "depth {depth}: wrapped text {text:?} at width {width:?} measured {count} times"
            );
        }
        for ((text, width), count) in &measurer.spans_calls {
            assert_eq!(
                *count, 1,
                "depth {depth}: spans {text:?} at width {width:?} measured {count} times"
            );
        }
    }
}

#[test]
fn cache_is_cleared_between_compute_calls_and_preserves_taffy_reuse() {
    let mut dom = MicroDom::new(
        Node::new(Role::Window, "Window").styled(Style::column().align(Align::Start).padding(8.)),
    );
    let label = dom
        .append(dom.root(), Node::new(Role::Text, "Label").text("hello"))
        .unwrap();

    let mut engine = LayoutEngine::default();
    let mut measurer = CountingMeasurer::new(8.0);
    let first = engine.compute(&dom, 400., 200., &mut measurer).unwrap();
    assert_eq!(first.nodes[label.index()].bounds.width, 40.0);

    // Measurer changes its answer (e.g. a font was added), but the DOM and
    // viewport are unchanged: Taffy keeps its own cached layout for unchanged
    // nodes and does not call the measurer.
    measurer.char_width = 16.0;
    let calls_before_unchanged = measurer.total_calls;
    let unchanged = engine.compute(&dom, 400., 200., &mut measurer).unwrap();
    assert_eq!(measurer.total_calls, calls_before_unchanged);
    assert_eq!(unchanged.nodes[label.index()].bounds.width, 40.0);

    // Once topology changes (or Taffy re-measures), our per-compute cache must
    // not return the stale answer from the earlier compute call.
    dom.append(dom.root(), Node::new(Role::Text, "Extra").text("x"))
        .unwrap();
    let after_change = engine.compute(&dom, 400., 200., &mut measurer).unwrap();
    assert_eq!(after_change.nodes[label.index()].bounds.width, 80.0);
}

#[derive(Debug)]
struct InvalidGroup;

impl MeasuredGroupLayout for InvalidGroup {
    fn measure(&self, _: &[&Node], _: Option<f32>, _: &mut dyn TextMeasurer) -> (f32, f32) {
        (f32::NAN, 12.0)
    }

    fn place(&self, _: &[&Node], _: (f32, f32), _: &mut dyn TextMeasurer) -> Vec<Rect> {
        Vec::new()
    }
}

#[test]
fn invalid_measured_group_fails_and_does_not_leak_cache_to_next_compute() {
    let mut bad_dom = MicroDom::new(
        Node::new(Role::Window, "Window").styled(Style::column().align(Align::Start)),
    );
    bad_dom
        .append(bad_dom.root(), Node::new(Role::Text, "Label").text("hello"))
        .unwrap();
    let group = bad_dom
        .append(
            bad_dom.root(),
            Node::new(Role::Group, "Bad").measured_group(InvalidGroup),
        )
        .unwrap();

    let mut engine = LayoutEngine::default();
    let mut measurer = CountingMeasurer::new(8.0);
    let err = engine
        .compute(&bad_dom, 400., 200., &mut measurer)
        .unwrap_err();
    assert!(matches!(err, LayoutError::InvalidStyle(i) if i == group.index()));

    // Next compute on the same engine with a changed measurer must not see
    // any stale entries left over from the failed compute.
    let mut good_dom = MicroDom::new(
        Node::new(Role::Window, "Window").styled(Style::column().align(Align::Start)),
    );
    let label = good_dom
        .append(
            good_dom.root(),
            Node::new(Role::Text, "Label").text("hello"),
        )
        .unwrap();
    measurer.char_width = 16.0;
    let computed = engine
        .compute(&good_dom, 400., 200., &mut measurer)
        .unwrap();
    assert_eq!(computed.nodes[label.index()].bounds.width, 80.0);
}

#[derive(Clone, Copy)]
enum Leaf {
    Text(&'static str),
    Spans(&'static str, &'static str),
}

fn three_leaf_dom(leaves: [Leaf; 3]) -> (MicroDom, [surface::NodeId; 3]) {
    let mut dom = MicroDom::new(
        Node::new(Role::Window, "Window").styled(Style::column().align(Align::Start)),
    );
    let mut ids = [dom.root(); 3];
    for (slot, leaf) in ids.iter_mut().zip(leaves) {
        let node = match leaf {
            Leaf::Text(text) => Node::new(Role::Text, "Leaf").text(text),
            Leaf::Spans(a, b) => {
                Node::new(Role::Text, "Leaf").text_spans(vec![TextSpan::new(a), TextSpan::new(b)])
            }
        };
        *slot = dom.append(dom.root(), node).unwrap();
    }
    (dom, ids)
}

#[test]
fn reused_tree_updated_nodes_keep_distinct_cache_indices() {
    let mut reused = LayoutEngine::default();
    let mut m_reused = CountingMeasurer::new(8.0);
    let mut m_fresh = CountingMeasurer::new(8.0);

    let steps = [
        (
            "initial text",
            [Leaf::Text("a"), Leaf::Text("bb"), Leaf::Text("ccc")],
        ),
        (
            "change second and third text nodes",
            [
                Leaf::Text("a"),
                Leaf::Text("second-text"),
                Leaf::Text("third-much-longer-text"),
            ],
        ),
        (
            "change second and third text nodes to spans",
            [
                Leaf::Text("a"),
                Leaf::Spans("sp-", "two"),
                Leaf::Spans("longer-span-", "three"),
            ],
        ),
        (
            "change second node back to text",
            [
                Leaf::Text("a"),
                Leaf::Text("back-to-text"),
                Leaf::Spans("longer-span-", "three"),
            ],
        ),
        (
            "change third node back to text",
            [
                Leaf::Text("a"),
                Leaf::Text("back-to-text"),
                Leaf::Text("final-text-three-long"),
            ],
        ),
    ];

    for (label, leaves) in steps {
        let (dom, ids) = three_leaf_dom(leaves);
        let actual = reused.compute(&dom, 400., 200., &mut m_reused).unwrap();
        let expected = LayoutEngine::default()
            .compute(&dom, 400., 200., &mut m_fresh)
            .unwrap();
        assert_eq!(actual.nodes.len(), expected.nodes.len(), "{label}");
        for (a, e) in actual.nodes.iter().zip(&expected.nodes) {
            assert_eq!(
                a.bounds, e.bounds,
                "{label}: bounds mismatch for {:?}",
                a.id
            );
            assert_eq!(a.clip, e.clip, "{label}: clip mismatch for {:?}", a.id);
        }
        let w0 = actual.nodes[ids[0].index()].bounds.width;
        let w1 = actual.nodes[ids[1].index()].bounds.width;
        let w2 = actual.nodes[ids[2].index()].bounds.width;
        assert!(
            w0 != w1 && w1 != w2 && w0 != w2,
            "{label}: expected distinct widths, got {w0}, {w1}, {w2}"
        );
    }
}
