use super::*;
use crate::{Role, TextSpan, TextWrap, WrappedMeasure};

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn range(&mut self, upper: usize) -> usize {
        (self.next_u64() as usize) % upper
    }

    fn chance(&mut self, num: usize, den: usize) -> bool {
        self.range(den) < num
    }
}

struct DeterministicMeasurer;

impl TextMeasurer for DeterministicMeasurer {
    fn measure(&mut self, text: &str, font_size: f32, width: Option<f32>) -> (f32, f32) {
        let raw_w = text.chars().count() as f32 * font_size * 0.55;
        let line_h = font_size * 1.5;
        match width {
            Some(limit) if limit.is_finite() && limit > 0. && raw_w > limit => {
                let lines = (raw_w / limit).ceil().max(1.);
                (limit, lines * line_h)
            }
            _ => (raw_w, line_h),
        }
    }

    fn measure_wrapped(
        &mut self,
        text: &str,
        style: &TextStyle,
        wrap: TextWrap,
        width: Option<f32>,
    ) -> WrappedMeasure {
        let (w, h) = self.measure_text(text, style, width);
        let limit = wrap.line_limit().map_or(f32::INFINITY, |lines| {
            f32::from(lines) * style.line_height_px()
        });
        WrappedMeasure::new(w, h.min(limit), h > limit + 0.5)
    }
}

#[derive(Debug)]
struct RandomGroup;

impl MeasuredGroupLayout for RandomGroup {
    fn measure(
        &self,
        children: &[&Node],
        available_width: Option<f32>,
        fonts: &mut dyn TextMeasurer,
    ) -> (f32, f32) {
        let mut max_w: f32 = 8.0;
        let mut total_h: f32 = 4.0;
        for child in children {
            if let Some(text) = child.text_value() {
                let (w, h) = fonts.measure_text(text, &child.style().text_style(), available_width);
                max_w = max_w.max(w);
                total_h += h;
            }
        }
        let w = match available_width {
            Some(limit) => max_w.min(limit),
            None => max_w,
        };
        (w, total_h)
    }

    fn place(
        &self,
        children: &[&Node],
        (width, _): (f32, f32),
        _: &mut dyn TextMeasurer,
    ) -> Vec<Rect> {
        children
            .iter()
            .enumerate()
            .map(|(i, _)| Rect::new(0., i as f32 * 16., width, 16.))
            .collect()
    }
}

fn random_length(rng: &mut Rng, allow_percent: bool) -> Length {
    match rng.range(if allow_percent { 5 } else { 4 }) {
        0..=2 => Length::Auto,
        3 => Length::Px([0., 16., 48., 120., 240.][rng.range(5)]),
        _ => Length::Percent([0.25, 0.5, 0.75, 1.0][rng.range(4)]),
    }
}

fn random_style(rng: &mut Rng, allow_fixed_abs: bool) -> Style {
    let mut s = if rng.chance(1, 2) {
        Style::row()
    } else {
        Style::column()
    };
    s.display = match rng.range(10) {
        0 => Display::Block,
        1 => Display::None,
        _ => Display::Flex,
    };
    s.wrap = rng.chance(1, 4);
    s.grow = [0., 0., 1., 2.][rng.range(4)];
    s.shrink = [0., 1., 2.][rng.range(3)];
    s.width = random_length(rng, true);
    s.height = random_length(rng, true);
    s.min_width = [0., 0., 12., 40.][rng.range(4)];
    s.min_height = [0., 0., 10., 30.][rng.range(4)];
    s.max_width = random_length(rng, true);
    s.max_height = random_length(rng, true);
    s.padding = [0., 2., 6.][rng.range(3)];
    s.gap = [0., 4., 8.][rng.range(3)];
    s.align = [Align::Start, Align::Center, Align::End, Align::Stretch][rng.range(4)];
    s.justify = [
        Align::Start,
        Align::Center,
        Align::End,
        Align::SpaceBetween,
        Align::SpaceAround,
        Align::SpaceEvenly,
    ][rng.range(6)];
    s.clip = rng.chance(1, 3);
    if s.clip && rng.chance(1, 2) {
        s.scroll_x = [0., 8.][rng.range(2)];
        s.scroll_y = [0., 12.][rng.range(2)];
    }
    if allow_fixed_abs {
        match rng.range(12) {
            0 => {
                s.position = Position::Absolute;
                s.inset.left = random_length(rng, true);
                s.inset.top = random_length(rng, true);
            }
            1 => {
                s.position = Position::Fixed;
                s.inset.left = Length::Px(10.);
                s.inset.top = Length::Px(10.);
            }
            _ => {}
        }
    }
    s.font_size = [12., 14., 18.][rng.range(3)];
    s
}

