//! A face that an application adds does not take over default text (issue
//! 670). The test faces are bundled faces under other names, at weight 400
//! unless a test says otherwise.

use crate::cell_grid::{metrics, Rows};
use crate::TextSystem;
use glyphon::cosmic_text::fontdb;
use glyphon::Buffer;
use std::collections::BTreeSet;
use surface::{Cell, CellFlags, CellGrid, Color, FontFamily, TextSpan, TextStyle, TextWrap};

/// Latin, digits and marks: the faces of a fallback list have them.
const TUFFY: &[u8] = include_bytes!("../assets/Tuffy.ttf");
/// Latin and Traditional Chinese, so a face made from it can also take over
/// Chinese text.
const CJK_SUBSET: &[u8] = include_bytes!("../assets/NotoSansCJKtc-Medium-Subset.otf");
const LATIN_ONLY: &[u8] = include_bytes!("../assets/NotoSansCJKtc-Regular-Latin.otf");

const SAMPLES: [&str; 4] = [
    "iiiiiiiiii mmmmmmmmmm",
    "Hello, world! 0123 {}[]",
    "繁體中文測試 Surface",
    "\u{3a9}\u{3bc} \u{416} \u{3042}\u{30a2} \u{d55c} \u{2713}\u{2192}",
];

fn word(bytes: &[u8], at: usize) -> usize {
    u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize
}

/// The record of a table in the table directory.
fn record(bytes: &[u8], tag: &[u8; 4]) -> usize {
    let count = usize::from(u16::from_be_bytes([bytes[4], bytes[5]]));
    (0..count)
        .map(|i| 12 + 16 * i)
        .find(|&record| &bytes[record..record + 4] == tag)
        .expect("font table")
}

/// `source` under the family name `family`, with the weight `weight`.
fn face(source: &[u8], family: &str, weight: u16, italic: bool) -> Vec<u8> {
    let mut bytes = source.to_vec();
    let os2 = word(&bytes, record(&bytes, b"OS/2") + 8);
    bytes[os2 + 4..os2 + 6].copy_from_slice(&weight.to_be_bytes());
    if italic {
        // fsSelection: set ITALIC, clear REGULAR.
        bytes[os2 + 63] = bytes[os2 + 63] & !0x40 | 0x01;
    }
    // A name table with the family, full and PostScript names.
    let post_script: String = family.chars().filter(|c| c.is_ascii_graphic()).collect();
    let names = [(1u16, family), (4, family), (6, post_script.as_str())];
    let mut records = Vec::new();
    let mut strings = Vec::new();
    for (id, name) in names {
        let wide: Vec<u8> = name.encode_utf16().flat_map(u16::to_be_bytes).collect();
        // Windows, Unicode BMP, English (United States).
        for field in [3, 1, 0x409, id, wide.len() as u16, strings.len() as u16] {
            records.extend(field.to_be_bytes());
        }
        strings.extend(wide);
    }
    let header = [0, names.len() as u16, 6 + records.len() as u16];
    let mut table: Vec<u8> = header.into_iter().flat_map(u16::to_be_bytes).collect();
    table.extend(records);
    table.extend(strings);
    while !bytes.len().is_multiple_of(4) {
        bytes.push(0);
    }
    let name = record(&bytes, b"name");
    let offset = bytes.len() as u32;
    bytes[name + 8..name + 12].copy_from_slice(&offset.to_be_bytes());
    bytes[name + 12..name + 16].copy_from_slice(&(table.len() as u32).to_be_bytes());
    bytes.extend(table);
    bytes
}

/// Every family name in the fallback lists of all platforms.
fn fallback_names() -> BTreeSet<&'static str> {
    let lists = [
        include_str!("../../../third-party/cosmic-text/src/font/fallback/macos.rs"),
        include_str!("../../../third-party/cosmic-text/src/font/fallback/unix.rs"),
        include_str!("../../../third-party/cosmic-text/src/font/fallback/windows.rs"),
    ];
    let names: BTreeSet<_> = lists
        .iter()
        .flat_map(|list| list.lines())
        .filter(|line| !line.trim_start().starts_with("//"))
        .flat_map(|line| line.split('"').skip(1).step_by(2))
        // Locale codes are not family names.
        .filter(|name| !matches!(*name, "" | "ja" | "ko" | "zh-HK" | "zh-TW"))
        .collect();
    for name in [
        "Menlo",
        "Apple Symbols",
        "DejaVu Sans",
        "Segoe UI",
        "PingFang TC",
    ] {
        assert!(names.contains(name), "{name} is in a list");
    }
    names
}

fn styled(weight: u16, family: FontFamily) -> TextStyle {
    TextStyle {
        weight,
        family,
        ..TextStyle::new(16.)
    }
}

