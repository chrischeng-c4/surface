//! Markup of issue 505 that the style check cannot show.

use surface_material_html::{
    dialog, render_node, tabs, DialogOptions, Element, Plain, TabItem, TabsOptions,
};

fn paragraph(text: &'static str) -> Vec<surface_material_html::Node<Plain>> {
    vec![Element::new("p").text(text).into_node()]
}

#[test]
fn dialog_wraps_text_and_body_in_one_content_element() {
    let node = dialog::<Plain>(
        DialogOptions::new("d", "Title")
            .supporting_text("Text")
            .body(paragraph("Body"))
            .action(paragraph("Action")),
    )
    .expect("a valid dialog");
    let html = render_node(&node);
    assert!(html.contains(
        "<div class=\"sm-dialog__content\"><p id=\"d-supporting\" class=\"sm-dialog__supporting\">Text</p>\
         <div class=\"sm-dialog__body\"><p>Body</p></div></div><div class=\"sm-dialog__actions\">"
    ));
}

#[test]
fn dialog_without_text_or_body_has_no_content_element() {
    let node = dialog::<Plain>(DialogOptions::new("d", "Title").supporting_text("  "))
        .expect("a valid dialog");
    assert!(!render_node(&node).contains("sm-dialog__content"));
}

#[test]
fn tab_parts_are_inside_the_content_element() {
    let node = tabs::<Plain>(
        TabsOptions::new("t", "Views").tab(TabItem::new("a", "One", paragraph("P")).badge("2")),
    )
    .expect("valid tabs");
    let html = render_node(&node);
    assert!(html.contains(
        "<span class=\"sm-tabs__content\"><span class=\"sm-tabs__label\">One</span>\
         <span class=\"sm-tabs__badge\">2</span>\
         <span class=\"sm-tabs__indicator\" aria-hidden=\"true\"></span></span></button>"
    ));
}
