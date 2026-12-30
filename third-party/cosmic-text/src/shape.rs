// SPDX-License-Identifier: MIT OR Apache-2.0

#![allow(clippy::too_many_arguments)]

use alloc::collections::BTreeSet;
#[cfg(not(feature = "std"))]
use alloc::vec::Vec;
use core::cmp::{max, min};
use core::fmt;
use core::mem;
use core::ops::Range;
use unicode_script::{Script, UnicodeScript};
use unicode_segmentation::UnicodeSegmentation;

mod tracking;
use self::tracking::Tracking;

use crate::fallback::FontFallbackIter;
use crate::{
    math, Align, AttrsList, CacheKeyFlags, Color, Font, FontSystem, LayoutGlyph, LayoutLine,
    Metrics, ShapePlanCache, Wrap,
};

/// The shaping strategy of some text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Shaping {
    /// Basic shaping with no font fallback.
    ///
    /// This shaping strategy is very cheap, but it will not display complex
    /// scripts properly nor try to find missing glyphs in your system fonts.
    ///
    /// You should use this strategy when you have complete control of the text
    /// and the font you are displaying in your application.
    #[cfg(feature = "swash")]
    Basic,
    /// Advanced text shaping and font fallback.
    ///
    /// You will need to enable this strategy if the text contains a complex
    /// script, the font used needs it, and/or multiple fonts in your system
    /// may be needed to display all of the glyphs.
    Advanced,
}

impl Shaping {
    fn run(
        self,
        scratch: &mut ShapeBuffer,
        glyphs: &mut Vec<ShapeGlyph>,
        font_system: &mut FontSystem,
        line: &str,
        attrs_list: &AttrsList,
        start_run: usize,
        end_run: usize,
        span_rtl: bool,
    ) {
        match self {
            #[cfg(feature = "swash")]
            Self::Basic => shape_skip(font_system, glyphs, line, attrs_list, start_run, end_run),
            #[cfg(not(feature = "shape-run-cache"))]
            Self::Advanced => shape_run(
                scratch,
                glyphs,
                font_system,
                line,
                attrs_list,
                start_run,
                end_run,
                span_rtl,
            ),
            #[cfg(feature = "shape-run-cache")]
            Self::Advanced => shape_run_cached(
                scratch,
                glyphs,
                font_system,
                line,
                attrs_list,
                start_run,
                end_run,
                span_rtl,
            ),
        }
    }
}

/// A set of buffers containing allocations for shaped text.
#[derive(Default)]
pub struct ShapeBuffer {
    /// Buffer for holding unicode text.
    rustybuzz_buffer: Option<rustybuzz::UnicodeBuffer>,

    /// Temporary buffers for scripts.
    scripts: Vec<Script>,

    /// Buffer for visual lines.
    visual_lines: Vec<VisualLine>,
}

impl fmt::Debug for ShapeBuffer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad("ShapeBuffer { .. }")
    }
}

/// The source text of a cluster, or nothing when the range is reversed, out
/// of bounds or inside a character.
#[doc(hidden)]
pub fn cluster_text(text: &str, start: usize, end: usize) -> &str {
    text.get(start..end).unwrap_or_default()
}

/// Set where each cluster of one shaped run ends. Every glyph comes in with
/// its own start and the end of the run.
#[doc(hidden)]
pub fn set_cluster_ends(glyphs: &mut [ShapeGlyph], rtl: bool) {
    if rtl {
        for i in 1..glyphs.len() {
            let next_start = glyphs[i - 1].start;
            let next_end = glyphs[i - 1].end;
            let prev = &mut glyphs[i];
            if prev.start == next_start {
                prev.end = next_end;
            } else if prev.start < next_start {
                prev.end = next_start;
            }
        }
    } else {
        for i in (1..glyphs.len()).rev() {
            let next_start = glyphs[i].start;
            let next_end = glyphs[i].end;
            let prev = &mut glyphs[i - 1];
            if prev.start == next_start {
                prev.end = next_end;
            } else if prev.start < next_start {
                prev.end = next_start;
            }
        }
    }
}

fn shape_fallback(
    scratch: &mut ShapeBuffer,
    glyphs: &mut Vec<ShapeGlyph>,
    shape_plan_cache: &mut ShapePlanCache,
    font: &Font,
    line: &str,
    attrs_list: &AttrsList,
    start_run: usize,
    end_run: usize,
    span_rtl: bool,
) -> Vec<usize> {
    crate::work::add_shaped_face();
    let run = &line[start_run..end_run];

    let font_scale = font.rustybuzz().units_per_em() as f32;
    let ascent = font.rustybuzz().ascender() as f32 / font_scale;
    let descent = -font.rustybuzz().descender() as f32 / font_scale;

    let mut buffer = scratch.rustybuzz_buffer.take().unwrap_or_default();
    buffer.set_direction(if span_rtl {
        rustybuzz::Direction::RightToLeft
    } else {
        rustybuzz::Direction::LeftToRight
    });
    if run.contains('\t') {
        // Push string to buffer, replacing tabs with spaces
        //TODO: Find a way to do this with minimal allocating, calling
        // UnicodeBuffer::push_str multiple times causes issues and
        // UnicodeBuffer::add resizes the buffer with every character
        buffer.push_str(&run.replace('\t', " "));
    } else {
        buffer.push_str(run);
    }
    buffer.guess_segment_properties();

    let rtl = matches!(buffer.direction(), rustybuzz::Direction::RightToLeft);
    assert_eq!(rtl, span_rtl);

    let run_attrs = attrs_list.get_span(start_run);
    let shape_plan = shape_plan_cache.get_for_spacing(
        font,
        &buffer,
        attrs_list.defaults().letter_spacing_px() != 0.,
        run_attrs.no_ligatures() || attrs_list.defaults().no_ligatures(),
    );
    let glyph_buffer = rustybuzz::shape_with_plan(font.rustybuzz(), shape_plan, buffer);
    let glyph_infos = glyph_buffer.glyph_infos();
    let glyph_positions = glyph_buffer.glyph_positions();

    let mut missing = Vec::new();
    // Surface patch (issue 685): allocate exact capacity on the first run of a
    // word (single-character CJK words would otherwise over-allocate 4 slots).
    if glyphs.is_empty() {
        glyphs.reserve_exact(glyph_infos.len());
    } else {
        glyphs.reserve(glyph_infos.len());
    }
    let glyph_start = glyphs.len();
    for (info, pos) in glyph_infos.iter().zip(glyph_positions.iter()) {
        let x_advance = pos.x_advance as f32 / font_scale;
        let y_advance = pos.y_advance as f32 / font_scale;
        let x_offset = pos.x_offset as f32 / font_scale;
        let y_offset = pos.y_offset as f32 / font_scale;

        let start_glyph = start_run + info.cluster as usize;

        if info.glyph_id == 0 {
            missing.push(start_glyph);
        }

        let attrs = attrs_list.get_span(start_glyph);
        glyphs.push(ShapeGlyph {
            start: start_glyph,
            end: end_run, // Set later
            x_advance,
            y_advance,
            x_offset,
            y_offset,
            ascent,
            descent,
            font_monospace_em_width: font.monospace_em_width(),
            font_id: font.id(),
            glyph_id: info.glyph_id.try_into().expect("failed to cast glyph ID"),
            //TODO: color should not be related to shaping
            color_opt: attrs.color_opt,
            metadata: attrs.metadata,
            cache_key_flags: attrs.cache_key_flags,
            metrics_opt: attrs.metrics_opt.map(|x| x.into()),
        });
    }

    set_cluster_ends(&mut glyphs[glyph_start..], rtl);

    // Restore the buffer to save an allocation.
    scratch.rustybuzz_buffer = Some(glyph_buffer.clear());

    // When a cluster explicitly requests Emoji presentation via VS16 (U+FE0F)
    // and this face is not a color font, mark the cluster for fallback so a
    // loaded color emoji font (e.g. Apple Color Emoji) can supply it. If no
    // color font is available, the monochrome glyphs already pushed remain.
    let tables = font.rustybuzz().tables();
    let is_color_font = tables.sbix.is_some()
        || tables.cbdt.is_some()
        || tables.colr.is_some()
        || tables.svg.is_some();
    if !is_color_font {
        // Where the run asks for emoji presentation, found once: a cluster
        // can hold the whole run and have as many glyphs.
        let requests: Vec<usize> = run
            .match_indices('\u{FE0F}')
            .map(|(at, _)| start_run + at)
            .collect();
        crate::work::add(run.len());
        if !requests.is_empty() {
            for glyph in &glyphs[glyph_start..] {
                crate::work::add(1);
                if cluster_text(line, glyph.start, glyph.end).is_empty() {
                    continue;
                }
                let first = requests.partition_point(|&at| at < glyph.start);
                if requests.get(first).is_some_and(|&at| at < glyph.end) {
                    missing.push(glyph.start);
                }
            }
        }
    }

    missing
}

/// Replace the clusters that are missing in `glyphs` from `glyph_start` on by
/// those of `fallback`, unless the fallback misses them too.
///
/// For each such cluster the first glyphs in a row that lie in it go, and the
/// fallback's glyphs take their place, or go to the end when there are none.
pub(crate) fn replace_missing(
    glyphs: &mut Vec<ShapeGlyph>,
    glyph_start: usize,
    fallback: Vec<ShapeGlyph>,
    missing: &mut Vec<usize>,
    fb_missing: &[usize],
) {
    const SHORT: usize = 32;
    if glyphs.len() - glyph_start <= SHORT && fallback.len() <= SHORT && missing.len() <= SHORT {
        replace_in_place(glyphs, glyph_start, fallback, missing, fb_missing);
    } else {
        replace_in_one_pass(glyphs, glyph_start, fallback, missing, fb_missing);
    }
}

