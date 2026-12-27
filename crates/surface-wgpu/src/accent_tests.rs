//! The accent of a letter is drawn over or under that letter (issue 676).

use crate::cell_grid::{metrics, Rows};
use crate::TextSystem;
use glyphon::cosmic_text::fontdb;
use glyphon::Buffer;
use rustybuzz::test_hooks::letter_and_marks;
use rustybuzz::ttf_parser::GlyphId;
use surface::{Cell, CellFlags, CellGrid, Color, FontFamily, TextSpan, TextStyle, TextWrap};

const LATIN: &[u8] = include_bytes!("../assets/NotoSansCJKtc-Regular-Latin.otf");
const SUBSET: &[u8] = include_bytes!("../assets/NotoSansCJKtc-Subset.otf");

/// Large, so that rounding does not count.
const SIZE: f32 = 100.;

fn systems() -> [(&'static str, TextSystem); 3] {
    [
        ("full", TextSystem::default()),
        ("latin", TextSystem::with_cjk_font(LATIN)),
        ("subset", TextSystem::with_cjk_font(SUBSET)),
    ]
}

struct Glyph {
    line: usize,
    font: fontdb::ID,
    id: u16,
    start: usize,
    end: usize,
    x: f32,
    y: f32,
    w: f32,
    size: f32,
}

fn shaped(system: &mut TextSystem, text: &str, weight: u16) -> (Vec<Glyph>, f32) {
    let style = TextStyle {
        weight,
        family: FontFamily::Default,
        ..TextStyle::new(SIZE)
    };
    let buffer = system.shape_buffer(text, &style, None, None);
    let width = buffer.layout_runs().map(|run| run.line_w).sum();
    (placed(&buffer), width)
}

/// Every glyph of `buffer`, with its offsets applied.
fn placed(buffer: &Buffer) -> Vec<Glyph> {
    buffer
        .layout_runs()
        .flat_map(|run| {
            run.glyphs.iter().map(move |g| Glyph {
                line: run.line_i,
                font: g.font_id,
                id: g.glyph_id,
                start: g.start,
                end: g.end,
                x: g.x + g.x_offset * g.font_size,
                y: g.y_offset * g.font_size,
                w: g.w,
                size: g.font_size,
            })
        })
        .collect()
}

/// Left, bottom, right and top of the ink, from the start of the line and up
/// from the baseline.
fn ink(system: &mut TextSystem, glyph: &Glyph) -> Option<[f32; 4]> {
    let font = system.fonts.get_font(glyph.font).expect("face");
    let face = font.rustybuzz();
    let scale = glyph.size / face.units_per_em() as f32;
    let b = face.glyph_bounding_box(GlyphId(glyph.id))?;
    Some([
        glyph.x + f32::from(b.x_min) * scale,
        glyph.y + f32::from(b.y_min) * scale,
        glyph.x + f32::from(b.x_max) * scale,
        glyph.y + f32::from(b.y_max) * scale,
    ])
}

/// The combining class of the mark of `marks` that `glyph` is. The face may
/// have the letter with some of its marks as one glyph, so the glyphs do not
/// stand for the marks in order.
fn class_of(system: &mut TextSystem, glyph: &Glyph, marks: &[(char, u8)]) -> Option<u8> {
    let font = system.fonts.get_font(glyph.font).expect("face");
    let face = font.rustybuzz();
    marks
        .iter()
        .find(|mark| face.glyph_index(mark.0) == Some(GlyphId(glyph.id)))
        .map(|mark| mark.1)
}

/// What is wrong with `text`, which is one letter with the marks `parts`.
fn fault(system: &mut TextSystem, text: &str, parts: &[(char, u8)], weight: u16) -> Option<String> {
    let (glyphs, width) = shaped(system, text, weight);
    let (letter, marks) = glyphs.split_first()?;
    if marks.is_empty() {
        return None;
    }
    if glyphs.iter().any(|g| g.start != 0 || g.end != text.len()) {
        return Some("more than one step".into());
    }
    if (width - letter.w).abs() > 0.01 {
        return Some(format!("width {width}, letter {}", letter.w));
    }
    let base = ink(system, letter)?;
    for mark in marks {
        let class = class_of(system, mark, parts);
        let m = ink(system, mark)?;
        let center = (m[0] + m[2]) / 2.;
        if center < letter.x || center > letter.x + letter.w {
            return Some(format!("mark at {center}, letter 0..{}", letter.w));
        }
        let middle = (m[1] + m[3]) / 2.;
        let above = matches!(class, Some(228..=230));
        let below = matches!(class, Some(218..=222));
        // A mark above or below stands clear of its letter, but for a little.
        let room = SIZE / 10.;
        if above && (m[1] < base[3] - room || middle <= (base[1] + base[3]) / 2.) {
            return Some(format!(
                "mark above at {middle}, letter {}..{}",
                base[1], base[3]
            ));
        }
        // A cedilla or an ogonek is attached, so it may reach into its letter.
        if class == Some(202) && middle >= (base[1] + base[3]) / 2. {
            return Some(format!(
                "attached mark at {middle}, letter {}..{}",
                base[1], base[3]
            ));
        }
        if below && (m[3] > base[1] + room || middle >= (base[1] + base[3]) / 2.) {
            return Some(format!(
                "mark below at {middle}, letter {}..{}",
                base[1], base[3]
            ));
        }
    }
    None
}

/// Every letter with marks that a bundled face draws, as one character and as
/// the letter and its marks.
fn every_letter(as_marks: bool) {
    let mut faults = Vec::new();
    let mut drawn = 0;
    for (name, mut system) in systems() {
        for weight in [400, 500, 700] {
            for c in (0..=0x10_ffff).filter_map(char::from_u32) {
                let Some((letter, marks)) = letter_and_marks(c) else {
                    continue;
                };
                let whole = shaped(&mut system, &c.to_string(), weight).0;
                if whole.iter().any(|g| g.id == 0) {
                    continue;
                }
                drawn += 1;
                let text = if as_marks {
                    std::iter::once(letter)
                        .chain(marks.iter().map(|m| m.0))
                        .collect()
                } else {
                    c.to_string()
                };
                if let Some(fault) = fault(&mut system, &text, &marks, weight) {
                    faults.push(format!("{name} {weight} U+{:04X} {c}: {fault}", c as u32));
                }
            }
        }
    }
    assert!(drawn > 1000, "only {drawn} letters were drawn");
    let first: Vec<&String> = faults.iter().take(40).collect();
    assert!(faults.is_empty(), "{} faults: {first:#?}", faults.len());
}

#[test]
fn every_letter_with_an_accent_carries_it() {
    every_letter(false);
}

#[test]
fn a_letter_and_its_marks_as_characters_carry_them() {
    every_letter(true);
}

/// The marks of `buffer` whose ink is not over or under their own letter. A
/// mark is a glyph of no width that shares its cluster with a letter before it.
fn loose_marks(system: &mut TextSystem, buffer: &Buffer) -> (usize, Vec<String>) {
    let glyphs = placed(buffer);
    let mut marks = 0;
    let mut loose = Vec::new();
    let mut letter = 0;
    for (at, glyph) in glyphs.iter().enumerate() {
        let base = &glyphs[letter];
        if (glyph.line, glyph.start) != (base.line, base.start) || glyph.w > 0. {
            letter = at;
            continue;
        }
        marks += 1;
        let m = ink(system, glyph).expect("ink of a mark");
        let center = (m[0] + m[2]) / 2.;
        if center < base.x || center > base.x + base.w {
            loose.push(format!("{center} not in {}..{}", base.x, base.x + base.w));
        }
    }
    (marks, loose)
}

/// Letters that the full face takes apart, among others.
const POLISH: &str = "Łódź Ćma Zażółć gęślą jaźń";

fn check(system: &mut TextSystem, what: &str, buffer: &Buffer) {
    let (marks, loose) = loose_marks(system, buffer);
    assert!(marks >= 4, "{what}: {marks} marks");
    assert!(loose.is_empty(), "{what}: {loose:?}");
}

#[test]
fn spans_and_wrapped_text_carry_accents() {
    let mut system = TextSystem::default();
    let style = TextStyle::new(SIZE);
    let spans: Vec<TextSpan> = ["Łódź Ćma ", "Zażółć"]
        .iter()
        .enumerate()
        .map(|(at, text)| TextSpan {
            text: (*text).into(),
            weight: Some(if at == 0 { 400 } else { 700 }),
            italic: false,
            monospace: false,
            color: None,
            link: None,
        })
        .collect();
    let buffer = system.rich_buffer(&spans, &style, Color::rgb(0, 0, 0), None);
    check(&mut system, "spans", &buffer);
    let buffer = system.wrapped_buffer(POLISH, &style, TextWrap::words(), Some(400.), None);
    check(&mut system, "wrapped", &buffer);
}

#[test]
fn grid_cells_carry_accents() {
    let mut system = TextSystem::default();
    for flags in [CellFlags::NONE, CellFlags::BOLD] {
        let cells: Vec<Cell> = POLISH
            .chars()
            .map(|c| Cell::new(c, Color::rgb(220, 220, 220), Color::TRANSPARENT).flags(flags))
            .collect();
        let grid = CellGrid::new(cells.len() as u32, 1, cells).unwrap();
        let (style, cell) = metrics(&mut system, &grid);
        let mut rows = Rows::default();
        rows.begin_frame();
        let key = rows
            .prepare(&mut system, &style, cell.width, &grid, 0)
            .expect("row");
        let mut marks = 0;
        for segment in rows.segments(key) {
            let (found, loose) = loose_marks(&mut system, &segment.buffer);
            marks += found;
            assert!(loose.is_empty(), "{flags:?}: {loose:?}");
        }
        assert!(marks >= 4, "{flags:?}: {marks} marks");
    }
}

#[test]
fn a_mark_that_no_face_has_keeps_its_box() {
    let mut system = TextSystem::default();
    // U+0591 is in no bundled face.
    for text in ["z\u{301}\u{591}", "z\u{591}\u{301}"] {
        let (glyphs, _) = shaped(&mut system, text, 400);
        let boxes: Vec<f32> = glyphs.iter().filter(|g| g.id == 0).map(|g| g.w).collect();
        assert!(!boxes.is_empty(), "{text:?}");
        assert!(boxes.iter().all(|&w| w > 0.), "{text:?}: {boxes:?}");
    }
}

/// An overlay, a mark at the right and a mark over two letters are drawn past
/// their letter on purpose, so the shaper leaves them. A horn is at the upper
/// right of its letter, and the fallback would put it above the letter.
#[test]
fn marks_that_belong_past_their_letter_are_not_placed() {
    use rustybuzz::test_hooks::places_class;
    // U+0338, U+031B, U+0358, U+035C and U+0361.
    for class in [1, 216, 232, 233, 234] {
        assert!(!places_class(class), "class {class}");
    }
    // A cedilla, marks below and above, and the iota below.
    for class in [202, 220, 230, 240] {
        assert!(places_class(class), "class {class}");
    }
}
