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
        inside.contains("<nav class=\"sm-drawer__panel\">"),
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

#[test]
fn a_modal_drawer_has_its_name_once() {
    let html = drawer(NavDrawerOptions::modal("nd", "Main menu"));
    assert_eq!(html.matches("Main menu").count(), 1, "{html}");
    let standard = drawer(NavDrawerOptions::new("nd", "Main menu"));
    assert!(
        standard.contains("<nav class=\"sm-drawer__panel\" aria-label=\"Main menu\">"),
        "{standard}"
    );
}

/// The elements probe writes the drawer itself. This fails when the builder
/// drifts away from that copy, around the content of the panel.
#[test]
fn the_markup_of_the_elements_probe_is_the_markup_of_the_builder() {
    let script = include_str!("../../../scripts/lib/page-lock.mjs");
    let template = script
        .lines()
        .find_map(|line| line.trim().strip_prefix("return `<surface-drawer"))
        .and_then(|rest| rest.strip_suffix("`;"))
        .expect("the template of drawerMarkup");
    for open in [false, true] {
        let copy = format!("<surface-drawer{template}")
            .replace(
                "${open ? \" sm-drawer--open\" : \"\"}",
                if open { " sm-drawer--open" } else { "" },
            )
            .replace("${openFlag(open)}", if open { " open" } else { "" })
            .replace("${open}", &open.to_string());
        let (start, end) = copy.split_once("${content}").expect("a content place");
        let built = drawer(NavDrawerOptions::modal("nd", "Main").open(open));
        assert!(built.starts_with(start), "{built}\n{start}");
        assert!(built.ends_with(end), "{built}\n{end}");
    }
}

#[test]
fn a_destination_can_ask_to_keep_the_drawer_open() {
    // Issue 553: the script reads this attribute on the link.
    let destination = NavDestination::new(
        "more",
        "More",
        Href::new("#more").expect("a safe href"),
        MaterialSymbol::Home,
    )
    .data("data-sm-drawer-keep-open", "");
    let node = nav_drawer(
        NavDrawerOptions::modal("nd", "Main menu").section(NavDrawerSection::new([destination])),
    )
    .expect("a drawer");
    let html = render_node(&node);
    let start = html.find("<a ").expect("a link");
    let link = &html[start..start + html[start..].find('>').expect("a tag end")];
    assert!(link.contains("class=\"sm-drawer__link"), "{link}");
    assert!(link.contains("data-sm-drawer-keep-open"), "{link}");
}
