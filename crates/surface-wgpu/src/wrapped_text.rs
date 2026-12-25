//! Lines of a text that wraps at words (decision 0010).
//!
//! cosmic-text has no line limit and no ellipsis, and it looks for break
//! points in each run of one direction on its own. So this module shapes each
//! paragraph once without wrapping, chooses the lines from the widths of its
//! clusters, and shapes those lines.

use crate::text::{shaped_style_key, usable_line_height, ShapedStyleKey, SHAPED_CACHE_CAPACITY};
use crate::TextSystem;
use glyphon::cosmic_text::{Align, AttrsList, BufferLine, LineEnding};
use glyphon::{Attrs, Buffer, Metrics, Shaping, Weight, Wrap};
use std::borrow::Cow;
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::sync::Arc;
use surface::{TextAlignment, TextStyle, TextWrap, WrappedMeasure};
use unicode_linebreak::linebreaks;
use unicode_segmentation::UnicodeSegmentation;

/// Widths are sums of glyph advances, so they can differ in the last digits.
const SLACK: f32 = 0.001;
/// How often a cut line that is still too wide loses one more cluster before
/// only the ellipsis is left. Shapes can change at the cut.
const REFITS: usize = 8;
/// The bytes of text that the cache of lines holds, apart from its two newest
/// entries: the measure and the paint of one long text.
const WRAPPED_CACHE_BYTES: usize = 256 << 10;

/// The painted lines of a wrapped text.
#[derive(Clone)]
pub(crate) struct Wrapped {
    pub(crate) buffer: Arc<Buffer>,
    /// Part of the text is not painted.
    pub(crate) cut: bool,
}

struct Entry {
    text: Arc<str>,
    style: ShapedStyleKey,
    lines: Option<u16>,
    wrapped: Wrapped,
    last_used: u64,
}

impl Entry {
    /// The text of the key and the text of the painted lines.
    fn bytes(&self) -> usize {
        let painted = self.wrapped.buffer.lines.iter().map(|l| l.text().len());
        self.text.len() + painted.sum::<usize>()
    }
}

/// The lines of the texts that wrap, shared by layout and paint. It holds as
/// many entries as the cache of shaped text and a bounded number of bytes, and
/// drops the least recent entry first.
#[derive(Default)]
pub(crate) struct WrappedCache {
    entries: HashMap<u64, Entry>,
    bytes: usize,
    tick: u64,
    /// The width of "..." (true) and of the ellipsis character, by style.
    marks: HashMap<(ShapedStyleKey, bool), f32>,
    #[cfg(test)]
    misses: u64,
    /// The lines that were shaped, here and in the plain path.
    #[cfg(test)]
    pub(crate) shapings: u64,
}

impl WrappedCache {
    pub(crate) fn clear(&mut self) {
        self.entries.clear();
        self.marks.clear();
        self.bytes = 0;
    }

    fn remove(&mut self, hash: u64) {
        if let Some(old) = self.entries.remove(&hash) {
            self.bytes -= old.bytes();
        }
    }

    fn insert(&mut self, hash: u64, entry: Entry) {
        self.remove(hash);
        let bytes = entry.bytes();
        while self.entries.len() >= SHAPED_CACHE_CAPACITY
            || (self.entries.len() > 1 && self.bytes + bytes > WRAPPED_CACHE_BYTES)
        {
            let oldest = self.entries.iter().min_by_key(|(_, e)| e.last_used);
            let Some(oldest) = oldest.map(|(key, _)| *key) else {
                break;
            };
            self.remove(oldest);
        }
        self.bytes += bytes;
        self.entries.insert(hash, entry);
    }
}

/// A line before it is shaped.
struct Line<'a> {
    /// The paragraph from the start of this line.
    rest: &'a str,
    /// The bytes of `rest` that the line holds.
    len: usize,
    /// The paragraph reads from right to left.
    rtl: bool,
    cut: bool,
    /// The advances of the whole paragraph. None without a width.
    advance: Rc<[f32]>,
}

/// A cut line whose width is still to be checked.
struct Open {
    index: usize,
    /// Where each shorter prefix that can be kept ends, the longest last.
    ends: Vec<usize>,
    refits: usize,
}