/// `replace_missing` for short lists: it takes no memory, and it is the faster
/// one for them. Its steps grow with the square of the length.
fn replace_in_place(
    glyphs: &mut Vec<ShapeGlyph>,
    glyph_start: usize,
    mut fallback: Vec<ShapeGlyph>,
    missing: &mut Vec<usize>,
    fb_missing: &[usize],
) {
    let mut fb_i = 0;
    while fb_i < fallback.len() {
        let start = fallback[fb_i].start;
        let end = fallback[fb_i].end;

        // Skip clusters that are not missing, or where the fallback font is missing
        if !missing.contains(&start) || fb_missing.contains(&start) {
            fb_i += 1;
            continue;
        }

        crate::work::add(missing.len() + glyphs.len() - glyph_start);
        missing.retain(|&at| at < start || at >= end);

        // Find prior glyphs
        let mut i = glyph_start;
        while i < glyphs.len() {
            if glyphs[i].start >= start && glyphs[i].end <= end {
                break;
            } else {
                i += 1;
            }
        }

        // Remove prior glyphs
        while i < glyphs.len() {
            if glyphs[i].start >= start && glyphs[i].end <= end {
                let _glyph = glyphs.remove(i);
            } else {
                break;
            }
        }

        while fb_i < fallback.len() {
            if fallback[fb_i].start >= start && fallback[fb_i].end <= end {
                let fb_glyph = fallback.remove(fb_i);
                glyphs.insert(i, fb_glyph);
                i += 1;
            } else {
                break;
            }
        }
    }
}

fn replace_in_one_pass(
    glyphs: &mut Vec<ShapeGlyph>,
    glyph_start: usize,
    fallback: Vec<ShapeGlyph>,
    missing: &mut Vec<usize>,
    fb_missing: &[usize],
) {
    let mut wanted: BTreeSet<usize> = missing.drain(..).collect();
    let fb_missing: BTreeSet<usize> = fb_missing.iter().copied().collect();
    let mut fallback = fallback.into_iter().peekable();
    let mut list: Option<Replacing> = None;
    while let Some(first) = fallback.peek() {
        let (start, end) = (first.start, first.end);
        crate::work::add(1);
        // Skip clusters that are not missing, or where the fallback font is missing
        if !wanted.contains(&start) || fb_missing.contains(&start) {
            fallback.next();
            continue;
        }

        while let Some(&at) = wanted.range(start..).next() {
            if at >= end {
                break;
            }
            crate::work::add(1);
            wanted.remove(&at);
        }

        let mut insert = Vec::new();
        while let Some(glyph) = fallback.next_if(|g| g.start >= start && g.end <= end) {
            insert.push(glyph);
        }
        list.get_or_insert_with(|| Replacing::new(glyphs.split_off(glyph_start)))
            .replace(start, end, insert);
    }
    if let Some(list) = list {
        list.finish(glyphs);
    }
    missing.extend(wanted);
}

/// The lowest and the highest cluster start of some glyphs.
#[derive(Clone, Copy)]
struct Starts {
    low: usize,
    high: usize,
}

impl Starts {
    const NONE: Self = Self {
        low: usize::MAX,
        high: 0,
    };

    fn with(self, start: usize) -> Self {
        Self {
            low: self.low.min(start),
            high: self.high.max(start),
        }
    }

    /// Whether one of the glyphs may lie in `start..end`.
    fn may_lie_in(self, start: usize, end: usize) -> bool {
        self.high >= start && self.low < end
    }
}

/// A list of glyphs in three parts: those passed, those ahead and those that
/// were added at the end. The clusters of a run come in the order of the text
/// or in the reverse order, so the next one to find is ahead.
struct Replacing {
    done: Vec<ShapeGlyph>,
    done_starts: Starts,
    /// The next glyph is last. Each has the starts of itself and those below.
    ahead: Vec<(ShapeGlyph, Starts)>,
    end: Vec<ShapeGlyph>,
    end_starts: Starts,
}

impl Replacing {
    fn new(glyphs: Vec<ShapeGlyph>) -> Self {
        let mut list = Self {
            done: Vec::with_capacity(glyphs.len()),
            done_starts: Starts::NONE,
            ahead: Vec::with_capacity(glyphs.len()),
            end: Vec::new(),
            end_starts: Starts::NONE,
        };
        for glyph in glyphs.into_iter().rev() {
            list.put_ahead(glyph);
        }
        list
    }

    fn put_ahead(&mut self, glyph: ShapeGlyph) {
        crate::work::add(1);
        let below = self.ahead.last().map_or(Starts::NONE, |(_, s)| *s);
        let starts = below.with(glyph.start);
        self.ahead.push((glyph, starts));
    }

    fn pass(&mut self, glyph: ShapeGlyph) {
        crate::work::add(1);
        self.done_starts = self.done_starts.with(glyph.start);
        self.done.push(glyph);
    }

    /// Stop before the first glyph that lies in `start..end`. False when
    /// there is none.
    fn find(&mut self, start: usize, end: usize) -> bool {
        let lies_in = |g: &ShapeGlyph| g.start >= start && g.end <= end;
        // A cluster out of order: look from the front again.
        if self.done_starts.may_lie_in(start, end) {
            while let Some(glyph) = self.done.pop() {
                self.put_ahead(glyph);
            }
            self.done_starts = Starts::NONE;
        }
        loop {
            while let Some((glyph, starts)) = self.ahead.last() {
                if lies_in(glyph) {
                    return true;
                }
                if !starts.may_lie_in(start, end) {
                    break;
                }
                if let Some((glyph, _)) = self.ahead.pop() {
                    self.pass(glyph);
                }
            }
            if !self.end_starts.may_lie_in(start, end) {
                return false;
            }
            // The added glyphs are next to be searched.
            while let Some((glyph, _)) = self.ahead.pop() {
                self.pass(glyph);
            }
            self.take_added();
        }
    }

    /// Put the glyphs at the end ahead. There must be none ahead.
    fn take_added(&mut self) {
        for glyph in mem::take(&mut self.end).into_iter().rev() {
            self.put_ahead(glyph);
        }
        self.end_starts = Starts::NONE;
    }

    fn replace(&mut self, start: usize, end: usize, insert: Vec<ShapeGlyph>) {
        if self.find(start, end) {
            // The glyphs in a row that lie in it, also into those at the end.
            loop {
                match self.ahead.last() {
                    Some((g, _)) if g.start >= start && g.end <= end => {
                        crate::work::add(1);
                        self.ahead.pop();
                    }
                    None if !self.end.is_empty() => self.take_added(),
                    _ => break,
                }
            }
            for glyph in insert {
                self.pass(glyph);
            }
        } else {
            for glyph in insert {
                crate::work::add(1);
                self.end_starts = self.end_starts.with(glyph.start);
                self.end.push(glyph);
            }
        }
    }

    fn finish(self, glyphs: &mut Vec<ShapeGlyph>) {
        glyphs.extend(self.done);
        glyphs.extend(self.ahead.into_iter().rev().map(|(g, _)| g));
        glyphs.extend(self.end);
    }
}

/// Whether `c` is a CJK character that rustybuzz cannot synthesize from
/// decomposed parts, spaces, or Bidi mirroring when absent from a face's cmap.
///
/// Surface patch (issue 678): skipping faces that lack `c` in their character
/// map avoids shaping every fallback face for each Han/Kana/CJK word.
/// Excluded:
/// - CJK Compatibility Ideographs (`U+F900..=U+FAFF`, `U+2F800..=U+2FA1F`),
///   voiced/semi-voiced Kana, and Hangul Syllables (`U+AC00..=U+D7A3`), because
///   HarfBuzz/rustybuzz can decompose them and draw them from parts.
/// - Ideographic space (`U+3000`), combining marks (`U+302A..=U+302F`,
///   `U+3099..=U+309A`), and variation selectors (`U+FE00..=U+FE0F`,
///   `U+E0100..=U+E01EF`).
/// - Fullwidth forms and CJK punctuation in right-to-left runs, where paired
///   brackets can be Bidi-mirrored to a different codepoint.
fn is_skippable_cjk(c: char, span_rtl: bool) -> bool {
    let cp = c as u32;
    // Han Unified Ideographs (Main, Ext A, Ext B-F & I, Ext G-H).
    if matches!(
        cp,
        0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0x2_0000..=0x2_EE5F | 0x3_0000..=0x3_23AF
    ) {
        return true;
    }
    // Unvoiced Hiragana (excludes combining U+3099..=U+309A and canonically
    // decomposable voiced/semi-voiced syllables).
    if matches!(cp, 0x3041..=0x3096 | 0x309D | 0x309F) {
        return !matches!(
            cp,
            0x304C
                | 0x304E
                | 0x3050
                | 0x3052
                | 0x3054
                | 0x3056
                | 0x3058
                | 0x305A
                | 0x305C
                | 0x305E
                | 0x3060
                | 0x3062
                | 0x3065
                | 0x3067
                | 0x3069
                | 0x3070
                | 0x3071
                | 0x3073
                | 0x3074
                | 0x3076
                | 0x3077
                | 0x3079
                | 0x307A
                | 0x307C
                | 0x307D
                | 0x3094
                | 0x309E
        );
    }
    // Unvoiced Katakana, Katakana Phonetic Extensions, and Halfwidth Katakana.
    if matches!(cp, 0x30A0..=0x30FF) {
        return !matches!(
            cp,
            0x30AC
                | 0x30AE
                | 0x30B0
                | 0x30B2
                | 0x30B4
                | 0x30B6
                | 0x30B8
                | 0x30BA
                | 0x30BC
                | 0x30BE
                | 0x30C0
                | 0x30C2
                | 0x30C5
                | 0x30C7
                | 0x30C9
                | 0x30D0
                | 0x30D1
                | 0x30D3
                | 0x30D4
                | 0x30D6
                | 0x30D7
                | 0x30D9
                | 0x30DA
                | 0x30DC
                | 0x30DD
                | 0x30F4
                | 0x30F7
                | 0x30F8
                | 0x30F9
                | 0x30FA
                | 0x30FE
        );
    }
    if matches!(cp, 0x31F0..=0x31FF | 0xFF65..=0xFF9F) {
        return true;
    }
    // Fullwidth forms and non-combining CJK punctuation in LTR runs only.
    if !span_rtl
        && matches!(
            cp,
            0x3001..=0x3029
                | 0x3030..=0x303F
                | 0xFE30..=0xFE4F
                | 0xFE50..=0xFE6B
                | 0xFF01..=0xFF60
                | 0xFFE0..=0xFFE6
        )
    {
        return true;
    }
    false
}

