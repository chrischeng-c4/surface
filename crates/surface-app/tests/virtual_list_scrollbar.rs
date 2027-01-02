use surface::{scrollbar_layout, Length, Node, Rect, Role, ScrollbarMetrics, Style, TextMeasurer};
use surface_app::{
    AccessibilityScrollDirection, Application, EditKey, Event, KeyboardScrollSession,
    NestedSheetBounds, NestedSheetEvent, NestedTouchOrder, NestedTouchSession, Queue, Runtime,
    ScrollPage, ScrollTarget, ScrollbarVisibility, View, VirtualList, VirtualListEvent,
    VirtualListOptions, VirtualListState,
};

struct Metrics;

impl TextMeasurer for Metrics {
    fn measure(&mut self, text: &str, size: f32, _: Option<f32>) -> (f32, f32) {
        (text.len() as f32 * size * 0.5, size)
    }
}

fn bar_of<A: Application>(rt: &Runtime<A>, id: &str) -> Option<surface::Bar> {
    let node_id = rt.dom().by_id(id)?;
    let computed = rt.computed()?;
    scrollbar_layout(rt.dom(), computed, node_id, ScrollbarMetrics::default())?.vertical
}

fn row_rect<A: Application>(rt: &Runtime<A>, id: &str) -> Option<Rect> {
    let node_id = rt.dom().by_id(id)?;
    rt.computed().map(|c| c.nodes[node_id.index()].bounds)
}

fn scroll_y_of<A: Application>(rt: &Runtime<A>, id: &str) -> f32 {
    let node_id = rt.dom().by_id(id).unwrap();
    rt.dom().get(node_id).unwrap().style().scroll_y
}

fn assert_close(actual: f32, expected: f32, label: &str) {
    assert!(
        (actual - expected).abs() <= 0.01,
        "{label}: expected {expected}, got {actual}"
    );
}

#[derive(Clone, Debug)]
enum ListMsg {
    List(VirtualListEvent),
    SetCount(usize),
    SetViewport(f32),
    SetDisabled(bool),
    SetWithoutInteraction(bool),
    SetDialog(bool),
    Latest,
    ScrollToBottom,
    Noop,
    Sheet(NestedSheetEvent),
}

struct RealListApp {
    options: VirtualListOptions,
    state: VirtualListState,
    scrolled: Vec<f32>,
    disabled: bool,
    without_interaction: bool,
    dialog: bool,
    stick: bool,
    keyboard_scroll: bool,
    keyboard_session: KeyboardScrollSession,
    accessibility_pages: bool,
    row_into_view: Option<usize>,
    nested_touch: bool,
    sheet_session: NestedTouchSession,
    sheet_pos: f32,
    sheet_events: Vec<NestedSheetEvent>,
    window_h: f32,
    queue: Option<Queue<ListMsg>>,
}

impl RealListApp {
    fn new(item_count: usize, row_height: f32, viewport_height: f32, overscan: usize) -> Self {
        Self {
            options: VirtualListOptions::new(item_count, row_height, viewport_height)
                .with_overscan(overscan),
            state: VirtualListState::new(),
            scrolled: Vec::new(),
            disabled: false,
            without_interaction: false,
            dialog: false,
            stick: false,
            keyboard_scroll: false,
            keyboard_session: KeyboardScrollSession::new(),
            accessibility_pages: false,
            row_into_view: None,
            nested_touch: false,
            sheet_session: NestedTouchSession::new(),
            sheet_pos: 0.,
            sheet_events: Vec::new(),
            window_h: 700.,
            queue: None,
        }
    }
}

impl Application for RealListApp {
    type Message = ListMsg;

    fn attach_queue(&mut self, queue: Queue<Self::Message>) {
        self.queue = Some(queue);
    }

    fn update(&mut self, message: Self::Message) {
        match message {
            ListMsg::List(event) => {
                if let VirtualListEvent::Scrolled(offset) = event {
                    self.scrolled.push(offset);
                }
                self.state.apply(event, self.options);
            }
            ListMsg::SetCount(count) => {
                self.options.item_count = count;
                self.state.clamp(self.options);
            }
            ListMsg::SetViewport(height) => {
                self.options.viewport_height = height;
            }
            ListMsg::SetDisabled(disabled) => self.disabled = disabled,
            ListMsg::SetWithoutInteraction(v) => self.without_interaction = v,
            ListMsg::SetDialog(open) => self.dialog = open,
            ListMsg::Latest => {
                if let Some(queue) = &self.queue {
                    queue.scroll_page(
                        "list-owner",
                        "media-list",
                        &self.keyboard_session,
                        ScrollPage::Latest,
                    );
                }
            }
            ListMsg::ScrollToBottom => {
                if let Some(queue) = &self.queue {
                    queue.scroll_to("media-list", ScrollTarget::Bottom);
                }
            }
            ListMsg::Noop => {}
            ListMsg::Sheet(event) => {
                if let NestedSheetEvent::Preview { position, .. }
                | NestedSheetEvent::End { position, .. } = event
                {
                    self.sheet_pos = position;
                }
                self.sheet_events.push(event);
            }
        }
    }

