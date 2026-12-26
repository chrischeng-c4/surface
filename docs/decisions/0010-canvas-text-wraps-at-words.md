# 0010: Canvas text that wraps at words, with a line limit and an ellipsis

Status: Proposed (the owner accepts it with the merge)
Date: 2026-12-25
Issue: #647

A static text node can ask to wrap at word boundaries only, to stop after a
number of lines, and to end what it cuts with an ellipsis. A node that does not
ask
is measured and painted as before.

## Context

- `surface-wgpu` wraps every text with `Wrap::WordOrGlyph`, so a word that is
  wider than its box breaks in the middle. There is no line limit and no
  ellipsis.
- A fixed tab bar 360 wide with icons shows "Appearanc" over "e", and the bar
  grows.
- `TextStyle`, `Style` and `PaintOp` have public fields or exhaustive
  variants that an application can write out. A new field or variant there
  breaks its build.

## Decision

### The option

```rust
Node::text_wrap(TextWrap::words())              // words only, no limit
Node::text_wrap(TextWrap::words().max_lines(2)) // and at most two lines
```

- `TextWrap` is a small `Copy` value in `surface`. It has one setting,
  `max_lines`. Zero means no limit.
- No option is the default. It keeps today's behavior.
- The builder ignores a text input, as `text_alignment` does.
- It does not apply to inline spans (`text_spans`). That needs its own paint
  carrier and no component asks for it yet.
- The node holds the value itself. `Node` and `View` must stay within their
  size budgets; a test checks both.

### Who measures and who paints

- `TextMeasurer::measure_wrapped` is a new method with a default. It returns
  the size and whether text was cut. The default measures as before, limits
  the height to the line limit and reports a cut when the height was limited.
  So a measurer of an application that does not override it sizes the box for
  the limit, and `fit_labels` still sees a label that is too long. Only
  `TextSystem` knows the painted lines.
- The layout calls it for a node that it measures itself. A component that
  measures its own children (a measured group) must call it for a child with
  the option.
- The paint is a new `ExtendedPaintOp::WrappedText`. `ExtendedPaintOp` is
  `#[non_exhaustive]`, so no build breaks. It carries the whole string, the
  alignment and the option. The renderer cuts while it shapes.
- A painter of an application that reads extended ops and has a catch-all arm
  does not know the new op. Material tab labels use it, so such a painter must
  learn it. `docs/consuming.md` says so.
- A width that was cut is reported as the width that was given, so paint does
  not wrap a second time in a narrower box. With no given width it is the
  widest painted line. A child of a row needs a width or
  `shrink_to_fit_width`, or the row gives it the width of the whole text.
- The legacy `DisplayList` has no place for the option, as for alignment. It
  holds the whole string and paints it as before, so a word can break and
  lines can be clipped in a box that was sized for the option.
- The option is part of the layout input and of the key of the cache of lines.
  The cache of shaped text does not know it.

### What a reader gets

The whole text, never the cut one. The accessibility mirrors, the DOM
snapshot and devtools read the text of the node, not the glyphs. A screenshot
shows the cut.

`Layout.textLines` of devtools shapes the whole string again without the
option. For a node with the option, its lines can differ from the painted
ones. This is a known limit.

### The rules

