use surface_material_html::{tabs, Node, Plain, TabItem, TabsOptions};

pub fn settings_tabs() -> Node<Plain> {
    let general = TabItem::<Plain>::new(
        "general",
        "General",
        vec![Node::text("Name and time zone of the workspace.")],
    );
    let billing = TabItem::<Plain>::new(
        "billing",
        "Billing",
        vec![Node::text("Invoices and payment method.")],
    );
    let team = TabItem::<Plain>::new("team", "Team", vec![Node::text("Members and their roles.")]);
    let options = TabsOptions::<Plain>::new("settings", "Settings");
    //@ options
    tabs::<Plain>(options.tabs([general, billing, team])).expect("valid tabs")
}