/// The mandatory breaks of UAX #14.
fn paragraphs(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut start = 0;
    let mut done = false;
    std::iter::from_fn(move || {
        if done {
            return None;
        }
        let from = start;
        let rest = &text[from..];
        let ends = |c| {
            matches!(
                c,
                '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}'
            )
        };
        let Some((at, c)) = rest.char_indices().find(|&(_, c)| ends(c)) else {
            done = true;
            return Some((from, rest));
        };
        let pair = c == '\r' && rest[at + 1..].starts_with('\n');
        start = from + at + if pair { 2 } else { c.len_utf8() };
        Some((from, &rest[..at]))
    })
}

fn visible(text: &str) -> bool {
    !text.chars().all(char::is_whitespace)
}

/// A letter of a right-to-left script.
fn right_to_left(c: char) -> bool {
    matches!(c, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}'
        | '\u{10800}'..='\u{10fff}' | '\u{1e800}'..='\u{1efff}')
        && c.is_alphabetic()
}

/// Chinese, Japanese and Korean characters.
fn east_asian(c: char) -> bool {
    matches!(c, '\u{1100}'..='\u{11ff}' | '\u{3000}'..='\u{33ff}' | '\u{3400}'..='\u{4dbf}'
        | '\u{4e00}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}' | '\u{f900}'..='\u{faff}'
        | '\u{ff00}'..='\u{ff60}' | '\u{20000}'..='\u{3ffff}')
}

/// The default face has a one em "…" at half height, which suits Chinese only.
fn ellipsis_after(kept: &str) -> &'static str {
    if kept.chars().next_back().is_some_and(east_asian) {
        "\u{2026}"
    } else {
        "..."
    }
}

/// The marks that end the embeddings and isolates that `text` leaves open, so
/// that the ellipsis takes the direction of the paragraph.
fn closing_marks(text: &str) -> String {
    let mut open = Vec::new();
    for c in text.chars() {
        match c {
            '\u{202a}' | '\u{202b}' | '\u{202d}' | '\u{202e}' => open.push('\u{202c}'),
            '\u{2066}'..='\u{2068}' => open.push('\u{2069}'),
            '\u{202c}' | '\u{2069}' if open.last() == Some(&c) => {
                open.pop();
            }
            _ => {}
        }
    }
    open.into_iter().rev().collect()
}

/// The mark that keeps a line in the direction of its paragraph, if its own
/// first letter says otherwise.
fn direction_mark(line: &str, rtl: bool) -> &'static str {
    // A line without letters would be shaped from left to right.
    let own = line
        .chars()
        .find(|c| c.is_alphabetic())
        .is_some_and(right_to_left);
    match (rtl, own) {
        (true, false) => "\u{200f}",
        (false, true) => "\u{200e}",
        _ => "",
    }
}

impl TextSystem {
    /// The painted lines of `text`: it wraps at words, stops at the line limit
    /// and ends what is cut in an ellipsis.
    pub(crate) fn wrapped_buffer(
        &mut self,
        text: &str,
        style: &TextStyle,
        wrap: TextWrap,
        width: Option<f32>,
        alignment: Option<TextAlignment>,
    ) -> Arc<Buffer> {
        self.wrapped(text, style, wrap, width, alignment).buffer
    }

    /// The buffer that paints a run of static text.
    pub(crate) fn run_buffer(
        &mut self,
        text: &str,
        style: &TextStyle,
        width: Option<f32>,
        alignment: Option<TextAlignment>,
        wrap: Option<TextWrap>,
    ) -> Arc<Buffer> {
        match wrap {
            Some(wrap) => self.wrapped_buffer(text, style, wrap, width, alignment),
            None => self.buffer_with_alignment(text, style, width, alignment),
        }
    }

    pub(crate) fn wrapped(
        &mut self,
        text: &str,
        style: &TextStyle,
        wrap: TextWrap,
        width: Option<f32>,
        alignment: Option<TextAlignment>,
    ) -> Wrapped {
        let key = shaped_style_key(style, width, alignment);
        let lines = wrap.line_limit();
        let mut hasher = DefaultHasher::new();
        (text, &key, lines).hash(&mut hasher);
        let hash = hasher.finish();
        self.wrapped_cache.tick += 1;
        let tick = self.wrapped_cache.tick;
        if let Some(entry) = self.wrapped_cache.entries.get_mut(&hash) {
            if entry.text.as_ref() == text && entry.style == key && entry.lines == lines {
                entry.last_used = tick;
                return entry.wrapped.clone();
            }
        }
        #[cfg(test)]
        {
            self.wrapped_cache.misses += 1;
        }
        // The alignment moves the lines and does not choose them.
        let wrapped = if alignment.is_some() {
            let base = self.wrapped(text, style, wrap, width, None);
            Wrapped {
                buffer: Arc::new(self.aligned(&base.buffer, alignment)),
                cut: base.cut,
            }
        } else {
            self.make_wrapped(text, style, wrap, width)
        };
        let entry = Entry {
            text: text.into(),
            style: key,
            lines,
            wrapped: wrapped.clone(),
            last_used: tick,
        };
        self.wrapped_cache.insert(hash, entry);
        wrapped
    }

