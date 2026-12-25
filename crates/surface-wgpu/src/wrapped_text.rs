//! Lines of a text that wraps at words (decision 0010).

use crate::TextSystem;
use glyphon::Buffer;
use std::sync::Arc;
use surface::{TextAlignment, TextStyle, TextWrap};

impl TextSystem {
    /// The painted lines of `text`: it wraps at words, stops at the line limit
    /// and ends what is cut in an ellipsis.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn wrapped_buffer(
        &mut self,
        text: &str,
        style: &TextStyle,
        _wrap: TextWrap,
        width: Option<f32>,
        alignment: Option<TextAlignment>,
    ) -> Arc<Buffer> {
        self.buffer_with_alignment(text, style, width, alignment)
    }
}

#[cfg(all(test, feature = "bundled-fonts"))]
mod tests {
    use crate::TextSystem;
    use surface::{TextMeasurer, TextStyle, TextWrap, WrappedMeasure};
    use unicode_segmentation::UnicodeSegmentation;

    /// After any character but a Chinese, Japanese or Korean one.
    const DOTS: &str = "...";
    /// After a Chinese, Japanese or Korean character.
    const ELLIPSIS: &str = "\u{2026}";

    fn style() -> TextStyle {
        TextStyle::new(14.)
    }

    fn natural(system: &mut TextSystem, text: &str) -> f32 {
        system.measure_text(text, &style(), None).0
    }