const SAMPLES: &[&str] = &[
    "",
    "hi",
    "alpha beta gamma",
    "a longer sentence with several words to wrap across narrow flex lines",
    "日本語とEnglishの混在テキスト",
];

fn random_dom(rng: &mut Rng) -> (MicroDom, Vec<NodeId>, Vec<NodeId>) {
    let mut root_style = random_style(rng, false);
    root_style.display = Display::Flex;
    let mut dom = MicroDom::new(Node::new(Role::Window, "Root").styled(root_style));
    let mut containers = vec![dom.root()];
    let mut text_nodes = Vec::new();
    let mut plain_text_nodes = Vec::new();
    let node_count = 6 + rng.range(14);
    for _ in 0..node_count {
        let parent = containers[rng.range(containers.len())];
        match rng.range(6) {
            0..=1 => {
                let style = random_style(rng, true);
                let mut node = Node::new(Role::Group, "C").styled(style);
                if rng.chance(1, 5) {
                    node = node.shrink_to_fit_width();
                }
                if rng.chance(1, 5) {
                    node = node.shrink_to_fit_height();
                }
                let id = dom.append(parent, node).unwrap();
                containers.push(id);
            }
            2 => {
                let text = SAMPLES[rng.range(SAMPLES.len())];
                let style = random_style(rng, true);
                let id = dom
                    .append(parent, Node::new(Role::Text, "T").text(text).styled(style))
                    .unwrap();
                text_nodes.push(id);
                plain_text_nodes.push(id);
            }
            3 => {
                let text = SAMPLES[1 + rng.range(SAMPLES.len() - 1)];
                let wrap = match rng.range(3) {
                    0 => TextWrap::words(),
                    1 => TextWrap::words().max_lines(1),
                    _ => TextWrap::words().max_lines(2),
                };
                let style = random_style(rng, true);
                let id = dom
                    .append(
                        parent,
                        Node::new(Role::Text, "W")
                            .text(text)
                            .text_wrap(wrap)
                            .styled(style),
                    )
                    .unwrap();
                text_nodes.push(id);
                plain_text_nodes.push(id);
            }
            4 => {
                let a = SAMPLES[rng.range(SAMPLES.len())];
                let b = SAMPLES[rng.range(SAMPLES.len())];
                let style = random_style(rng, true);
                let id = dom
                    .append(
                        parent,
                        Node::new(Role::Text, "S")
                            .text_spans(vec![TextSpan::new(a), TextSpan::new(b).bold()])
                            .styled(style),
                    )
                    .unwrap();
                text_nodes.push(id);
            }
            _ => {
                let style = random_style(rng, true);
                let group = dom
                    .append(
                        parent,
                        Node::new(Role::Group, "MG")
                            .styled(style)
                            .measured_group(RandomGroup),
                    )
                    .unwrap();
                let text = SAMPLES[1 + rng.range(SAMPLES.len() - 1)];
                dom.append(group, Node::new(Role::Text, "MGC").text(text))
                    .unwrap();
            }
        }
    }
    (dom, text_nodes, plain_text_nodes)
}

