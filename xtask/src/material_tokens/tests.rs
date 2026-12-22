//! Small sample files in the form that Google generates. No network.

use super::compare::{compare, Difference, Entry, Outcome};
use super::map::{self, Row};
use super::parse::{Tokens, Value};
use super::{check_list, parse_list, Options};
use crate::workspace::Workspace;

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
        // Each corner counts.
        ("Dialog.SheetShape", Value::Corners([28., 28., 0., 0.])),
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
        "different 3 (intended 1",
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
fn an_entry_that_no_longer_applies_fails_alone() {
    let rows = [row("ICON", Value::number(24.), "Dialog.IconSize")];
    let list = [entry("OTHER", "Dialog.IconSize", "20", "24")];
    let report = compare(&sample(), &rows, &list).unwrap();
    assert_eq!(outcome(&report.rows, "ICON"), &Outcome::Equal);
    assert!(report.failed());
}

#[test]
fn a_token_that_is_gone_fails_alone() {
    let rows = [
        row("ICON", Value::number(24.), "Dialog.IconSize"),
        row("GONE", Value::number(1.), "Dialog.OldSize"),
    ];
    let report = compare(&sample(), &rows, &[]).unwrap();
    assert_eq!(outcome(&report.rows, "ICON"), &Outcome::Equal);
    assert!(report.failed());
}

#[test]
fn corners_are_compared_one_by_one() {
    let top = Value::Corners([28., 28., 0., 0.]);
    let rows = [
        row("ALL", Value::corner(28.), "Dialog.ContainerShape"),
        row("ALL_ON_TOP_ONLY", Value::corner(28.), "Dialog.SheetShape"),
        row("TOP", top, "Dialog.SheetShape"),
    ];
    let report = compare(&sample(), &rows, &[]).unwrap();
    assert_eq!(outcome(&report.rows, "ALL"), &Outcome::Equal);
    assert_eq!(
        outcome(&report.rows, "ALL_ON_TOP_ONLY"),
        &Outcome::Different
    );
    assert_eq!(outcome(&report.rows, "TOP"), &Outcome::Equal);
}

#[test]
fn a_difference_with_a_reason_is_still_counted_as_different() {
    let rows = [row("PADDING", Value::number(16.), "Dialog.LeadingSpace")];
    let list = [entry("PADDING", "Dialog.LeadingSpace", "16", "24")];
    let report = compare(&sample(), &rows, &list).unwrap();
    assert!(!report.failed());
    let text = report.text(false);
    assert!(text.contains("different 1 (intended 1"), "{text}");
    assert!(!text.contains("different 0"), "{text}");
}

