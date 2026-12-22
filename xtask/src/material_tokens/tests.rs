//! Small sample files in the form that Google generates. No network.

use super::compare::{compare, Difference, Entry, Outcome};
use super::map::{self, Row};
use super::parse::{Tokens, Value};
use super::{check_list, parse_list, Options};

const MEASURES: &str = "\
/*
 * val Comment: Dp = 99.0.dp
 */
// VERSION: 41.1.19
package androidx.compose.material3.tokens

import androidx.compose.ui.unit.dp

internal object MeasurementTokens {
    inline val Space100: androidx.compose.ui.unit.Dp
        get() = 8.0.dp

    inline val Space300: androidx.compose.ui.unit.Dp
        get() = 24.0.dp
}
";

const SHAPES: &str = "\
internal object ShapeTokens {
    val CornerExtraLarge = RoundedCornerShape(28.0.dp)
    val CornerExtraLargeTop =
        RoundedCornerShape(
            topStart = 28.0.dp,
            topEnd = 28.0.dp,
            bottomEnd = 0.0.dp,
            bottomStart = 0.0.dp
        )
    val CornerFull = CircleShape
    val CornerNone = RectangleShape
    val CornerValueSmall = CornerSize(8.0.dp)
}
";

const SHAPE_KEYS: &str = "\
@JvmInline internal value class ShapeToken(val id: Int)

internal object ShapeKeyTokens {
    val CornerExtraLarge = ShapeToken(1)
    val CornerExtraLargeTop = ShapeToken(3)
    val CornerFull = ShapeToken(6)
}
";

const DIALOG: &str = "\
internal object DialogTokens {
    // References
    inline val ContainerColor: ColorToken
        get() = ColorSchemeKeyTokens.SurfaceContainerHigh

    inline val ContainerShape: ShapeToken
        get() = ShapeKeyTokens.CornerExtraLarge

    inline val SheetShape: ShapeToken
        get() = ShapeKeyTokens.CornerExtraLargeTop

    inline val HeadlineFont: TypographyToken
        get() = TypographyKeyTokens.HeadlineSmall

    // Values
    inline val IconSize: androidx.compose.ui.unit.Dp
        get() = 24.0.dp

    inline val LeadingSpace: androidx.compose.ui.unit.Dp
        get() = MeasurementTokens.Space300

    inline val InnerCorner: androidx.compose.foundation.shape.CornerSize
        get() = ShapeTokens.CornerValueSmall

    const val DisabledOpacity = 0.38f
    const val OuterCornerSizePercent = 50.0f
    val Easing = CubicBezierEasing(0.2f, 0.0f, 0.0f, 1.0f)
}
";

fn sample() -> Tokens {
    let mut tokens = Tokens::default();
    for (name, text) in [
        ("MeasurementTokens.kt", MEASURES),
        ("ShapeTokens.kt", SHAPES),
        ("ShapeKeyTokens.kt", SHAPE_KEYS),
        ("DialogTokens.kt", DIALOG),
    ] {
        tokens.add(name, text).expect("a file that can be read");
    }
    tokens
}

fn row(ours: &'static str, value: Value, token: &'static str) -> Row {
    Row {
        family: "dialog",
        ours,
        value,
        token,
    }
}

fn entry(ours: &str, token: &str, our_value: &str, google_value: &str) -> Entry {
    Entry {
        constant: ours.into(),
        token: token.into(),
        surface: our_value.into(),
        google: google_value.into(),
        reason: "The text is recorded.".into(),
        place: "docs/verification.md".into(),
    }
}

fn outcome<'a>(outcomes: &'a [Difference], ours: &str) -> &'a Outcome {
    &outcomes
        .iter()
        .find(|d| d.ours == ours)
        .unwrap_or_else(|| panic!("no row {ours}"))
        .outcome
}

