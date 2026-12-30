//! TDD tests for issue #685: shape each text once per style and lay out per
//! width/alignment without changing geometry, glyphs, or font invalidation.

use crate::TextSystem;
use glyphon::Buffer;
use std::sync::Arc;
use surface::{Color, FontFamily, TextAlignment, TextMeasurer, TextSpan, TextStyle, TextWrap};

const TUFFY: &[u8] = include_bytes!("../assets/Tuffy.ttf");

#[derive(Debug, PartialEq)]
struct GlyphSnap {
    start: usize,
    end: usize,
    font_size_bits: u32,
    line_height_bits: Option<u32>,
    font_id: glyphon::fontdb::ID,
    glyph_id: u16,
    x_bits: u32,
    y_bits: u32,
    w_bits: u32,
    level: u8,
    x_offset_bits: u32,
    y_offset_bits: u32,
    color_opt: Option<glyphon::Color>,
    cache_key_flags: glyphon::cosmic_text::CacheKeyFlags,
}

#[derive(Debug, PartialEq)]
struct RunSnap {
    line_i: usize,
    text: String,
    rtl: bool,
    line_y_bits: u32,
    line_top_bits: u32,
    line_height_bits: u32,
    line_w_bits: u32,
    glyphs: Vec<GlyphSnap>,
}

fn snapshot_buffer(buffer: &Buffer) -> Vec<RunSnap> {
    buffer
        .layout_runs()
        .map(|run| RunSnap {
            line_i: run.line_i,
            text: run.text.to_owned(),
            rtl: run.rtl,
            line_y_bits: run.line_y.to_bits(),
            line_top_bits: run.line_top.to_bits(),
            line_height_bits: run.line_height.to_bits(),
            line_w_bits: run.line_w.to_bits(),
            glyphs: run
                .glyphs
                .iter()
                .map(|g| GlyphSnap {
                    start: g.start,
                    end: g.end,
                    font_size_bits: g.font_size.to_bits(),
                    line_height_bits: g.line_height_opt.map(f32::to_bits),
                    font_id: g.font_id,
                    glyph_id: g.glyph_id,
                    x_bits: g.x.to_bits(),
                    y_bits: g.y.to_bits(),
                    w_bits: g.w.to_bits(),
                    level: g.level.number(),
                    x_offset_bits: g.x_offset.to_bits(),
                    y_offset_bits: g.y_offset.to_bits(),
                    color_opt: g.color_opt,
                    cache_key_flags: g.cache_key_flags,
                })
                .collect(),
        })
        .collect()
}

fn measure_from_buffer(buffer: &Buffer) -> (f32, f32) {
    let (w, h) = buffer.layout_runs().fold((0f32, 0f32), |(w, h), run| {
        (w.max(run.line_w), h.max(run.line_top + run.line_height))
    });
    (w.ceil(), h.ceil())
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn range(&mut self, upper: usize) -> usize {
        (self.next() as usize) % upper
    }
}

#[test]
fn plain_text_measured_at_five_widths_and_painted_is_shaped_once() {
    let mut system = TextSystem::default();
    let style = TextStyle {
        line_height: Some(24.),
        ..TextStyle::new(16.)
    };
    let text = "Question 1: Surface 繁體中文 shapes text once per style across widths.";

    let _ = cosmic_text::test_hooks::take_shaped_faces();
    let _ = system.measure_text(text, &style, Some(400.));
    let first_faces = cosmic_text::test_hooks::take_shaped_faces();
    assert!(first_faces > 0, "first measurement must shape the text");

    // Four more widths, plus unbounded, text_layout, and painted run_buffer.
    for width in [Some(280.), Some(180.), Some(110.), Some(60.), None] {
        let _ = system.measure_text(text, &style, width);
    }
    let _ = system.text_layout_styled(text, &style, Some(180.));
    for align in [
        TextAlignment::Left,
        TextAlignment::Center,
        TextAlignment::Right,
    ] {
        let _ = system.text_layout_aligned_styled(text, &style, 180., align);
    }
    let painted_center =
        system.run_buffer(text, &style, Some(110.), Some(TextAlignment::Center), None);
    let snap_before = snapshot_buffer(&painted_center);
    let _painted_right =
        system.run_buffer(text, &style, Some(60.), Some(TextAlignment::Right), None);

    let after_faces = cosmic_text::test_hooks::take_shaped_faces();
    assert_eq!(
        after_faces, 0,
        "text measured at five widths and painted must not be shaped again (shaped {after_faces} faces)"
    );
    // An Arc<Buffer> held by the caller must remain immutable after later layouts.
    assert_eq!(snapshot_buffer(&painted_center), snap_before);
}

#[test]
fn spans_measured_at_five_widths_and_painted_are_shaped_once() {
    let mut system = TextSystem::default();
    let style = TextStyle::new(15.);
    let spans = vec![
        TextSpan::new("Status: "),
        TextSpan::new("OK 正常")
            .weight(TextStyle::WEIGHT_BOLD)
            .color(Color::rgb(20, 140, 60)),
        TextSpan::new(" — "),
        TextSpan::new("code_block()").monospace(),
        TextSpan::new(" with trailing note."),
    ];

    let _ = cosmic_text::test_hooks::take_shaped_faces();
    let _ = system.measure_spans(&spans, &style, Some(360.));
    let first_faces = cosmic_text::test_hooks::take_shaped_faces();
    assert!(first_faces > 0, "first span measurement must shape");

    for width in [Some(240.), Some(160.), Some(100.), Some(55.), None] {
        let _ = system.measure_spans(&spans, &style, width);
    }
    // Painting uses a different default_color than measure_spans (which passes black).
    let painted = system.rich_buffer(&spans, &style, Color::rgb(230, 230, 230), Some(160.));
    let snap = snapshot_buffer(&painted);
    let _painted_narrow = system.rich_buffer(&spans, &style, Color::rgb(230, 230, 230), Some(80.));

    let after_faces = cosmic_text::test_hooks::take_shaped_faces();
    assert_eq!(
        after_faces, 0,
        "spans measured at five widths and painted must not be shaped again (shaped {after_faces} faces)"
    );
    assert_eq!(snapshot_buffer(&painted), snap);
}

#[test]
fn window_with_more_than_512_pairs_does_not_reshape_on_second_pass() {
    let mut system = TextSystem::default();
    let style = TextStyle::new(14.);
    let texts: Vec<String> = (0..600)
        .map(|i| format!("Panel item {i}: 設定項目內容"))
        .collect();

    for text in &texts {
        for width in [320., 180., 120.] {
            let _ = system.measure_text(text, &style, Some(width));
        }
    }

    let _ = cosmic_text::test_hooks::take_shaped_faces();
    for text in &texts {
        for width in [320., 180., 120.] {
            let _ = system.measure_text(text, &style, Some(width));
        }
        let _ = system.run_buffer(text, &style, Some(180.), None, None);
    }
    let second_pass_faces = cosmic_text::test_hooks::take_shaped_faces();
    assert_eq!(
        second_pass_faces, 0,
        "600 texts x 3 widths (1,800 pairs) must stay cached and shape 0 faces on pass 2"
    );
}