| Case | Rule | Why |
| --- | --- | --- |
| What a word is | A line breaks only where [UAX #14](https://www.unicode.org/reports/tr14/) allows it in the whole paragraph, for example at a space or after a hyphen. A change of writing direction is not a break. | It is the standard the shaper uses. |
| Soft hyphen (U+00AD) | No break there. | A break would split the word, and no hyphen would be drawn. |
| Chinese, Japanese, Korean | A line may break between characters. It does not start with a closing mark such as "。" or end with an opening one such as "「". | UAX #14, with its default rules. Korean words can break too. |
| Thai and other scripts that need a dictionary | A run without spaces counts as one word and is cut. | There is no dictionary. This is a limit. |
| A word wider than the box | It gets a line of its own, is cut and ends in an ellipsis. It does not continue on the next line. Later words do, up to the line limit. | CSS `text-overflow: ellipsis` works line by line ([CSS Overflow 3](https://www.w3.org/TR/css-overflow-3/#text-overflow)). |
| Text left after the last line | The last line takes as much of the rest of its paragraph as fits, then the ellipsis. It can end inside a word. | It reads as one line with `text-overflow: ellipsis`, which board item 12 shows. CSS line clamp ends at a word instead; this hides less. |
| Where a line is cut | Between grapheme clusters only ([UAX #29](https://www.unicode.org/reports/tr29/)), so never inside an emoji or between a letter and its combining mark. | |
| Which ellipsis | "…" after a Chinese, Japanese or Korean character, three periods after any other. | The default font is a Traditional Chinese one. Its "…" is one em wide and at half height, which is right for Chinese and wrong after Latin text. |
| Tab characters | Painted as one space. | A tab stop counts from the start of a line, so a line could grow when it is shaped alone. |
| Blanks at the start | They do not take a line of their own. | |
| Spaces before the cut | Removed. Spaces and line breaks at the end of the text never cause an ellipsis. | Nothing that can be seen is lost. |
| Right-to-left and mixed text | Each line keeps the direction of its paragraph. The ellipsis is at the end edge of the line: the left edge of a right-to-left paragraph. | |
| Explicit line breaks | LF, CR, CR LF, VT, FF, U+0085, U+2028 and U+2029 each start a line, and all lines count. The last allowed line ends in an ellipsis only if something visible follows. | The mandatory breaks of UAX #14. |
| A line that is too wide after the ellipsis is added | More clusters are removed until it fits. | Shapes can change at the cut, for example in Arabic. |
| A box narrower than the ellipsis | The line is the ellipsis alone and the node's clip cuts it. It does not wrap. | CSS clips the first character instead. The ellipsis says that there is text. |
| No font at all | Each hard line is one row, and the line limit applies. | As today. |
| Text fields | Selection and caret do not change. | |

### Cost

A node without the option takes the same path as before: it makes no entry in
the cache of lines.

A cut text is shaped twice for one width: the paragraph without wrapping, to
find the breaks, and the painted lines. Neither can be left out: the first
gives the widths of the whole text, and the second is what is drawn. Layout
asks a tab label for its smallest width, its widest and its real width, so a
tab bar with four cut labels takes 21 shapings on its first frame: 5 for each
label and one for `...`. Paint adds none, and a second unchanged frame takes
none, except for the very long texts below. Such a label takes about four
cache entries, so about 128 labels fill the 512.
The alignment does not choose the lines,
so measure and paint share them, and paint only lays them out again. A cut line
that is still too wide, because shapes change at the cut, is shaped at most
eight more times, nine in all. No step measures the text again for each
character, and paragraphs after the line limit are not shaped.

The lines are kept in a cache of their own. It holds 512 entries and 256 KiB of
text, and drops the least recent entry first. The two newest entries stay even
when they are larger, so the measure and the paint of one very long text are
not shaped again on each frame. In the worst case the cache therefore holds
those two, or 256 KiB of text and the glyphs of its painted lines. A very long
aligned text takes two entries, one for measure and one for paint, so two of
them on one screen shape each other out on every frame. Two unaligned ones both
stay, and three push each other out.

### How the lines are made

cosmic-text 0.12.1 has `Wrap::Word`, but no line limit and no ellipsis. It also
looks for break points in each run of one direction on its own, so a word can
be split at a change of direction.

So `surface-wgpu` makes the lines itself. It shapes the paragraph without
wrapping, takes the width of each cluster, finds the break points with the
`unicode-linebreak` crate that cosmic-text already uses, and shapes the lines
it chose. No function in `third-party/` changes.

### Known limit

With a strong negative letter spacing, paint at the measured width can add a
line that the box clips. It was seen at -6 at 14 px, not at -0.5, 0, 0.1 or 2,
and no component uses it. Example: "General Appearance Keyboard shortcuts
About" with no line limit measures 3 lines and 78 wide at width 81.03, and at
78 it paints 4.

## Tabs

The owner decided on 2026-12-25 that enlarged text keeps today's behavior.
A person who needs large text must not see less than before
([WCAG 1.4.4](https://www.w3.org/TR/WCAG22/#resize-text)).

- At a text scale up to 1: a label has at most two lines, and one line when the
  tab has an icon. It never breaks inside a word, and ends in an ellipsis when
  it does not fit. `TabBarOptions::fit_labels` does not count a cut label as a fit, so
  a fixed bar turns into a scrollable one sooner. It reserves the padding of
  `tab_bar_with_badges`. A primary icon tab of `tab_bar` has 2 dp more padding
  on each side, so there a label within 4 dp of the limit can still be cut
  (issue 649).
- Above 1: a label wraps as before, also inside a word, and the bar grows.
  `fit_labels` answers as before.

## Alternatives

- **A field in `TextStyle` or `Style`.** It would reach paint with less code,
  but it breaks full struct literals.
- **Cut the string before paint.** The display list and every reader of it
  would then hold the cut text.
- **Keep only the height, and clip.** A clipped line is not an ellipsis, and
  a word would still break.
- **Drop whole words before "…".** Shorter, but it hides more: "New…" where
  "New mess…" fits.
