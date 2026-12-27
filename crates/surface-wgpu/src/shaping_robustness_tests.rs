//! Any text can be shaped, laid out, measured and queried. Failure messages
//! hold escaped text only.

use crate::cell_grid::{metrics, Rows};
use crate::TextSystem;
use glyphon::cosmic_text::test_hooks::replace_missing;
use glyphon::cosmic_text::{
    cluster_text, cursor_glyph_opt, fontdb, set_cluster_ends, CacheKeyFlags, Cursor, LayoutGlyph,
    LayoutRun, ShapeGlyph,
};
use std::cell::Cell as ThreadCell;
use std::collections::BTreeSet;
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

/// The bundled sans without its layout tables and under another family name.
/// A face like this gets the shaper of each script, also the Indic one.
fn face_without_layout_tables() -> (TextSystem, FontFamily) {
    let mut bytes = include_bytes!("../assets/Tuffy.ttf").to_vec();
    let count = u16::from_be_bytes([bytes[4], bytes[5]]) as usize;
    for record in (0..count).map(|i| 12 + 16 * i) {
        if matches!(&bytes[record..record + 4], b"GSUB" | b"GPOS" | b"morx") {
            bytes[record] = b'z';
        }
    }
    let wide: Vec<u8> = b"Tuffy".iter().flat_map(|b| [0, *b]).collect();
    for at in 0..bytes.len() {
        if bytes[at..].starts_with(b"Tuffy") {
            bytes[at + 4] = b'z';
        } else if bytes[at..].starts_with(&wide) {
            bytes[at + 9] = b'z';
        }
    }
    let mut system = TextSystem::default();
    system.add_font(bytes);
    (system, FontFamily::Named("Tuffz".into()))
}

/// Text that is one syllable of `repeats + 1` consonants.
fn one_syllable(consonant: char, virama: char, repeats: usize) -> String {
    let mut text = consonant.to_string();
    for _ in 0..repeats {
        text.push(virama);
        text.push(consonant);
    }
    text
}

/// Consonant and virama of each script that the Indic shaper takes.
const INDIC: [(char, char); 9] = [
    ('\u{915}', '\u{94d}'),
    ('\u{995}', '\u{9cd}'),
    ('\u{a15}', '\u{a4d}'),
    ('\u{a95}', '\u{acd}'),
    ('\u{b15}', '\u{b4d}'),
    ('\u{b95}', '\u{bcd}'),
    ('\u{c15}', '\u{c4d}'),
    ('\u{c95}', '\u{ccd}'),
    ('\u{d15}', '\u{d4d}'),
];

#[test]
fn a_very_long_syllable_is_measured_and_laid_out() {
    let (mut system, family) = face_without_layout_tables();
    let style = TextStyle {
        family,
        ..TextStyle::new(16.)
    };
    for (consonant, virama) in INDIC {
        // Around the sizes where the shaper counts differently, and far over.
        for repeats in [62, 63, 64, 127, 128, 129, 400] {
            let text = one_syllable(consonant, virama, repeats);
            let (width, height) = system.measure_text(&text, &style, None);
            assert!(width > 0. && height > 0., "{}", consonant.escape_unicode());
            let layout = system.text_layout_styled(&text, &style, Some(200.));
            for cluster in &layout.clusters {
                assert!(text.get(cluster.bytes.clone()).is_some(), "range");
            }
        }
    }
}

#[test]
fn a_very_long_syllable_is_drawn_in_a_grid_row() {
    let (mut system, family) = face_without_layout_tables();
    let ink = Color(220, 220, 220, 255);
    let cell = |c: char| Cell::new(c, ink, Color::TRANSPARENT);
    let (consonant, virama) = INDIC[0];
    // Spread over the cells of one row.
    let spread = vec![cell(consonant).with_extra(virama.to_string()); 200];
    // All in one cell.
    let mut single = vec![cell(' '); 200];
    single[0] = cell(consonant).with_extra(one_syllable(consonant, virama, 200)[3..].to_owned());
    for cells in [spread, single] {
        let grid = CellGrid::new(200, 1, cells)
            .unwrap()
            .font_family(family.clone())
            .font_size(16.);
        let (style, size) = metrics(&mut system, &grid);
        let mut rows = Rows::default();
        rows.begin_frame();
        let key = rows.prepare(&mut system, &style, size.width, &grid, 0);
        rows.end_frame();
        assert!(key.is_some(), "the row is shaped");
    }
}

