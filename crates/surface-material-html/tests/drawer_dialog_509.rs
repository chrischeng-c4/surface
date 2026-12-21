//! Issue 509: the modal navigation drawer is a `<dialog>`; the standard drawer
//! does not change.

use surface_material_html::*;
use surface_material_tokens::{Density, MaterialSymbol};

fn drawer(options: NavDrawerOptions<'_, Plain>) -> String {
    let destination = NavDestination::new(
        "home",
        "Home",
        Href::new("/").expect("a safe href"),
        MaterialSymbol::Home,
    );
    let node = nav_drawer(options.section(NavDrawerSection::new([destination]))).expect("a drawer");
    validate_tree(&node).expect("a valid tree");
    render_node(&node)
}

/// The start tag of the element with `class="sm-drawer …"`.
fn root_tag(html: &str) -> &str {
    let class = html.find("class=\"sm-drawer ").expect("a drawer root");
    let start = html[..class].rfind('<').expect("a tag start");
    let end = class + html[class..].find('>').expect("a tag end");
    &html[start..=end]
}

#[test]
fn a_modal_drawer_is_a_dialog_named_by_its_label() {
    let html = drawer(NavDrawerOptions::modal("nd", "Main menu"));
    let root = root_tag(&html);
    assert!(root.starts_with("<dialog "), "{root}");
    assert!(root.contains("id=\"nd\""), "{root}");
    assert!(root.contains("aria-label=\"Main menu\""), "{root}");
    assert!(root.contains("data-sm-open=\"false\""), "{root}");
    assert!(
        !root.contains(" open>") && !root.contains(" open "),
        "{root}"
    );
    assert!(html.ends_with("</nav></dialog></surface-drawer>"), "{html}");
}

#[test]
fn scrim_and_panel_stay_inside_and_the_panel_loses_aria_modal() {
    let html = drawer(NavDrawerOptions::modal("nd", "Main menu"));
    let inside = &html[html.find("<dialog ").expect("a dialog")..];
    assert!(inside.contains("class=\"sm-drawer__scrim\""), "{html}");
    assert!(inside.contains("data-sm-drawer-close"), "{html}");
    assert!(
        inside.contains("<nav class=\"sm-drawer__panel\" aria-label=\"Main menu\">"),
        "{html}"
    );
    assert!(!html.contains("aria-modal"), "{html}");
}

#[test]
fn a_server_open_modal_drawer_has_the_open_attribute() {
    let html = drawer(NavDrawerOptions::modal("nd", "Main menu").open(true));
    let root = root_tag(&html);
    assert!(root.starts_with("<dialog "), "{root}");
    assert!(root.contains("sm-drawer--open"), "{root}");
    assert!(root.contains("data-sm-open=\"true\""), "{root}");
    assert!(root.contains(" open>") || root.contains(" open "), "{root}");
}

#[test]
fn a_modal_drawer_by_kind_is_a_dialog_too() {
    let html = drawer(NavDrawerOptions::new("nd", "Main").kind(NavDrawerKind::Modal));
    assert!(root_tag(&html).starts_with("<dialog "), "{html}");
}

#[test]
fn density_and_data_attributes_stay_on_the_drawer_element() {
    let html = drawer(
        NavDrawerOptions::modal("nd", "Main")
            .density(Density::Compact)
            .data("data-kept", "yes"),
    );
    let root = root_tag(&html);
    assert!(root.starts_with("<dialog "), "{root}");
    assert!(root.contains("data-sm-density=\"-2\""), "{root}");
    assert!(root.contains("data-kept=\"yes\""), "{root}");
}

#[test]
fn a_standard_drawer_does_not_change() {
    let html = drawer(NavDrawerOptions::new("nd", "Main"));
    assert!(
        html.contains(
            "<div id=\"nd\" class=\"sm-drawer sm-drawer--standard sm-drawer--open\" data-sm-open=\"true\">"
        ),
        "{html}"
    );
    assert!(!html.contains("<dialog"), "{html}");
    assert!(!html.contains("sm-drawer__scrim"), "{html}");
}
