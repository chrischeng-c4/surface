//! Any text can be shaped, laid out, measured and queried. Failure messages
//! hold escaped text only.

use crate::cell_grid::{metrics, Rows};
use crate::TextSystem;
use glyphon::cosmic_text::{
    cluster_text, cursor_glyph_opt, fontdb, set_cluster_ends, CacheKeyFlags, Cursor, LayoutGlyph,
    LayoutRun, ShapeGlyph,
};
use std::cell::Cell as ThreadCell;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Once;
use surface::{
    Cell, CellGrid, Color, FontFamily, TextAlignment, TextMeasurer, TextSpan, TextStyle,
};

const SEPARATORS: [char; 5] = ['\u{2029}', '\u{85}', '\u{1c}', '\u{1d}', '\u{1e}'];

fn esc(text: &str) -> String {
    text.escape_unicode().to_string()
}

/// Every query of a label returns a finite position and a character boundary.
fn check_label(system: &mut TextSystem, text: &str, style: &TextStyle, width: Option<f32>) {
    let buffer = system.buffer(text, style, width);
    for run in buffer.layout_runs() {
        for glyph in run.glyphs {
            assert!(run.text.get(glyph.start..glyph.end).is_some(), "range");
            assert!(glyph.x.is_finite() && glyph.w.is_finite(), "position");
        }
    }
    let layout = system.text_layout_styled(text, style, width);
    for y in [-1., 8., 30., 500.] {
        for x in [-5., 0., 7., 33., 1000.] {
            assert!(text.is_char_boundary(layout.hit(x, y)), "hit");
            if let Some(cursor) = buffer.hit(x, y) {
                let line = buffer.lines[cursor.line].text();
                assert!(line.is_char_boundary(cursor.index), "cursor");
            }
        }
    }
    for (at, _) in text.char_indices() {
        let caret = layout.caret(at);
        assert!(caret.x.is_finite() && caret.y.is_finite(), "caret");
        for rect in layout.selection(0..at) {
            assert!(rect.x.is_finite() && rect.width.is_finite(), "selection");
        }
    }
}

/// A label with a paragraph separator is one row, laid out in the direction
/// of its first part.
#[test]
fn paragraph_separators_keep_one_row_in_the_first_direction() {
    let mut system = TextSystem::default();
    let style = TextStyle::new(16.);
    let mut cases = vec![
        ("\u{2029}\u{fee3}".to_string(), false),
        ("\u{fb61}\u{2029}\u{2029}".to_string(), true),
        ("\u{200f}\u{85}\u{2212}".to_string(), true),
        ("\u{10a9d}\u{85}\u{65}".to_string(), true),
    ];
    for separator in SEPARATORS {
        cases.push((format!("abc{separator}\u{5d0}\u{5d1} de"), false));
        cases.push((format!("\u{5d0}\u{5d1}{separator}abc de"), true));
        cases.push((format!("abc{separator}def"), false));
    }
    for (text, rtl) in cases {
        check_label(&mut system, &text, &style, None);
        let buffer = system.buffer(&text, &style, None);
        let runs: Vec<_> = buffer.layout_runs().collect();
        assert_eq!(runs.len(), 1, "{}", esc(&text));
        assert_eq!(runs[0].rtl, rtl, "{}", esc(&text));
        // The text is not lost: every byte belongs to a cluster.
        let layout = system.text_layout_styled(&text, &style, None);
        for at in 0..text.len() {
            assert!(
                layout.clusters.iter().any(|c| c.bytes.contains(&at)),
                "byte {at} of {}",
                esc(&text)
            );
        }
        // A wrapped label and a label with a line break shape too.
        check_label(&mut system, &text, &style, Some(12.));
        check_label(&mut system, &format!("{text}\n{text}"), &style, None);
    }
}

/// Text nested to the last bidi level wraps onto rows of that level.
#[test]
fn deeply_nested_direction_controls_wrap() {
    let mut system = TextSystem::default();
    let style = TextStyle::new(16.);
    let mut text = "\u{202b}".to_string();
    text.push_str(&"\u{202a}\u{202b}".repeat(62));
    text.push_str(&"ab ".repeat(30));
    for width in [1., 40., 90.] {
        check_label(&mut system, &text, &style, Some(width));
    }
}

#[test]
fn a_bad_range_reads_as_an_empty_cluster() {
    let text = "a\u{e9}b";
    let (two, three) = (2, 3);
    assert_eq!(cluster_text(text, three, two), "");
    assert_eq!(cluster_text(text, 0, 9), "");
    assert_eq!(cluster_text(text, two, three), "");
    assert_eq!(cluster_text(text, 1, three), "\u{e9}");
}

#[test]
fn cluster_ends_never_precede_their_start() {
    for rtl in [false, true] {
        for starts in [[0, 6, 3], [6, 0, 3], [3, 6, 0], [0, 3, 6], [6, 3, 0]] {
            let mut glyphs: Vec<_> = starts
                .iter()
                .map(|&start| ShapeGlyph {
                    start,
                    end: 9,
                    x_advance: 0.5,
                    y_advance: 0.,
                    x_offset: 0.,
                    y_offset: 0.,
                    ascent: 1.,
                    descent: 0.,
                    font_monospace_em_width: None,
                    font_id: fontdb::ID::dummy(),
                    glyph_id: 0,
                    color_opt: None,
                    metadata: 0,
                    cache_key_flags: CacheKeyFlags::empty(),
                    metrics_opt: None,
                })
                .collect();
            set_cluster_ends(&mut glyphs, rtl);
            for glyph in &glyphs {
                assert!(glyph.start <= glyph.end, "{starts:?} rtl {rtl}");
            }
        }
    }
}

