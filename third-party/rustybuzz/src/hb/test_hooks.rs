//! Parts of the shaper that the tests of Surface call with made-up input.

use super::buffer::{hb_buffer_t, GlyphPosition};
use super::buffer::{hb_glyph_info_t, GlyphPropsFlags};
use super::ot_layout::TableIndex;
use super::ot_layout_gpos_table::{
    attach_chain, attach_type, reverse_cursive_minor_offset, search_base, GPOS,
};
use super::ot_layout_gsubgpos::OT::hb_ot_apply_context_t;
use crate::Direction;
use crate::Face;
use alloc::vec::Vec;

/// Ask for `count` ligature serials of one buffer and return the last one.
pub fn ligature_serials(count: usize) -> u8 {
    let mut buffer = hb_buffer_t::new();
    (0..count).fold(0, |_, _| buffer.next_serial())
}

/// The chain of a glyph at `from` that is attached to the one at `to`.
pub fn chain(from: usize, to: usize) -> Option<i16> {
    attach_chain(from, to)
}

fn cursive(chains: &[i16], y_offsets: &[i32]) -> Vec<GlyphPosition> {
    chains
        .iter()
        .zip(y_offsets)
        .map(|(&chain, &y)| {
            let mut pos = GlyphPosition::default();
            pos.y_offset = y;
            pos.set_attach_chain(chain);
            pos.set_attach_type(attach_type::CURSIVE);
            pos
        })
        .collect()
}

/// Add up the offsets along the chains of cursively attached glyphs.
pub fn finish_offsets(face: &Face, chains: &[i16], y_offsets: &[i32]) -> Vec<i32> {
    let mut buffer = hb_buffer_t::new();
    buffer.pos = cursive(chains, y_offsets);
    buffer.len = chains.len();
    buffer.direction = Direction::LeftToRight;
    buffer.scratch_flags = super::buffer::HB_BUFFER_SCRATCH_FLAG_HAS_GPOS_ATTACHMENT;
    GPOS::position_finish_offsets(face, &mut buffer);
    buffer.pos.iter().map(|pos| pos.y_offset).collect()
}

/// Turn the chain that starts at `from` around, as a new parent does. Returns
/// the chains and the offsets.
pub fn reverse_chain(
    chains: &[i16],
    y_offsets: &[i32],
    from: usize,
    new_parent: usize,
) -> (Vec<i16>, Vec<i32>) {
    let mut pos = cursive(chains, y_offsets);
    reverse_cursive_minor_offset(&mut pos, from, Direction::LeftToRight, new_parent);
    (
        pos.iter().map(|p| p.attach_chain()).collect(),
        pos.iter().map(|p| p.y_offset).collect(),
    )
}

/// Put `marks` marks on one base and finish their offsets. Returns the offset
/// of the last mark and the steps that it took.
pub fn finish_marks(face: &Face, marks: usize, forward: bool) -> ((i32, i32), usize) {
    let mut buffer = hb_buffer_t::new();
    buffer.pos = (0..=marks)
        .map(|at| {
            let mut pos = GlyphPosition::default();
            pos.x_advance = 1 + (at % 3) as i32;
            pos.y_advance = (at % 2) as i32;
            if at > 0 {
                pos.x_offset = 7;
                pos.set_attach_chain(chain(at, 0).unwrap_or_default());
                pos.set_attach_type(attach_type::MARK);
            }
            pos
        })
        .collect();
    buffer.len = marks + 1;
    buffer.direction = if forward {
        Direction::LeftToRight
    } else {
        Direction::RightToLeft
    };
    buffer.scratch_flags = super::buffer::HB_BUFFER_SCRATCH_FLAG_HAS_GPOS_ATTACHMENT;
    GPOS::position_finish_offsets(face, &mut buffer);
    let last = buffer.pos[marks];
    ((last.x_offset, last.y_offset), buffer.work)
}

/// The steps over the glyphs that were counted while `glyphs` was shaped.
pub fn work(glyphs: &crate::GlyphBuffer) -> usize {
    glyphs.0.work
}

