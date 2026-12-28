use crate::TextSystem;
use std::sync::Arc;
use surface::{Color, FontFamily, TextSpan, TextStyle};

const LATIN_FONT: &[u8] = include_bytes!("../assets/NotoSansCJKtc-Regular-Latin.otf");
const FULL_CJK_FONT: &[u8] = include_bytes!("../assets/NotoSansCJKtc-Regular.otf");
const BOLD_CJK_FONT: &[u8] = include_bytes!("../assets/NotoSansCJKtc-Bold.otf");

/// Platform `common_fallback()` names that cosmic-text tries before the
/// remaining faces in the database.
#[cfg(target_os = "macos")]
const COMMON_FALLBACKS: &[&str] = &[
    "Menlo",
    "Apple Symbols",
    "STIX Two Math",
    "Zapf Dingbats",
    "Apple Braille",
    "Apple Color Emoji",
];

#[cfg(target_os = "linux")]
const COMMON_FALLBACKS: &[&str] = &[
    "Noto Sans",
    "DejaVu Sans",
    "FreeSans",
    "Noto Sans Mono",
    "Noto Sans Symbols",
    "Noto Color Emoji",
];

#[cfg(target_os = "windows")]
const COMMON_FALLBACKS: &[&str] = &[
    "Segoe UI",
    "Segoe UI Emoji",
    "Segoe UI Symbol",
    "Segoe UI Historic",
];

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
const COMMON_FALLBACKS: &[&str] = &[];

/// Load `font_bytes` under `family_name` at regular weight so it participates
/// in cosmic-text's family and `common_fallback` lookup under a deterministic
/// name across macOS, Linux, and Windows.
fn add_face_as(system: &mut TextSystem, font_bytes: &'static [u8], family_name: &str) {
    let db = system.fonts.db_mut();
    let ids = db.load_font_source(glyphon::fontdb::Source::Binary(Arc::new(font_bytes)));
    let id = ids[0];
    let mut face = db.face(id).expect("loaded face").clone();
    let language = face.families[0].1;
    db.remove_face(id);
    face.families = vec![(family_name.to_owned(), language)];
    db.push_face_info(face);
}

fn add_latin_face_as(system: &mut TextSystem, family_name: &str) {
    add_face_as(system, LATIN_FONT, family_name);
}

fn system_with_latin_primary_and_common_fallbacks() -> TextSystem {
    // Use a renamed CJK face ("TestCJK") so Linux's `script_fallback(Han)`
    // (which names "Noto Sans CJK TC") does not bypass `common_fallback()`
    // before the fallback loop is exercised.
    let mut system = TextSystem::with_cjk_font(LATIN_FONT);
    add_latin_face_as(&mut system, "TestLatinMono");
    for name in COMMON_FALLBACKS {
        add_latin_face_as(&mut system, name);
    }
    add_face_as(&mut system, FULL_CJK_FONT, "TestCJK");
    system
}

fn named_latin_style() -> TextStyle {
    TextStyle {
        family: FontFamily::Named("TestLatinMono".to_owned()),
        ..TextStyle::new(16.)
    }
}

#[test]
fn han_word_skips_fallback_faces_without_character() {
    let mut system = system_with_latin_primary_and_common_fallbacks();
    let style = named_latin_style();

    let _ = cosmic_text::test_hooks::take_shaped_faces();
    let buffer = system.shape_buffer("中", &style, None, None);
    let shaped_faces = cosmic_text::test_hooks::take_shaped_faces();

    let glyphs: Vec<_> = buffer
        .layout_runs()
        .flat_map(|run| run.glyphs.iter())
        .collect();
    assert_eq!(glyphs.len(), 1);
    assert_ne!(glyphs[0].glyph_id, 0, "expected Han character to resolve");
    // Only the named primary face (which misses '中') and the CJK face (which
    // has it) should be shaped; none of the Latin-only common fallback faces.
    assert_eq!(
        shaped_faces, 2,
        "expected 2 shaped faces (primary + CJK), got {shaped_faces}"
    );
}

