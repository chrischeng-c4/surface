use surface::{
    drag_offset, scrollbar_layout, Color, Length, Node, PaintOp, Rect, Role, ScrollbarMetrics,
    Style, TextMeasurer,
};
use surface_app::{
    AccessibilityScrollDirection, Application, Event, Key, KeyPress, LayoutReport, Modifiers,
    Runtime, ScrollTarget, ScrollbarVisibility, VerticalScroll, VerticalScrollResponse, View,
    VirtualList, VirtualListEvent, VirtualListOptions, VirtualListState,
};

struct Metrics;

impl TextMeasurer for Metrics {
    fn measure(&mut self, text: &str, size: f32, _: Option<f32>) -> (f32, f32) {
        (text.len() as f32 * size * 0.5, size)
    }
}

#[derive(Clone, Debug)]
enum Msg {
    List(VirtualListEvent),
    ScrollTo(usize),
    SetCount(usize),
}

struct VirtualListApp {
    options: VirtualListOptions,
    state: VirtualListState,
}

impl VirtualListApp {
    fn new(item_count: usize, row_height: f32, viewport_height: f32, overscan: usize) -> Self {
        Self {
            options: VirtualListOptions::new(item_count, row_height, viewport_height)
                .with_overscan(overscan),
            state: VirtualListState::new(),
        }
    }
}

impl Application for VirtualListApp {
    type Message = Msg;

    fn update(&mut self, message: Self::Message) {
        match message {
            Msg::List(event) => {
                self.state.apply(event, self.options);
            }
            Msg::ScrollTo(index) => {
                self.state.scroll_to(index, self.options);
            }
            Msg::SetCount(count) => {
                self.options.item_count = count;
                self.state.clamp(self.options);
            }
        }
    }

    fn view(&self) -> View<Self::Message> {
        let list = VirtualList::new("media-list", &self.state, self.options, Msg::List).render(
            |index, focused| {
                let label = if focused {
                    format!("* item-{index}")
                } else {
                    format!("item-{index}")
                };
                View::new(
                    Node::new(Role::ListItem, &label)
                        .id(format!("row-{index}"))
                        .styled(
                            Style::row()
                                .width(Length::Percent(1.))
                                .height(Length::Px(self.options.row_height)),
                        ),
                )
            },
        );
        View::new(
            Node::new(Role::Window, "Virtual List").styled(
                Style::column()
                    .width(Length::Px(600.))
                    .height(Length::Px(600.)),
            ),
        )
        .children([list])
    }
}

fn row_rect(rt: &Runtime<VirtualListApp>, id: &str) -> Option<Rect> {
    let node_id = rt.dom().by_id(id)?;
    rt.computed().map(|c| c.nodes[node_id.index()].bounds)
}

#[test]
fn virtual_list_10k_rows_keeps_node_count_proportional_to_viewport() {
    let mut rt_1k = Runtime::new(VirtualListApp::new(1_000, 40., 400., 2)).unwrap();
    let mut rt_10k = Runtime::new(VirtualListApp::new(10_000, 40., 400., 2)).unwrap();
    let _ = rt_1k.render(600., 600., &mut Metrics).unwrap();
    let _ = rt_10k.render(600., 600., &mut Metrics).unwrap();

    let count_1k = rt_1k.dom().len();
    let count_10k = rt_10k.dom().len();
    assert!(
        count_10k < 40,
        "10,000-row virtual list built {count_10k} nodes; expected proportional to viewport"
    );
    assert_eq!(
        count_1k, count_10k,
        "node count must not grow with collection size"
    );
    let list_rect = row_rect(&rt_10k, "media-list").expect("media-list must be laid out");
    assert!((list_rect.width - 600.).abs() < 0.5, "got {list_rect:?}");
    let row0 = row_rect(&rt_10k, "row-0").expect("row-0 must be built");
    assert!((row0.width - 600.).abs() < 0.5, "got {row0:?}");
    assert!(row_rect(&rt_10k, "row-9999").is_none());
}

#[test]
fn scroll_to_index_outside_built_range_shows_that_row() {
    let mut rt = Runtime::new(VirtualListApp::new(10_000, 40., 400., 2)).unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();

    assert!(row_rect(&rt, "row-7500").is_none());

    rt.apply(Msg::ScrollTo(7500)).unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();

    let rect = row_rect(&rt, "row-7500").expect("row-7500 must be built after scroll_to");
    assert!(
        rect.y >= 0. && rect.y + rect.height <= 400. + 0.5,
        "row-7500 should be visible inside 400 px viewport, got {rect:?}"
    );
    assert!(row_rect(&rt, "row-0").is_none());

    // Jump to last item and back to first item.
    rt.apply(Msg::ScrollTo(9999)).unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();
    let last = row_rect(&rt, "row-9999").expect("row-9999 must be built after scroll_to");
    assert!(
        last.y >= 0. && last.y + last.height <= 400. + 0.5,
        "row-9999 should be visible inside 400 px viewport, got {last:?}"
    );

    rt.apply(Msg::ScrollTo(0)).unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();
    let first = row_rect(&rt, "row-0").expect("row-0 must be built after scroll_to(0)");
    assert!((first.y - 0.).abs() < 0.5, "got {first:?}");
}

