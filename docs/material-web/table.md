# HTML Table

Status: implemented. Read the [shared design](../material-web.md) and
[Web Components](web-components.md) first.

A data table renders structured tabular data in a keyboard-scrollable region
with optional row selection, sort annotations, density presets, and empty
states. Source: [`table.rs`](../../crates/surface-material-html/src/table.rs).

## Types and builder

- Builder: `table<H: Host>(options: TableOptions<'_, H>) -> Option<Node<H>>`
- Host wrapper: `<surface-table class="sm-table-host">`
- `TableDensity`: `Comfortable` (default, `.sm-table--comfortable`), `Dense` (`.sm-table--dense`)
- `TableAlign`: `Start` (default, `.sm-table__cell--start`), `Center` (`.sm-table__cell--center`), `End` (`.sm-table__cell--end`)
- `TableSort`: `None` (`"none"`), `Ascending` (`"ascending"`), `Descending` (`"descending"`)

### `TableColumn<'a, H>`

| Option | Default | Notes |
| --- | --- | --- |
| `id` | Required | Valid ID; header cell gets `id="{table.id}-col-{col.id}"` |
| `label` | Required | Non-blank column label |
| `align` | `Start` | Applied to both `<th>` and matching `<td>` cells |
| `sort` | `None` | Sets `aria-sort="none|ascending|descending"` on `<th>` |
| `header_slot` | `None` | Optional custom header content (such as a sort button) |

### `TableRow<'a, H>`

| Option | Default | Notes |
| --- | --- | --- |
| `id` | Required | Valid HTML ID on `<tr>` |
| `cells` | Required | Must match `columns.len()` exactly |
| `selection` | `None` | Optional selection slot rendered in `<td data-sm-row-select>` when `selectable` is `true` |
| `selected` | `false` | Adds `.sm-table__row--selected` and `aria-selected="true"` (when `selectable`) |
| `data_attrs` | `[]` | Validated `data-*` attributes on `<tr>` |

### `TableOptions<'a, H>`