    /// The same shaped lines, laid out again.
    fn aligned(&mut self, base: &Buffer, alignment: Option<TextAlignment>) -> Buffer {
        let mut buffer = Buffer::new(&mut self.fonts, base.metrics());
        buffer.set_size(&mut self.fonts, base.size().0, None);
        buffer.set_wrap(&mut self.fonts, Wrap::None);
        buffer.lines.clone_from(&base.lines);
        let align = alignment.map(|alignment| match alignment {
            TextAlignment::Left => Align::Left,
            TextAlignment::Center => Align::Center,
            TextAlignment::Right => Align::Right,
        });
        for line in &mut buffer.lines {
            line.set_align(align);
        }
        buffer.shape_until_scroll(&mut self.fonts, false);
        buffer
    }

    fn make_wrapped(
        &mut self,
        text: &str,
        style: &TextStyle,
        wrap: TextWrap,
        width: Option<f32>,
    ) -> Wrapped {
        let metrics = Metrics::new(style.font_size, usable_line_height(style));
        if !self.has_font() {
            return Wrapped {
                buffer: Arc::new(Buffer::new(&mut self.fonts, metrics)),
                cut: false,
            };
        }
        // A tab stop counts from the start of a line, so a line could grow
        // when it is shaped alone. Static text shows one space instead.
        let text: Cow<'_, str> = if text.contains('\t') {
            text.replace('\t', " ").into()
        } else {
            text.into()
        };
        let text = text.as_ref();
        let width = width.map(|w| w.max(0.01));
        let limit = wrap.line_limit().map_or(usize::MAX, usize::from);

        let mut lines = Vec::new();
        for (at, paragraph) in paragraphs(text) {
            self.lines_of(paragraph, style, width, limit, &mut lines);
            if lines.len() >= limit {
                // Fewer lines were there before, so the last one is from this
                // paragraph.
                lines.truncate(limit);
                if let Some(last) = lines.last_mut() {
                    let end = at + paragraph.len() - last.rest.len() + last.len;
                    if visible(&text[end..]) {
                        last.len = last.rest.len();
                        last.cut = true;
                    }
                }
                break;
            }
        }

        let mut cut = false;
        let mut open = Vec::new();
        let mut shown = Vec::with_capacity(lines.len());
        for (index, line) in lines.iter().enumerate() {
            cut |= line.cut;
            let held = &line.rest[..line.len];
            let body = match width {
                Some(width) if line.cut => {
                    let mut ends = self.ends_of(line, width);
                    let (body, end) = self.cut_body(line, &mut ends, style, width);
                    if end > 0 {
                        open.push(Open {
                            index,
                            ends,
                            refits: 0,
                        });
                    }
                    body
                }
                _ => {
                    let kept = held.trim_end();
                    let mark = direction_mark(kept, line.rtl);
                    if line.cut {
                        let closing = closing_marks(kept);
                        format!("{mark}{kept}{closing}{}", ellipsis_after(kept))
                    } else {
                        format!("{mark}{kept}")
                    }
                }
            };
            shown.push(body);
        }