    fn view(&self) -> View<Self::Message> {
        let into_view = self.row_into_view;
        let mut list = VirtualList::new("media-list", &self.state, self.options, ListMsg::List)
            .render(|index, _| {
                let mut row = View::new(
                    Node::new(Role::ListItem, format!("item-{index}"))
                        .id(format!("row-{index}"))
                        .tab_index(0)
                        .styled(
                            Style::row()
                                .width(Length::Percent(1.))
                                .height(Length::Px(self.options.row_height)),
                        ),
                );
                if into_view == Some(index) {
                    row = row.accessibility_scroll_into_view();
                }
                row
            });
        if self.stick {
            list = list
                .stick_to_bottom(true)
                .keyboard_scroll_session(self.keyboard_session.clone());
        }
        if self.keyboard_scroll {
            list = list.keyboard_scroll(true);
        }
        if self.accessibility_pages {
            list = list.accessibility_scroll_pages();
        }
        let mut container = Node::new(Role::Group, "ListOwner").id("list-owner").styled(
            Style::column()
                .width(Length::Px(400.))
                .height(Length::Px(self.window_h)),
        );
        if self.disabled {
            container = container.disabled(true);
        }
        if self.stick {
            container = container.tab_index(0);
        }
        let mut owner = View::new(container).children([list]);
        if self.stick {
            owner = owner
                .keyboard_scroll_target("media-list")
                .keyboard_scroll_session(self.keyboard_session.clone());
        }
        if self.without_interaction {
            owner = owner.without_interaction(None);
        }
        if self.nested_touch {
            let bounds = NestedSheetBounds {
                position: self.sheet_pos,
                min: 0.,
                max: 50.,
            };
            owner = owner.on_nested_vertical_touch_with_order(
                self.sheet_session.clone(),
                "media-list",
                bounds,
                NestedTouchOrder::SheetFirst,
                ListMsg::Sheet,
            );
        }
        let mut root_children = vec![owner];
        if self.dialog {
            root_children.push(
                View::new(
                    Node::new(Role::Dialog, "Dialog").id("dialog").styled(
                        Style::column()
                            .fixed(surface::Insets {
                                left: Length::Px(10.),
                                top: Length::Px(10.),
                                right: Length::Auto,
                                bottom: Length::Auto,
                            })
                            .width(Length::Px(100.))
                            .height(Length::Px(100.)),
                    ),
                )
                .modal(ListMsg::SetDialog(false)),
            );
        }
        View::new(
            Node::new(Role::Window, "Test").styled(
                Style::column()
                    .width(Length::Px(600.))
                    .height(Length::Px(self.window_h)),
            ),
        )
        .children(root_children)
    }
}

#[test]
fn virtual_list_disabled_in_place_shrink_and_viewport_resize() {
    // 1. Disabled real VirtualList ignores track click and thumb drag.
    let mut rt = Runtime::new(RealListApp::new(100, 40., 400., 2)).unwrap();
    rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
    rt.apply(ListMsg::SetDisabled(true)).unwrap();
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    let bar = bar_of(&rt, "media-list").expect("bar");
    let x = bar.track.x + bar.track.width * 0.5;
    rt.dispatch(Event::PointerDown {
        x,
        y: bar.track.y + bar.track.height - 2.,
    })
    .unwrap();
    let start_y = bar.thumb.y + bar.thumb.height * 0.5;
    rt.dispatch(Event::PointerDown { x, y: start_y }).unwrap();
    rt.dispatch(Event::PointerMove {
        x,
        y: start_y + 100.,
    })
    .unwrap();
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    assert!(rt.app().scrolled.is_empty());
    assert_eq!(rt.app().state.scroll_offset(), 0.);

    // 2. In-place move sends nothing.
    rt.apply(ListMsg::SetDisabled(false)).unwrap();
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    let bar = bar_of(&rt, "media-list").expect("bar");
    let start_y = bar.thumb.y + bar.thumb.height * 0.5;
    rt.dispatch(Event::PointerDown { x, y: start_y }).unwrap();
    rt.dispatch(Event::PointerMove { x, y: start_y }).unwrap();
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    assert!(rt.app().scrolled.is_empty());

    // 3. Shorter during drag clamps sent offset; shrinking to fit sends nothing.
    rt.apply(ListMsg::SetCount(20)).unwrap();
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    rt.dispatch(Event::PointerMove {
        x,
        y: start_y + 180.,
    })
    .unwrap();
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    assert!(
        rt.app().scrolled.iter().all(|&v| v <= 400. + 0.01),
        "scrolled values exceeded 400: {:?}",
        rt.app().scrolled
    );
    let count_before_fit = rt.app().scrolled.len();
    rt.apply(ListMsg::SetCount(5)).unwrap();
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    rt.dispatch(Event::PointerMove {
        x,
        y: start_y + 240.,
    })
    .unwrap();
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    assert_eq!(rt.app().scrolled.len(), count_before_fit);

    // 4. Viewport height grows 400 -> 600 on 20 rows (800 px -> max 200).
    // Moves +10 and +150 send exactly [20.0, 200.0] with and without render between.
    for render_between in [false, true] {
        let mut rt = Runtime::new(RealListApp::new(20, 40., 400., 2)).unwrap();
        rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
        let _ = rt.render(600., 700., &mut Metrics).unwrap();
        let bar = bar_of(&rt, "media-list").expect("bar");
        assert_close(bar.track.height, 400., "track");
        assert_close(bar.thumb.height, 200., "thumb");
        let x = bar.thumb.x + bar.thumb.width * 0.5;
        let start_y = bar.thumb.y + bar.thumb.height * 0.5;
        rt.dispatch(Event::PointerDown { x, y: start_y }).unwrap();

        rt.apply(ListMsg::SetViewport(600.)).unwrap();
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
            rt.app().scrolled.len(),
            2,
            "render_between={render_between}: {:?}",
            rt.app().scrolled
        );
        assert_close(rt.app().scrolled[0], 20., "first move");
        assert_close(rt.app().scrolled[1], 200., "second move");
    }
}

