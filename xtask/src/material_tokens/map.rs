//! Which constant of `surface-material-tokens` has the same meaning as which
//! token of Google. A constant that is not here has no counterpart, or has one
//! with another meaning.

use surface_material_tokens::components::{
    app_bar, badge, button, button_group, card, checkbox, chip, date_picker, dialog, divider, fab,
    icon_button, list, menu, nav_bar, nav_drawer, nav_rail, progress, radio, search,
    segmented_button, select, sheet, slider, snackbar, split_button, state, switch, tabs,
    text_field, time_picker, toolbar, tooltip,
};
use surface_material_tokens::{
    motion, shape, CornerRadii, Easing, MotionScheme, MotionSpeed, MotionTrack, TypeRole,
};

use super::parse::Value;

pub struct Row {
    pub family: &'static str,
    /// The constant, as it is written in Rust.
    pub ours: &'static str,
    pub value: Value,
    /// The object without `Tokens`, and the name.
    pub token: &'static str,
}

/// `kind constant => "Object.Name"`, for each row of a family.
macro_rules! rows {
    ($out:ident, $family:literal: $($kind:path, $ours:expr => $token:literal;)*) => {
        $($out.push(Row {
            family: $family,
            ours: stringify!($ours),
            value: $kind($ours),
            token: $token,
        });)*
    };
}

fn role(role: TypeRole) -> Value {
    Value::Type(format!("{role:?}"))
}

fn corners(all: CornerRadii) -> Value {
    if all.is_full() {
        return Value::Full;
    }
    Value::Corners([
        all.top_left,
        all.top_right,
        all.bottom_right,
        all.bottom_left,
    ])
}

/// A radius for the top corners; the others are square.
fn top(radius: f32) -> Value {
    Value::Corners([radius, radius, 0., 0.])
}

/// A radius for the corners at the end side.
fn end(radius: f32) -> Value {
    Value::Corners([0., radius, radius, 0.])
}

fn easing(easing: Easing) -> Value {
    Value::Easing(match easing {
        Easing::Linear => [0., 0., 1., 1.],
        Easing::CubicBezier(a, b, c, d) => [a, b, c, d],
    })
}

pub fn rows() -> Vec<Row> {
    let mut out = Vec::new();
    components(&mut out);
    type_scale(&mut out);
    springs(&mut out);
    out
}