| Option | Default | Notes |
| --- | --- | --- |
| `id` | Required | Valid HTML ID on `.sm-table` scroll wrapper |
| `caption` | Required | Non-blank `<caption>` and scroll region `aria-label` |
| `show_caption` | `false` | When `false`, `<caption>` uses `.sm-visually-hidden` |
| `density` | `Comfortable` | `Comfortable` or `Dense` |
| `selectable` | `false` | Prepends a selection column; `.select_all(slot)` sets this to `true` |
| `grid` | `false` | Writes `data-sm-grid` on `.sm-table`: the arrows move from cell to cell, see [behavior and keyboard](#behavior-and-keyboard-rules-issue-509) |
| `select_all_label` | `"Select all rows"` | `aria-label` on default select-all `<input type="checkbox">` |
| `select_all` | `None` | Custom select-all slot wrapped in `<span data-sm-select-all>` |
| `columns` | `[]` | Must be non-empty |
| `rows` | `[]` | When empty, renders `empty_state` slot or `empty_text` spanning all columns |
| `empty_state`, `empty_text` | `None` | `empty_state` takes precedence over `empty_text` |
| `data_attrs` | `[]` | Validated `data-*` attributes on `.sm-table` |

Returns `None` for an invalid `id`, blank `caption`, empty `columns`, any
invalid column or row ID, blank column label, mismatched row cell count, or
invalid `data-*` attributes.

## HTML structure

```html
<surface-table class="sm-table-host">
  <div id="orders" class="sm-table sm-table--comfortable" role="region" aria-label="Recent orders" tabindex="0">
    <table class="sm-table__table">
      <caption class="sm-table__caption sm-visually-hidden">Recent orders</caption>
      <thead class="sm-table__head">
        <tr class="sm-table__header-row">
          <th scope="col" class="sm-table__header-cell sm-table__header-cell--select">
            <input id="orders-select-all" class="sm-table__select-all" type="checkbox"
                   aria-label="Select all rows" data-sm-select-all>
          </th>
          <th id="orders-col-id" scope="col" class="sm-table__header-cell sm-table__cell--start" aria-sort="ascending">Order</th>
        </tr>
      </thead>
      <tbody class="sm-table__body">
        <tr id="order-1" class="sm-table__row" aria-selected="false">
          <td class="sm-table__cell sm-table__cell--select" data-sm-row-select><!-- row selection slot --></td>
          <td class="sm-table__cell sm-table__cell--start">#1001</td>
        </tr>
      </tbody>
    </table>
  </div>
</surface-table>
```

## Classes

| Class | Use |
| --- | --- |
| `sm-table-host` | `<surface-table>` custom element host |
| `sm-table`, `--comfortable`, `--dense` | Scroll region wrapper and density |
| `sm-table__table`, `__caption`, `__head`, `__body` | Native table elements |
| `sm-table__header-row`, `__header-cell`, `--select` | Header row and cells |
| `sm-table__select-all`, `__select-all-slot` | Select-all control or slot wrapper |
| `sm-table__row`, `--selected` | Data row and selected state |
| `sm-table__cell`, `--select`, `--start`, `--center`, `--end` | Cells and logical alignment |
| `sm-table__empty-row`, `__empty-cell` | Empty-state row spanning all columns |

## ARIA and semantics

- Scrollable wrapper has `role="region"`, `aria-label="{caption}"`, and `tabindex="0"` for keyboard scrolling.
- `<table>` includes a `<caption>` (visually hidden unless `show_caption(true)`).
- Column headers use `<th scope="col">` and optional `aria-sort`.
- Selectable rows set `aria-selected="true"|"false"` on `<tr>`.
- With `grid`, the element sets `role="grid"` on the `<table>` when it upgrades
  and removes the wrapper's `tabindex`.

## Behavior

| Mode | Behavior |
| --- | --- |
| JavaScript off | Native table semantics, keyboard scrolling, sort links/submit headers, and row checkbox form submission all work without JS. |
| JavaScript on (`<surface-table>`) | With focus on a row's selection checkbox, ArrowUp, ArrowDown, Home and End go to the checkbox of another row. With `grid`, the arrows move between cells. Toggling `[data-sm-select-all]` checks or unchecks all enabled `tbody [data-sm-row-select] input[type="checkbox"]` inputs, syncs `.sm-table__row--selected` and `aria-selected`, and dispatches bubbling `change` events. Toggling individual row checkboxes updates row visuals and sets `selectAll.checked` / `selectAll.indeterminate`. |

## Material rules

See [right-to-left and forced colors](../md3-ux-contract.md#right-to-left-and-forced-colors-issue-508) for the target, the source names and the states.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Right-to-left | Column order, alignment and the selection column mirror | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Forced colors | `CanvasText` lines; a selected row has a `Highlight` edge | Platform | Met |

## Behavior and keyboard rules (issue 509)

The board is `project/html-behavior.dc.html` on the canvas
[Surface Design](https://claude.ai/artifact/9KWLe6EAppxzNHexgVgeTZ). The owner
confirmed it on 2026-12-21.

The [shared rules](../md3-ux-contract.md#behavior-and-keyboard-issue-509)
apply. A plain table has no arrow keys in the APG; a grid has. So the default
adds keys for row selection only, and the grid is an option.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Row selection keys | With focus on a row's selection checkbox, ArrowUp and ArrowDown go to the previous and next row, Home and End to the first and last. Tab order does not change | Contract, pillar 4 | Met |
| Grid option | New `TableOptions::grid(bool)`, default `false`, writes `data-sm-grid` on `.sm-table`. The element sets `role="grid"` on the `<table>` when it upgrades, so the server HTML stays a native table | [APG grid](https://www.w3.org/WAI/ARIA/apg/patterns/grid/) | Met |
| Grid Tab stop | One for the table: the first enabled header or cell control, else the first cell. In a cell that is entered (below), the cell holds the stop. Later it is the cell that had the focus last. The element removes the wrapper's `tabindex` | APG grid | Met |
| Scroll by key | The wrapper no longer scrolls from its own stop: a cell that gets focus is scrolled into view, and after the upgrade the element gives cells without a control `tabindex="-1"`, so they can take focus and each column can be reached. Before the upgrade they cannot take focus | APG grid; Surface rule | Met |
| Grid keys | Arrows move between cells; Home and End in the row; Ctrl+Home and Ctrl+End in the table. Enter goes into a cell with more than one control, Escape comes back. Space toggles row selection | APG grid; contract | Met |
| Selection changed by the application | A written `checked` updates the row and "select all". A written `aria-selected` on the row updates its checkbox. No `change` event | [Changes of a host](../material-web.md#changes-of-a-host-issue-577-planned) | Planned |
| Controls that use the arrows | A cell with one control that uses the arrow keys itself (a text field, a select, a radio button, a slider, a menu button or another control with `aria-haspopup`) takes the focus as a cell with more than one control does: Enter goes in, Escape comes back | [APG grid](https://www.w3.org/WAI/ARIA/apg/patterns/grid/#gridNav_inside) | Met |
| Inside a cell | Tab and Shift+Tab move through the controls of the cell, then leave the table. The arrow keys belong to the control. A group in the cell, such as a segmented button, keeps its one stop. A native `<dialog>` or popover that is open in the cell and closes with Escape does so first | APG grid; Surface rule | Met |
| Edges and Space | The arrows stop at the edges. They do not wrap. Space on a control keeps what the control does; on a link and on a cell it toggles the row | APG grid; Surface rule | Met |
| Selectable grid | The `<table>` also has `aria-multiselectable="true"`, when the row selection controls are checkboxes | ARIA `aria-multiselectable` | Met |
| Events | Selection fires `change` as today | Platform | Met |
| Without the script | A native table without `role="grid"`: each control is a Tab stop and the region keeps its stop and scrolls with keys | [Shared rule](../md3-ux-contract.md#parts-that-need-the-script) | Met |
| Right-to-left | ArrowLeft and ArrowRight follow the visual order | Surface rule, as in issue 508 | Met |
| Forced colors | The focused cell has a system color ring (`CanvasText`) | Platform | Met |

Without the option an application sees no change in Tab order.

The elements probe (`scripts/lib/table-grid.mjs`) holds these rows with real
keys, left to right and right to left, and the style check holds the ring in
forced colors. A screen reader was not tried, and Safari, Firefox and touch
hardware were not measured.

What the grid does not do:

- PageUp and PageDown are left to the browser.
- The option is read when the element upgrades, and again when the region or
  the table is replaced. An application that only adds or removes
  `data-sm-grid` sees no change.
- A native modal in a closed shadow tree inside a cell does not close with
  Escape. The grid cannot see it.
- A control that the script of the application adds with a `tabindex` of its
  own gets `-1`. The value comes back while the focus is inside its cell.
- When the application removes the cell that has the focus, the focus is lost,
  as with any DOM change. The table keeps one Tab stop.