#[test]
fn a_cursor_inside_a_bad_range_has_a_finite_offset() {
    // A shaped glyph, given a range that reaches past the text.
    let mut system = TextSystem::default();
    let buffer = system.buffer("a", &TextStyle::new(16.), None);
    let run = buffer.layout_runs().next().unwrap();
    let mut glyph: LayoutGlyph = run.glyphs[0].clone();
    glyph.end = 9;
    let glyphs = [glyph];
    let run = LayoutRun {
        glyphs: &glyphs,
        text: "abc",
        ..run
    };
    for index in 0..4 {
        if let Some((_, offset)) = cursor_glyph_opt(&Cursor::new(0, index), &run) {
            assert!(offset.is_finite(), "offset at {index}: {offset}");
        }
    }
}

thread_local!(static QUIET: ThreadCell<bool> = const { ThreadCell::new(false) });

/// Run `check`, and report a failure as the escaped input only.
fn guarded(text: &str, context: &str, check: impl FnOnce()) {
    static HOOK: Once = Once::new();
    HOOK.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if !QUIET.get() {
                previous(info);
            } else if let Some(at) = info.location() {
                eprintln!("failed at {}:{}", at.file(), at.line());
            }
        }));
    });
    QUIET.set(true);
    let result = catch_unwind(AssertUnwindSafe(check));
    QUIET.set(false);
    assert!(result.is_ok(), "{context}: {}", esc(text));
}

/// A small fixed-seed sequence.
struct Seeded(u64);

impl Seeded {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }

    /// Text that repeats a few characters of a wider alphabet.
    fn text(&mut self) -> String {
        const ALPHABET: &str = "ab 1,.!-()\t\n\r\u{b}\u{c}\u{1c}\u{1d}\u{1e}\u{1f}\u{85}\
            \u{a0}\u{ad}\u{301}\u{5d0}\u{606}\u{61c}\u{627}\u{644}\u{660}\u{6f0}\u{915}\
            \u{93f}\u{94d}\u{9cb}\u{e33}\u{f71}\u{1100}\u{1161}\u{200b}\u{200c}\u{200d}\
            \u{200e}\u{200f}\u{2028}\u{2029}\u{202a}\u{202b}\u{202c}\u{202d}\u{202e}\
            \u{2066}\u{2067}\u{2068}\u{2069}\u{20dd}\u{2212}\u{4e2d}\u{fb61}\u{fdff}\
            \u{fe0f}\u{fee3}\u{feff}\u{fffc}\u{10a9d}\u{1f1e6}\u{1f3fb}\u{1f600}\u{e0041}\u{0}";
        let all: Vec<char> = ALPHABET.chars().collect();
        let few: Vec<char> = (0..2 + self.below(5))
            .map(|_| all[self.below(all.len())])
            .collect();
        (0..1 + self.below(20))
            .map(|_| {
                if self.below(2) == 0 {
                    few[self.below(few.len())]
                } else {
                    all[self.below(all.len())]
                }
            })
            .collect()
    }
}

#[test]
fn generated_labels_can_be_queried() {
    let mut system = TextSystem::default();
    let mut seeded = Seeded(0x9e37_79b9_7f4a_7c15);
    for case in 0..600 {
        let text = seeded.text();
        let mut style = TextStyle::new(16.);
        style.letter_spacing = [0., 0., 2., -3.][seeded.below(4)];
        if seeded.below(4) == 0 {
            style.family = FontFamily::Named("monospace".into());
        }
        let width = [None, Some(0.), Some(11.), Some(37.), Some(90.)][seeded.below(5)];
        let align = [TextAlignment::Center, TextAlignment::Right][seeded.below(2)];
        let mid = (0..=text.len() / 2)
            .rev()
            .find(|&at| text.is_char_boundary(at))
            .unwrap_or_default();
        guarded(&text, &format!("case {case}"), || {
            check_label(&mut system, &text, &style, width);
            system.text_layout_aligned_styled(&text, &style, width.unwrap_or(80.), align);
            let spans = [
                TextSpan::new(text[..mid].to_string()),
                TextSpan::new(text[mid..].to_string()),
            ];
            system.measure_spans(&spans, &style, width);
            system.missing_glyphs_styled(&text, &style);
        });
    }
}

#[test]
fn generated_cell_grid_rows_can_be_prepared() {
    let mut system = TextSystem::default();
    let mut rows = Rows::default();
    let mut seeded = Seeded(0x2545_f491_4f6c_dd1d);
    for case in 0..600 {
        let text = seeded.text();
        let cells: Vec<Cell> = text
            .chars()
            .map(|c| Cell::new(c, Color::rgb(255, 255, 255), Color::TRANSPARENT))
            .collect();
        guarded(&text, &format!("case {case}"), || {
            let grid = CellGrid::new(cells.len() as u32, 1, cells).unwrap();
            let (style, cell) = metrics(&mut system, &grid);
            rows.begin_frame();
            rows.prepare(&mut system, &style, cell.width, &grid, 0);
            rows.end_frame();
        });
    }
}
