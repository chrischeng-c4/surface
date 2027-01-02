# Local text dependencies

Surface uses local copies of the following crates. Direct workspace paths
let Surface share one text buffer between layout, editing and Glyphon.
The cosmic-text manifest points its rustybuzz dependency to the adjacent copy.

| Crate | Version | Upstream commit | crates.io archive SHA-256 | License |
| --- | --- | --- | --- | --- |
| cosmic-text | 0.12.1 | `58c2ccd1fb3daf0abc792f9dd52b5766b7125ccd` | `59fd57d82eb4bfe7ffa9b1cec0c05e2fd378155b47f255a67983cb4afe0e80c2` | MIT OR Apache-2.0 |
| rustybuzz | 0.14.1 | `65f4edc294c722d21b87293b9ddf08be8656c1bb` | `cfb9cf8877777222e4a3bc7eb247e398b56baba500c38c1c46842431adc8b55c` | MIT |
| glyphon | 0.8.0 | `651f2543a14b37335f3e47ea6d7736702de564d4` | `bc83cc30ed66a0a9e77b7974c91360a13cad5e7ab65aa51e299c383749a018ab` | MIT OR Apache-2.0 OR Zlib |

Only the crate sources, manifests, readmes and license files are copied. The
Glyphon manifest points its cosmic-text dependency to the adjacent copy.
Both manifests omit targets for excluded upstream samples and benchmarks.
The local Glyphon source has formatting changes. It re-exports the two
registry Glyphon 0.8.0 error types so public Surface error payloads keep their
original Rust type identities.

The local Glyphon also adds `TextRenderer::prepare_with_upload`,
`TextRenderer::buffers_created` and the trait `Upload`. The caller writes the
vertex data and the new glyphs, because `Queue::write_buffer` and
`Queue::write_texture` create a staging buffer on every call. `prepare` still
writes with the queue. A vertex buffer that grows is now created empty and then
written. An atlas that grows is copied to the larger texture on the GPU. The
upstream code rasterizes and uploads each glyph again.

Behind the opt-in `frame-profile` feature (off by default, native targets
only, issue 663), the local Glyphon adds `GlyphProfile`,
`TextRenderer::take_glyph_profile`, and `TextRenderer::set_detail_glyph_timing`
to measure atlas lookup, CPU glyph rasterization, atlas allocation/upload, and
vertex building/upload without changing behavior or adding cost when the
feature is off or on `wasm32`.

The local cosmic-text
patch adds paragraph-wide tracking in logical pixels. It measures spacing
while choosing line breaks and uses the same glyph placement for paint, caret,
selection and hit testing. It keeps grapheme groups together, preserves
cursive joins, and omits gaps at line edges. The zero-spacing path keeps the
original fitting and shaping rules.