#[test]
fn arrow_key_navigation_moves_past_built_range() {
    let mut rt = Runtime::new(VirtualListApp::new(10_000, 40., 200., 1)).unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();

    // Focus the list container via Tab.
    rt.dispatch(Event::FocusNext { reverse: false }).unwrap();
    assert_eq!(rt.focused(), Some("media-list"));

    // Initial built range is 0..7, so row 12 is unbuilt.
    assert!(row_rect(&rt, "row-12").is_none());

    // Press ArrowDown 13 times (None -> 0 -> 1 -> ... -> 12).
    for _ in 0..13 {
        let press = KeyPress::new(Key::ArrowDown, Modifiers::default());
        assert!(rt.key(&press).unwrap());
        let _ = rt.render(600., 600., &mut Metrics).unwrap();
    }
    assert_eq!(rt.app().state.focused(), Some(12));
    let row12 =
        row_rect(&rt, "row-12").expect("row-12 must be built after ArrowDown past initial range");
    assert!(
        row12.y >= 0. && row12.y + row12.height <= 200. + 0.5,
        "row-12 must be visible in 200 px viewport, got {row12:?}"
    );

    // End jumps to the final unbuilt row 9999.
    assert!(rt
        .key(&KeyPress::new(Key::End, Modifiers::default()))
        .unwrap());
    let _ = rt.render(600., 600., &mut Metrics).unwrap();
    assert_eq!(rt.app().state.focused(), Some(9999));
    assert!(row_rect(&rt, "row-9999").is_some());

    // ArrowUp moves to 9998.
    assert!(rt
        .key(&KeyPress::new(Key::ArrowUp, Modifiers::default()))
        .unwrap());
    let _ = rt.render(600., 600., &mut Metrics).unwrap();
    assert_eq!(rt.app().state.focused(), Some(9998));

    // PageUp moves up by one viewport page (5 rows -> 9993).
    assert!(rt
        .key(&KeyPress::new(Key::PageUp, Modifiers::default()))
        .unwrap());
    let _ = rt.render(600., 600., &mut Metrics).unwrap();
    assert_eq!(rt.app().state.focused(), Some(9993));

    // Home jumps back to row 0.
    assert!(rt
        .key(&KeyPress::new(Key::Home, Modifiers::default()))
        .unwrap());
    let _ = rt.render(600., 600., &mut Metrics).unwrap();
    assert_eq!(rt.app().state.focused(), Some(0));
    assert!(row_rect(&rt, "row-0").is_some());
}

#[test]
fn shrinking_collection_clamps_focus_and_scroll_offset() {
    let mut rt = Runtime::new(VirtualListApp::new(10_000, 40., 400., 2)).unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();

    rt.apply(Msg::ScrollTo(9000)).unwrap();
    rt.apply(Msg::SetCount(5)).unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();

    assert_eq!(rt.app().state.scroll_offset(), 0.);
    assert!(row_rect(&rt, "row-0").is_some());
    assert!(row_rect(&rt, "row-4").is_some());
    assert!(row_rect(&rt, "row-5").is_none());
}

struct StyledListApp {
    options: VirtualListOptions,
    state: VirtualListState,
    foreground: Option<Color>,
}

impl StyledListApp {
    fn new(
        item_count: usize,
        row_height: f32,
        viewport_height: f32,
        foreground: Option<Color>,
    ) -> Self {
        Self {
            options: VirtualListOptions::new(item_count, row_height, viewport_height)
                .with_overscan(2),
            state: VirtualListState::new(),
            foreground,
        }
    }
}

impl Application for StyledListApp {
    type Message = Msg;

    fn update(&mut self, message: Self::Message) {
        match message {
            Msg::List(event) => self.state.apply(event, self.options),
            Msg::ScrollTo(index) => self.state.scroll_to(index, self.options),
            Msg::SetCount(count) => {
                self.options.item_count = count;
                self.state.clamp(self.options);
            }
        }
    }

    fn view(&self) -> View<Self::Message> {
        let mut builder = VirtualList::new("media-list", &self.state, self.options, Msg::List);
        if let Some(color) = self.foreground {
            builder = builder.foreground(color);
        }
        let list = builder.render(|index, _| {
            View::new(
                Node::new(Role::ListItem, format!("item-{index}"))
                    .id(format!("row-{index}"))
                    .styled(
                        Style::row()
                            .width(Length::Percent(1.))
                            .height(Length::Px(self.options.row_height)),
                    ),
            )
        });
        View::new(
            Node::new(Role::Window, "Virtual List").styled(
                Style::column()
                    .width(Length::Px(600.))
                    .height(Length::Px(600.)),
            ),
        )
        .children([list])
    }
}

fn bar_of<A: Application>(rt: &Runtime<A>, id: &str) -> Option<surface::Bar> {
    let node_id = rt.dom().by_id(id)?;
    let computed = rt.computed()?;
    scrollbar_layout(rt.dom(), computed, node_id, ScrollbarMetrics::default())?.vertical
}

fn scrollbar_quads(dl: &surface::DisplayList) -> Vec<(Rect, Color)> {
    dl.ops
        .iter()
        .filter_map(|op| match op {
            PaintOp::Quad {
                rect,
                radius,
                color,
                ..
            } if *radius > 0. && rect.width == ScrollbarMetrics::default().thickness => {
                Some((*rect, *color))
            }
            _ => None,
        })
        .collect()
}

fn styled_row_rect(rt: &Runtime<StyledListApp>, id: &str) -> Option<Rect> {
    let node_id = rt.dom().by_id(id)?;
    rt.computed().map(|c| c.nodes[node_id.index()].bounds)
}

#[test]
fn virtual_list_foreground_sets_scrollbar_color_and_keeps_default_without_call() {
    let mut default_rt = Runtime::new(StyledListApp::new(200, 40., 400., None)).unwrap();
    default_rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
    let default_dl = default_rt.render(600., 600., &mut Metrics).unwrap();
    let default_bars = scrollbar_quads(&default_dl);
    assert_eq!(default_bars.len(), 2, "expected track and thumb quads");
    for (_, color) in &default_bars {
        assert_eq!((color.0, color.1, color.2), (29, 27, 32));
    }

    let light_ink = Color::rgb(230, 224, 233);
    let mut themed_rt = Runtime::new(StyledListApp::new(200, 40., 400., Some(light_ink))).unwrap();
    themed_rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
    let themed_dl = themed_rt.render(600., 600., &mut Metrics).unwrap();
    let themed_bars = scrollbar_quads(&themed_dl);
    assert_eq!(themed_bars.len(), 2, "expected track and thumb quads");
    for (_, color) in &themed_bars {
        assert_eq!((color.0, color.1, color.2), (230, 224, 233));
    }
}