/// Result of inspecting the missing clusters of a run for safe cmap skipping.
enum SkippableMissing {
    /// At least one missing cluster contains a non-skippable character (or has
    /// too many distinct missing characters to scan cheaply).
    NotSkippable,
    /// Every missing cluster consists solely of this single safe CJK character.
    Single(char),
    /// Every missing cluster consists solely of these safe CJK characters.
    Many(Vec<char>),
}

/// Inspect the missing clusters of `glyphs`. Allocates nothing for the common
/// single-character case and avoids quadratic scans for long runs.
fn skippable_missing_chars(
    line: &str,
    glyphs: &[ShapeGlyph],
    missing: &[usize],
    span_rtl: bool,
) -> SkippableMissing {
    const SHORT: usize = 32;
    let missing_set: Option<BTreeSet<usize>> = if missing.len() > SHORT {
        Some(missing.iter().copied().collect())
    } else {
        None
    };

    let mut single: Option<char> = None;
    let mut many: Option<Vec<char>> = None;
    let mut found_any = false;

    for glyph in glyphs {
        let is_missing = match &missing_set {
            Some(set) => set.contains(&glyph.start),
            None => missing.contains(&glyph.start),
        };
        if !is_missing {
            continue;
        }
        let text = cluster_text(line, glyph.start, glyph.end);
        if text.is_empty() {
            return SkippableMissing::NotSkippable;
        }
        for c in text.chars() {
            if !is_skippable_cjk(c, span_rtl) {
                return SkippableMissing::NotSkippable;
            }
            found_any = true;
            if let Some(ref mut list) = many {
                if !list.contains(&c) {
                    if list.len() >= SHORT {
                        return SkippableMissing::NotSkippable;
                    }
                    list.push(c);
                }
            } else if let Some(prev) = single {
                if prev != c {
                    let mut list = Vec::with_capacity(4);
                    list.push(prev);
                    list.push(c);
                    many = Some(list);
                }
            } else {
                single = Some(c);
            }
        }
    }

    if !found_any {
        return SkippableMissing::NotSkippable;
    }
    if let Some(list) = many {
        SkippableMissing::Many(list)
    } else if let Some(c) = single {
        SkippableMissing::Single(c)
    } else {
        SkippableMissing::NotSkippable
    }
}

#[inline]
fn face_has_char(font: &Font, c: char) -> bool {
    font.rustybuzz()
        .glyph_index(c)
        .is_some_and(|glyph_id| glyph_id.0 != 0)
}

fn shape_run(
    scratch: &mut ShapeBuffer,
    glyphs: &mut Vec<ShapeGlyph>,
    font_system: &mut FontSystem,
    line: &str,
    attrs_list: &AttrsList,
    start_run: usize,
    end_run: usize,
    span_rtl: bool,
) {
    // Re-use the previous script buffer if possible.
    let mut scripts = {
        let mut scripts = mem::take(&mut scratch.scripts);
        scripts.clear();
        scripts
    };
    for c in line[start_run..end_run].chars() {
        match c.script() {
            Script::Common | Script::Inherited | Script::Latin | Script::Unknown => (),
            script => {
                if !scripts.contains(&script) {
                    scripts.push(script);
                }
            }
        }
    }

    log::trace!("      Run {:?}: '{}'", &scripts, &line[start_run..end_run],);

    let attrs = attrs_list.get_span(start_run);

    let fonts = font_system.get_font_matches(attrs);

    let default_families = [&attrs.family];
    let mut font_iter = FontFallbackIter::new(
        font_system,
        &fonts,
        &default_families,
        &scripts,
        &line[start_run..end_run],
    );

    let font = font_iter.next().expect("no default font found");

    let glyph_start = glyphs.len();
    let mut missing = shape_fallback(
        scratch,
        glyphs,
        font_iter.shape_plan_cache(),
        &font,
        line,
        attrs_list,
        start_run,
        end_run,
        span_rtl,
    );

    // Surface patch (issue 678): when all missing clusters hold safe CJK
    // characters, avoid shaping fallback faces whose cmap has none of them.
    let mut skippable = if missing.is_empty() {
        SkippableMissing::NotSkippable
    } else {
        skippable_missing_chars(line, &glyphs[glyph_start..], &missing, span_rtl)
    };

    //TODO: improve performance!
    while !missing.is_empty() {
        let font = match font_iter.next() {
            Some(some) => some,
            None => break,
        };

        let has_any = match &skippable {
            SkippableMissing::NotSkippable => true,
            SkippableMissing::Single(c) => face_has_char(&font, *c),
            SkippableMissing::Many(chars) => chars.iter().any(|&c| face_has_char(&font, c)),
        };
        if !has_any {
            continue;
        }

        log::trace!(
            "Evaluating fallback with font '{}'",
            font_iter.face_name(font.id())
        );
        let mut fb_glyphs = Vec::new();
        let fb_missing = shape_fallback(
            scratch,
            &mut fb_glyphs,
            font_iter.shape_plan_cache(),
            &font,
            line,
            attrs_list,
            start_run,
            end_run,
            span_rtl,
        );

        let had_missing = missing.len();
        replace_missing(glyphs, glyph_start, fb_glyphs, &mut missing, &fb_missing);
        if !missing.is_empty() && missing.len() != had_missing {
            skippable = skippable_missing_chars(line, &glyphs[glyph_start..], &missing, span_rtl);
        }
    }

    // Debug missing font fallbacks
    font_iter.check_missing(&line[start_run..end_run]);

    /*
    for glyph in glyphs.iter() {
        log::trace!("'{}': {}, {}, {}, {}", &line[glyph.start..glyph.end], glyph.x_advance, glyph.y_advance, glyph.x_offset, glyph.y_offset);
    }
    */

    // Restore the scripts buffer.
    scratch.scripts = scripts;
}

#[cfg(feature = "shape-run-cache")]
fn shape_run_cached(
    scratch: &mut ShapeBuffer,
    glyphs: &mut Vec<ShapeGlyph>,
    font_system: &mut FontSystem,
    line: &str,
    attrs_list: &AttrsList,
    start_run: usize,
    end_run: usize,
    span_rtl: bool,
) {
    use crate::{AttrsOwned, ShapeRunKey};

    let run_range = start_run..end_run;
    let mut key = ShapeRunKey {
        text: line[run_range.clone()].to_string(),
        default_attrs: AttrsOwned::new(attrs_list.defaults()),
        attrs_spans: Vec::new(),
    };
    for (attrs_range, attrs) in attrs_list.spans.overlapping(&run_range) {
        if attrs == &key.default_attrs {
            // Skip if attrs matches default attrs
            continue;
        }
        let start = max(attrs_range.start, start_run)
            .checked_sub(start_run)
            .unwrap_or(0);
        let end = min(attrs_range.end, end_run)
            .checked_sub(start_run)
            .unwrap_or(0);
        if end > start {
            let range = start..end;
            key.attrs_spans.push((range, attrs.clone()));
        }
    }
    if let Some(cache_glyphs) = font_system.shape_run_cache.get(&key) {
        for mut glyph in cache_glyphs.iter().cloned() {
            // Adjust glyph start and end to match run position
            glyph.start += start_run;
            glyph.end += start_run;
            glyphs.push(glyph);
        }
        return;
    }

    // Fill in cache if not already set
    let mut cache_glyphs = Vec::new();
    shape_run(
        scratch,
        &mut cache_glyphs,
        font_system,
        line,
        attrs_list,
        start_run,
        end_run,
        span_rtl,
    );
    glyphs.extend_from_slice(&cache_glyphs);
    for glyph in cache_glyphs.iter_mut() {
        // Adjust glyph start and end to remove run position
        glyph.start -= start_run;
        glyph.end -= start_run;
    }
    font_system.shape_run_cache.insert(key, cache_glyphs);
}

