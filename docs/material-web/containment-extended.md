# HTML Containment Extended (Bottom Sheet, Side Sheet, Carousel, Divider, List, Tooltip)

Status: specified (Phase 1 Docs). Read the [shared design](../material-web.md),
[MD3 UX Contract](../md3-ux-contract.md), [HTML Dialog](dialog.md), and
[Web Components](web-components.md) first.

This specification covers the six remaining MD3 Containment & Overlay families
for `surface-material-html`:

- `bottom_sheet` & `side_sheet` (`crates/surface-material-html/src/sheet.rs`, `<surface-sheet>`)
- `carousel` (`crates/surface-material-html/src/carousel.rs`, `<surface-carousel>`)
- `divider` (`crates/surface-material-html/src/divider.rs`)
- `list` (`crates/surface-material-html/src/list.rs`, `<surface-list>`)
- `tooltip` (`crates/surface-material-html/src/tooltip.rs`, `<surface-tooltip>`)

---

## Bottom Sheet & Side Sheet (`<surface-sheet>`)

- Builders:
  - `bottom_sheet<H: Host>(options: BottomSheetOptions<'_, H>) -> Option<Node<H>>`
  - `side_sheet<H: Host>(options: SideSheetOptions<'_, H>) -> Option<Node<H>>`
- Host wrapper: `<surface-sheet class="sm-sheet-host" data-sm-sheet-id="{id}">`
- `SheetKind`: `Modal` (default) or `Standard` (coplanar/docked)
- `SideSheetEdge`: `End` (default, logical trailing) or `Start` (logical leading)

### Options summary

| Option | Default | Notes |
| --- | --- | --- |
| `id`, `headline` | Required | Valid ID; non-blank accessible heading (`id="{id}-headline"`) |
| `kind` | `Modal` | Modal uses `<dialog class="sm-sheet ...">` with scrim & focus trap; Standard uses `<aside class="sm-sheet ...">` |
| `open` | `false` (`Modal`), `true` (`Standard`) | Renders `open` / `.sm-sheet--open` |
| `show_drag_handle` | `true` (`BottomSheet`) | Drag pill (`.sm-sheet__handle`); 48dp high on coarse pointer, 32dp on fine pointer. A button on a modal sheet that closes by its scrim, else a mark with no action |
| `handle_label` | `"Dismiss sheet"` (`BottomSheet`) | `aria-label` of the handle button. A blank value keeps the default |
| `edge` | `End` (`SideSheet`) | `.sm-sheet--edge-end` or `.sm-sheet--edge-start`. In right-to-left the side, corners and content mirror |
| `body` | `None` | Optional `H::Slot` in `.sm-sheet__body` |
| `actions` | `[]` | Optional action slots in `.sm-sheet__actions` |
| `close_label` | `"Close"` | `aria-label` on close icon button (`data-sm-sheet-close`) |
| `close_on_backdrop` | `true` | When `false`, sets `data-sm-close-on-backdrop="false"` |
| `density` | `None` | Optional `data-sm-density` (padding scales 24→16dp; side sheet header 64→48dp) |
| `on_close` | `None` | `Event::Close` on sheet root |
| `data_attrs` | `[]` | Validated `data-*` on sheet root |

### Behavior (`<surface-sheet>`)