#[test]
fn window_over_limit_does_not_collapse_to_reshaping_all_texts() {
    let mut system = TextSystem::default();
    let style = TextStyle::new(14.);
    // Exceeds the 4,096 shaped-entry limit by ~10%.
    let count = 4_500;
    let texts: Vec<String> = (0..count).map(|i| format!("row-{i}")).collect();

    let _ = cosmic_text::test_hooks::take_shaped_faces();
    for text in &texts {
        let _ = system.measure_text(text, &style, Some(120.));
    }
    let first_pass_faces = cosmic_text::test_hooks::take_shaped_faces();
    assert!(first_pass_faces >= count as u64);

    for text in &texts {
        let _ = system.measure_text(text, &style, Some(120.));
    }
    let second_pass_faces = cosmic_text::test_hooks::take_shaped_faces();
    assert!(
        second_pass_faces < first_pass_faces / 2,
        "over-limit window collapsed to thrashing: pass1={first_pass_faces}, pass2={second_pass_faces}"
    );
}

#[test]
fn one_very_long_text_does_not_evict_normal_ui_texts() {
    let mut system = TextSystem::default();
    let style = TextStyle::new(14.);
    let labels: Vec<String> = (0..200).map(|i| format!("Menu item {i}")).collect();
    for label in &labels {
        let _ = system.measure_text(label, &style, Some(160.));
    }

    // One very long text (> 1 MiB shaped) must not evict the 200 UI labels.
    let huge = "長段落測試文字內容，用來驗證超長字串不會清空快取。".repeat(450);
    let _ = system.measure_text(&huge, &style, Some(600.));

    let _ = cosmic_text::test_hooks::take_shaped_faces();
    for label in &labels {
        let _ = system.measure_text(label, &style, Some(160.));
    }
    let label_faces = cosmic_text::test_hooks::take_shaped_faces();
    assert_eq!(
        label_faces, 0,
        "one very long text pushed out normal UI texts ({label_faces} faces reshaped)"
    );

    // The very long text itself still reuses its shaping across widths and paint.
    let _ = system.measure_text(&huge, &style, Some(400.));
    let _ = system.run_buffer(&huge, &style, Some(400.), None, None);
    let huge_faces = cosmic_text::test_hooks::take_shaped_faces();
    assert_eq!(
        huge_faces, 0,
        "very long text reshaped across width/paint ({huge_faces} faces)"
    );
}

#[test]
fn font_add_paths_clear_all_caches() {
    let style = TextStyle::new(16.);
    let plain = "Cache invalidation check 測試";
    let spans = vec![
        TextSpan::new("Span "),
        TextSpan::new("bold").weight(TextStyle::WEIGHT_BOLD),
    ];
    let wrapped = "Wrapped text invalidation check";
    let wrap = TextWrap::words().max_lines(2);

    let verify_cleared = |system: &mut TextSystem, label: &str| {
        assert_eq!(
            system.shaped_cache_len(),
            0,
            "{label}: shaped_cache not cleared"
        );
        assert_eq!(
            system.layout_cache_len(),
            0,
            "{label}: layout_cache not cleared"
        );
        let _ = cosmic_text::test_hooks::take_shaped_faces();
        let _ = system.measure_text(plain, &style, Some(140.));
        assert!(
            cosmic_text::test_hooks::take_shaped_faces() > 0,
            "{label}: plain measure_text did not reshape"
        );
        let _ = system.measure_spans(&spans, &style, Some(140.));
        assert!(
            cosmic_text::test_hooks::take_shaped_faces() > 0,
            "{label}: measure_spans did not reshape"
        );
        let _ = system.measure_wrapped(wrapped, &style, wrap, Some(90.));
        assert!(
            cosmic_text::test_hooks::take_shaped_faces() > 0,
            "{label}: measure_wrapped did not reshape"
        );
    };

    let warm = |system: &mut TextSystem| {
        let _ = system.measure_text(plain, &style, Some(140.));
        let _ = system.run_buffer(plain, &style, Some(140.), Some(TextAlignment::Center), None);
        let _ = system.measure_spans(&spans, &style, Some(140.));
        let _ = system.rich_buffer(&spans, &style, Color::rgb(10, 20, 30), Some(140.));
        let _ = system.measure_wrapped(wrapped, &style, wrap, Some(90.));
        let _ = system.wrapped_buffer(wrapped, &style, wrap, Some(90.), None);
    };

    // 1. add_font
    let mut s1 = TextSystem::default();
    warm(&mut s1);
    s1.add_font(TUFFY.to_vec());
    verify_cleared(&mut s1, "add_font");

    // 2. add_shared_font
    let mut s2 = TextSystem::default();
    warm(&mut s2);
    s2.add_shared_font(Arc::new(TUFFY));
    verify_cleared(&mut s2, "add_shared_font");

    // 3. add_font_file (native only)
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut s3 = TextSystem::default();
        warm(&mut s3);
        let path =
            std::env::temp_dir().join(format!("surface-685-font-{}.ttf", std::process::id()));
        std::fs::write(&path, TUFFY).expect("write temp font");
        s3.add_font_file(&path).expect("add_font_file");
        let _ = std::fs::remove_file(&path);
        verify_cleared(&mut s3, "add_font_file");
    }

    // 4. with_cjk_font + add_font
    let mut s4 = TextSystem::with_cjk_font(TUFFY);
    warm(&mut s4);
    s4.add_font(TUFFY.to_vec());
    verify_cleared(&mut s4, "with_cjk_font + add_font");
}