#[test]
fn a_buffer_gives_any_number_of_ligature_serials() {
    use rustybuzz::test_hooks::ligature_serials;
    // The serial is a byte that goes round and skips zero.
    assert_eq!(ligature_serials(255), 255);
    assert_eq!(ligature_serials(256), 1);
    assert_eq!(ligature_serials(600), 90);
}

#[test]
fn very_long_attachment_chains_are_added_up() {
    use rustybuzz::test_hooks::{finish_offsets, reverse_chain};
    let face = rustybuzz::Face::from_slice(include_bytes!("../assets/Tuffy.ttf"), 0).unwrap();
    let length = 200_000;
    // Every glyph hangs on the next one.
    let mut chains = vec![1i16; length];
    chains[length - 1] = 0;
    let offsets = vec![1i32; length];
    let total = finish_offsets(&face, &chains, &offsets);
    assert_eq!(total[0], length as i32);
    assert_eq!(total[length - 1], 1);
    let (turned, moved) = reverse_chain(&chains, &offsets, 0, length);
    assert_eq!((turned[0], turned[1], turned[length - 1]), (0, -1, -1));
    // Each parent takes what its child had before the child was changed.
    assert_eq!((moved[0], moved[1], moved[2]), (1, -1, -1));
}

#[test]
fn an_attachment_that_is_too_far_is_refused() {
    use rustybuzz::test_hooks::chain;
    assert_eq!(chain(3, 1), Some(-2));
    assert_eq!(chain(1, 3), Some(2));
    assert_eq!(chain(32_767, 0), Some(-32_767));
    assert_eq!(chain(0, 32_767), Some(32_767));
    for (from, to) in [(32_768, 0), (0, 32_768), (70_000, 0)] {
        assert_eq!(chain(from, to), None, "{from} {to}");
    }
}

/// The steps of the watched loops while one label is measured.
fn steps_to_measure(system: &mut TextSystem, text: &str) -> u64 {
    let _ = glyphon::cosmic_text::test_hooks::take_steps();
    system.measure_text(text, &TextStyle::new(14.), None);
    glyphon::cosmic_text::test_hooks::take_steps()
}

fn assert_grows_with_length(system: &mut TextSystem, what: &str, text: impl Fn(usize) -> String) {
    let small = steps_to_measure(system, &text(1_000));
    let large = steps_to_measure(system, &text(4_000));
    assert!(
        large <= 5 * small + 1_000,
        "{what}: {small} steps for 1000, {large} for 4000"
    );
}

fn repeated(unit: &str, length: usize) -> String {
    unit.chars().cycle().take(length).collect()
}

#[test]
fn many_paragraphs_in_one_row_take_steps_that_grow_with_the_length() {
    let mut system = TextSystem::default();
    for separator in SEPARATORS {
        assert_grows_with_length(&mut system, "paragraphs", |length| {
            repeated(&format!("a{separator}"), length)
        });
    }
}

#[test]
fn large_clusters_take_steps_that_grow_with_the_length() {
    let mut system = TextSystem::default();
    for unit in ["\u{301}", "\u{fe0f}", "\u{200d}", "\u{e0067}"] {
        assert_grows_with_length(&mut system, "one cluster", |length| {
            format!("a{}", repeated(unit, length))
        });
    }
}

#[test]
fn characters_without_a_glyph_take_steps_that_grow_with_the_length() {
    let mut system = TextSystem::default();
    for unit in ["\u{e000}", "a\u{e000}", "\u{5d0}", "a\u{1}"] {
        assert_grows_with_length(&mut system, "no glyph", |length| repeated(unit, length));
    }
}

