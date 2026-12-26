# Light-DOM Web Components (`surface-elements.js`)

Status: 10 core elements implemented; 15 extended elements specified for 40-family parity (Phase 1 Docs). Read the [shared design](../material-web.md) and [MD3 UX Contract](../md3-ux-contract.md) first.

`surface-material-html` wraps interactive components in Light-DOM custom
elements (`<surface-*>`) and ships a zero-dependency ES module,
[`surface-elements.js`](../../crates/surface-material-html/assets/js/surface-elements.js),
exported via `ELEMENTS_JS` and `ELEMENTS_JS_HASH` in
[`elements.rs`](../../crates/surface-material-html/src/elements.rs).

## Architecture

- **Zero Shadow DOM.** Every `<surface-*>` host keeps its native semantic HTML
  (`<button>`, `<input>`, `<select>`, `<dialog>`, `<nav>`, `<table>`) in the
  Light DOM.
- **Native form and CSS participation.** Labels, `for`/`id` links, form
  submission, and `@layer surface-material` rules work without crossing a
  shadow boundary.
- **Zero WASM required.** Pages built with SSR and `surface-elements.js` run
  full Material 3 interactions without loading a WebAssembly bundle.
- **Strict CSP-safe.** The module uses no `eval`, no `new Function`, no
  `innerHTML`, and no inline `style` attributes. State changes use classes,
  attributes, and standard DOM APIs.
- **Idempotent registration and cleanup.** `SurfaceElement` creates an
  `AbortController` in `connectedCallback()` and aborts all listeners in
  `disconnectedCallback()`. `registerSurfaceElement(tagName, ElementClass)` is
  safe in non-DOM environments and across duplicate imports.

## Progressive enhancement & shared UX attributes

| Mode | Behavior |
| --- | --- |
| JavaScript off | Native links, submit buttons, checkboxes, switches, radios, selects, sliders, date/time/search inputs, tables, `<details>`, and server-rendered open dialogs/drawers/sheets/tabs/menus render and submit normally. |
| JavaScript on | `defineSurfaceElements()` auto-runs on module load and upgrades all registered `<surface-*>` custom elements in place. |

### Shared data attributes