#[test]
fn fixed_seed_random_equivalence_matches_fresh_shaping() {
    let samples = [
        "",
        " ",
        "   trailing spaces   ",
        "Hello, world!",
        "Question 12: How should Surface cache shaped lines across widths?",
        "繁體中文與 Latin 混排測試：設定、外觀、鍵盤快速鍵。",
        "שלום עולם abc 123 עברית",
        "سلام عليكم mixed LTR",
        "tab\tseparated\tcolumns\there",
        "line one\nline two\nline three",
        "trailing newline\n",
        "crlf\r\nsecond\r\n",
        "cr\rsecond\r",
        "A\u{200b}B a\u{20dd}B Łódź Zażółć",
        "supercalifragilisticexpialidocious_unbreakable_token",
    ];
    let weights = [300u16, 400, 500, 700];
    let spacings = [0.0f32, 0.5, 1.5, -0.25];
    let sizes = [12.0f32, 14.0, 16.0, 20.0];
    let aligns = [
        None,
        Some(TextAlignment::Left),
        Some(TextAlignment::Center),
        Some(TextAlignment::Right),
    ];

    let mut rng = Rng(0x6850_CAFE_BABE_1234);
    let mut warm = TextSystem::default();
    let mut reference = TextSystem::default();

    for step in 0..400 {
        if step == 200 {
            warm.add_font(TUFFY.to_vec());
            reference.add_font(TUFFY.to_vec());
        }
        let text = samples[rng.range(samples.len())];
        let font_size = sizes[rng.range(sizes.len())];
        let style = TextStyle {
            font_size,
            line_height: if rng.range(3) == 0 {
                Some(font_size * 1.25)
            } else {
                None
            },
            weight: weights[rng.range(weights.len())],
            letter_spacing: spacings[rng.range(spacings.len())],
            family: if rng.range(4) == 0 {
                FontFamily::Named("Tuffy".to_owned())
            } else {
                FontFamily::Default
            },
        };
        let width = match rng.range(6) {
            0 => None,
            1 => Some(0.01),
            2 => Some(25.0 + (rng.range(60) as f32)),
            3 => Some(90.0 + (rng.range(180) as f32)),
            4 => Some(300.0 + (rng.range(400) as f32)),
            _ => Some(1200.0),
        };
        let align = aligns[rng.range(aligns.len())];

        // Plain text: measure_text + buffer_with_alignment vs fresh shape_buffer.
        let got_size = warm.measure_text(text, &style, width);
        let ref_buf_measure = reference.shape_buffer(text, &style, width, None);
        let ref_size = measure_from_buffer(&ref_buf_measure);
        assert_eq!(
            got_size, ref_size,
            "step {step} plain size mismatch: text={text:?} width={width:?} style={style:?}"
        );

        let got_buf = warm.buffer_with_alignment(text, &style, width, align);
        let ref_buf = reference.shape_buffer(text, &style, width, align);
        assert_eq!(
            snapshot_buffer(&got_buf),
            snapshot_buffer(&ref_buf),
            "step {step} plain runs mismatch: text={text:?} width={width:?} align={align:?}"
        );

        // TextLayout clusters match on aligned/unaligned layouts.
        if let Some(w) = width {
            if let Some(a) = align {
                let got_tl = warm.text_layout_aligned_styled(text, &style, w, a);
                let mut cold = TextSystem::default();
                if step >= 200 {
                    cold.add_font(TUFFY.to_vec());
                }
                let ref_tl = cold.text_layout_aligned_styled(text, &style, w, a);
                assert_eq!(got_tl.height, ref_tl.height);
                assert_eq!(got_tl.clusters.len(), ref_tl.clusters.len());
                for (gc, rc) in got_tl.clusters.iter().zip(&ref_tl.clusters) {
                    assert_eq!(gc.bytes, rc.bytes);
                    assert_eq!(gc.rtl, rc.rtl);
                    assert_eq!(
                        [
                            gc.bounds.x.to_bits(),
                            gc.bounds.y.to_bits(),
                            gc.bounds.width.to_bits(),
                            gc.bounds.height.to_bits()
                        ],
                        [
                            rc.bounds.x.to_bits(),
                            rc.bounds.y.to_bits(),
                            rc.bounds.width.to_bits(),
                            rc.bounds.height.to_bits()
                        ]
                    );
                }
            }
        }

        // Spans every 4th step.
        if step % 4 == 0 {
            let s2 = samples[rng.range(samples.len())];
            let mut span2 = TextSpan::new(s2).color(Color::rgb(180, 40, 20));
            if rng.range(2) == 0 {
                span2 = span2.monospace();
            }
            let spans = vec![
                TextSpan::new(text).weight(weights[rng.range(weights.len())]),
                span2,
            ];
            let default_color = Color::rgb(10, 20, 30);
            let got_span_size = warm.measure_spans(&spans, &style, width);
            let got_span_buf = warm.rich_buffer(&spans, &style, default_color, width);
            let mut cold = TextSystem::default();
            if step >= 200 {
                cold.add_font(TUFFY.to_vec());
            }
            let ref_span_size = cold.measure_spans(&spans, &style, width);
            let ref_span_buf = cold.rich_buffer(&spans, &style, default_color, width);
            assert_eq!(got_span_size, ref_span_size, "step {step} span size");
            assert_eq!(
                snapshot_buffer(&got_span_buf),
                snapshot_buffer(&ref_span_buf),
                "step {step} span runs"
            );
        }

        // Wrapped text every 4th step.
        if step % 4 == 1 {
            let wrap = match rng.range(3) {
                0 => TextWrap::words(),
                1 => TextWrap::words().max_lines(1),
                _ => TextWrap::words().max_lines(2),
            };
            let got_wm = warm.measure_wrapped(text, &style, wrap, width);
            let got_wb = warm.wrapped_buffer(text, &style, wrap, width, align);
            let mut cold = TextSystem::default();
            if step >= 200 {
                cold.add_font(TUFFY.to_vec());
            }
            let ref_wm = cold.measure_wrapped(text, &style, wrap, width);
            let ref_wb = cold.wrapped_buffer(text, &style, wrap, width, align);
            assert_eq!(got_wm, ref_wm, "step {step} wrapped measure");
            assert_eq!(
                snapshot_buffer(&got_wb),
                snapshot_buffer(&ref_wb),
                "step {step} wrapped runs"
            );
        }
    }
}

#[test]
fn wrapped_text_increasing_line_limit_reuses_prefix_and_matches_fresh() {
    let mut warm = TextSystem::default();
    let text = "Paragraph one with several words\nParagraph two 繁體中文\nParagraph three end";
    let style = TextStyle::new(14.);
    let w1 = TextWrap::words().max_lines(1);
    let w3 = TextWrap::words().max_lines(3);

    let m1 = warm.measure_wrapped(text, &style, w1, Some(140.));
    let m3 = warm.measure_wrapped(text, &style, w3, Some(140.));
    let b3 = warm.wrapped_buffer(text, &style, w3, Some(140.), Some(TextAlignment::Center));

    let mut cold = TextSystem::default();
    assert_eq!(m1, cold.measure_wrapped(text, &style, w1, Some(140.)));
    let mut cold3 = TextSystem::default();
    assert_eq!(m3, cold3.measure_wrapped(text, &style, w3, Some(140.)));
    assert_eq!(
        snapshot_buffer(&b3),
        snapshot_buffer(&cold3.wrapped_buffer(
            text,
            &style,
            w3,
            Some(140.),
            Some(TextAlignment::Center)
        ))
    );
}

#[test]
fn edge_case_widths_spacings_and_line_heights_match_fresh_shaping() {
    let mut warm = TextSystem::default();
    let mut reference = TextSystem::default();
    let texts = ["", "Hello world", "繁體中文\n第二行\n", "שלום abc"];
    let widths = [
        None,
        Some(f32::NAN),
        Some(f32::INFINITY),
        Some(f32::NEG_INFINITY),
        Some(-10.0),
        Some(-0.0),
        Some(0.0),
        Some(20.0),
    ];
    let spacings = [0.0, -0.0, f32::NAN, f32::INFINITY, -100.0, 2.0];
    let line_heights = [None, Some(0.5), Some(2.0), Some(24.0)];

    for &text in &texts {
        for &letter_spacing in &spacings {
            for &line_height in &line_heights {
                let style = TextStyle {
                    font_size: 16.,
                    line_height,
                    letter_spacing,
                    ..TextStyle::new(16.)
                };
                for &width in &widths {
                    let got = warm.measure_text(text, &style, width);
                    let expected =
                        measure_from_buffer(&reference.shape_buffer(text, &style, width, None));
                    assert_eq!(
                        got, expected,
                        "edge case mismatch: text={text:?} spacing={letter_spacing} lh={line_height:?} width={width:?}"
                    );
                }
            }
        }
    }
}