type Glyphs = Vec<(usize, fontdb::ID, u16, u32, u32, usize, usize)>;

/// Every glyph of a buffer: row, face, glyph, position, advance and cluster.
fn glyphs(buffer: &Buffer) -> Glyphs {
    buffer
        .layout_runs()
        .flat_map(|run| {
            run.glyphs.iter().map(move |g| {
                (
                    run.line_i,
                    g.font_id,
                    g.glyph_id,
                    g.x.to_bits(),
                    g.w.to_bits(),
                    g.start,
                    g.end,
                )
            })
        })
        .collect()
}

fn label(system: &mut TextSystem, text: &str, style: &TextStyle) -> Glyphs {
    glyphs(&system.buffer(text, style, None))
}

/// The glyphs of the samples in the default family at weights 100 to 900.
fn defaults(system: &mut TextSystem) -> Vec<Glyphs> {
    (1..=9)
        .flat_map(|hundred| SAMPLES.map(|text| (hundred * 100, text)))
        .map(|(weight, text)| label(system, text, &styled(weight, FontFamily::Default)))
        .collect()
}

/// The family and the weight of the face of each glyph.
fn faces(system: &mut TextSystem, text: &str, style: &TextStyle) -> Vec<(String, u16)> {
    label(system, text, style)
        .iter()
        .map(|glyph| {
            let face = system.fonts.db().face(glyph.1).expect("face");
            (face.families[0].0.clone(), face.weight.0)
        })
        .collect()
}

fn all_from(faces: &[(String, u16)], family: &str, weight: u16) -> bool {
    !faces.is_empty() && faces.iter().all(|f| f.0 == family && f.1 == weight)
}

#[test]
fn a_face_with_a_fallback_name_leaves_default_text_as_it_was() {
    let before = defaults(&mut TextSystem::default());
    let mut changed = Vec::new();
    for name in fallback_names() {
        // The bundled Chinese family is in a list and keeps its own name.
        for source in [TUFFY, CJK_SUBSET] {
            let mut system = TextSystem::default();
            system.add_font(face(source, name, 400, false));
            if defaults(&mut system) != before {
                changed.push(name);
                break;
            }
        }
    }
    assert!(changed.is_empty(), "default text changed with {changed:?}");
}

#[test]
fn all_fallback_faces_at_every_weight_leave_default_text_as_it_was() {
    let before = defaults(&mut TextSystem::default());
    let mut system = TextSystem::default();
    for name in fallback_names() {
        for weight in [300, 400, 500, 700] {
            system.add_font(face(TUFFY, name, weight, false));
        }
    }
    assert!(defaults(&mut system) == before);
}

#[test]
fn an_italic_face_of_the_default_name_does_not_open_the_fallback_lists() {
    let style = styled(300, FontFamily::Default);
    let text = SAMPLES[0];
    let before = label(&mut TextSystem::default(), text, &style);
    let mut system = TextSystem::default();
    system.add_font(face(TUFFY, "Tuffy", 300, true));
    assert!(system
        .fonts
        .db()
        .faces()
        .any(|face| face.style == fontdb::Style::Italic));
    for name in ["Menlo", "DejaVu Sans", "Segoe UI"] {
        system.add_font(face(TUFFY, name, 300, false));
    }
    assert_eq!(label(&mut system, text, &style), before);
}

#[test]
fn a_character_that_bundled_faces_lack_comes_from_the_added_face() {
    for name in ["Menlo", "DejaVu Sans", "Segoe UI", "My Symbols"] {
        let mut system = TextSystem::with_cjk_font(LATIN_ONLY);
        let style = styled(400, FontFamily::Default);
        assert!(system.missing_glyphs_styled("中", &style) > 0);
        system.add_font(face(CJK_SUBSET, name, 400, false));
        assert_eq!(system.missing_glyphs_styled("中", &style), 0, "{name}");
        assert!(all_from(&faces(&mut system, "中", &style), name, 400));
        assert!(all_from(
            &faces(&mut system, "Hello", &style),
            "Noto Sans CJK TC",
            400
        ));
    }
}

#[test]
fn added_faces_keep_the_order_of_the_fallback_list() {
    let (first, second) = if cfg!(target_os = "macos") {
        ("Menlo", "Apple Symbols")
    } else if cfg!(target_os = "linux") {
        ("Noto Sans", "DejaVu Sans")
    } else {
        ("Segoe UI", "Segoe UI Symbol")
    };
    let mut system = TextSystem::with_cjk_font(LATIN_ONLY);
    // Added in the other order, so the list decides.
    system.add_font(face(CJK_SUBSET, second, 400, false));
    system.add_font(face(CJK_SUBSET, first, 400, false));
    let style = styled(400, FontFamily::Default);
    assert!(all_from(&faces(&mut system, "中", &style), first, 400));
}