#[cfg(feature = "swash")]
fn shape_skip(
    font_system: &mut FontSystem,
    glyphs: &mut Vec<ShapeGlyph>,
    line: &str,
    attrs_list: &AttrsList,
    start_run: usize,
    end_run: usize,
) {
    let attrs = attrs_list.get_span(start_run);
    let fonts = font_system.get_font_matches(attrs);

    let default_families = [&attrs.family];
    let mut font_iter = FontFallbackIter::new(font_system, &fonts, &default_families, &[], "");

    let font = font_iter.next().expect("no default font found");
    let font_id = font.id();
    let font_monospace_em_width = font.monospace_em_width();
    let font = font.as_swash();

    let charmap = font.charmap();
    let metrics = font.metrics(&[]);
    let glyph_metrics = font.glyph_metrics(&[]).scale(1.0);

    let ascent = metrics.ascent / f32::from(metrics.units_per_em);
    let descent = metrics.descent / f32::from(metrics.units_per_em);

    glyphs.extend(
        line[start_run..end_run]
            .chars()
            .enumerate()
            .map(|(i, codepoint)| {
                let glyph_id = charmap.map(codepoint);
                let x_advance = glyph_metrics.advance_width(glyph_id);
                let attrs = attrs_list.get_span(i);

                ShapeGlyph {
                    start: i,
                    end: i + 1,
                    x_advance,
                    y_advance: 0.0,
                    x_offset: 0.0,
                    y_offset: 0.0,
                    ascent,
                    descent,
                    font_monospace_em_width,
                    font_id,
                    glyph_id,
                    color_opt: attrs.color_opt,
                    metadata: attrs.metadata,
                    cache_key_flags: attrs.cache_key_flags,
                    metrics_opt: attrs.metrics_opt.map(|x| x.into()),
                }
            }),
    );
}

/// A shaped glyph
#[derive(Clone, Debug)]
pub struct ShapeGlyph {
    pub start: usize,
    pub end: usize,
    pub x_advance: f32,
    pub y_advance: f32,
    pub x_offset: f32,
    pub y_offset: f32,
    pub ascent: f32,
    pub descent: f32,
    pub font_monospace_em_width: Option<f32>,
    pub font_id: fontdb::ID,
    pub glyph_id: u16,
    pub color_opt: Option<Color>,
    pub metadata: usize,
    pub cache_key_flags: CacheKeyFlags,
    pub metrics_opt: Option<Metrics>,
}

impl ShapeGlyph {
    fn layout_font_size(&self, font_size: f32, match_mono_width: Option<f32>) -> f32 {
        // Use overridden font size
        let font_size = self.metrics_opt.map_or(font_size, |x| x.font_size);

        let match_mono_em_width = match_mono_width.map(|w| w / font_size);

        match (match_mono_em_width, self.font_monospace_em_width) {
            (Some(match_em_width), Some(glyph_em_width)) if glyph_em_width != match_em_width => {
                let glyph_to_match_factor = glyph_em_width / match_em_width;
                let glyph_font_size = math::roundf(glyph_to_match_factor).max(1.0)
                    / glyph_to_match_factor
                    * font_size;
                log::trace!("Adjusted glyph font size ({font_size} => {glyph_font_size})");
                glyph_font_size
            }
            _ => font_size,
        }
    }

    fn layout(
        &self,
        font_size: f32,
        line_height_opt: Option<f32>,
        x: f32,
        y: f32,
        w: f32,
        level: unicode_bidi::Level,
    ) -> LayoutGlyph {
        LayoutGlyph {
            start: self.start,
            end: self.end,
            font_size,
            line_height_opt,
            font_id: self.font_id,
            glyph_id: self.glyph_id,
            x,
            y,
            w,
            level,
            x_offset: self.x_offset,
            y_offset: self.y_offset,
            color_opt: self.color_opt,
            metadata: self.metadata,
            cache_key_flags: self.cache_key_flags,
        }
    }

    /// Get the width of the [`ShapeGlyph`] in pixels, either using the provided font size
    /// or the [`ShapeGlyph::metrics_opt`] override.
    pub fn width(&self, font_size: f32) -> f32 {
        self.metrics_opt.map_or(font_size, |x| x.font_size) * self.x_advance
    }
}

/// A contiguous set of shaped glyphs that must stay on one visual line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackingGlyphGroup {
    /// Indices into the word's glyph array, in its stored order.
    pub glyphs: Range<usize>,
    logical: Range<usize>,
    /// A conservative cursive-word marker; inter-group tracking is suppressed.
    pub cursive: bool,
}

/// Group a word's shaped glyphs without splitting an extended grapheme.
///
/// `text` is the complete source line because glyph byte offsets are line-relative.
/// The result follows the input glyph order and can be traversed in either direction.
/// The tracked layout uses this grouping for wrapping and hit geometry.
pub fn tracking_glyph_groups(text: &str, glyphs: &[ShapeGlyph]) -> Vec<TrackingGlyphGroup> {
    let graphemes = grapheme_starts(text);
    group_tracked_glyphs(text, &graphemes, glyphs)
}

fn grapheme_starts(text: &str) -> Vec<usize> {
    text.grapheme_indices(true)
        .map(|(start, _)| start)
        .chain(core::iter::once(text.len()))
        .collect()
}

fn group_tracked_glyphs(
    text: &str,
    graphemes: &[usize],
    glyphs: &[ShapeGlyph],
) -> Vec<TrackingGlyphGroup> {
    // Every glyph in one shaped word uses line-relative byte ranges. A
    // cluster can contain many glyphs with the same range, so scan its
    // source only once instead of scanning the range for every glyph.
    let word_bounds = glyphs
        .iter()
        .fold(None, |bounds: Option<Range<usize>>, glyph| {
            Some(match bounds {
                Some(bounds) => bounds.start.min(glyph.start)..bounds.end.max(glyph.end),
                None => glyph.start..glyph.end,
            })
        });
    // CSS Text 3 section 7.2.1 treats a connected word as one unit when
    // cursive elongation is unavailable. The Unicode ArabicShaping data
    // includes Phags-pa and Chorasmian as positional joining scripts.
    // https://www.w3.org/TR/css-text-3/#cursive-script
    // https://www.unicode.org/Public/UCD/latest/ucd/ArabicShaping.txt
    let word_is_cursive = word_bounds
        .and_then(|bounds| text.get(bounds))
        .is_some_and(|word| {
            word.chars().any(|c| {
                matches!(
                    c.script(),
                    Script::Arabic
                        | Script::Syriac
                        | Script::Mandaic
                        | Script::Mongolian
                        | Script::Nko
                        | Script::Manichaean
                        | Script::Psalter_Pahlavi
                        | Script::Sogdian
                        | Script::Old_Uyghur
                        | Script::Adlam
                        | Script::Hanifi_Rohingya
                        | Script::Phags_Pa
                        | Script::Chorasmian
                )
            })
        });
    let mut ranges: Vec<_> = glyphs
        .iter()
        .enumerate()
        .map(|(index, glyph)| {
            let start = graphemes[graphemes.partition_point(|&edge| edge <= glyph.start) - 1];
            let end = graphemes[graphemes.partition_point(|&edge| edge < glyph.end)];
            TrackingGlyphGroup {
                glyphs: index..index + 1,
                logical: start..end,
                cursive: word_is_cursive,
            }
        })
        .collect();

    // Merge overlaps in source order, then keep interleaved glyphs together
    // in stored order. Neither pass depends on the direction of the run.
    ranges.sort_unstable_by_key(|group| group.logical.start);
    let mut by_source: Vec<TrackingGlyphGroup> = Vec::with_capacity(ranges.len());
    for group in ranges {
        if let Some(previous) = by_source.last_mut() {
            if group.logical.start < previous.logical.end {
                previous.logical.end = previous.logical.end.max(group.logical.end);
                previous.glyphs.start = previous.glyphs.start.min(group.glyphs.start);
                previous.glyphs.end = previous.glyphs.end.max(group.glyphs.end);
                continue;
            }
        }
        by_source.push(group);
    }
    by_source.sort_unstable_by_key(|group| group.glyphs.start);
    let mut groups: Vec<TrackingGlyphGroup> = Vec::with_capacity(by_source.len());
    for group in by_source {
        if let Some(previous) = groups.last_mut() {
            if group.glyphs.start < previous.glyphs.end {
                previous.glyphs.end = previous.glyphs.end.max(group.glyphs.end);
                previous.logical.start = previous.logical.start.min(group.logical.start);
                previous.logical.end = previous.logical.end.max(group.logical.end);
                continue;
            }
        }
        groups.push(group);
    }
    groups
}

/// A shaped word (for word wrapping)
#[derive(Clone, Debug)]
pub struct ShapeWord {
    pub blank: bool,
    pub glyphs: Vec<ShapeGlyph>,
}

impl ShapeWord {
    pub fn new(
        font_system: &mut FontSystem,
        line: &str,
        attrs_list: &AttrsList,
        word_range: Range<usize>,
        level: unicode_bidi::Level,
        blank: bool,
        shaping: Shaping,
    ) -> Self {
        Self::new_in_buffer(
            &mut ShapeBuffer::default(),
            font_system,
            line,
            attrs_list,
            word_range,
            level,
            blank,
            shaping,
        )
    }

    /// Shape a word into a set of glyphs, using a scratch buffer.
    #[allow(clippy::too_many_arguments)]
    pub fn new_in_buffer(
        scratch: &mut ShapeBuffer,
        font_system: &mut FontSystem,
        line: &str,
        attrs_list: &AttrsList,
        word_range: Range<usize>,
        level: unicode_bidi::Level,
        blank: bool,
        shaping: Shaping,
    ) -> Self {
        let word = &line[word_range.clone()];

        log::trace!(
            "      Word{}: '{}'",
            if blank { " BLANK" } else { "" },
            word
        );

        let mut glyphs = Vec::new();
        let span_rtl = level.is_rtl();

        let mut start_run = word_range.start;
        let mut attrs = attrs_list.defaults();
        for (egc_i, _egc) in word.grapheme_indices(true) {
            let start_egc = word_range.start + egc_i;
            let attrs_egc = attrs_list.get_span(start_egc);
            if !attrs.compatible(&attrs_egc) {
                shaping.run(
                    scratch,
                    &mut glyphs,
                    font_system,
                    line,
                    attrs_list,
                    start_run,
                    start_egc,
                    span_rtl,
                );

                start_run = start_egc;
                attrs = attrs_egc;
            }
        }
        if start_run < word_range.end {
            shaping.run(
                scratch,
                &mut glyphs,
                font_system,
                line,
                attrs_list,
                start_run,
                word_range.end,
                span_rtl,
            );
        }

        Self { blank, glyphs }
    }

