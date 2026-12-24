//! The small copies of the style sheet and the script (issue 569). The tests of
//! how the script is made are in `xtask/src/small_js/tests.rs` (issue 616), because
//! its tool must not become a dependency of this crate.

use surface_material_html::small::small_css;
use surface_material_html::{
    COMBINED_CSS, COMBINED_MIN_CSS, COMBINED_MIN_CSS_HASH, ELEMENTS_JS, ELEMENTS_MIN_JS,
    ELEMENTS_MIN_JS_HASH, VERSION,
};

fn css(cases: &[(&str, &str)]) {
    for (from, to) in cases {
        assert_eq!(small_css(from), *to, "css: {from:?}");
    }
}

#[test]
fn the_small_style_sheet_matches_the_full_one() {
    // `assert_eq!` would print both files.
    assert!(
        COMBINED_MIN_CSS == small_css(COMBINED_CSS),
        "surface-material.min.css is stale; run `cargo xtask material-css`"
    );
}

#[test]
fn the_small_files_are_small() {
    assert!(COMBINED_MIN_CSS.len() * 100 < COMBINED_CSS.len() * 88);
    assert!(ELEMENTS_MIN_JS.len() * 100 < ELEMENTS_JS.len() * 72);
    assert_ne!(COMBINED_MIN_CSS.len(), 0);
    assert_ne!(ELEMENTS_MIN_JS.len(), 0);
}

#[test]
fn the_first_line_of_the_small_style_sheet_names_the_version() {
    let first = COMBINED_MIN_CSS.lines().next().unwrap_or_default();
    assert!(
        first.contains(&format!("surface-material-html v{VERSION}")),
        "{first}"
    );
    assert_eq!(COMBINED_MIN_CSS.matches("/*").count(), 1);
}

#[test]
fn each_small_file_has_its_own_hash() {
    for hash in [COMBINED_MIN_CSS_HASH, ELEMENTS_MIN_JS_HASH] {
        assert_eq!(hash.len(), 16);
        assert!(hash.bytes().all(|b| b.is_ascii_hexdigit()));
    }
    assert_ne!(
        COMBINED_MIN_CSS_HASH,
        surface_material_html::COMBINED_CSS_HASH
    );
    assert_ne!(
        ELEMENTS_MIN_JS_HASH,
        surface_material_html::ELEMENTS_JS_HASH
    );
}

#[test]
fn css_loses_comments_indentation_and_blank_lines() {
    css(&[
        (
            "a {\n  color: red;\n\n  /* why */\n  top: 0;\n}\n",
            "a {\ncolor: red;\ntop: 0;\n}\n",
        ),
        ("a { top: 0; } /* end */\n", "a { top: 0; }\n"),
        ("/* one\n * two\n */\na {\n}\n", "a {\n}\n"),
        ("a {\n\ttop: 0;   \r\n}", "a {\ntop: 0;\n}\n"),
    ]);
}

#[test]
fn css_keeps_what_only_looks_like_a_comment_or_indentation() {
    css(&[
        (
            "a { content: \"/* no */\"; }",
            "a { content: \"/* no */\"; }\n",
        ),
        (
            "a { content: '\\'/* no */'; }",
            "a { content: '\\'/* no */'; }\n",
        ),
        (
            "a { content: \"x\\\n   y\"; }",
            "a { content: \"x\\\n   y\"; }\n",
        ),
        (
            "a { background: url(https://x.test/*/a.png); }",
            "a { background: url(https://x.test/*/a.png); }\n",
        ),
        (
            "a { background: URL( data:,/*b*/ ); }",
            "a { background: URL( data:,/*b*/ ); }\n",
        ),
    ]);
}

#[test]
fn css_comments_between_two_tokens_do_not_join_or_part_them() {
    css(&[
        // `a.b` is not `a .b`, and `1/**/px` is not `1px`.
        ("a/* x */.b { }", "a/**/.b { }\n"),
        ("a { margin: 1/* x */2; }", "a { margin: 1/**/2; }\n"),
        ("a /* x */ .b { }", "a .b { }\n"),
        ("a /* x */.b { }", "a .b { }\n"),
        ("a/* x */ .b { }", "a .b { }\n"),
    ]);
}

/// What the scanner cannot read must stop it: a wrong file would be silent.
#[test]
fn text_that_the_scanner_cannot_read_stops_it() {
    let stops = |make: fn(&str) -> String, text: &'static str| {
        assert!(std::panic::catch_unwind(|| make(text)).is_err(), "{text:?}");
    };
    stops(small_css, "a { content: \"b\n\"; }");
    stops(small_css, "a { } /* b");
    stops(small_css, "a { background: url(b");
}

#[test]
fn css_keeps_escaped_characters() {
    css(&[
        (
            "a { background: url(x\\)/*y*/z); }",
            "a { background: url(x\\)/*y*/z); }\n",
        ),
        (".a\\\"b { } /* it's */", ".a\\\"b { }\n"),
    ]);
}

#[test]
fn a_small_style_sheet_stays_the_same_when_it_is_made_small_again() {
    let css = small_css(COMBINED_CSS);
    assert!(small_css(&css) == css);
}
