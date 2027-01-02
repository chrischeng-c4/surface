//! Every text painted by `surface-material` follows `Theme::with_type_families` (issue #674).

use std::sync::LazyLock;
use surface::{
    Color, ExtendedPaintOp, FontFamily, Node, PaintOp, Role, Style, TextMeasurer,
};
use surface_app::{Application, Runtime, View};
use surface_material::{
    shape::LayoutDirection,
    typography::TypeFamilies,
    BannerAction, BannerOptions, BasicDialogConfirmOptions, BasicDialogContent, BasicDialogOptions,
    CardAction, CardContent, CardInteraction, CardKind, CarouselItem, CarouselKind, CarouselLayout,
    CarouselOptions, CarouselOrientation, CarouselState, CheckValue, ChipKind, ChoiceState,
    ColorScheme, CommandMenuEntry, CommandMenuItem, DataTableColumn, DataTableOptions,
    DataTableRow, Density, ExpressiveFabAppearance, ExpressiveFabContent, ExpressiveFabElevation,
    ExpressiveFabOptions, ExpressiveFabSize, ExtendedFabAppearance, ExtendedFabContent,
    ExtendedFabMotion, ExtendedFabOptions, ExtendedFabSize, FabColor, FabSize, ListItem, ListLines,
    ListMode, ListOptions, ListStyle, MaterialCardOptions, MenuAtOptions, OutlinedTextFieldOptions,
    SegmentPosition, SplitButtonAppearance, SplitButtonContent, SplitButtonLeading,
    SplitButtonMotion, SplitButtonOptions, SplitButtonSize, TargetMode, Theme, TooltipOptions,
    VectorIcon,
};

static TEST_FONTS: LazyLock<TypeFamilies> = LazyLock::new(|| {
    TypeFamilies::new(
        FontFamily::Named("TestBrand".into()),
        FontFamily::Named("TestPlain".into()),
    )
});

static OVERRIDE_FONT: LazyLock<FontFamily> = LazyLock::new(|| FontFamily::Named("Special".into()));
static APP_FONT: LazyLock<FontFamily> = LazyLock::new(|| FontFamily::Named("AppOwned".into()));

fn brand() -> FontFamily {
    TEST_FONTS.brand.clone()
}

fn plain() -> FontFamily {
    TEST_FONTS.plain.clone()
}

struct Metrics;

impl TextMeasurer for Metrics {
    fn measure(&mut self, text: &str, size: f32, _: Option<f32>) -> (f32, f32) {
        (text.len() as f32 * size * 0.5, size * 1.5)
    }
}

struct App {
    theme: Theme,
    build: fn(&Theme) -> View<()>,
}

impl Application for App {
    type Message = ();

    fn update(&mut self, _: ()) {}

    fn view(&self) -> View<()> {
        View::new(Node::new(Role::Window, "Test").styled(Style::column()))
            .children([(self.build)(&self.theme)])
    }
}

fn push_paint_op(out: &mut Vec<(String, FontFamily)>, op: &PaintOp) {
    match op {
        PaintOp::Text { text, .. } | PaintOp::EditableText { text, .. } => {
            out.push((text.clone(), FontFamily::Default));
        }
        PaintOp::StyledText { text, style, .. } => {
            out.push((text.clone(), style.family.clone()));
        }
        _ => {}
    }
}

fn painted_text(theme: Theme, build: fn(&Theme) -> View<()>) -> Vec<(String, FontFamily)> {
    let mut runtime = Runtime::new(App { theme, build }).unwrap();
    let frame = runtime.render_extended(640., 900., &mut Metrics).unwrap();
    let mut out = Vec::new();
    for op in frame.ops() {
        match op {
            ExtendedPaintOp::Legacy(legacy) => push_paint_op(&mut out, legacy),
            ExtendedPaintOp::AlignedText(aligned) => push_paint_op(&mut out, aligned.run()),
            ExtendedPaintOp::WrappedText(wrapped) => push_paint_op(&mut out, wrapped.run()),
            ExtendedPaintOp::RichText(rich) => {
                for span in &rich.spans {
                    let family = if span.monospace {
                        FontFamily::Named("monospace".into())
                    } else {
                        rich.style.family.clone()
                    };
                    out.push((span.text.clone(), family));
                }
            }
            _ => {}
        }
    }
    out
}

const PLAIN: ChoiceState = ChoiceState {
    selected: false,
    disabled: false,
};

fn icon() -> VectorIcon {
    VectorIcon::new([[2., 2.], [22., 2.], [12., 22.]]).unwrap()
}