    /// Get the width of the [`ShapeWord`] in pixels, using the [`ShapeGlyph::width`] function.
    pub fn width(&self, font_size: f32) -> f32 {
        let mut width = 0.0;
        for glyph in self.glyphs.iter() {
            width += glyph.width(font_size);
        }
        width
    }
}

/// A shaped span (for bidirectional processing)
#[derive(Clone, Debug)]
pub struct ShapeSpan {
    pub level: unicode_bidi::Level,
    pub words: Vec<ShapeWord>,
}

impl ShapeSpan {
    pub fn new(
        font_system: &mut FontSystem,
        line: &str,
        attrs_list: &AttrsList,
        span_range: Range<usize>,
        line_rtl: bool,
        level: unicode_bidi::Level,
        shaping: Shaping,
    ) -> Self {
        Self::new_in_buffer(
            &mut ShapeBuffer::default(),
            font_system,
            line,
            attrs_list,
            span_range,
            line_rtl,
            level,
            shaping,
        )
    }

    /// Shape a span into a set of words, using a scratch buffer.
    pub fn new_in_buffer(
        scratch: &mut ShapeBuffer,
        font_system: &mut FontSystem,
        line: &str,
        attrs_list: &AttrsList,
        span_range: Range<usize>,
        line_rtl: bool,
        level: unicode_bidi::Level,
        shaping: Shaping,
    ) -> Self {
        let span = &line[span_range.start..span_range.end];

        log::trace!(
            "  Span {}: '{}'",
            if level.is_rtl() { "RTL" } else { "LTR" },
            span
        );

        let mut words = Vec::new();

        let mut start_word = 0;
        for (end_lb, _) in unicode_linebreak::linebreaks(span) {
            let mut start_lb = end_lb;
            for (i, c) in span[start_word..end_lb].char_indices().rev() {
                // TODO: Not all whitespace characters are linebreakable, e.g. 00A0 (No-break
                // space)
                // https://www.unicode.org/reports/tr14/#GL
                // https://www.unicode.org/Public/UCD/latest/ucd/PropList.txt
                if c.is_whitespace() {
                    start_lb = start_word + i;
                } else {
                    break;
                }
            }
            if start_word < start_lb {
                words.push(ShapeWord::new_in_buffer(
                    scratch,
                    font_system,
                    line,
                    attrs_list,
                    (span_range.start + start_word)..(span_range.start + start_lb),
                    level,
                    false,
                    shaping,
                ));
            }
            if start_lb < end_lb {
                for (i, c) in span[start_lb..end_lb].char_indices() {
                    // assert!(c.is_whitespace());
                    words.push(ShapeWord::new_in_buffer(
                        scratch,
                        font_system,
                        line,
                        attrs_list,
                        (span_range.start + start_lb + i)
                            ..(span_range.start + start_lb + i + c.len_utf8()),
                        level,
                        true,
                        shaping,
                    ));
                }
            }
            start_word = end_lb;
        }

        // Reverse glyphs in RTL lines
        if line_rtl {
            for word in &mut words {
                word.glyphs.reverse();
            }
        }

        // Reverse words in spans that do not match line direction
        if line_rtl != level.is_rtl() {
            words.reverse();
        }

        ShapeSpan { level, words }
    }
}

/// A shaped line (or paragraph)
#[derive(Clone, Debug)]
pub struct ShapeLine {
    pub rtl: bool,
    pub spans: Vec<ShapeSpan>,
    pub metrics_opt: Option<Metrics>,
}

// Visual Line Ranges: (span_index, (first_word_index, first_glyph_index), (last_word_index, last_glyph_index))
type VlRange = (usize, (usize, usize), (usize, usize));

#[derive(Default)]
struct VisualLine {
    ranges: Vec<VlRange>,
    spaces: u32,
    w: f32,
}

impl ShapeLine {
    /// # Panics
    ///
    /// Will panic if `line` contains more than one paragraph.
    pub fn new(
        font_system: &mut FontSystem,
        line: &str,
        attrs_list: &AttrsList,
        shaping: Shaping,
        tab_width: u16,
    ) -> Self {
        Self::new_in_buffer(
            &mut ShapeBuffer::default(),
            font_system,
            line,
            attrs_list,
            shaping,
            tab_width,
        )
    }

    /// Shape a line into a set of spans, using a scratch buffer. If [`unicode_bidi::BidiInfo`]
    /// detects multiple paragraphs, they will be joined.
    ///
    /// # Panics
    ///
    /// Will panic if `line` contains multiple paragraphs that do not have matching direction
    pub fn new_in_buffer(
        scratch: &mut ShapeBuffer,
        font_system: &mut FontSystem,
        line: &str,
        attrs_list: &AttrsList,
        shaping: Shaping,
        tab_width: u16,
    ) -> Self {
        let mut spans = Vec::new();

        let mut bidi = unicode_bidi::BidiInfo::new(line, None);
        let first_level = bidi.paragraphs.first().map(|para| para.level);
        // A line can hold paragraph separators other than a line ending. It
        // stays one line, and every paragraph takes the first one's direction.
        if bidi
            .paragraphs
            .iter()
            .any(|para| Some(para.level.is_rtl()) != first_level.map(|level| level.is_rtl()))
        {
            bidi = unicode_bidi::BidiInfo::new(line, first_level);
        }
        let rtl = first_level.is_some_and(|level| level.is_rtl());

        log::trace!("Line {}: '{}'", if rtl { "RTL" } else { "LTR" }, line);

        for para_info in bidi.paragraphs.iter() {
            let line_rtl = rtl;

            let line_range = para_info.range.clone();
            let levels = Self::adjust_levels(&unicode_bidi::Paragraph::new(&bidi, para_info));

            // `levels` starts where the paragraph starts.
            // Find consecutive level runs. We use this to create Spans.
            // Each span is a set of characters with equal levels.
            let mut start = line_range.start;
            let mut run_level = levels[0];
            // Surface patch (issue 685): most lines have a single bidi span;
            // reserving `byte_len + 1` allocated hundreds of KiB per long line.
            spans.reserve(1);

            for (i, &new_level) in (line_range.start..).zip(levels.iter()).skip(1) {
                if new_level != run_level {
                    // End of the previous run, start of a new one.
                    spans.push(ShapeSpan::new_in_buffer(
                        scratch,
                        font_system,
                        line,
                        attrs_list,
                        start..i,
                        line_rtl,
                        run_level,
                        shaping,
                    ));
                    start = i;
                    run_level = new_level;
                }
            }
            spans.push(ShapeSpan::new_in_buffer(
                scratch,
                font_system,
                line,
                attrs_list,
                start..line_range.end,
                line_rtl,
                run_level,
                shaping,
            ));
        }

        // Adjust for tabs
        let mut x = 0.0;
        for span in spans.iter_mut() {
            for word in span.words.iter_mut() {
                for glyph in word.glyphs.iter_mut() {
                    if line.get(glyph.start..glyph.end) == Some("\t") {
                        // Tabs are shaped as spaces, so they will always have the x_advance of a space.
                        let tab_x_advance = (tab_width as f32) * glyph.x_advance;
                        let tab_stop = (math::floorf(x / tab_x_advance) + 1.0) * tab_x_advance;
                        glyph.x_advance = tab_stop - x;
                    }
                    x += glyph.x_advance;
                }
            }
        }

        Self {
            rtl,
            spans,
            metrics_opt: attrs_list.defaults().metrics_opt.map(|x| x.into()),
        }
    }

    // A modified version of first part of unicode_bidi::bidi_info::visual_run
    fn adjust_levels(para: &unicode_bidi::Paragraph) -> Vec<unicode_bidi::Level> {
        use unicode_bidi::BidiClass::*;
        // Only the paragraph's own part of the line: a line can hold as many
        // paragraphs as it has characters.
        let range = para.para.range.clone();
        let text = &para.info.text[range.clone()];
        let mut levels = para.info.levels[range.clone()].to_vec();
        crate::work::add(levels.len() + text.len());
        let line_classes = &para.info.original_classes[range.clone()];
        let line_levels = &mut levels[..];

        // Reset some whitespace chars to paragraph level.
        // <http://www.unicode.org/reports/tr9/#L1>
        // Each paragraph before this one ends in a separator, which closes its
        // run. Only the first starts with one open.
        let mut reset_from: Option<usize> = (range.start == 0).then_some(0);
        let mut reset_to: Option<usize> = None;
        for (i, c) in text.char_indices() {
            match line_classes[i] {
                // Ignored by X9
                RLE | LRE | RLO | LRO | PDF | BN => {}
                // Segment separator, Paragraph separator
                B | S => {
                    assert_eq!(reset_to, None);
                    reset_to = Some(i + c.len_utf8());
                    if reset_from.is_none() {
                        reset_from = Some(i);
                    }
                }
                // Whitespace, isolate formatting
                WS | FSI | LRI | RLI | PDI => {
                    if reset_from.is_none() {
                        reset_from = Some(i);
                    }
                }
                _ => {
                    reset_from = None;
                }
            }
            if let (Some(from), Some(to)) = (reset_from, reset_to) {
                for level in &mut line_levels[from..to] {
                    *level = para.para.level;
                }
                reset_from = None;
                reset_to = None;
            }
        }
        if let Some(from) = reset_from {
            for level in &mut line_levels[from..] {
                *level = para.para.level;
            }
        }
        levels
    }