#[test]
fn virtual_list_shift_and_bar() {
    let start = || {
        let mut rt = Runtime::new(RealListApp::new(100, 40., 400., 2)).unwrap();
        rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
        let _ = rt.render(600., 700., &mut Metrics).unwrap();
        rt.apply(ListMsg::ScrollToBottom).unwrap();
        let _ = rt.render(600., 700., &mut Metrics).unwrap();
        let bar = bar_of(&rt, "media-list").expect("bar");
        assert_close(scroll_y_of(&rt, "media-list"), 120., "shift");
        assert_close(rt.app().state.scroll_offset(), 0., "state");
        assert_close(bar.thumb.y, 12., "thumb y");
        (rt, bar)
    };

    // In-place move sends nothing and keeps shift.
    let (mut rt, bar) = start();
    let x = bar.thumb.x + bar.thumb.width * 0.5;
    let start_y = bar.thumb.y + bar.thumb.height * 0.5;
    rt.dispatch(Event::PointerDown { x, y: start_y }).unwrap();
    rt.dispatch(Event::PointerMove { x, y: start_y }).unwrap();
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    assert!(rt.app().scrolled.is_empty());
    assert_close(scroll_y_of(&rt, "media-list"), 120., "shift kept");

    // Drag +36 px -> state 480, shift 0.
    rt.dispatch(Event::PointerMove {
        x,
        y: start_y + 36.,
    })
    .unwrap();
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    assert_close(rt.app().state.scroll_offset(), 480., "drag +36 state");
    assert_close(scroll_y_of(&rt, "media-list"), 0., "drag +36 shift");

    // Click below thumb from the same start -> state 480, shift 0.
    let (mut rt, bar) = start();
    rt.dispatch(Event::PointerDown {
        x,
        y: bar.track.y + bar.track.height - 2.,
    })
    .unwrap();
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    assert_close(rt.app().state.scroll_offset(), 480., "track click state");
    assert_close(scroll_y_of(&rt, "media-list"), 0., "track click shift");

    // Drag -12 px from the same start -> state 0, shift 0.
    let (mut rt, bar) = start();
    let start_y = bar.thumb.y + bar.thumb.height * 0.5;
    rt.dispatch(Event::PointerDown { x, y: start_y }).unwrap();
    rt.dispatch(Event::PointerMove {
        x,
        y: start_y - 12.,
    })
    .unwrap();
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    assert_close(rt.app().state.scroll_offset(), 0., "drag -12 state");
    assert_close(scroll_y_of(&rt, "media-list"), 0., "drag -12 shift");
}