#[test]
fn kana_fullwidth_and_cjk_punctuation_skip_fallback_faces() {
    let mut system = system_with_latin_primary_and_common_fallbacks();
    let style = named_latin_style();

    for sample in ["あ", "ア", "Ａ", "。"] {
        let _ = cosmic_text::test_hooks::take_shaped_faces();
        let buffer = system.shape_buffer(sample, &style, None, None);
        let shaped_faces = cosmic_text::test_hooks::take_shaped_faces();

        let glyphs: Vec<_> = buffer
            .layout_runs()
            .flat_map(|run| run.glyphs.iter())
            .collect();
        assert_eq!(glyphs.len(), 1, "{sample:?}: expected 1 glyph");
        assert_ne!(glyphs[0].glyph_id, 0, "{sample:?}: expected resolved glyph");
        assert_eq!(
            shaped_faces, 2,
            "{sample:?}: expected 2 shaped faces (primary + CJK), got {shaped_faces}"
        );
    }
}

#[test]
fn added_font_resolves_previously_missing_han_character() {
    let mut system = TextSystem::with_cjk_font(LATIN_FONT);
    add_latin_face_as(&mut system, "TestLatinMono");
    for name in COMMON_FALLBACKS {
        add_latin_face_as(&mut system, name);
    }
    let style = named_latin_style();

    // First shape misses in every face.
    let before = system.shape_buffer("中", &style, None, None);
    let before_glyphs: Vec<_> = before
        .layout_runs()
        .flat_map(|run| run.glyphs.iter())
        .collect();
    assert_eq!(before_glyphs.len(), 1);
    assert_eq!(before_glyphs[0].glyph_id, 0);

    // Adding a CJK font resolves the character on the next shape.
    system.add_shared_font(Arc::new(FULL_CJK_FONT));

    let _ = cosmic_text::test_hooks::take_shaped_faces();
    let after = system.shape_buffer("中", &style, None, None);
    let shaped_faces = cosmic_text::test_hooks::take_shaped_faces();
    let after_glyphs: Vec<_> = after
        .layout_runs()
        .flat_map(|run| run.glyphs.iter())
        .collect();
    assert_eq!(after_glyphs.len(), 1);
    assert_ne!(
        after_glyphs[0].glyph_id, 0,
        "newly added CJK font must resolve previously missing Han character"
    );
    assert_eq!(
        shaped_faces, 2,
        "expected 2 shaped faces after add_font, got {shaped_faces}"
    );
}

#[test]
fn variation_selector_after_han_does_not_skip_fallback() {
    let mut system = system_with_latin_primary_and_common_fallbacks();
    let style = named_latin_style();

    // Ideographic Variation Selector (IVS) after Han must still resolve via
    // full fallback (not skipped by the single-char/safe-CJK rule).
    let _ = cosmic_text::test_hooks::take_shaped_faces();
    let ivs = system.shape_buffer("中\u{E0100}", &style, None, None);
    let ivs_faces = cosmic_text::test_hooks::take_shaped_faces();
    let ivs_glyphs: Vec<_> = ivs
        .layout_runs()
        .flat_map(|run| run.glyphs.iter())
        .collect();
    assert!(!ivs_glyphs.is_empty());
    assert_ne!(ivs_glyphs[0].glyph_id, 0);
    assert!(
        ivs_faces >= 2 + COMMON_FALLBACKS.len() as u64,
        "IVS cluster should take full fallback, got {ivs_faces} faces"
    );

    // VS16 (U+FE0F) after Han must also take full fallback so color emoji
    // fonts are still consulted.
    let _ = cosmic_text::test_hooks::take_shaped_faces();
    let _vs16 = system.shape_buffer("中\u{FE0F}", &style, None, None);
    let vs16_faces = cosmic_text::test_hooks::take_shaped_faces();
    assert!(
        vs16_faces >= 2 + COMMON_FALLBACKS.len() as u64,
        "VS16 cluster should take full fallback, got {vs16_faces} faces"
    );
}