    // A modified version of second part of unicode_bidi::bidi_info::visual run
    fn reorder(&self, line_range: &[VlRange]) -> Vec<Range<usize>> {
        let line: Vec<unicode_bidi::Level> = line_range
            .iter()
            .map(|(span_index, _, _)| self.spans[*span_index].level)
            .collect();
        // Find consecutive level runs.
        let mut runs = Vec::new();
        let mut start = 0;
        let mut run_level = line[start];
        let mut min_level = run_level;
        let mut max_level = run_level;

        for (i, &new_level) in line.iter().enumerate().skip(start + 1) {
            if new_level != run_level {
                // End of the previous run, start of a new one.
                runs.push(start..i);
                start = i;
                run_level = new_level;
                min_level = min(run_level, min_level);
                max_level = max(run_level, max_level);
            }
        }
        runs.push(start..line.len());

        let run_count = runs.len();

        // Re-order the odd runs.
        // <http://www.unicode.org/reports/tr9/#L2>

        // Stop at the lowest *odd* level.
        // A line wholly at the highest level, which is even, has no odd level
        // at or above its lowest, so nothing is reversed.
        let Ok(lowest_rtl) = min_level.new_lowest_ge_rtl() else {
            return runs;
        };
        min_level = lowest_rtl;

        while max_level >= min_level {
            // Look for the start of a sequence of consecutive runs of max_level or higher.
            let mut seq_start = 0;
            while seq_start < run_count {
                if line[runs[seq_start].start] < max_level {
                    seq_start += 1;
                    continue;
                }

                // Found the start of a sequence. Now find the end.
                let mut seq_end = seq_start + 1;
                while seq_end < run_count {
                    if line[runs[seq_end].start] < max_level {
                        break;
                    }
                    seq_end += 1;
                }

                // Reverse the runs within this sequence.
                runs[seq_start..seq_end].reverse();

                seq_start = seq_end;
            }
            max_level
                .lower(1)
                .expect("Lowering embedding level below zero");
        }

        runs
    }

    pub fn layout(
        &self,
        font_size: f32,
        width_opt: Option<f32>,
        wrap: Wrap,
        align: Option<Align>,
        match_mono_width: Option<f32>,
    ) -> Vec<LayoutLine> {
        let mut lines = Vec::with_capacity(1);
        self.layout_to_buffer(
            &mut ShapeBuffer::default(),
            font_size,
            width_opt,
            wrap,
            align,
            &mut lines,
            match_mono_width,
        );
        lines
    }

    pub fn layout_to_buffer(
        &self,
        scratch: &mut ShapeBuffer,
        font_size: f32,
        width_opt: Option<f32>,
        wrap: Wrap,
        align: Option<Align>,
        layout_lines: &mut Vec<LayoutLine>,
        match_mono_width: Option<f32>,
    ) {
        self.layout_to_buffer_with_tracking(
            scratch,
            font_size,
            width_opt,
            wrap,
            align,
            layout_lines,
            match_mono_width,
            None,
        );
    }

    /// Release spare vector capacity held by `spans` and significantly
    /// over-allocated `words` vectors.
    pub fn shrink_to_fit(&mut self) {
        self.spans.shrink_to_fit();
        for span in &mut self.spans {
            if span.words.capacity() > span.words.len() + 64 {
                span.words.shrink_to_fit();
            }
        }
    }

    /// Approximate heap bytes held by this shaped line, counted from vector
    /// capacities.
    pub fn heap_bytes(&self) -> usize {
        self.spans.capacity() * mem::size_of::<ShapeSpan>()
            + self
                .spans
                .iter()
                .map(|span| {
                    span.words.capacity() * mem::size_of::<ShapeWord>()
                        + span
                            .words
                            .iter()
                            .map(|word| word.glyphs.capacity() * mem::size_of::<ShapeGlyph>())
                            .sum::<usize>()
                })
                .sum::<usize>()
    }

    /// Measure this shaped line with no width limit (`width = None`), returning
    /// `(line_w, max_ascent, max_descent, line_height_opt, no_wrap_width, can_fast_measure)`
    /// where `can_fast_measure` is true when no glyph overrides `metrics_opt`
    /// and every glyph has `ascent >= 0.0` (so `measure_wrapped_lines` can skip
    /// building `LayoutGlyph`s whenever `line_height >= max_descent`).
    pub fn measure_unbounded(
        &self,
        font_size: f32,
        match_mono_width: Option<f32>,
        text: &str,
        spacing: f32,
    ) -> (f32, f32, f32, Option<f32>, f32, bool) {
        if let Some(tracking) = Tracking::new(self, text, font_size, match_mono_width, spacing) {
            return tracking.measure_unbounded(self, font_size, match_mono_width);
        }
        self.measure_unbounded_untracked(font_size, match_mono_width)
    }

    fn measure_unbounded_untracked(
        &self,
        font_size: f32,
        match_mono_width: Option<f32>,
    ) -> (f32, f32, f32, Option<f32>, f32, bool) {
        let mut has_any_range = false;
        let mut vl_w = 0.0_f32;
        let mut no_wrap_width = 0.0_f32;
        let mut max_ascent = 0.0_f32;
        let mut max_descent = 0.0_f32;
        let mut min_ascent = 0.0_f32;
        let mut line_height_opt: Option<f32> = None;

        for span in &self.spans {
            if span.words.is_empty() {
                continue;
            }
            has_any_range = true;
            let mut word_range_width = 0.0_f32;
            let mut visit_word = |word: &ShapeWord| {
                let word_width = word.width(font_size);
                let before = vl_w + word_range_width;
                let after = vl_w + (word_range_width + word_width);
                if before > no_wrap_width {
                    no_wrap_width = before;
                }
                if after > no_wrap_width {
                    no_wrap_width = after;
                }
                word_range_width += word_width;
                for glyph in &word.glyphs {
                    let glyph_font_size = glyph.layout_font_size(font_size, match_mono_width);
                    let ascent = glyph_font_size * glyph.ascent;
                    max_ascent = max_ascent.max(ascent);
                    min_ascent = min_ascent.min(ascent);
                    max_descent = max_descent.max(glyph_font_size * glyph.descent);
                    if let Some(metrics) = glyph.metrics_opt {
                        line_height_opt = Some(
                            line_height_opt
                                .map_or(metrics.line_height, |lh| lh.max(metrics.line_height)),
                        );
                    }
                }
            };
            if self.rtl != span.level.is_rtl() {
                for word in span.words.iter().rev() {
                    visit_word(word);
                }
            } else {
                for word in &span.words {
                    visit_word(word);
                }
            }
            vl_w += word_range_width;
        }

        let can_fast_measure =
            self.metrics_opt.is_none() && line_height_opt.is_none() && min_ascent >= 0.0;
        if !has_any_range {
            return (
                0.0,
                0.0,
                0.0,
                self.metrics_opt.map(|m| m.line_height),
                0.0,
                self.metrics_opt.is_none(),
            );
        }
        let no_wrap = if vl_w.is_finite() && no_wrap_width.is_finite() {
            no_wrap_width.max(vl_w)
        } else {
            f32::INFINITY
        };
        (
            vl_w,
            max_ascent,
            max_descent,
            line_height_opt,
            no_wrap,
            can_fast_measure,
        )
    }

    fn measure_wrapped_with_tracking(
        &self,
        scratch: &mut ShapeBuffer,
        font_size: f32,
        width_opt: Option<f32>,
        wrap: Wrap,
        tracking: Option<&Tracking>,
    ) -> (f32, usize) {
        let mut visual_lines = {
            let mut vl = mem::take(&mut scratch.visual_lines);
            vl.clear();
            vl
        };
        self.fit_visual_lines(font_size, width_opt, wrap, tracking, &mut visual_lines);
        let mut widest = 0.0_f32;
        let mut count = 0usize;
        for vl in &visual_lines {
            if vl.ranges.is_empty() {
                continue;
            }
            widest = widest.max(vl.w);
            count += 1;
        }
        scratch.visual_lines = visual_lines;
        if count == 0 {
            (0.0, 1)
        } else {
            (widest, count)
        }
    }

    /// Measure both unbounded metrics and (when `width_opt` is `Some(w)` and
    /// `can_fast_measure` holds) wrapped visual-line count/width in one pass,
    /// building letter-spacing [`Tracking`] data at most once.
    #[allow(clippy::too_many_arguments)]
    pub fn measure_unbounded_and_wrapped(
        &self,
        scratch: &mut ShapeBuffer,
        font_size: f32,
        width_opt: Option<f32>,
        wrap: Wrap,
        text: &str,
        spacing: f32,
    ) -> (
        (f32, f32, f32, Option<f32>, f32, bool),
        Option<(f32, usize)>,
    ) {
        let tracking = Tracking::new(self, text, font_size, None, spacing);
        let unbounded = match &tracking {
            Some(t) => t.measure_unbounded(self, font_size, None),
            None => self.measure_unbounded_untracked(font_size, None),
        };
        let wrapped = match width_opt {
            Some(w) if unbounded.5 => {
                if wrap != Wrap::Glyph && w >= unbounded.4 {
                    Some((unbounded.0, 1))
                } else {
                    Some(self.measure_wrapped_with_tracking(
                        scratch,
                        font_size,
                        Some(w),
                        wrap,
                        tracking.as_ref(),
                    ))
                }
            }
            _ => None,
        };
        (unbounded, wrapped)
    }