fn cjk_text(seed: usize, len: usize) -> String {
    const POOL: &[char] = &[
        '的', '一', '是', '不', '了', '人', '我', '在', '有', '他', '這', '中', '大', '來', '上',
        '國', '個', '到', '說', '們', '為', '子', '和', '你', '地', '出', '道', '也', '時', '年',
        '得', '就', '那', '要', '下', '以', '生', '會', '自', '著', '去', '之', '過', '家', '學',
        '對', '可', '她', '裡', '後', '小', '麼', '心', '多', '天', '而', '能', '好', '都', '然',
    ];
    let mut s = (0x2545_f491_u32).wrapping_add((seed as u32).wrapping_mul(0x9e37_79b9));
    let mut out = String::with_capacity(len * 3);
    // Distinct prefix so every generated text is unique even at short lengths.
    out.push(char::from_u32(0x4E00 + (seed as u32 % 4096)).unwrap());
    for _ in 1..len {
        s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let ch = match (s >> 24) % 24 {
            0 => '，',
            1 => '。',
            _ => POOL[((s >> 8) as usize) % POOL.len()],
        };
        out.push(ch);
    }
    out
}

#[test]
fn long_texts_painted_twice_reshape_nothing_plain_and_spans() {
    let style = TextStyle::new(14.);
    let default_color = Color::rgb(20, 20, 20);
    let accent = Color::rgb(180, 40, 20);

    for &(count, len) in &[
        (3usize, 8_000usize),
        (8, 8_000),
        (2, 20_000),
        (8, 20_000),
        (20, 5_000),
    ] {
        let texts: Vec<String> = (0..count).map(|k| cjk_text(k + len, len)).collect();

        // Plain text: paint all texts twice; second pass must shape nothing.
        let mut plain_sys = TextSystem::default();
        for text in &texts {
            let _ = plain_sys.run_buffer(text, &style, Some(600.), None, None);
        }
        let _ = cosmic_text::test_hooks::take_shaped_faces();
        for text in &texts {
            let _ = plain_sys.run_buffer(text, &style, Some(600.), None, None);
        }
        let plain_faces = cosmic_text::test_hooks::take_shaped_faces();
        assert_eq!(
            plain_faces, 0,
            "plain paint pass 2 reshaped {plain_faces} faces for {count} texts of {len} CJK chars"
        );

        // Styled spans: paint all texts twice; second pass must shape nothing.
        let span_lists: Vec<Vec<TextSpan>> = texts
            .iter()
            .map(|text| {
                let mid = text.floor_char_boundary(text.len() / 2);
                vec![
                    TextSpan::new(&text[..mid]),
                    TextSpan::new(&text[mid..])
                        .weight(TextStyle::WEIGHT_BOLD)
                        .color(accent),
                ]
            })
            .collect();
        let mut span_sys = TextSystem::default();
        for spans in &span_lists {
            let _ = span_sys.rich_buffer(spans, &style, default_color, Some(600.));
        }
        let _ = cosmic_text::test_hooks::take_shaped_faces();
        for spans in &span_lists {
            let _ = span_sys.rich_buffer(spans, &style, default_color, Some(600.));
        }
        let span_faces = cosmic_text::test_hooks::take_shaped_faces();
        assert_eq!(
            span_faces, 0,
            "span paint pass 2 reshaped {span_faces} faces for {count} texts of {len} CJK chars"
        );
    }
}

#[test]
fn many_long_texts_measured_at_three_widths_reshape_nothing_on_second_pass() {
    let style = TextStyle::new(14.);
    let widths = [600.0_f32, 320.0, 180.0];

    for &(count, len) in &[(100usize, 1_000usize), (300, 500), (50, 5_000)] {
        let texts: Vec<String> = (0..count).map(|k| cjk_text(k + len * 7, len)).collect();
        let mut system = TextSystem::default();

        for text in &texts {
            for w in widths {
                let _ = system.measure_text(text, &style, Some(w));
            }
        }
        let _ = cosmic_text::test_hooks::take_shaped_faces();
        for text in &texts {
            for w in widths {
                let _ = system.measure_text(text, &style, Some(w));
            }
        }
        let pass2_faces = cosmic_text::test_hooks::take_shaped_faces();
        assert_eq!(
            pass2_faces, 0,
            "layout pass 2 reshaped {pass2_faces} faces for {count} texts of {len} CJK chars x 3 widths"
        );
    }

    // Also verify span_size_cache holds 50 texts of 5,000 CJK chars x 3 widths.
    let span_lists: Vec<Vec<TextSpan>> = (0..50usize)
        .map(|k| {
            let text = cjk_text(k + 90_000, 5_000);
            let mid = text.floor_char_boundary(text.len() / 2);
            vec![
                TextSpan::new(&text[..mid]),
                TextSpan::new(&text[mid..]).weight(TextStyle::WEIGHT_BOLD),
            ]
        })
        .collect();
    let mut span_sys = TextSystem::default();
    for spans in &span_lists {
        for w in widths {
            let _ = span_sys.measure_spans(spans, &style, Some(w));
        }
    }
    let _ = cosmic_text::test_hooks::take_shaped_faces();
    for spans in &span_lists {
        for w in widths {
            let _ = span_sys.measure_spans(spans, &style, Some(w));
        }
    }
    assert_eq!(
        cosmic_text::test_hooks::take_shaped_faces(),
        0,
        "span layout pass 2 reshaped faces for 50 texts of 5,000 CJK chars x 3 widths"
    );
}

