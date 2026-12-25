# 0010: Canvas text that wraps at words, with a line limit and an ellipsis

Status: Proposed (the owner accepts it with the merge)
Date: 2026-12-25
Issue: #647

A static text node can ask to wrap at word boundaries only, to stop after a
number of lines, and to end what it cuts with "…". A node that does not ask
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
  the height to the line limit and reports no cut. `TextSystem` overrides it.
  A measurer of an application that does not override it sizes the box for
  the limit but cannot report a cut.
- The layout calls it only for a node with the option.
- The paint is a new `ExtendedPaintOp::WrappedText`. `ExtendedPaintOp` is
  `#[non_exhaustive]`, so no caller breaks. It carries the whole string, the
  alignment and the option. The renderer cuts while it shapes.
- A width that was cut is reported as the width that was given, so paint does
  not wrap a second time in a narrower box.
- The legacy `DisplayList` has no place for the option. It holds the whole
  string, as it does for alignment.
- The option is part of the key of the shaped text cache.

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
| What a word is | A line breaks only where [UAX #14](https://www.unicode.org/reports/tr14/) allows it, for example at a space or after a hyphen. | It is the standard the shaper already uses. |
| Chinese, Japanese, Korean | A line may break between characters. It does not start with a closing mark such as "。" or end with an opening one such as "「". | UAX #14, with its default rules. |
| Thai and other scripts that need a dictionary | A run without spaces counts as one word and is cut. | There is no dictionary. This is a limit. |
| A word wider than the box | It gets a line of its own, is cut and ends in "…". It does not continue on the next line. Later words do, up to the line limit. | CSS `text-overflow: ellipsis` works line by line ([CSS Overflow 3](https://www.w3.org/TR/css-overflow-3/#text-overflow)). |
| Text left after the last line | The last line takes as much of the rest of its paragraph as fits, then "…". | It reads as one line with `text-overflow: ellipsis`, which board item 12 shows. |
| Where a line is cut | Between grapheme clusters only ([UAX #29](https://www.unicode.org/reports/tr29/)), so never inside an emoji or between a letter and its combining mark. | |
| Spaces before the cut | Removed. Spaces at the end of the text never cause "…". | Nothing that can be seen is lost. |
| Right-to-left and mixed text | "…" follows the last kept character in reading order and takes the direction of the paragraph, so it is at the end of the reading direction. | |
| Explicit line breaks | Each one starts a line, and all lines count. The last allowed line ends in "…" only if something visible follows. | |
| A box narrower than "…" | The line is "…" alone and the node's clip cuts it. It does not wrap. | |
| The font has no "…" | The shaper takes it from another font. If no font has it, "..." is used. | |
| No font at all | Each hard line is one row, and the line limit applies. | As today. |
| Text fields | Selection and caret do not change. | |

### Cost

- Text without the option is shaped once, as today, and its cache entries
  stay apart from wrapped ones.
- Text with the option is laid out once. A line that must be cut is shaped
  one more time. No step measures the text again for each character.

### The shaper

cosmic-text 0.12.1 has `Wrap::Word`, which gives a word that is too wide a
line of its own and lets it overflow. It has no line limit and no ellipsis.
`surface-wgpu` adds both after the layout: it finds the lines to cut and
replaces them. If the local copy needs a new method for that, it is an
addition only and is listed in `third-party/TEXT-SOURCES.md`.

## Tabs

- A label has at most two lines, and one line when the tab has an icon.
- It never breaks inside a word.
- `TabBar::fit_labels` does not count a cut label as a fit.
- A fixed bar 360 wide cuts long labels sooner than a scrollable one. An
  application that must show whole labels uses the scrollable layout.

## Alternatives

- **A field in `TextStyle` or `Style`.** It would reach paint with less code,
  but it breaks full struct literals.
- **Cut the string before paint.** The display list and every reader of it
  would then hold the cut text.
- **Keep only the height, and clip.** A clipped line is not an ellipsis, and
  a word would still break.
- **Drop whole words before "…".** Shorter, but it hides more: "New…" where
  "New mess…" fits.