        let (family, weight) = self.resolve(&style.family, style.weight);
        let attrs = Attrs::new()
            .family(family)
            .weight(Weight(weight))
            .with_letter_spacing(style.letter_spacing);
        let count = shown.len();
        let line_of = |index: usize, body: &str| {
            let ending = if index + 1 < count {
                LineEnding::Lf
            } else {
                LineEnding::None
            };
            BufferLine::new(body, ending, AttrsList::new(attrs), Shaping::Advanced)
        };
        let mut buffer = Buffer::new(&mut self.fonts, metrics);
        buffer.set_size(&mut self.fonts, width, None);
        buffer.set_wrap(&mut self.fonts, Wrap::None);
        buffer.lines = shown
            .iter()
            .enumerate()
            .map(|(index, body)| line_of(index, body))
            .collect();
        buffer.shape_until_scroll(&mut self.fonts, false);
        #[cfg(test)]
        {
            self.wrapped_cache.shapings += buffer.lines.len() as u64;
        }
        // Shapes can change at a cut, so a cut line can still be too wide.
        // Each one is shaped at most `REFITS` + 1 more times.
        while let Some(width) = width.filter(|_| !open.is_empty()) {
            let wide: Vec<usize> = buffer
                .layout_runs()
                .filter(|run| run.line_w > width + SLACK)
                .map(|run| run.line_i)
                .collect();
            open.retain(|line| wide.contains(&line.index));
            if open.is_empty() {
                break;
            }
            for again in &mut open {
                again.refits += 1;
                if again.refits == REFITS {
                    again.ends.clear();
                }
                let line = &lines[again.index];
                let (body, end) = self.cut_body(line, &mut again.ends, style, width);
                buffer.lines[again.index] = line_of(again.index, &body);
                if end == 0 {
                    // The ellipsis alone is as short as a line gets.
                    again.refits = usize::MAX;
                }
                #[cfg(test)]
                {
                    self.wrapped_cache.shapings += 1;
                }
            }
            buffer.shape_until_scroll(&mut self.fonts, false);
            open.retain(|line| line.refits != usize::MAX);
        }
        Wrapped {
            buffer: Arc::new(buffer),
            cut,
        }
    }

    /// Add the lines of one paragraph, until there is one more than `limit`.
    fn lines_of<'a>(
        &mut self,
        paragraph: &'a str,
        style: &TextStyle,
        width: Option<f32>,
        limit: usize,
        lines: &mut Vec<Line<'a>>,
    ) {
        let Some(width) = width else {
            let first = paragraph.chars().find(|c| c.is_alphabetic());
            lines.push(Line {
                advance: Rc::from([]),
                rest: paragraph,
                len: paragraph.len(),
                rtl: first.is_some_and(right_to_left),
                cut: false,
            });
            return;
        };
        let (advance, rtl) = self.advances(paragraph, style);
        let advance: Rc<[f32]> = advance.into();
        // The shaper adds the spacing to the last cluster before more text. At
        // the end of a line there is none.
        let measure = |from: usize, to: usize| {
            let gap = if to > from && to < paragraph.len() {
                style.letter_spacing
            } else {
                0.
            };
            advance[to] - advance[from] - gap
        };
        let mut boundary = vec![false; paragraph.len() + 1];
        for (at, _) in paragraph.grapheme_indices(true) {
            boundary[at] = true;
        }
        boundary[paragraph.len()] = true;
        let mut start = 0;
        let mut end = 0;
        // Where the last visible character before the current break ends. Each
        // segment is read once, however many breaks a run of blanks has.
        let mut shown = 0;
        let mut read = 0;
        let mut push = |from: usize, to: usize| {
            let kept = paragraph[from..to].trim_end();
            lines.push(Line {
                rest: &paragraph[from..],
                len: to - from,
                rtl,
                cut: measure(from, from + kept.len()) > width + SLACK,
                advance: advance.clone(),
            });
            lines.len() > limit
        };
        for (at, _) in linebreaks(paragraph) {
            // A break at a soft hyphen would split the word without a hyphen.
            if !boundary[at] || (at < paragraph.len() && paragraph[..at].ends_with('\u{ad}')) {
                continue;
            }
            // Where the visible text before this segment ends.
            let before = shown;
            let segment = paragraph[read..at].trim_end();
            if !segment.is_empty() {
                shown = read + segment.len();
            }
            read = at;
            if end > start && measure(start, shown.max(start)) > width + SLACK {
                // Blanks alone are no line.
                if before > start && push(start, end) {
                    return;
                }
                start = end;
            }
            end = at;
        }
        // The rest, also of an empty paragraph.
        push(start, paragraph.len());
    }

    /// The width of the paragraph up to each byte, and whether it reads from
    /// right to left.
    fn advances(&mut self, paragraph: &str, style: &TextStyle) -> (Vec<f32>, bool) {
        // Not kept: only the finished lines go into a cache.
        let shaped = self.shape_buffer(paragraph, style, None, None);
        let mut advance = vec![0f32; paragraph.len() + 1];
        let mut rtl = false;
        for run in shaped.layout_runs() {
            rtl = run.rtl;
            for glyph in run.glyphs {
                if let Some(slot) = advance.get_mut(glyph.start + 1) {
                    *slot += glyph.w;
                }
            }
        }
        let mut sum = 0.;
        for slot in &mut advance {
            sum += *slot;
            *slot = sum;
        }
        (advance, rtl)
    }

    /// The width of "..." or of the ellipsis character, shaped once a style.
    fn mark_width(&mut self, style: &TextStyle, dots: bool) -> f32 {
        let key = (shaped_style_key(style, None, None), dots);
        if let Some(width) = self.wrapped_cache.marks.get(&key) {
            return *width;
        }
        let mark = if dots { "..." } else { "\u{2026}" };
        let width = self
            .shape_buffer(mark, style, None, None)
            .layout_runs()
            .fold(0f32, |width, run| width.max(run.line_w));
        // A style can animate, so the styles have no bound of their own.
        if self.wrapped_cache.marks.len() >= SHAPED_CACHE_CAPACITY {
            self.wrapped_cache.marks.clear();
        }
        self.wrapped_cache.marks.insert(key, width);
        width
    }

    /// Where each prefix of a cut line that fits without the ellipsis ends.
    /// None ends in a blank.
    fn ends_of(&self, line: &Line<'_>, width: f32) -> Vec<usize> {
        let from = line.advance.len() - 1 - line.rest.len();
        let mut ends = Vec::new();
        for (at, cluster) in line.rest[..line.len].grapheme_indices(true) {
            let end = at + cluster.len();
            if line.advance[from + end] - line.advance[from] > width {
                break;
            }
            if visible(cluster) {
                ends.push(end);
            }
        }
        ends
    }

    /// The longest prefix in `ends` that fits with the ellipsis by the widths
    /// of the paragraph, and where it ends. Each step is constant work, so a
    /// long line cannot make it slow.
    fn cut_body(
        &mut self,
        line: &Line<'_>,
        ends: &mut Vec<usize>,
        style: &TextStyle,
        width: f32,
    ) -> (String, usize) {
        let from = line.advance.len() - 1 - line.rest.len();
        loop {
            let end = ends.pop().unwrap_or(0);
            let kept = &line.rest[..end];
            let ellipsis = ellipsis_after(kept);
            if end > 0 {
                let mark = self.mark_width(style, ellipsis == "...");
                if line.advance[from + end] - line.advance[from] + mark > width + SLACK {
                    continue;
                }
            }
            let body = format!(
                "{}{kept}{}{ellipsis}",
                direction_mark(kept, line.rtl),
                closing_marks(kept)
            );
            return (body, end);
        }
    }

    /// The size of the painted lines. A cut text takes the width that it was
    /// given, so that paint does not wrap it a second time in less.
    pub(crate) fn wrapped_measure(
        &mut self,
        text: &str,
        style: &TextStyle,
        wrap: TextWrap,
        width: Option<f32>,
    ) -> WrappedMeasure {
        // Without a font each hard line is one row and nothing is wide.
        if !self.has_font() {
            let rows = paragraphs(text).count();
            let limit = wrap.line_limit().map_or(usize::MAX, usize::from);
            let height = rows.min(limit) as f32 * style.line_height_px();
            return WrappedMeasure::new(0., height.ceil(), rows > limit);
        }
        let Wrapped { buffer, cut } = self.wrapped(text, style, wrap, width, None);
        let (widest, height) = buffer.layout_runs().fold((0f32, 0f32), |(w, h), run| {
            (w.max(run.line_w), h.max(run.line_top + run.line_height))
        });
        let widest = match width {
            Some(width) if cut && width.is_finite() && width >= 0. => width,
            _ => widest,
        };
        WrappedMeasure::new(widest.ceil(), height.ceil(), cut)
    }
}

