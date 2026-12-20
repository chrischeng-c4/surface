# HTML Tag

Status: planned, not implemented. Composed from the MD3 badge and chip. The
values of the neutral tag are those of the trailing tag of a list row
([issue 390](https://github.com/chrischeng-c4/surface/issues/390)), which the
canvas has today. Read the [shared design](../material-web.md) and the
[plan](../component-expansion.md) first.

A tag is a short passive label about a thing, for example "Draft". It has no
action. Use a [chip](feedback.md) for an action or a choice, and a badge for a
count on another control.

## Types and builder

- `tag<H: Host>(options: TagOptions<'_>) -> Option<Node<H>>`
- No custom element.
- `TagTone`: `Neutral` (default), `Tertiary` (something that waits, for example
  "Invited"), `Error`

| `TagOptions` | Default | Notes |
| --- | --- | --- |
| `label` | Required | Non-blank. The words carry the meaning |
| `tone` | `Neutral` | |
| `icon` | `None` | Decorative `IconSource` before the label |
| `data_attrs` | `[]` | Validated `data-*` attributes |

Returns `None` for a blank `label` or invalid `data-*` attributes.

There is no success or warning tone: MD3 has no such color role (**to
confirm**; the token files of this repository have none). There is no primary
tone: in the light scheme it looks almost the same as the neutral one, and it
has no use.

The owner confirmed the boards on 2026-12-20 and decided: no success or warning
tone in this version.

## HTML structure

```html
<span class="sm-tag sm-tag--error">
  <svg class="sm-tag__icon" aria-hidden="true" focusable="false">...</svg>
  <span class="sm-tag__label">Failed</span>
</span>
```

## MD3 tokens

| Part or state | Fill | Text and icon |
| --- | --- | --- |
| `Neutral` | `secondary-container` | `on-secondary-container` |
| `Tertiary` | `tertiary-container` | `on-tertiary-container` |
| `Error` | `error-container` | `on-error-container` |
| `Neutral` in a selected list row | `surface` | `on-surface` |
| `Tertiary`, `Error` in a selected list row | No change | No change |
| Every tone in a disabled list row | `on-surface` at 12 % | `on-surface` |

A disabled HTML list row already has opacity 0.38 as a whole, so the text ends
at 38 %, as on the canvas. The fill ends lighter than on the canvas.

Type `label-small`. Corner extra small (4). Padding 8 at the sides, 2 above and
below, 20 high at the default text size. Icon 16, gap 4. No state layer, ripple
or elevation.

## Shared values

The padding and the other tag values of the canvas are private constants in
`surface-material` today. The code step moves them into
`surface-material-tokens`. `ListTrailing::Tag` and both tag builders read them
from there.

## Density

None. A tag is 20 high at every density, as the list tag is.

## Keyboard

None. A tag takes no focus.

## Accessibility

Plain text in its place. The tone is not announced, so the label must say what
the tone means. The icon is hidden.

## Right-to-left, forced colors, reduced motion

The icon is at the logical start. Forced colors use `Canvas` and `CanvasText`
with a 1 px outline; in a disabled row the text and outline are `GrayText`.
There is no motion.

## 390 px

One line. It is at most as wide as its parent and ends with an ellipsis.

## JavaScript off

The same.

## Canvas

See [material.md](../material.md#planned-batch-a-of-523).

## Tests that the code step needs

- HTML strings for each tone, with and without an icon; every `None` case.
- Computed style: each tone in light and dark, the selected and disabled row,
  forced colors, ellipsis at 390, right-to-left.
- Contrast of each tone is at least 4.5:1. For the `Tertiary` and `Error` tones
  this is checked for their text, and their fill can be told apart from the fill
  of a selected row.
- A parity test in the canvas crate (`surface-material`): `Theme::tag` in the
  neutral tone and `ListTrailing::Tag` use the token values.