| Attribute | Values | Scope & effect |
| --- | --- | --- |
| `data-sm-density` | `"0"`, `"-1"`, `"-2"`, `"-3"` | Sets `--sm-density-step` (`0px`, `-4px`, `-8px`, `-12px`) on any container or individual control; clamped per family per [MD3 UX Contract](../md3-ux-contract.md#pillar-2-two-tier-md3-density-scale--targetmodeauto). |
| `data-sm-motion` | `"expressive"` (default), `"standard"` | Switches `--sm-motion-spatial-*` tokens between M3 Expressive and Standard curves; overridden by `@media (prefers-reduced-motion: reduce)`. |
| `data-sm-target` | `"auto"` (default), `"pointer"`, `"touch"` | Overrides automatic `@media (pointer: fine\|coarse)` hit-target routing when needed. |
| `data-sm-placement` | `"bottom-start"`, `"bottom-end"`, `"top-start"`, `"top-end"`, `"top"`, `"bottom"`, `"start"`, `"end"` | Written by anchored overlay elements (`<surface-menu>`, `<surface-split-button>`, `<surface-fab-menu>`, `<surface-tooltip>`, `<surface-date-picker>`) after viewport collision detection without writing inline `style` attributes. |

### Cross-element UX invariants

- **Roving `tabindex`**: Composite elements (`<surface-tabs>`, `<surface-segmented-button>`, `<surface-button-group>`, `<surface-menu>`, `<surface-toolbar>`, `<surface-carousel>`, `<surface-list>`, `<surface-date-picker>`) maintain one `tabindex="0"` active item and `tabindex="-1"` siblings, skip disabled items, and mirror horizontal arrows under `dir="rtl"`.
- **Close controls (issue 617, from `v0.22.0` on)**: `data-sm-dialog-close`, `data-sm-sheet-close` and `data-sm-drawer-close` each belong to the nearest host of that kind whose overlay holds the control or is open, or, if none does, to the nearest one that has an overlay. An overlay written inside another of the same kind closes alone. The click still bubbles to the page.
- **Escape layer isolation**: When an inner `<surface-tooltip>`, `<surface-menu>`, `<surface-split-button>`, `<surface-search>` listbox, or docked `<surface-date-picker>` is open inside a `<surface-dialog>`, `<surface-drawer>`, or `<surface-sheet>`, pressing `Escape` closes **only** the innermost open layer (`stopPropagation()` + `preventDefault()`) and restores focus to its trigger. Only an inner overlay that holds focus blocks the outer layer; `<surface-search>` and the docked `<surface-date-picker>` close when focus leaves them, so a stale open class never makes a modal uncloseable. A visible tooltip takes the first `Escape` (capture phase). A `cancel` close request without a key closes the focused inner overlay first.
- **500ms Typeahead**: `<surface-menu>`, `<surface-split-button>`, and `<surface-fab-menu>` maintain a 500ms character buffer for prefix jumping across enabled menu items. A single character searches from the item after the focused one (WAI-ARIA APG, same as Canvas); a longer prefix keeps the focused item when it still matches.

## Rust exports

| Export | Type | Purpose |
| --- | --- | --- |
| `ELEMENTS_JS` | `&'static str` | Embedded `surface-elements.js` ES module source |
| `ELEMENTS_JS_HASH` | `&'static str` | 16-character lowercase FNV-1a hex content hash for cache-busted asset URLs |
| `ELEMENTS_MIN_JS` | `&'static str` | The same module with no comments, few spaces and short local names, `surface-elements.min.js`. See [the small script](#the-small-script) |
| `ELEMENTS_MIN_JS_HASH` | `&'static str` | The hash of that copy |

## The small script

`cargo xtask material-css` makes `surface-elements.min.js` from
`surface-elements.js` (issue
[#616](https://github.com/chrischeng-c4/surface/issues/616)). It removes comments
and spaces and gives local names a short form. It does not rewrite the code, so
both files do the same. [Decision 0008](../decisions/0008-tool-for-the-small-script.md)
names the tool and the reason.

| Stays as it is | Gets short |
| --- | --- |
| Exports and names of classes, also in `constructor.name` | Variables and constants that are not exported |
| Properties and methods, also those that start with `_` | Parameters |
| Elements, attributes, CSS classes, events and all other text | Functions that are not exported |

It has no newer syntax than the readable file. It has no source map and no path
of the machine that made it.

To debug with the small file:

- Its lines are very long. Use the button "Pretty print" (`{}`) of the browser tools
  before you set a breakpoint.
- An error shows a high column number. Names of methods, classes and exports
  are right. A name of one or two letters is a local function.
- It is easier to serve `surface-elements.js` of the same tag for that time. It
  does the same and has all names and comments.

Do not use local names in a patch or a test. They change with each version.

### Size limit of the small script

`surface-elements.min.js` stays below 115,000 bytes, before compression.
`cargo xtask material-css`, also with `--check`, and `cargo test -p xtask` fail at
that size and print the size and the limit.

If the script needs more:

1. Look first for code that can go.
2. Raise `SMALL_SCRIPT_LIMIT` in
   [`xtask/src/small_js.rs`](../../xtask/src/small_js.rs) and the number here. A
   test compares the two. Choose about 2% more than the new size.
3. Write the old and the new size in the pull request. Applications count these
   bytes in the size limits of their pages.

## Module exports (`surface-elements.js`)

- `SURFACE_ELEMENT_REGISTRY`: `Map<string, CustomElementConstructor>` of all registered tags.
- `SurfaceElement`: base `HTMLElement` subclass with `mount(signal, again)` and `unmount()` hooks. `static parts` lists the selectors of the nodes that `mount` holds; see [content that the application replaces](#content-that-the-application-replaces-issue-549). Two more hooks belong to it, and both do nothing in the base class:
  - `contentChanged()` runs when nodes below the host came or went, after a new `mount` if one was due.
  - `_replaced()` runs after `unmount()` and before a new `mount` for a new part, not when the element leaves the page. It finishes what an old listener would have done later, such as the `close` event of a dialog.
- `registerSurfaceElement(tagName, ElementClass)`: registers a tag in `SURFACE_ELEMENT_REGISTRY` and `customElements` if not yet defined.
- `defineSurfaceElements()`: registers all built-in custom elements (called automatically on import).

## Custom element registry

### Core elements (implemented)

| Tag | Class | Host class | Progressive behavior (JS on) |
| --- | --- | --- | --- |
| `<surface-button>` | `SurfaceButtonElement` | `sm-button-host` | Toggles `.sm-button--pressing` on pointer press and `Enter`/`Space` keys for Expressive corner morph on enabled controls. |
| `<surface-text-field>` | `SurfaceTextFieldElement` | `sm-text-field-host` | Live extended-grapheme counter sync on `[data-sm-counter]` (`.sm-text-field__count--error`, `.sm-text-field--over-limit`), `<textarea>` row auto-grow fallback when `field-sizing: content` is unsupported, and face click delegation to focus the input. |
| `<surface-card>` | `SurfaceCardElement` | `sm-card-host` | Toggles `.sm-card--pressing` on pointer press and `Enter`/`Space` for `.sm-card--press` and `.sm-card--link` without interfering with nested interactive controls. |
| `<surface-checkbox>` | `SurfaceCheckboxElement` | `sm-checkbox-host` | Syncs IDL `input.indeterminate = true` from `data-sm-indeterminate="true"` and clears mixed state (`indeterminate`, `data-sm-indeterminate`, `aria-checked="mixed"`, `.sm-checkbox--indeterminate`) on `change`. |
| `<surface-dialog>` | `SurfaceDialogElement` | `sm-dialog-host` | A server-rendered open dialog becomes modal. A dialog that opens focuses its `autofocus` element, else its first control, and marks a text that does not scroll with `data-sm-fits`. Opens `<dialog>` via `showModal()` on `[data-sm-dialog-open="<id>"]` clicks, closes on `[data-sm-dialog-close]`, backdrop clicks (unless `data-sm-close-on-backdrop="false"`), and `Escape` (yielding to open inner overlays via Escape layer isolation), and restores focus to the trigger on `close`. A close link is also followed ([links in overlays](../md3-ux-contract.md#links-in-overlays-issue-553)). |
| `<surface-menu>` | `SurfaceMenuElement` | `sm-menu-host` | Wires `aria-controls`, `aria-haspopup="menu"`, and `aria-expanded`; roving `tabindex` (`ArrowDown`/`ArrowUp`/`Home`/`End`), **500ms typeahead**, **viewport collision flip** (`data-sm-placement`), Escape layer isolation, outside-click dismissal, and mandatory focus restoration to trigger. |
| `<surface-tabs>` | `SurfaceTabsElement` | `sm-tabs-host` | Roving `tabindex` tab switching on click and RTL-aware `ArrowLeft`/`ArrowRight`/`Home`/`End`; updates `aria-selected`, `tabindex`, `.sm-tabs__tab--active`, panel `hidden`, and dispatches bubbling `change` on `.sm-tabs`. |
| `<surface-table>` | `SurfaceTableElement` | `sm-table-host` | Syncs `[data-sm-select-all]` checkbox (`checked` / `indeterminate`) with enabled `tbody [data-sm-row-select]` checkboxes, keeps row `.sm-table__row--selected` and `aria-selected` in sync. ArrowUp, ArrowDown, Home and End move between the row checkboxes; with `data-sm-grid` it makes the table a grid with one Tab stop ([rules](table.md#behavior-and-keyboard-rules-issue-509)). |
| `<surface-drawer>` | `SurfaceDrawerElement` | `sm-drawer-host` | Handles `[data-sm-drawer-toggle="<id>"]` (`aria-expanded`, `aria-controls`), `[data-sm-drawer-close]` (including modal scrim), opens a modal `<dialog>` drawer with `showModal()` (also a server-open one), `Escape` (yielding to inner overlays), keeps `.sm-drawer--open` / `data-sm-open` and the dialog the same, and focus restore. A destination of a modal drawer closes it, unless it has `data-sm-drawer-keep-open`; a close link is also followed ([links in overlays](../md3-ux-contract.md#links-in-overlays-issue-553)). |
| `<surface-snackbar>` | `SurfaceSnackbarElement` | `sm-snackbar-host` | Dismisses on `[data-sm-snackbar-dismiss]` click or `data-sm-timeout-ms` timer (pausing on `pointerenter`/`focusin` and resuming on `pointerleave`/`focusout`), sets `hidden`, removes `.sm-snackbar--open`, and dispatches `close`. |

### Extended elements (Phase 3C — 40-family parity)

| Tag | Class | Host class | Progressive behavior (JS on) |
| --- | --- | --- | --- |
| `<surface-icon-button>` | `SurfaceIconButtonElement` | `sm-icon-button-host` | Press corner morph (`.sm-icon-button--pressing`) and client-managed `aria-pressed` / selected-icon toggle. |
| `<surface-segmented-button>` | `SurfaceSegmentedButtonElement` | `sm-segmented-button-host` | Roving `tabindex`, RTL-aware `ArrowLeft`/`ArrowRight`/`Home`/`End`, single (`aria-checked`) or multi (`aria-pressed`) selection + checkmark sync + `change` event. |
| `<surface-button-group>` | `SurfaceButtonGroupElement` | `sm-button-group-host` | Roving `tabindex`, `ArrowLeft`/`ArrowRight`/`Home`/`End`, connected Expressive press/selection corner morph. Single-select also clears a disabled item that was selected on the server. |
| `<surface-split-button>` | `SurfaceSplitButtonElement` | `sm-split-button-host` | Trailing disclosure toggle with full `<surface-menu>` UX (roving `tabindex`, 500ms typeahead, viewport collision flip, Escape isolation, focus restore). |
| `<surface-fab-menu>` | `SurfaceFabMenuElement` | `sm-fab-menu-host` | Expands floating action list, swaps the toggle icon (the name stays), `ArrowUp`/`ArrowDown`/`Home`/`End` + typeahead, viewport flip, `Escape` focus restore. |
| `<surface-slider>` | `SurfaceSliderElement` | `sm-slider-host` | Syncs the floating `<output>` value bubble and `aria-valuetext` on `input` and form reset, manages active/dragging classes and discrete stop states without inline styles. |
| `<surface-scroll-field>` | `SurfaceScrollFieldElement` | `sm-scroll-field-host` | Scroll-snap wheel selection, step buttons with optional `looping` (a value of `0` steps normally, no `min` or `max` means unbounded, and decimal steps do not drift), a click on a column row, bidirectional sync with native `<input>` / `<select>`. |
| `<surface-search>` | `SurfaceSearchElement` | `sm-search-host` | WAI-ARIA combobox: client suggestion filtering, clear button visibility, `ArrowDown`/`ArrowUp` `aria-activedescendant`, `Enter` select, two-stage `Escape` (close listbox first), listbox closes on focus out. Clicking a link or button inside a suggestion runs its native activation once (no second `.click()`). |
| `<surface-sheet>` | `SurfaceSheetElement` | `sm-sheet-host` | Bottom & Side sheet controller: `showModal()` focus trap for modal sheets (a server-rendered open modal sheet becomes modal; the first focus is `autofocus`, else the first control), standard sheet toggle, backdrop/Escape close with layer isolation, trigger focus restore. A close link is also followed. |
| `<surface-carousel>` | `SurfaceCarouselElement` | `sm-carousel-host` | Roving `tabindex` across slides, RTL-aware `ArrowLeft`/`ArrowRight`/`Home`/`End`/`PageUp`/`PageDown` and prev/next scroll-snap alignment (`prefers-reduced-motion` aware); a manual scroll or swipe updates the active slide. |
| `<surface-list>` | `SurfaceListElement` | `sm-list-host` | Roving `tabindex` for interactive/selectable lists (`ArrowDown`/`ArrowUp`/`Home`/`End`), selection toggle (a click on an inner action control does not toggle the row), and `ArrowRight`/`ArrowLeft` inline disclosure expansion. |
| `<surface-tooltip>` | `SurfaceTooltipElement` | `sm-tooltip-host` | `@media (hover: hover)` hover delay (`500ms`) + immediate display on keyboard (`:focus-visible`) focus only, WCAG 1.4.13 hoverable Rich popup, RTL-aware viewport flip (`data-sm-placement`; `start`/`end` are logical), the popup kept inside the window sideways, isolated `Escape` dismiss. Before the element is defined, a plain tooltip shows on `:focus-visible` through CSS alone. |
| `<surface-toolbar>` | `SurfaceToolbarElement` | `sm-toolbar-host` | WAI-ARIA toolbar roving `tabindex` (`ArrowLeft`/`ArrowRight` horizontal or `ArrowUp`/`ArrowDown` vertical, `Home`/`End`, skipping disabled and hidden controls). Text inputs keep their caret keys, a key a nested control already handled (`defaultPrevented`) is ignored, and a nested segmented button, button group, radio group, tab list or listbox counts as one stop. |
| `<surface-date-picker>` | `SurfaceDatePickerElement` | `sm-date-picker-host` | 2D calendar grid roving `tabindex` (`±1 day`, `±1 week`, `Home`/`End`, `PageUp`/`PageDown` month/year), single & range selection, docked viewport flip, modal focus trap & restore (a server-rendered open modal picker becomes modal). The tab stop is always an enabled day (the SSR fallback); `aria-selected` is on the gridcell and each day button names its full date. It marks the browser's today, follows its month when there is no value and no `display_month`, and shows a year grid behind the month title. With `confirm(true)` it keeps a draft until OK and has an input mode. Month titles and day names follow an explicit `lang` on the picker or an ancestor (`Intl.DateTimeFormat`), else English like the server render. The docked picker closes when focus leaves it. |
| `<surface-time-picker>` | `SurfaceTimePickerElement` | `sm-time-picker-host` | Hides the native input to the eye and keeps the fields in step with it. Hour/minute spinbutton stepping (`ArrowUp`/`ArrowDown`, `Home`/`End`), unit switching (`ArrowLeft`/`ArrowRight`, also to AM/PM), auto-advance numeric input, the message of an invalid time, every keystroke kept in the named `<input type="time">` and committed (`change`) on field `change`/`blur`, and the dial: one `slider` for the hour or the minute, by pointer or keys. The columns of the scroll mode pick by wheel, touch, drag or a press. |

Selection controls `<surface-switch>` (`sm-switch-host`), `<surface-radio>`
(`sm-radio-host`), and `<surface-select>` (`sm-select-host`) render Light-DOM
host wrappers for consistent layout and styling. They rely purely on native
HTML form controls and CSS and need no JS class in `surface-elements.js`.
Pure structural or passive components (`divider`, `badge`, `banner`, `fab`,
`extended_fab`, `top_app_bar`, `nav_bar`, `nav_rail`, `app_scaffold`,
`progress_indicator`, `loading_indicator`) likewise require no custom element
controller.

## Content that the application replaces (issue 549)

An application may put new server HTML into a page, as htmx does. It may replace
the host element, the `innerHTML` of the host, or the part inside that has the
`id`. The host finds the new part and starts again on it.

Each host element has a list of its parts, `static parts`. These are the nodes
that hold its listeners. The base class watches the nodes below the host. When a
part of the list is another node than before, it calls `unmount()` and then
`mount(signal, true)`. A change of anything else, for example a new menu item,
does not start the element again. The old listeners and observers end with their
signal.

Without this rule these elements lost their behavior when the part was replaced:

| Element | Parts that hold listeners or state |
| --- | --- |
| Button, icon button, card, checkbox | The control, and the link of a card |
| Text field | The field, the input, the counter, the visible face |
| Slider | The slider, the input, the bubble, the stops |
| Search | The search, the input, the clear button, the list of suggestions |
| Menu, split button, FAB menu | The container, the trigger, the menu |
| Tabs | The container, the tab list |
| Segmented button, button group, toolbar, list | The container |
| Carousel | The container, the track, the two buttons |
| Table | The region, the table, the checkbox that selects all rows |
| Tooltip | The container, the trigger and its control, the popup |
| Dialog, sheet, drawer | The overlay; also the surface of a dialog and a sheet, and the content of a dialog |
| Snackbar | The snackbar |

The scroll field, the date picker and the time picker had this rule already, with
a check of their own.

The state comes from the new HTML: the open state, the selection and the value.

- A snackbar starts its time again.
- A carousel starts at the slide that has `tabindex="0"`.
- A search whose list is replaced shows the open state of the new list, and no
  suggestion is active. A list that stayed open keeps its active suggestion.
- A tooltip that was open for a trigger that is gone closes. A tooltip that
  waited to open still opens if the pointer is on its trigger.
- A tooltip and a split button keep the side that the server wrote as their
  preferred side, also after they flipped. A `data-sm-placement` that differs
  from what the script wrote last, for example from the application or a morph,
  is the new preferred side.
- A new tab list decides which panel shows. A new counter of a text field shows
  the count of the field.
- New slides in a carousel need no new start: the buttons and keys follow them.
  If all slides are new, the track scrolls to the one with `tabindex="0"`.
- A dialog, sheet or drawer that `close()` closed gives the focus back and says
  it is closed, also when its host is emptied in the same task.

### Focus after a replacement

The browser drops the focus of a node that leaves the page. In an overlay the
element puts it back, if the focus was inside and nothing else has it now:

| Element | Where the focus goes |
| --- | --- |
| Dialog, sheet, drawer that is open | As when it opens: `autofocus`, else the current destination of a drawer, else the first control, else the dialog |
| Dialog, sheet, drawer that is now closed, or an emptied host | The control that opened it, if it is still in the page |
| Menu, split button, FAB menu that is open | The item with the Tab stop |
| Menu, split button, FAB menu that is closed | The trigger |
| The leading button of a split button | The new leading button |
| An emptied menu inside an open dialog, sheet or drawer | As for that overlay when it opens |

A control with the same `id` as the one that had the focus goes before all of
these, if it can take the focus. The rule also holds when only the content or the
items are replaced. A box of an overlay that stayed keeps its scroll position.
An element inside another one, such as a menu in a dialog,
takes care of its own focus first.

This happens in a microtask. An application that sets the focus itself in the
same task keeps it.

Outside of an overlay the focus is lost, as with any change of the page. The
group still has one Tab stop.

## Browser tests for `surface-elements.js` in CI (issue #446)

`scripts/elements-js-probe.mjs` drives Chrome over CDP with trusted key and
mouse input. It loads `surface-elements.js` and `surface-material.css` and fails
(exit 1) when an element check fails. It also compares the computed style of
the HTML slider, the wavy progress and the time picker with the Canvas sizes,
in light and dark.

- CI runs it in the `browser-e2e` job, after `setup-chrome`, with `CHROME` set
  to that Chrome binary.
- `scripts/check.sh` runs it when `CHROME` is set or the macOS Chrome app
  exists. Otherwise it prints `did not run`. A skipped probe is not evidence.