#[cfg(all(test, feature = "bundled-fonts"))]
mod tests {
    use crate::text::SHAPED_CACHE_CAPACITY;
    use crate::TextSystem;
    use surface::{TextAlignment, TextMeasurer, TextStyle, TextWrap, WrappedMeasure};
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
        system.wrapped_measure(text, &style(), wrap, Some(width))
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

    #[test]
    fn the_lines_of_a_text_are_made_once_until_a_font_is_added() {
        let mut system = TextSystem::default();
        let wrap = TextWrap::words().max_lines(2);
        for _ in 0..3 {
            surface::TextMeasurer::measure_wrapped(
                &mut system,
                "one two three",
                &style(),
                wrap,
                Some(40.),
            );
            system.wrapped_buffer("one two three", &style(), wrap, Some(40.), None);
        }
        // One entry for the measure and the paint: both have no alignment.
        assert_eq!(system.wrapped_cache.misses, 1);
        system.wrapped_buffer(
            "one two three",
            &style(),
            TextWrap::words(),
            Some(40.),
            None,
        );
        assert_eq!(system.wrapped_cache.misses, 2);
        system.add_font(include_bytes!("../assets/Tuffy.ttf").to_vec());
        assert!(system.wrapped_cache.entries.is_empty());
    }

    #[test]
    fn the_cache_of_lines_is_bounded() {
        let mut system = TextSystem::default();
        for n in 0..SHAPED_CACHE_CAPACITY + 20 {
            surface::TextMeasurer::measure_wrapped(
                &mut system,
                &n.to_string(),
                &style(),
                TextWrap::words(),
                Some(100.),
            );
        }
        assert_eq!(system.wrapped_cache.entries.len(), SHAPED_CACHE_CAPACITY);
    }