#[test]
fn many_marks_on_one_base_take_steps_that_grow_with_their_number() {
    use rustybuzz::test_hooks::finish_marks;
    let face = rustybuzz::Face::from_slice(include_bytes!("../assets/Tuffy.ttf"), 0).unwrap();
    for forward in [true, false] {
        let (_, small) = finish_marks(&face, 1_000, forward);
        let (offset, large) = finish_marks(&face, 4_000, forward);
        assert!(large <= 5 * small + 1_000, "{small} then {large}");
        // Each mark steps back over the advances up to its base.
        let advance = |at: usize| (1 + (at % 3) as i32, (at % 2) as i32);
        let expected = if forward {
            (0..4_000).fold((7, 0), |(x, y), at| (x - advance(at).0, y - advance(at).1))
        } else {
            (1..=4_000).fold((7, 0), |(x, y), at| (x + advance(at).0, y + advance(at).1))
        };
        assert_eq!(offset, expected, "forward {forward}");
    }
}

/// A glyph with a cluster and a number, and nothing else.
fn plain_glyph(start: usize, end: usize, glyph_id: u16) -> ShapeGlyph {
    ShapeGlyph {
        start,
        end,
        x_advance: 0.,
        y_advance: 0.,
        x_offset: 0.,
        y_offset: 0.,
        ascent: 0.,
        descent: 0.,
        font_monospace_em_width: None,
        font_id: fontdb::ID::dummy(),
        glyph_id,
        color_opt: None,
        metadata: 0,
        cache_key_flags: CacheKeyFlags::empty(),
        metrics_opt: None,
    }
}

/// The replacement of missing clusters as it was written first: easy to read,
/// and slow for a long run.
fn replace_one_by_one(
    glyphs: &mut Vec<ShapeGlyph>,
    glyph_start: usize,
    mut fallback: Vec<ShapeGlyph>,
    missing: &mut BTreeSet<usize>,
    fb_missing: &BTreeSet<usize>,
) {
    let mut fb_i = 0;
    while fb_i < fallback.len() {
        let (start, end) = (fallback[fb_i].start, fallback[fb_i].end);
        if !missing.contains(&start) || fb_missing.contains(&start) {
            fb_i += 1;
            continue;
        }
        missing.retain(|&at| at < start || at >= end);
        let lies_in = |g: &ShapeGlyph| g.start >= start && g.end <= end;
        let mut i = glyph_start;
        while i < glyphs.len() && !lies_in(&glyphs[i]) {
            i += 1;
        }
        while i < glyphs.len() && lies_in(&glyphs[i]) {
            glyphs.remove(i);
        }
        while fb_i < fallback.len() && lies_in(&fallback[fb_i]) {
            glyphs.insert(i, fallback.remove(fb_i));
            i += 1;
        }
    }
}

#[test]
fn missing_clusters_are_replaced_as_one_by_one() {
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    let mut below = move |n: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % n as u64) as usize
    };
    let glyph = plain_glyph;
    let seen = |glyphs: &[ShapeGlyph]| -> Vec<(usize, usize, u16)> {
        glyphs
            .iter()
            .map(|g| (g.start, g.end, g.glyph_id))
            .collect()
    };
    let mut id = 0u16;
    for round in 0..20_000 {
        // Mostly short lists, and some longer than those changed in place.
        let long = round % 10 == 0;
        let length = 1 + below(if long { 120 } else { 12 });
        // Clusters in text order, in reverse order, or in no order.
        let order = below(3);
        let mut run = |below: &mut dyn FnMut(usize) -> usize| {
            let count = below(if long { 100 } else { 14 });
            let mut ranges: Vec<(usize, usize)> = (0..count)
                .map(|_| {
                    let start = below(length);
                    (start, start + 1 + below((length - start).min(4)))
                })
                .collect();
            if order < 2 {
                ranges.sort_unstable();
            }
            if order == 1 {
                ranges.reverse();
            }
            ranges
                .into_iter()
                .map(|(start, end)| {
                    id = id.wrapping_add(1);
                    glyph(start, end, id)
                })
                .collect::<Vec<_>>()
        };
        let mut glyphs = run(&mut below);
        let glyph_start = below(glyphs.len() + 1);
        let wanted = below(if long { 80 } else { 8 });
        let mut missing: Vec<usize> = (0..wanted).map(|_| below(length)).collect();
        let mut expected = glyphs.clone();
        let mut expected_missing: BTreeSet<usize> = missing.iter().copied().collect();
        // Two faces one after the other.
        for _ in 0..2 {
            let fallback = run(&mut below);
            let fb_missing: BTreeSet<usize> = (0..below(3)).map(|_| below(length)).collect();
            replace_missing(
                &mut glyphs,
                glyph_start,
                fallback.clone(),
                &mut missing,
                &fb_missing.iter().copied().collect::<Vec<_>>(),
            );
            replace_one_by_one(
                &mut expected,
                glyph_start,
                fallback,
                &mut expected_missing,
                &fb_missing,
            );
            assert_eq!(seen(&glyphs), seen(&expected), "round {round}");
            let left: BTreeSet<usize> = missing.iter().copied().collect();
            assert_eq!(left, expected_missing, "round {round}");
        }
    }
}