#[test]
fn virtual_list_stick_to_bottom() {
    let start = || {
        let mut app = RealListApp::new(100, 40., 400., 2);
        app.stick = true;
        app.state
            .apply(VirtualListEvent::Scrolled(3600.), app.options);
        let mut rt = Runtime::new(app).unwrap();
        rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
        let _ = rt.render(600., 700., &mut Metrics).unwrap();
        rt
    };

    // Drag -360 px -> state 0, row-0 at y=0, shift 0, thumb at 0 for 3 frames.
    let mut rt = start();
    let bar = bar_of(&rt, "media-list").expect("bar");
    let x = bar.thumb.x + bar.thumb.width * 0.5;
    let start_y = bar.thumb.y + bar.thumb.height * 0.5;
    rt.dispatch(Event::PointerDown { x, y: start_y }).unwrap();
    rt.dispatch(Event::PointerMove {
        x,
        y: start_y - 360.,
    })
    .unwrap();
    rt.dispatch(Event::PointerUp {
        x,
        y: start_y - 360.,
    })
    .unwrap();
    for frame in 0..3 {
        let _ = rt.render(600., 700., &mut Metrics).unwrap();
        assert_close(
            rt.app().state.scroll_offset(),
            0.,
            &format!("f{frame} state"),
        );
        assert_close(
            scroll_y_of(&rt, "media-list"),
            0.,
            &format!("f{frame} shift"),
        );
        assert_close(
            row_rect(&rt, "row-0").unwrap().y,
            0.,
            &format!("f{frame} row-0"),
        );
        assert_close(
            bar_of(&rt, "media-list").unwrap().thumb.y,
            0.,
            &format!("f{frame} thumb"),
        );
    }

    // Drag -180 px -> state 1800, thumb at 180 for 3 frames.
    let mut rt = start();
    let bar = bar_of(&rt, "media-list").expect("bar");
    let start_y = bar.thumb.y + bar.thumb.height * 0.5;
    rt.dispatch(Event::PointerDown { x, y: start_y }).unwrap();
    rt.dispatch(Event::PointerMove {
        x,
        y: start_y - 180.,
    })
    .unwrap();
    rt.dispatch(Event::PointerUp {
        x,
        y: start_y - 180.,
    })
    .unwrap();
    for frame in 0..3 {
        let _ = rt.render(600., 700., &mut Metrics).unwrap();
        assert_close(
            rt.app().state.scroll_offset(),
            1800.,
            &format!("mid f{frame} state"),
        );
        assert_close(
            bar_of(&rt, "media-list").unwrap().thumb.y,
            180.,
            &format!("mid f{frame} thumb"),
        );
    }

    // Two moves in one frame (-36 and -72) -> state 2880.
    let mut rt = start();
    let bar = bar_of(&rt, "media-list").expect("bar");
    let start_y = bar.thumb.y + bar.thumb.height * 0.5;
    rt.dispatch(Event::PointerDown { x, y: start_y }).unwrap();
    rt.dispatch(Event::PointerMove {
        x,
        y: start_y - 36.,
    })
    .unwrap();
    rt.dispatch(Event::PointerMove {
        x,
        y: start_y - 72.,
    })
    .unwrap();
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    assert_close(rt.app().state.scroll_offset(), 2880., "two moves");

    // Click above thumb -> state 3240 in 2 frames; +10 rows keeps state; drag back -> stuck.
    let mut rt = start();
    let bar = bar_of(&rt, "media-list").expect("bar");
    rt.dispatch(Event::PointerDown {
        x,
        y: bar.track.y + 1.,
    })
    .unwrap();
    for _ in 0..2 {
        let _ = rt.render(600., 700., &mut Metrics).unwrap();
        assert_close(rt.app().state.scroll_offset(), 3240., "track up");
    }
    rt.apply(ListMsg::SetCount(110)).unwrap();
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    assert_close(rt.app().state.scroll_offset(), 3240., "after +10 rows");
    assert!(!rt.scroll_metrics("media-list").unwrap().stuck);

    let bar = bar_of(&rt, "media-list").expect("bar");
    let start_y = bar.thumb.y + bar.thumb.height * 0.5;
    rt.dispatch(Event::PointerDown { x, y: start_y }).unwrap();
    rt.dispatch(Event::PointerMove {
        x,
        y: bar.track.y + bar.track.height,
    })
    .unwrap();
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    assert_close(
        rt.app().state.scroll_offset(),
        4000.,
        "drag back to 110 end",
    );
    assert!(rt.scroll_metrics("media-list").unwrap().stuck);

    // After click away, Latest makes stuck true again.
    let mut rt = start();
    let bar = bar_of(&rt, "media-list").expect("bar");
    rt.dispatch(Event::PointerDown {
        x,
        y: bar.track.y + 1.,
    })
    .unwrap();
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    assert!(!rt.scroll_metrics("media-list").unwrap().stuck);
    rt.apply(ListMsg::Latest).unwrap();
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    assert!(rt.scroll_metrics("media-list").unwrap().stuck);
}

