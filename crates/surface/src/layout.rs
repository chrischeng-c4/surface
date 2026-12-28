//! Retained Taffy layout with renderer-supplied text measurement.
use crate::{
    microdom::AbsoluteOverlayFit, Align, Direction, Display, Edges, Length, MicroDom, Node, NodeId,
    OverlayBoundary, OverlayHorizontalEdge, Position, Rect, Style, TextAlignment, TextStyle,
};
use std::sync::Arc;
use taffy::prelude as t;

/// A renderer must use the same font metrics here and during text painting.
pub trait TextMeasurer {
    /// With a style `line_height`, the default `measure_text` assumes this
    /// returns a height for a 1.5 x `font_size` line. Override `measure_text`
    /// if your measurer uses another line height.
    fn measure(&mut self, text: &str, font_size: f32, width: Option<f32>) -> (f32, f32);
    /// Measure with a full text style. The default keeps size-only measurers
    /// working: it scales the measured height to the requested line height.
    fn measure_text(&mut self, text: &str, style: &TextStyle, width: Option<f32>) -> (f32, f32) {
        let (w, h) = self.measure(text, style.font_size, width);
        match style.line_height {
            // Multiply before dividing so exact ratios stay exact in f32.
            Some(lh) => (w, h * lh / (style.font_size * 1.5)),
            None => (w, h),
        }
    }
    /// Measure inline styled spans with a base text style. The default
    /// concatenates span text and delegates to `measure_text`.
    fn measure_spans(
        &mut self,
        spans: &[crate::TextSpan],
        style: &TextStyle,
        width: Option<f32>,
    ) -> (f32, f32) {
        let joined: String = spans.iter().map(|s| s.text.as_str()).collect();
        self.measure_text(&joined, style, width)
    }
    /// Measure text that wraps at words, for a node with
    /// [`crate::Node::text_wrap`]. A renderer that paints such text must use
    /// the same lines. The default measures as usual, limits the height to the
    /// line limit and reports no cut.
    fn measure_wrapped(
        &mut self,
        text: &str,
        style: &TextStyle,
        wrap: crate::TextWrap,
        width: Option<f32>,
    ) -> crate::WrappedMeasure {
        let (width, height) = self.measure_text(text, style, width);
        let limit = wrap.line_limit().map_or(f32::INFINITY, |lines| {
            f32::from(lines) * style.line_height_px()
        });
        // Half a pixel of slack: a measurer may round a height up.
        crate::WrappedMeasure::new(width, height.min(limit), height > limit + 0.5)
    }
    /// The cell size of a character grid shaped with `style`, from
    /// [`crate::CellGrid::text_style`]. The width is the advance of "0" and
    /// the height is the style's line height. A renderer that draws grids
    /// must use the same values.
    fn cell_metrics(&mut self, style: &TextStyle) -> crate::CellMetrics {
        crate::CellMetrics {
            width: self.measure_text("0", style, None).0,
            height: style.line_height_px(),
        }
    }
    /// Cluster geometry with a full text style. The default scales every
    /// vertical value of the size-only layout to the requested line height.
    fn text_layout_styled(
        &mut self,
        text: &str,
        style: &TextStyle,
        width: Option<f32>,
    ) -> crate::TextLayout {
        let mut layout = self.text_layout(text, style.font_size, width);
        if let Some(k) = style.line_height_scale() {
            for cluster in &mut layout.clusters {
                cluster.bounds.y *= k;
                cluster.bounds.height *= k;
            }
            layout.line_height *= k;
            layout.height *= k;
        }
        layout
    }
    /// Wrapped editor geometry with an explicit physical alignment per line.
    /// Override when the renderer's shaper can align its own glyphs.
    fn text_layout_aligned_styled(
        &mut self,
        text: &str,
        style: &TextStyle,
        width: f32,
        alignment: TextAlignment,
    ) -> crate::TextLayout {
        let mut layout = self.text_layout_styled(text, style, Some(width));
        for line in layout
            .clusters
            .chunk_by_mut(|left, right| left.bounds.y == right.bounds.y)
        {
            let (start, end) = line.iter().fold(
                (f32::INFINITY, f32::NEG_INFINITY),
                |(start, end), cluster| {
                    let bounds = cluster.bounds;
                    (start.min(bounds.x), end.max(bounds.x + bounds.width))
                },
            );
            let space = (width - (end - start).max(1.)).max(0.);
            let target = match alignment {
                TextAlignment::Left => 0.,
                TextAlignment::Center => space / 2.,
                TextAlignment::Right => space,
            };
            for cluster in line {
                cluster.bounds.x += target - start;
            }
        }
        layout
    }
    fn text_layout(&mut self, text: &str, font_size: f32, width: Option<f32>) -> crate::TextLayout {
        let line_height = font_size * 1.5;
        let mut clusters = Vec::new();
        let mut x = 0.;
        let mut y = 0.;
        for (start, c) in text.char_indices() {
            if c == '\n' {
                x = 0.;
                y += line_height;
                continue;
            }
            let (w, _) = self.measure(&c.to_string(), font_size, None);
            if width.is_some_and(|limit| x + w > limit) && x > 0. {
                x = 0.;
                y += line_height;
            }
            clusters.push(crate::TextCluster {
                bytes: start..start + c.len_utf8(),
                bounds: Rect::new(x, y, w, line_height),
                rtl: false,
            });
            x += w;
        }
        crate::TextLayout {
            clusters,
            line_height,
            text_len: text.len(),
            height: y + line_height,
        }
    }
}
/// Measure a group as a single layout item and place its direct flow children.
///
/// The children keep their authored semantics and paint order. The group
/// owns placement and the usual ancestor and group clipping applies. Measured
/// sizes and placed rectangles must be finite and have nonnegative dimensions.
pub trait MeasuredGroupLayout: std::fmt::Debug + Send + Sync {
    /// Allow direct children that have their own measured layout.
    ///
    /// Each child places its descendants within the size given by this
    /// group. Normal flow containers with descendants and out-of-flow
    /// children remain unsupported.
    fn places_measured_groups(&self) -> bool {
        false
    }