#[test]
fn a_long_run_of_marks_is_shaped_in_steps_that_grow_with_its_length() {
    let face = rustybuzz::Face::from_slice(include_bytes!("../assets/Tuffy.ttf"), 0).unwrap();
    let steps = |unit: &str, length: usize| {
        let mut buffer = rustybuzz::UnicodeBuffer::new();
        buffer.push_str(&format!("a{}", repeated(unit, length)));
        buffer.guess_segment_properties();
        rustybuzz::test_hooks::work(&rustybuzz::shape(&face, &[], buffer))
    };
    let attaching =
        rustybuzz::Face::from_slice(include_bytes!("../assets/NotoSansCJKtc-Regular.otf"), 0)
            .unwrap();
    // A face that attaches marks looks for their base.
    let attach_steps = |length: usize| {
        let mut buffer = rustybuzz::UnicodeBuffer::new();
        buffer.push_str(&format!("a{}", repeated("\u{301}", length)));
        buffer.guess_segment_properties();
        rustybuzz::test_hooks::work(&rustybuzz::shape(&attaching, &[], buffer))
    };
    let (small, large) = (attach_steps(1_000), attach_steps(4_000));
    assert!(
        large <= 5 * small + 1_000,
        "attaching: {small} steps for 1000, {large} for 4000"
    );
    // Marks with no base before them.
    let baseless = |length: usize| {
        let mut buffer = rustybuzz::UnicodeBuffer::new();
        buffer.push_str(&repeated("\u{301}", length));
        buffer.guess_segment_properties();
        rustybuzz::test_hooks::work(&rustybuzz::shape(&attaching, &[], buffer))
    };
    let (small, large) = (baseless(1_000), baseless(4_000));
    assert!(
        large <= 5 * small + 1_000,
        "no base: {small} steps for 1000, {large} for 4000"
    );
    // Marks in the wrong order, which are sorted, and ones with nothing to
    // kern with after them.
    for unit in ["\u{301}\u{323}", "\u{fe0f}", "\u{301}"] {
        let (small, large) = (steps(unit, 1_000), steps(unit, 4_000));
        assert!(
            large <= 5 * small + 1_000,
            "{unit:?}: {small} steps for 1000, {large} for 4000"
        );
    }
}

/// Tuffy with `table` under `tag`, in place of its `morx` table.
fn tuffy_with(tag: &[u8; 4], table: &[u8]) -> Vec<u8> {
    let mut data = include_bytes!("../assets/Tuffy.ttf").to_vec();
    while !data.len().is_multiple_of(4) {
        data.push(0);
    }
    let at = data.len();
    data.extend(table);
    let tables = usize::from(u16::from_be_bytes([data[4], data[5]]));
    let record = (0..tables)
        .map(|index| 12 + index * 16)
        .find(|&record| &data[record..record + 4] == b"morx")
        .unwrap();
    data[record..record + 4].copy_from_slice(tag);
    data[record + 8..record + 12].copy_from_slice(&(at as u32).to_be_bytes());
    data[record + 12..record + 16].copy_from_slice(&(table.len() as u32).to_be_bytes());
    data
}