    /// Measure the widest visual line and visual line count at `width_opt`
    /// without running bidi reorder or allocating `LayoutGlyph`s (uses
    /// `match_mono_width = None`).
    ///
    /// Valid when `measure_unbounded` reported `can_fast_measure == true`,
    /// `line_height >= max_descent`, and `max_ascent + max_descent` is finite
    /// (so no visual line has `line_y < 0.0` or a custom `line_height_opt`).
    pub fn measure_wrapped_lines(
        &self,
        scratch: &mut ShapeBuffer,
        font_size: f32,
        width_opt: Option<f32>,
        wrap: Wrap,
        text: &str,
        spacing: f32,
    ) -> (f32, usize) {
        let tracking = Tracking::new(self, text, font_size, None, spacing);
        self.measure_wrapped_with_tracking(scratch, font_size, width_opt, wrap, tracking.as_ref())
    }

    /// Lay out this shaped line into `layout_lines` using a caller-owned
    /// `ShapeBuffer` scratch and paragraph letter spacing.
    pub fn layout_tracked_text(
        &self,
        scratch: &mut ShapeBuffer,
        font_size: f32,
        width_opt: Option<f32>,
        wrap: Wrap,
        align: Option<Align>,
        layout_lines: &mut Vec<LayoutLine>,
        match_mono_width: Option<f32>,
        text: &str,
        spacing: f32,
    ) {
        let tracking = Tracking::new(self, text, font_size, match_mono_width, spacing);
        self.layout_to_buffer_with_tracking(
            scratch,
            font_size,
            width_opt,
            wrap,
            align,
            layout_lines,
            match_mono_width,
            tracking.as_ref(),
        );
    }

    fn fit_visual_lines(
        &self,
        font_size: f32,
        width_opt: Option<f32>,
        wrap: Wrap,
        tracking: Option<&Tracking>,
        visual_lines: &mut Vec<VisualLine>,
    ) {
        fn add_to_visual_line(
            vl: &mut VisualLine,
            span_index: usize,
            start: (usize, usize),
            end: (usize, usize),
            width: f32,
            number_of_blanks: u32,
        ) {
            if end == start {
                return;
            }

            vl.ranges.push((span_index, start, end));
            vl.w += width;
            vl.spaces += number_of_blanks;
        }

        let mut current_visual_line = VisualLine::default();

        if let Some(tracking) = tracking {
            tracking.fit(self, width_opt.unwrap_or(f32::INFINITY), wrap, visual_lines);
        } else if wrap == Wrap::None {
            for (span_index, span) in self.spans.iter().enumerate() {
                let mut word_range_width = 0.;
                let mut number_of_blanks: u32 = 0;
                for word in span.words.iter() {
                    let word_width = word.width(font_size);
                    word_range_width += word_width;
                    if word.blank {
                        number_of_blanks += 1;
                    }
                }
                add_to_visual_line(
                    &mut current_visual_line,
                    span_index,
                    (0, 0),
                    (span.words.len(), 0),
                    word_range_width,
                    number_of_blanks,
                );
            }
        } else {
            for (span_index, span) in self.spans.iter().enumerate() {
                let mut word_range_width = 0.;
                let mut width_before_last_blank = 0.;
                let mut number_of_blanks: u32 = 0;

                // Create the word ranges that fits in a visual line
                if self.rtl != span.level.is_rtl() {
                    // incongruent directions
                    let mut fitting_start = (span.words.len(), 0);
                    for (i, word) in span.words.iter().enumerate().rev() {
                        let word_width = word.width(font_size);

                        // Addition in the same order used to compute the final width, so that
                        // relayouts with that width as the `line_width` will produce the same
                        // wrapping results.
                        if current_visual_line.w + (word_range_width + word_width)
                            <= width_opt.unwrap_or(f32::INFINITY)
                            // Include one blank word over the width limit since it won't be
                            // counted in the final width
                            || (word.blank
                                && (current_visual_line.w + word_range_width) <= width_opt.unwrap_or(f32::INFINITY))
                        {
                            // fits
                            if word.blank {
                                number_of_blanks += 1;
                                width_before_last_blank = word_range_width;
                            }
                            word_range_width += word_width;
                            continue;
                        } else if wrap == Wrap::Glyph
                            // Make sure that the word is able to fit on it's own line, if not, fall back to Glyph wrapping.
                            || (wrap == Wrap::WordOrGlyph && word_width > width_opt.unwrap_or(f32::INFINITY))
                        {
                            // Commit the current line so that the word starts on the next line.
                            if word_range_width > 0.
                                && wrap == Wrap::WordOrGlyph
                                && word_width > width_opt.unwrap_or(f32::INFINITY)
                            {
                                add_to_visual_line(
                                    &mut current_visual_line,
                                    span_index,
                                    (i + 1, 0),
                                    fitting_start,
                                    word_range_width,
                                    number_of_blanks,
                                );

                                visual_lines.push(current_visual_line);
                                current_visual_line = VisualLine::default();

                                number_of_blanks = 0;
                                word_range_width = 0.;

                                fitting_start = (i, 0);
                            }

                            for (glyph_i, glyph) in word.glyphs.iter().enumerate().rev() {
                                let glyph_width = glyph.width(font_size);
                                if current_visual_line.w + (word_range_width + glyph_width)
                                    <= width_opt.unwrap_or(f32::INFINITY)
                                {
                                    word_range_width += glyph_width;
                                    continue;
                                } else {
                                    add_to_visual_line(
                                        &mut current_visual_line,
                                        span_index,
                                        (i, glyph_i + 1),
                                        fitting_start,
                                        word_range_width,
                                        number_of_blanks,
                                    );
                                    visual_lines.push(current_visual_line);
                                    current_visual_line = VisualLine::default();

                                    number_of_blanks = 0;
                                    word_range_width = glyph_width;
                                    fitting_start = (i, glyph_i + 1);
                                }
                            }
                        } else {
                            // Wrap::Word, Wrap::WordOrGlyph

                            // If we had a previous range, commit that line before the next word.
                            if word_range_width > 0. {
                                // Current word causing a wrap is not whitespace, so we ignore the
                                // previous word if it's a whitespace
                                let trailing_blank = span
                                    .words
                                    .get(i + 1)
                                    .map_or(false, |previous_word| previous_word.blank);
                                if trailing_blank {
                                    number_of_blanks = number_of_blanks.saturating_sub(1);
                                    add_to_visual_line(
                                        &mut current_visual_line,
                                        span_index,
                                        (i + 2, 0),
                                        fitting_start,
                                        width_before_last_blank,
                                        number_of_blanks,
                                    );
                                } else {
                                    add_to_visual_line(
                                        &mut current_visual_line,
                                        span_index,
                                        (i + 1, 0),
                                        fitting_start,
                                        word_range_width,
                                        number_of_blanks,
                                    );
                                }

                                visual_lines.push(current_visual_line);
                                current_visual_line = VisualLine::default();
                                number_of_blanks = 0;
                            }

                            if word.blank {
                                word_range_width = 0.;
                                fitting_start = (i, 0);
                            } else {
                                word_range_width = word_width;
                                fitting_start = (i + 1, 0);
                            }
                        }
                    }
                    add_to_visual_line(
                        &mut current_visual_line,
                        span_index,
                        (0, 0),
                        fitting_start,
                        word_range_width,
                        number_of_blanks,
                    );
                } else {
                    // congruent direction
                    let mut fitting_start = (0, 0);
                    for (i, word) in span.words.iter().enumerate() {
                        let word_width = word.width(font_size);
                        if current_visual_line.w + (word_range_width + word_width)
                            <= width_opt.unwrap_or(f32::INFINITY)
                            // Include one blank word over the width limit since it won't be
                            // counted in the final width.
                            || (word.blank
                                && (current_visual_line.w + word_range_width) <= width_opt.unwrap_or(f32::INFINITY))
                        {
                            // fits
                            if word.blank {
                                number_of_blanks += 1;
                                width_before_last_blank = word_range_width;
                            }
                            word_range_width += word_width;
                            continue;
                        } else if wrap == Wrap::Glyph
                            // Make sure that the word is able to fit on it's own line, if not, fall back to Glyph wrapping.
                            || (wrap == Wrap::WordOrGlyph && word_width > width_opt.unwrap_or(f32::INFINITY))
                        {
                            // Commit the current line so that the word starts on the next line.
                            if word_range_width > 0.
                                && wrap == Wrap::WordOrGlyph
                                && word_width > width_opt.unwrap_or(f32::INFINITY)
                            {
                                add_to_visual_line(
                                    &mut current_visual_line,
                                    span_index,
                                    fitting_start,
                                    (i, 0),
                                    word_range_width,
                                    number_of_blanks,
                                );

                                visual_lines.push(current_visual_line);
                                current_visual_line = VisualLine::default();

                                number_of_blanks = 0;
                                word_range_width = 0.;

                                fitting_start = (i, 0);
                            }

                            for (glyph_i, glyph) in word.glyphs.iter().enumerate() {
                                let glyph_width = glyph.width(font_size);
                                if current_visual_line.w + (word_range_width + glyph_width)
                                    <= width_opt.unwrap_or(f32::INFINITY)
                                {
                                    word_range_width += glyph_width;
                                    continue;
                                } else {
                                    add_to_visual_line(
                                        &mut current_visual_line,
                                        span_index,
                                        fitting_start,
                                        (i, glyph_i),
                                        word_range_width,
                                        number_of_blanks,
                                    );
                                    visual_lines.push(current_visual_line);
                                    current_visual_line = VisualLine::default();

                                    number_of_blanks = 0;
                                    word_range_width = glyph_width;
                                    fitting_start = (i, glyph_i);
                                }
                            }
                        } else {
                            // Wrap::Word, Wrap::WordOrGlyph

                            // If we had a previous range, commit that line before the next word.
                            if word_range_width > 0. {
                                // Current word causing a wrap is not whitespace, so we ignore the
                                // previous word if it's a whitespace.
                                let trailing_blank = i > 0 && span.words[i - 1].blank;

                                if trailing_blank {
                                    number_of_blanks = number_of_blanks.saturating_sub(1);
                                    add_to_visual_line(
                                        &mut current_visual_line,
                                        span_index,
                                        fitting_start,
                                        (i - 1, 0),
                                        width_before_last_blank,
                                        number_of_blanks,
                                    );
                                } else {
                                    add_to_visual_line(
                                        &mut current_visual_line,
                                        span_index,
                                        fitting_start,
                                        (i, 0),
                                        word_range_width,
                                        number_of_blanks,
                                    );
                                }

                                visual_lines.push(current_visual_line);
                                current_visual_line = VisualLine::default();
                                number_of_blanks = 0;
                            }

                            if word.blank {
                                word_range_width = 0.;
                                fitting_start = (i + 1, 0);
                            } else {
                                word_range_width = word_width;
                                fitting_start = (i, 0);
                            }
                        }
                    }
                    add_to_visual_line(
                        &mut current_visual_line,
                        span_index,
                        fitting_start,
                        (span.words.len(), 0),
                        word_range_width,
                        number_of_blanks,
                    );
                }
            }
        }

        if !current_visual_line.ranges.is_empty() {
            visual_lines.push(current_visual_line);
        }
    }