#[test]
fn huge_500k_text_is_kept_while_drawn_and_dropped_when_unused() {
    let mut system = TextSystem::default();
    let style = TextStyle::new(14.);
    let labels: Vec<String> = (0..200).map(|i| format!("Label item {i}")).collect();
    for label in &labels {
        let _ = system.measure_text(label, &style, Some(160.));
        let _ = system.run_buffer(label, &style, Some(160.), None, None);
    }

    // One 500,000-character text (alone larger than both large-pool budgets).
    let huge = "word ".repeat(100_000);
    assert_eq!(huge.len(), 500_000);
    let _ = system.measure_text(&huge, &style, Some(600.));
    let _ = system.run_buffer(&huge, &style, Some(600.), None, None);

    // The huge text must not push out normal UI labels.
    let _ = cosmic_text::test_hooks::take_shaped_faces();
    for label in &labels {
        let _ = system.measure_text(label, &style, Some(160.));
        let _ = system.run_buffer(label, &style, Some(160.), None, None);
    }
    assert_eq!(
        cosmic_text::test_hooks::take_shaped_faces(),
        0,
        "500k text pushed out normal UI labels"
    );

    // While still drawn across frames, the huge text stays cached without reshaping.
    let _ = cosmic_text::test_hooks::take_shaped_faces();
    for _ in 0..5 {
        for label in &labels[..100] {
            let _ = system.run_buffer(label, &style, Some(160.), None, None);
        }
        let _ = system.measure_text(&huge, &style, Some(600.));
        let _ = system.run_buffer(&huge, &style, Some(600.), None, None);
    }
    assert_eq!(
        cosmic_text::test_hooks::take_shaped_faces(),
        0,
        "active 500k text must stay cached while drawn"
    );
    let held_while_active = system.cache_held_bytes();
    assert!(
        held_while_active > 30 << 20,
        "expected huge text bytes to be held while active, got {held_while_active}"
    );

    // Once no longer drawn for several thousand lookups, the huge text is dropped.
    for _ in 0..25 {
        for label in &labels {
            let _ = system.run_buffer(label, &style, Some(160.), None, None);
        }
    }
    let held_after_idle = system.cache_held_bytes();
    assert!(
        held_after_idle < 10 << 20,
        "unused 500k text stayed in cache after 5,000 lookups ({held_after_idle} bytes)"
    );
}

#[test]
fn growing_text_by_one_char_does_not_keep_old_versions() {
    let mut system = TextSystem::default();
    let style = TextStyle::new(14.);
    // Start at 1,500 CJK chars and append 1 char 300 times (~63 MiB shaped +
    // ~40 MiB laid out if all 300 versions were kept, each <= 512 KiB / 256 KiB).
    let mut growing = cjk_text(42, 1_500);
    let extra = cjk_text(99, 300);
    for ch in extra.chars() {
        growing.push(ch);
        let _ = system.measure_text(&growing, &style, Some(600.));
        let _ = system.run_buffer(&growing, &style, Some(600.), None, None);
    }
    let held = system.cache_held_bytes();
    assert!(
        held < 20 << 20,
        "growing text kept too many old versions: {held} bytes"
    );
    assert!(
        system.shaped_cache_len() < 80,
        "growing text kept {} shaped entries out of 300",
        system.shaped_cache_len()
    );
}

#[test]
fn unbounded_shortcut_boundary_exact_rtl_and_trailing_spaces() {
    let mut warm = TextSystem::default();
    let mut reference = TextSystem::default();
    let style = TextStyle::new(16.);

    // 1. Exact width, one ULP below, one ULP above, and within 1 px below.
    let plain = "Hello world test line";
    let exact = reference
        .shape_buffer(plain, &style, None, None)
        .layout_runs()
        .fold(0.0_f32, |w, r| w.max(r.line_w));
    let unbounded = warm.measure_text(plain, &style, None);
    let below_1ulp = warm.measure_text(plain, &style, Some(exact.next_down()));
    let expected_below_1ulp =
        measure_from_buffer(&reference.shape_buffer(plain, &style, Some(exact.next_down()), None));
    assert!(
        expected_below_1ulp.1 > unbounded.1,
        "fixture must wrap at exact.next_down()"
    );
    assert_eq!(below_1ulp, expected_below_1ulp);

    for width in [
        exact,
        exact.next_down(),
        exact.next_up(),
        exact - 0.5,
        exact - 1.0,
    ] {
        let got = warm.measure_text(plain, &style, Some(width));
        let want = measure_from_buffer(&reference.shape_buffer(plain, &style, Some(width), None));
        assert_eq!(got, want, "plain width {width} (exact={exact})");
    }

    // 2. RTL part and trailing spaces at exact, one bit below/above, and within 1 px.
    let cases = [
        ("שלום עולם abc def", style.clone()),
        ("abc שלום עולם", style.clone()),
        ("Hello world   ", style.clone()),
        ("Hello   ", style.clone()),
        ("設定 測試   ", style.clone()),
        (
            "שלום עולם abc def",
            TextStyle {
                letter_spacing: -1.5,
                ..style.clone()
            },
        ),
        (
            "Hello world   ",
            TextStyle {
                letter_spacing: 1.0,
                ..style.clone()
            },
        ),
        // Tiny line height forces the slow fallback path (`line_height < max_descent`).
        (
            "Hello world test line\nsecond",
            TextStyle {
                line_height: Some(0.5),
                ..style.clone()
            },
        ),
        (
            "שלום עולם abc def\nsecond",
            TextStyle {
                line_height: Some(0.5),
                ..style.clone()
            },
        ),
    ];

    for (text, st) in &cases {
        let line_w = reference
            .shape_buffer(text, st, None, None)
            .layout_runs()
            .fold(0.0_f32, |w, r| w.max(r.line_w));
        let _ = warm.measure_text(text, st, None);
        for width in [
            line_w,
            line_w.next_down(),
            line_w.next_up(),
            (line_w - 0.5).max(0.01),
            (line_w - 1.0).max(0.01),
            10.0,
        ] {
            let got = warm.measure_text(text, st, Some(width));
            let want = measure_from_buffer(&reference.shape_buffer(text, st, Some(width), None));
            assert_eq!(
                got, want,
                "shortcut boundary mismatch for {text:?} style={st:?} width={width} line_w={line_w}"
            );
        }
    }
}

#[test]
fn span_color_and_default_color_are_part_of_cache_keys() {
    let mut system = TextSystem::default();
    let style = TextStyle::new(16.);
    let red = Color::rgb(220, 20, 20);
    let green = Color::rgb(20, 200, 40);
    let blue = Color::rgb(30, 80, 230);
    let gray = Color::rgb(120, 120, 120);

    // 1. Span color must distinguish entries in both span_shaped_cache and span_layout_cache.
    let spans_red = vec![TextSpan::new("Status OK").color(red)];
    let spans_green = vec![TextSpan::new("Status OK").color(green)];
    let _ = system.measure_spans(&spans_red, &style, Some(200.));
    let buf_red = system.rich_buffer(&spans_red, &style, gray, Some(200.));
    let buf_green = system.rich_buffer(&spans_green, &style, gray, Some(200.));
    let red_colors: Vec<_> = buf_red
        .layout_runs()
        .flat_map(|r| r.glyphs.iter().map(|g| g.color_opt))
        .collect();
    let green_colors: Vec<_> = buf_green
        .layout_runs()
        .flat_map(|r| r.glyphs.iter().map(|g| g.color_opt))
        .collect();
    assert!(!red_colors.is_empty());
    assert!(red_colors
        .iter()
        .all(|c| *c == Some(glyphon::Color::rgba(red.0, red.1, red.2, red.3))));
    assert!(green_colors
        .iter()
        .all(|c| *c == Some(glyphon::Color::rgba(green.0, green.1, green.2, green.3))));

    // 2. Default color must distinguish entries in span_layout_cache.
    let spans_uncolored = vec![TextSpan::new("Default color check")];
    let buf_blue = system.rich_buffer(&spans_uncolored, &style, blue, Some(200.));
    let buf_gray = system.rich_buffer(&spans_uncolored, &style, gray, Some(200.));
    let blue_colors: Vec<_> = buf_blue
        .layout_runs()
        .flat_map(|r| r.glyphs.iter().map(|g| g.color_opt))
        .collect();
    let gray_colors: Vec<_> = buf_gray
        .layout_runs()
        .flat_map(|r| r.glyphs.iter().map(|g| g.color_opt))
        .collect();
    assert!(!blue_colors.is_empty());
    assert!(blue_colors
        .iter()
        .all(|c| *c == Some(glyphon::Color::rgba(blue.0, blue.1, blue.2, blue.3))));
    assert!(gray_colors
        .iter()
        .all(|c| *c == Some(glyphon::Color::rgba(gray.0, gray.1, gray.2, gray.3))));
}