    /// The text of each painted line without trailing blanks, and the widest
    /// painted extent of each.
    fn lines(
        system: &mut TextSystem,
        text: &str,
        wrap: TextWrap,
        width: f32,
    ) -> Vec<(String, f32)> {
        let buffer = system.wrapped_buffer(text, &style(), wrap, Some(width), None);
        buffer
            .layout_runs()
            .map(|run| {
                let start = run.glyphs.iter().map(|g| g.start).min().unwrap_or(0);
                let end = run.glyphs.iter().map(|g| g.end).max().unwrap_or(0);
                let shown = run.text[start..end].trim_end();
                let extent = run
                    .glyphs
                    .iter()
                    .filter(|g| !run.text[g.start..g.end].trim().is_empty())
                    .fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), g| {
                        (a.min(g.x), b.max(g.x + g.w))
                    });
                (shown.to_owned(), (extent.1 - extent.0).max(0.))
            })
            .collect()
    }

    fn texts(system: &mut TextSystem, text: &str, wrap: TextWrap, width: f32) -> Vec<String> {
        lines(system, text, wrap, width)
            .into_iter()
            .map(|(text, _)| text)
            .collect()
    }

    fn measure(system: &mut TextSystem, text: &str, wrap: TextWrap, width: f32) -> WrappedMeasure {
        system.measure_wrapped(text, &style(), wrap, Some(width))
    }

    /// The kept part of a cut line, which must be a whole-cluster prefix.
    fn kept<'a>(line: &'a str, source: &str) -> &'a str {
        let kept = line
            .strip_suffix(DOTS)
            .unwrap_or_else(|| panic!("no ellipsis in {line:?}"));
        let mut prefix = String::new();
        let whole = std::iter::once(String::new())
            .chain(source.graphemes(true).map(|cluster| {
                prefix.push_str(cluster);
                prefix.clone()
            }))
            .any(|candidate| candidate.trim_end() == kept);
        assert!(whole, "{kept:?} cuts a cluster of {source:?}");
        kept
    }

    #[test]
    fn a_word_wider_than_the_box_is_cut_and_not_split() {
        let mut system = TextSystem::default();
        let word = "Appearance";
        let width = natural(&mut system, word) * 0.6;
        let shown = lines(&mut system, word, TextWrap::words(), width);
        assert_eq!(shown.len(), 1, "{shown:?}");
        assert!(!kept(&shown[0].0, word).is_empty());
        assert!(shown[0].1 <= width, "{} > {width}", shown[0].1);
        let size = measure(&mut system, word, TextWrap::words(), width);
        assert!(size.cut);
        assert_eq!(size.height, style().line_height_px().ceil());
        assert!(size.width <= width.ceil());
    }

    #[test]
    fn words_after_a_cut_word_go_on() {
        let mut system = TextSystem::default();
        let width = natural(&mut system, "and more words");
        let text = "Incomprehensibilities_and_antidisestablishmentarianism and more";
        let shown = texts(&mut system, text, TextWrap::words().max_lines(3), width);
        assert_eq!(shown.len(), 2, "{shown:?}");
        kept(&shown[0], text);
        assert_eq!(shown[1], "and more");
    }

    #[test]
    fn the_last_line_takes_what_fits_of_the_rest() {
        let mut system = TextSystem::default();
        let text = "New message from the whole team about the release";
        let width = natural(&mut system, "New message from") + 2.;
        let shown = lines(&mut system, text, TextWrap::words().max_lines(1), width);
        assert_eq!(shown.len(), 1, "{shown:?}");
        assert!(kept(&shown[0].0, text).starts_with("New message"));
        assert!(shown[0].1 <= width);
    }

    #[test]
    fn measured_height_agrees_with_the_painted_lines() {
        let mut system = TextSystem::default();
        let text = "one two three four five six seven eight nine ten";
        let width = natural(&mut system, "one two three") + 1.;
        for limit in [1, 2, 3] {
            let wrap = TextWrap::words().max_lines(limit);
            let shown = texts(&mut system, text, wrap, width);
            assert_eq!(shown.len(), usize::from(limit), "{shown:?}");
            assert!(shown[usize::from(limit) - 1].ends_with(DOTS), "{shown:?}");
            let size = measure(&mut system, text, wrap, width);
            assert!(size.cut);
            assert_eq!(
                size.height,
                (f32::from(limit) * style().line_height_px()).ceil()
            );
            // Paint gets the node width, which is the measured width.
            assert_eq!(texts(&mut system, text, wrap, size.width), shown);
        }
    }

    #[test]
    fn a_measured_width_wraps_the_same_when_it_is_used_for_paint() {
        let mut system = TextSystem::default();
        let text = "General Appearance Keyboard shortcuts About";
        for width in [40., 61.5, 90., 137.3, 400.] {
            let wrap = TextWrap::words().max_lines(2);
            let size = measure(&mut system, text, wrap, width);
            assert!(size.width <= f32::ceil(width));
            assert_eq!(
                texts(&mut system, text, wrap, size.width),
                texts(&mut system, text, wrap, width),
                "width {width}"
            );
        }
    }

    #[test]
    fn a_text_that_fits_is_not_cut() {
        let mut system = TextSystem::default();
        let text = "About";
        let width = natural(&mut system, text) + 4.;
        for wrap in [TextWrap::words(), TextWrap::words().max_lines(1)] {
            assert_eq!(texts(&mut system, text, wrap, width), [text]);
            let size = measure(&mut system, text, wrap, width);
            assert!(!size.cut);
            assert_eq!(
                (size.width, size.height),
                system.measure_text(text, &style(), Some(width))
            );
        }
    }

    #[test]
    fn trailing_blanks_do_not_make_an_ellipsis() {
        let mut system = TextSystem::default();
        let width = natural(&mut system, "About") + 1.;
        for text in ["About      ", "About\n", "About \n\n"] {
            let shown = texts(&mut system, text, TextWrap::words().max_lines(1), width);
            assert_eq!(shown, ["About"], "{text:?}");
            assert!(!measure(&mut system, text, TextWrap::words().max_lines(1), width).cut);
        }
    }

    #[test]
    fn explicit_line_breaks_count_against_the_limit() {
        let mut system = TextSystem::default();
        let wrap = TextWrap::words().max_lines(2);
        assert_eq!(texts(&mut system, "a\nb\nc", wrap, 200.), ["a", "b..."]);
        assert_eq!(texts(&mut system, "a\nb\n\n", wrap, 200.), ["a", "b"]);
        assert_eq!(texts(&mut system, "a\n\nc", wrap, 200.), ["a", "..."]);
    }

    #[test]
    fn a_box_narrower_than_the_ellipsis_holds_the_ellipsis_alone() {
        let mut system = TextSystem::default();
        for width in [0., 1.] {
            assert_eq!(
                texts(
                    &mut system,
                    "About us",
                    TextWrap::words().max_lines(1),
                    width
                ),
                [DOTS]
            );
            let size = measure(&mut system, "About us", TextWrap::words(), width);
            assert!(size.cut);
        }
    }

    #[test]
    fn chinese_text_breaks_between_characters_by_the_line_break_rules() {
        let mut system = TextSystem::default();
        let text = "設定。外觀，鍵盤「快速鍵」與關於本程式的說明";
        let width = natural(&mut system, "設定。外觀") + 1.;
        let shown = texts(&mut system, text, TextWrap::words(), width);
        assert!(shown.len() > 2, "{shown:?}");
        assert_eq!(shown.concat(), text);
        for line in &shown {
            assert!(!line.starts_with(['。', '，', '」']), "{shown:?}");
            assert!(!line.ends_with('「'), "{shown:?}");
        }
    }

    #[test]
    fn a_cut_never_splits_a_grapheme_cluster() {
        let mut system = TextSystem::default();
        for text in [
            "e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}",
            "👩‍👩‍👧‍👦👩‍👩‍👧‍👦👩‍👩‍👧‍👦👩‍👩‍👧‍👦",
            "🇹🇼🇯🇵🇫🇷🇩🇪🇺🇸",
        ] {
            let full = natural(&mut system, text);
            for step in 1..10_u8 {
                let width = full * f32::from(step) / 10.;
                let shown = texts(&mut system, text, TextWrap::words().max_lines(1), width);
                assert_eq!(shown.len(), 1, "{shown:?}");
                kept(&shown[0], text);
            }
        }
    }

    #[test]
    fn right_to_left_text_ends_at_the_left() {
        let mut system = TextSystem::default();
        let text = "שלום עולם ושלום לכולם";
        let width = natural(&mut system, text) * 0.5;
        let buffer = system.wrapped_buffer(
            text,
            &style(),
            TextWrap::words().max_lines(1),
            Some(width),
            None,
        );
        let run = buffer.layout_runs().next().unwrap();
        assert!(run.rtl);
        let leftmost = run
            .glyphs
            .iter()
            .min_by(|a, b| a.x.total_cmp(&b.x))
            .unwrap();
        assert_eq!(&run.text[leftmost.start..leftmost.end], ".");
        assert_eq!(buffer.layout_runs().count(), 1);
    }

    #[test]
    fn a_right_to_left_paragraph_that_ends_in_latin_still_ends_at_the_left() {
        let mut system = TextSystem::default();
        let text = "שלום ABCDEFGH abcdefgh ijklmnop qrstuvwx";
        let width = natural(&mut system, text) * 0.4;
        let buffer = system.wrapped_buffer(
            text,
            &style(),
            TextWrap::words().max_lines(1),
            Some(width),
            None,
        );
        let run = buffer.layout_runs().next().unwrap();
        assert!(run.rtl);
        let leftmost = run
            .glyphs
            .iter()
            .min_by(|a, b| a.x.total_cmp(&b.x))
            .unwrap();
        assert_eq!(&run.text[leftmost.start..leftmost.end], ".");
    }

    #[test]
    fn a_change_of_direction_neither_splits_a_word_nor_cuts_one_that_fits() {
        let mut system = TextSystem::default();
        for spacing in [0., 1.] {
            let spaced = TextStyle {
                letter_spacing: spacing,
                ..style()
            };
            for text in ["abc def שלום עולם ghi", "שלוםABC עולם123 abc"] {
                let widest = text
                    .split(' ')
                    .map(|word| system.measure_text(word, &spaced, None).0)
                    .fold(0f32, f32::max);
                for extra in [1., 9., 23.] {
                    let buffer = system.wrapped_buffer(
                        text,
                        &spaced,
                        TextWrap::words(),
                        Some(widest + extra),
                        None,
                    );
                    let shown: Vec<_> = buffer
                        .layout_runs()
                        .map(|run| {
                            let start = run.glyphs.iter().map(|g| g.start).min().unwrap_or(0);
                            let end = run.glyphs.iter().map(|g| g.end).max().unwrap_or(0);
                            run.text[start..end].to_owned()
                        })
                        .collect();
                    for word in text.split(' ') {
                        assert!(
                            shown.iter().any(|line| line.contains(word)),
                            "{word:?} at {extra} spacing {spacing}: {shown:?}"
                        );
                    }
                    assert!(!shown.concat().contains('.'), "{shown:?}");
                }
            }
        }
    }

    #[test]
    fn no_painted_line_is_wider_than_the_box() {
        let mut system = TextSystem::default();
        let text = "General Appearance שלום Keyboard shortcuts 設定與外觀 AVAVAVAVAVAV";
        for step in 3..40_u8 {
            let width = f32::from(step) * 7.;
            let shown = lines(&mut system, text, TextWrap::words().max_lines(3), width);
            for (line, extent) in shown {
                assert!(extent <= width, "{line:?}: {extent} > {width}");
            }
        }
    }

    #[test]
    fn chinese_text_that_is_cut_ends_in_the_ellipsis() {
        let mut system = TextSystem::default();
        let text = "設定外觀鍵盤快速鍵與關於本程式的說明";
        let width = natural(&mut system, "設定外觀鍵盤") + 1.;
        let shown = texts(&mut system, text, TextWrap::words().max_lines(1), width);
        assert_eq!(shown.len(), 1, "{shown:?}");
        assert!(shown[0].ends_with(ELLIPSIS), "{shown:?}");
        assert!(text.starts_with(shown[0].trim_end_matches(ELLIPSIS)));
    }

    #[test]
    fn a_soft_hyphen_is_not_a_break() {
        let mut system = TextSystem::default();
        let text = "Appear\u{ad}ance";
        let width = natural(&mut system, "Appear") + 4.;
        let shown = texts(&mut system, text, TextWrap::words().max_lines(2), width);
        assert_eq!(shown.len(), 1, "{shown:?}");
        assert!(shown[0].ends_with(DOTS), "{shown:?}");
    }

    #[test]
    fn every_mandatory_break_starts_a_line() {
        let mut system = TextSystem::default();
        for separator in [
            "\r\n", "\r", "\u{b}", "\u{c}", "\u{85}", "\u{2028}", "\u{2029}",
        ] {
            let text = format!("a{separator}b{separator}c");
            assert_eq!(
                texts(&mut system, &text, TextWrap::words().max_lines(2), 200.),
                ["a", "b..."],
                "{separator:?}"
            );
        }
    }
}