    /// Return the group's desired content size within the available width.
    fn measure(
        &self,
        children: &[&Node],
        available_width: Option<f32>,
        fonts: &mut dyn TextMeasurer,
    ) -> (f32, f32);

    /// Return one group-relative rectangle per child in authored order.
    /// `size` is the group's final outer size, including any style padding.
    fn place(
        &self,
        children: &[&Node],
        size: (f32, f32),
        fonts: &mut dyn TextMeasurer,
    ) -> Vec<Rect>;
}

#[derive(Clone, Debug)]
pub(crate) struct MeasuredGroup(pub(crate) Arc<dyn MeasuredGroupLayout>);

impl PartialEq for MeasuredGroup {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

type FixedPlace = dyn Fn((f32, f32), Rect) -> Rect + Send + Sync;

#[derive(Clone)]
pub(crate) struct FixedPlacement(pub(crate) Arc<FixedPlace>);

impl std::fmt::Debug for FixedPlacement {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("FixedPlacement")
    }
}

impl PartialEq for FixedPlacement {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum LayoutError {
    #[error("viewport must be finite and positive")]
    InvalidViewport,
    #[error("invalid layout value on node {0}")]
    InvalidStyle(usize),
    #[error(transparent)]
    Taffy(#[from] taffy::TaffyError),
}
#[derive(Clone, Debug, PartialEq)]
struct Input {
    text: Option<String>,
    spans: Option<Vec<crate::TextSpan>>,
    wrap: Option<crate::TextWrap>,
    style: Style,
    aspect_ratio: Option<f32>,
    shrink: bool,
    reverse_row: bool,
    children: Vec<NodeId>,
    measured: bool,
}

impl Input {
    fn taffy_style(&self) -> t::Style {
        style(
            &self.style,
            self.aspect_ratio,
            self.shrink,
            self.reverse_row,
        )
    }
}
enum MeasureContext {
    Text {
        index: usize,
        text: String,
        style: TextStyle,
        wrap: Option<crate::TextWrap>,
    },
    Spans {
        index: usize,
        spans: Vec<crate::TextSpan>,
        style: TextStyle,
    },
    Group(NodeId),
}

const NO_CACHE_ENTRY: u32 = u32::MAX;

#[derive(Clone, Copy)]
struct MeasureCacheEntry {
    width: Option<u32>,
    size: (f32, f32),
    next: u32,
}

#[derive(Default)]
struct MeasureCache {
    heads: Vec<u32>,
    entries: Vec<MeasureCacheEntry>,
}

impl MeasureCache {
    fn key(limit: Option<f32>) -> Option<u32> {
        limit.map(|w| {
            if w.is_nan() {
                f32::NAN.to_bits()
            } else {
                w.to_bits()
            }
        })
    }