#[test]
fn virtual_list_stick_to_bottom_mounted_edge() {
    let start_line2 = || {
        let mut app = RealListApp::new(101, 40., 400., 0);
        app.stick = true;
        app.state
            .apply(VirtualListEvent::Scrolled(3640.), app.options);
        let mut rt = Runtime::new(app).unwrap();
        rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
        let _ = rt.render(600., 700., &mut Metrics).unwrap();
        let bar = bar_of(&rt, "media-list").expect("bar");
        let x = bar.thumb.x + bar.thumb.width * 0.5;
        let start_y = bar.thumb.y + bar.thumb.height * 0.5;
        rt.dispatch(Event::PointerDown { x, y: start_y }).unwrap();
        rt.dispatch(Event::PointerMove { x, y: start_y - 4. })
            .unwrap();
        rt.dispatch(Event::PointerUp { x, y: start_y - 4. })
            .unwrap();
        let _ = rt.render(600., 700., &mut Metrics).unwrap();
        let _ = rt.render(600., 700., &mut Metrics).unwrap();
        let m = rt.scroll_metrics("media-list").unwrap();
        assert!(!m.stuck, "line 1 stuck");
        assert_close(rt.app().state.scroll_offset(), 3599.6, "line 1 state");
        assert_close(scroll_y_of(&rt, "media-list"), 0., "line 1 shift");
        assert_close(row_rect(&rt, "row-90").unwrap().y, 0., "line 1 row-90");
        assert_close(
            bar_of(&rt, "media-list").unwrap().thumb.y,
            356.40,
            "line 1 thumb",
        );

        rt.apply(ListMsg::SetViewport(401.)).unwrap();
        let _ = rt.render(600., 700., &mut Metrics).unwrap();
        let _ = rt.render(600., 700., &mut Metrics).unwrap();
        let m = rt.scroll_metrics("media-list").unwrap();
        assert!(!m.stuck, "line 2 stuck");
        assert_close(rt.app().state.scroll_offset(), 3599.6, "line 2 state");
        assert_close(scroll_y_of(&rt, "media-list"), 0., "line 2 shift");
        assert_close(row_rect(&rt, "row-90").unwrap().y, 0., "line 2 row-90");
        assert_close(row_rect(&rt, "row-100").unwrap().y, 400., "line 2 row-100");
        assert_close(
            bar_of(&rt, "media-list").unwrap().thumb.y,
            357.29,
            "line 2 thumb",
        );
        rt
    };

    // Line 3 (120 rows) and Line 4 (101 rows, drag to end).
    let mut rt = start_line2();
    rt.apply(ListMsg::SetCount(120)).unwrap();
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    assert!(
        !rt.scroll_metrics("media-list").unwrap().stuck,
        "line 3 stuck"
    );
    assert_close(rt.app().state.scroll_offset(), 3599.6, "line 3 state");
    assert_close(scroll_y_of(&rt, "media-list"), 0., "line 3 shift");
    assert_close(row_rect(&rt, "row-90").unwrap().y, 0., "line 3 row-90");
    assert_close(
        bar_of(&rt, "media-list").unwrap().thumb.y,
        300.72,
        "line 3 thumb",
    );

    rt.apply(ListMsg::SetCount(101)).unwrap();
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    let bar = bar_of(&rt, "media-list").expect("bar");
    let x = bar.thumb.x + bar.thumb.width * 0.5;
    let start_y = bar.thumb.y + bar.thumb.height * 0.5;
    rt.dispatch(Event::PointerDown { x, y: start_y }).unwrap();
    rt.dispatch(Event::PointerMove {
        x,
        y: bar.track.y + bar.track.height,
    })
    .unwrap();
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    assert!(
        rt.scroll_metrics("media-list").unwrap().stuck,
        "line 4 stuck"
    );
    assert_close(rt.app().state.scroll_offset(), 3639., "line 4 state");
    assert_close(scroll_y_of(&rt, "media-list"), 0., "line 4 shift");
    assert_close(row_rect(&rt, "row-100").unwrap().y, 361., "line 4 row-100");
    assert_close(
        bar_of(&rt, "media-list").unwrap().thumb.y,
        361.20,
        "line 4 thumb",
    );

    // Line 5: from line 2, Latest or scroll_to(Bottom).
    for msg in [ListMsg::Latest, ListMsg::ScrollToBottom] {
        let mut rt = start_line2();
        rt.apply(msg).unwrap();
        let _ = rt.render(600., 700., &mut Metrics).unwrap();
        assert!(
            rt.scroll_metrics("media-list").unwrap().stuck,
            "line 5 stuck"
        );
        assert_close(rt.app().state.scroll_offset(), 3599.6, "line 5 state");
        assert_close(scroll_y_of(&rt, "media-list"), 39., "line 5 shift");
        assert_close(row_rect(&rt, "row-100").unwrap().y, 361., "line 5 row-100");
        assert_close(
            bar_of(&rt, "media-list").unwrap().thumb.y,
            361.16,
            "line 5 thumb",
        );
    }

    // Line 6: from line 2, wheel by 500.
    let mut rt = start_line2();
    rt.dispatch(Event::Scroll {
        x: 100.,
        y: 100.,
        delta_x: 0.,
        delta_y: 500.,
    })
    .unwrap();
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    assert!(
        rt.scroll_metrics("media-list").unwrap().stuck,
        "line 6 stuck"
    );
    assert_close(rt.app().state.scroll_offset(), 3639., "line 6 state");
    assert_close(scroll_y_of(&rt, "media-list"), 0., "line 6 shift");
    assert_close(row_rect(&rt, "row-100").unwrap().y, 361., "line 6 row-100");
    assert_close(
        bar_of(&rt, "media-list").unwrap().thumb.y,
        361.20,
        "line 6 thumb",
    );
}

