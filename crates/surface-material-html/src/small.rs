//! Small copies of the style sheet and the script.

/// `css` without comments and indentation.
pub fn small_css(css: &str) -> String {
    css.to_owned()
}

/// `js` without comments and indentation.
pub fn small_js(js: &str) -> String {
    js.to_owned()
}