    fn begin(&mut self, node_count: usize) {
        self.entries.clear();
        self.heads.clear();
        self.heads.resize(node_count, NO_CACHE_ENTRY);
    }

    fn clear(&mut self) {
        self.entries.clear();
        self.heads.clear();
    }

    fn get_or_insert(
        &mut self,
        node_index: usize,
        limit: Option<f32>,
        measure: impl FnOnce() -> (f32, f32),
    ) -> (f32, f32) {
        let key = Self::key(limit);
        let Some(&head) = self.heads.get(node_index) else {
            return measure();
        };
        let mut cursor = head;
        while cursor != NO_CACHE_ENTRY {
            let entry = self.entries[cursor as usize];
            if entry.width == key {
                return entry.size;
            }
            cursor = entry.next;
        }
        let size = measure();
        if let Ok(entry_index) = u32::try_from(self.entries.len()) {
            if entry_index != NO_CACHE_ENTRY {
                self.entries.push(MeasureCacheEntry {
                    width: key,
                    size,
                    next: head,
                });
                self.heads[node_index] = entry_index;
            }
        }
        size
    }
}

fn valid_size(width: f32, height: f32) -> bool {
    width.is_finite() && height.is_finite() && width >= 0. && height >= 0.
}

fn valid_placement(rect: Rect) -> bool {
    valid_size(rect.width, rect.height)
        && rect.x.is_finite()
        && rect.y.is_finite()
        && (rect.x + rect.width).is_finite()
        && (rect.y + rect.height).is_finite()
}

fn measured_children(dom: &MicroDom, id: NodeId) -> Vec<&Node> {
    dom.children(id)
        .map(|child| dom.get(child).expect("valid measured group child"))
        .collect()
}

pub struct LayoutEngine {
    tree: t::TaffyTree<MeasureContext>,
    ids: Vec<t::NodeId>,
    previous: Vec<Input>,
    viewport: Option<t::NodeId>,
    measure_cache: MeasureCache,
}
impl Default for LayoutEngine {
    fn default() -> Self {
        Self {
            tree: t::TaffyTree::new(),
            ids: Vec::new(),
            previous: Vec::new(),
            viewport: None,
            measure_cache: MeasureCache::default(),
        }
    }
}
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ComputedNode {
    pub id: NodeId,
    pub bounds: Rect,
    pub clip: Rect,
}
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ComputedDom {
    pub viewport: Rect,
    pub nodes: Vec<ComputedNode>,
    pub paint_order: Vec<NodeId>,
}
impl ComputedDom {
    /// Last-painted visible enabled control wins. Containers do not steal input.
    pub fn hit_test(&self, dom: &MicroDom, x: f32, y: f32) -> Option<NodeId> {
        self.hit_test_where(dom, x, y, |_| true)
    }

    /// Find the last-painted visible enabled control accepted by `eligible`.
    pub fn hit_test_where(
        &self,
        dom: &MicroDom,
        x: f32,
        y: f32,
        mut eligible: impl FnMut(NodeId) -> bool,
    ) -> Option<NodeId> {
        self.paint_order.iter().rev().copied().find(|id| {
            let n = &self.nodes[id.index()];
            dom.get(*id).is_ok_and(|node| node.is_focusable())
                && n.bounds.contains(x, y)
                && n.clip.contains(x, y)
                && eligible(*id)
        })
    }