/// The constants of the component modules, shapes and motion.
fn components(out: &mut Vec<Row>) {
    rows! { out, "button":
        Value::number, button::EXTRA_SMALL.min_height => "ButtonXSmall.ContainerHeight";
        Value::number, button::EXTRA_SMALL.side_padding => "ButtonXSmall.LeadingSpace";
        Value::number, button::EXTRA_SMALL.side_padding => "ButtonXSmall.TrailingSpace";
        Value::number, button::EXTRA_SMALL.icon_size => "ButtonXSmall.IconSize";
        Value::number, button::EXTRA_SMALL.gap => "ButtonXSmall.IconLabelSpace";
        Value::corner, button::EXTRA_SMALL.square_corner => "ButtonXSmall.ContainerShapeSquare";
        Value::corner, button::EXTRA_SMALL.pressed_corner => "ButtonXSmall.PressedContainerShape";
        Value::number, button::EXTRA_SMALL.border_width => "ButtonXSmall.OutlinedOutlineWidth";
        role, button::EXTRA_SMALL.type_role => "ButtonXSmall.LabelText";
        Value::number, button::SMALL.min_height => "ButtonSmall.ContainerHeight";
        Value::number, button::SMALL.side_padding => "ButtonSmall.LeadingSpace";
        Value::number, button::SMALL.side_padding => "ButtonSmall.TrailingSpace";
        Value::number, button::SMALL.icon_size => "ButtonSmall.IconSize";
        Value::number, button::SMALL.gap => "ButtonSmall.IconLabelSpace";
        Value::corner, button::SMALL.square_corner => "ButtonSmall.ContainerShapeSquare";
        Value::corner, button::SMALL.pressed_corner => "ButtonSmall.PressedContainerShape";
        Value::number, button::SMALL.border_width => "ButtonSmall.OutlinedOutlineWidth";
        role, button::SMALL.type_role => "ButtonSmall.LabelText";
        Value::number, button::MEDIUM.min_height => "ButtonMedium.ContainerHeight";
        Value::number, button::MEDIUM.side_padding => "ButtonMedium.LeadingSpace";
        Value::number, button::MEDIUM.side_padding => "ButtonMedium.TrailingSpace";
        Value::number, button::MEDIUM.icon_size => "ButtonMedium.IconSize";
        Value::number, button::MEDIUM.gap => "ButtonMedium.IconLabelSpace";
        Value::corner, button::MEDIUM.square_corner => "ButtonMedium.ContainerShapeSquare";
        Value::corner, button::MEDIUM.pressed_corner => "ButtonMedium.PressedContainerShape";
        Value::number, button::MEDIUM.border_width => "ButtonMedium.OutlinedOutlineWidth";
        role, button::MEDIUM.type_role => "ButtonMedium.LabelText";
        Value::number, button::LARGE.min_height => "ButtonLarge.ContainerHeight";
        Value::number, button::LARGE.side_padding => "ButtonLarge.LeadingSpace";
        Value::number, button::LARGE.side_padding => "ButtonLarge.TrailingSpace";
        Value::number, button::LARGE.icon_size => "ButtonLarge.IconSize";
        Value::number, button::LARGE.gap => "ButtonLarge.IconLabelSpace";
        Value::corner, button::LARGE.square_corner => "ButtonLarge.ContainerShapeSquare";
        Value::corner, button::LARGE.pressed_corner => "ButtonLarge.PressedContainerShape";
        Value::number, button::LARGE.border_width => "ButtonLarge.OutlinedOutlineWidth";
        role, button::LARGE.type_role => "ButtonLarge.LabelText";
        Value::number, button::EXTRA_LARGE.min_height => "ButtonXLarge.ContainerHeight";
        Value::number, button::EXTRA_LARGE.side_padding => "ButtonXLarge.LeadingSpace";
        Value::number, button::EXTRA_LARGE.side_padding => "ButtonXLarge.TrailingSpace";
        Value::number, button::EXTRA_LARGE.icon_size => "ButtonXLarge.IconSize";
        Value::number, button::EXTRA_LARGE.gap => "ButtonXLarge.IconLabelSpace";
        Value::corner, button::EXTRA_LARGE.square_corner => "ButtonXLarge.ContainerShapeSquare";
        Value::corner, button::EXTRA_LARGE.pressed_corner => "ButtonXLarge.PressedContainerShape";
        Value::number, button::EXTRA_LARGE.border_width => "ButtonXLarge.OutlinedOutlineWidth";
        role, button::EXTRA_LARGE.type_role => "ButtonXLarge.LabelText";
        Value::number, button::BASELINE_MIN_HEIGHT => "BaselineButton.ContainerHeight";
        Value::number, button::BASELINE_ICON_SIZE => "BaselineButton.IconSize";
        Value::number, button::BASELINE_GAP => "BaselineButton.IconLabelSpace";
        Value::number, button::BASELINE_LABEL_PADDING => "BaselineButton.LeadingSpace";
        Value::number, button::BASELINE_LABEL_PADDING => "BaselineButton.TrailingSpace";
        role, button::BASELINE_TYPE_ROLE => "BaselineButton.LabelText";
        Value::number, button::BASELINE_DISABLED_FILL_OPACITY => "BaselineButton.DisabledContainerOpacity";
        Value::Alpha, button::BASELINE_DISABLED_FILL_ALPHA => "BaselineButton.DisabledContainerOpacity";
        Value::number, button::DISABLED_INK_OPACITY => "BaselineButton.DisabledLabelTextOpacity";
        Value::number, button::EXPRESSIVE_DISABLED_FILL_OPACITY => "FilledButton.DisabledContainerOpacity";
        Value::Alpha, button::EXPRESSIVE_DISABLED_FILL_ALPHA => "FilledButton.DisabledContainerOpacity";
        Value::number, button::DISABLED_INK_OPACITY => "FilledButton.DisabledLabelTextOpacity";
        Value::Alpha, button::DISABLED_INK_ALPHA => "FilledButton.DisabledIconOpacity";
        Value::number, button::EXPRESSIVE_DISABLED_FILL_OPACITY => "FilledTonalButton.DisabledContainerOpacity";
        Value::Alpha, button::EXPRESSIVE_DISABLED_FILL_ALPHA => "FilledTonalButton.DisabledContainerOpacity";
        Value::number, button::DISABLED_INK_OPACITY => "FilledTonalButton.DisabledLabelTextOpacity";
        Value::Alpha, button::DISABLED_INK_ALPHA => "FilledTonalButton.DisabledIconOpacity";
        Value::number, button::EXPRESSIVE_DISABLED_FILL_OPACITY => "ElevatedButton.DisabledContainerOpacity";
        Value::Alpha, button::EXPRESSIVE_DISABLED_FILL_ALPHA => "ElevatedButton.DisabledContainerOpacity";
        Value::number, button::DISABLED_INK_OPACITY => "ElevatedButton.DisabledLabelTextOpacity";
        Value::Alpha, button::DISABLED_INK_ALPHA => "ElevatedButton.DisabledIconOpacity";
        Value::number, button::EXPRESSIVE_DISABLED_FILL_OPACITY => "OutlinedButton.DisabledContainerOpacity";
        Value::Alpha, button::EXPRESSIVE_DISABLED_FILL_ALPHA => "OutlinedButton.DisabledContainerOpacity";
        Value::number, button::DISABLED_INK_OPACITY => "OutlinedButton.DisabledLabelTextOpacity";
        Value::Alpha, button::DISABLED_INK_ALPHA => "OutlinedButton.DisabledIconOpacity";
        Value::number, button::EXPRESSIVE_DISABLED_FILL_OPACITY => "TextButton.DisabledContainerOpacity";
        Value::Alpha, button::EXPRESSIVE_DISABLED_FILL_ALPHA => "TextButton.DisabledContainerOpacity";
        Value::number, button::DISABLED_INK_OPACITY => "TextButton.DisabledLabelTextOpacity";
        Value::Alpha, button::DISABLED_INK_ALPHA => "TextButton.DisabledIconOpacity";
    }
    rows! { out, "icon_button":
        Value::number, icon_button::HEIGHT => "IconButton.ContainerHeight";
        Value::number, icon_button::ICON_SIZE => "IconButton.IconSize";
        Value::corner, icon_button::ROUND_CORNER_RADIUS => "IconButton.ContainerShapeRound";
        Value::number, icon_button::BORDER_WIDTH => "IconButtonSmall.OutlinedOutlineWidth";
        Value::number, icon_button::XS_SIZE => "IconButtonXSmall.ContainerHeight";
        Value::number, icon_button::XS_ICON_SIZE => "IconButtonXSmall.IconSize";
        Value::corner, icon_button::XS_SQUARE_CORNER => "IconButtonXSmall.ContainerShapeSquare";
        Value::corner, icon_button::XS_PRESSED_CORNER => "IconButtonXSmall.PressedContainerShape";
        Value::number, icon_button::SM_SIZE => "IconButtonSmall.ContainerHeight";
        Value::number, icon_button::SM_ICON_SIZE => "IconButtonSmall.IconSize";
        Value::corner, icon_button::SM_SQUARE_CORNER => "IconButtonSmall.ContainerShapeSquare";
        Value::corner, icon_button::SM_PRESSED_CORNER => "IconButtonSmall.PressedContainerShape";
        Value::number, icon_button::MD_SIZE => "IconButtonMedium.ContainerHeight";
        Value::number, icon_button::MD_ICON_SIZE => "IconButtonMedium.IconSize";
        Value::corner, icon_button::MD_SQUARE_CORNER => "IconButtonMedium.ContainerShapeSquare";
        Value::corner, icon_button::MD_PRESSED_CORNER => "IconButtonMedium.PressedContainerShape";
        Value::number, icon_button::LG_SIZE => "IconButtonLarge.ContainerHeight";
        Value::number, icon_button::LG_ICON_SIZE => "IconButtonLarge.IconSize";
        Value::corner, icon_button::LG_SQUARE_CORNER => "IconButtonLarge.ContainerShapeSquare";
        Value::corner, icon_button::LG_PRESSED_CORNER => "IconButtonLarge.PressedContainerShape";
        Value::number, icon_button::XL_SIZE => "IconButtonXLarge.ContainerHeight";
        Value::number, icon_button::XL_ICON_SIZE => "IconButtonXLarge.IconSize";
        Value::corner, icon_button::XL_SQUARE_CORNER => "IconButtonXLarge.ContainerShapeSquare";
        Value::corner, icon_button::XL_PRESSED_CORNER => "IconButtonXLarge.PressedContainerShape";
    }
    rows! { out, "segmented_button":
        Value::number, segmented_button::HEIGHT => "OutlinedSegmentedButton.ContainerHeight";
        Value::number, segmented_button::BORDER_WIDTH => "OutlinedSegmentedButton.OutlineWidth";
        Value::number, segmented_button::ICON_SIZE => "OutlinedSegmentedButton.IconSize";
        Value::corner, segmented_button::OUTER_CORNER_RADIUS => "OutlinedSegmentedButton.Shape";
        role, segmented_button::LABEL_TYPE_ROLE => "OutlinedSegmentedButton.LabelTextFont";
    }
    rows! { out, "button_group":
        Value::number, button_group::HEIGHT => "ConnectedButtonGroupSmall.ContainerHeight";
        Value::number, button_group::HEIGHT => "StandardButtonGroupSmall.ContainerHeight";
        Value::number, button_group::STANDARD_GAP => "StandardButtonGroupSmall.BetweenSpace";
        Value::number, button_group::CONNECTED_GAP => "ConnectedButtonGroupSmall.BetweenSpace";
        Value::corner, button_group::OUTER_CORNER_RADIUS => "ConnectedButtonGroupSmall.ContainerShape";
        Value::corner, button_group::CONNECTED_INNER_CORNER_RADIUS => "ConnectedButtonGroupSmall.InnerCornerCornerSize";
        Value::corner, button_group::PRESSED_CORNER_RADIUS => "ConnectedButtonGroupSmall.PressedInnerCornerCornerSize";
        Value::corner, button_group::SELECTED_CORNER_RADIUS => "ConnectedButtonGroupSmall.SelectedInnerCornerCornerSizePercent";
    }
    rows! { out, "split_button":
        Value::number, split_button::HEIGHT => "SplitButtonSmall.ContainerHeight";
        Value::number, split_button::GAP => "SplitButtonSmall.BetweenSpace";
        Value::number, split_button::LEADING_PADDING_START => "SplitButtonSmall.LeadingButtonLeadingSpace";
        Value::number, split_button::LEADING_PADDING_END => "SplitButtonSmall.LeadingButtonTrailingSpace";
        Value::number, split_button::CHEVRON_SIZE => "SplitButtonSmall.TrailingIconSize";
        Value::corner, split_button::OUTER_CORNER_RADIUS => "SplitButtonSmall.ContainerShape";
        Value::corner, split_button::INNER_CORNER_RADIUS => "SplitButtonSmall.InnerCornerCornerSize";
        Value::corner, split_button::PRESSED_CORNER_RADIUS => "SplitButtonSmall.InnerPressedCornerCornerSize";
    }
    rows! { out, "fab":
        Value::number, fab::HEIGHT => "FabBaseline.ContainerHeight";
        Value::number, fab::WIDTH => "FabBaseline.ContainerWidth";
        Value::number, fab::ICON_SIZE => "FabBaseline.IconSize";
        Value::corner, fab::CORNER_RADIUS => "FabBaseline.ContainerShape";
        Value::number, fab::SMALL_SIZE => "FabSmall.ContainerHeight";
        Value::number, fab::SMALL_SIZE => "FabSmall.ContainerWidth";
        Value::number, fab::SMALL_ICON_SIZE => "FabSmall.IconSize";
        Value::corner, fab::SMALL_CORNER_RADIUS => "FabSmall.ContainerShape";
        Value::number, fab::MEDIUM_SIZE => "FabMedium.ContainerHeight";
        Value::number, fab::MEDIUM_SIZE => "FabMedium.ContainerWidth";
        Value::number, fab::MEDIUM_ICON_SIZE => "FabMedium.IconSize";
        Value::corner, fab::MEDIUM_CORNER_RADIUS => "FabMedium.ContainerShape";
        Value::number, fab::LARGE_SIZE => "FabLarge.ContainerHeight";
        Value::number, fab::LARGE_SIZE => "FabLarge.ContainerWidth";
        Value::number, fab::LARGE_ICON_SIZE => "FabLarge.IconSize";
        Value::corner, fab::LARGE_CORNER_RADIUS => "FabLarge.ContainerShape";
        Value::number, fab::EXTENDED_PADDING_INLINE => "ExtendedFabSmall.LeadingSpace";
        Value::number, fab::EXTENDED_PADDING_INLINE => "ExtendedFabSmall.TrailingSpace";
        Value::number, fab::EXTENDED_GAP => "ExtendedFabSmall.IconLabelSpace";
        role, fab::EXTENDED_TYPE_ROLE => "ExtendedFabSmall.LabelText";
        Value::number, fab::EXTENDED_MEDIUM_PADDING_INLINE => "ExtendedFabMedium.LeadingSpace";
        Value::number, fab::EXTENDED_MEDIUM_PADDING_INLINE => "ExtendedFabMedium.TrailingSpace";
        Value::number, fab::EXTENDED_MEDIUM_GAP => "ExtendedFabMedium.IconLabelSpace";
        role, fab::EXTENDED_MEDIUM_TYPE_ROLE => "ExtendedFabMedium.LabelText";
        Value::number, fab::EXTENDED_LARGE_PADDING_INLINE => "ExtendedFabLarge.LeadingSpace";
        Value::number, fab::EXTENDED_LARGE_PADDING_INLINE => "ExtendedFabLarge.TrailingSpace";
        Value::number, fab::EXTENDED_LARGE_GAP => "ExtendedFabLarge.IconLabelSpace";
        role, fab::EXTENDED_LARGE_TYPE_ROLE => "ExtendedFabLarge.LabelText";
        Value::number, fab::EXTENDED_HEIGHT => "ExtendedFabSmall.ContainerHeight";
        Value::number, fab::EXTENDED_ICON_SIZE => "ExtendedFabSmall.IconSize";
        Value::corner, fab::EXTENDED_CORNER_RADIUS => "ExtendedFabSmall.ContainerShape";
        Value::number, fab::MEDIUM_SIZE => "ExtendedFabMedium.ContainerHeight";
        Value::number, fab::MEDIUM_ICON_SIZE => "ExtendedFabMedium.IconSize";
        Value::corner, fab::MEDIUM_CORNER_RADIUS => "ExtendedFabMedium.ContainerShape";
        Value::number, fab::LARGE_SIZE => "ExtendedFabLarge.ContainerHeight";
        Value::number, fab::LARGE_ICON_SIZE => "ExtendedFabLarge.IconSize";
        Value::corner, fab::LARGE_CORNER_RADIUS => "ExtendedFabLarge.ContainerShape";
        Value::number, fab::MENU_ITEM_HEIGHT => "FabMenuBaseline.ItemContainerHeight";
        Value::number, fab::MENU_ITEM_PADDING_INLINE => "FabMenuBaseline.ItemLeadingSpace";
        Value::number, fab::MENU_ITEM_PADDING_INLINE => "FabMenuBaseline.ItemTrailingSpace";
        Value::number, fab::MENU_ITEM_GAP => "FabMenuBaseline.ItemIconLabelSpace";
        Value::number, fab::MENU_STACK_GAP => "FabMenuBaseline.ItemBetweenSpace";
        Value::corner, fab::MENU_ITEM_CORNER_RADIUS => "FabMenuBaseline.ItemContainerShape";
        Value::number, fab::MENU_ICON_SIZE => "FabMenuBaseline.ItemIconSize";
    }
    rows! { out, "badge":
        Value::number, badge::DOT_SIZE => "Badge.Size";
        Value::number, badge::LABEL_HEIGHT => "Badge.LargeSize";
        Value::number, badge::LABEL_MIN_WIDTH => "Badge.LargeSize";
        Value::corner, badge::CORNER_RADIUS => "Badge.Shape";
        Value::corner, badge::CORNER_RADIUS => "Badge.LargeShape";
        role, badge::LABEL_TYPE_ROLE => "Badge.LargeLabelTextFont";
    }
    rows! { out, "snackbar":
        Value::number, snackbar::SINGLE_LINE_HEIGHT => "Snackbar.ContainerHeight";
        Value::number, snackbar::TWO_LINE_HEIGHT => "Snackbar.LargeContainerHeight";
        Value::corner, snackbar::CORNER_RADIUS => "Snackbar.ContainerShape";
        Value::number, snackbar::CLOSE_ICON_SIZE => "Snackbar.IconSize";
        role, snackbar::MESSAGE_TYPE_ROLE => "Snackbar.SupportingTextFont";
        role, snackbar::ACTION_TYPE_ROLE => "Snackbar.ActionLabelTextFont";
    }
    rows! { out, "progress":
        Value::number, progress::LINEAR_TRACK_HEIGHT => "LinearProgressIndicator.Height";
        Value::number, progress::LINEAR_TRACK_HEIGHT => "LinearProgressIndicator.TrackThickness";
        Value::number, progress::LINEAR_TRACK_HEIGHT => "LinearProgressIndicator.ActiveThickness";
        Value::number, progress::LINEAR_STOP_INDICATOR_SIZE => "LinearProgressIndicator.StopSize";
        Value::number, progress::LINEAR_GAP => "LinearProgressIndicator.TrackActiveSpace";
        Value::corner, progress::LINEAR_CORNER_RADIUS => "ProgressIndicator.ActiveShape";
        Value::corner, progress::LINEAR_CORNER_RADIUS => "ProgressIndicator.TrackShape";
        Value::number, progress::CIRCULAR_SIZE => "CircularProgressIndicator.Size";
        Value::number, progress::CIRCULAR_STROKE_WIDTH => "CircularProgressIndicator.ActiveThickness";
        Value::number, progress::CIRCULAR_STROKE_WIDTH => "CircularProgressIndicator.TrackThickness";
        Value::number, progress::LOADING_SIZE => "LoadingIndicator.ContainerHeight";
        Value::number, progress::LOADING_CONTAINED_SIZE => "LoadingIndicator.ContainerWidth";
        Value::number, progress::LOADING_SHAPE_SIZE => "LoadingIndicator.ActiveSize";
    }
    rows! { out, "card":
        Value::corner, card::CORNER_RADIUS => "OutlinedCard.ContainerShape";
        Value::corner, card::CORNER_RADIUS => "FilledCard.ContainerShape";
        Value::corner, card::CORNER_RADIUS => "ElevatedCard.ContainerShape";
        Value::number, card::BORDER_WIDTH => "OutlinedCard.OutlineWidth";
        Value::number, card::DISABLED_OUTLINE_OPACITY => "OutlinedCard.DisabledOutlineOpacity";
    }
    rows! { out, "menu":
        Value::corner, menu::CORNER_RADIUS => "Menu.ContainerShape";
        Value::corner, menu::EXPRESSIVE_CORNER_RADIUS => "SegmentedMenu.ContainerShape";
        Value::number, menu::ITEM_HEIGHT => "SegmentedMenu.Item";
        Value::number, menu::ICON_SIZE => "SegmentedMenu.ItemLeadingIconSize";
        Value::number, menu::ICON_SIZE => "SegmentedMenu.ItemTrailingIconSize";
        Value::number, menu::ITEM_PADDING_INLINE => "SegmentedMenu.ItemLeadingSpace";
        Value::number, menu::ITEM_PADDING_INLINE => "SegmentedMenu.ItemTrailingSpace";
        role, menu::LABEL_TYPE_ROLE => "SegmentedMenu.ItemLabelTextFont";
        role, menu::SHORTCUT_TYPE_ROLE => "SegmentedMenu.ItemTrailingSupportingTextFont";
    }
    rows! { out, "search":
        Value::number, search::BAR_HEIGHT => "SearchBar.ContainerHeight";
        Value::corner, search::BAR_CORNER_RADIUS => "SearchBar.ContainerShape";
        Value::corner, search::VIEW_CORNER_RADIUS => "SearchView.DockedContainerShape";
        Value::number, search::PADDING_INLINE => "SearchBar.LeadingSpace";
        Value::number, search::PADDING_INLINE => "SearchBar.TrailingSpace";
        Value::number, search::GAP => "SearchBar.LeadingLeadingIconIconLabelSpace";
        Value::number, search::ICON_SIZE => "SearchBar.IconSize";
        role, search::INPUT_TYPE_ROLE => "SearchBar.InputTextFont";
    }
    rows! { out, "dialog":
        Value::corner, dialog::CORNER_RADIUS => "Dialog.ContainerShape";
        Value::number, dialog::ICON_SIZE => "Dialog.IconSize";
        role, dialog::TITLE_TYPE_ROLE => "Dialog.HeadlineFont";
        role, dialog::BODY_TYPE_ROLE => "Dialog.SupportingTextFont";
    }
    rows! { out, "sheet":
        top, sheet::BOTTOM_CORNER_RADIUS => "SheetBottom.DockedContainerShape";
        Value::number, sheet::DRAG_HANDLE_WIDTH => "SheetBottom.DockedDragHandleWidth";
        Value::number, sheet::DRAG_HANDLE_HEIGHT => "SheetBottom.DockedDragHandleHeight";
    }
    rows! { out, "divider":
        Value::number, divider::THICKNESS => "Divider.Thickness";
        Value::number, divider::INSET => "List.DividerLeadingSpace";
    }
    rows! { out, "list":
        Value::number, list::ONE_LINE_HEIGHT => "List.ItemOneLineContainerHeight";
        Value::number, list::TWO_LINE_HEIGHT => "List.ItemTwoLineContainerHeight";
        Value::number, list::THREE_LINE_HEIGHT => "List.ItemThreeLineContainerHeight";
        Value::number, list::PADDING_INLINE => "List.ItemLeadingSpace";
        Value::number, list::PADDING_INLINE => "List.ItemTrailingSpace";
        Value::number, list::PADDING_BLOCK => "List.ItemTopSpace";
        Value::number, list::PADDING_BLOCK => "List.ItemBottomSpace";
        Value::number, list::GAP => "List.ItemBetweenSpace";
        Value::number, list::LEADING_ICON_SIZE => "List.ItemLeadingIconSize";
        Value::number, list::LEADING_ICON_SIZE => "List.ItemLeadingIconExpressiveSize";
        Value::number, list::AVATAR_SIZE => "List.ItemLeadingAvatarSize";
        Value::number, list::THUMBNAIL_SIZE => "List.ItemLeadingImageWidth";
        Value::number, list::THUMBNAIL_SIZE => "List.ItemLeadingImageHeight";
        Value::corner, list::EXPRESSIVE_SELECTED_CORNER_RADIUS => "List.ItemSelectedContainerExpressiveShape";
        role, list::HEADLINE_TYPE_ROLE => "List.ItemLabelTextFont";
        role, list::SUPPORTING_TYPE_ROLE => "List.ItemSupportingTextFont";
        role, list::TRAILING_TYPE_ROLE => "List.ItemTrailingSupportingTextFont";
    }
    rows! { out, "tooltip":
        Value::number, tooltip::PLAIN_MIN_HEIGHT => "PlainTooltip.MinHeight";
        Value::number, tooltip::PLAIN_PADDING_INLINE => "PlainTooltip.PaddingHorizontal";
        Value::number, tooltip::PLAIN_PADDING_BLOCK => "PlainTooltip.PaddingVertical";
        Value::corner, tooltip::PLAIN_CORNER_RADIUS => "PlainTooltip.ContainerShape";
        Value::number, tooltip::MIN_WIDTH => "PlainTooltip.MinWidth";
        Value::number, tooltip::MAX_WIDTH => "PlainTooltip.MaxWidth";
        Value::number, tooltip::ANCHOR_GAP => "PlainTooltip.GapTrigger";
        role, tooltip::PLAIN_TYPE_ROLE => "PlainTooltip.SupportingTextType";
        Value::corner, tooltip::RICH_CORNER_RADIUS => "RichTooltip.ContainerShape";
        role, tooltip::RICH_SUBHEAD_TYPE_ROLE => "RichTooltip.SubheadFont";
        role, tooltip::RICH_BODY_TYPE_ROLE => "RichTooltip.SupportingTextFont";
    }
    rows! { out, "text_field":
        Value::corner, text_field::CORNER_RADIUS => "OutlinedTextField.ContainerShape";
        top, text_field::CORNER_RADIUS => "FilledTextField.ContainerShape";
        Value::number, text_field::ICON_SIZE => "OutlinedTextField.LeadingIconSize";
        Value::number, text_field::ICON_SIZE => "OutlinedTextField.TrailingIconSize";
        Value::number, text_field::BORDER_WIDTH_REST => "OutlinedTextField.OutlineWidth";
        Value::number, text_field::BORDER_WIDTH_FOCUSED => "OutlinedTextField.FocusOutlineWidth";
        Value::number, text_field::BORDER_WIDTH_FOCUSED => "FilledTextField.FocusActiveIndicatorHeight";
        role, text_field::VALUE_TYPE_ROLE => "OutlinedTextField.InputFont";
        role, text_field::SUPPORTING_TYPE_ROLE => "OutlinedTextField.SupportingFont";
        Value::number, text_field::FILLED_DISABLED_CONTAINER_OPACITY => "FilledTextField.DisabledContainerOpacity";
        Value::Alpha, text_field::FILLED_DISABLED_CONTAINER_ALPHA => "FilledTextField.DisabledContainerOpacity";
        Value::Alpha, text_field::OUTLINED_DISABLED_BORDER_ALPHA => "OutlinedTextField.DisabledOutlineOpacity";
        Value::Alpha, text_field::FILLED_DISABLED_INDICATOR_ALPHA => "FilledTextField.DisabledActiveIndicatorOpacity";
        Value::Alpha, text_field::DISABLED_TEXT_ALPHA => "OutlinedTextField.DisabledInputOpacity";
    }
    rows! { out, "checkbox":
        Value::number, checkbox::BOX_SIZE => "Checkbox.ContainerSize";
        Value::corner, checkbox::BOX_CORNER_RADIUS => "Checkbox.ContainerShape";
        Value::number, checkbox::OUTLINE_WIDTH => "Checkbox.UnselectedOutlineWidth";
        Value::number, checkbox::STATE_LAYER_SIZE => "Checkbox.StateLayerSize";
    }
    rows! { out, "radio":
        Value::number, radio::RING_SIZE => "RadioButton.IconSize";
        Value::number, radio::STATE_LAYER_SIZE => "RadioButton.StateLayerSize";
    }
    rows! { out, "switch":
        Value::number, switch::TRACK_WIDTH => "Switch.TrackWidth";
        Value::number, switch::TRACK_HEIGHT => "Switch.TrackHeight";
        Value::number, switch::TRACK_OUTLINE_WIDTH => "Switch.TrackOutlineWidth";
        Value::corner, switch::TRACK_CORNER_RADIUS => "Switch.TrackShape";
        Value::number, switch::THUMB_OFF_DIAMETER => "Switch.UnselectedHandleWidth";
        Value::number, switch::THUMB_ON_DIAMETER => "Switch.SelectedHandleWidth";
        Value::number, switch::THUMB_PRESSED_DIAMETER => "Switch.PressedHandleWidth";
        Value::number, switch::ICON_SIZE => "Switch.SelectedIconSize";
        Value::number, switch::ICON_SIZE => "Switch.UnselectedIconSize";
        Value::number, switch::STATE_LAYER_SIZE => "Switch.StateLayerSize";
    }
    rows! { out, "select":
        Value::corner, select::CORNER_RADIUS => "OutlinedAutocomplete.ContainerShape";
        Value::number, select::ICON_SIZE => "OutlinedAutocomplete.TrailingIconSize";
        Value::number, select::BORDER_WIDTH_REST => "OutlinedAutocomplete.OutlineWidth";
        Value::number, select::BORDER_WIDTH_FOCUSED => "OutlinedAutocomplete.FocusOutlineWidth";
        role, select::VALUE_TYPE_ROLE => "OutlinedAutocomplete.InputTextFont";
    }
    rows! { out, "slider":
        Value::number, slider::HEIGHT => "Slider.HandleHeight";
        Value::number, slider::HANDLE_HEIGHT => "Slider.HandleHeight";
        Value::number, slider::TRACK_HEIGHT => "Slider.ActiveTrackHeight";
        Value::number, slider::TRACK_HEIGHT => "Slider.InactiveTrackHeight";
        Value::number, slider::HANDLE_WIDTH => "Slider.HandleWidth";
        Value::number, slider::HANDLE_PRESSED_WIDTH => "Slider.PressedHandleWidth";
        Value::number, slider::HANDLE_GAP => "Slider.ActiveHandleLeadingSpace";
        Value::number, slider::STOP_INDICATOR_SIZE => "Slider.StopIndicatorSize";
        role, slider::VALUE_TYPE_ROLE => "Slider.ValueIndicatorLabelLabelTextFont";
    }
    rows! { out, "chip":
        Value::number, chip::HEIGHT => "AssistChip.ContainerHeight";
        Value::corner, chip::CORNER_RADIUS => "AssistChip.ContainerShape";
        Value::number, chip::BORDER_WIDTH => "AssistChip.FlatOutlineWidth";
        Value::number, chip::ICON_SIZE => "AssistChip.IconSize";
        role, chip::LABEL_TYPE_ROLE => "AssistChip.LabelTextFont";
        Value::number, chip::HEIGHT => "SuggestionChip.ContainerHeight";
        Value::corner, chip::CORNER_RADIUS => "SuggestionChip.ContainerShape";
        Value::number, chip::BORDER_WIDTH => "SuggestionChip.FlatOutlineWidth";
        Value::number, chip::ICON_SIZE => "SuggestionChip.LeadingIconSize";
        role, chip::LABEL_TYPE_ROLE => "SuggestionChip.LabelTextFont";
        Value::number, chip::HEIGHT => "FilterChip.ContainerHeight";
        Value::corner, chip::CORNER_RADIUS => "FilterChip.ContainerShape";
        Value::number, chip::BORDER_WIDTH => "FilterChip.FlatUnselectedOutlineWidth";
        Value::number, chip::ICON_SIZE => "FilterChip.IconSize";
        role, chip::LABEL_TYPE_ROLE => "FilterChip.LabelTextFont";
        Value::number, chip::HEIGHT => "InputChip.ContainerHeight";
        Value::corner, chip::CORNER_RADIUS => "InputChip.ContainerShape";
        Value::number, chip::BORDER_WIDTH => "InputChip.UnselectedOutlineWidth";
        Value::number, chip::ICON_SIZE => "InputChip.LeadingIconSize";
        role, chip::LABEL_TYPE_ROLE => "InputChip.LabelTextFont";
        Value::number, chip::AVATAR_SIZE => "InputChip.AvatarSize";
        Value::number, chip::EXPRESSIVE_GAP => "Chips.GapHorizontal";
        Value::number, chip::HEIGHT => "Chips.Height";
        Value::corner, chip::CORNER_RADIUS => "Chips.UnselectedShape";
        Value::number, chip::PADDING_INLINE => "Chips.PaddingTrailing";
        Value::number, chip::PADDING_INLINE_WITH_ICON => "Chips.PaddingLeadingWithLeadingIcon";
        Value::number, chip::PADDING_INLINE => "Chips.FilterPaddingLeading";
        Value::number, chip::PADDING_INLINE => "Chips.FilterPaddingTrailing";
        Value::number, chip::PADDING_INLINE => "Chips.InputPaddingLeading";
        Value::number, chip::PADDING_INLINE => "Chips.InputPaddingTrailing";
    }
    rows! { out, "app_bar":
        Value::number, app_bar::SMALL_HEIGHT => "AppBarSmall.ContainerHeight";
        Value::number, app_bar::MEDIUM_HEIGHT => "AppBarMedium.ContainerHeight";
        Value::number, app_bar::LARGE_HEIGHT => "AppBarLarge.ContainerHeight";
        Value::number, app_bar::PADDING_INLINE => "AppBar.LeadingSpace";
        Value::number, app_bar::PADDING_INLINE => "AppBar.TrailingSpace";
        Value::number, app_bar::ICON_SIZE => "AppBar.IconSize";
        Value::number, app_bar::ACTION_GAP => "AppBar.IconButtonSpace";
        role, app_bar::SMALL_TITLE_TYPE_ROLE => "AppBarSmall.TitleFont";
        role, app_bar::MEDIUM_TITLE_TYPE_ROLE => "AppBarMedium.TitleFont";
        role, app_bar::LARGE_TITLE_TYPE_ROLE => "AppBarLarge.TitleFont";
        role, app_bar::MEDIUM_TITLE_TYPE_ROLE => "AppBarMediumFlexible.TitleFont";
        Value::number, app_bar::LARGE_HEIGHT => "AppBarLargeFlexible.ContainerHeight";
        role, app_bar::LARGE_TITLE_TYPE_ROLE => "AppBarLargeFlexible.TitleFont";
    }
    rows! { out, "nav_bar":
        Value::number, nav_bar::HEIGHT => "NavigationBar.TallContainerHeight";
        Value::number, nav_bar::HORIZONTAL_HEIGHT => "NavigationBar.ContainerHeight";
        Value::number, nav_bar::INDICATOR_WIDTH => "NavigationBarVerticalItem.ActiveIndicatorWidth";
        Value::number, nav_bar::INDICATOR_HEIGHT => "NavigationBarVerticalItem.ActiveIndicatorHeight";
        Value::corner, nav_bar::INDICATOR_CORNER_RADIUS => "NavigationBar.ItemActiveIndicatorShape";
        Value::number, nav_bar::ICON_SIZE => "NavigationBar.ItemIconSize";
        Value::number, nav_bar::ITEM_GAP => "NavigationBarVerticalItem.ActiveIndicatorIconLabelSpace";
        role, nav_bar::LABEL_TYPE_ROLE => "NavigationBarVerticalItem.LabelTextFont";
    }
    rows! { out, "nav_rail":
        Value::number, nav_rail::COLLAPSED_WIDTH => "NavigationRailCollapsed.NarrowContainerWidth";
        Value::number, nav_rail::COLLAPSED_WIDTH => "NavigationRailCollapsed.ContainerWidth";
        Value::number, nav_rail::EXPANDED_MIN_WIDTH => "NavigationRailExpanded.ContainerWidthMinimum";
        Value::number, nav_rail::EXPANDED_MAX_WIDTH => "NavigationRailExpanded.ContainerWidthMaximum";
        Value::number, nav_rail::ITEM_HEIGHT => "NavigationRailBaselineItem.ShortContainerHeight";
        Value::number, nav_rail::ITEM_GAP => "NavigationRailCollapsed.ItemVerticalSpace";
        Value::number, nav_rail::INDICATOR_WIDTH => "NavigationRailVerticalItem.ActiveIndicatorWidth";
        Value::number, nav_rail::INDICATOR_HEIGHT => "NavigationRailVerticalItem.ActiveIndicatorHeight";
        Value::corner, nav_rail::INDICATOR_CORNER_RADIUS => "NavigationRailBaselineItem.ActiveIndicatorShape";
        Value::number, nav_rail::ICON_SIZE => "NavigationRailBaselineItem.IconSize";
        role, nav_rail::LABEL_TYPE_ROLE => "NavigationRailVerticalItem.LabelTextFont";
    }
    rows! { out, "nav_drawer":
        Value::number, nav_drawer::WIDTH => "NavigationDrawer.ContainerWidth";
        end, nav_drawer::CORNER_RADIUS => "NavigationDrawer.ContainerShape";
        Value::number, nav_drawer::ITEM_HEIGHT => "NavigationDrawer.ActiveIndicatorHeight";
        Value::corner, nav_drawer::ITEM_CORNER_RADIUS => "NavigationDrawer.ActiveIndicatorShape";
        Value::number, nav_drawer::ICON_SIZE => "NavigationDrawer.IconSize";
        role, nav_drawer::LABEL_TYPE_ROLE => "NavigationDrawer.LabelTextFont";
    }
    rows! { out, "tabs":
        Value::number, tabs::HEIGHT => "PrimaryNavigationTab.ContainerHeight";
        Value::number, tabs::HEIGHT => "SecondaryNavigationTab.ContainerHeight";
        Value::number, tabs::ICON_LABEL_HEIGHT => "PrimaryNavigationTab.LargeContainerHeight";
        Value::number, tabs::ICON_SIZE => "PrimaryNavigationTab.IconSize";
        Value::number, tabs::ICON_SIZE => "SecondaryNavigationTab.IconSize";
        Value::number, tabs::PRIMARY_INDICATOR_HEIGHT => "PrimaryNavigationTab.ActiveIndicatorHeight";
        Value::corner, tabs::PRIMARY_INDICATOR_CORNER_RADIUS => "PrimaryNavigationTab.ActiveIndicatorShape";
        Value::number, tabs::SECONDARY_INDICATOR_HEIGHT => "SecondaryNavigationTab.ActiveIndicatorHeight";
        role, tabs::LABEL_TYPE_ROLE => "PrimaryNavigationTab.LabelTextFont";
        role, tabs::LABEL_TYPE_ROLE => "SecondaryNavigationTab.LabelTextFont";
    }
    rows! { out, "toolbar":
        Value::number, toolbar::DOCKED_HEIGHT => "DockedToolbar.ContainerHeight";
        Value::number, toolbar::DOCKED_PADDING_INLINE => "DockedToolbar.ContainerLeadingSpace";
        Value::number, toolbar::DOCKED_PADDING_INLINE => "DockedToolbar.ContainerTrailingSpace";
        Value::number, toolbar::FLOATING_HEIGHT => "FloatingToolbar.HorizontalContainerHeight";
        Value::number, toolbar::FLOATING_HEIGHT => "FloatingToolbar.VerticalContainerWidth";
        Value::corner, toolbar::FLOATING_CORNER_RADIUS => "FloatingToolbar.ContainerShape";
        Value::number, toolbar::FLOATING_PADDING => "FloatingToolbar.ContainerLeadingSpace";
        Value::number, toolbar::FLOATING_PADDING => "FloatingToolbar.ContainerTrailingSpace";
        Value::number, toolbar::ACTION_GAP => "FloatingToolbar.ContainerBetweenSpace";
        Value::number, toolbar::FAB_GAP => "FloatingToolbarFab.BetweenSpace";
    }
    rows! { out, "date_picker":
        Value::number, date_picker::DAY_CELL_SIZE => "DatePickerModal.DateContainerHeight";
        Value::number, date_picker::DAY_CELL_SIZE => "DatePickerModal.DateContainerWidth";
        Value::corner, date_picker::DAY_CELL_CORNER_RADIUS => "DatePickerModal.DateContainerShape";
        Value::number, date_picker::MODAL_WIDTH => "DatePickerModal.ContainerWidth";
        Value::corner, date_picker::CORNER_RADIUS => "DatePickerModal.ContainerShape";
        Value::number, date_picker::HEADER_HEIGHT => "DatePickerModal.HeaderContainerHeight";
        role, date_picker::DAY_TYPE_ROLE => "DatePickerModal.DateLabelTextFont";
        role, date_picker::WEEKDAY_TYPE_ROLE => "DatePickerModal.WeekdaysLabelTextFont";
        role, date_picker::HEADLINE_TYPE_ROLE => "DatePickerModal.HeaderHeadlineFont";
    }
    rows! { out, "time_picker":
        Value::number, time_picker::FIELD_HEIGHT => "TimeInput.TimeFieldContainerHeight";
        Value::number, time_picker::FIELD_HEIGHT => "TimePicker.TimeSelectorContainerHeight";
        Value::number, time_picker::INPUT_WIDTH => "TimeInput.TimeFieldContainerWidth";
        Value::number, time_picker::INPUT_WIDTH => "TimePicker.TimeSelectorContainerWidth";
        Value::corner, time_picker::INPUT_CORNER_RADIUS => "TimeInput.TimeFieldContainerShape";
        Value::corner, time_picker::INPUT_CORNER_RADIUS => "TimePicker.TimeSelectorContainerShape";
        Value::number, time_picker::DIAL_DIAMETER => "TimePicker.ClockDialContainerSize";
        Value::number, time_picker::DIAL_SELECTOR_SIZE => "TimePicker.ClockDialSelectorHandleContainerSize";
        Value::number, time_picker::DIAL_CENTER_DOT_SIZE => "TimePicker.ClockDialSelectorCenterContainerSize";
        Value::number, time_picker::DIAL_HAND_WIDTH => "TimePicker.ClockDialSelectorTrackContainerWidth";
        Value::number, time_picker::PERIOD_SELECTOR_HEIGHT => "TimePicker.PeriodSelectorVerticalContainerHeight";
        Value::number, time_picker::PERIOD_SELECTOR_HEIGHT => "TimeInput.PeriodSelectorContainerHeight";
        Value::number, time_picker::PERIOD_SELECTOR_WIDTH => "TimePicker.PeriodSelectorVerticalContainerWidth";
        Value::number, time_picker::PERIOD_SELECTOR_WIDTH => "TimeInput.PeriodSelectorContainerWidth";
        Value::corner, time_picker::PERIOD_CORNER_RADIUS => "TimePicker.PeriodSelectorContainerShape";
        Value::corner, time_picker::PERIOD_CORNER_RADIUS => "TimeInput.PeriodSelectorContainerShape";
        Value::corner, time_picker::CORNER_RADIUS => "TimePicker.ContainerShape";
        role, time_picker::DISPLAY_TYPE_ROLE => "TimeInput.TimeFieldLabelTextFont";
        role, time_picker::DISPLAY_TYPE_ROLE => "TimePicker.TimeSelectorLabelTextFont";
        role, time_picker::LABEL_TYPE_ROLE => "TimeInput.TimeFieldSupportingTextFont";
    }
    rows! { out, "state":
        Value::number, state::HOVER_OPACITY => "StateLayer.HoverOpacity";
        Value::Alpha, state::HOVER_ALPHA => "StateLayer.HoverOpacity";
        Value::number, state::FOCUS_OPACITY => "StateLayer.FocusOpacity";
        Value::Alpha, state::FOCUS_ALPHA => "StateLayer.FocusOpacity";
        Value::number, state::PRESSED_OPACITY => "StateLayer.PressedOpacity";
        Value::Alpha, state::PRESSED_ALPHA => "StateLayer.PressedOpacity";
        Value::number, state::DRAGGED_OPACITY => "StateLayer.DraggedOpacity";
        Value::Alpha, state::DRAGGED_ALPHA => "StateLayer.DraggedOpacity";
        Value::number, state::DISABLED_CONTENT_OPACITY => "StateLayer.DisabledOpacity";
        Value::Alpha, state::DISABLED_CONTENT_ALPHA => "StateLayer.DisabledOpacity";
    }
    rows! { out, "shape":
        corners, shape::NONE => "Shape.CornerNone";
        corners, shape::EXTRA_SMALL => "Shape.CornerExtraSmall";
        corners, shape::EXTRA_SMALL_TOP => "Shape.CornerExtraSmallTop";
        corners, shape::SMALL => "Shape.CornerSmall";
        corners, shape::MEDIUM => "Shape.CornerMedium";
        corners, shape::LARGE => "Shape.CornerLarge";
        corners, shape::LARGE_TOP => "Shape.CornerLargeTop";
        corners, shape::LARGE_START => "Shape.CornerLargeStart";
        corners, shape::LARGE_END => "Shape.CornerLargeEnd";
        corners, shape::LARGE_INCREASED => "Shape.CornerLargeIncreased";
        corners, shape::EXTRA_LARGE => "Shape.CornerExtraLarge";
        corners, shape::EXTRA_LARGE_TOP => "Shape.CornerExtraLargeTop";
        corners, shape::EXTRA_LARGE_INCREASED => "Shape.CornerExtraLargeIncreased";
        corners, shape::EXTRA_EXTRA_LARGE => "Shape.CornerExtraExtraLarge";
        corners, shape::FULL => "Shape.CornerFull";
    }
    rows! { out, "motion":
        Value::number, motion::duration::SHORT1 => "Motion.DurationShort1";
        Value::number, motion::duration::SHORT2 => "Motion.DurationShort2";
        Value::number, motion::duration::SHORT3 => "Motion.DurationShort3";
        Value::number, motion::duration::SHORT4 => "Motion.DurationShort4";
        Value::number, motion::duration::MEDIUM1 => "Motion.DurationMedium1";
        Value::number, motion::duration::MEDIUM2 => "Motion.DurationMedium2";
        Value::number, motion::duration::MEDIUM3 => "Motion.DurationMedium3";
        Value::number, motion::duration::MEDIUM4 => "Motion.DurationMedium4";
        Value::number, motion::duration::LONG1 => "Motion.DurationLong1";
        Value::number, motion::duration::LONG2 => "Motion.DurationLong2";
        Value::number, motion::duration::LONG3 => "Motion.DurationLong3";
        Value::number, motion::duration::LONG4 => "Motion.DurationLong4";
        Value::number, motion::duration::EXTRA_LONG1 => "Motion.DurationExtraLong1";
        Value::number, motion::duration::EXTRA_LONG2 => "Motion.DurationExtraLong2";
        Value::number, motion::duration::EXTRA_LONG3 => "Motion.DurationExtraLong3";
        Value::number, motion::duration::EXTRA_LONG4 => "Motion.DurationExtraLong4";
        easing, motion::easing::EMPHASIZED => "Motion.EasingEmphasizedCubicBezier";
        easing, motion::easing::EMPHASIZED_DECELERATE => "Motion.EasingEmphasizedDecelerateCubicBezier";
        easing, motion::easing::EMPHASIZED_ACCELERATE => "Motion.EasingEmphasizedAccelerateCubicBezier";
        easing, motion::easing::STANDARD => "Motion.EasingStandardCubicBezier";
        easing, motion::easing::STANDARD_DECELERATE => "Motion.EasingStandardDecelerateCubicBezier";
        easing, motion::easing::STANDARD_ACCELERATE => "Motion.EasingStandardAccelerateCubicBezier";
        easing, motion::easing::LEGACY => "Motion.EasingLegacyCubicBezier";
        easing, motion::easing::LEGACY_DECELERATE => "Motion.EasingLegacyDecelerateCubicBezier";
        easing, motion::easing::LEGACY_ACCELERATE => "Motion.EasingLegacyAccelerateCubicBezier";
        easing, motion::easing::LINEAR => "Motion.EasingLinearCubicBezier";
        Value::number, button::CORNER_SPRING_STIFFNESS => "ExpressiveMotion.SpringFastSpatialStiffness";
        Value::number, button::CORNER_SPRING_DAMPING_RATIO => "ExpressiveMotion.SpringFastSpatialDamping";
    }
}