#[test]
fn font_add_clears_span_layout_and_wrapped_advances() {
    let style = TextStyle::new(16.);
    let spans = vec![
        TextSpan::new("Span layout "),
        TextSpan::new("bold").weight(TextStyle::WEIGHT_BOLD),
    ];
    let default_color = Color::rgb(10, 20, 30);
    // Single uncut paragraph: if wrapped_cache.advances is NOT cleared,
    // make_wrapped reuses whole_paragraph_shape and shapes 0 faces!
    let short_wrapped = "Short";
    let wrap = TextWrap::words();

    let warm = |system: &mut TextSystem| {
        let _ = system.rich_buffer(&spans, &style, default_color, Some(140.));
        let _ = system.measure_wrapped(short_wrapped, &style, wrap, Some(200.));
    };
    let verify = |system: &mut TextSystem, label: &str| {
        assert_eq!(
            system.span_layout_cache_len(),
            0,
            "{label}: span_layout_cache not cleared"
        );
        assert_eq!(
            system.wrapped_advances_len(),
            0,
            "{label}: wrapped_cache.advances not cleared"
        );
        // Call rich_buffer directly (before measure_spans) to verify span_layout_cache missed.
        let _ = cosmic_text::test_hooks::take_shaped_faces();
        let _ = system.rich_buffer(&spans, &style, default_color, Some(140.));
        assert!(
            cosmic_text::test_hooks::take_shaped_faces() > 0,
            "{label}: rich_buffer did not reshape after font add"
        );
        // Call measure_wrapped on the uncut paragraph to verify advances missed.
        let _ = cosmic_text::test_hooks::take_shaped_faces();
        let _ = system.measure_wrapped(short_wrapped, &style, wrap, Some(200.));
        assert!(
            cosmic_text::test_hooks::take_shaped_faces() > 0,
            "{label}: wrapped advances were not cleared after font add"
        );
    };

    let mut s1 = TextSystem::default();
    warm(&mut s1);
    s1.add_font(TUFFY.to_vec());
    verify(&mut s1, "add_font");

    let mut s2 = TextSystem::default();
    warm(&mut s2);
    s2.add_shared_font(Arc::new(TUFFY));
    verify(&mut s2, "add_shared_font");

    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut s3 = TextSystem::default();
        warm(&mut s3);
        let path =
            std::env::temp_dir().join(format!("surface-685-font-extra-{}.ttf", std::process::id()));
        std::fs::write(&path, TUFFY).expect("write temp font");
        s3.add_font_file(&path).expect("add_font_file");
        let _ = std::fs::remove_file(&path);
        verify(&mut s3, "add_font_file");
    }
}

#[test]
fn shaped_and_layout_caches_enforce_byte_limits_and_count_entry_bytes() {
    let mut system = TextSystem::default();
    let style = TextStyle::new(14.);

    // 40 texts of 2,500 CJK chars: each ~325 KiB shaped (<= 512 KiB main threshold),
    // ~13 MiB total > 8 MiB main shaped cap, while count 40 << 4,096.
    for i in 0..40 {
        let text = cjk_text(10_000 + i, 2_500);
        let _ = system.measure_text(&text, &style, Some(600.));
    }
    let shaped_held = system.cache_held_bytes();
    assert!(
        shaped_held > 2 << 20,
        "shaped entry bytes not accounted for (held={shaped_held})"
    );
    assert!(
        system.shaped_cache_len() < 35,
        "shaped main table did not evict by byte limit (len={})",
        system.shaped_cache_len()
    );

    // 40 texts of 2,000 CJK chars painted: each ~170 KiB laid out (<= 256 KiB main threshold),
    // ~6.8 MiB total > 4 MiB main layout cap, while count 40 << 2,048.
    let mut paint_sys = TextSystem::default();
    for i in 0..40 {
        let text = cjk_text(20_000 + i, 2_000);
        let _ = paint_sys.run_buffer(&text, &style, Some(600.), None, None);
    }
    let layout_held = paint_sys.cache_held_bytes();
    assert!(
        layout_held > 2 << 20,
        "layout entry bytes not accounted for (held={layout_held})"
    );
    assert!(
        paint_sys.layout_cache_len() < 35,
        "layout main table did not evict by byte limit (len={})",
        paint_sys.layout_cache_len()
    );
}

#[test]
fn long_texts_over_budget_cyclic_rotation_do_not_reshape_all() {
    let style = TextStyle {
        line_height: Some(24.),
        ..TextStyle::new(16.)
    };
    let width = Some(600.);

    // 9 x 20,000 CJK fits completely in budget (0/9 reshaped).
    // 10 x 20,000 and 12 x 20,000 exceed the large-pool byte budget and must not
    // collapse to N/N reshaping per frame under sequential rotation.
    for (count, max_reshaped_per_frame) in [(9usize, 0usize), (10usize, 3usize), (12usize, 6usize)]
    {
        let texts: Vec<String> = (0..count).map(|i| cjk_text(0xC000 + i, 20_000)).collect();
        let mut system = TextSystem::default();
        for text in &texts {
            let _ = system.measure_text(text, &style, width);
            let _ = system.buffer_with_alignment(text, &style, width, None);
        }
        // Warmup 2 full frames of painting.
        for _ in 0..2 {
            for text in &texts {
                let b = system.buffer_with_alignment(text, &style, width, None);
                std::hint::black_box(b.layout_runs().count());
            }
        }
        // Check 3 full sequential paint frames.
        for frame in 0..3 {
            let mut reshaped = 0usize;
            for text in &texts {
                let _ = cosmic_text::test_hooks::take_shaped_faces();
                let b = system.buffer_with_alignment(text, &style, width, None);
                std::hint::black_box(b.layout_runs().count());
                if cosmic_text::test_hooks::take_shaped_faces() > 0 {
                    reshaped += 1;
                }
            }
            assert!(
                reshaped <= max_reshaped_per_frame,
                "{count}x20000 paint frame {frame} reshaped {reshaped}/{count} (max {max_reshaped_per_frame})"
            );
        }
        // Also check measure + paint frames.
        for _ in 0..2 {
            for text in &texts {
                let _ = system.measure_text(text, &style, width);
                let b = system.buffer_with_alignment(text, &style, width, None);
                std::hint::black_box(b.layout_runs().count());
            }
        }
        for frame in 0..3 {
            let mut reshaped = 0usize;
            for text in &texts {
                let _ = cosmic_text::test_hooks::take_shaped_faces();
                let _ = system.measure_text(text, &style, width);
                let b = system.buffer_with_alignment(text, &style, width, None);
                std::hint::black_box(b.layout_runs().count());
                if cosmic_text::test_hooks::take_shaped_faces() > 0 {
                    reshaped += 1;
                }
            }
            assert!(
                reshaped <= max_reshaped_per_frame,
                "{count}x20000 measure+paint frame {frame} reshaped {reshaped}/{count} (max {max_reshaped_per_frame})"
            );
        }
    }
}