fn add_face_styled(
    system: &mut TextSystem,
    font_bytes: &'static [u8],
    family_name: &str,
    weight: u16,
    style: glyphon::fontdb::Style,
) {
    let db = system.fonts.db_mut();
    let ids = db.load_font_source(glyphon::fontdb::Source::Binary(Arc::new(font_bytes)));
    let id = ids[0];
    let mut face = db.face(id).expect("loaded face").clone();
    let language = face.families[0].1;
    db.remove_face(id);
    face.families = vec![(family_name.to_owned(), language)];
    face.weight = glyphon::fontdb::Weight(weight);
    face.style = style;
    db.push_face_info(face);
}

#[test]
fn han_across_weights_and_italic_matches_fresh_text_system() {
    let build_system = || {
        let mut system = TextSystem::with_cjk_font(LATIN_FONT);
        add_face_styled(
            &mut system,
            LATIN_FONT,
            "TestLatinMono",
            400,
            glyphon::fontdb::Style::Normal,
        );
        add_face_styled(
            &mut system,
            LATIN_FONT,
            "TestLatinMono",
            700,
            glyphon::fontdb::Style::Normal,
        );
        add_face_styled(
            &mut system,
            LATIN_FONT,
            "TestLatinMono",
            400,
            glyphon::fontdb::Style::Italic,
        );
        for name in COMMON_FALLBACKS {
            add_latin_face_as(&mut system, name);
        }
        add_face_styled(
            &mut system,
            FULL_CJK_FONT,
            "TestCJK",
            400,
            glyphon::fontdb::Style::Normal,
        );
        add_face_styled(
            &mut system,
            BOLD_CJK_FONT,
            "TestCJK",
            700,
            glyphon::fontdb::Style::Normal,
        );
        add_face_styled(
            &mut system,
            FULL_CJK_FONT,
            "TestCJK",
            400,
            glyphon::fontdb::Style::Italic,
        );
        system
    };

    let base_style = named_latin_style();
    let shape_one = |system: &mut TextSystem, weight: u16, italic: bool| {
        let span = TextSpan {
            text: "中".into(),
            weight: Some(weight),
            italic,
            monospace: false,
            color: None,
            link: None,
        };
        let buffer = system.rich_buffer(
            std::slice::from_ref(&span),
            &base_style,
            Color::rgb(0, 0, 0),
            None,
        );
        let glyphs: Vec<_> = buffer
            .layout_runs()
            .flat_map(|run| run.glyphs.iter())
            .map(|g| {
                let face = system.fonts.db().face(g.font_id).expect("glyph face");
                (face.families.clone(), face.weight, face.style, g.glyph_id)
            })
            .collect();
        assert_eq!(glyphs.len(), 1);
        assert_ne!(glyphs[0].3, 0, "expected Han character to resolve");
        glyphs
    };

    let cases = [(400, false), (700, false), (400, true)];
    let mut shared = build_system();
    for (weight, italic) in cases {
        let from_shared = shape_one(&mut shared, weight, italic);
        let mut fresh = build_system();
        let from_fresh = shape_one(&mut fresh, weight, italic);
        assert_eq!(
            from_shared, from_fresh,
            "mismatch for weight={weight}, italic={italic}"
        );
    }
}

#[test]
fn excluded_cjk_chars_take_full_fallback() {
    let mut system = system_with_latin_primary_and_common_fallbacks();
    let style = named_latin_style();

    // Voiced Kana (NFD), Hangul syllable (Hangul shaper decomposition),
    // CJK compatibility ideograph (NFD), and combining dakuten must not skip.
    for sample in ["が", "가", "\u{F900}", "\u{3099}"] {
        let _ = cosmic_text::test_hooks::take_shaped_faces();
        let _buf = system.shape_buffer(sample, &style, None, None);
        let faces = cosmic_text::test_hooks::take_shaped_faces();
        assert!(
            faces >= 2 + COMMON_FALLBACKS.len() as u64,
            "{sample:?} should take full fallback, got {faces} faces"
        );
    }
}
