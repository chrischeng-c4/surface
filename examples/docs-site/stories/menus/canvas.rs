use surface_app::View;
use surface_material::{
    shape::LayoutDirection, CommandMenuEntry, CommandMenuItem, CommandMenuMeasurement,
    CommandMenuOptions, Theme,
};

pub fn actions_menu<M>(
    open: bool,
    trigger: View<M>, // its ID is "actions-trigger"
    on_choose: impl Fn(&str) -> M,
    dismiss: M,
    measurement: &CommandMenuMeasurement,
) -> View<M> {
    let theme = Theme::light();
    let options = CommandMenuOptions {
        id: "actions",
        label: "Actions",
        trigger_id: "actions-trigger",
        open,
        direction: LayoutDirection::LeftToRight,
        preferred_width: 200.,
        restore_focus_to: None,
    };
    let edit = CommandMenuItem {
        id: "edit",
        label: "Edit",
        leading_icon: None,
        trailing_icon: None,
        disabled: false,
        on_press: on_choose("edit"),
    };
    let duplicate = CommandMenuItem {
        id: "duplicate",
        label: "Duplicate",
        leading_icon: None,
        trailing_icon: None,
        disabled: false,
        on_press: on_choose("duplicate"),
    };
    let delete = CommandMenuItem {
        id: "delete",
        label: "Delete",
        leading_icon: None,
        trailing_icon: None,
        disabled: false,
        on_press: on_choose("delete"),
    };
    let divider: Option<CommandMenuEntry<M>> = None;
    //@ options
    let entries = [
        Some(CommandMenuEntry::Item(edit)),
        Some(CommandMenuEntry::Item(duplicate)),
        divider,
        Some(CommandMenuEntry::Item(delete)),
    ];
    theme.command_menu(
        options,
        trigger,
        entries.into_iter().flatten(),
        dismiss,
        measurement,
    )
}