#[test]
fn span_long_texts_over_budget_cyclic_rotation_do_not_reshape_all() {
    let style = TextStyle {
        line_height: Some(24.),
        ..TextStyle::new(16.)
    };
    let width = Some(600.);
    let default_color = Color::rgb(20, 20, 20);
    let count = 10usize;
    let texts: Vec<Vec<TextSpan>> = (0..count)
        .map(|i| vec![TextSpan::new(cjk_text(0xD000 + i, 20_000))])
        .collect();
    let mut system = TextSystem::default();
    for spans in &texts {
        let _ = system.measure_spans(spans, &style, width);
        let _ = system.rich_buffer(spans, &style, default_color, width);
    }
    for _ in 0..2 {
        for spans in &texts {
            let b = system.rich_buffer(spans, &style, default_color, width);
            std::hint::black_box(b.layout_runs().count());
        }
    }
    for frame in 0..3 {
        let mut reshaped = 0usize;
        for spans in &texts {
            let _ = cosmic_text::test_hooks::take_shaped_faces();
            let b = system.rich_buffer(spans, &style, default_color, width);
            std::hint::black_box(b.layout_runs().count());
            if cosmic_text::test_hooks::take_shaped_faces() > 0 {
                reshaped += 1;
            }
        }
        assert!(
            reshaped <= 3,
            "{count}x20000 span paint frame {frame} reshaped {reshaped}/{count} (max 3)"
        );
    }
}

#[test]
fn long_text_rotation_does_not_evict_normal_ui_texts() {
    let style = TextStyle {
        line_height: Some(24.),
        ..TextStyle::new(16.)
    };
    let labels: Vec<String> = (0..20).map(|i| format!("Button Label {i}")).collect();
    let long_texts: Vec<String> = (0..10).map(|i| cjk_text(0xE000 + i, 20_000)).collect();
    let mut system = TextSystem::default();

    for label in &labels {
        let _ = system.measure_text(label, &style, Some(200.));
        let _ = system.buffer_with_alignment(label, &style, Some(200.), None);
    }
    for _ in 0..3 {
        for text in &long_texts {
            let _ = system.buffer_with_alignment(text, &style, Some(600.), None);
        }
    }
    let _ = cosmic_text::test_hooks::take_shaped_faces();
    for label in &labels {
        let _ = system.buffer_with_alignment(label, &style, Some(200.), None);
    }
    assert_eq!(
        cosmic_text::test_hooks::take_shaped_faces(),
        0,
        "rotating over-budget long texts must not evict normal UI labels"
    );
}

#[test]
fn cold_measure_text_populates_layout_cache_for_immediate_paint() {
    let mut system = TextSystem::default();
    let style = TextStyle {
        line_height: Some(20.),
        ..TextStyle::new(14.)
    };
    let text = "Small UI label measured once before immediate paint.";

    assert_eq!(system.layout_cache_len(), 0);
    let _ = system.measure_text(text, &style, Some(240.));
    assert_eq!(
        system.layout_cache_len(),
        1,
        "cold measure_text must populate layout_cache for the measured width"
    );

    let hits_before = system.layout_cache_hits();
    let _ = system.buffer_with_alignment(text, &style, Some(240.), None);
    assert_eq!(
        system.layout_cache_hits(),
        hits_before + 1,
        "immediate paint at the same width must hit layout_cache"
    );

    // Warm width probes must NOT build extra laid-out buffers.
    let _ = system.measure_text(text, &style, Some(180.));
    let _ = system.measure_text(text, &style, Some(120.));
    assert_eq!(
        system.layout_cache_len(),
        1,
        "warm width probes must not allocate extra layout_cache buffers"
    );
}

#[test]
fn large_pool_working_set_shift_plain_and_spans_converges() {
    let style = TextStyle {
        line_height: Some(24.),
        ..TextStyle::new(16.)
    };
    let width = Some(600.);
    let default_color = Color::rgb(20, 20, 20);

    let stale_plain: Vec<String> = (0..9).map(|i| cjk_text(0xA000 + i, 20_000)).collect();
    let stale_spans: Vec<Vec<TextSpan>> = (0..9)
        .map(|i| vec![TextSpan::new(cjk_text(0xB000 + i, 20_000))])
        .collect();

    for active_count in [3usize, 8usize] {
        let active_plain: Vec<String> = (0..active_count)
            .map(|i| cjk_text(0xF000 + i, 20_000))
            .collect();
        let mut sys = TextSystem::default();
        for _ in 0..2 {
            for t in &stale_plain {
                let b = sys.buffer_with_alignment(t, &style, width, None);
                std::hint::black_box(b.layout_runs().count());
            }
        }
        for _ in 0..8 {
            for t in &active_plain {
                let _ = sys.measure_text(t, &style, width);
                let b = sys.buffer_with_alignment(t, &style, width, None);
                std::hint::black_box(b.layout_runs().count());
            }
        }
        let _ = cosmic_text::test_hooks::take_shaped_faces();
        for _ in 0..2 {
            for t in &active_plain {
                let b = sys.buffer_with_alignment(t, &style, width, None);
                std::hint::black_box(b.layout_runs().count());
            }
        }
        let faces = cosmic_text::test_hooks::take_shaped_faces();
        assert_eq!(
            faces, 0,
            "plain working-set shift (9 stale -> {active_count} active) reshaped {faces} faces"
        );

        let active_spans: Vec<Vec<TextSpan>> = (0..active_count)
            .map(|i| vec![TextSpan::new(cjk_text(0x1_0000 + i, 20_000))])
            .collect();
        let mut span_sys = TextSystem::default();
        for _ in 0..2 {
            for sp in &stale_spans {
                let b = span_sys.rich_buffer(sp, &style, default_color, width);
                std::hint::black_box(b.layout_runs().count());
            }
        }
        for _ in 0..8 {
            for sp in &active_spans {
                let b = span_sys.rich_buffer(sp, &style, default_color, width);
                std::hint::black_box(b.layout_runs().count());
            }
        }
        let _ = cosmic_text::test_hooks::take_shaped_faces();
        for _ in 0..2 {
            for sp in &active_spans {
                let b = span_sys.rich_buffer(sp, &style, default_color, width);
                std::hint::black_box(b.layout_runs().count());
            }
        }
        let span_faces = cosmic_text::test_hooks::take_shaped_faces();
        assert_eq!(
            span_faces, 0,
            "span working-set shift (9 stale -> {active_count} active) reshaped {span_faces} faces"
        );
    }
}

