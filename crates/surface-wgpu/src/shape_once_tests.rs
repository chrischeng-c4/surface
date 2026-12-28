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
