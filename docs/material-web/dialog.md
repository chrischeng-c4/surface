# HTML Dialog

Status: implemented. Read the [shared design](../material-web.md) and
[Web Components](web-components.md) first.

A dialog presents a modal decision or focused content using the native HTML
`<dialog>` element. Source:
[`dialog.rs`](../../crates/surface-material-html/src/dialog.rs).

## Types and builder

- Builder: `dialog<H: Host>(options: DialogOptions<'_, H>) -> Option<Node<H>>`
- Host wrapper: `<surface-dialog class="sm-dialog-host" data-sm-dialog-id="{id}">`
- `DialogOptions<'a, H>` (`#[non_exhaustive]`):

| Option | Default | Notes |
| --- | --- | --- |
| `id` | Required | Valid HTML ID; referenced by trigger `data-sm-dialog-open="{id}"` |
| `headline` | Required | Non-blank `<h2>` title (`id="{id}-headline"`) |
| `open` | `false` | Renders native `open` attribute for SSR-open dialogs |
| `icon` | `None` | Optional hero icon; centers header with `.sm-dialog__header--centered` |
| `supporting_text` | `None` | Optional `<p id="{id}-supporting">` linked by `aria-describedby` |
| `body` | `None` | Optional `H::Slot` rendered in `.sm-dialog__body` |
| `actions` | `[]` | Action slots rendered in `.sm-dialog__actions` |
| `close_on_backdrop` | `true` | When `false`, sets `data-sm-close-on-backdrop="false"` |
| `on_close` | `None` | Attaches `Event::Close` handler to `<dialog>` |
| `data_attrs` | `[]` | Validated `data-*` attributes on `<dialog>` |

Returns `None` for an invalid `id`, blank `headline`, or invalid `data-*`
attributes.

## HTML structure

```html
<surface-dialog class="sm-dialog-host" data-sm-dialog-id="confirm-delete">
  <dialog id="confirm-delete" class="sm-dialog"
          aria-labelledby="confirm-delete-headline"
          aria-describedby="confirm-delete-supporting">
    <div class="sm-dialog__surface">
      <div class="sm-dialog__header">
        <h2 id="confirm-delete-headline" class="sm-dialog__headline">Delete item?</h2>
      </div>
      <div class="sm-dialog__content">
        <p id="confirm-delete-supporting" class="sm-dialog__supporting">This cannot be undone.</p>
        <div class="sm-dialog__body"><!-- optional body slot --></div>
      </div>
      <div class="sm-dialog__actions"><!-- optional action slots --></div>
    </div>
  </dialog>
</surface-dialog>
```

## Declarative hooks

- **Open trigger:** any enabled control on the page with `data-sm-dialog-open="{id}"`.
- **Close trigger:** any element inside `<surface-dialog>` with `data-sm-dialog-close` (optional attribute value becomes the dialog `returnValue`, defaulting to `"dismiss"`). On an `<a href>` the browser also follows the link.
- **Nested hosts (issue 617):** from `v0.22.0` on, a close control belongs to the nearest `<surface-dialog>` whose `<dialog class="sm-dialog">` holds it or is open. In a dialog written inside another one it closes only the inner dialog. So a button beside the dialog in its host closes that dialog while it is open (also after `show()`). Once it is closed, the button belongs to the host around it, if any. If no host qualifies, it belongs to the nearest one that has a dialog. The name of the attribute says the kind: `data-sm-dialog-close` in a sheet or drawer inside a dialog closes that dialog, and a modal sheet or drawer with it. A standard sheet or drawer stays as it was. The other kinds do not answer it.
- **Disable backdrop close:** `close_on_backdrop(false)` writes `data-sm-close-on-backdrop="false"`.

## Classes

| Class | Use |
| --- | --- |
| `sm-dialog-host` | `<surface-dialog>` custom element host |
| `sm-dialog` | Native `<dialog>` element |
| `sm-dialog__surface` | Elevated Material container |
| `sm-dialog__header`, `--centered` | Header wrapper (centered when `icon` is present) |
| `sm-dialog__icon`, `__headline`, `__content`, `__supporting`, `__body`, `__actions` | Dialog parts |

## Usage

A dialog presents a modal decision or focused content. It uses the native HTML
`<dialog>` element.