    /// Nodes whose bounds or clip differ from an earlier frame, or that the
    /// earlier frame did not have. Index order.
    pub fn changed_since(&self, previous: &ComputedDom) -> Vec<NodeId> {
        self.nodes
            .iter()
            .filter(|node| {
                previous
                    .nodes
                    .get(node.id.index())
                    .is_none_or(|old| old.bounds != node.bounds || old.clip != node.clip)
            })
            .map(|node| node.id)
            .collect()
    }
}

fn overlay_owner(dom: &MicroDom, id: NodeId, owner_id: &str) -> Option<NodeId> {
    let owner = dom.by_id(owner_id)?;
    if owner >= id {
        return None;
    }
    let owner_node = dom.get(owner).ok()?;
    let mut branch = id;
    loop {
        if branch == owner {
            return Some(owner);
        }
        let node = dom.get(branch).ok()?;
        if node.style().position == Position::Fixed {
            return None;
        }
        let parent = node.parent()?;
        if Some(parent) == owner_node.parent()
            && owner < branch
            && owner_node.style().position != Position::Fixed
        {
            return Some(owner);
        }
        branch = parent;
    }
}

fn fit_overlay(
    bounds: Rect,
    clip: Rect,
    owner: &ComputedNode,
    fit: &AbsoluteOverlayFit,
) -> Option<Rect> {
    let visible_owner = owner.bounds.intersect(owner.clip).intersect(clip);
    if visible_owner.width <= 0. || visible_owner.height <= 0. {
        return None;
    }
    let fit_to_owner = fit.boundary == OverlayBoundary::Owner;
    let horizontal = if fit_to_owner && bounds.width <= visible_owner.width {
        visible_owner
    } else {
        clip
    };
    let top = if fit_to_owner && bounds.height <= visible_owner.height {
        visible_owner.y
    } else {
        clip.y
    };
    let x = match fit.edge {
        OverlayHorizontalEdge::Left => bounds.x.max(horizontal.x),
        OverlayHorizontalEdge::Right => {
            bounds.x.min(horizontal.x + horizontal.width - bounds.width)
        }
    };
    Some(Rect::new(x, bounds.y.max(top), bounds.width, bounds.height))
}

fn dimension(value: Length) -> t::Dimension {
    match value {
        Length::Auto => t::Dimension::Auto,
        Length::Px(v) => t::Dimension::Length(v),
        Length::Percent(v) => t::Dimension::Percent(v),
    }
}
fn valid(s: &Style) -> bool {
    let length = |v| match v {
        Length::Auto => true,
        Length::Px(v) | Length::Percent(v) => v.is_finite() && v >= 0.,
    };
    [s.width, s.height, s.max_width, s.max_height]
        .into_iter()
        .all(length)
        && [
            s.min_width,
            s.min_height,
            s.gap,
            s.padding,
            s.grow,
            s.shrink,
            s.radius,
            s.font_size,
            s.border_width,
        ]
        .into_iter()
        .all(|v| v.is_finite() && v >= 0.)
        && s.font_size > 0.
        && s.align.is_cross_axis()
        && s.align_self.is_none_or(Align::is_cross_axis)
        && s.margin.is_valid()
        && s.padding_edges.is_none_or(|e| e.is_valid())
        && s.border_edges.is_none_or(|e| e.is_valid())
        && s.corners.is_none_or(|c| c.is_valid())
        && (1..=1000).contains(&s.font_weight)
        && s.line_height.is_none_or(|v| v.is_finite() && v > 0.)
        && s.letter_spacing.is_finite()
        && s.scroll_x.is_finite()
        && s.scroll_y.is_finite()
        && s.transition.is_none_or(|t| t.is_valid())
        && [s.inset.left, s.inset.top, s.inset.right, s.inset.bottom]
            .into_iter()
            .all(|v| match v {
                Length::Auto => true,
                Length::Px(v) | Length::Percent(v) => v.is_finite(),
            })
}
fn edges_lp(e: Edges) -> t::Rect<t::LengthPercentage> {
    t::Rect {
        left: t::LengthPercentage::Length(e.left),
        top: t::LengthPercentage::Length(e.top),
        right: t::LengthPercentage::Length(e.right),
        bottom: t::LengthPercentage::Length(e.bottom),
    }
}
fn edges_lpa(e: Edges) -> t::Rect<t::LengthPercentageAuto> {
    t::Rect {
        left: t::LengthPercentageAuto::Length(e.left),
        top: t::LengthPercentageAuto::Length(e.top),
        right: t::LengthPercentageAuto::Length(e.right),
        bottom: t::LengthPercentageAuto::Length(e.bottom),
    }
}
fn style(s: &Style, aspect_ratio: Option<f32>, shrink: bool, reverse_row: bool) -> t::Style {
    let offset = |v| match v {
        Length::Auto => t::LengthPercentageAuto::Auto,
        Length::Px(v) => t::LengthPercentageAuto::Length(v),
        Length::Percent(v) => t::LengthPercentageAuto::Percent(v),
    };
    let cross_align = |a| match a {
        Align::Start => t::AlignItems::FlexStart,
        Align::Center => t::AlignItems::Center,
        Align::End => t::AlignItems::FlexEnd,
        Align::Stretch => t::AlignItems::Stretch,
        // Rejected by `valid()`; kept non-panicking for safety.
        Align::SpaceBetween | Align::SpaceAround | Align::SpaceEvenly => t::AlignItems::FlexStart,
    };
    t::Style {
        display: match s.display {
            Display::Flex => t::Display::Flex,
            Display::Block => t::Display::Block,
            Display::None => t::Display::None,
        },
        aspect_ratio,
        position: match s.position {
            Position::Flow => t::Position::Relative,
            Position::Absolute | Position::Fixed => t::Position::Absolute,
        },
        inset: t::Rect {
            left: offset(s.inset.left),
            top: offset(s.inset.top),
            right: offset(s.inset.right),
            bottom: offset(s.inset.bottom),
        },
        justify_content: Some(match s.justify {
            Align::Center => t::JustifyContent::Center,
            Align::End => t::JustifyContent::FlexEnd,
            Align::SpaceBetween => t::JustifyContent::SpaceBetween,
            Align::SpaceAround => t::JustifyContent::SpaceAround,
            Align::SpaceEvenly => t::JustifyContent::SpaceEvenly,
            Align::Start | Align::Stretch => t::JustifyContent::FlexStart,
        }),
        size: t::Size {
            width: dimension(s.width),
            height: dimension(s.height),
        },
        min_size: t::Size {
            width: t::Dimension::Length(s.min_width),
            height: t::Dimension::Length(s.min_height),
        },
        max_size: t::Size {
            width: dimension(s.max_width),
            height: dimension(s.max_height),
        },
        flex_direction: match s.direction {
            Direction::Row if reverse_row => t::FlexDirection::RowReverse,
            Direction::Row => t::FlexDirection::Row,
            Direction::Column => t::FlexDirection::Column,
        },
        flex_wrap: if s.wrap {
            t::FlexWrap::Wrap
        } else {
            t::FlexWrap::NoWrap
        },
        align_items: Some(cross_align(s.align)),
        align_self: s.align_self.map(cross_align),
        gap: t::Size {
            width: t::LengthPercentage::Length(s.gap),
            height: t::LengthPercentage::Length(s.gap),
        },
        margin: edges_lpa(s.margin),
        padding: edges_lp(s.effective_padding()),
        border: edges_lp(s.border_edges.unwrap_or(Edges::ZERO)),
        flex_grow: s.grow,
        flex_shrink: if shrink && s.shrink == 0. {
            1.
        } else {
            s.shrink
        },
        ..Default::default()
    }
}
impl LayoutEngine {
    pub fn compute(
        &mut self,
        dom: &MicroDom,
        width: f32,
        height: f32,
        measurer: &mut impl TextMeasurer,
    ) -> Result<ComputedDom, LayoutError> {
        self.compute_inner(dom, width, height, measurer, true)
    }

