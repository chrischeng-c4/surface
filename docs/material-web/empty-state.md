# HTML Empty state

Status: planned, not implemented. A composition of a Material Symbol, type
roles and [common buttons](button.md). MD3 has no component for it
(**to confirm**). The layout is a design of Surface. Read the
[shared design](../material-web.md) and the [plan](../component-expansion.md)
first.

An empty state says that a place has no content, and what the user can do.

## Types and builder

- `empty_state<H: Host>(options: EmptyStateOptions<'_, H>) -> Option<Node<H>>`
- No custom element.

| `EmptyStateOptions` | Default | Notes |
| --- | --- | --- |
| `headline` | Required | Non-blank |
| `heading_level` | `None` | `None` writes `<p>`. `1` to `6` writes `<h1>` to `<h6>`. The app knows the outline of its page |
| `body` | `None` | Supporting text |
| `icon` | `None` | `IconSource`, decorative |
| `actions` | `[]` | `H::Slot`, at most two slots, meant for buttons. The app chooses their appearance |
| `data_attrs` | `[]` | Validated `data-*` attributes |

Returns `None` for a blank `headline`, a blank `body`, a `heading_level`
outside 1 to 6, more than two action slots, or invalid `data-*` attributes.

## HTML structure

```html
<div class="sm-empty-state">
  <svg class="sm-empty-state__icon" aria-hidden="true" focusable="false">...</svg>
  <p class="sm-empty-state__headline">No orders yet</p>
  <p class="sm-empty-state__body">Orders show here after the first sale.</p>
  <div class="sm-empty-state__actions"><!-- slots --></div>
</div>
```

It fits the `empty_state` slot of the [table](table.md).

## MD3 tokens

| Part or state | Token |
| --- | --- |
| Container | No fill of its own; it takes the surface behind it |
| Icon | 48, `on-surface-variant` |
| Headline | `title-large`, `on-surface`, at every heading level |
| Body | `body-medium`, `on-surface-variant` |
| Actions | The tokens of the buttons, with their state layers |

## Density

| Density | 0 | -1 | -2 | -3 |
| --- | --- | --- | --- | --- |
| Block padding | 24 | 20 | 16 | 12 |
| Gap between parts | 16 | 14 | 12 | 10 |

The inline padding is 16 and the icon stays 48. The buttons follow their own
density rules and 48 dp targets.

## Keyboard

Only the actions take focus, in their order.

## Accessibility

The icon is hidden. The text is normal content, with no live role: an app that
empties a list after a user action announces that in its own status.

## Right-to-left, forced colors, reduced motion

The column is centered, so only the order of the actions mirrors. Forced colors
use `CanvasText` for text and icon. There is no motion.

## 390 px

The text is at most 360 wide and wraps. The actions wrap to a second row.

## JavaScript off

The same. A button that only has a handler does nothing without JavaScript, as
in [Button](button.md), so use links or submit buttons on server pages.

## Canvas

See [material.md](../material.md#planned-batch-a-of-523). The canvas takes
`View` values for the actions.

## Tests that the code step needs

- HTML strings with and without each part and for each heading level; every
  `None` case.
- Computed style in light and dark, the four densities, forced colors.
- Inside a table: the cell shows the component and the page has no sideways
  scroll at 390.
- Accessibility tree: heading only with a `heading_level`.
