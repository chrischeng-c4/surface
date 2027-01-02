use surface::{
    drag_offset, scrollbar_layout, Color, Length, Node, PaintOp, Rect, Role, ScrollbarMetrics,
    Style, TextMeasurer,
};
use surface_app::{
    Application, Event, Key, KeyPress, Modifiers, Runtime, ScrollbarVisibility, View, VirtualList,
    VirtualListEvent, VirtualListOptions, VirtualListState,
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