#[test]
fn a_face_with_the_default_name_joins_the_default_family() {
    for weight in [300, 400] {
        let mut system = TextSystem::default();
        system.add_font(face(TUFFY, "Menlo", 400, false));
        system.add_font(face(TUFFY, "Tuffy", weight, false));
        let style = styled(weight, FontFamily::Default);
        assert!(all_from(
            &faces(&mut system, "Hello", &style),
            "Tuffy",
            weight
        ));
        if weight != 400 {
            let regular = styled(400, FontFamily::Default);
            let found = faces(&mut system, "Hello", &regular);
            assert!(all_from(&found, "Noto Sans CJK TC", 400), "{found:?}");
        }
    }
}

#[test]
fn a_named_fallback_face_is_still_reached_by_its_name() {
    let mut system = TextSystem::default();
    system.add_font(face(TUFFY, "Menlo", 400, false));
    let style = styled(400, FontFamily::Named("Menlo".into()));
    assert!(all_from(&faces(&mut system, "Hello", &style), "Menlo", 400));
}

/// A system with a face for each of a few names of the lists.
fn with_fallback_faces() -> TextSystem {
    let mut system = TextSystem::default();
    for name in ["Menlo", "Noto Sans", "DejaVu Sans", "Segoe UI"] {
        system.add_font(face(TUFFY, name, 400, false));
    }
    system
}

#[test]
fn spans_keep_their_faces() {
    let span = |text: &str, weight, italic, monospace| TextSpan {
        text: text.into(),
        weight,
        italic,
        monospace,
        color: None,
        link: None,
    };
    let spans = [
        span("plain ", None, false, false),
        span("bold ", Some(700), false, false),
        span("slant ", None, true, false),
    ];
    let style = TextStyle::new(16.);
    let shape = |system: &mut TextSystem| {
        glyphs(&system.rich_buffer(&spans, &style, Color::rgb(0, 0, 0), None))
    };
    let before = shape(&mut TextSystem::default());
    assert_eq!(shape(&mut with_fallback_faces()), before);
}

/// A span has no family field, so an application cannot name the face of a
/// code span: it keeps the one that the fallback lists give.
#[test]
fn a_monospace_span_keeps_the_added_face_of_the_fallback_list() {
    // The first of the names that each platform's list has.
    let listed = if cfg!(target_os = "macos") {
        "Menlo"
    } else if cfg!(target_os = "linux") {
        "Noto Sans"
    } else {
        "Segoe UI"
    };
    let span = TextSpan {
        text: "code".into(),
        weight: None,
        italic: false,
        monospace: true,
        color: None,
        link: None,
    };
    for base in [FontFamily::Default, FontFamily::Named("DejaVu Sans".into())] {
        let mut system = with_fallback_faces();
        let style = styled(400, base);
        let buffer = system.rich_buffer(
            std::slice::from_ref(&span),
            &style,
            Color::rgb(0, 0, 0),
            None,
        );
        let glyphs = glyphs(&buffer);
        assert!(!glyphs.is_empty());
        for glyph in glyphs {
            let face = system.fonts.db().face(glyph.1).expect("face");
            assert_eq!(face.families[0].0, listed);
        }
    }
}

#[test]
fn a_letter_that_only_tuffy_has_comes_from_an_added_face() {
    let style = styled(400, FontFamily::Default);
    let mut system = TextSystem::default();
    let bundled = faces(&mut system, "\u{104}", &style);
    assert!(all_from(&bundled, "Tuffy", 500), "{bundled:?}");
    system.add_font(face(TUFFY, "Menlo", 400, false));
    assert!(all_from(
        &faces(&mut system, "\u{104}", &style),
        "Menlo",
        400
    ));
}

#[test]
fn grid_cells_keep_their_faces() {
    let flags = [
        CellFlags::NONE,
        CellFlags::BOLD,
        CellFlags::ITALIC,
        CellFlags::NONE,
    ];
    let cells: Vec<Cell> = "abcd中文 mi01"
        .chars()
        .enumerate()
        .map(|(at, c)| {
            Cell::new(c, Color::rgb(220, 220, 220), Color::TRANSPARENT)
                .flags(flags[at % flags.len()])
        })
        .collect();
    let grid = CellGrid::new(cells.len() as u32, 1, cells).unwrap();
    let shape = |system: &mut TextSystem| {
        let (style, cell) = metrics(system, &grid);
        let mut rows = Rows::default();
        rows.begin_frame();
        let key = rows
            .prepare(system, &style, cell.width, &grid, 0)
            .expect("row");
        let shaped: Vec<_> = rows
            .segments(key)
            .iter()
            .map(|segment| glyphs(&segment.buffer))
            .collect();
        (cell.width, shaped)
    };
    let before = shape(&mut TextSystem::default());
    assert_eq!(shape(&mut with_fallback_faces()), before);
}

