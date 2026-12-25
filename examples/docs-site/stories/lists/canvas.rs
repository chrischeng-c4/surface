use surface_app::View;
use surface_material::{
    shape::LayoutDirection, ListItem, ListLines, ListMode, ListOptions, ListStyle, Theme,
};

#[allow(unused_variables)]
pub fn account_list<M>(
    selected: &dyn Fn(&str) -> bool,
    on_press: impl Fn(&'static str) -> M,
) -> View<M> {
    let theme = Theme::light();
    let options = ListOptions {
        id: "account",
        name: "Account",
        style: ListStyle::Standard,
        mode: ListMode::Passive,
        direction: LayoutDirection::LeftToRight,
    };
    let profile = ListItem {
        id: "profile",
        headline: "Profile",
        overline: None,
        supporting: None,
        leading: None,
        trailing: None,
        lines: ListLines::One,
        disabled: false,
        on_activate: Some(on_press("profile")),
    };
    let messages = ListItem {
        id: "messages",
        headline: "Messages",
        overline: None,
        supporting: None,
        leading: None,
        trailing: Some("3"),
        lines: ListLines::One,
        disabled: false,
        on_activate: Some(on_press("messages")),
    };
    let preferences = ListItem {
        id: "preferences",
        headline: "Preferences",
        overline: None,
        supporting: None,
        leading: None,
        trailing: None,
        lines: ListLines::One,
        disabled: false,
        on_activate: Some(on_press("preferences")),
    };
    //@ options
    //@ call
    theme.list(options, [profile, messages, preferences])
}
