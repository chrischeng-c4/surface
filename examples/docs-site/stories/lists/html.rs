use surface_material_html::{icon_element, list, ListItem, ListOptions, Node, Plain};
use surface_material_tokens::symbols::MaterialSymbol;

#[allow(dead_code)]
fn icon(symbol: MaterialSymbol) -> Vec<Node<Plain>> {
    // The list style sheet gives a leading icon no size.
    let svg = icon_element(&symbol.into(), None)
        .attr("width", "24")
        .attr("height", "24");
    vec![svg.into_node()]
}

pub fn account_list() -> Node<Plain> {
    let profile = ListItem::<Plain>::new("profile", "Profile");
    let messages = ListItem::<Plain>::new("messages", "Messages").trailing(vec![Node::text("3")]);
    let preferences = ListItem::<Plain>::new("preferences", "Preferences");
    let options = ListOptions::<Plain>::new("account", "Account");
    //@ options
    list::<Plain>(options.items([profile, messages, preferences])).expect("valid list")
}