#[test]
fn virtual_list_scrollbar_thumb_tracks_whole_list_short_and_long() {
    let metrics = ScrollbarMetrics::default();

    // Short overflowing list: 20 rows * 40 px = 800 px in 400 px viewport -> thumb = 200 px.
    let mut short_rt = Runtime::new(StyledListApp::new(20, 40., 400., None)).unwrap();
    short_rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
    let _ = short_rt.render(600., 600., &mut Metrics).unwrap();
    let bar0 = bar_of(&short_rt, "media-list").expect("short list bar");
    assert!((bar0.max_offset - 400.).abs() < 0.5, "got {bar0:?}");
    assert!((bar0.thumb.height - 200.).abs() < 0.5, "got {bar0:?}");
    assert!((bar0.thumb.y - bar0.track.y).abs() < 0.5, "got {bar0:?}");

    short_rt
        .apply(Msg::List(VirtualListEvent::Scrolled(200.)))
        .unwrap();
    let _ = short_rt.render(600., 600., &mut Metrics).unwrap();
    let bar_mid = bar_of(&short_rt, "media-list").expect("short list mid bar");
    assert!((bar_mid.offset - 200.).abs() < 0.5, "got {bar_mid:?}");
    assert!(
        (bar_mid.thumb.y - (bar_mid.track.y + 100.)).abs() < 0.5,
        "got {bar_mid:?}"
    );

    short_rt
        .apply(Msg::List(VirtualListEvent::Scrolled(400.)))
        .unwrap();
    let _ = short_rt.render(600., 600., &mut Metrics).unwrap();
    let bar_end = bar_of(&short_rt, "media-list").expect("short list end bar");
    assert!(
        ((bar_end.thumb.y + bar_end.thumb.height) - (bar_end.track.y + bar_end.track.height)).abs()
            < 0.5,
        "got {bar_end:?}"
    );

    // Long list: 10,000 rows * 40 px = 400,000 px in 400 px viewport -> min thumb 24 px.
    let mut long_rt = Runtime::new(StyledListApp::new(10_000, 40., 400., None)).unwrap();
    long_rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
    let _ = long_rt.render(600., 600., &mut Metrics).unwrap();
    let l0 = bar_of(&long_rt, "media-list").expect("long list bar");
    assert!((l0.max_offset - 399_600.).abs() < 0.5, "got {l0:?}");
    assert!(
        (l0.thumb.height - metrics.min_thumb).abs() < 0.5,
        "got {l0:?}"
    );
    assert!((l0.thumb.y - l0.track.y).abs() < 0.5, "got {l0:?}");

    long_rt
        .apply(Msg::List(VirtualListEvent::Scrolled(199_800.)))
        .unwrap();
    let _ = long_rt.render(600., 600., &mut Metrics).unwrap();
    let l_mid = bar_of(&long_rt, "media-list").expect("long list mid bar");
    let expected_mid_y = l_mid.track.y + (l_mid.track.height - l_mid.thumb.height) * 0.5;
    assert!(
        (l_mid.thumb.y - expected_mid_y).abs() < 0.5,
        "got {l_mid:?}"
    );

    long_rt
        .apply(Msg::List(VirtualListEvent::Scrolled(399_600.)))
        .unwrap();
    let _ = long_rt.render(600., 600., &mut Metrics).unwrap();
    let l_end = bar_of(&long_rt, "media-list").expect("long list end bar");
    assert!(
        ((l_end.thumb.y + l_end.thumb.height) - (l_end.track.y + l_end.track.height)).abs() < 0.5,
        "got {l_end:?}"
    );
}

#[test]
fn dragging_virtual_list_thumb_reaches_first_and_last_row() {
    let mut rt = Runtime::new(StyledListApp::new(10_000, 40., 400., None)).unwrap();
    rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
    let _ = rt.render(600., 600., &mut Metrics).unwrap();

    let bar = bar_of(&rt, "media-list").expect("scrollbar");
    let x = bar.thumb.x + bar.thumb.width * 0.5;
    let start_y = bar.thumb.y + bar.thumb.height * 0.5;
    let travel = bar.track.height - bar.thumb.height;

    rt.dispatch(Event::PointerDown { x, y: start_y }).unwrap();
    rt.dispatch(Event::PointerMove {
        x,
        y: start_y + travel,
    })
    .unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();
    assert!(
        (rt.app().state.scroll_offset() - 399_600.).abs() < 0.5,
        "drag to bottom must update VirtualListState, got {}",
        rt.app().state.scroll_offset()
    );
    let last = styled_row_rect(&rt, "row-9999").expect("row-9999 must be built at bottom");
    assert!((last.y + last.height - 400.).abs() < 0.5, "got {last:?}");

    // Drag back to the very top.
    rt.dispatch(Event::PointerMove { x, y: start_y }).unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();
    assert!(
        rt.app().state.scroll_offset().abs() < 0.5,
        "drag back to top must reach 0, got {}",
        rt.app().state.scroll_offset()
    );
    let first = styled_row_rect(&rt, "row-0").expect("row-0 must be built at top");
    assert!(first.y.abs() < 0.5, "got {first:?}");

    rt.dispatch(Event::PointerUp { x, y: start_y }).unwrap();
    let id = rt.dom().by_id("media-list").unwrap();
    assert_eq!(rt.dom().get(id).unwrap().style().scroll_y, 0.);
}