#[test]
fn the_map_has_each_pair_that_the_review_named() {
    let rows = map::rows();
    let mut pairs = vec![
        (
            "text_field::BORDER_WIDTH_FOCUSED",
            "FilledTextField.FocusActiveIndicatorHeight",
        ),
        (
            "nav_rail::ITEM_GAP",
            "NavigationRailCollapsed.ItemVerticalSpace",
        ),
        ("app_bar::ACTION_GAP", "AppBar.IconButtonSpace"),
        (
            "time_picker::PERIOD_SELECTOR_HEIGHT",
            "TimeInput.PeriodSelectorContainerHeight",
        ),
        (
            "time_picker::PERIOD_SELECTOR_WIDTH",
            "TimeInput.PeriodSelectorContainerWidth",
        ),
        (
            "time_picker::PERIOD_CORNER_RADIUS",
            "TimeInput.PeriodSelectorContainerShape",
        ),
        (
            "time_picker::DISPLAY_TYPE_ROLE",
            "TimePicker.TimeSelectorLabelTextFont",
        ),
        (
            "time_picker::FIELD_HEIGHT",
            "TimePicker.TimeSelectorContainerHeight",
        ),
        (
            "time_picker::INPUT_WIDTH",
            "TimeInput.TimeFieldContainerWidth",
        ),
        (
            "time_picker::INPUT_WIDTH",
            "TimePicker.TimeSelectorContainerWidth",
        ),
        (
            "time_picker::INPUT_CORNER_RADIUS",
            "TimePicker.TimeSelectorContainerShape",
        ),
        (
            "button::BASELINE_LABEL_PADDING",
            "BaselineButton.TrailingSpace",
        ),
        (
            "button::BASELINE_DISABLED_FILL_ALPHA",
            "BaselineButton.DisabledContainerOpacity",
        ),
        (
            "button::EXPRESSIVE_DISABLED_FILL_ALPHA",
            "FilledButton.DisabledContainerOpacity",
        ),
        (
            "button::EXPRESSIVE_DISABLED_FILL_ALPHA",
            "FilledTonalButton.DisabledContainerOpacity",
        ),
        (
            "button::EXPRESSIVE_DISABLED_FILL_ALPHA",
            "ElevatedButton.DisabledContainerOpacity",
        ),
        (
            "button::EXPRESSIVE_DISABLED_FILL_ALPHA",
            "OutlinedButton.DisabledContainerOpacity",
        ),
        (
            "button::EXPRESSIVE_DISABLED_FILL_ALPHA",
            "TextButton.DisabledContainerOpacity",
        ),
        (
            "chip::PADDING_INLINE_WITH_ICON",
            "Chips.PaddingLeadingWithLeadingIcon",
        ),
    ];
    for token in [
        "Chips.PaddingTrailing",
        "Chips.FilterPaddingLeading",
        "Chips.FilterPaddingTrailing",
        "Chips.InputPaddingLeading",
        "Chips.InputPaddingTrailing",
    ] {
        pairs.push(("chip::PADDING_INLINE", token));
    }
    for (ours, token) in pairs {
        assert!(
            rows.iter().any(|r| r.ours == ours && r.token == token),
            "the map has no row for {ours} / {token}"
        );
    }
}

#[test]
fn the_map_has_the_expressive_pairs_that_differ() {
    let rows = map::rows();
    for (ours, token) in [
        ("chip::CORNER_RADIUS", "Chips.UnselectedShape"),
        ("menu::ITEM_HEIGHT", "SegmentedMenu.Item"),
        ("menu::ICON_SIZE", "SegmentedMenu.ItemLeadingIconSize"),
        ("menu::ICON_SIZE", "SegmentedMenu.ItemTrailingIconSize"),
        (
            "menu::ITEM_PADDING_INLINE",
            "SegmentedMenu.ItemLeadingSpace",
        ),
        (
            "menu::ITEM_PADDING_INLINE",
            "SegmentedMenu.ItemTrailingSpace",
        ),
        ("menu::LABEL_TYPE_ROLE", "SegmentedMenu.ItemLabelTextFont"),
        (
            "menu::SHORTCUT_TYPE_ROLE",
            "SegmentedMenu.ItemTrailingSupportingTextFont",
        ),
        (
            "app_bar::MEDIUM_TITLE_TYPE_ROLE",
            "AppBarMediumFlexible.TitleFont",
        ),
        (
            "app_bar::LARGE_HEIGHT",
            "AppBarLargeFlexible.ContainerHeight",
        ),
        (
            "app_bar::LARGE_TITLE_TYPE_ROLE",
            "AppBarLargeFlexible.TitleFont",
        ),
        (
            "list::LEADING_ICON_SIZE",
            "List.ItemLeadingIconExpressiveSize",
        ),
        (
            "nav_rail::COLLAPSED_WIDTH",
            "NavigationRailCollapsed.ContainerWidth",
        ),
    ] {
        assert!(
            rows.iter().any(|r| r.ours == ours && r.token == token),
            "the map has no row for {ours} / {token}"
        );
    }
}