#[test]
fn virtual_list_press_targeting_and_drag_cancel() {
    // 1. Behind a dialog: track click sends nothing and closes the dialog.
    let mut app = RealListApp::new(100, 40., 400., 2);
    app.dialog = true;
    let mut rt = Runtime::new(app).unwrap();
    rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    let bar = bar_of(&rt, "media-list").expect("bar");
    let x = bar.track.x + bar.track.width * 0.5;
    rt.dispatch(Event::PointerDown {
        x,
        y: bar.track.y + bar.track.height - 2.,
    })
    .unwrap();
    rt.dispatch(Event::PointerUp {
        x,
        y: bar.track.y + bar.track.height - 2.,
    })
    .unwrap();
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    assert!(rt.app().scrolled.is_empty());
    assert!(!rt.app().dialog);

    // 2. Drag +36 (state 360), then disabled / without_interaction / dialog opens:
    // move to +72 sends nothing (with and without frame); re-enable move to +100 sends nothing.
    for (kind, render_between) in [
        ("disabled", false),
        ("disabled", true),
        ("without_interaction", false),
        ("without_interaction", true),
        ("dialog", false),
        ("dialog", true),
    ] {
        let mut rt = Runtime::new(RealListApp::new(100, 40., 400., 2)).unwrap();
        rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
        let _ = rt.render(600., 700., &mut Metrics).unwrap();
        let bar = bar_of(&rt, "media-list").expect("bar");
        let start_y = bar.thumb.y + bar.thumb.height * 0.5;
        rt.dispatch(Event::PointerDown { x, y: start_y }).unwrap();
        rt.dispatch(Event::PointerMove {
            x,
            y: start_y + 36.,
        })
        .unwrap();
        let _ = rt.render(600., 700., &mut Metrics).unwrap();
        assert_close(rt.app().state.scroll_offset(), 360., kind);
        let count = rt.app().scrolled.len();

        let (disable_msg, enable_msg) = match kind {
            "disabled" => (ListMsg::SetDisabled(true), ListMsg::SetDisabled(false)),
            "without_interaction" => (
                ListMsg::SetWithoutInteraction(true),
                ListMsg::SetWithoutInteraction(false),
            ),
            "dialog" => (ListMsg::SetDialog(true), ListMsg::SetDialog(false)),
            _ => unreachable!(),
        };
        rt.apply(disable_msg).unwrap();
        if render_between {
            let _ = rt.render(600., 700., &mut Metrics).unwrap();
        }
        rt.dispatch(Event::PointerMove {
            x,
            y: start_y + 72.,
        })
        .unwrap();
        assert_eq!(
            rt.app().scrolled.len(),
            count,
            "{kind} rb={render_between} +72"
        );

        rt.apply(enable_msg).unwrap();
        let _ = rt.render(600., 700., &mut Metrics).unwrap();
        rt.dispatch(Event::PointerMove {
            x,
            y: start_y + 100.,
        })
        .unwrap();
        assert_eq!(
            rt.app().scrolled.len(),
            count,
            "{kind} rb={render_between} +100"
        );
    }
}