#[test]
fn values_are_read_through_their_references() {
    let tokens = sample();
    for (token, expected) in [
        ("Dialog.IconSize", Value::number(24.)),
        ("Dialog.LeadingSpace", Value::number(24.)),
        ("Dialog.DisabledOpacity", Value::number(0.38)),
        ("Dialog.ContainerShape", Value::corner(28.)),
        // The corners that are round count.
        ("Dialog.SheetShape", Value::corner(28.)),
        ("Dialog.InnerCorner", Value::corner(8.)),
        ("Dialog.OuterCornerSizePercent", Value::Full),
        ("Shape.CornerFull", Value::Full),
        ("Shape.CornerNone", Value::corner(0.)),
        ("Dialog.HeadlineFont", Value::Type("HeadlineSmall".into())),
        ("Dialog.Easing", Value::Easing([0.2, 0., 0., 1.])),
    ] {
        let found = tokens.value(token).expect(token);
        assert!(found.same(&expected), "{token}: {found} is not {expected}");
    }
    assert!(tokens.get("Dialog.Comment").is_none());
    assert!(tokens.get("Measurement.Comment").is_none());
}

#[test]
fn a_shape_with_four_corners_keeps_them() {
    let tokens = sample();
    let top = Value::Corners([28., 28., 0., 0.]);
    assert!(tokens
        .value("Shape.CornerExtraLargeTop")
        .unwrap()
        .same(&top));
    let all = Value::Corners([28.; 4]);
    assert!(!tokens
        .value("Shape.CornerExtraLargeTop")
        .unwrap()
        .same(&all));
    assert!(tokens.value("Shape.CornerExtraLarge").unwrap().same(&all));
}

#[test]
fn an_alpha_of_eight_bits_is_the_rounded_opacity() {
    let tokens = sample();
    assert!(tokens
        .value("Dialog.DisabledOpacity")
        .unwrap()
        .same(&Value::Alpha(97)));
    assert!(!tokens
        .value("Dialog.DisabledOpacity")
        .unwrap()
        .same(&Value::Alpha(98)));
}

#[test]
fn each_result_is_shown() {
    let rows = [
        row("ICON", Value::number(24.), "Dialog.IconSize"),
        row("PADDING", Value::number(16.), "Dialog.LeadingSpace"),
        row("CORNER", Value::corner(16.), "Dialog.ContainerShape"),
        row("GONE", Value::number(1.), "Dialog.OldSize"),
    ];
    let list = [entry(
        "CORNER",
        "Dialog.ContainerShape",
        "corner 16",
        "corner 28",
    )];
    let report = compare(&sample(), &rows, &list).unwrap();
    assert_eq!(outcome(&report.rows, "ICON"), &Outcome::Equal);
    assert_eq!(outcome(&report.rows, "PADDING"), &Outcome::Different);
    assert!(matches!(
        outcome(&report.rows, "CORNER"),
        Outcome::Intended(_)
    ));
    assert_eq!(outcome(&report.rows, "GONE"), &Outcome::Gone);
    // Google has them and no row stands for them. Colors are counted apart, and
    // the base files are not components.
    let missing: Vec<&str> = report.missing.iter().map(|m| m.token.as_str()).collect();
    assert_eq!(
        missing,
        [
            "Dialog.DisabledOpacity",
            "Dialog.Easing",
            "Dialog.HeadlineFont",
            "Dialog.InnerCorner",
            "Dialog.OuterCornerSizePercent",
            "Dialog.SheetShape",
        ]
    );
    assert_eq!(report.colors, 1);
    assert!(report.failed());
    let text = report.text(true);
    for part in [
        "dialog",
        "equal 1",
        "different 2",
        "intended 1",
        "missing 6",
        "PADDING",
        "16",
        "24",
        "Dialog.LeadingSpace",
        "Dialog.OldSize",
        "The text is recorded.",
    ] {
        assert!(text.contains(part), "{part} is not in\n{text}");
    }
}

#[test]
fn equal_and_intended_values_pass() {
    let rows = [
        row("ICON", Value::number(24.), "Dialog.IconSize"),
        row("PADDING", Value::number(16.), "Dialog.LeadingSpace"),
    ];
    let list = [entry("PADDING", "Dialog.LeadingSpace", "16", "24")];
    assert!(!compare(&sample(), &rows, &list).unwrap().failed());
    assert!(compare(&sample(), &rows, &[]).unwrap().failed());
}