fn themed_components() -> Vec<(&'static str, fn(&Theme) -> View<()>)> {
    vec![
        ("heading", |t| t.heading("c", "Heading")),
        ("text", |t| t.text("c", "Body text")),
        ("status", |t| t.status("c", "Status text")),
        ("text_field", |t| t.text_field("c", "Name", "Value", |_| ())),
        ("button", |t| {
            t.button_with("c", "Go", surface_material::ButtonKind::Filled, false, ())
        }),
        ("fab", |t| {
            t.fab("c", "Add", "+", FabSize::Regular, FabColor::Primary, false, ())
        }),
        ("expressive_fab", |t| {
            t.expressive_fab(
                ExpressiveFabOptions {
                    id: "c",
                    name: "Add",
                    size: ExpressiveFabSize::Regular,
                    appearance: ExpressiveFabAppearance::Primary,
                    elevation: ExpressiveFabElevation::Standard,
                    visible: true,
                    disabled: false,
                    restore_focus_to: None,
                },
                ExpressiveFabContent {
                    icon: icon(),
                    on_press: (),
                },
                &surface_material::ExpressiveFabMotion::default(),
            )
        }),
        ("extended_fab", |t| {
            t.extended_fab(
                ExtendedFabOptions {
                    id: "c",
                    label: "Add",
                    name: None,
                    size: ExtendedFabSize::Small,
                    appearance: ExtendedFabAppearance::Primary,
                    elevation: ExpressiveFabElevation::Standard,
                    direction: LayoutDirection::LeftToRight,
                    available_width: 400.,
                    visible: true,
                    disabled: false,
                    restore_focus_to: None,
                },
                ExtendedFabContent {
                    icon: Some(icon()),
                    on_press: (),
                },
                &ExtendedFabMotion::default(),
            )
        }),
        ("split_button", |t| {
            t.split_button(
                SplitButtonOptions {
                    id: "c",
                    size: SplitButtonSize::Medium,
                    appearance: SplitButtonAppearance::Filled,
                    direction: LayoutDirection::LeftToRight,
                    available_width: 400.,
                    open: false,
                    leading_disabled: false,
                    trailing_disabled: false,
                    restore_focus_to: None,
                },
                SplitButtonContent {
                    leading: SplitButtonLeading::Text("Export"),
                    trailing_label: "Options",
                    on_primary: (),
                    on_toggle: (),
                    menu: None,
                },
                &SplitButtonMotion::default(),
            )
        }),
        ("checkbox", |t| {
            t.checkbox_with("c", "Check", CheckValue::Unchecked, false, ())
        }),
        ("radio", |t| t.radio("c", "Radio", PLAIN, ())),
        ("switch", |t| t.switch("c", "Switch", PLAIN, ())),
        ("segment", |t| {
            t.segment("c", "Day", SegmentPosition::Only, PLAIN, ())
        }),
        ("tab", |t| t.tab("c", "Tab", PLAIN, ())),
        ("chip", |t| {
            t.chip("c", "Chip", ChipKind::Assist, PLAIN, (), None)
        }),
        ("snackbar", |t| {
            t.snackbar("c", "Saved", Some(("Undo", ())), Some(("Close", ())))
        }),
        ("badge", |t| t.badge("c", "3 unread", Some("3"))),
        ("banner", |t| {
            t.banner(
                BannerOptions::new("c", "Update ready").with_title("Notice"),
                [BannerAction::new("ok", "Update", ())],
                None,
            )
        }),
        ("plain_tooltip", |t| {
            t.plain_tooltip(TooltipOptions {
                id: "c",
                text: "More info",
                title: None,
                anchor: surface::Rect::new(100., 100., 40., 40.),
                viewport: surface::Rect::new(0., 0., 640., 480.),
                preferred: surface_material::TooltipSide::Below,
                direction: LayoutDirection::LeftToRight,
                caret: false,
                restore_focus_to: "a",
                measured_size: Some((120., 40.)),
            })
        }),
        ("rich_tooltip", |t| {
            t.rich_tooltip(
                TooltipOptions {
                    id: "c",
                    text: "Detailed help",
                    title: Some("Title"),
                    anchor: surface::Rect::new(100., 100., 40., 40.),
                    viewport: surface::Rect::new(0., 0., 640., 480.),
                    preferred: surface_material::TooltipSide::Below,
                    direction: LayoutDirection::LeftToRight,
                    caret: false,
                    restore_focus_to: "a",
                    measured_size: Some((200., 80.)),
                },
                None,
            )
        }),
        ("data_table", |t| {
            t.data_table(
                DataTableOptions::new("c", "Items"),
                [DataTableColumn::new("name", "Name")],
                [DataTableRow::new("r1", vec!["Alpha"])],
            )
        }),
        ("material_card", |t| {
            t.material_card(
                MaterialCardOptions {
                    id: "c",
                    name: "Card",
                    kind: CardKind::Filled,
                    direction: LayoutDirection::LeftToRight,
                    disabled: false,
                    interaction: CardInteraction::Rest,
                    restore_focus_to: None,
                },
                CardContent {
                    title: Some("Card title"),
                    subtitle: Some("Subtitle"),
                    supporting: Some("Supporting"),
                    media: None,
                    body: None,
                },
                [],
            )
        }),
        ("material_action_card", |t| {
            t.material_action_card(
                MaterialCardOptions {
                    id: "c",
                    name: "Open",
                    kind: CardKind::Filled,
                    direction: LayoutDirection::LeftToRight,
                    disabled: false,
                    interaction: CardInteraction::Rest,
                    restore_focus_to: None,
                },
                CardContent {
                    title: Some("Open"),
                    subtitle: None,
                    supporting: None,
                    media: None,
                    body: None,
                },
                CardAction::Press(()),
            )
        }),
        ("navigation_bar_item", |t| {
            t.navigation_bar_item("c", "Home", "H", PLAIN, ())
        }),
        ("navigation_rail_item", |t| {
            t.navigation_rail_item("c", "Home", "H", PLAIN, ())
        }),
        ("navigation_drawer_item", |t| {
            t.navigation_drawer_item("c", "Home", "H", PLAIN, ())
        }),
        ("navigation_drawer_section_heading", |t| {
            t.navigation_drawer_section_heading("Mail", LayoutDirection::LeftToRight)
        }),
        ("menu_item", |t| t.menu_item("c", "Copy", false, ())),
        ("menu_item_with", |t| {
            t.menu_item_with("c", "Copy", Some("C"), Some("Ctrl+C"), PLAIN, ())
        }),
        ("command_menu", |t| {
            t.command_menu_at(
                MenuAtOptions::new("c", "Commands", (20., 20.)).with_viewport(640., 480.),
                [CommandMenuEntry::Item(CommandMenuItem {
                    id: "i1",
                    label: "Rename",
                    leading_icon: None,
                    trailing_icon: None,
                    disabled: false,
                    on_press: (),
                })],
                (),
            )
        }),
        ("list_standard", |t| {
            t.list(
                ListOptions {
                    id: "c",
                    name: "List",
                    style: ListStyle::Standard,
                    mode: ListMode::Passive,
                    direction: LayoutDirection::LeftToRight,
                },
                [ListItem {
                    id: "r1",
                    headline: "Row",
                    supporting: Some("Support"),
                    overline: Some("Over"),
                    leading: None,
                    trailing: None,
                    lines: ListLines::Three,
                    disabled: false,
                    on_activate: None,
                }],
            )
        }),
        ("basic_dialog", |t| {
            t.basic_dialog(
                BasicDialogOptions {
                    id: "c",
                    label: "Confirm",
                    heading: Some("Delete?"),
                    supporting: Some("This cannot be undone."),
                    icon: None,
                    window_size: (640., 480.),
                    preferred_width: 320.,
                    direction: LayoutDirection::LeftToRight,
                    dismissal: surface_app::ModalDismissal::EscapeOrOutside,
                    alert: false,
                    initial_focus: None,
                    restore_focus_to: None,
                },
                BasicDialogContent {
                    extra: Vec::new(),
                    confirm: ("Delete", ()),
                    cancel: Some(("Cancel", ())),
                    on_dismiss: (),
                },
            )
            .unwrap()
        }),
        ("basic_dialog_with_confirm", |t| {
            t.basic_dialog_with_confirm(
                BasicDialogOptions {
                    id: "c",
                    label: "Confirm",
                    heading: Some("Save?"),
                    supporting: Some("Changes will be written."),
                    icon: None,
                    window_size: (640., 480.),
                    preferred_width: 320.,
                    direction: LayoutDirection::LeftToRight,
                    dismissal: surface_app::ModalDismissal::EscapeOrOutside,
                    alert: false,
                    initial_focus: None,
                    restore_focus_to: None,
                },
                BasicDialogContent {
                    extra: Vec::new(),
                    confirm: ("Save", ()),
                    cancel: Some(("Cancel", ())),
                    on_dismiss: (),
                },
                BasicDialogConfirmOptions::default(),
            )
            .unwrap()
        }),
        ("outlined_text_field_empty", |t| {
            let mut opts = OutlinedTextFieldOptions::new("c", "Label", "");
            opts.placeholder = Some("Hint");
            opts.supporting_text = Some("Helper");
            t.outlined_text_field(opts, |_| ()).unwrap()
        }),
        ("outlined_text_field_value", |t| {
            let mut opts = OutlinedTextFieldOptions::new("c", "Label", "Typed");
            opts.supporting_text = Some("Helper");
            t.outlined_text_field(opts, |_| ()).unwrap()
        }),
        ("carousel", |t| {
            let options = CarouselOptions {
                id: "carousel",
                name: "Projects",
                kind: CarouselKind::MultiBrowse,
                orientation: CarouselOrientation::Horizontal,
                direction: LayoutDirection::LeftToRight,
                viewport: (320., 184.),
                preferred_item_extent: 176.,
                reduced_motion: false,
            };
            let layout = CarouselLayout::new(options, &[1.; 3]);
            let items = (0..3)
                .map(|index| CarouselItem {
                    id: format!("item-{index}"),
                    label: format!("Item {index}"),
                    aspect_ratio: 1.,
                    content: View::new(Node::new(Role::Group, "")),
                    on_activate: (),
                    disabled: false,
                })
                .collect();
            t.carousel(options, &layout, &CarouselState::default(), items, |_| ())
        }),
    ]
}