| Mode | Behavior |
| --- | --- |
| JavaScript off | A server-rendered `open(true)` dialog displays in place. Forms inside the dialog with `method="dialog"` or normal `action` submit natively. |
| JavaScript on (`<surface-dialog>`) | A server-rendered `open(true)` dialog becomes modal (`showModal()`), with no `close` event. Clicking `[data-sm-dialog-open="{id}"]` calls `dialog.showModal()` and records the trigger element. Clicking `[data-sm-dialog-close]`, clicking outside `.sm-dialog__surface` (unless `data-sm-close-on-backdrop="false"`), or pressing `Escape` calls `dialog.close(...)`. On the `close` event, focus returns to the opening trigger if still connected. A link that closes the dialog is also followed: see [links in overlays](../md3-ux-contract.md#links-in-overlays-issue-553). |

## Accessibility

- Uses native `<dialog>` with `aria-labelledby="{id}-headline"`.
- When `supporting_text` is non-blank, adds `aria-describedby="{id}-supporting"`.
- Modal top-layer and focus trapping come from native `dialog.showModal()`.
- `Escape` closes the dialog, also with `close_on_backdrop(false)`.

## Behavior and keyboard rules (issue 509)

The [shared rules](../md3-ux-contract.md#behavior-and-keyboard-issue-509)
apply.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Page behind | It does not scroll while the dialog is modal | [Page lock](../md3-ux-contract.md#page-lock-behind-a-modal) | Met |
| Layers | The scrim covers the other layers of the page, also a snackbar | [Modals cover the page layers](../consuming.md#modals-cover-the-page-layers) | Met |
| Trigger | No `aria-haspopup` is added to the application's trigger | ARIA `aria-haspopup` | Met |
| Links | A close link closes the dialog and the browser follows it. A click that opens somewhere else leaves it open | [Links in overlays](../md3-ux-contract.md#links-in-overlays-issue-553) | Met |
| Opened by the application | A written `open` becomes modal, as with a trigger. `show()` stays in place | [Changes of a host](../material-web.md#changes-of-a-host-issue-577); owner, 2026-12-24 | Met |
| Two dialogs | They stack. The one opened last is on top, and Escape closes only that one | [Changes of a host](../material-web.md#changes-of-a-host-issue-577); owner, 2026-12-24 | Met |

## Material rules

Target for [issue 505](https://github.com/chrischeng-c4/surface/issues/505). The [shared rules](../md3-ux-contract.md#shared-rules-for-html-components) apply too; they also explain the source names. "Met" rows hold today. The computed style check in [verification](../verification.md#html-computed-style-check) guards every row.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Container | `surface-container-high`, corner 28 (`dialog::CORNER_RADIUS`), width 280 to 560 (`MIN_WIDTH`, `MAX_WIDTH`), padding 24 (`PADDING`) | `DialogTokens`, Compose `AlertDialog` | Met |
| Type and color | Headline: Headline Small, `on-surface`. Text: Body Medium, `on-surface-variant`. Icon 24, `secondary`. Actions: Label Large, `primary` | `DialogTokens` | Met |
| Modal when the server renders it open | With `<surface-dialog>`, a dialog rendered with `open(true)` becomes modal (`showModal()`): backdrop, focus inside, Escape, inert page. It fires no `close` event while it does so | [Contract, pillar 5](../md3-ux-contract.md#modal-focus-trap--mandatory-focus-restoration); canvas | Met |
| First focus | The element with `autofocus`, else the first control, also when the server renders the dialog open. It does not scroll the start of the text out of view. The scroll box takes it only when there is no control; Tab still reaches it, with a ring, when it holds no control | [Contract, pillar 5](../md3-ux-contract.md#modal-focus-trap--mandatory-focus-restoration) | Met |
| Popups and rings | While the text fits, `<surface-dialog>` marks it `data-sm-fits` and nothing is clipped. A menu or tooltip of an action shows outside the dialog. In a text that scrolls, a popup flips to the side with room | Shared rule | Met |
| Scrolling | Only the supporting text and body scroll. Headline, icon and actions stay in view. A scroll bar has 16 to the end of the text, and the text does not move | Compose `AlertDialog` | Met |
| Long text | A word longer than the line breaks. No sideways scroll. Actions wrap to more rows | Shared rule | Met |
| Right-to-left | Header, text and action order mirror | Canvas | Met; guard only |
| Forced colors | Edge 2 in `CanvasText`, no shadow | Canvas `basic_dialog.rs` | Met |
| Exit motion | The surface and the backdrop fade out (effects fast). None under reduced motion. A browser without `transition-behavior: allow-discrete` closes at once | Canvas moving dialog | Met |
| Narrow window | 16 from each side at 390 wide | Canvas | Met; guard only |

### Markup change

Since issue 505 the builder wraps the supporting text and the body in
one `<div class="sm-dialog__content">`, which scrolls. No wrapper is written
when both are empty. Builder and option names stay. The change can be seen by
CSS or tests that select `.sm-dialog__surface > .sm-dialog__body` or
`> .sm-dialog__supporting`, and by a renderer that compares the node tree.

A page that uses `open(true)` and `<surface-dialog>` will see a modal dialog
with a backdrop, where it saw an in-place box. Without JavaScript nothing
changes. A dialog that must stay in place is not a dialog; use a card.

### Differences that stay

- In a text that scrolls, a popup larger than the room on both sides is clipped by the scroll box; scrolling shows the rest.
- A first control far down a long text takes the focus but stays below the fold, so that the start of the text stays in view.
- A browser that does not make a scroll box keyboard-focusable reaches a text without controls only with a pointer.
- No `alertdialog` role. The canvas has an option for it. A new option is not part of issue 505.