fn words(values: &[u16]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_be_bytes()).collect()
}

fn longs(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_be_bytes()).collect()
}

fn tuffy_glyph(character: char) -> u16 {
    let face = rustybuzz::Face::from_slice(include_bytes!("../assets/Tuffy.ttf"), 0).unwrap();
    face.glyph_index(character).unwrap().0
}

/// Tuffy with a `kerx` table of one pair.
fn face_with_a_kerx_table() -> Vec<u8> {
    // Version 2, one subtable of 34 bytes in format 0, with one pair.
    let mut table = words(&[2, 0]);
    table.extend(longs(&[1, 34, 0, 0, 1, 6, 0, 0]));
    table.extend(words(&[1, 2, 10]));
    tuffy_with(b"kerx", &table)
}

/// A `GPOS` table with one lookup of one subtable under `feature`.
fn gpos(feature: &[u8; 4], kind: u16, flags: u16, subtable: &[u8]) -> Vec<u8> {
    // The header, then the script list at 10, the feature list at 30 and the
    // lookup list at 44.
    let mut table = words(&[1, 0, 10, 30, 44]);
    table.extend(words(&[1]));
    table.extend(b"DFLT");
    table.extend(words(&[8, 4, 0, 0, 0xffff, 1, 0]));
    table.extend(words(&[1]));
    table.extend(feature);
    table.extend(words(&[8, 0, 1, 0]));
    table.extend(words(&[1, 4, kind, flags, 1, 8]));
    table.extend(subtable);
    table
}

/// Where the last glyph of `text` is put, from its pen position.
fn last_offset(data: &[u8], text: &str) -> (i32, i32) {
    let face = rustybuzz::Face::from_slice(data, 0).unwrap();
    let mut buffer = rustybuzz::UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.guess_segment_properties();
    let shaped = rustybuzz::shape(&face, &[], buffer);
    let last = shaped.glyph_positions().last().unwrap();
    (last.x_offset, last.y_offset)
}

#[test]
fn a_mark_is_not_attached_to_a_base_too_far_before_it() {
    // One base, one mark, one class: the anchors are 400 to the side and 700
    // up from each other.
    let mut subtable = words(&[1, 12, 18, 1, 24, 36]);
    subtable.extend(words(&[1, 1, tuffy_glyph('\u{301}')]));
    subtable.extend(words(&[1, 1, tuffy_glyph('q')]));
    subtable.extend(words(&[1, 0, 6, 1, 100, 0]));
    subtable.extend(words(&[1, 4, 1, 500, 700]));
    let data = tuffy_with(b"GPOS", &gpos(b"mark", 4, 0, &subtable));
    let marks = |count: usize| format!("q{}", "\u{301}".repeat(count));
    assert_eq!(last_offset(&data, &marks(32_767)).1, 700);
    assert_eq!(last_offset(&data, &marks(32_768)), (0, 0));
}

#[test]
fn glyphs_too_far_apart_are_not_joined() {
    // One glyph with an entry and an exit, 100 apart in height. Marks between
    // two of them are passed over.
    let mut subtable = words(&[1, 10, 1, 16, 22]);
    subtable.extend(words(&[1, 1, tuffy_glyph('q')]));
    subtable.extend(words(&[1, 0, 0]));
    subtable.extend(words(&[1, 500, 100]));
    let data = tuffy_with(b"GPOS", &gpos(b"curs", 3, 8, &subtable));
    let joined = |marks: usize| {
        let text = format!("q{}q", "\u{301}".repeat(marks));
        last_offset(&data, &text).1
    };
    assert_ne!(joined(10), 0);
    assert_eq!(joined(33_000), 0);
}

