//! The markup of the column of an HTML scroll field (issue 509).

use surface_material_html::{
    render_node, scroll_field, Node, Plain, ScrollChoice, ScrollFieldKind, ScrollFieldOptions,
};

fn number(min: i64, max: i64, step: i64, value: i64) -> String {
    let kind = ScrollFieldKind::Numeric {
        min,
        max,
        step,
        value,
        unit: None,
    };
    render(scroll_field(ScrollFieldOptions::<Plain>::new(
        "n", "n", "Number", kind,
    )))
}

fn render(node: Option<Node<Plain>>) -> String {
    render_node(&node.expect("a valid scroll field"))
}

fn rows(html: &str) -> usize {
    html.matches("data-sm-scroll-value=").count()
}

#[test]
fn the_column_is_not_a_tab_stop_and_has_no_inline_style() {
    let html = number(0, 10, 1, 5);
    let column = html
        .split("<ul")
        .nth(1)
        .and_then(|rest| rest.split('>').next())
        .expect("a column");
    assert!(column.contains(r#"class="sm-scroll-field__wheel""#));
    assert!(column.contains(r#"tabindex="-1""#), "{column}");
    assert!(column.contains("aria-hidden"));
    assert!(!html.contains("style="));
}

#[test]
fn the_column_has_each_value_of_the_range() {
    let html = number(0, 100, 1, 50);
    assert_eq!(rows(&html), 101);
    assert!(html.contains(r#"data-sm-scroll-value="100""#));
    assert_eq!(rows(&number(0, 200, 1, 0)), 201);
    assert_eq!(rows(&number(0, 1000, 5, 0)), 201);
    // The last value is the last step, not the maximum.
    let stepped = number(0, 10, 3, 0);
    assert_eq!(rows(&stepped), 4);
    assert!(stepped.contains(r#"data-sm-scroll-value="9""#));
    assert!(!stepped.contains(r#"data-sm-scroll-value="10""#));
}

#[test]
fn a_range_of_more_than_201_values_draws_no_column() {
    for html in [
        number(0, 201, 1, 7),
        number(0, 10_000, 1, 7),
        number(i64::MIN, i64::MAX, 1, 7),
    ] {
        assert!(!html.contains("sm-scroll-field__wheel"), "{html}");
        assert!(!html.contains("<ul"));
        assert!(html.contains(r#"class="sm-scroll-field__input""#));
        assert!(html.contains("sm-scroll-field__step--inc"));
    }
    // The widest steps still count.
    assert_eq!(rows(&number(i64::MIN, i64::MAX, i64::MAX, 0)), 3);
}

#[test]
fn a_choice_field_lists_each_choice() {
    let ids: Vec<String> = (0..250).map(|i| format!("c{i}")).collect();
    let options = ids.iter().map(|id| ScrollChoice::new(id, id)).collect();
    let kind = ScrollFieldKind::Choices {
        options,
        selected_id: Some("c7"),
    };
    let html = render(scroll_field(ScrollFieldOptions::<Plain>::new(
        "c", "c", "City", kind,
    )));
    assert_eq!(rows(&html), 250);
    assert!(html.contains(r#"tabindex="-1""#));
    assert_eq!(html.matches("sm-scroll-field__option--active").count(), 1);
}
