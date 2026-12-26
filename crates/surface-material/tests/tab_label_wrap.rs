//! Tab labels wrap at words only (decision 0010): at most two lines, and one
//! line when the tab has an icon. Above text scale 1 they wrap as before.

use surface::TextMeasurer;
use surface::{ExtendedDisplayList, ExtendedPaintOp, Node, PaintOp, Rect, Role, Style, TextWrap};
use surface_app::{Application, Runtime, View};
use surface_material::{
    shape::LayoutDirection, Density, TabActivation, TabBarKind, TabBarLayout, TabBarMotion,
    TabBarOptions, TabItem, Theme, VectorIcon,
};
use surface_wgpu::TextSystem;

const IDS: [&str; 4] = ["general", "appearance", "keyboard", "about"];
const PANELS: [&str; 4] = ["p-general", "p-appearance", "p-keyboard", "p-about"];
const LABELS: [&str; 4] = ["General", "Appearance", "Keyboard shortcuts", "About"];
const SHORT: [&str; 4] = ["A", "B", "C", "D"];
const WIDTH: f32 = 360.;
const LINE: f32 = 20.;

struct Bar {
    kind: TabBarKind,
    icon: bool,
    density: Density,
    scale: f32,
    labels: [&'static str; 4],
}

fn options() -> TabBarOptions<'static> {
    TabBarOptions {
        id: "tabs",
        name: "Settings",
        kind: TabBarKind::Primary,
        layout: TabBarLayout::Fixed,
        direction: LayoutDirection::LeftToRight,
        available_width: WIDTH,
        text_scale: 1.,
        selected: Some(IDS[0]),
        activation: TabActivation::Manual,
    }
}