#[test]
fn virtual_list_other_scroll_ways_match_main() {
    // 1. Accessibility into view on mounted clipped row-12 (y=480 -> shift 120, y=360).
    let mut app = RealListApp::new(100, 40., 400., 2);
    app.row_into_view = Some(12);
    let mut rt = Runtime::new(app).unwrap();
    rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    assert_close(row_rect(&rt, "row-12").unwrap().y, 480., "row-12 start");
    let row_12 = rt.dom().by_id("row-12").unwrap();
    let target = rt
        .accessibility_frame()
        .and_then(|f| f.scroll_target(row_12))
        .expect("row-12 scroll target");
    assert_eq!(
        rt.accessibility_scroll_into_view(&target).unwrap(),
        surface_app::AccessibilityScrollResult::Scheduled
    );
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    assert_close(scroll_y_of(&rt, "media-list"), 120., "into view shift");
    assert_close(row_rect(&rt, "row-12").unwrap().y, 360., "row-12 after");
    assert_close(
        bar_of(&rt, "media-list").unwrap().thumb.y,
        12.,
        "into view thumb",
    );

    // 2. keyboard_scroll(true), PageDown as Event::Edit, with layout and after rebuild without frame.
    for rebuild_without_frame in [false, true] {
        let mut app = RealListApp::new(100, 40., 400., 2);
        app.keyboard_scroll = true;
        let mut rt = Runtime::new(app).unwrap();
        rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
        let _ = rt.render(600., 700., &mut Metrics).unwrap();
        let list_id = rt.dom().by_id("media-list").unwrap();
        let focus = rt
            .accessibility_frame()
            .and_then(|f| f.focus_target(list_id))
            .expect("list focus");
        rt.accessibility_focus(&focus).unwrap();
        let _ = rt.render(600., 700., &mut Metrics).unwrap();
        if rebuild_without_frame {
            rt.apply(ListMsg::Noop).unwrap();
        }
        let handled = rt
            .dispatch(Event::Edit {
                key: EditKey::PageDown,
                extend: false,
                by_word: false,
            })
            .unwrap();
        assert!(handled, "rb={rebuild_without_frame}");
        let _ = rt.render(600., 700., &mut Metrics).unwrap();
        assert_close(scroll_y_of(&rt, "media-list"), 120., "page down shift");
        assert_close(
            bar_of(&rt, "media-list").unwrap().thumb.y,
            12.,
            "page down thumb",
        );
    }

    // 3. Accessibility pages: Down offered & Scheduled -> shift 120; Up/Left/Right None.
    let mut app = RealListApp::new(100, 40., 400., 2);
    app.accessibility_pages = true;
    let mut rt = Runtime::new(app).unwrap();
    rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    let list_id = rt.dom().by_id("media-list").unwrap();
    let frame = rt.accessibility_frame().unwrap();
    assert!(frame
        .scroll_page_target(list_id, AccessibilityScrollDirection::Up)
        .is_none());
    assert!(frame
        .scroll_page_target(list_id, AccessibilityScrollDirection::Left)
        .is_none());
    assert!(frame
        .scroll_page_target(list_id, AccessibilityScrollDirection::Right)
        .is_none());
    let down = frame
        .scroll_page_target(list_id, AccessibilityScrollDirection::Down)
        .expect("Down offered");
    assert_eq!(
        rt.accessibility_scroll_page(&down).unwrap(),
        surface_app::AccessibilityScrollResult::Scheduled
    );
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    assert_close(scroll_y_of(&rt, "media-list"), 120., "a11y page shift");
    assert_close(
        bar_of(&rt, "media-list").unwrap().thumb.y,
        12.,
        "a11y page thumb",
    );

    // 4. Focus on row-10 cut off by 20 px at state 20 -> shift 20.
    let mut app = RealListApp::new(100, 40., 400., 2);
    app.state
        .apply(VirtualListEvent::Scrolled(20.), app.options);
    let mut rt = Runtime::new(app).unwrap();
    rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    let row_10 = rt.dom().by_id("row-10").unwrap();
    let focus = rt
        .accessibility_frame()
        .and_then(|f| f.focus_target(row_10))
        .expect("row-10 focus");
    rt.accessibility_focus(&focus).unwrap();
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    assert_close(scroll_y_of(&rt, "media-list"), 20., "focus shift");
    assert_close(
        bar_of(&rt, "media-list").unwrap().thumb.y,
        4.,
        "focus thumb",
    );

    // 5. scroll_to(Bottom) -> true, shift 120.
    let mut rt = Runtime::new(RealListApp::new(100, 40., 400., 2)).unwrap();
    rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    assert!(rt.scroll_to("media-list", ScrollTarget::Bottom));
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    assert_close(scroll_y_of(&rt, "media-list"), 120., "scroll_to shift");
    assert_close(
        bar_of(&rt, "media-list").unwrap().thumb.y,
        12.,
        "scroll_to thumb",
    );

    // 6. Wheel by 50 -> state 50, shift 0.
    let mut rt = Runtime::new(RealListApp::new(100, 40., 400., 2)).unwrap();
    rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    rt.dispatch(Event::Scroll {
        x: 100.,
        y: 100.,
        delta_x: 0.,
        delta_y: 50.,
    })
    .unwrap();
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    assert_close(rt.app().state.scroll_offset(), 50., "wheel state");
    assert_close(scroll_y_of(&rt, "media-list"), 0., "wheel shift");
    assert_close(
        bar_of(&rt, "media-list").unwrap().thumb.y,
        5.,
        "wheel thumb",
    );

    // 7. Sheet first, finger on the rows: up by 30, 70, 110 px; sheet max 50 -> shift 0, 20, 60.
    let mut app = RealListApp::new(100, 40., 400., 2);
    app.nested_touch = true;
    let mut rt = Runtime::new(app).unwrap();
    rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    rt.dispatch_touch(Event::PointerDown { x: 100., y: 200. })
        .unwrap();
    for (dy, expected_shift) in [(30., 0.), (70., 20.), (110., 60.)] {
        rt.dispatch_touch(Event::PointerMove {
            x: 100.,
            y: 200. - dy,
        })
        .unwrap();
        let _ = rt.render(600., 700., &mut Metrics).unwrap();
        assert_close(
            scroll_y_of(&rt, "media-list"),
            expected_shift,
            "sheet shift",
        );
        assert_close(
            bar_of(&rt, "media-list").unwrap().thumb.y,
            expected_shift * 0.1,
            "sheet thumb",
        );
    }
    rt.dispatch_touch(Event::PointerUp { x: 100., y: 90. })
        .unwrap();
    assert_eq!(
        rt.app()
            .sheet_events
            .iter()
            .filter(|e| matches!(e, NestedSheetEvent::Preview { .. }))
            .count(),
        3
    );
    assert!(matches!(
        rt.app().sheet_events.last(),
        Some(NestedSheetEvent::End { .. })
    ));

    // 8. Known limit on `main`: sheet-first touch starting on the thumb is
    // taken by the sheet before reaching the bar, so releasing the finger
    // leaves the bar drag open (tracked separately on #575).
    let mut app = RealListApp::new(100, 40., 400., 2);
    app.nested_touch = true;
    let mut rt = Runtime::new(app).unwrap();
    rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    let bar = bar_of(&rt, "media-list").expect("bar");
    let tx = bar.thumb.x + bar.thumb.width * 0.5;
    let ty = bar.thumb.y + bar.thumb.height * 0.5;
    rt.dispatch_touch(Event::PointerDown { x: tx, y: ty })
        .unwrap();
    rt.dispatch_touch(Event::PointerMove { x: tx, y: ty - 30. })
        .unwrap();
    rt.dispatch_touch(Event::PointerUp { x: tx, y: ty - 30. })
        .unwrap();
    rt.dispatch(Event::PointerMove { x: tx, y: 380. }).unwrap();
    let _ = rt.render(600., 700., &mut Metrics).unwrap();
    assert_close(rt.app().state.scroll_offset(), 3600., "known thumb limit");
}

struct TwoAxisApp {
    child_width: f32,
}