For cursive scripts, whole-word spacing suppression follows [CSS Text 3
section 7.2.1](https://www.w3.org/TR/css-text-3/#cursive-script). The
[Unicode ArabicShaping data](https://www.unicode.org/Public/UCD/latest/ucd/ArabicShaping.txt)
lists positional joining scripts, including Phags-pa and Chorasmian.
Negative tracking is limited per paragraph to the negative of the smallest
positive glyph advance. This is a renderer limit; the requested style value
is unchanged.

The local rustybuzz patch is in `src/hb/buffer.rs`. `reverse_groups` reverses
the last group and the whole buffer once, after its loop. The published
version did this on each turn of the loop, which gave a wrong glyph order.

`initial_reordering_consonant_syllable` in `src/hb/ot_shape_complex_indic.rs`
keeps the sort index of a glyph in one byte, as HarfBuzz does. In a syllable
longer than 127 the value is not read.

The local rustybuzz also has these changes, so that text of any length can be
shaped. Shorter text is shaped as before.

- The ligature serial (`src/hb/buffer.rs`) goes round and skips zero, as in
  HarfBuzz.
- The two walks along attachment chains (`src/hb/ot_layout_gpos_table.rs`) use
  a list and not recursion, with the same result.
- A glyph that is more than 32,767 glyphs from the one it would be attached to
  is not attached, in GPOS and in `kerx`
  (`src/hb/aat_layout_kerx_table.rs`).
- `src/hb/test_hooks.rs` and the step counter are only in a build with the
  `test-hooks` feature, which the tests of Surface turn on.

The local rustybuzz and cosmic-text also do less work for long text, with the
same layout:

- A merge of clusters walks out from an end of its range only when the cluster
  there changes, as in HarfBuzz.
- The Thai shaper for a face without a Thai `GSUB` sets no flags over glyphs
  that are all one cluster.
- The two simple kerning loops do not search again from each glyph that a
  search passed over.
- Positioning keeps the base of the last mark, and adds up the advances under
  attached marks once.
- `unsafe_to_concat_from_outbuffer` sets flags only when they are asked for, as
  in HarfBuzz.
- cosmic-text resets the levels of one paragraph at a time, finds U+FE0F by
  position and replaces long lists of missing clusters with a set
  (`replace_missing`). Short lists are replaced as before.
- The step counter in `src/work.rs` of cosmic-text and `test_hooks` in its
  `src/lib.rs` are only in a build with the `test-hooks` feature.

Three more places of rustybuzz follow HarfBuzz: the `morx` non-contextual loop
(`src/hb/aat_layout_morx_table.rs`) stays within the glyphs in use, the
component counts of a ligature (`src/hb/ot_layout_gsubgpos.rs`) go round, and
Arabic stretching (`src/hb/ot_shape_complex_arabic.rs`) stops when there is no
room.

The local cosmic-text copy also never ends a cluster before its start, and
reads cluster text with `get` so that a bad range cannot stop the process.

`merge_clusters_impl` in the same file extends the start of a range while
`idx < start`, as HarfBuzz does. The published version compared `end`, so the
start was never extended.

A cosmic-text line that holds paragraph separators takes the direction of its
first paragraph, and a line wholly at the highest bidi level is not reordered.

The local cosmic-text also adds `Buffer::discard_shaping` and
`Buffer::heap_bytes`. The first drops all that `Buffer::layout_runs` does not
read: the shaping scratch, the attributes, the shaped words and the spare
capacity. Such a buffer can be drawn and hit tested, and must not be shaped or
laid out again. The second counts the bytes it still holds. `surface-wgpu`
uses both for the shaped rows of a character grid.

In a face with a `GPOS` table, the combining diacritical marks above and below
a letter or a spacing accent, when one of them would be drawn past it, are
placed by the fallback positioning
(`position_marks_past_base` in `src/hb/ot_shape_fallback.rs`, called from
`src/hb/ot_shape.rs`). HarfBuzz does not do this: it places marks by itself
only for a face without `GPOS`. Noto Sans CJK TC has a `GPOS` table and no
positions for its combining marks. This is from left to right, and for a
shaper that may place marks by itself, which leaves out Thai, the Indic
scripts and Hangul.

The local cosmic-text also skips fallback faces whose character map has none of
the missing characters when every character in the missing clusters is a CJK
character that HarfBuzz cannot synthesize from decomposed parts or spaces (Han
unified ideographs, unvoiced Kana, and in left-to-right runs fullwidth forms and
non-combining CJK punctuation; CJK compatibility ideographs, voiced Kana,
combining marks, variation selectors, Hangul syllables, ideographic space, and
fullwidth forms and CJK punctuation in right-to-left runs are left to full
fallback). `test_hooks::take_shaped_faces` exposes the shaped-face counter
under the `test-hooks` feature.

The local cosmic-text also stores `BufferLine`'s cached shaping as
`Option<Arc<ShapeLine>>` (updating `BufferLine::shape_opt` to return
`&Option<Arc<ShapeLine>>` and `BufferLine::heap_bytes` to include the
`Arc<ShapeLine>` allocation) and adds `BufferLine::new_shaped`,
`BufferLine::new_laid_out`, `BufferLine::into_text`,
`Buffer::from_laid_out_lines`,
`Buffer::set_rich_text_unshaped`, `ShapeLine::shrink_to_fit`,
`ShapeLine::heap_bytes`, `ShapeLine::measure_unbounded`,
`ShapeLine::measure_wrapped_lines`,
`ShapeLine::measure_unbounded_and_wrapped`, and makes
`ShapeLine::layout_tracked_text` public (issue 685). `ShapeLine::new_in_buffer`
reserves 1 span instead of `byte_len + 1` (preventing hundreds of KiB of empty
span capacity per long line), `shape_fallback` uses `reserve_exact` on the
first run of a word (preventing 4x over-allocation on single-character CJK
words), and `layout_to_buffer_with_tracking` pre-sizes `layout_lines` and each
visual line's `glyphs` vector from `visual_line.ranges`. This lets `TextSystem`
share immutable shaped lines across widths and alignments without cloning glyph
arrays, measure sizes directly without allocating `LayoutGlyph`s or building a
`Buffer` (and compute letter-spaced unbounded and wrapped measurements in one
tracking pass), shape rich spans without an unused layout pass, and construct
post-layout `Buffer`s for painting without retaining shaping spans or scratch
memory.

The published rustybuzz stays in the dependency tree through
`glyphon-upstream`, which is used for its error types only.
