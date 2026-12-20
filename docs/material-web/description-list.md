# HTML Description list

Status: planned, not implemented. Composed from MD3 list spacing, type roles
and the divider (**to confirm** that MD3 has no such component). Read the
[shared design](../material-web.md) and the [plan](../component-expansion.md)
first.

A description list shows names with their values, for example the details of a
resource.

## Types and builder

- `description_list<H: Host>(options: DescriptionListOptions<'_, H>) -> Option<Node<H>>`
- No custom element; a plain `div` host.
- `DescriptionLayout`: `Stacked` (default, term above value), `Inline` (term
  beside value)
- `DescriptionColumns`: `One` (default), `Two`, `Three`

| `DescriptionListOptions` | Default | Notes |
| --- | --- | --- |
| `items` | `[]` | `DescriptionItem::new(term, value: H::Slot)`; `.value(slot)` adds more values. Not empty |
| `layout` | `Stacked` | |
| `columns` | `One` | |
| `dividers` | `false` | A line between grid rows |
| `density` | `None` | |
| `data_attrs` | `[]` | Validated `data-*` attributes |

Returns `None` for no items, a blank term, or invalid `data-*` attributes.

## HTML structure

```html
<div class="sm-description-list-host">
  <dl class="sm-description-list sm-description-list--stacked sm-description-list--columns-2">
    <div class="sm-description-list__item">
      <dt class="sm-description-list__term">Region</dt>
      <dd class="sm-description-list__value">Taiwan</dd>
    </div>
  </dl>
</div>
```

The host is a size container (`container-type: inline-size`), so that the list
can change with its own width.

## MD3 tokens

| Part or state | Token |
| --- | --- |
| Container | No fill; it takes the surface behind it |
| Item | Padding 8 above and below, 16 at the sides |
| Term | `label-medium`, `on-surface-variant` |
| Value | `body-large`, `on-surface` |
| Gap, term to value | Stacked: 4. Inline: 16 |
| Inline term width | One third of the item |
| Divider | 1 px `outline-variant`, between grid rows, not after the last one, across all columns |

The list is passive. A link or button in a value keeps its own states.

## Density

| Density | 0 | -1 | -2 | -3 |
| --- | --- | --- | --- | --- |
| Item block padding | 8 | 6 | 4 | 4 |

Density -2 and -3 are equal on purpose: 4 is the smallest padding.

## Keyboard

Only controls inside values take focus.

## Accessibility

Native `<dl>`, `<dt>` and `<dd>`. A heading for the list is the app's.

## Right-to-left, forced colors, reduced motion

Columns and the inline term mirror. Forced colors use `CanvasText`, also for
dividers. There is no motion.

## 390 px

Two and three columns become one below 600 px of the list's own width.
`Inline` becomes `Stacked` below 360 px. Both are container queries, which the
content security policy allows. Long values wrap, also a long ID with
no space.

## JavaScript off

The same.

## Canvas

See [material.md](../material.md#planned-batch-a-of-523). The canvas has no
term and definition roles; it uses list roles.

## Tests that the code step needs

- HTML strings for both layouts, the column counts, several values; every
  `None` case.
- Computed style in light and dark, densities, dividers, forced colors,
  right-to-left.
- Column and layout change at narrow width; a 200 character ID causes no
  sideways scroll at 390.