/// Merge the two last of the glyphs put out, once for each of `count` glyphs
/// of one cluster. Returns the steps that it took.
pub fn merge_out(count: usize) -> usize {
    let mut buffer = hb_buffer_t::new();
    buffer.info = (0..count).map(|_| Default::default()).collect();
    buffer.pos = (0..count).map(|_| Default::default()).collect();
    buffer.len = count;
    buffer.clear_output();
    for _ in 0..count {
        buffer.next_glyph();
        if buffer.out_len >= 2 {
            buffer.merge_out_clusters(buffer.out_len - 2, buffer.out_len);
        }
    }
    buffer.work
}

/// A base and then marks, one glyph for each syllable number. Searches the
/// base of each mark in turn, in a lookup that keeps to one syllable.
pub fn bases_in_syllables(face: &Face, syllables: &[u8]) -> Vec<Option<usize>> {
    let mut buffer = hb_buffer_t::new();
    buffer.info = syllables
        .iter()
        .enumerate()
        .map(|(at, &syllable)| {
            let mut info = hb_glyph_info_t {
                mask: 1,
                ..Default::default()
            };
            info.set_glyph_props(if at == 0 {
                GlyphPropsFlags::BASE_GLYPH.bits()
            } else {
                GlyphPropsFlags::MARK.bits()
            });
            info.set_syllable(syllable);
            info
        })
        .collect();
    buffer.len = syllables.len();
    let mut ctx = hb_ot_apply_context_t::new(TableIndex::GPOS, face, &mut buffer);
    ctx.per_syllable = true;
    (1..syllables.len())
        .map(|at| {
            ctx.buffer.idx = at;
            search_base(&mut ctx, true).0.ok()
        })
        .collect()
}

/// Merge two glyphs of one cluster, once for each of `count` glyphs of that
/// cluster. Returns the steps that it took.
pub fn merge_in(count: usize) -> usize {
    let mut buffer = hb_buffer_t::new();
    buffer.info = (0..count).map(|_| Default::default()).collect();
    buffer.pos = (0..count).map(|_| Default::default()).collect();
    buffer.len = count;
    for at in 1..count {
        buffer.merge_clusters(at - 1, at + 1);
    }
    buffer.work
}

/// As `bases_in_syllables`, but the last mark is searched for by a run of the
/// lookup that does not keep to one syllable.
pub fn base_after_syllables(face: &Face, syllables: &[u8]) -> Option<usize> {
    let mut buffer = hb_buffer_t::new();
    buffer.info = syllables
        .iter()
        .enumerate()
        .map(|(at, &syllable)| {
            let mut info = hb_glyph_info_t {
                mask: 1,
                ..Default::default()
            };
            info.set_glyph_props(if at == 0 {
                GlyphPropsFlags::BASE_GLYPH.bits()
            } else {
                GlyphPropsFlags::MARK.bits()
            });
            info.set_syllable(syllable);
            info
        })
        .collect();
    buffer.len = syllables.len();
    let mut ctx = hb_ot_apply_context_t::new(TableIndex::GPOS, face, &mut buffer);
    ctx.per_syllable = true;
    for at in 1..syllables.len() - 1 {
        ctx.buffer.idx = at;
        let _ = search_base(&mut ctx, true);
    }
    ctx.per_syllable = false;
    ctx.buffer.idx = syllables.len() - 1;
    search_base(&mut ctx, true).0.ok()
}

/// The letter and the marks, each with its combining class, that the shaper
/// takes `c` apart into. None when `c` is not a letter with marks.
pub fn letter_and_marks(c: char) -> Option<(char, Vec<(char, u8)>)> {
    let (first, second) = super::unicode::decompose(c)?;
    let (letter, mut marks) = letter_and_marks(first).unwrap_or((first, Vec::new()));
    // Some marks are taken apart into two marks.
    if unicode_ccc::get_canonical_combining_class(letter) as u8 != 0 {
        return None;
    }
    if second != '\0' {
        let class = unicode_ccc::get_canonical_combining_class(second) as u8;
        if class == 0 {
            return None;
        }
        marks.push((second, class));
    }
    (!marks.is_empty()).then_some((letter, marks))
}

/// Whether the step that places marks past their letter may move a mark of
/// the combining class `class`.
pub fn places_class(class: u8) -> bool {
    super::ot_shape_fallback::is_placed_class(class)
}