    fn layout_to_buffer_with_tracking(
        &self,
        scratch: &mut ShapeBuffer,
        font_size: f32,
        width_opt: Option<f32>,
        wrap: Wrap,
        align: Option<Align>,
        layout_lines: &mut Vec<LayoutLine>,
        match_mono_width: Option<f32>,
        tracking: Option<&Tracking>,
    ) {
        // For each visual line a list of  (span index,  and range of words in that span)
        // Note that a BiDi visual line could have multiple spans or parts of them
        // let mut vl_range_of_spans = Vec::with_capacity(1);
        let mut visual_lines: Vec<VisualLine> = {
            let mut visual_lines = mem::take(&mut scratch.visual_lines);
            visual_lines.clear();
            visual_lines
        };

        self.fit_visual_lines(font_size, width_opt, wrap, tracking, &mut visual_lines);

        // Create the LayoutLines using the ranges inside visual lines
        let align = align.unwrap_or({
            if self.rtl {
                Align::Right
            } else {
                Align::Left
            }
        });

        let line_width = match width_opt {
            Some(width) => width,
            None => {
                let mut width: f32 = 0.0;
                for visual_line in visual_lines.iter() {
                    width = width.max(visual_line.w);
                }
                width
            }
        };

        let start_x = if self.rtl { line_width } else { 0.0 };

        let number_of_visual_lines = visual_lines.len();
        layout_lines.reserve_exact(number_of_visual_lines.max(1));
        for (index, visual_line) in visual_lines.iter().enumerate() {
            if visual_line.ranges.is_empty() {
                continue;
            }
            let new_order = self.reorder(&visual_line.ranges);
            // Surface patch (issue 685): pre-count glyphs for this visual line
            // so `glyphs` is allocated once at exact capacity (no growth
            // reallocations and no `shrink_to_fit` reallocation afterwards).
            let mut glyph_cap = 0usize;
            for &(span_index, (starting_word, starting_glyph), (ending_word, ending_glyph)) in
                visual_line.ranges.iter()
            {
                let span = &self.spans[span_index];
                for i in starting_word..ending_word + usize::from(ending_glyph != 0) {
                    let word_len = span.words[i].glyphs.len();
                    glyph_cap += match (i == starting_word, i == ending_word) {
                        (false, false) => word_len,
                        (true, false) => word_len.saturating_sub(starting_glyph),
                        (false, true) => ending_glyph,
                        (true, true) => ending_glyph.saturating_sub(starting_glyph),
                    };
                }
            }
            let mut glyphs = Vec::with_capacity(glyph_cap);
            let mut x = start_x;
            let mut y = 0.;
            let mut max_ascent: f32 = 0.;
            let mut max_descent: f32 = 0.;
            let alignment_correction = match (align, self.rtl) {
                (Align::Left, true) => line_width - visual_line.w,
                (Align::Left, false) => 0.,
                (Align::Right, true) => 0.,
                (Align::Right, false) => line_width - visual_line.w,
                (Align::Center, _) => (line_width - visual_line.w) / 2.0,
                (Align::End, _) => line_width - visual_line.w,
                (Align::Justified, _) => 0.,
            };

            if self.rtl {
                x -= alignment_correction;
            } else {
                x += alignment_correction;
            }

            // TODO: Only certain `is_whitespace` chars are typically expanded but this is what is
            // currently used to compute `visual_line.spaces`.
            //
            // https://www.unicode.org/reports/tr14/#Introduction
            // > When expanding or compressing interword space according to common
            // > typographical practice, only the spaces marked by U+0020 SPACE and U+00A0
            // > NO-BREAK SPACE are subject to compression, and only spaces marked by U+0020
            // > SPACE, U+00A0 NO-BREAK SPACE, and occasionally spaces marked by U+2009 THIN
            // > SPACE are subject to expansion. All other space characters normally have
            // > fixed width.
            //
            // (also some spaces aren't followed by potential linebreaks but they could
            //  still be expanded)

            // Amount of extra width added to each blank space within a line.
            let justification_expansion = if matches!(align, Align::Justified)
                && visual_line.spaces > 0
                // Don't justify the last line in a paragraph.
                && index != number_of_visual_lines - 1
            {
                (line_width - visual_line.w) / visual_line.spaces as f32
            } else {
                0.
            };

            let mut previous_unit = None;
            let mut previous_advance = None;
            let mut process_range = |range: Range<usize>| {
                for &(span_index, (starting_word, starting_glyph), (ending_word, ending_glyph)) in
                    visual_line.ranges[range.clone()].iter()
                {
                    let span = &self.spans[span_index];
                    // If ending_glyph is not 0 we need to include glyphs from the ending_word
                    for i in starting_word..ending_word + usize::from(ending_glyph != 0) {
                        let word = &span.words[i];
                        let included_glyphs = match (i == starting_word, i == ending_word) {
                            (false, false) => &word.glyphs[..],
                            (true, false) => &word.glyphs[starting_glyph..],
                            (false, true) => &word.glyphs[..ending_glyph],
                            (true, true) => &word.glyphs[starting_glyph..ending_glyph],
                        };

                        let first_glyph = if i == starting_word {
                            starting_glyph
                        } else {
                            0
                        };
                        for (glyph_index, glyph) in included_glyphs.iter().enumerate() {
                            let glyph_font_size =
                                glyph.layout_font_size(font_size, match_mono_width);
                            let tracked_glyph = tracking.map(|tracking| {
                                tracking.glyph(span_index, i, first_glyph + glyph_index)
                            });
                            let unit = tracked_glyph.and_then(|tracked| tracked.unit);
                            if let Some(unit) = unit {
                                if previous_unit != Some(unit) {
                                    if let (Some(tracking), Some(index)) =
                                        (tracking, previous_advance)
                                    {
                                        let gap = tracking.spacing;
                                        let previous: &mut LayoutGlyph = &mut glyphs[index];
                                        previous.w += gap;
                                        if self.rtl {
                                            previous.x -= gap;
                                            previous.x_offset += gap / previous.font_size;
                                            x -= gap;
                                        } else {
                                            x += gap;
                                        }
                                    }
                                    previous_unit = Some(unit);
                                    previous_advance = None;
                                }
                            }
                            let x_advance = glyph_font_size * glyph.x_advance
                                + if word.blank {
                                    justification_expansion
                                } else {
                                    0.0
                                };
                            if self.rtl {
                                x -= x_advance;
                            }
                            let y_advance = glyph_font_size * glyph.y_advance;
                            if unit.is_some() && x_advance > 0. {
                                previous_advance = Some(glyphs.len());
                            }
                            let mut placed = glyph.layout(
                                glyph_font_size,
                                glyph.metrics_opt.map(|x| x.line_height),
                                x,
                                y,
                                x_advance,
                                span.level,
                            );
                            if let Some(tracked) = tracked_glyph {
                                placed.start = tracked.logical.start;
                                placed.end = tracked.logical.end;
                            }
                            glyphs.push(placed);
                            if !self.rtl {
                                x += x_advance;
                            }
                            y += y_advance;
                            max_ascent = max_ascent.max(glyph_font_size * glyph.ascent);
                            max_descent = max_descent.max(glyph_font_size * glyph.descent);
                        }
                    }
                }
            };

            if self.rtl {
                for range in new_order.into_iter().rev() {
                    process_range(range);
                }
            } else {
                /* LTR */
                for range in new_order {
                    process_range(range);
                }
            }

            let mut line_height_opt: Option<f32> = None;
            for glyph in glyphs.iter() {
                if let Some(glyph_line_height) = glyph.line_height_opt {
                    line_height_opt = match line_height_opt {
                        Some(line_height) => Some(line_height.max(glyph_line_height)),
                        None => Some(glyph_line_height),
                    };
                }
            }

            layout_lines.push(LayoutLine {
                w: if align != Align::Justified {
                    visual_line.w
                } else if self.rtl {
                    start_x - x
                } else {
                    x
                },
                max_ascent,
                max_descent,
                line_height_opt,
                glyphs,
            });
        }

        // This is used to create a visual line for empty lines (e.g. lines with only a <CR>)
        if layout_lines.is_empty() {
            layout_lines.push(LayoutLine {
                w: 0.0,
                max_ascent: 0.0,
                max_descent: 0.0,
                line_height_opt: self.metrics_opt.map(|x| x.line_height),
                glyphs: Default::default(),
            });
        }

        // Restore the buffer to the scratch set to prevent reallocations.
        scratch.visual_lines = visual_lines;
    }
}
