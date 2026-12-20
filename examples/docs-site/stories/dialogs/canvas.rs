use surface_app::{ModalDismissal, View};
use surface_material::{
    shape::LayoutDirection, BasicDialogConfirmOptions, BasicDialogConfirmStyle, BasicDialogContent,
    BasicDialogOptions, Theme,
};

pub fn delete_dialog<M>(
    window_size: (f32, f32),
    cancel: M,
    delete: M,
    dismiss: M,
) -> Option<View<M>> {
    let theme = Theme::light();
    let options = BasicDialogOptions {
        id: "delete",
        label: "Delete item?",
        heading: Some("Delete item?"),
        supporting: None,
        icon: None,
        window_size,
        preferred_width: 320.,
        direction: LayoutDirection::LeftToRight,
        dismissal: ModalDismissal::EscapeOrOutside,
        alert: false,
        initial_focus: None,
        restore_focus_to: Some("delete-trigger"),
    };
    let content = BasicDialogContent {
        extra: Vec::new(),
        confirm: ("Delete", delete),
        cancel: Some(("Cancel", cancel)),
        on_dismiss: dismiss,
    };
    let confirm = BasicDialogConfirmOptions {
        style: BasicDialogConfirmStyle::Text,
        disabled: false,
    };
    //@ options
    theme.basic_dialog_with_confirm(options, content, confirm)
}
