# HTML Pagination

Status: planned, not implemented. Composed from [icon
buttons](actions-extended.md), a native select and `body-small`. MD3 has no
pagination component (**to confirm**). Read the
[shared design](../material-web.md) and the [plan](../component-expansion.md)
first.

Pagination moves between the pages of a long result. The app owns the page
number and the data. Put it below the list or table that it controls; the
[table](table.md) has no footer of its own.

## Types and builder

- `pagination<H: Host>(options: PaginationOptions<'_, H>) -> Option<Node<H>>`
- No custom element.

| `PaginationOptions` | Default | Notes |
| --- | --- | --- |
| `id` | Required | Valid ID. Control IDs derive from it |
| `label` | Required | Name of the `<nav>` |
| `range` | Required | Text from the app, for example "1–25 of 142" or "0 of 0" |
| `previous_label`, `next_label` | Required | Names of the two buttons |
| `previous`, `next` | `None` | `ButtonAction<H>`: link, submit or handler. `None` disables the button |
| `page_size` | `None` | `PageSize<H>` |
| `density` | `None` | |
| `data_attrs` | `[]` | Validated `data-*` attributes |

For an empty result and for one page, the app passes no actions. On the first
page it passes no `previous`, on the last page no `next`. Surface does no page
arithmetic and writes no language of its own.

| `PageSize` | Default | Notes |
| --- | --- | --- |
| `label` | Required | Visible label of the select |
| `name` | Required | Field name, for example `per_page` |
| `sizes` | Required | Numbers above 0, no repeat |
| `selected` | Required | One of `sizes` |
| `change` | Required | `PageSizeChange::Submit { action: Href, submit_label, keep }` or `PageSizeChange::Handler(H::Handler)` |

`Submit` writes a GET form with a visible submit button, so it works without
JavaScript. A GET form replaces the query of `action`; `keep` holds the
`(name, value)` pairs that must stay, as hidden fields.

Returns `None` for an invalid `id`, any blank text, invalid sizes or
`selected`, or invalid `data-*` attributes.

## HTML structure

```html
<nav id="orders-pages" class="sm-pagination" aria-label="Order pages">
  <form class="sm-pagination__size" method="get" action="/orders">
    <label for="orders-pages-size">Rows per page</label>
    <select id="orders-pages-size" name="per_page">
      <option value="25" selected>25</option>
      <option value="50">50</option>
    </select>
    <button type="submit" class="sm-button sm-button--text">Apply</button>
  </form>
  <span class="sm-pagination__range">1–25 of 142</span>
  <span class="sm-pagination__controls">
    <button id="orders-pages-previous" type="button" class="sm-icon-button" aria-label="Previous page" disabled>...</button>
    <a id="orders-pages-next" class="sm-icon-button" href="/orders?page=2" aria-label="Next page">...</a>
  </span>
</nav>
```

The buttons use the markup and classes of the icon button builder. A disabled
control is always a `<button disabled>`, never a link.

## MD3 tokens

| Part or state | Token |
| --- | --- |
| Container | No fill; 8 padding at the sides |
| Labels and range | `body-small`, `on-surface-variant` |
| Select | `body-small`, `on-surface`, 1 px `outline`, corner extra small; state layers 8, 10, 10 % |
| Previous, next | Standard icon button, `ChevronLeft` and `ChevronRight`, with its state layers |
| Disabled | `on-surface` at 38 % |
| Focus | Ring 3 px `secondary` |

There is no selected state.

## Density

| Density | 0 | -1 | -2 | -3 |
| --- | --- | --- | --- | --- |
| Minimum row height | 56 | 52 | 48 | 44 |
| Buttons and select | 40 | 36 | 32 | 28 |

On a coarse pointer each control has a 48 × 48 target.

## Keyboard

Native order: select, submit, previous, next.

## Accessibility

`<nav>` with a name; the select has a `<label>`; each icon button has a name.
The range is normal text. An island that changes the page without a reload
announces the new range in its own status.

## Right-to-left, forced colors, reduced motion

The row mirrors and the chevrons point the other way. Forced colors use system
colors, disabled `GrayText`. There is no motion of its own.

## 390 px

The row wraps: page size first, then the range with the two buttons at the end.
No sideways scroll.

## JavaScript off

Links and the form work. A handler action does nothing, so server pages use
links or submit buttons.

## Canvas

See [material.md](../material.md#planned-batch-a-of-523). The canvas takes
messages, and the app passes its own select as a `View`.

## Tests that the code step needs

- HTML strings: empty, one page, first, middle, last; link, submit and handler
  actions; page size with `keep`; every `None` case.
- No JavaScript: follow next and change the page size.
- Computed style of each state in light and dark, densities, forced colors,
  right-to-left, 390, 48 dp targets.
