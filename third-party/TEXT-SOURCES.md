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

The published rustybuzz stays in the dependency tree through
`glyphon-upstream`, which is used for its error types only.