    #[test]
    fn plain_text_uses_no_cache_of_lines_and_wrapping_takes_no_room_from_it() {
        let mut system = TextSystem::default();
        surface::TextMeasurer::measure_text(&mut system, "A plain label", &style(), Some(200.));
        system.buffer("A plain label", &style(), Some(200.));
        assert_eq!(system.wrapped_cache.misses, 0);
        let plain = system.shaped_cache_len();
        let wrap = TextWrap::words().max_lines(1);
        surface::TextMeasurer::measure_wrapped(
            &mut system,
            "a text that is cut here",
            &style(),
            wrap,
            Some(60.),
        );
        // Nothing: the shapings that choose the lines are not kept.
        assert_eq!(system.shaped_cache_len(), plain);
    }

    /// The widths of the paragraph do not hold for a line that is shaped
    /// alone, so a cut line is checked and cut again.
    #[test]
    fn a_cut_line_that_shapes_wider_than_its_paragraph_is_cut_again() {
        let mut system = TextSystem::default();
        let spaced = TextStyle {
            letter_spacing: 2.,
            ..style()
        };
        let width = 128.48;
        let buffer = system.wrapped_buffer(
            "שלום abc עולם 123 def",
            &spaced,
            TextWrap::words().max_lines(2),
            Some(width),
            None,
        );
        let widths: Vec<_> = buffer.layout_runs().map(|run| run.line_w).collect();
        assert_eq!(widths.len(), 2);
        assert!(widths.iter().all(|w| *w <= width + 0.5), "{widths:?}");
    }

    /// The shapings that `run` needs.
    fn shapings(system: &mut TextSystem, run: impl FnOnce(&mut TextSystem)) -> u64 {
        let before = system.wrapped_cache.shapings;
        run(system);
        system.wrapped_cache.shapings - before
    }

    /// Lines after the limit are not shaped. Copying and hashing the text are
    /// still linear in its length.
    #[test]
    fn the_number_of_shapings_does_not_depend_on_the_length() {
        let mut system = TextSystem::default();
        let wrap = TextWrap::words().max_lines(2);
        // Each ellipsis is shaped once for the style: the dots after Latin
        // text, the single character after Chinese.
        for text in ["warm the ellipsis up", "先量過一次刪節號再開始"] {
            measure(&mut system, text, wrap, 30.);
        }
        for part in ["w", "word ", "字", "\u{3000}", "line\n"] {
            let mut count = |times: usize| {
                let text = format!("a{}b", part.repeat(times));
                shapings(&mut system, |system| {
                    assert!(texts(system, &text, wrap, 120.).len() <= 2);
                })
            };
            let (short, long) = (count(500), count(5_000));
            assert_eq!(short, long, "{part:?}");
        }
    }