#[test]
fn dragging_keeps_start_geometry_while_rows_mount_and_unmount() {
    let mut rt = Runtime::new(StyledListApp::new(10_000, 40., 400., None)).unwrap();
    rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
    let _ = rt.render(600., 600., &mut Metrics).unwrap();

    let bar = bar_of(&rt, "media-list").expect("scrollbar");
    let x = bar.thumb.x + bar.thumb.width * 0.5;
    let start_y = bar.thumb.y + bar.thumb.height * 0.5;
    let travel = bar.track.height - bar.thumb.height;

    rt.dispatch(Event::PointerDown { x, y: start_y }).unwrap();
    for fraction in [0.25_f32, 0.5, 0.75, 1.0] {
        let y = start_y + travel * fraction;
        let expected = drag_offset(0., start_y, y, bar.track.height, bar.thumb.height, 399_600.);
        rt.dispatch(Event::PointerMove { x, y }).unwrap();
        let _ = rt.render(600., 600., &mut Metrics).unwrap();
        assert!(
            (rt.app().state.scroll_offset() - expected).abs() < 0.5,
            "at fraction {fraction}: expected {expected}, got {}",
            rt.app().state.scroll_offset()
        );
    }
    rt.dispatch(Event::PointerUp {
        x,
        y: start_y + travel,
    })
    .unwrap();
}

#[test]
fn clicking_virtual_list_track_pages_toward_pointer() {
    let mut rt = Runtime::new(StyledListApp::new(10_000, 40., 400., None)).unwrap();
    rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
    let _ = rt.render(600., 600., &mut Metrics).unwrap();

    let bar = bar_of(&rt, "media-list").expect("scrollbar");
    let x = bar.track.x + bar.track.width * 0.5;
    let below_y = bar.track.y + bar.track.height - 2.;
    rt.dispatch(Event::PointerDown { x, y: below_y }).unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();
    assert!(
        (rt.app().state.scroll_offset() - 360.).abs() < 0.5,
        "page down should advance VirtualListState by 0.9 * 400 = 360, got {}",
        rt.app().state.scroll_offset()
    );
    let id = rt.dom().by_id("media-list").unwrap();
    assert_eq!(rt.dom().get(id).unwrap().style().scroll_y, 0.);

    // On a 10,000-row list (400,000 px), a single 360 px page moves the 24 px thumb by ~0.34 px,
    // so clicking at `track.y + 1.` hits the thumb itself. Move far enough down that the area
    // above the thumb is open track, then verify paging up subtracts one page (360 px).
    rt.apply(Msg::List(VirtualListEvent::Scrolled(10_000.)))
        .unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();
    let bar = bar_of(&rt, "media-list").expect("scrollbar");
    let above_y = bar.track.y + 1.;
    assert!(above_y < bar.thumb.y, "above_y must lie above the thumb");
    rt.dispatch(Event::PointerDown { x, y: above_y }).unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();
    assert!(
        (rt.app().state.scroll_offset() - 9_640.).abs() < 0.5,
        "page up should retreat VirtualListState by 0.9 * 400 = 360, got {}",
        rt.app().state.scroll_offset()
    );

    // And on a shorter list where one page clearly separates the thumb from the top of the track,
    // paging down from 0 and paging back up returns to 0.
    let mut short = Runtime::new(StyledListApp::new(100, 40., 400., None)).unwrap();
    short.set_scrollbar_visibility(ScrollbarVisibility::Always);
    let _ = short.render(600., 600., &mut Metrics).unwrap();
    let bar = bar_of(&short, "media-list").expect("scrollbar");
    let x = bar.track.x + bar.track.width * 0.5;
    short
        .dispatch(Event::PointerDown {
            x,
            y: bar.track.y + bar.track.height - 2.,
        })
        .unwrap();
    let _ = short.render(600., 600., &mut Metrics).unwrap();
    assert!((short.app().state.scroll_offset() - 360.).abs() < 0.5);
    let bar = bar_of(&short, "media-list").expect("scrollbar");
    assert!(bar.track.y + 1. < bar.thumb.y);
    short
        .dispatch(Event::PointerDown {
            x,
            y: bar.track.y + 1.,
        })
        .unwrap();
    let _ = short.render(600., 600., &mut Metrics).unwrap();
    assert!(short.app().state.scroll_offset().abs() < 0.5);
}

#[test]
fn wheel_remainder_near_end_does_not_shift_mounted_rows() {
    let mut rt = Runtime::new(StyledListApp::new(100, 40., 400., None)).unwrap();
    rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
    rt.apply(Msg::List(VirtualListEvent::Scrolled(3580.)))
        .unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();

    rt.dispatch(Event::Scroll {
        x: 200.,
        y: 200.,
        delta_x: 0.,
        delta_y: 100.,
    })
    .unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();
    assert_eq!(rt.app().state.scroll_offset(), 3600.);
    let id = rt.dom().by_id("media-list").unwrap();
    assert_eq!(rt.dom().get(id).unwrap().style().scroll_y, 0.);
    let last = styled_row_rect(&rt, "row-99").expect("row-99 must be built");
    assert!(
        (last.y + last.height - 400.).abs() < 0.5,
        "row-99 shifted off bottom: {last:?}"
    );

    // Scrolling further at the bottom must not shift rows either.
    rt.dispatch(Event::Scroll {
        x: 200.,
        y: 200.,
        delta_x: 0.,
        delta_y: 100.,
    })
    .unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();
    let id = rt.dom().by_id("media-list").unwrap();
    assert_eq!(rt.dom().get(id).unwrap().style().scroll_y, 0.);
    let last_after = styled_row_rect(&rt, "row-99").expect("row-99 still built");
    assert!(
        (last_after.y + last_after.height - 400.).abs() < 0.5,
        "row-99 shifted after extra wheel: {last_after:?}"
    );
}