    fn compute_inner(
        &mut self,
        dom: &MicroDom,
        width: f32,
        height: f32,
        measurer: &mut impl TextMeasurer,
        use_cache: bool,
    ) -> Result<ComputedDom, LayoutError> {
        if !width.is_finite() || !height.is_finite() || width <= 0. || height <= 0. {
            return Err(LayoutError::InvalidViewport);
        }
        let input: Vec<_> = dom
            .iter()
            .map(|(id, n)| Input {
                text: n.text_value().map(str::to_owned),
                spans: n.spans().map(|s| s.to_vec()),
                wrap: n.text_wrap_mode(),
                style: n.style().clone(),
                aspect_ratio: n.aspect_ratio_value(),
                reverse_row: n.is_row_reversed(),
                shrink: n.parent().and_then(|id| dom.get(id).ok()).is_some_and(
                    |parent| match parent.style().direction {
                        Direction::Row => n.can_shrink_width(),
                        Direction::Column => n.can_shrink_height(),
                    },
                ),
                children: dom.children(id).collect(),
                measured: n.measured_group_layout().is_some(),
            })
            .collect();
        let mut has_measured_groups = false;
        let mut has_overlay_fits = false;
        let mut has_display_none = false;
        for ((id, node), n) in dom.iter().zip(&input) {
            let i = id.index();
            has_measured_groups |= n.measured;
            has_overlay_fits |= node.absolute_overlay_fit().is_some();
            has_display_none |= n.style.display == Display::None;
            if !valid(&n.style) || n.aspect_ratio.is_some_and(|r| !r.is_finite() || r <= 0.) {
                return Err(LayoutError::InvalidStyle(i));
            }
            if let Some(group) = node.measured_group_layout() {
                let nested = group.places_measured_groups();
                if n.children.iter().any(|id| {
                    let child = &input[id.index()];
                    child.style.position != Position::Flow
                        || if child.measured {
                            !nested
                        } else {
                            !child.children.is_empty()
                        }
                }) {
                    return Err(LayoutError::InvalidStyle(i));
                }
            }
        }
        let topology_changed = self.previous.len() != input.len()
            || self.previous.iter().zip(&input).any(|(a, b)| {
                a.children != b.children
                    || a.measured != b.measured
                    || (a.style.position == Position::Fixed)
                        != (b.style.position == Position::Fixed)
            });
        if topology_changed {
            self.tree = t::TaffyTree::new();
            self.ids.clear();
            self.viewport = Some(self.tree.new_leaf(t::Style::default())?);
            for ((id, _), n) in dom.iter().zip(&input) {
                let context = if n.measured {
                    MeasureContext::Group(id)
                } else if let Some(spans) = &n.spans {
                    MeasureContext::Spans {
                        index: id.index(),
                        spans: spans.clone(),
                        style: n.style.text_style(),
                    }
                } else {
                    MeasureContext::Text {
                        index: id.index(),
                        text: n.text.clone().unwrap_or_default(),
                        style: n.style.text_style(),
                        wrap: n.wrap,
                    }
                };
                self.ids
                    .push(self.tree.new_leaf_with_context(n.taffy_style(), context)?);
            }
            for (i, n) in input.iter().enumerate() {
                if n.measured {
                    continue;
                }
                let children: Vec<_> = n
                    .children
                    .iter()
                    .filter(|c| input[c.index()].style.position != Position::Fixed)
                    .map(|c| self.ids[c.index()])
                    .collect();
                self.tree.set_children(self.ids[i], &children)?;
            }
            let children: Vec<_> = std::iter::once(self.ids[0])
                .chain(
                    input
                        .iter()
                        .enumerate()
                        .skip(1)
                        .filter(|(_, n)| n.style.position == Position::Fixed)
                        .map(|(i, _)| self.ids[i]),
                )
                .collect();
            self.tree
                .set_children(self.viewport.expect("viewport exists"), &children)?;
        } else {
            for (i, (a, b)) in self.previous.iter().zip(&input).enumerate() {
                if a.taffy_style() != b.taffy_style() {
                    self.tree.set_style(self.ids[i], b.taffy_style())?;
                }
                if b.measured {
                    // The layout may read properties beyond the text and
                    // flex inputs, such as the child's icon or paint style.
                    self.tree.mark_dirty(self.ids[i])?;
                } else if a.text != b.text
                    || a.spans != b.spans
                    || a.wrap != b.wrap
                    || !a.style.same_text_style(&b.style)
                {
                    let ctx = if let Some(spans) = &b.spans {
                        MeasureContext::Spans {
                            index: i,
                            spans: spans.clone(),
                            style: b.style.text_style(),
                        }
                    } else {
                        MeasureContext::Text {
                            index: i,
                            text: b.text.clone().unwrap_or_default(),
                            style: b.style.text_style(),
                            wrap: b.wrap,
                        }
                    };
                    self.tree.set_node_context(self.ids[i], Some(ctx))?;
                }
            }
        }
        // Root auto size fills the host viewport. Explicit sizes are respected.
        let mut root_style = input[0].taffy_style();
        // The viewport wrapper only positions scene roots. Keeping the normal
        // root absolute avoids a second flex intrinsic-measurement pass and
        // preserves caches for unchanged siblings inside that root.
        root_style.position = t::Position::Absolute;
        root_style.inset = t::Rect {
            left: t::LengthPercentageAuto::Length(0.),
            top: t::LengthPercentageAuto::Length(0.),
            right: t::LengthPercentageAuto::Auto,
            bottom: t::LengthPercentageAuto::Auto,
        };
        if matches!(input[0].style.width, Length::Auto) {
            root_style.size.width = t::Dimension::Length(width);
        }
        if matches!(input[0].style.height, Length::Auto) {
            root_style.size.height = t::Dimension::Length(height);
        }
        if self.tree.style(self.ids[0])? != &root_style {
            self.tree.set_style(self.ids[0], root_style)?;
        }
        let viewport_id = self.viewport.expect("viewport exists");
        let viewport_style = t::Style {
            size: t::Size {
                width: t::Dimension::Length(width),
                height: t::Dimension::Length(height),
            },
            ..Default::default()
        };
        if self.tree.style(viewport_id)? != &viewport_style {
            self.tree.set_style(viewport_id, viewport_style)?;
        }
        let mut invalid_measurement = None;
        if use_cache {
            self.measure_cache.begin(dom.len());
        }
        let measure_cache = &mut self.measure_cache;
        let layout_result = self.tree.compute_layout_with_measure(
            viewport_id,
            t::Size {
                width: t::AvailableSpace::Definite(width),
                height: t::AvailableSpace::Definite(height),
            },
            |known, available, _, context, _| {
                let limit = known.width.or(match available.width {
                    t::AvailableSpace::Definite(w) => Some(w),
                    _ => None,
                });
                let (w, h) = match context {
                    Some(MeasureContext::Text {
                        index,
                        text,
                        style,
                        wrap,
                    }) if !text.is_empty() => {
                        let mut measure = || match wrap {
                            Some(wrap) => {
                                let size = measurer.measure_wrapped(text, style, *wrap, limit);
                                (size.width, size.height)
                            }
                            None => measurer.measure_text(text, style, limit),
                        };
                        if use_cache {
                            measure_cache.get_or_insert(*index, limit, measure)
                        } else {
                            measure()
                        }
                    }
                    Some(MeasureContext::Spans {
                        index,
                        spans,
                        style,
                    }) if !spans.is_empty() => {
                        let mut measure = || measurer.measure_spans(spans, style, limit);
                        if use_cache {
                            measure_cache.get_or_insert(*index, limit, measure)
                        } else {
                            measure()
                        }
                    }
                    Some(MeasureContext::Group(id)) => {
                        let group = dom.get(*id).expect("valid measured group");
                        let layout = group.measured_group_layout().expect("measured group");
                        let children = measured_children(dom, *id);
                        let limit = limit.filter(|width| width.is_finite() && *width >= 0.);
                        let (w, h) = layout.measure(&children, limit, measurer);
                        if !valid_size(w, h) {
                            invalid_measurement.get_or_insert(id.index());
                            return t::Size::ZERO;
                        }
                        (w, h)
                    }
                    _ => (0., 0.),
                };
                t::Size {
                    width: known.width.unwrap_or(w),
                    height: known.height.unwrap_or(h),
                }
            },
        );
        self.measure_cache.clear();
        layout_result?;
        self.previous = input;
        if let Some(index) = invalid_measurement {
            return Err(LayoutError::InvalidStyle(index));
        }
        let viewport = Rect::new(0., 0., width, height);
        let mut nodes = Vec::with_capacity(dom.len());
        let mut placements = Vec::<Option<Rect>>::new();
        if has_measured_groups {
            placements.resize(dom.len(), None);
        }
        let mut hidden_overlays = has_overlay_fits.then(|| Vec::with_capacity(dom.len()));
        let mut hidden_none = has_display_none.then(|| Vec::with_capacity(dom.len()));
        for (id, n) in dom.iter() {
            let placement = placements.get(id.index()).copied().flatten();
            let layout = self.tree.layout(self.ids[id.index()])?;
            let (x, y, mut clip) = if n.style().position == Position::Fixed {
                (0., 0., viewport)
            } else if let Some(parent) = n.parent() {
                let p: &ComputedNode = &nodes[parent.index()];
                let ps = dom.get(parent).expect("valid parent").style();
                (
                    p.bounds.x - ps.scroll_x,
                    p.bounds.y - ps.scroll_y,
                    if ps.clip {
                        p.clip.intersect(p.bounds)
                    } else {
                        p.clip
                    },
                )
            } else {
                (0., 0., viewport)
            };
            // A fixed node with a placement is placed from its own size.
            let fixed = match n.fixed_placement() {
                Some(place) => {
                    let rect = place((layout.size.width, layout.size.height), viewport);
                    if !valid_placement(rect) {
                        return Err(LayoutError::InvalidStyle(id.index()));
                    }
                    Some(rect)
                }
                None => None,
            };
            let placed = fixed.or(placement);
            let (local_y, height) = placed
                .map_or((layout.location.y, layout.size.height), |rect| {
                    (rect.y, rect.height)
                });
            let (local_x, width) = placed.map_or((layout.location.x, layout.size.width), |rect| {
                (rect.x, rect.width)
            });
            let mut bounds = Rect::new(
                x + local_x + n.horizontal_slide() * width,
                y + local_y,
                width,
                height,
            );
            if let Some(transform) = n.style().transform {
                if !transform.is_valid() {
                    return Err(LayoutError::InvalidStyle(id.index()));
                }
                bounds = transform.apply_rect(bounds);
                clip = transform.apply_rect(clip).intersect(viewport);
            }
            if let Some(hidden_none) = &mut hidden_none {
                let hidden = n.style().display == Display::None
                    || n.parent().is_some_and(|parent| hidden_none[parent.index()]);
                if hidden {
                    bounds = Rect::default();
                    clip = Rect::default();
                }
                hidden_none.push(hidden);
            }
            if let Some(hidden_overlays) = &mut hidden_overlays {
                let mut hidden = n
                    .parent()
                    .is_some_and(|parent| hidden_overlays[parent.index()]);
                if let Some(fit) = n.absolute_overlay_fit().filter(|_| !hidden) {
                    let fitted = overlay_owner(dom, id, &fit.owner_id)
                        .and_then(|owner| nodes.get(owner.index()))
                        .and_then(|owner| fit_overlay(bounds, clip, owner, fit));
                    if let Some(fitted) = fitted {
                        bounds = fitted;
                    } else {
                        hidden = true;
                    }
                }
                if hidden {
                    // Keep the suppression through fixed descendants, which
                    // would otherwise start a fresh clip at the viewport.
                    clip = Rect::default();
                }
                hidden_overlays.push(hidden);
            }
            if placement.is_some() && !valid_placement(bounds) {
                return Err(LayoutError::InvalidStyle(
                    n.parent().expect("placed child has a group").index(),
                ));
            }
            if let Some(layout) = n.measured_group_layout() {
                if !valid_placement(bounds) {
                    return Err(LayoutError::InvalidStyle(id.index()));
                }
                let children = measured_children(dom, id);
                let rects = layout.place(&children, (bounds.width, bounds.height), measurer);
                if rects.len() != children.len() || rects.iter().any(|rect| !valid_placement(*rect))
                {
                    return Err(LayoutError::InvalidStyle(id.index()));
                }
                for (child, rect) in dom.children(id).zip(rects) {
                    placements[child.index()] = Some(rect);
                }
            }
            nodes.push(ComputedNode { id, bounds, clip });
        }
        let paint_order = dom.paint_order();
        Ok(ComputedDom {
            viewport,
            nodes,
            paint_order,
        })
    }
}

#[cfg(test)]
mod tests {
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
                    let (w, h) =
                        fonts.measure_text(text, &child.style().text_style(), available_width);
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

    fn random_dom(rng: &mut Rng) -> (MicroDom, Vec<NodeId>) {
        let mut root_style = random_style(rng, false);
        root_style.display = Display::Flex;
        let mut dom = MicroDom::new(Node::new(Role::Window, "Root").styled(root_style));
        let mut containers = vec![dom.root()];
        let mut text_nodes = Vec::new();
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
        (dom, text_nodes)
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
    fn ten_thousand_random_trees_match_uncached_fresh_and_reused() {
        let mut rng = Rng::new(0x5u64.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let mut reused_cached = LayoutEngine::default();
        let mut reused_uncached = LayoutEngine::default();
        let mut m_cached = DeterministicMeasurer;
        let mut m_uncached = DeterministicMeasurer;

        for case in 0..10_000 {
            let (mut dom, text_nodes) = random_dom(&mut rng);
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

            if !text_nodes.is_empty() && rng.chance(1, 2) {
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
}
