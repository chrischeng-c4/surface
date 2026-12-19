//! Shaped glyphs follow their source order, and each glyph range is a valid
//! slice of the source. Failure messages hold escaped text only.

use crate::cell_grid::{metrics, Rows};
use crate::TextSystem;
use glyphon::cosmic_text::Cursor;
use glyphon::Buffer;
use surface::{Cell, CellGrid, Color, TextMeasurer, TextSpan, TextStyle};

/// Characters of right-to-left scripts that have no direction of their own.
const NEUTRALS: &[char] = &[
    '\u{606}', '\u{60e}', '\u{66a}', '\u{6de}', '\u{6e9}', '\u{fb29}', '\u{fd40}', '\u{fd47}',
    '\u{fd4f}', '\u{fdcf}', '\u{fdfd}', '\u{fdfe}', '\u{fdff}',
];
const MARKS: &[char] = &['!', '.', ',', ':', ';', '?', '-', '(', ')', '/', '"'];

fn esc(text: &str) -> String {
    text.escape_unicode().to_string()
}

/// Lengths 2 to 7, alone and between normal text.
fn cases() -> Vec<String> {
    let mut cases = Vec::new();
    for (index, &first) in NEUTRALS.iter().enumerate() {
        for length in 2..=7 {
            let mark = MARKS[(index + length) % MARKS.len()];
            let same: String = std::iter::once(first)
                .chain(std::iter::repeat_n(mark, length - 1))
                .collect();
            let mixed: String = std::iter::once(first)
                .chain((1..length).map(|i| MARKS[(index + i) % MARKS.len()]))
                .collect();
            for text in [same, mixed] {
                cases.push(format!("ab {text} cd"));
                cases.push(text);
            }
        }
    }
    for &mark in MARKS {
        cases.push(format!("\u{fdff}{mark}{mark}"));
    }
    cases
}

/// Check a buffer of left-to-right lines, each with its glyphs in source order.
fn check_buffer(buffer: &Buffer, context: &str) {
    for run in buffer.layout_runs() {
        let mut previous = 0;
        for glyph in run.glyphs {
            assert!(
                run.text.get(glyph.start..glyph.end).is_some(),
                "range {}..{} of {}: {context}",
                glyph.start,
                glyph.end,
                esc(run.text)
            );
            assert!(
                glyph.start >= previous,
                "glyph order at {}: {}: {context}",
                glyph.start,
                esc(run.text)
            );
            previous = glyph.start;
        }
    }
}

#[test]
fn labels_keep_source_order() {
    let mut system = TextSystem::default();
    let style = TextStyle::new(16.);
    for text in cases() {
        let buffer = system.buffer(&text, &style, None);
        check_buffer(&buffer, "label");
    }
}

#[test]
fn selection_and_hit_testing_return_character_boundaries() {
    let mut system = TextSystem::default();
    let style = TextStyle::new(16.);
    for text in cases() {
        let layout = system.text_layout_styled(&text, &style, None);
        for cluster in &layout.clusters {
            assert!(text.get(cluster.bytes.clone()).is_some(), "{}", esc(&text));
        }
        let (width, height) = system.measure_text(&text, &style, None);
        let spans = [TextSpan::new(text.clone())];
        assert_eq!(system.measure_spans(&spans, &style, None).1, height);
        let buffer = system.buffer(&text, &style, None);
        let mut x = -2.;
        while x <= width + 2. {
            let byte = layout.hit(x, height / 2.);
            assert!(text.is_char_boundary(byte), "hit {byte}: {}", esc(&text));
            let cursor: Option<Cursor> = buffer.hit(x, height / 2.);
            let index = cursor.map_or(0, |cursor| cursor.index);
            assert!(
                text.is_char_boundary(index),
                "cursor {index}: {}",
                esc(&text)
            );
            x += 3.;
        }
        for (start, c) in text.char_indices() {
            let rects = layout.selection(start..start + c.len_utf8());
            assert!(!rects.is_empty(), "selection {start}: {}", esc(&text));
        }
    }
}

fn check_row(rows: &mut Rows, system: &mut TextSystem, text: &str) {
    let cells: Vec<Cell> = text
        .chars()
        .map(|c| Cell::new(c, Color::rgb(255, 255, 255), Color::TRANSPARENT))
        .collect();
    let grid = CellGrid::new(cells.len() as u32, 1, cells).unwrap();
    let (style, cell) = metrics(system, &grid);
    rows.begin_frame();
    let key = rows.prepare(system, &style, cell.width, &grid, 0);
    rows.end_frame();
    for segment in rows.segments(key.expect("the row has glyphs")) {
        check_buffer(&segment.buffer, "cell grid");
    }
}

#[test]
fn cell_grid_rows_keep_source_order() {
    let mut system = TextSystem::default();
    let mut rows = Rows::default();
    for text in cases() {
        check_row(&mut rows, &mut system, &text);
    }
}

/// Every character of the right-to-left blocks, one per line.
#[test]
fn every_right_to_left_block_character_keeps_source_order() {
    let mut system = TextSystem::default();
    let style = TextStyle::new(16.);
    let characters: Vec<char> = [
        0x590..=0x8ff,
        0xfb1d..=0xfdff,
        0xfe70..=0xfefc,
        0x10d00..=0x10d3f,
        0x1ee00..=0x1eeff,
    ]
    .into_iter()
    .flatten()
    .filter_map(char::from_u32)
    .filter(|c| !c.is_control() && !c.is_whitespace())
    .collect();
    for chunk in characters.chunks(128) {
        let text: Vec<String> = chunk
            .iter()
            .flat_map(|c| [format!("a {c}!!"), format!("a {c}\u{fe0f}.. b")])
            .collect();
        let buffer = system.buffer(&text.join("\n"), &style, None);
        check_buffer(&buffer, "sweep");
    }
}

/// Left-to-right text under an override is laid out right to left.
#[test]
fn overridden_text_is_in_reverse_source_order() {
    let mut system = TextSystem::default();
    let style = TextStyle::new(16.);
    for body in ["ab", "abc", "abcd", "abc!!", "abcdefg"] {
        let text = format!("\u{202e}{body}");
        let layout = system.text_layout_styled(&text, &style, None);
        let mut visible: Vec<_> = layout
            .clusters
            .iter()
            .filter(|cluster| cluster.bytes.start >= 3)
            .collect();
        visible.sort_by(|a, b| a.bounds.x.total_cmp(&b.bounds.x));
        let drawn: Vec<usize> = visible.iter().map(|cluster| cluster.bytes.start).collect();
        let expected: Vec<usize> = (0..body.len()).rev().map(|i| i + 3).collect();
        assert_eq!(drawn, expected, "{}", esc(&text));
    }
}

/// Marks stay with their base when a run is turned to the script's direction.
#[test]
fn marks_stay_with_their_base_in_overridden_text() {
    let mut system = TextSystem::default();
    let style = TextStyle::new(16.);
    for body in ["a\u{301}b", "a\u{301}bc", "ab\u{301}cd\u{301}"] {
        let text = format!("\u{202d}\u{606}{body}");
        check_buffer(&system.buffer(&text, &style, None), "override");
        let text = format!("\u{202e}{body}");
        let layout = system.text_layout_styled(&text, &style, None);
        for cluster in &layout.clusters {
            assert!(text.get(cluster.bytes.clone()).is_some(), "{}", esc(&text));
        }
    }
}