#[test]
fn shrinking_list_during_drag_fitting_list_and_visibility_modes() {
    let mut rt = Runtime::new(StyledListApp::new(1_000, 40., 400., None)).unwrap();
    rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
    let _ = rt.render(600., 600., &mut Metrics).unwrap();

    let bar = bar_of(&rt, "media-list").expect("scrollbar");
    let x = bar.thumb.x + bar.thumb.width * 0.5;
    let start_y = bar.thumb.y + bar.thumb.height * 0.5;
    rt.dispatch(Event::PointerDown { x, y: start_y }).unwrap();
    rt.dispatch(Event::PointerMove {
        x,
        y: start_y + 100.,
    })
    .unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();

    // Shrink to fit inside the 400 px viewport during the active drag.
    rt.apply(Msg::SetCount(5)).unwrap();
    let dl = rt.render(600., 600., &mut Metrics).unwrap();
    assert_eq!(rt.app().state.scroll_offset(), 0.);
    assert!(
        bar_of(&rt, "media-list").is_none(),
        "list that fits must have no bar"
    );
    assert!(scrollbar_quads(&dl).is_empty());

    // Regrow and verify ScrollbarVisibility::Never hides the bar and ignores input.
    rt.apply(Msg::SetCount(1_000)).unwrap();
    rt.set_scrollbar_visibility(ScrollbarVisibility::Never);
    let dl_never = rt.render(600., 600., &mut Metrics).unwrap();
    assert!(scrollbar_quads(&dl_never).is_empty());
    let hidden_bar = bar_of(&rt, "media-list").expect("layout still exists");
    let hx = hidden_bar.track.x + hidden_bar.track.width * 0.5;
    let hy = hidden_bar.track.y + hidden_bar.track.height - 2.;
    rt.dispatch(Event::PointerDown { x: hx, y: hy }).unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();
    assert_eq!(rt.app().state.scroll_offset(), 0.);
}

#[derive(Clone, Debug)]
enum ProbeMsg {
    Scroll(VerticalScroll),
    SetDisabled(bool),
    SetContentHeight(f32),
}

struct RangeProbeApp {
    disabled: bool,
    offset: f32,
    content_height: f32,
    calls: Vec<VerticalScroll>,
}

impl RangeProbeApp {
    fn new(content_height: f32) -> Self {
        Self {
            disabled: false,
            offset: 0.,
            content_height,
            calls: Vec::new(),
        }
    }
}

impl Application for RangeProbeApp {
    type Message = ProbeMsg;

    fn update(&mut self, message: Self::Message) {
        match message {
            ProbeMsg::Scroll(scroll) => {
                self.calls.push(scroll);
                let max_offset = (self.content_height - 400.).max(0.);
                self.offset = (self.offset + scroll.delta).clamp(0., max_offset);
            }
            ProbeMsg::SetDisabled(disabled) => {
                self.disabled = disabled;
            }
            ProbeMsg::SetContentHeight(height) => {
                self.content_height = height;
                let max_offset = (height - 400.).max(0.);
                self.offset = self.offset.clamp(0., max_offset);
            }
        }
    }

    fn view(&self) -> View<Self::Message> {
        let scroller = View::new(
            Node::new(Role::List, "Probe")
                .id("media-list")
                .vertical_scroll_range(self.offset, self.content_height)
                .styled(
                    Style::column()
                        .width(Length::Percent(1.))
                        .height(Length::Px(400.))
                        .clip(true),
                ),
        )
        .on_vertical_scroll(|scroll| {
            Some(VerticalScrollResponse {
                consumed: scroll.delta,
                message: ProbeMsg::Scroll(scroll),
            })
        });

        let mut container = Node::new(Role::Window, "Container").styled(
            Style::column()
                .width(Length::Px(600.))
                .height(Length::Px(600.)),
        );
        if self.disabled {
            container = container.disabled(true);
        }
        View::new(container).children([scroller])
    }
}

#[test]
fn disabled_virtual_list_ignores_scrollbar_and_zero_delta_moves() {
    // 1. Disabled parent prevents track click and thumb drag from dispatching.
    let mut rt = Runtime::new(RangeProbeApp::new(4_000.)).unwrap();
    rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
    rt.apply(ProbeMsg::SetDisabled(true)).unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();

    let bar = bar_of(&rt, "media-list").expect("scrollbar layout exists");
    let tx = bar.track.x + bar.track.width * 0.5;
    let below_y = bar.track.y + bar.track.height - 2.;
    rt.dispatch(Event::PointerDown { x: tx, y: below_y })
        .unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();
    assert!(
        rt.app().calls.is_empty(),
        "disabled list must ignore track click, got {:?}",
        rt.app().calls
    );

    let start_y = bar.thumb.y + bar.thumb.height * 0.5;
    rt.dispatch(Event::PointerDown { x: tx, y: start_y })
        .unwrap();
    rt.dispatch(Event::PointerMove {
        x: tx,
        y: start_y + 100.,
    })
    .unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();
    assert!(
        rt.app().calls.is_empty(),
        "disabled list must ignore thumb drag, got {:?}",
        rt.app().calls
    );

    // 2. Zero-delta moves do not invoke on_vertical_scroll.
    rt.apply(ProbeMsg::SetDisabled(false)).unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();
    let bar = bar_of(&rt, "media-list").expect("scrollbar");
    let start_y = bar.thumb.y + bar.thumb.height * 0.5;
    rt.dispatch(Event::PointerDown { x: tx, y: start_y })
        .unwrap();
    rt.dispatch(Event::PointerMove { x: tx, y: start_y })
        .unwrap();
    rt.dispatch(Event::PointerMove {
        x: tx,
        y: start_y - 40.,
    })
    .unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();
    assert!(
        rt.app().calls.is_empty(),
        "zero-delta drag moves must not call on_vertical_scroll, got {:?}",
        rt.app().calls
    );

    // 3. Disabling the parent mid-drag stops subsequent drag moves from firing.
    rt.dispatch(Event::PointerMove {
        x: tx,
        y: start_y + 50.,
    })
    .unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();
    let count_before_disable = rt.app().calls.len();
    assert_eq!(count_before_disable, 1);

    rt.apply(ProbeMsg::SetDisabled(true)).unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();
    rt.dispatch(Event::PointerMove {
        x: tx,
        y: start_y + 150.,
    })
    .unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();
    assert_eq!(
        rt.app().calls.len(),
        count_before_disable,
        "mid-drag disable must stop dispatching scroll callbacks"
    );
}

