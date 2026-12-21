//! Which page input a canvas in another page keeps. No browser types, so
//! that the rules have native tests.

/// Whether the browser default of a wheel event is blocked. `used` is
/// `Runtime::scroll_input_used`. `control` is true for the browser zoom
/// (Ctrl and the wheel, and pinch on a touchpad).
pub(crate) fn keeps_wheel(used: bool, modal: bool, control: bool) -> bool {
    used || (modal && !control)
}

/// The `touch-action` that the canvas gets, or `None` for the page's own.
/// `page` is the computed value without Surface's override.
pub(crate) fn touch_action(modal: bool, page: &str) -> Option<&'static str> {
    (modal && page != "none").then_some("pinch-zoom")
}

#[cfg(test)]
mod tests {
    use super::{keeps_wheel, touch_action};

    #[test]
    fn without_a_modal_the_wheel_follows_its_use() {
        for control in [false, true] {
            assert!(keeps_wheel(true, false, control));
            assert!(!keeps_wheel(false, false, control));
        }
    }

    #[test]
    fn a_modal_keeps_an_unused_wheel() {
        assert!(keeps_wheel(false, true, false));
        assert!(keeps_wheel(true, true, false));
    }

    #[test]
    fn a_modal_does_not_change_the_browser_zoom() {
        assert!(!keeps_wheel(false, true, true));
        assert!(keeps_wheel(true, true, true));
    }

    #[test]
    fn a_modal_stops_panning_and_keeps_pinch_zoom() {
        assert_eq!(touch_action(true, "auto"), Some("pinch-zoom"));
        assert_eq!(touch_action(true, "manipulation"), Some("pinch-zoom"));
        assert_eq!(touch_action(false, "auto"), None);
    }

    #[test]
    fn a_page_that_allows_no_gesture_keeps_that() {
        assert_eq!(touch_action(true, "none"), None);
    }
}