impl Application for TwoAxisApp {
    type Message = f32;
    fn update(&mut self, width: f32) {
        self.child_width = width;
    }
    fn view(&self) -> View<f32> {
        let child = View::new(
            Node::new(Role::Text, "child").id("child").styled(
                Style::row()
                    .width(Length::Px(self.child_width))
                    .height(Length::Px(300.)),
            ),
        );
        let area = View::new(
            Node::new(Role::Group, "area").id("area").styled(
                Style::column()
                    .width(Length::Px(100.))
                    .height(Length::Px(100.))
                    .clip(true),
            ),
        )
        .accessibility_scroll_pages()
        .children([child]);
        View::new(
            Node::new(Role::Window, "w").styled(
                Style::column()
                    .width(Length::Px(200.))
                    .height(Length::Px(200.)),
            ),
        )
        .children([area])
    }
}

#[test]
fn ordinary_scroller_accessibility_pages_two_axes() {
    let mut rt = Runtime::new(TwoAxisApp { child_width: 300. }).unwrap();
    let _ = rt.render(200., 200., &mut Metrics).unwrap();
    let id = rt.dom().by_id("area").unwrap();
    let right = rt
        .accessibility_frame()
        .and_then(|f| f.scroll_page_target(id, AccessibilityScrollDirection::Right))
        .expect("Right offered");
    rt.accessibility_scroll_page(&right).unwrap();
    let _ = rt.render(200., 200., &mut Metrics).unwrap();
    assert_close(rt.scroll_metrics("area").unwrap().offset.0, 100., "right 1");

    let right = rt
        .accessibility_frame()
        .and_then(|f| f.scroll_page_target(id, AccessibilityScrollDirection::Right))
        .expect("Right offered again");
    rt.accessibility_scroll_page(&right).unwrap();
    let _ = rt.render(200., 200., &mut Metrics).unwrap();
    assert_close(rt.scroll_metrics("area").unwrap().offset.0, 200., "right 2");

    let left = rt
        .accessibility_frame()
        .and_then(|f| f.scroll_page_target(id, AccessibilityScrollDirection::Left))
        .expect("Left offered");
    rt.accessibility_scroll_page(&left).unwrap();
    let _ = rt.render(200., 200., &mut Metrics).unwrap();
    assert_close(rt.scroll_metrics("area").unwrap().offset.0, 100., "left 1");

    rt.apply(100.).unwrap();
    let _ = rt.render(200., 200., &mut Metrics).unwrap();
    assert_close(rt.scroll_metrics("area").unwrap().offset.0, 0., "narrow x");
    let id = rt.dom().by_id("area").unwrap();
    assert!(rt
        .accessibility_frame()
        .and_then(|f| f.scroll_page_target(id, AccessibilityScrollDirection::Right))
        .is_none());
}

struct DisabledPlainApp;

impl Application for DisabledPlainApp {
    type Message = ();
    fn update(&mut self, _: ()) {}
    fn view(&self) -> View<()> {
        let child = View::new(
            Node::new(Role::Text, "content").styled(
                Style::row()
                    .width(Length::Px(100.))
                    .height(Length::Px(300.)),
            ),
        );
        let area = View::new(
            Node::new(Role::Group, "plain")
                .id("plain")
                .disabled(true)
                .styled(
                    Style::column()
                        .width(Length::Px(100.))
                        .height(Length::Px(100.))
                        .clip(true),
                ),
        )
        .children([child]);
        View::new(
            Node::new(Role::Window, "w").styled(
                Style::column()
                    .width(Length::Px(200.))
                    .height(Length::Px(200.)),
            ),
        )
        .children([area])
    }
}

#[test]
fn disabled_ordinary_scroller_still_moves_by_bar() {
    let mut rt = Runtime::new(DisabledPlainApp).unwrap();
    rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
    let _ = rt.render(200., 200., &mut Metrics).unwrap();
    let bar = bar_of(&rt, "plain").expect("bar");
    let x = bar.thumb.x + bar.thumb.width * 0.5;
    let start_y = bar.thumb.y + bar.thumb.height * 0.5;
    rt.dispatch(Event::PointerDown { x, y: start_y }).unwrap();
    rt.dispatch(Event::PointerMove {
        x,
        y: start_y + 30.,
    })
    .unwrap();
    let _ = rt.render(200., 200., &mut Metrics).unwrap();
    assert_close(scroll_y_of(&rt, "plain"), 90., "plain disabled bar drag");
}

#[test]
fn virtual_list_thumb_matches_picture_geometry() {
    for (idx, expected_y) in [(0usize, 0.), (100, 161.84), (199, 336.)] {
        let mut app = RealListApp::new(200, 40., 360., 2);
        app.window_h = 360.;
        app.state.scroll_to(idx, app.options);
        let mut rt = Runtime::new(app).unwrap();
        rt.set_scrollbar_visibility(ScrollbarVisibility::Always);
        let _ = rt.render(420., 360., &mut Metrics).unwrap();
        let bar = bar_of(&rt, "media-list").expect("bar");
        assert_close(bar.thumb.height, 24., "picture thumb height");
        assert_close(bar.thumb.y, expected_y, &format!("picture idx={idx}"));
    }
}
