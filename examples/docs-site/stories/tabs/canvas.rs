use surface::{Node, Role, Style};
use surface_app::View;
use surface_material::{
    shape::LayoutDirection, TabActivation, TabBarInput, TabBarKind, TabBarLayout, TabBarMotion,
    TabBarOptions, TabItem, TabPanelEntry, Theme,
};

pub fn settings_tabs<M: Clone + 'static>(
    selected: &str,
    width: f32,
    motion: &TabBarMotion,
    select: impl Fn(&str) -> M,
    on_input: impl Fn(TabBarInput) -> M + 'static,
) -> View<M> {
    let theme = Theme::light();
    let options = TabBarOptions {
        id: "settings",
        name: "Settings",
        kind: TabBarKind::Primary,
        layout: TabBarLayout::Fixed,
        direction: LayoutDirection::LeftToRight,
        available_width: width,
        text_scale: 1.,
        selected: Some(selected),
        activation: TabActivation::Manual,
    };
    let general = TabItem {
        id: "general",
        label: "General",
        name: None,
        icon: None,
        disabled: false,
        panel_id: "settings-panel-general",
        on_select: select("general"),
    };
    let billing = TabItem {
        id: "billing",
        label: "Billing",
        name: None,
        icon: None,
        disabled: false,
        panel_id: "settings-panel-billing",
        on_select: select("billing"),
    };
    let team = TabItem {
        id: "team",
        label: "Team",
        name: None,
        icon: None,
        disabled: false,
        panel_id: "settings-panel-team",
        on_select: select("team"),
    };
    //@ options
    let bar = theme
        .tab_bar(options, [general, billing, team], motion, on_input)
        .expect("valid tabs");
    let text = match selected {
        "billing" => "Invoices and payment method.",
        "team" => "Members and their roles.",
        _ => "Name and time zone of the workspace.",
    };
    let text = Node::new(Role::Text, text).text(text).styled(
        Style::column()
            .padding(16.)
            .foreground(theme.colors.on_surface),
    );
    let panel = theme.tab_panel(
        &format!("settings-panel-{selected}"),
        "settings",
        selected,
        TabPanelEntry::Panel,
        View::new(text),
    );
    let column = Node::new(Role::Group, "Settings tabs").styled(Style::column().shrink(0.));
    View::new(column).children([bar, panel])
}