| Mode | Behavior |
| --- | --- |
| JavaScript off | Server-rendered `open(true)` modal `<dialog>` or standard `<aside>` displays in place; forms inside submit natively. |
| JavaScript on (`<surface-sheet>`) | External `[data-sm-sheet-open="{id}"]` triggers open modal sheets via `showModal()` (or toggle `.sm-sheet--open` on standard sheets). Modal sheets trap focus, close on `[data-sm-sheet-close]`, backdrop click (unless disabled), the handle of a bottom sheet (see below), or `Escape` (respecting **Escape layer isolation** when an inner menu/tooltip/select is open), and **restore focus to the invoking trigger** on close. From `v0.22.0` on, a `[data-sm-sheet-close]` control belongs to the nearest `<surface-sheet>` whose sheet holds it or is open (else to the nearest one that has a sheet). A button beside the sheet closes it while it is open; once it is closed, the button closes the sheet around the host, if any. So a sheet inside a sheet closes alone (issue 617); a sheet inside a dialog closes alone too, and `data-sm-dialog-close` inside it closes the dialog, and a modal sheet with it (a standard sheet stays as it was). A link with `data-sm-sheet-close` closes a sheet, modal or standard, and is followed: see [links in overlays](../md3-ux-contract.md#links-in-overlays-issue-553). The scrim of a modal sheet covers the other layers of the page, also a snackbar: see [modals cover the page layers](../consuming.md#modals-cover-the-page-layers). |

### Material rules

See [right-to-left and forced colors](../md3-ux-contract.md#right-to-left-and-forced-colors-issue-508) for the target, the source names and the states.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Side sheet, right-to-left | An end sheet sits on the left and a start sheet on the right | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Content, right-to-left | Headline, close button, body and actions mirror | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Bottom sheet, right-to-left | Content mirrors | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Edges, forced colors | Each sheet has a `CanvasText` edge | Platform | Met |
| Drag handle, forced colors | `CanvasText` fill | Platform | Met |

#### Behavior and keyboard (issue 509)

The board is `project/html-behavior.dc.html` on the canvas
[Surface Design](https://claude.ai/artifact/9KWLe6EAppxzNHexgVgeTZ). The owner
confirmed it on 2026-12-21.

The [shared rules](../md3-ux-contract.md#behavior-and-keyboard-issue-509)
apply. A standard bottom sheet sits in the flow of the page.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Page behind a modal sheet | It does not scroll | [Page lock](../md3-ux-contract.md#page-lock-behind-a-modal) | Met |
| Server-open modal sheet | Becomes modal when the element upgrades | [APG modal dialog](https://www.w3.org/WAI/ARIA/apg/patterns/dialog-modal/) | Met |
| Handle | On a modal bottom sheet with `show_drag_handle` and `close_on_backdrop`, the handle is a `<button class="sm-sheet__handle-wrap">` around the same `span.sm-sheet__handle`, 64 wide and centered, with a full corner. Click, Enter and Space close the sheet. The sheet has one height, so there is nothing to cycle | [Material 3 bottom sheet accessibility](https://m3.material.io/components/bottom-sheets/accessibility): the handle is a focusable button; Compose `BottomSheet`: the handle of an expanded sheet dismisses; the board | Met |
| States | Hover 8%, press 10% and drag 16% of `on-surface-variant` behind the pill. The class `sm-sheet__handle-wrap--dragging` marks a drag. The pointer is `grab`, then `grabbing` | [State layers](../md3-ux-contract.md#pillar-3-interaction-state-layers--strict-focus-visible); the board | Met |
| Drag | Dragging the handle down moves the surface with the pointer, for touch, mouse and pen, with pointer capture. A release more than 56 px down closes it, else it goes back. A drag up or sideways does nothing. A pointer that moves under 6 px on each axis is a press, not a drag, [as on the canvas](../md3-ux-contract.md#behavior-and-keyboard-issue-509). A cancelled pointer goes back. A second finger or another mouse button does nothing. `touch-action: none` is on the handle only, so the content still scrolls. It applies to every sheet that closes by its scrim, with no option | Compose `SheetDefaults.PositionalThreshold` 56 dp; owner, 2026-12-20 | Met |
| Name | `aria-label` from the option `BottomSheetOptions::handle_label(&str)`, default `"Dismiss sheet"` | Canvas `handle_label` | Met |
| Events | `returnValue` is `dismiss` for the button and `drag` for a drag. One `close` event | Platform | Met |
| Focus | First focus stays on `autofocus`, else the close button. The handle is in the Tab order, before the close button. Its ring is drawn inside (offset -3 px), because the surface cuts what stands outside its corners. Closing returns focus to the trigger | Material 3 bottom sheet accessibility; contract pillar 5 | Met |
| Other sheets | A standard sheet, and a modal sheet with `close_on_backdrop(false)`, keep today's handle: an `aria-hidden` strip with no action. `show_drag_handle(false)` removes it, as today | Owner, 2026-12-20: sheets that do not close by their scrim do not change | Met |
| Without JavaScript | The handle button is not shown (`surface-sheet:not(:defined)`). The strip of a sheet that does not close by its scrim stays. A server-open sheet gets the handle when its element upgrades. With a script 600 ms late, its layout shift is 0.096 with the button, 0.098 with no handle and 0.105 with the strip: the shift comes from the dialog that becomes modal, not from the button (Chrome only, one run each) | Shared rule | Met |
| Forced colors | The handle keeps its `CanvasText` fill and gets a `CanvasText` focus ring. The hover, press and drag layers are the browser's | Platform | Met |
| Right-to-left | The handle is centered; nothing mirrors | Surface rule | Met |
| Links | A close link closes the sheet, modal or standard, and the browser follows it. A click that opens somewhere else leaves it open | [Links in overlays](../md3-ux-contract.md#links-in-overlays-issue-553) | Met |
| Modal sheet opened by the application | A written `open` becomes modal, as with a trigger. `show()` stays in place | [Changes of a host](../material-web.md#changes-of-a-host-issue-577); owner, 2026-12-24 | Met |
| Standard sheet closed by the application | One `close` event. The focus returns if it was inside | [Changes of a host](../material-web.md#changes-of-a-host-issue-577); owner, 2026-12-24 | Met |

The script writes the distance of a drag to the property `--sm-sheet-drag` of
the surface through CSSOM, which a strict `style-src` policy allows; the markup
has no `style` attribute. While it is dragged, and while it slides back, the
dialog has the class `sm-sheet--dragged` and `overflow: visible`, so it gets no
scroll box. The property and the classes are removed when the drag ends. A sheet
that goes back slides for
200 ms with a Web Animation; under reduced motion it goes back at once. Fling
speed does not count. The handle scrolls with the content of a long sheet, as
before. `scripts/lib/sheet.mjs` covers the drag and the keys with real input in
headless Chrome; Safari, Firefox and touch hardware were not measured.

Where the board differs: the handle is 32 px high with a fine pointer (48 px
with a coarse one), and the board draws 48 px. The surface keeps its padding
above the handle, so that sheets that keep their handle do not change.

---

## Carousel (`<surface-carousel>`)

- Builder: `carousel<H: Host>(options: CarouselOptions<'_, H>) -> Option<Node<H>>`
- Host wrapper: `<surface-carousel class="sm-carousel-host">`
- `CarouselLayout`: `MultiBrowse` (default), `Uncontained`, `Hero`, `FullScreen`

### `CarouselOptions<'a, H>` & `CarouselItem<'a, H>`

| Option | Default | Notes |
| --- | --- | --- |
| `id`, `label` | Required | Valid ID; non-blank `aria-label` on `role="region"` |
| `layout` | `MultiBrowse` | `.sm-carousel--multi-browse`, `--uncontained`, `--hero`, `--full-screen` |
| `items` | `[]` | Non-empty `Vec<CarouselItem>` (`id`, `label`, `content: H::Slot`) |
| `show_controls` | `true` | Renders previous/next navigation icon buttons (`data-sm-carousel-prev` / `-next`) |
| `density` | `None` | Optional `data-sm-density` (inter-item gap scales 8→4dp) |
| `data_attrs` | `[]` | Validated `data-*` on `.sm-carousel` |

### Behavior (`<surface-carousel>`)

| Mode | Behavior |
| --- | --- |
| JavaScript off | Native CSS scroll-snap (`scroll-snap-type: x mandatory`) supports touch swipe, trackpad scroll, and horizontal keyboard scroll inside `.sm-carousel__track`. |
| JavaScript on (`<surface-carousel>`) | Enforces roving `tabindex` across slide items; `ArrowLeft`/`ArrowRight` (RTL-aware), `Home`, `End`, `PageUp`, `PageDown`, and prev/next buttons smoothly scroll and align items (`behavior: "auto"` under `prefers-reduced-motion: reduce`), updating prev/next `disabled` states at track boundaries. |

### Material rules

See [right-to-left and forced colors](../md3-ux-contract.md#right-to-left-and-forced-colors-issue-508) for the target, the source names and the states.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Right-to-left, order | Slides start at the right; scroll and arrow keys follow | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Right-to-left, chevrons | Previous and next chevrons mirror | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Forced colors | Slides and buttons have an edge; a disabled button differs | Platform | Met |

---

## Divider

- Builder: `divider<H: Host>(options: DividerOptions<'_>) -> Option<Node<H>>`
- `DividerInset`: `Full` (default), `Leading`, `Middle`
- `DividerOrientation`: `Horizontal` (default) or `Vertical`
- `DividerWeight`: `Regular` (1dp, default) or `Heavy` (8dp)

Emits `<hr class="sm-divider ...">` for horizontal dividers or
`<div class="sm-divider sm-divider--vertical" role="separator" aria-orientation="vertical">`
for vertical dividers. Decorative dividers set `aria-hidden="true"` when
`decorative(true)` is set. Thickness is density-invariant (`1dp` or `8dp`).
Requires no JavaScript.

### Material rules

See [right-to-left and forced colors](../md3-ux-contract.md#right-to-left-and-forced-colors-issue-508) for the target, the source names and the states.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Right-to-left | A leading inset is on the right | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Forced colors | `CanvasText` line | Platform | Met |

---

## List (`<surface-list>`)

- Builder: `list<H: Host>(options: ListOptions<'_, H>) -> Option<Node<H>>`
- Host wrapper: `<surface-list class="sm-list-host">`
- `ListStyle`: `Standard` (default), `Expressive`, `Segmented` (separated rounded row cards)
- `ListSelection`: `None` (default), `Single`, `Multiple`
- `ListItemAction<H>`: `None`, `Link(Href)`, `Submit(SubmitAction)`, `Command(H::Handler)`

### `ListItem<'a, H>`

| Option | Default | Notes |
| --- | --- | --- |
| `id`, `headline` | Required | Valid ID; non-blank primary line |
| `overline`, `supporting_text` | `None` | Optional overline and 1–2 line supporting copy |
| `leading`, `trailing` | `None` | Optional `H::Slot` (icon, avatar, thumbnail, badge, trailing text, or checkbox/switch) |
| `action` | `None` | Interactive primary row action |
| `selected`, `disabled` | `false` | Adds `.sm-list__item--selected` / `--disabled` and, in a selectable list, `aria-selected` / `aria-disabled` |
| `expanded`, `children` | `None`, `[]` | Optional inline disclosure subtree (a native `<details>`) |
| `data_attrs` | `[]` | Validated `data-*` on `<li>` |

### `ListOptions<'a, H>`

| Option | Default | Notes |
| --- | --- | --- |
| `id`, `label` | Required | Valid ID; non-blank `aria-label` |
| `style` | `Standard` | `.sm-list--standard`, `--expressive`, `--segmented` |
| `selection` | `None` | Uses `role="listbox"` + `role="option"` when selectable; `<ul>` / `<li>` otherwise |
| `items` | `[]` | Non-empty `Vec<ListItem>` |
| `dividers` | `false` | Inserts full-width dividers between rows |
| `density` | `None` | Optional `data-sm-density` (1-line 56→36dp, 2-line 72→52dp, 3-line 88→64dp) |
| `data_attrs` | `[]` | Validated `data-*` on `.sm-list` |

| Mode | Behavior |
| --- | --- |
| JavaScript off | Native links, submit rows, embedded checkboxes/switches, and `<details>` expandable rows work without JS. |
| JavaScript on (`<surface-list>`) | Roving `tabindex` for selectable/interactive lists (`ArrowDown`/`ArrowUp`/`Home`/`End`, skipping disabled rows); `Enter`/`Space` activates or toggles selection; `ArrowRight`/`ArrowLeft` expand/collapse disclosure rows (`ArrowLeft` expands in right-to-left); Expressive selected rows morph corners per Pillar 1. |

The roving stop and the keys of this row hold only with the script. Without it,
Tab reaches each enabled row action and each enabled option.

### Usage

A list shows rows of related content. A row can run an action or be selected.

- **Rows.** Give the list and each row an `id` without spaces, a `label` for
  the list and a `headline` for each row. The list needs at least one row, and
  row IDs must differ. If not, `list` returns `None`.
- **Actions.** Use `Link` to go to a page and `Submit` to send a form. Put the
  `<form>` around the list, or set `form` on the `SubmitAction`. `Command`
  needs a host with event handlers; `Plain` cannot build it.
- **Selection.** Set `selection` to `Single` or `Multiple`, and mark rows with
  `.selected(true)`. In a `Single` list, mark one row at most; the builder does
  not check this. Give these rows no action: a row with an action cannot be
  selected from the keyboard.
- **The application keeps the choice.** The list has no form name or value.
  Listen for `change` on the list and read `aria-selected` on the rows.
- **Icons.** Set the `width` and `height` of a leading or trailing SVG icon.
  The list CSS does not size it.
- **Without JavaScript**, links, submit rows and expandable rows work.
  Selection does not change.
- **Not supported.** The builder draws no radio or checkbox mark on a selected
  row; only the fill and shape change. It has no options for media rows, swipe
  actions or reordering. `Expressive` looks the same as `Standard`.

### Accessibility

- A list without selection is a native `<ul>` with `<li>` rows. `label` is its
  `aria-label`; it is not visible text.
- A selectable list has `role="listbox"`, and each row has `role="option"` and
  `aria-selected`. `Multiple` adds `aria-multiselectable="true"`. Keep other
  controls out of these rows.
- Without JavaScript, `Tab` reaches each enabled row action, and each enabled
  option without an action.
- With `surface-elements.js`, the row actions and options share one `Tab` stop.
  `Up`, `Down`, `Home` and `End` move between them. A control in a leading or
  trailing slot keeps its own stop.
- `Enter`, `Space` or a click selects an option in a `Single` list, and turns
  it on or off in a `Multiple` list. There are no range shortcuts and no
  type-ahead.
- An expandable row has a native `<summary>` with its own `Tab` stop. In a
  list without selection, `Enter` or `Space` on it opens or closes the row.
- With the script, `Right` opens an expandable row and `Left` closes it, when
  the focus is on its action or option. In right-to-left, the two keys swap.
- A disabled action is not usable, and a disabled option has `aria-disabled`.
  A disabled row with no action in a list without selection only looks dimmed.

### Material rules

Target for [issue 505](https://github.com/chrischeng-c4/surface/issues/505). The [shared rules](../md3-ux-contract.md#shared-rules-for-html-components) apply too; they also explain the source names. "Met" rows hold today. The computed style check in [verification](../verification.md#html-computed-style-check) guards every row except Tab stops: `scripts/elements-js-probe.mjs` guards that row.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Row hit area | A click anywhere on a row with an action runs that action: padding, leading and trailing content included. A control in the trailing or leading slot keeps its own click | Compose `ListItem` | Met |
| Tab stops | The larger hit area adds no element and no Tab stop. Each row action is one control; `<surface-list>` keeps one roving stop for the list | Contract, pillar 4 | Met |
| Focus ring | 3 around the whole row, also under the pointer | Canvas | Met |
| Nested rows | The hit area ends at the row; an expanded subtree keeps its own rows | Canvas | Met |
| Disabled | No part of the row activates | Canvas | Met; guard only |
| Selected row | In every list style, with single and multiple selection: `secondary-container` with `on-secondary-container`, corner 16. It keeps the corner under the pointer, on focus, pressed and disabled. Under the pointer the fill is the hover layer of an unselected row | Corner: canvas list (`row_corners` in `crates/surface-material/src/list.rs`). Colors: the other HTML list styles | Met |

Markup does not change. The action gets a pseudo element that covers `.sm-list__row`.

Two kinds of row keep the smaller hit area, because a click beside the action
already does something there:

- A row with an expandable subtree. Its row is the `<summary>`, and a click
  beside the action opens or closes the subtree. Without JavaScript this is the
  only way to do it with a pointer.
- A row of a selectable list (`ListSelection::Single` or `Multiple`). A click
  beside the action selects the row.

#### Right-to-left and forced colors

See [right-to-left and forced colors](../md3-ux-contract.md#right-to-left-and-forced-colors-issue-508) for the target, the source names and the states.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Right-to-left, layout | Leading and trailing content mirror | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Right-to-left, keys | ArrowLeft expands a row and ArrowRight collapses it | WAI-ARIA tree pattern | Met |
| Selected, forced colors | Selected row, in every list style: computed `forced-color-adjust: none`, `color: HighlightText`, `background-color: Highlight`, icons `color: HighlightText`; pixels: the glyph pixels differ from the fill | Platform | Met |
| Disabled, forced colors | `GrayText` | Platform | Met |

#### Behavior and keyboard (issue 509)

The [shared rules](../md3-ux-contract.md#behavior-and-keyboard-issue-509)
apply.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Row action without the script | No `tabindex` from the server: each enabled link and button is a Tab stop | Pillar 6 | Met |
| Option of a selectable list without an action | `tabindex="0"` from the server on each enabled row | Pillar 6 | Met |
| With the script | One stop for the list: the selected row, else the first enabled one. ArrowUp, ArrowDown, Home and End move. It stays one stop after the application changes the rows | Pillar 4, APG listbox | Met |

The markup changes: row actions have no `tabindex`, and more options have
`tabindex="0"`. A script or test that finds rows by `[tabindex]` sees this.

---

## Tooltip (`<surface-tooltip>`)

- Builder: `tooltip<H: Host>(options: TooltipOptions<'_, H>) -> Option<Node<H>>`
- Host wrapper: `<surface-tooltip class="sm-tooltip-host">`
- `TooltipKind`: `Plain` (short non-interactive label, default) or `Rich` (title + supporting text + optional action slot)
- `TooltipPlacement`: `Top` (default), `Bottom`, `Start`, `End`

### `TooltipOptions<'a, H>`

| Option | Default | Notes |
| --- | --- | --- |
| `id`, `trigger`, `text` | Required | Valid ID (`id="{id}-tip"` on popup); trigger `H::Slot`; non-blank tooltip text |
| `kind` | `Plain` | `.sm-tooltip--plain` (24dp min height) or `.sm-tooltip--rich` |
| `subhead` | `None` | Optional heading for `Rich` tooltip |
| `action` | `None` | Optional action button/link slot (only allowed on `Rich`; returns `None` on `Plain`) |
| `placement` | `Top` | Preferred edge; flips automatically at viewport boundary (`data-sm-placement`) |
| `open` | `false` | SSR open state |
| `density` | `None` | Optional `data-sm-density` (Plain stays 24dp; Rich padding scales 16→12dp) |
| `data_attrs` | `[]` | Validated `data-*` on `.sm-tooltip` |

### HTML & behavior (`<surface-tooltip>`)

```html
<surface-tooltip class="sm-tooltip-host">
  <span id="copy-tip" class="sm-tooltip sm-tooltip--plain" data-sm-placement="top">
    <span class="sm-tooltip__trigger" data-sm-tooltip-trigger><!-- trigger slot --></span>
    <span id="copy-tip-tip" class="sm-tooltip__popup" role="tooltip" hidden>Copy link</span>
  </span>
</surface-tooltip>
```

| Mode | Behavior |
| --- | --- |
| JavaScript off | Trigger links its `aria-describedby="{id}-tip"` to the tooltip text so screen readers still announce it; CSS `:focus-visible` can show plain tooltips without JS. |
| JavaScript on (`<surface-tooltip>`) | Shows after hover delay (`500ms`, gated by `@media (hover: hover)`) or immediately on `:focus-visible`, stays open while pointer moves onto a `Rich` tooltip popup (WCAG 1.4.13 Hoverable), flips `data-sm-placement` (`top <-> bottom`, `start <-> end`) to stay inside viewport bounds, moves a `top` or `bottom` popup sideways ([Material rules](#behavior-and-keyboard-issue-509-2)), and closes on `Escape` **without closing any enclosing Dialog or Sheet** (Escape layer isolation). |

### Material rules

Target for [issue 505](https://github.com/chrischeng-c4/surface/issues/505). The [shared rules](../md3-ux-contract.md#shared-rules-for-html-components) apply too; they also explain the source names. "Met" rows hold today. The computed style check in [verification](../verification.md#html-computed-style-check) guards every row. One part of Width has no case: the limit of the window less 32, which no window of the check reaches. `tests/style_505_a.rs` guards it.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Width | As wide as the text, 40 to 320 (`tooltip::MIN_WIDTH`, `MAX_WIDTH`), and never wider than the window less 32 | `PlainTooltipTokens`, canvas. Compose `Tooltip` uses 200; see [the board record](../stitch-md3/tooltips.md) | Met |
| Long text | Wraps inside the box, the box grows in height. Long words break | Compose `Tooltip` | Met |
| Box | `inverse-surface`, `inverse-on-surface`, corner 4, padding 8 and 4, 24 min | `PlainTooltipTokens` | Met |

Markup does not change. Moving a wide tooltip away from the side edge of the window is not part of issue 505.

#### Behavior and keyboard (issue 509)

The board is `project/html-behavior.dc.html` on the canvas
[Surface Design](https://claude.ai/artifact/9KWLe6EAppxzNHexgVgeTZ). The owner
confirmed it on 2026-12-21.

Before issue 509 a popup stayed centered on its trigger also at the side edge
of the window. A 303 px popup left the window at either edge, at 1280 and 390,
left to right and right to left: for example -134 to 169, or 1115 to 1418 in a
1280 window. Past the end edge of the text direction (right, or left in
right-to-left), the page also scrolled sideways, to 1418 at 1280 and 528 at
390. A `position: fixed` trigger added no scroll, and the popup was cut off.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Window edge, `Top` and `Bottom` | The open popup moves sideways until it is 8 px inside the window. Plain and rich, on hover, focus and server-open, after a resize, inside a scrolling dialog. No sideways scroll of the page | Canvas tooltip placement; the 8 px is a Surface rule | Met |
| Box that clips | In the content of a scrolling dialog, the panel of a drawer or the surface of a sheet, the popup also stays inside that box, which would cut it off. The box has no 8 px of its own; the 8 px of the window still hold. `Top` and `Bottom` flip at the top and bottom of the box, and `Start` and `End` count the room inside it | Surface rule | Met |
| No room for the width | A popup wider than the window less 16 px, or than the box that clips it, becomes narrower and its text wraps. A rich popup is 200 px at the least; if that is still too wide, the start side of the text stays inside (left, or right in right-to-left) | Surface rule | Met |
| Window edge, `Start` and `End` | It flips as before. When neither side fits, it goes above, else below, and then follows the rule above | Surface rule | Met |
| Right-to-left | The mirror image | Surface rule | Met |

The script places a popup when it opens, when the window changes size, when the
popup gets a box or another size, and when an enter animation around it ends.
It does not follow a scroll of the page or of a container while the popup is
open, and only the three boxes above limit it: a scrolling container of the
application does not. Under pinch zoom the window is the layout viewport, so a
popup can reach past the part on the screen.

The move uses the constructable stylesheet that menus use: `left`, `right`,
`translate: none` and the width, only for a popup that has to move. A popup that
fits stays centered by the CSS alone. Without JavaScript a popup stays centered
and can reach past the window; a wide one past the end edge of the text
direction makes the page scroll sideways.

#### Right-to-left and forced colors

See [right-to-left and forced colors](../md3-ux-contract.md#right-to-left-and-forced-colors-issue-508) for the target, the source names and the states.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Right-to-left | `Start` and `End` placements swap sides | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Forced colors | The tooltip has an edge | Platform | Met |

## CSS & CSP

- CSS files: `sheet.css`, `carousel.css`, `divider.css`, `list.css`, `tooltip.css` (included in `surface-material.css` inside `@layer surface-material`).
- Zero inline styles, zero Shadow DOM, zero HTML string injection.