#[test]
fn wide_ltr_layout_reuse_matches_fresh_across_boundaries() {
    let mut system = TextSystem::default();
    let samples = [
        "Hello Surface layout reuse",
        "Hello trailing spaces   ",
        "中文寬度重用測試   ",
        "Line 1\nLine 2\r\nLine 3",
        "مرحبا بالعالم",
        "Mixed English مرحبا 中文",
    ];
    let styles = [
        TextStyle {
            line_height: Some(20.),
            ..TextStyle::new(14.)
        },
        TextStyle {
            line_height: Some(24.),
            letter_spacing: 1.5,
            ..TextStyle::new(16.)
        },
        TextStyle {
            line_height: Some(22.),
            letter_spacing: -0.3,
            ..TextStyle::new(15.)
        },
    ];
    for text in samples {
        for style in &styles {
            let fresh_unbounded = system.shape_buffer(text, style, None, None);
            let natural_w = fresh_unbounded
                .layout_runs()
                .fold(0f32, |w, r| w.max(r.line_w));
            let ulp_down = f32::from_bits(natural_w.to_bits().saturating_sub(1));
            let ulp_up = f32::from_bits(natural_w.to_bits().saturating_add(1));
            let widths = [
                None,
                Some(natural_w),
                Some(ulp_down),
                Some(ulp_up),
                Some((natural_w - 0.001).max(0.01)),
                Some(natural_w + 0.001),
                Some(natural_w + 200.),
            ];
            let _ = system.measure_text(text, style, None);
            for w in widths {
                for align in [
                    None,
                    Some(TextAlignment::Left),
                    Some(TextAlignment::Center),
                    Some(TextAlignment::Right),
                ] {
                    let cached = system.buffer_with_alignment(text, style, w, align);
                    let fresh = system.shape_buffer(text, style, w, align);
                    assert_eq!(
                        snapshot_buffer(&cached),
                        snapshot_buffer(&fresh),
                        "mismatch for text={text:?} w={w:?} align={align:?} ls={}",
                        style.letter_spacing
                    );
                }
            }
        }
    }
    // Verify add_font clears reused width=None buffers cleanly.
    system.add_font(TUFFY.to_vec());
    assert_eq!(system.layout_cache_len(), 0);
    assert_eq!(system.size_cache_len(), 0);
    assert_eq!(system.shaped_cache_len(), 0);
}

#[test]
fn long_texts_8_to_12_consecutive_frames_zero_reshapes_and_zero_relayouts() {
    let style = TextStyle {
        line_height: Some(24.),
        ..TextStyle::new(16.)
    };
    let width = Some(600.);

    for count in [8usize, 9, 10, 11, 12] {
        let texts: Vec<String> = (0..count).map(|i| cjk_text(0xC000 + i, 20_000)).collect();
        let mut system = TextSystem::default();
        for text in &texts {
            let _ = system.measure_text(text, &style, width);
            let _ = system.buffer_with_alignment(text, &style, width, None);
        }
        // Warmup 2 full paint frames.
        for _ in 0..2 {
            for text in &texts {
                let b = system.buffer_with_alignment(text, &style, width, None);
                std::hint::black_box(b.layout_runs().count());
            }
        }
        // 6 consecutive paint frames: 0 reshapes and 100% layout_cache hits.
        for frame in 0..6 {
            let hits_before = system.layout_cache_hits();
            let _ = cosmic_text::test_hooks::take_shaped_faces();
            for text in &texts {
                let b = system.buffer_with_alignment(text, &style, width, None);
                std::hint::black_box(b.layout_runs().count());
            }
            let faces = cosmic_text::test_hooks::take_shaped_faces();
            let hits = system.layout_cache_hits() - hits_before;
            assert_eq!(
                faces, 0,
                "{count}x20000 paint frame {frame} reshaped {faces} faces"
            );
            assert_eq!(
                hits, count as u64,
                "{count}x20000 paint frame {frame} hit layout_cache {hits}/{count}"
            );
        }
        // 6 consecutive measure+paint frames: 0 reshapes and 100% layout_cache hits.
        for _ in 0..2 {
            for text in &texts {
                let _ = system.measure_text(text, &style, width);
                let b = system.buffer_with_alignment(text, &style, width, None);
                std::hint::black_box(b.layout_runs().count());
            }
        }
        for frame in 0..6 {
            let hits_before = system.layout_cache_hits();
            let _ = cosmic_text::test_hooks::take_shaped_faces();
            for text in &texts {
                let _ = system.measure_text(text, &style, width);
                let b = system.buffer_with_alignment(text, &style, width, None);
                std::hint::black_box(b.layout_runs().count());
            }
            let faces = cosmic_text::test_hooks::take_shaped_faces();
            let hits = system.layout_cache_hits() - hits_before;
            assert_eq!(
                faces, 0,
                "{count}x20000 mp frame {frame} reshaped {faces} faces"
            );
            assert_eq!(
                hits, count as u64,
                "{count}x20000 mp frame {frame} hit layout_cache {hits}/{count}"
            );
        }
    }
}

#[test]
fn plain_and_spans_large_pools_do_not_evict_each_other() {
    let style = TextStyle {
        line_height: Some(24.),
        ..TextStyle::new(16.)
    };
    let width = Some(600.);
    let default_color = Color::rgb(20, 20, 20);
    let plain: Vec<String> = (0..10).map(|i| cjk_text(0x2_0000 + i, 20_000)).collect();
    let spans: Vec<Vec<TextSpan>> = (0..10)
        .map(|i| vec![TextSpan::new(cjk_text(0x3_0000 + i, 20_000))])
        .collect();
    let mut system = TextSystem::default();

    for t in &plain {
        let _ = system.buffer_with_alignment(t, &style, width, None);
    }
    for sp in &spans {
        let _ = system.rich_buffer(sp, &style, default_color, width);
    }
    for frame in 0..3 {
        let _ = cosmic_text::test_hooks::take_shaped_faces();
        for t in &plain {
            let b = system.buffer_with_alignment(t, &style, width, None);
            std::hint::black_box(b.layout_runs().count());
        }
        for sp in &spans {
            let b = system.rich_buffer(sp, &style, default_color, width);
            std::hint::black_box(b.layout_runs().count());
        }
        let faces = cosmic_text::test_hooks::take_shaped_faces();
        assert_eq!(
            faces, 0,
            "plain+spans frame {frame} reshaped {faces} faces (pools evicted each other)"
        );
    }
}
