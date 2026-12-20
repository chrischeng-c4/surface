# HTML Breadcrumbs

Status: planned, not implemented. Composed from the text button state layer,
`label-large` and a chevron. MD3 has no breadcrumbs component (**to
confirm**). Read the [shared design](../material-web.md) and the
[plan](../component-expansion.md) first.

Breadcrumbs show the path to the current page.

## Types and builder

- `breadcrumbs<H: Host>(options: BreadcrumbsOptions<'_, H>) -> Option<Node<H>>`
- Host wrapper: `<surface-breadcrumbs>`, only when the path collapses
- `BreadcrumbAction<H>`: `Link(Href)`, `Command(H::Handler)`. It is not
  `ButtonAction`, because a path item moves to a page and never submits a form

| `BreadcrumbsOptions` | Default | Notes |
| --- | --- | --- |
| `label` | Required | Name of the `<nav>`, from the app |
| `items` | `[]` | `BreadcrumbItem::new(label, action)`, the ancestors in order |
| `current` | Required | Label of the current page |
| `more_label` | Required | Name of the button that shows the hidden items |
| `max_items` | `4` | With more items than this (the current page counts), the middle collapses. At least 3 |
| `density` | `None` | |
| `data_attrs` | `[]` | Validated `data-*` attributes |

Returns `None` for a blank `label`, `current`, `more_label` or item label,
`max_items` below 3, or invalid `data-*` attributes. No ancestors is valid: the
result shows the current page only.

## HTML structure

A collapsed path keeps the first item, the parent and the current page. With
`max_items` 3 and four entries, only one item is hidden; that is accepted.

The open list floats over the page (elevation level 2), also without
JavaScript. It is placed against the `<nav>` and is never wider than it, also
at 390.

```html
<surface-breadcrumbs>
  <nav class="sm-breadcrumbs" aria-label="Breadcrumb">
    <ol class="sm-breadcrumbs__list">
      <li class="sm-breadcrumbs__item"><a class="sm-breadcrumbs__link" href="/">Home</a></li>
      <li class="sm-breadcrumbs__item">
        <!-- chevron, aria-hidden -->
        <details class="sm-breadcrumbs__more">
          <summary class="sm-breadcrumbs__toggle" aria-label="Show more levels"><!-- MoreHoriz --></summary>
          <ol class="sm-breadcrumbs__menu">
            <li><a class="sm-breadcrumbs__link" href="/a">Projects</a></li>
            <li><a class="sm-breadcrumbs__link" href="/a/b">Surface</a></li>
          </ol>
        </details>
      </li>
      <li class="sm-breadcrumbs__item"><!-- chevron --><a class="sm-breadcrumbs__link" href="/a/b/c">Issues</a></li>
      <li class="sm-breadcrumbs__item"><!-- chevron --><span class="sm-breadcrumbs__current" aria-current="page">Issue 523</span></li>
    </ol>
  </nav>
</surface-breadcrumbs>
```

A `Command` item is a `<button type="button">`. Each separator is a hidden
`ChevronRight` icon inside the item after it.

## MD3 tokens

| Part or state | Token |
| --- | --- |
| Link | `label-large`, `on-surface-variant`, corner full, 40 high, 12 at the sides |
| Hover, focus, pressed | State layer of `on-surface-variant` at 8, 10 and 10 %; focus ring 3 px `secondary` |
| Current page | `label-large`, `on-surface`; no state layer |
| Separator | `ChevronRight`, 16, `on-surface-variant` |
| More toggle | As a link, with `MoreHoriz` 24 |
| Menu | `surface-container`, corner extra small, elevation level 2, rows 48 high |

There is no selected and no disabled state.

## Density

| Density | 0 | -1 | -2 | -3 |
| --- | --- | --- | --- | --- |
| Link height | 40 | 36 | 32 | 28 |
| Menu row height | 48 | 44 | 40 | 36 |

On a coarse pointer, and with `data-sm-target="touch"` (`TargetMode::Touch`),
each link and the toggle have a 48 × 48 target, and each menu row is at least
48 high. So that targets do not overlap, the gap between neighboring controls
(the separator is part of it), and the row gap of a wrapped path, is then at
least:

| Density | 0 | -1 | -2 | -3 |
| --- | --- | --- | --- | --- |
| Gap | 8 | 12 | 16 | 20 |

## Keyboard

Tab goes through the links and the toggle. Enter follows a link. Enter or Space
opens the toggle, and Tab goes into the items. With `<surface-breadcrumbs>`,
Escape closes the open list and returns the focus to the toggle, and a press
outside closes it. Escape layer rules of the
[contract](../md3-ux-contract.md) apply.

## Accessibility

`<nav>` with a name, `<ol>`, and `aria-current="page"` on the current page.
`<details>` gives the toggle its expanded state.

## Right-to-left, forced colors, reduced motion

The order mirrors and the chevron points left. Forced colors: links
`LinkText`, buttons `ButtonText`, current `CanvasText`, the menu has a border.
The menu has no motion.

## 390 px

The list wraps to a new line. Each ancestor label is one line with an ellipsis
and at most 160 wide. The current page label wraps and stays complete. The open
list floats inside the width of the `nav`. No sideways scroll.

## JavaScript off

Links work, and `<details>` opens and closes by its summary. Escape and an
outside press do not close it.

## Canvas

See [material.md](../material.md#planned-batch-a-of-523). The canvas has no
`<details>`: the app owns the open state and a command menu shows the hidden
items.

## Tests that the code step needs

- HTML strings: no ancestor, short path, `max_items` and one more; every `None`
  case.
- `scripts/elements-js-probe.mjs`: Escape, focus return, outside press.
- No JavaScript: open the list and follow a hidden link.
- Computed style of each state in light and dark, densities, forced colors,
  right-to-left, long labels at 390 with the list open.