/// A name that is put together. The map is made once for each run.
fn name(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

fn type_scale(out: &mut Vec<Row>) {
    for role in TypeRole::ALL {
        for (suffix, style) in [("", role.base()), ("Emphasized", role.emphasized())] {
            for (field, value) in [
                ("Size", style.font_size),
                ("LineHeight", style.line_height),
                ("Tracking", style.letter_spacing),
                ("Weight", f32::from(style.weight)),
            ] {
                out.push(Row {
                    family: "typography",
                    ours: name(format!("TypeRole::{role:?}{suffix} {field}")),
                    value: Value::number(value),
                    token: name(format!("TypeScale.{role:?}{suffix}{field}")),
                });
            }
        }
    }
}

fn springs(out: &mut Vec<Row>) {
    for scheme in [MotionScheme::Standard, MotionScheme::Expressive] {
        for track in [MotionTrack::Spatial, MotionTrack::Effects] {
            for speed in [MotionSpeed::Fast, MotionSpeed::Default, MotionSpeed::Slow] {
                let spring = scheme.spring(track, speed);
                for (field, value) in [
                    ("Stiffness", spring.stiffness),
                    ("Damping", spring.damping_ratio),
                ] {
                    out.push(Row {
                        family: "motion",
                        ours: name(format!(
                            "MotionScheme::{scheme:?} {speed:?} {track:?} {field}"
                        )),
                        value: Value::number(value),
                        token: name(format!("{scheme:?}Motion.Spring{speed:?}{track:?}{field}")),
                    });
                }
            }
        }
    }
}