#[test]
fn theme_remains_copy_and_preserves_type_families() {
    fn assert_copy<T: Copy>() {}
    assert_copy::<Theme>();

    let base = Theme::light().with_type_families(&TEST_FONTS);
    assert_eq!(base.type_families, Some(&*TEST_FONTS));

    let derived = base
        .with_color_scheme(ColorScheme::from_seed(Color::rgb(20, 120, 180), true), true)
        .with_density(Density::Compact)
        .with_target_mode(TargetMode::Pointer)
        .with_coarse_pointer(false)
        .with_motion_scheme(surface_material::motion::MotionScheme::Standard);
    assert_eq!(derived.type_families, Some(&*TEST_FONTS));

    let mut synced = derived;
    synced.sync_derived_colors();
    assert_eq!(synced.type_families, Some(&*TEST_FONTS));
}

#[test]
fn all_components_follow_theme_type_families_and_keep_default_without_call() {
    let themed = Theme::light().with_type_families(&TEST_FONTS);
    let plain_theme = Theme::light();
    let mut failures = Vec::new();
    for (name, build) in themed_components() {
        let with_font = painted_text(themed, build);
        let defaults: Vec<_> = with_font
            .iter()
            .filter(|(text, family)| !text.is_empty() && *family == FontFamily::Default)
            .collect();
        if !defaults.is_empty() {
            failures.push(format!("{name}: default font used by {defaults:?}"));
        }
        let without_font = painted_text(plain_theme, build);
        let non_defaults: Vec<_> = without_font
            .iter()
            .filter(|(_, family)| *family != FontFamily::Default)
            .collect();
        if !non_defaults.is_empty() {
            failures.push(format!("{name}: without call used {non_defaults:?}"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn special_overrides_win_and_placeholder_uses_plain() {
    let themed = Theme::light().with_type_families(&TEST_FONTS);
    let plain_theme = Theme::light();

    // Text field with value font override: value uses Special, placeholder/label/helper use Plain.
    let empty_ops = painted_text(themed, |t| {
        let mut opts = OutlinedTextFieldOptions::new("c", "Label", "");
        opts.placeholder = Some("Hint");
        opts.supporting_text = Some("Helper");
        t.outlined_text_field_with_submit_and_font(opts, &OVERRIDE_FONT, |_| (), || None)
            .unwrap()
    });
    assert!(
        empty_ops.iter().any(|(text, f)| text == "Hint" && *f == plain()),
        "empty placeholder should use Plain: {empty_ops:?}"
    );
    assert!(
        empty_ops.iter().any(|(text, f)| text == "Label" && *f == plain()),
        "label should use Plain: {empty_ops:?}"
    );

    let empty_default_ops = painted_text(plain_theme, |t| {
        let mut opts = OutlinedTextFieldOptions::new("c", "Label", "");
        opts.placeholder = Some("Hint");
        t.outlined_text_field_with_submit_and_font(opts, &OVERRIDE_FONT, |_| (), || None)
            .unwrap()
    });
    assert!(
        empty_default_ops
            .iter()
            .any(|(text, f)| text == "Hint" && *f == FontFamily::Default),
        "without theme font, placeholder should stay Default: {empty_default_ops:?}"
    );

    let filled_ops = painted_text(themed, |t| {
        let mut opts = OutlinedTextFieldOptions::new("c", "Label", "Typed");
        opts.supporting_text = Some("Helper");
        t.outlined_text_field_with_submit_and_font(opts, &OVERRIDE_FONT, |_| (), || None)
            .unwrap()
    });
    assert!(
        filled_ops
            .iter()
            .any(|(text, f)| text == "Typed" && *f == *OVERRIDE_FONT),
        "value override should win: {filled_ops:?}"
    );
    assert!(
        filled_ops
            .iter()
            .any(|(text, f)| text == "Helper" && *f == plain()),
        "helper should use Plain: {filled_ops:?}"
    );

    // Basic dialog supporting font override wins; heading uses Brand, confirm action uses Plain.
    let dialog_ops = painted_text(themed, |t| {
        t.basic_dialog_with_supporting_font(
            BasicDialogOptions {
                id: "c",
                label: "Confirm",
                heading: Some("Title"),
                supporting: Some("Body"),
                icon: None,
                window_size: (640., 480.),
                preferred_width: 320.,
                direction: LayoutDirection::LeftToRight,
                dismissal: surface_app::ModalDismissal::EscapeOrOutside,
                alert: false,
                initial_focus: None,
                restore_focus_to: None,
            },
            BasicDialogContent {
                extra: Vec::new(),
                confirm: ("OK", ()),
                cancel: Some(("Cancel", ())),
                on_dismiss: (),
            },
            &OVERRIDE_FONT,
        )
        .unwrap()
    });
    assert!(
        dialog_ops.iter().any(|(text, f)| text == "Title" && *f == brand()),
        "dialog heading should use Brand: {dialog_ops:?}"
    );
    assert!(
        dialog_ops
            .iter()
            .any(|(text, f)| text == "Body" && *f == *OVERRIDE_FONT),
        "supporting override should win: {dialog_ops:?}"
    );
    assert!(
        dialog_ops.iter().any(|(text, f)| text == "OK" && *f == plain()),
        "dialog action should use Plain: {dialog_ops:?}"
    );

    // List headline override wins for the chosen row only.
    let list_ops = painted_text(themed, |t| {
        t.list_with_headline_fonts(
            ListOptions {
                id: "c",
                name: "List",
                style: ListStyle::Standard,
                mode: ListMode::Passive,
                direction: LayoutDirection::LeftToRight,
            },
            [
                ListItem {
                    id: "r1",
                    headline: "Custom",
                    supporting: Some("Support"),
                    overline: None,
                    leading: None,
                    trailing: None,
                    lines: ListLines::Two,
                    disabled: false,
                    on_activate: None,
                },
                ListItem {
                    id: "r2",
                    headline: "PlainRow",
                    supporting: None,
                    overline: None,
                    leading: None,
                    trailing: None,
                    lines: ListLines::One,
                    disabled: false,
                    on_activate: None,
                },
            ],
            |id| (id == "r1").then(|| OVERRIDE_FONT.clone()),
        )
    });
    assert!(
        list_ops
            .iter()
            .any(|(text, f)| text == "Custom" && *f == *OVERRIDE_FONT),
        "list headline override should win: {list_ops:?}"
    );
    assert!(
        list_ops
            .iter()
            .any(|(text, f)| text == "PlainRow" && *f == plain()),
        "other list row should use Plain: {list_ops:?}"
    );
    assert!(
        list_ops
            .iter()
            .any(|(text, f)| text == "Support" && *f == plain()),
        "list supporting text should use Plain: {list_ops:?}"
    );
}

#[test]
fn app_provided_text_keeps_its_own_style() {
    let themed = Theme::light().with_type_families(&TEST_FONTS);
    let ops = painted_text(themed, |t| {
        t.action_card(
            "c",
            "Open",
            CardKind::Filled,
            false,
            (),
            [View::new(
                Node::new(Role::Text, "CustomApp")
                    .id("app")
                    .text("CustomApp")
                    .styled(Style::default().font_family(APP_FONT.clone())),
            )],
        )
    });
    assert!(
        ops.iter()
            .any(|(text, f)| text == "CustomApp" && *f == *APP_FONT),
        "app-provided text should keep its own family: {ops:?}"
    );
}