#[test]
fn scroll_metrics_and_programmatic_scroll_share_vertical_range() {
    let mut rt = Runtime::new(StyledListApp::new(100, 40., 400., None)).unwrap();
    rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
    let _ = rt.render(600., 600., &mut Metrics).unwrap();

    // At start, metrics must reflect the full 4,000 px list, not just the 13 mounted rows (520 px).
    let m0 = rt.scroll_metrics("media-list").expect("scroll metrics");
    assert_eq!(m0.content.1, 4_000.);
    assert_eq!(m0.offset.1, 0.);
    assert!(!m0.at_bottom);

    // Drag thumb to the middle and verify metrics track the app-owned offset and full height.
    let bar = bar_of(&rt, "media-list").expect("scrollbar");
    let x = bar.thumb.x + bar.thumb.width * 0.5;
    let start_y = bar.thumb.y + bar.thumb.height * 0.5;
    let travel = bar.track.height - bar.thumb.height;
    rt.dispatch(Event::PointerDown { x, y: start_y }).unwrap();
    rt.dispatch(Event::PointerMove {
        x,
        y: start_y + travel * 0.5,
    })
    .unwrap();
    rt.dispatch(Event::PointerUp {
        x,
        y: start_y + travel * 0.5,
    })
    .unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();
    let m_mid = rt.scroll_metrics("media-list").expect("scroll metrics");
    assert_eq!(m_mid.content.1, 4_000.);
    assert!(
        (m_mid.offset.1 - rt.app().state.scroll_offset()).abs() < 0.5,
        "metrics offset {} must match state offset {}",
        m_mid.offset.1,
        rt.app().state.scroll_offset()
    );
    assert!(!m_mid.at_bottom);

    // Programmatic scroll_to cannot move an app-owned vertical range behind its back.
    rt.apply(Msg::ScrollTo(0)).unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();
    assert!(
        !rt.scroll_to("media-list", ScrollTarget::Bottom),
        "scroll_to must return false for an app-owned vertical_scroll_range"
    );
    let _ = rt.render(600., 600., &mut Metrics).unwrap();
    let id = rt.dom().by_id("media-list").unwrap();
    assert_eq!(rt.dom().get(id).unwrap().style().scroll_y, 0.);
    assert_eq!(rt.app().state.scroll_offset(), 0.);
    let row0 = styled_row_rect(&rt, "row-0").expect("row-0 mounted");
    assert_eq!(row0.y, 0., "mounted rows must not shift independently");
}

#[test]
fn shrinking_list_clamps_callback_max_offset_and_stops_when_fitting() {
    let mut rt = Runtime::new(RangeProbeApp::new(40_000.)).unwrap();
    rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
    let _ = rt.render(600., 600., &mut Metrics).unwrap();

    let bar = bar_of(&rt, "media-list").expect("scrollbar");
    let x = bar.thumb.x + bar.thumb.width * 0.5;
    let start_y = bar.thumb.y + bar.thumb.height * 0.5;
    rt.dispatch(Event::PointerDown { x, y: start_y }).unwrap();

    // Shrink from 1000 rows (40,000 px) to 20 rows (800 px, current max_offset = 400 px).
    rt.apply(ProbeMsg::SetContentHeight(800.)).unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();

    rt.dispatch(Event::PointerMove {
        x,
        y: start_y + 100.,
    })
    .unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();
    let last = *rt.app().calls.last().expect("callback should fire once");
    assert_eq!(
        last.max_offset, 400.,
        "VerticalScroll.max_offset must reflect current layout (400), got {}",
        last.max_offset
    );
    assert!(
        last.offset + last.delta <= 400. + 0.01,
        "target offset {} must be clamped to current max_offset 400",
        last.offset + last.delta
    );

    // Shrink to 5 rows (200 px, fits inside 400 px viewport -> no scrollbar).
    let count_before_fit = rt.app().calls.len();
    rt.apply(ProbeMsg::SetContentHeight(200.)).unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();
    assert!(bar_of(&rt, "media-list").is_none());

    rt.dispatch(Event::PointerMove {
        x,
        y: start_y + 200.,
    })
    .unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();
    assert_eq!(
        rt.app().calls.len(),
        count_before_fit,
        "callback must not fire once the list shrinks to fit"
    );
}

#[derive(Clone, Debug)]
enum LayoutProbeMsg {
    Scroll(VerticalScroll),
    SetViewport(f32),
    SetChildWidth(f32),
}

struct LayoutProbeApp {
    offset: f32,
    content_height: f32,
    viewport_width: f32,
    viewport_height: f32,
    child_width: f32,
    clamp_in_update: bool,
    calls: Vec<VerticalScroll>,
}

impl LayoutProbeApp {
    fn new(viewport_width: f32, viewport_height: f32, content_height: f32, offset: f32) -> Self {
        Self {
            offset,
            content_height,
            viewport_width,
            viewport_height,
            child_width: viewport_width,
            clamp_in_update: false,
            calls: Vec::new(),
        }
    }
}

impl Application for LayoutProbeApp {
    type Message = LayoutProbeMsg;

    fn update(&mut self, message: Self::Message) {
        match message {
            LayoutProbeMsg::Scroll(scroll) => {
                self.calls.push(scroll);
                let next = self.offset + scroll.delta;
                if self.clamp_in_update {
                    let max_offset = (self.content_height - self.viewport_height).max(0.);
                    self.offset = next.clamp(0., max_offset);
                } else {
                    self.offset = next;
                }
            }
            LayoutProbeMsg::SetViewport(height) => {
                self.viewport_height = height;
            }
            LayoutProbeMsg::SetChildWidth(width) => {
                self.child_width = width;
            }
        }
    }

