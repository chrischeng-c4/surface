//! Rules of issue 505 that the computed style check cannot reach: its narrow
//! window is 390 px, which never makes a tooltip meet the window limit.

#[test]
fn a_plain_tooltip_is_never_wider_than_the_window_less_32() {
    let css = include_str!("../assets/css/tooltip.css");
    assert!(css.contains("max-inline-size: min(320px, calc(100vw - 32px));"));
}