#[test]
fn measure_cache_handles_non_finite_and_signed_zero_widths() {
    assert_eq!(std::mem::size_of::<MeasureCacheEntry>(), 20);

    let mut cache = MeasureCache::default();
    cache.begin(2);
    let calls = std::cell::Cell::new(0usize);

    let mut query = |node: usize, limit: Option<f32>, ret: (f32, f32)| {
        cache.get_or_insert(node, limit, || {
            calls.set(calls.get() + 1);
            ret
        })
    };

    assert_eq!(query(0, None, (10., 20.)), (10., 20.));
    assert_eq!(query(0, None, (99., 99.)), (10., 20.));
    assert_eq!(calls.get(), 1);

    // +0.0 and -0.0 have distinct bit patterns.
    assert_eq!(query(0, Some(0.0), (1., 2.)), (1., 2.));
    assert_eq!(query(0, Some(-0.0), (3., 4.)), (3., 4.));
    assert_eq!(query(0, Some(0.0), (99., 99.)), (1., 2.));
    assert_eq!(query(0, Some(-0.0), (99., 99.)), (3., 4.));
    assert_eq!(calls.get(), 3);

    // +inf and -inf are distinct and cached cleanly.
    assert_eq!(query(0, Some(f32::INFINITY), (5., 6.)), (5., 6.));
    assert_eq!(query(0, Some(f32::INFINITY), (99., 99.)), (5., 6.));
    assert_eq!(query(0, Some(f32::NEG_INFINITY), (7., 8.)), (7., 8.));
    assert_eq!(query(0, Some(f32::NEG_INFINITY), (99., 99.)), (7., 8.));
    assert_eq!(calls.get(), 5);

    // All NaN payloads map to one canonical key and do not grow the list.
    let other_nan = f32::from_bits(0x7fc0_0001);
    assert!(other_nan.is_nan());
    assert_eq!(query(0, Some(f32::NAN), (11., 12.)), (11., 12.));
    assert_eq!(query(0, Some(other_nan), (99., 99.)), (11., 12.));
    assert_eq!(calls.get(), 6);
    assert_eq!(cache.entries.len(), 6);

    cache.clear();
    assert!(cache.entries.is_empty());
    assert!(cache.heads.is_empty());
}

#[test]
fn two_thousand_random_trees_match_uncached_fresh_and_reused() {
    let mut rng = Rng::new(0x5u64.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    let mut reused_cached = LayoutEngine::default();
    let mut reused_uncached = LayoutEngine::default();
    let mut m_cached = DeterministicMeasurer;
    let mut m_uncached = DeterministicMeasurer;

    for case in 0..2_000 {
        let (mut dom, text_nodes, plain_text_nodes) = random_dom(&mut rng);
        let width = [240., 400., 800., 1200.][rng.range(4)];
        let height = [180., 320., 600., 800.][rng.range(4)];

        // Fresh engine comparison.
        let mut fresh_cached = LayoutEngine::default();
        let mut fresh_uncached = LayoutEngine::default();
        let expected = fresh_uncached
            .compute_inner(&dom, width, height, &mut m_uncached, false)
            .unwrap();
        let actual = fresh_cached
            .compute(&dom, width, height, &mut m_cached)
            .unwrap();
        assert_eq!(actual, expected, "fresh mismatch at case {case}");

        // Reused engine comparison (first frame, then mutated frame).
        let expected_r1 = reused_uncached
            .compute_inner(&dom, width, height, &mut m_uncached, false)
            .unwrap();
        let actual_r1 = reused_cached
            .compute(&dom, width, height, &mut m_cached)
            .unwrap();
        assert_eq!(
            actual_r1, expected_r1,
            "reused frame 1 mismatch at case {case}"
        );

        if !plain_text_nodes.is_empty() && rng.chance(1, 2) {
            let target = plain_text_nodes[rng.range(plain_text_nodes.len())];
            let new_text = SAMPLES[rng.range(SAMPLES.len())];
            dom.set_text(target, new_text).unwrap();
            if plain_text_nodes.len() >= 2 && rng.chance(1, 2) {
                let second = plain_text_nodes[rng.range(plain_text_nodes.len())];
                let second_text = SAMPLES[rng.range(SAMPLES.len())];
                dom.set_text(second, second_text).unwrap();
            }
        } else if !text_nodes.is_empty() && rng.chance(1, 2) {
            let target = text_nodes[rng.range(text_nodes.len())];
            let new_style = random_style(&mut rng, false);
            dom.set_style(target, new_style).unwrap();
        } else {
            let new_text = SAMPLES[rng.range(SAMPLES.len())];
            dom.append(dom.root(), Node::new(Role::Text, "Mut").text(new_text))
                .unwrap();
        }
        let width2 = [300., 640., 960.][rng.range(3)];
        let expected_r2 = reused_uncached
            .compute_inner(&dom, width2, height, &mut m_uncached, false)
            .unwrap();
        let actual_r2 = reused_cached
            .compute(&dom, width2, height, &mut m_cached)
            .unwrap();
        assert_eq!(
            actual_r2, expected_r2,
            "reused frame 2 mismatch at case {case}"
        );
    }
}