    fn view(&self) -> View<Self::Message> {
        let child = View::new(
            Node::new(Role::Text, "child").id("wide-child").styled(
                Style::row()
                    .width(Length::Px(self.child_width))
                    .height(Length::Px(40.)),
            ),
        );
        let scroller = View::new(
            Node::new(Role::List, "Probe")
                .id("media-list")
                .vertical_scroll_range(self.offset, self.content_height)
                .styled(
                    Style::column()
                        .width(Length::Px(self.viewport_width))
                        .height(Length::Px(self.viewport_height))
                        .clip(true),
                ),
        )
        .on_vertical_scroll(|scroll| {
            Some(VerticalScrollResponse {
                consumed: scroll.delta,
                message: LayoutProbeMsg::Scroll(scroll),
            })
        })
        .children([child]);

        View::new(
            Node::new(Role::Window, "Container").styled(
                Style::column()
                    .width(Length::Px(600.))
                    .height(Length::Px(700.)),
            ),
        )
        .children([scroller])
    }
}

#[test]
fn drag_after_viewport_resize_uses_latest_limit_with_and_without_render() {
    for render_between in [false, true] {
        let mut rt = Runtime::new(LayoutProbeApp::new(400., 400., 800., 0.)).unwrap();
        rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
        let _ = rt.render(600., 700., &mut Metrics).unwrap();

        let bar = bar_of(&rt, "media-list").expect("scrollbar");
        assert_eq!(bar.track.height, 400.);
        assert_eq!(bar.thumb.height, 200.);
        let x = bar.thumb.x + bar.thumb.width * 0.5;
        let start_y = bar.thumb.y + bar.thumb.height * 0.5;
        rt.dispatch(Event::PointerDown { x, y: start_y }).unwrap();

        // Grow viewport to 600 px (content 800 px -> current max_offset = 200 px).
        rt.apply(LayoutProbeMsg::SetViewport(600.)).unwrap();
        let _ = rt.render(600., 700., &mut Metrics).unwrap();

        rt.dispatch(Event::PointerMove {
            x,
            y: start_y + 10.,
        })
        .unwrap();
        if render_between {
            let _ = rt.render(600., 700., &mut Metrics).unwrap();
        }
        rt.dispatch(Event::PointerMove {
            x,
            y: start_y + 150.,
        })
        .unwrap();
        let _ = rt.render(600., 700., &mut Metrics).unwrap();

        assert_eq!(
            rt.app().calls.len(),
            2,
            "render_between={render_between}: expected 2 calls, got {:?}",
            rt.app().calls
        );
        let c1 = rt.app().calls[0];
        let c2 = rt.app().calls[1];
        assert_eq!(
            c1.max_offset, 200.,
            "render_between={render_between}: {c1:?}"
        );
        assert!(
            (c1.offset + c1.delta - 20.).abs() < 0.01,
            "render_between={render_between}: {c1:?}"
        );
        assert_eq!(
            c2.max_offset, 200.,
            "render_between={render_between}: {c2:?}"
        );
        assert!(
            (c2.offset + c2.delta - 200.).abs() < 0.01,
            "render_between={render_between}: {c2:?}"
        );
    }
}

#[test]
fn clamped_declared_offset_above_limit_does_not_fire_in_place_move() {
    // Callback intentionally does not pre-clamp `offset`.
    let mut rt = Runtime::new(LayoutProbeApp::new(400., 400., 800., 600.)).unwrap();
    rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
    let _ = rt.render(600., 700., &mut Metrics).unwrap();

    let m = rt.scroll_metrics("media-list").expect("scroll metrics");
    assert_eq!(m.offset.1, 400.);
    assert_eq!(m.content.1, 800.);
    assert!(m.at_bottom);

    let bar = bar_of(&rt, "media-list").expect("scrollbar");
    let x = bar.thumb.x + bar.thumb.width * 0.5;
    let start_y = bar.thumb.y + bar.thumb.height * 0.5;
    rt.dispatch(Event::PointerDown { x, y: start_y }).unwrap();
    rt.dispatch(Event::PointerMove { x, y: start_y }).unwrap();
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    assert!(
        rt.app().calls.is_empty(),
        "in-place move with declared offset above limit must not fire, got {:?}",
        rt.app().calls
    );

    // Moving upward from the clamped bottom must report effective offset 400, not raw 600.
    rt.dispatch(Event::PointerMove {
        x,
        y: start_y - 50.,
    })
    .unwrap();
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    assert_eq!(rt.app().calls.len(), 1);
    let call = rt.app().calls[0];
    assert_eq!(call.offset, 400.);
    assert_eq!(call.max_offset, 400.);
    assert!(call.delta < 0., "expected negative delta, got {call:?}");
}

#[test]
fn horizontal_scroll_clamps_when_child_narrows_with_vertical_range() {
    let mut rt = Runtime::new(LayoutProbeApp::new(100., 100., 500., 0.)).unwrap();
    rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
    rt.apply(LayoutProbeMsg::SetChildWidth(300.)).unwrap();
    let _ = rt.render(600., 700., &mut Metrics).unwrap();

    let node_id = rt.dom().by_id("media-list").unwrap();
    let computed = rt.computed().unwrap();
    let hbar = scrollbar_layout(rt.dom(), computed, node_id, ScrollbarMetrics::default())
        .and_then(|l| l.horizontal)
        .expect("horizontal scrollbar");
    let hx = hbar.track.x + hbar.track.width - 2.;
    let hy = hbar.track.y + hbar.track.height * 0.5;
    rt.dispatch(Event::PointerDown { x: hx, y: hy }).unwrap();
    let _ = rt.render(600., 700., &mut Metrics).unwrap();

    let m_scrolled = rt.scroll_metrics("media-list").expect("scroll metrics");
    assert!(
        (m_scrolled.offset.0 - 90.).abs() < 0.5,
        "expected horizontal page to ~90, got {}",
        m_scrolled.offset.0
    );

    // Narrow child to fit the 100 px container width; horizontal offset must clamp back to 0.
    rt.apply(LayoutProbeMsg::SetChildWidth(100.)).unwrap();
    let _ = rt.render(600., 700., &mut Metrics).unwrap();

    let m_narrow = rt.scroll_metrics("media-list").expect("scroll metrics");
    assert_eq!(m_narrow.offset.0, 0., "horizontal offset must clamp to 0");
    assert_eq!(m_narrow.offset.1, 0.);
    let child_id = rt.dom().by_id("wide-child").unwrap();
    let child_bounds = rt.computed().unwrap().nodes[child_id.index()].bounds;
    assert_eq!(
        child_bounds.x, 0.,
        "narrow child must not stay shifted left"
    );
    let node_id = rt.dom().by_id("media-list").unwrap();
    assert_eq!(rt.dom().get(node_id).unwrap().style().scroll_y, 0.);
    assert!(
        scrollbar_layout(
            rt.dom(),
            rt.computed().unwrap(),
            node_id,
            ScrollbarMetrics::default(),
        )
        .and_then(|l| l.horizontal)
        .is_none(),
        "horizontal scrollbar must disappear when child fits"
    );
}