#[test]
fn a_kerx_attachment_too_far_back_is_not_made() {
    let (first, second) = (tuffy_glyph('q'), tuffy_glyph('b'));
    let (low, high) = (first.min(second), first.max(second));
    // Classes: `q` is 4 and sets the mark, `b` is 5 and attaches to it.
    let mut classes = words(&[8, low, high - low + 1]);
    classes.extend(words(
        &(low..=high)
            .map(|glyph| match glyph {
                _ if glyph == first => 4,
                _ if glyph == second => 5,
                _ => 1,
            })
            .collect::<Vec<_>>(),
    ));
    while !classes.len().is_multiple_of(4) {
        classes.push(0);
    }
    let states = words(&[0, 0, 0, 0, 1, 2, 0, 0, 0, 0, 1, 2]);
    let entries = words(&[0, 0, 0xffff, 0, 0x8000, 0xffff, 0, 0, 0]);
    let states_at = 20 + classes.len() as u32;
    let entries_at = states_at + states.len() as u32;
    let end = entries_at + entries.len() as u32;
    let mut subtable = longs(&[6, 20, states_at, entries_at, (1 << 30) | end]);
    subtable.extend(classes);
    subtable.extend(states);
    subtable.extend(entries);
    subtable.extend(words(&[0, 0]));
    let mut table = words(&[2, 0]);
    table.extend(longs(&[1, 12 + subtable.len() as u32, 4, 0]));
    table.extend(subtable);
    let data = tuffy_with(b"kerx", &table);
    let attached = |between: usize| {
        let text = format!("q{}b", "c".repeat(between));
        last_offset(&data, &text).0
    };
    assert_ne!(attached(10), 0);
    // Cut to 16 bits, this distance would point a few glyphs back.
    assert_eq!(attached(65_540), 0);
}

#[test]
fn a_selector_without_a_glyph_is_shaped_under_morx() {
    // One subtable that replaces one glyph by itself, wherever it is.
    let glyph = tuffy_glyph('q');
    let mut table = words(&[2, 0]);
    table.extend(longs(&[1, 1, 36, 0, 1, 20, 4, 1]));
    table.extend(words(&[8, glyph, 1, glyph]));
    let data = tuffy_with(b"morx", &table);
    let face = rustybuzz::Face::from_slice(&data, 0).unwrap();
    assert!(face.tables().morx.is_some());
    for text in [
        "q\u{301}\u{e0100}",
        "a\u{301}\u{e0100}",
        "q\u{fe00}\u{e0100}",
    ] {
        last_offset(&data, text);
    }
}

#[test]
fn long_text_and_merged_clusters_take_steps_that_grow_with_the_length() {
    let data = face_with_a_kerx_table();
    let face = rustybuzz::Face::from_slice(&data, 0).unwrap();
    assert!(face.tables().kerx.is_some());
    let kerned = |length: usize| {
        let mut buffer = rustybuzz::UnicodeBuffer::new();
        buffer.push_str(&repeated("abcde", length));
        buffer.guess_segment_properties();
        rustybuzz::test_hooks::work(&rustybuzz::shape(&face, &[], buffer))
    };
    for (what, steps) in [
        ("kerx", &kerned as &dyn Fn(usize) -> usize),
        ("merged", &rustybuzz::test_hooks::merge_out),
    ] {
        let (small, large) = (steps(1_000), steps(4_000));
        assert!(
            large <= 5 * small + 1_000,
            "{what}: {small} steps for 1000, {large} for 4000"
        );
    }
}

#[test]
fn a_mark_takes_no_base_from_another_syllable() {
    use rustybuzz::test_hooks::bases_in_syllables;
    let face = rustybuzz::Face::from_slice(include_bytes!("../assets/Tuffy.ttf"), 0).unwrap();
    assert_eq!(
        bases_in_syllables(&face, &[1, 1, 2, 2]),
        [Some(0), None, None]
    );
}