/// Runs the command on the sample files, with a list of its own.
fn run_on_samples(name: &str, differences: &str) -> anyhow::Result<()> {
    let root = std::env::temp_dir().join(format!("material-tokens-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let tokens = root.join("tokens");
    std::fs::create_dir_all(&tokens).unwrap();
    std::fs::create_dir_all(root.join("docs")).unwrap();
    for (file, text) in [
        ("MeasurementTokens.kt", MEASURES),
        ("ShapeTokens.kt", SHAPES),
        ("ShapeKeyTokens.kt", SHAPE_KEYS),
        ("DialogTokens.kt", DIALOG),
    ] {
        std::fs::write(tokens.join(file), text).unwrap();
    }
    let list = format!(
        r#"{{"commit":"{}","date":"2026-12-22","differences":[{differences}]}}"#,
        "a".repeat(40)
    );
    std::fs::write(root.join("docs/material-token-differences.json"), list).unwrap();
    let ws = Workspace {
        root: root.clone(),
        target: root.join("target"),
    };
    let dir = tokens.to_str().unwrap().to_owned();
    let result = super::run(&ws, vec!["--dir".into(), dir]);
    std::fs::remove_dir_all(&root).unwrap();
    result
}

#[test]
fn the_command_fails_when_the_comparison_fails() {
    let error = run_on_samples("report", "").unwrap_err().to_string();
    assert!(error.contains("do not explain"), "{error}");
}

#[test]
fn the_command_fails_on_a_bad_list() {
    let entry = r#"{"constant":"dialog::ICON_SIZE","token":"Dialog.IconSize","surface":"24","google":"20","reason":"Because.","place":"docs/no-such-file.md"}"#;
    let error = run_on_samples("list", entry).unwrap_err().to_string();
    assert!(error.contains("does not exist"), "{error}");
}

/// Every file of a folder with its content.
fn snapshot(dir: &std::path::Path) -> Vec<(std::path::PathBuf, Vec<u8>)> {
    let mut files = Vec::new();
    let mut folders = vec![dir.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let content = std::fs::read(&path).unwrap();
                files.push((path, content));
            }
        }
    }
    files.sort();
    files
}

/// Git hooks, `git rebase --exec` and linked worktrees set these variables. The
/// fetch test runs again in a process that has them.
#[test]
fn git_variables_do_not_reach_another_repository() {
    let other = std::env::temp_dir().join(format!("material-tokens-other-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&other);
    std::fs::create_dir_all(&other).unwrap();
    let init = std::process::Command::new("git")
        .args(["init", "--quiet"])
        .arg(&other)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .status()
        .unwrap();
    assert!(init.success());
    let before = snapshot(&other);

    let git_dir = other.join(".git");
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "material_tokens::tests::a_fetch_that_was_killed_starts_again",
        ])
        .env("GIT_DIR", &git_dir)
        .env("GIT_WORK_TREE", &other)
        .env("GIT_INDEX_FILE", git_dir.join("index"))
        .env("GIT_OBJECT_DIRECTORY", git_dir.join("objects"))
        .env("GIT_COMMON_DIR", &git_dir)
        .output()
        .unwrap();
    let after = snapshot(&other);
    std::fs::remove_dir_all(&other).unwrap();
    assert!(before == after, "the other repository changed");
    let out = String::from_utf8_lossy(&child.stdout);
    assert!(child.status.success() && out.contains("1 passed"), "{out}");
}

#[test]
fn a_fetch_that_was_killed_starts_again() {
    let root = std::env::temp_dir().join(format!("material-tokens-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let source = root.join("source");
    let folder = source.join(super::FOLDER);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("CardTokens.kt"),
        "internal object CardTokens {}\n",
    )
    .unwrap();
    let git = |dir: &std::path::Path, args: &[&str]| {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args([
                "-c",
                "user.name=test",
                "-c",
                "user.email=test@example.com",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}");
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    };
    git(&source, &["init", "--quiet"]);
    git(&source, &["config", "uploadpack.allowFilter", "true"]);
    git(&source, &["add", "."]);
    git(&source, &["commit", "--quiet", "-m", "tokens"]);
    let commit = git(&source, &["rev-parse", "HEAD"]);

    // What a fetch that was killed leaves behind.
    let checkout = root.join("checkout");
    std::fs::create_dir_all(&checkout).unwrap();
    git(&checkout, &["init", "--quiet"]);
    for lock in ["index.lock", "shallow.lock", "config.lock"] {
        std::fs::write(checkout.join(".git").join(lock), "").unwrap();
    }

    let url = format!("file://{}", source.display());
    let fetched = super::fetch_into(&checkout, &url, &commit);
    let found = fetched.map(|dir| dir.join("CardTokens.kt").is_file());
    std::fs::remove_dir_all(&root).unwrap();
    assert!(found.expect("the next run works"));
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