#[test]
fn wheel_and_track_click_use_clamped_declared_offset() {
    // Declared offset 600 > max_offset 400 (content 800, viewport 400).
    let mut rt = Runtime::new(LayoutProbeApp::new(400., 400., 800., 600.)).unwrap();
    rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
    let _ = rt.render(600., 700., &mut Metrics).unwrap();

    // 1. Wheel passes clamped offset=400 and max_offset=400.
    rt.dispatch(Event::Scroll {
        x: 100.,
        y: 100.,
        delta_x: 0.,
        delta_y: -40.,
    })
    .unwrap();
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    assert_eq!(rt.app().calls.len(), 1);
    let wheel = rt.app().calls[0];
    assert_eq!(wheel.offset, 400.);
    assert_eq!(wheel.max_offset, 400.);
    assert_eq!(wheel.delta, -40.);

    // 2. Track click above thumb uses clamped offset=400 and max_offset=400.
    let mut rt = Runtime::new(LayoutProbeApp::new(400., 400., 800., 600.)).unwrap();
    rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    let bar = bar_of(&rt, "media-list").expect("scrollbar");
    let tx = bar.track.x + bar.track.width * 0.5;
    let above_y = bar.track.y + 1.;
    assert!(above_y < bar.thumb.y);
    rt.dispatch(Event::PointerDown { x: tx, y: above_y })
        .unwrap();
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    assert_eq!(rt.app().calls.len(), 1);
    let track = rt.app().calls[0];
    assert_eq!(track.offset, 400.);
    assert_eq!(track.max_offset, 400.);
    assert!(
        (track.delta - (-360.)).abs() < 0.5,
        "expected page up delta -360 from clamped 400, got {track:?}"
    );
}

struct AuditApp {
    offset: f32,
    content_height: f32,
    reported_scroll: Option<(f32, f32)>,
    reported_content: Option<(f32, f32)>,
}

impl AuditApp {
    fn new(offset: f32, content_height: f32) -> Self {
        Self {
            offset,
            content_height,
            reported_scroll: None,
            reported_content: None,
        }
    }
}

impl Application for AuditApp {
    type Message = ();

    fn update(&mut self, _: ()) {}

    fn layout_changed(&mut self, report: LayoutReport<'_>) -> bool {
        if let Some(geom) = report.node("media-list") {
            self.reported_scroll = Some(geom.scroll_offset);
            self.reported_content = geom.content_size;
        }
        false
    }

    fn view(&self) -> View<()> {
        let rows = (0..15).map(|i| {
            View::new(
                Node::new(Role::Button, format!("row {i}"))
                    .id(format!("row-{i}"))
                    .tab_index(0)
                    .styled(
                        Style::row()
                            .width(Length::Percent(1.))
                            .height(Length::Px(45.)),
                    ),
            )
        });
        let scroller = View::new(
            Node::new(Role::List, "Audit")
                .id("media-list")
                .vertical_scroll_range(self.offset, self.content_height)
                .styled(
                    Style::column()
                        .width(Length::Px(400.))
                        .height(Length::Px(400.))
                        .clip(true),
                ),
        )
        .accessibility_scroll_pages()
        .children(rows);
        View::new(
            Node::new(Role::Window, "Audit").styled(
                Style::column()
                    .width(Length::Px(600.))
                    .height(Length::Px(600.)),
            ),
        )
        .children([scroller])
    }
}

#[test]
fn focus_reveal_accessibility_and_layout_report_share_vertical_range() {
    let mut rt = Runtime::new(AuditApp::new(600., 800.)).unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();

    // LayoutReport matches clamped declared offset (400) and content height (800).
    assert_eq!(rt.app().reported_scroll, Some((0., 400.)));
    assert_eq!(rt.app().reported_content, Some((400., 800.)));

    // Accessibility page scroll does not offer a target on an app-owned vertical range.
    let node_id = rt.dom().by_id("media-list").unwrap();
    let target = rt
        .accessibility_frame()
        .and_then(|frame| frame.scroll_page_target(node_id, AccessibilityScrollDirection::Down));
    assert!(target.is_none());

    // Clipped row-14 cannot be revealed by runtime vertical scrolling, so
    // accessibility focus_target refuses to target it.
    let row_14 = rt.dom().by_id("row-14").unwrap();
    assert!(rt
        .accessibility_frame()
        .and_then(|frame| frame.focus_target(row_14))
        .is_none());

    // Partially visible row-8 (y=360..405 in 400 px viewport) IS focusable;
    // focusing it runs focus_scroll::reveal_offsets, which must not write
    // runtime style.scroll_y.
    let row_8 = rt.dom().by_id("row-8").unwrap();
    let focus_target = rt
        .accessibility_frame()
        .and_then(|frame| frame.focus_target(row_8))
        .expect("partially visible row-8 focus target");
    rt.accessibility_focus(&focus_target).unwrap();
    let _ = rt.render(600., 600., &mut Metrics).unwrap();
    let node_id = rt.dom().by_id("media-list").unwrap();
    assert_eq!(rt.dom().get(node_id).unwrap().style().scroll_y, 0.);
}