#[test]
fn text_that_wraps_at_words_keeps_its_faces() {
    let text = "iiii mmmm wrapped words 中文換行 and an ending that is cut";
    let style = TextStyle::new(16.);
    let wrap = TextWrap::words().max_lines(2);
    let shape = |system: &mut TextSystem| {
        glyphs(&system.wrapped_buffer(text, &style, wrap, Some(120.), None))
    };
    let before = shape(&mut TextSystem::default());
    assert_eq!(shape(&mut with_fallback_faces()), before);
}

#[test]
fn an_italic_face_of_the_default_name_leaves_upright_bold_text_as_it_was() {
    for (italic, asked) in [(700, 700), (900, 800), (600, 600)] {
        let style = styled(asked, FontFamily::Default);
        let before = label(&mut TextSystem::default(), SAMPLES[1], &style);
        let mut system = TextSystem::default();
        system.add_font(face(TUFFY, "Tuffy", italic, true));
        let after = label(&mut system, SAMPLES[1], &style);
        assert_eq!(after, before, "italic {italic}, asked {asked}");
    }
}

#[test]
fn italic_spans_take_the_italic_face_of_the_default_name() {
    for weight in [400, 700] {
        let mut system = TextSystem::default();
        system.add_font(face(TUFFY, "Menlo", 400, true));
        system.add_font(face(TUFFY, "Tuffy", 400, true));
        system.add_font(face(TUFFY, "Tuffy", 700, true));
        let spans = [TextSpan {
            text: "Hello".into(),
            weight: Some(weight),
            italic: true,
            monospace: false,
            color: None,
            link: None,
        }];
        let style = TextStyle::new(16.);
        let buffer = system.rich_buffer(&spans, &style, Color::rgb(0, 0, 0), None);
        let ids: Vec<_> = glyphs(&buffer).iter().map(|glyph| glyph.1).collect();
        assert!(!ids.is_empty());
        for id in ids {
            let face = system.fonts.db().face(id).expect("face");
            assert_eq!(
                (face.families[0].0.as_str(), face.weight.0),
                ("Tuffy", weight)
            );
        }
    }
}

#[test]
fn a_regular_face_of_another_weight_keeps_default_text_as_it_was() {
    const MEDIUM_LATIN: &[u8] = include_bytes!("../assets/NotoSansCJKtc-Medium-Latin.otf");
    let before = defaults(&mut TextSystem::with_cjk_font(MEDIUM_LATIN));
    let mut system = TextSystem::with_cjk_font(MEDIUM_LATIN);
    system.add_font(face(TUFFY, "Menlo", 400, false));
    assert!(defaults(&mut system) == before);
}

/// A font collection of `fonts`.
fn collection(fonts: &[Vec<u8>]) -> Vec<u8> {
    let mut bytes = b"ttcf\0\x01\0\0".to_vec();
    bytes.extend((fonts.len() as u32).to_be_bytes());
    let mut base = bytes.len() + 4 * fonts.len();
    for font in fonts {
        assert!(font.len().is_multiple_of(4));
        bytes.extend((base as u32).to_be_bytes());
        base += font.len();
    }
    for font in fonts {
        let base = bytes.len();
        let mut font = font.clone();
        // Table offsets count from the start of the file.
        let count = usize::from(u16::from_be_bytes([font[4], font[5]]));
        for at in (0..count).map(|i| 12 + 16 * i + 8) {
            let offset = (word(&font, at) + base) as u32;
            font[at..at + 4].copy_from_slice(&offset.to_be_bytes());
        }
        bytes.extend(font);
    }
    bytes
}

#[test]
fn without_an_added_face_a_collection_keeps_its_script_fallback() {
    let han = if cfg!(target_os = "macos") {
        "PingFang TC"
    } else if cfg!(target_os = "linux") {
        "Noto Sans CJK TC"
    } else {
        "Microsoft JhengHei UI"
    };
    let mut fonts = [
        face(CJK_SUBSET, "First of the collection", 400, false),
        face(CJK_SUBSET, han, 400, false),
    ];
    for font in &mut fonts {
        font.resize(font.len().next_multiple_of(4), 0);
    }
    let mut system = TextSystem::with_cjk_font(collection(&fonts).leak());
    let style = styled(400, FontFamily::Default);
    assert!(all_from(&faces(&mut system, "中文", &style), han, 400));
    // Bytes that are no font add no face.
    system.add_font(vec![0; 64]);
    assert!(all_from(&faces(&mut system, "中文", &style), han, 400));
}