    /// The paragraph once, to find the breaks, and the painted lines once.
    #[test]
    fn a_cut_label_is_shaped_twice_and_then_not_again() {
        let mut system = TextSystem::default();
        let wrap = TextWrap::words().max_lines(1);
        measure(&mut system, "Keyboard shortcuts", wrap, 74.);
        fn frame(system: &mut TextSystem) {
            assert!(measure(system, "Appearance", TextWrap::words().max_lines(1), 40.).cut);
            system.wrapped_buffer(
                "Appearance",
                &style(),
                TextWrap::words().max_lines(1),
                Some(40.),
                Some(TextAlignment::Center),
            );
        }
        assert_eq!(shapings(&mut system, frame), 2);
        assert_eq!(shapings(&mut system, frame), 0);
    }

    #[test]
    fn the_cache_of_lines_holds_a_bounded_number_of_bytes() {
        let mut system = TextSystem::default();
        for n in 0..8 {
            let text = format!("{n} {}", "word ".repeat(12_000));
            measure(&mut system, &text, TextWrap::words().max_lines(1), 100.);
        }
        let held: usize = system
            .wrapped_cache
            .entries
            .values()
            .map(|entry| entry.text.len())
            .sum();
        assert!(held <= 256 << 10, "{held}");
    }

    #[test]
    fn a_width_that_is_no_length_does_not_come_back() {
        let mut system = TextSystem::default();
        for width in [-5., f32::NAN, f32::INFINITY] {
            let size = measure(
                &mut system,
                "one two three",
                TextWrap::words().max_lines(1),
                width,
            );
            assert!(
                size.width >= 0. && size.width.is_finite(),
                "{width}: {size:?}"
            );
        }
    }

    /// U+001C to U+001E end a bidi paragraph, but no line.
    #[test]
    fn information_separators_do_not_shift_the_breaks() {
        let mut system = TextSystem::default();
        for c in ['\u{1c}', '\u{1d}', '\u{1e}'] {
            let text = format!("abc def{c}שלום עולם abc");
            for width in [30., 45., 60., 90.] {
                for (line, extent) in lines(&mut system, &text, TextWrap::words(), width) {
                    assert!(extent <= width + 0.5, "{c:?} {width}: {line:?}");
                }
            }
        }
    }

    #[test]
    fn letter_spacing_adds_no_gap_after_the_last_cluster_of_a_line() {
        let mut system = TextSystem::default();
        for spacing in [0.1, 2., -0.5] {
            let spaced = TextStyle {
                letter_spacing: spacing,
                ..style()
            };
            let word = system.measure_text("aaaa", &spaced, None).0;
            let size = system.wrapped_measure("aaaa aaaa", &spaced, TextWrap::words(), Some(word));
            assert!(!size.cut, "spacing {spacing}");
            assert_eq!(size.height, (2. * spaced.line_height_px()).ceil());
        }
    }

    #[test]
    fn a_line_without_letters_keeps_the_direction_of_its_paragraph() {
        let mut system = TextSystem::default();
        let width = natural(&mut system, "שלום עולם") + 1.;
        for (text, wrap, width) in [
            ("שלום עולם 2024.", TextWrap::words(), width),
            ("שלום עולם", TextWrap::words().max_lines(1), 1.),
        ] {
            let buffer = system.wrapped_buffer(text, &style(), wrap, Some(width), None);
            assert!(buffer.layout_runs().all(|run| run.rtl), "{text:?}");
        }
    }

    #[test]
    fn a_tab_is_painted_as_one_space() {
        let mut system = TextSystem::default();
        let shown = texts(&mut system, "a\tb\tc", TextWrap::words(), 200.);
        assert_eq!(shown, ["a b c"]);
    }

    #[test]
    fn blanks_at_the_start_do_not_use_up_a_line() {
        let mut system = TextSystem::default();
        let width = natural(&mut system, "Appearance") + 1.;
        let shown = texts(
            &mut system,
            "    Appearance settings",
            TextWrap::words().max_lines(2),
            width,
        );
        assert_eq!(shown, ["Appearance", "settings"]);
    }
}

#[cfg(all(test, not(feature = "bundled-fonts")))]
mod tests_without_fonts {
    use crate::TextSystem;
    use surface::{TextStyle, TextWrap};

    #[test]
    fn each_hard_line_is_one_row_up_to_the_limit() {
        let mut system = TextSystem::default();
        let style = TextStyle::new(14.);
        let wrap = TextWrap::words().max_lines(2);
        let size = system.wrapped_measure("a\nb\nc", &style, wrap, Some(100.));
        assert!(size.cut);
        assert_eq!(size.height, (2. * style.line_height_px()).ceil());
    }
}