#[test]
fn an_entry_that_no_longer_applies_is_reported() {
    let rows = [
        row("ICON", Value::number(24.), "Dialog.IconSize"),
        row("PADDING", Value::number(16.), "Dialog.LeadingSpace"),
    ];
    for (case, list) in [
        ("equal now", entry("ICON", "Dialog.IconSize", "20", "24")),
        ("no such row", entry("OTHER", "Dialog.IconSize", "20", "24")),
        (
            "Google changed",
            entry("PADDING", "Dialog.LeadingSpace", "16", "20"),
        ),
        (
            "we changed",
            entry("PADDING", "Dialog.LeadingSpace", "12", "24"),
        ),
    ] {
        let report = compare(&sample(), &rows, &[list]).unwrap();
        assert_eq!(report.stale.len(), 1, "{case}");
        assert!(report.failed(), "{case}");
        assert!(report.text(false).contains("no longer applies"), "{case}");
    }
}

#[test]
fn a_file_that_cannot_be_read_is_an_error() {
    let mut tokens = Tokens::default();
    let error = tokens.add("CardTokens.kt", "<html>404</html>").unwrap_err();
    assert!(error.to_string().contains("CardTokens.kt"), "{error}");
    let error = tokens
        .add(
            "CardTokens.kt",
            "internal object CardTokens {\n    val Size\n}",
        )
        .unwrap_err();
    assert!(error.to_string().contains("Size"), "{error}");

    // A row on a value in a new form.
    let mut tokens = sample();
    tokens
        .add(
            "CardTokens.kt",
            "internal object CardTokens {\n    val Size = sizeOf(3)\n}",
        )
        .unwrap();
    let rows = [row("SIZE", Value::number(3.), "Card.Size")];
    let error = compare(&tokens, &rows, &[]).unwrap_err();
    assert!(error.to_string().contains("Card.Size"), "{error}");

    // A reference in a circle.
    tokens
        .add(
            "LoopTokens.kt",
            "internal object LoopTokens {\n    val A = LoopTokens.B\n    val B = LoopTokens.A\n}",
        )
        .unwrap();
    assert!(tokens.value("Loop.A").is_err());

    assert!(Tokens::from_dir(std::path::Path::new("/no/such/folder")).is_err());
}

#[test]
fn the_map_names_each_constant_and_token_once() {
    let rows = map::rows();
    assert!(rows.len() > 300, "{} rows", rows.len());
    let mut seen = std::collections::HashSet::new();
    for row in &rows {
        assert!(
            seen.insert((row.ours, row.token)),
            "{} {}",
            row.ours,
            row.token
        );
        assert_eq!(row.token.matches('.').count(), 1, "{}", row.token);
    }
}

#[test]
fn the_list_of_differences_is_complete() {
    let list = parse_list(include_str!(
        "../../../docs/material-token-differences.json"
    ))
    .unwrap();
    assert_eq!(list.commit.len(), 40);
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    check_list(&root, &list, &map::rows()).unwrap();
}

#[test]
fn a_bad_list_is_an_error() {
    let rows = [row("PADDING", Value::number(16.), "Dialog.LeadingSpace")];
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let text = |place: &str, reason: &str, constant: &str| {
        format!(
            r#"{{"commit":"{}","date":"2026-12-22","differences":[{{"constant":"{constant}","token":"Dialog.LeadingSpace","surface":"16","google":"24","reason":"{reason}","place":"{place}"}}]}}"#,
            "a".repeat(40)
        )
    };
    let result = |json: String| check_list(&root, &parse_list(&json).unwrap(), &rows);
    result(text("docs/verification.md", "Because.", "PADDING")).unwrap();
    result(text("#512", "Because.", "PADDING")).unwrap();
    assert!(result(text("docs/no-such-file.md", "Because.", "PADDING")).is_err());
    assert!(result(text("docs/verification.md", " ", "PADDING")).is_err());
    assert!(result(text("docs/verification.md", "Because.", "OTHER")).is_err());
    assert!(parse_list("{}").is_err());
}

#[test]
fn the_flags_are_read() {
    let parse = |args: &[&str]| Options::parse(args.iter().map(|a| a.to_string()).collect());
    assert!(parse(&["--all"]).unwrap().all);
    let sha = "b".repeat(40);
    assert_eq!(parse(&["--commit", &sha]).unwrap().commit, Some(sha));
    assert_eq!(parse(&["--dir", "x"]).unwrap().dir, Some("x".into()));
    assert!(parse(&["--commit", "main"]).is_err(), "a name can move");
    assert!(parse(&["--commit"]).is_err());
    assert!(parse(&["--dir", "x", "--commit", &"b".repeat(40)]).is_err());
    assert!(parse(&["--what"]).is_err());
}