fn items(icon: bool, labels: [&'static str; 4]) -> Vec<TabItem<'static, ()>> {
    (0..4)
        .map(|i| TabItem {
            id: IDS[i],
            label: labels[i],
            name: None,
            icon: icon.then(|| VectorIcon::new([[2., 2.], [22., 2.], [12., 22.]]).unwrap()),
            disabled: false,
            panel_id: PANELS[i],
            on_select: (),
        })
        .collect()
}

impl Application for Bar {
    type Message = ();

    fn update(&mut self, (): ()) {}

    fn view(&self) -> View<()> {
        let theme = Theme::light().with_density(self.density);
        let bar = theme
            .tab_bar(
                TabBarOptions {
                    kind: self.kind,
                    text_scale: self.scale,
                    ..options()
                },
                items(self.icon, self.labels),
                &TabBarMotion::default(),
                |_| (),
            )
            .unwrap();
        let panel = theme.tab_panel(
            PANELS[0],
            "tabs",
            IDS[0],
            Default::default(),
            View::new(Node::new(Role::Text, "").text("Panel")),
        );
        View::new(Node::new(Role::Group, "").styled(Style::column())).children([bar, panel])
    }
}

fn render(bar: Bar) -> (Runtime<Bar>, ExtendedDisplayList) {
    let mut fonts = TextSystem::default();
    let mut runtime = Runtime::new(bar).unwrap();
    let list = runtime.render_extended(WIDTH, 520., &mut fonts).unwrap();
    (runtime, list)
}

fn bounds(runtime: &Runtime<Bar>, id: &str) -> Rect {
    runtime.computed().unwrap().nodes[runtime.dom().by_id(id).unwrap().index()].bounds
}

/// The line limit of the paint of `text`, if it wraps at words.
fn line_limit(list: &ExtendedDisplayList, label: &str) -> Option<Option<u16>> {
    list.ops().iter().find_map(|op| match op {
        ExtendedPaintOp::WrappedText(wrapped) => match wrapped.run() {
            PaintOp::Text { text, .. } | PaintOp::StyledText { text, .. } if text == label => {
                Some(wrapped.wrap().line_limit())
            }
            _ => None,
        },
        _ => None,
    })
}

#[test]
fn a_tab_with_an_icon_has_a_label_of_one_line_and_labels_do_not_set_the_height() {
    let mut heights = Vec::new();
    for density in [Density::Standard, Density::Dense] {
        let bar = |labels| Bar {
            kind: TabBarKind::Primary,
            icon: true,
            density,
            scale: 1.,
            labels,
        };
        let (short, _) = render(bar(SHORT));
        let (long, list) = render(bar(LABELS));
        for (id, label) in IDS.into_iter().zip(LABELS) {
            let node = format!("{id}-label");
            assert_eq!(bounds(&long, &node).height, LINE, "{label} {density:?}");
            assert_eq!(line_limit(&list, label), Some(Some(1)), "{label}");
            assert_eq!(
                long.dom()
                    .get(long.dom().by_id(&node).unwrap())
                    .unwrap()
                    .text_value(),
                Some(label)
            );
        }
        let height = bounds(&long, "tabs").height;
        assert_eq!(height, bounds(&short, "tabs").height, "{density:?}");
        heights.push(height);
    }
    // The icon, the gap, one line and the padding of the cell are 64 dp, so
    // no density makes this bar lower. A label cannot make it higher.
    assert_eq!(heights, [64., 64.]);
}

#[test]
fn a_tab_without_an_icon_has_at_most_two_lines() {
    for kind in [TabBarKind::Primary, TabBarKind::Secondary] {
        let (runtime, list) = render(Bar {
            kind,
            icon: false,
            density: Density::Standard,
            scale: 1.,
            labels: LABELS,
        });
        for (id, label) in IDS.into_iter().zip(LABELS) {
            let height = bounds(&runtime, &format!("{id}-label")).height;
            assert!(height <= 2. * LINE, "{label}: {height}");
            assert_eq!(line_limit(&list, label), Some(Some(2)), "{label}");
        }
        assert_eq!(bounds(&runtime, "keyboard-label").height, 2. * LINE);
        assert_eq!(bounds(&runtime, "about-label").height, LINE);
    }
}

#[test]
fn the_option_that_tabs_use_is_words_only() {
    let wrap = TextWrap::words().max_lines(2);
    assert_eq!(wrap.line_limit(), Some(2));
    assert_eq!(TextWrap::words().line_limit(), None);
}

#[test]
fn fit_labels_does_not_count_a_cut_word_as_a_fit() {
    let mut fonts = TextSystem::default();
    let labels = ["Internationalization", "B", "C", "D"];
    let badged: Vec<_> = items(false, labels)
        .into_iter()
        .map(|item| surface_material::BadgedTabItem {
            item,
            badge: surface_material::BadgeContent::Hidden,
        })
        .collect();
    let fitted = options().fit_labels(&badged, &mut fonts).unwrap();
    assert_eq!(fitted.layout, TabBarLayout::Scrollable);
}

#[test]
fn enlarged_text_wraps_as_before_and_is_never_cut() {
    for icon in [false, true] {
        let (runtime, list) = render(Bar {
            kind: TabBarKind::Primary,
            icon,
            density: Density::Standard,
            scale: 1.01,
            labels: LABELS,
        });
        for label in LABELS {
            assert_eq!(line_limit(&list, label), None, "{label} {icon}");
        }
        assert!(bounds(&runtime, "keyboard-label").height > 1.5 * LINE);
    }
}

#[test]
fn fit_labels_keeps_its_answer_for_enlarged_text() {
    let mut fonts = TextSystem::default();
    let badged: Vec<_> = items(false, ["Internationalization", "B", "C", "D"])
        .into_iter()
        .map(|item| surface_material::BadgedTabItem {
            item,
            badge: surface_material::BadgeContent::Hidden,
        })
        .collect();
    let enlarged = TabBarOptions {
        text_scale: 1.01,
        ..options()
    };
    let fitted = enlarged.fit_labels(&badged, &mut fonts).unwrap();
    assert_eq!(fitted.layout, TabBarLayout::Fixed);
}

fn badged(labels: [&'static str; 4]) -> Vec<surface_material::BadgedTabItem<'static, ()>> {
    items(true, labels)
        .into_iter()
        .map(|item| surface_material::BadgedTabItem {
            item,
            badge: surface_material::BadgeContent::Hidden,
        })
        .collect()
}

/// `fit_labels` reserves the padding that `tab_bar_with_badges` paints, also
/// for a hidden badge: a bar turns scrollable no sooner than it must, and a
/// fixed one paints each label whole.
#[test]
fn a_bar_that_fit_labels_keeps_fixed_cuts_no_label() {
    const NAMES: [&str; 4] = ["Schedules", "Appearance", "Messages", "About"];
    struct Fitted(f32);
    impl Application for Fitted {
        type Message = ();
        fn update(&mut self, (): ()) {}
        fn view(&self) -> View<()> {
            let options = TabBarOptions {
                available_width: self.0,
                ..options()
            };
            Theme::light()
                .tab_bar_with_badges(options, badged(NAMES), &TabBarMotion::default(), |_| ())
                .unwrap()
        }
    }
    let style = surface::TextStyle {
        font_size: 14.,
        line_height: Some(LINE),
        weight: 500,
        letter_spacing: 0.1,
        family: Default::default(),
    };
    let mut fonts = TextSystem::default();
    let natural = NAMES.map(|name| fonts.measure_text(name, &style, None).0);
    let widest = natural.into_iter().fold(0f32, f32::max);
    // Six at each side of a cell with a badge slot, so thirteen are enough.
    for extra in [13., 16., 24.] {
        let available_width = 4. * (widest + extra);
        let fitted = TabBarOptions {
            available_width,
            ..options()
        }
        .fit_labels(&badged(NAMES), &mut fonts)
        .unwrap();
        assert_eq!(fitted.layout, TabBarLayout::Fixed, "{extra}");
        let mut runtime = Runtime::new(Fitted(available_width)).unwrap();
        runtime
            .render_extended(available_width, 200., &mut fonts)
            .unwrap();
        for (id, natural) in IDS.into_iter().zip(natural) {
            let index = runtime.dom().by_id(&format!("{id}-label")).unwrap().index();
            let painted = runtime.computed().unwrap().nodes[index].bounds.width;
            assert!(
                painted + 0.5 >= natural,
                "{extra} {id}: {painted} {natural}"
            );
        }
    }
}
