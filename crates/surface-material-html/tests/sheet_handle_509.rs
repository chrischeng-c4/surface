//! Issue 509: the handle of a bottom sheet that closes by its scrim is a
//! button. Other sheets keep the `aria-hidden` strip. The drag and the keys are
//! in `scripts/lib/sheet.mjs`.

use surface_material_html::*;

const STRIP: &str = "<div class=\"sm-sheet__handle-wrap\" aria-hidden=\"true\">";
const BUTTON: &str = "<button type=\"button\" class=\"sm-sheet__handle-wrap\"";
const PILL: &str = "<span class=\"sm-sheet__handle\"></span>";

fn render(node: Option<Node<Plain>>) -> String {
    let node = node.expect("a sheet");
    validate_tree(&node).expect("a valid tree");
    render_node(&node)
}

/// The handle element with its start tag, as far as its end tag.
fn handle(html: &str) -> &str {
    let class = html
        .find("class=\"sm-sheet__handle-wrap\"")
        .expect("a handle");
    let start = html[..class].rfind('<').expect("a tag start");
    let close = if html[start..].starts_with("<button") {
        "</button>"
    } else {
        "</div>"
    };
    let end = start + html[start..].find(close).expect("an end tag") + close.len();
    &html[start..end]
}

#[test]
fn each_combination_of_kind_handle_scrim_and_open() {
    for kind in [SheetKind::Modal, SheetKind::Standard] {
        for show in [true, false] {
            for scrim in [true, false] {
                for open in [true, false] {
                    let html = render(bottom_sheet(
                        BottomSheetOptions::new("bs", "Filter")
                            .kind(kind)
                            .show_drag_handle(show)
                            .close_on_backdrop(scrim)
                            .open(open),
                    ));
                    let case = format!("{kind:?} show={show} scrim={scrim} open={open}: {html}");
                    if !show {
                        assert!(!html.contains("sm-sheet__handle"), "{case}");
                    } else if kind == SheetKind::Modal && scrim {
                        let handle = handle(&html);
                        assert!(handle.starts_with(BUTTON), "{case}");
                        assert!(handle.contains("aria-label=\"Dismiss sheet\""), "{case}");
                        assert!(!handle.contains("aria-hidden"), "{case}");
                        assert!(handle.contains(PILL), "{case}");
                        // It is no close control of its own for the script's
                        // selector, which applications also use.
                        assert!(!handle.contains("data-sm-sheet-close"), "{case}");
                    } else {
                        assert_eq!(handle(&html), format!("{STRIP}{PILL}</div>"), "{case}");
                    }
                }
            }
        }
    }
}

#[test]
fn the_handle_comes_before_the_header() {
    let html = render(bottom_sheet(BottomSheetOptions::new("bs", "Filter")));
    let handle = html.find("sm-sheet__handle-wrap").expect("a handle");
    let header = html.find("sm-sheet__header").expect("a header");
    assert!(handle < header, "{html}");
}

#[test]
fn the_application_names_the_handle() {
    let html = render(bottom_sheet(
        BottomSheetOptions::new("bs", "Filter").handle_label("Fermer la \"feuille\""),
    ));
    assert!(
        handle(&html).contains("aria-label=\"Fermer la &quot;feuille&quot;\""),
        "{html}"
    );
}

#[test]
fn a_blank_name_falls_back_to_the_default() {
    let html = render(bottom_sheet(
        BottomSheetOptions::new("bs", "Filter").handle_label("  "),
    ));
    assert!(
        handle(&html).contains("aria-label=\"Dismiss sheet\""),
        "{html}"
    );
}

#[test]
fn a_side_sheet_has_no_handle() {
    let html = render(side_sheet(SideSheetOptions::new("ss", "Filter")));
    assert!(!html.contains("sm-sheet__handle"), "{html}");
}
