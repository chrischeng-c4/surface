//! The small copies of the style sheet and the script (issue 569).

use surface_material_html::small::{small_css, small_js};
use surface_material_html::{
    COMBINED_CSS, COMBINED_MIN_CSS, COMBINED_MIN_CSS_HASH, ELEMENTS_JS, ELEMENTS_MIN_JS,
    ELEMENTS_MIN_JS_HASH, VERSION,
};

fn css(cases: &[(&str, &str)]) {
    for (from, to) in cases {
        assert_eq!(small_css(from), *to, "css: {from:?}");
    }
}

fn js(cases: &[(&str, &str)]) {
    for (from, to) in cases {
        assert_eq!(small_js(from), *to, "js: {from:?}");
    }
}

#[test]
fn the_small_files_match_the_full_files() {
    // `assert_eq!` would print both files.
    assert!(
        COMBINED_MIN_CSS == small_css(COMBINED_CSS),
        "surface-material.min.css is stale; run `cargo xtask material-css`"
    );
    assert!(
        ELEMENTS_MIN_JS == small_js(ELEMENTS_JS),
        "surface-elements.min.js is stale; run `cargo xtask material-css`"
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
fn the_small_script_has_the_same_exports() {
    let exports = |js: &str| -> Vec<String> {
        js.lines()
            .filter(|line| line.starts_with("export "))
            .map(str::to_owned)
            .collect()
    };
    assert!(!exports(ELEMENTS_JS).is_empty());
    assert_eq!(exports(ELEMENTS_MIN_JS), exports(ELEMENTS_JS));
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

#[test]
fn js_loses_comments_indentation_and_blank_lines() {
    js(&[
        (
            "// top\nif (a) {\n  b(); // why\n\n  c();\n}\n",
            "if (a) {\nb();\nc();\n}\n",
        ),
        ("/**\n * @type {x}\n */\nlet a;\n", "let a;\n"),
        ("const a = /** @type {X} */ (b);", "const a = (b);\n"),
        ("f(/** @type {X} */ (b));", "f( (b));\n"),
        ("const a/* x */of;", "const a of;\n"),
    ]);
}

#[test]
fn js_keeps_line_ends_that_end_a_statement() {
    js(&[
        // Without a semicolon, the comment holds the line end.
        ("a() /* x\n */ b()", "a()\nb()\n"),
        ("return // x\n  b", "return\nb\n"),
        ("let a = 1\n  let b = 2", "let a = 1\nlet b = 2\n"),
    ]);
}

#[test]
fn js_keeps_comment_marks_in_strings() {
    js(&[
        ("a(\"http://x\"); // y", "a(\"http://x\");\n"),
        ("a('/* \\' // */');", "a('/* \\' // */');\n"),
    ]);
}

#[test]
fn js_keeps_template_literals_as_they_are() {
    js(&[
        (
            "a(`\n    x // y /* z */\n\n  `);",
            "a(`\n    x // y /* z */\n\n  `);\n",
        ),
        // Code inside `${}` is code again, with templates of its own.
        ("a(`${ b /* x */ }  //`);", "a(`${ b }  //`);\n"),
        (
            "a(`${{ c: `}  ${d}`, e: \"}\" }.c}  //`);",
            "a(`${{ c: `}  ${d}`, e: \"}\" }.c}  //`);\n",
        ),
        ("a(`\\`  \\${ //`);", "a(`\\`  \\${ //`);\n"),
    ]);
}

#[test]
fn js_knows_a_regular_expression_from_a_division() {
    js(&[
        (
            "a.replace(/[/*]\"/g, b); // x",
            "a.replace(/[/*]\"/g, b);\n",
        ),
        ("const a = /\\/\\/ '/;", "const a = /\\/\\/ '/;\n"),
        ("return /'/.test(a); // x", "return /'/.test(a);\n"),
        ("a = b / c; // '", "a = b / c;\n"),
        ("a = (b) / 2 / c; // '", "a = (b) / 2 / c;\n"),
        ("a = b[0] / 2; // '", "a = b[0] / 2;\n"),
        ("x => /`/.test(x) // y", "x => /`/.test(x)\n"),
    ]);
}

#[test]
fn js_knows_more_values_that_a_division_follows() {
    js(&[
        (
            "let q = i++ / 2;\nlet t = `a/b\n    // c\n    d`;",
            "let q = i++ / 2;\nlet t = `a/b\n    // c\n    d`;\n",
        ),
        ("a = i-- / 2; // '", "a = i-- / 2;\n"),
        ("a = o.in / 2; // '", "a = o.in / 2;\n"),
        ("a = 1. / 2; // '", "a = 1. / 2;\n"),
        ("a = b + /'/.source; // x", "a = b + /'/.source;\n"),
    ]);
}

/// What the scanner cannot read must stop it: a wrong file would be silent.
#[test]
fn text_that_the_scanner_cannot_read_stops_it() {
    let stops = |make: fn(&str) -> String, text: &'static str| {
        assert!(std::panic::catch_unwind(|| make(text)).is_err(), "{text:?}");
    };
    // A regular expression after `)` is read as a division.
    stops(small_js, "if (a) /'/.test(b);\nlet t = '  // x';");
    stops(small_js, "a = {} / 2;\nb = 3;");
    stops(small_js, "a = \"b\nc\";");
    stops(small_js, "a = `b");
    stops(small_js, "a /* b");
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
fn a_small_file_stays_the_same_when_it_is_made_small_again() {
    let css = small_css(COMBINED_CSS);
    let js = small_js(ELEMENTS_JS);
    assert!(small_js(&js) == js);
    assert!(small_css(&css) == css);
    assert!(!js
        .lines()
        .any(|line| line.is_empty() || line.starts_with("//")));
}