#[test]
fn a_ligature_of_ligatures_counts_more_components_than_a_byte() {
    let (part, middle, whole) = (tuffy_glyph('q'), tuffy_glyph('b'), tuffy_glyph('c'));
    // Fifteen glyphs make one, and eighteen of those make another.
    let ligature = |from: u16, to: u16, count: u16| {
        let mut subtable = words(&[1, 8, 1, 14]);
        subtable.extend(words(&[1, 1, from]));
        subtable.extend(words(&[1, 4, to, count]));
        subtable.extend(words(&vec![from; usize::from(count) - 1]));
        subtable
    };
    let (first, second) = (ligature(part, middle, 15), ligature(middle, whole, 18));
    let lookup = |subtable: &[u8]| {
        let mut table = words(&[4, 0, 1, 8]);
        table.extend(subtable);
        table
    };
    let (first, second) = (lookup(&first), lookup(&second));
    // The header, the script list at 10, the feature list at 30 and the
    // lookup list, of two lookups, at 46.
    let mut table = words(&[1, 0, 10, 30, 46]);
    table.extend(words(&[1]));
    table.extend(b"DFLT");
    table.extend(words(&[8, 4, 0, 0, 0xffff, 1, 0]));
    table.extend(words(&[1]));
    table.extend(b"liga");
    table.extend(words(&[8, 0, 2, 0, 1]));
    table.extend(words(&[2, 6, 6 + first.len() as u16]));
    table.extend(first);
    table.extend(second);
    let data = tuffy_with(b"GSUB", &table);
    let face = rustybuzz::Face::from_slice(&data, 0).unwrap();
    let mut buffer = rustybuzz::UnicodeBuffer::new();
    buffer.push_str(&"q".repeat(270));
    buffer.guess_segment_properties();
    let shaped = rustybuzz::shape(&face, &[], buffer);
    let glyphs: Vec<u32> = shaped.glyph_infos().iter().map(|g| g.glyph_id).collect();
    assert_eq!(glyphs, [u32::from(whole)]);
}

#[test]
fn merging_in_one_cluster_takes_steps_that_grow_with_its_length() {
    use rustybuzz::test_hooks::merge_in;
    let (small, large) = (merge_in(1_000), merge_in(4_000));
    assert!(large <= 5 * small + 1_000, "{small} then {large}");
}

#[test]
fn a_run_of_thai_or_lao_vowels_is_shaped_in_steps_that_grow_with_its_length() {
    // A face without `morx`, so that the shaper of the script runs.
    let face =
        rustybuzz::Face::from_slice(include_bytes!("../assets/NotoSansCJKtc-Regular.otf"), 0)
            .unwrap();
    for (base, mark) in [
        ("\u{e01}", "\u{e33}"),
        ("\u{e81}", "\u{eb3}"),
        // A face with no Thai `GSUB` places each of these marks itself.
        ("\u{e01}", "\u{e34}"),
    ] {
        let steps = |length: usize| {
            let mut buffer = rustybuzz::UnicodeBuffer::new();
            buffer.push_str(&format!("{base}{}", repeated(mark, length)));
            buffer.guess_segment_properties();
            rustybuzz::test_hooks::work(&rustybuzz::shape(&face, &[], buffer))
        };
        let (small, large) = (steps(1_000), steps(4_000));
        assert!(
            large <= 5 * small + 1_000,
            "{mark:?}: {small} steps for 1000, {large} for 4000"
        );
    }
}

#[test]
fn a_base_kept_within_a_syllable_is_not_used_by_a_later_search() {
    let face = rustybuzz::Face::from_slice(include_bytes!("../assets/Tuffy.ttf"), 0).unwrap();
    let base = rustybuzz::test_hooks::base_after_syllables(&face, &[1, 1, 2, 2]);
    assert_eq!(base, Some(0));
}

#[test]
fn a_long_list_of_missing_clusters_is_replaced_in_steps_that_grow_with_it() {
    use glyphon::cosmic_text::test_hooks::take_steps;
    let steps = |length: usize| {
        // Each cluster is one glyph, missing here and not in the fallback.
        let glyphs = |id: u16| -> Vec<ShapeGlyph> {
            (0..length).map(|at| plain_glyph(at, at + 1, id)).collect()
        };
        let mut list = glyphs(1);
        let mut missing: Vec<usize> = (0..length).collect();
        let _ = take_steps();
        replace_missing(&mut list, 0, glyphs(2), &mut missing, &[]);
        let steps = take_steps();
        assert!(missing.is_empty());
        assert!(list.len() == length && list.iter().all(|g| g.glyph_id == 2));
        steps
    };
    let (small, large) = (steps(1_000), steps(4_000));
    assert!(large <= 5 * small + 1_000, "{small} then {large}");
}
