# HTML Feedback (Chip, Badge, Snackbar, Banner)

Status: implemented. Read the [shared design](../material-web.md) and
[Web Components](web-components.md) first.

This family covers four status and feedback components in
[`feedback.rs`](../../crates/surface-material-html/src/feedback.rs):
`chip` / `chip_group`, `badge`, `snackbar`, and `banner`.

---

## Chip and Chip Group

- Builders:
  - `chip<H: Host>(options: ChipOptions<'_, H>) -> Option<Node<H>>`
  - `chip_group<H: Host>(options: ChipGroupOptions<'_, H>) -> Option<Node<H>>`
- `ChipKind`: `Assist` (default), `Filter`, `Input`, `Suggestion`
- `ChipAction<H>`: `None` (`<span>`), `Link(Href)` (`<a>`), `Submit(SubmitAction)` (`<button type="submit">`), `Command(H::Handler)` (`<button type="button">`)
- `ChipRemoveAction<H>`: `Submit(SubmitAction)` or `Command(H::Handler)`

### `ChipOptions<'a, H>`

| Option | Default | Notes |
| --- | --- | --- |
| `id`, `label` | Required | Valid ID; non-blank label |
| `kind` | `Assist` | `.sm-chip--assist` / `--filter` / `--input` / `--suggestion` |
| `selected` | `false` | Adds `.sm-chip--selected`; for `Filter` chips, renders `MaterialSymbol::Check` (`.sm-chip__check`) and sets `aria-pressed` on button actions |
| `disabled` | `false` | Adds `.sm-chip--disabled`, `disabled` on buttons, or `role="link" aria-disabled="true"` (without `href`) on links |
| `icon` | `None` | Leading `.sm-chip__icon` (replaced by check icon when `Filter` + `selected`) |
| `action` | `ChipAction::None` | Primary chip element |
| `remove` | `None` | Adds sibling `<button class="sm-chip__remove">` inside a `<span class="sm-chip sm-chip--removable">` wrapper so controls are never nested |
| `remove_label` | `None` | `aria-label` for remove button; defaults to `"Remove {label}"` |
| `data_attrs` | `[]` | Validated `data-*` on root chip element |

### `ChipGroupOptions<'a, H>`

- Required: valid `id`, non-blank `label`. Optional: `chips` (`Vec<H::Slot>`), `data_attrs`.
- Emits `<div id class="sm-chip-group" role="group" aria-label="{label}">`.

### Material rules

Right-to-left and forced colors, the target of [issue 508](https://github.com/chrischeng-c4/surface/issues/508). The [shared rules](../md3-ux-contract.md#shared-rules-for-html-components) apply; they also explain the source names. "Met" rows hold in headless Chrome on 2026-12-20; the style check does not guard them yet. "Planned" rows are not met by the code yet.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Right-to-left | Order and icon sides mirror | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Selected, forced colors | `Highlight` edge and check mark | Platform | Met |
| Disabled, forced colors | `GrayText` label and edge, selected or not | Platform | Planned |

---

## Badge

- Builder: `badge<H: Host>(options: BadgeOptions<'_>) -> Option<Node<H>>`
- `BadgeKind<'a>`: `Dot` (`.sm-badge--dot`) or `Label(&'a str)` (`.sm-badge--label`; returns `None` if blank)
- `BadgeOptions<'a>`: `BadgeOptions::dot()` or `BadgeOptions::label(text)`, optional `.accessible_name(name)`, `data_attrs`.
- Emits `<span class="sm-badge ...">`. A dot badge without `accessible_name` sets `aria-hidden="true"`; when `accessible_name` is non-blank, both dot and label badges emit `aria-label`.

### Material rules

Right-to-left and forced colors, the target of [issue 508](https://github.com/chrischeng-c4/surface/issues/508). The [shared rules](../md3-ux-contract.md#shared-rules-for-html-components) apply; they also explain the source names. "Met" rows hold in headless Chrome on 2026-12-20; the style check does not guard them yet. "Planned" rows are not met by the code yet.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Right-to-left, position | The badge sits at the top left of its icon | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Right-to-left, label | A count such as "999+" keeps its order | Unicode bidirectional algorithm; the label sets its own direction | Planned |
| Forced colors | A badge has an edge, also on a navigation icon, and does not cut the icon | Platform | Met for `badge`; planned for the navigation badges |

---

## Snackbar (`<surface-snackbar>`)

- Builder: `snackbar<H: Host>(options: SnackbarOptions<'_, H>) -> Option<Node<H>>`
- Host wrapper: `<surface-snackbar class="sm-snackbar-host">`

| Option | Default | Notes |
| --- | --- | --- |
| `id`, `message` | Required | Valid ID; non-blank message |
| `open` | `true` | Adds `.sm-snackbar--open`; when `false`, sets `hidden` |
| `action` | `None` | Optional slot in `.sm-snackbar__action` |
| `dismissible` | `false` | Adds `<button type="button" class="sm-snackbar__dismiss" data-sm-snackbar-dismiss>` with `MaterialSymbol::Close` |
| `dismiss_label` | `"Dismiss"` | `aria-label` on dismiss button |
| `timeout_ms` | `None` | When `> 0`, emits `data-sm-timeout-ms="{ms}"` |
| `on_close` | `None` | Attaches `Event::Close` handler to `.sm-snackbar` |
| `data_attrs` | `[]` | Validated `data-*` on `.sm-snackbar` |

- Emits `<div id class="sm-snackbar ..." role="status" aria-live="polite" aria-atomic="true">` with `<span class="sm-snackbar__message">`, optional `.sm-snackbar__action`, and optional `.sm-snackbar__dismiss`.

### Material rules

Target for [issue 505](https://github.com/chrischeng-c4/surface/issues/505). The [shared rules](../md3-ux-contract.md#shared-rules-for-html-components) apply too; they also explain the source names. "Met" rows hold today. The computed style check in [verification](../verification.md#html-computed-style-check) guards every row.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Action label | `inverse-primary`, Label Large, for a button or a link in `.sm-snackbar__action`; its state layers use the same color. At least 4.5:1 in light and dark | `SnackbarTokens` ActionLabelText | Met |
| Action focus ring | `inverse-primary`, as on the dismiss button | Canvas | Met |
| Container and message | `inverse-surface`, `inverse-on-surface`, corner 4 | `SnackbarTokens` | Met |
| Forced colors | Action and message use system colors | Canvas | Met; guard only |

---

## Banner

- Builder: `banner<H: Host>(options: BannerOptions<'_, H>) -> Option<Node<H>>`
- `BannerSeverity`: `Info` (default), `Success`, `Warning`, `Error`

| Severity | Class | Default `role` | Default icon |
| --- | --- | --- | --- |
| `Info` | `sm-banner--info` | `status` | `MaterialSymbol::Info` |
| `Success` | `sm-banner--success` | `status` | `MaterialSymbol::CheckCircle` |
| `Warning` | `sm-banner--warning` | `alert` | `MaterialSymbol::Warning` |
| `Error` | `sm-banner--error` | `alert` | `MaterialSymbol::Error` |

| Option | Default | Notes |
| --- | --- | --- |
| `id`, `message` | Required | Valid ID; non-blank message |
| `title` | `None` | Optional `<p class="sm-banner__title">` inside `.sm-banner__content` |
| `severity` | `Info` | Sets color modifier, default role, and default icon |
| `role` | `None` | Optional override; only `"alert"` or `"status"` is accepted (others return `None`) |
| `icon`, `show_icon` | `None`, `true` | Custom icon or disable icon with `.show_icon(false)` |
| `actions` | `[]` | Optional slots in `.sm-banner__actions` |
| `data_attrs` | `[]` | Validated `data-*` on `.sm-banner` |

### Material rules

Right-to-left and forced colors, the target of [issue 508](https://github.com/chrischeng-c4/surface/issues/508). The [shared rules](../md3-ux-contract.md#shared-rules-for-html-components) apply; they also explain the source names. "Met" rows hold in headless Chrome on 2026-12-20; the style check does not guard them yet. "Planned" rows are not met by the code yet.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Right-to-left | Icon, text, actions and the accent bar mirror | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Forced colors | `CanvasText` edge; the icon shows the severity | Platform | Met |
| No icon, forced colors | The severity color is gone; the title and message carry it | Platform | Stays: the system palette has no severity colors |

## Behavior

| Mode | Behavior |
| --- | --- |
| JavaScript off | Chips (link/submit/remove-submit), badges, open snackbars, and banners render and submit natively with full ARIA live-region semantics. |
| JavaScript on (`<surface-snackbar>`) | Clicking `[data-sm-snackbar-dismiss]` or letting `data-sm-timeout-ms` elapse sets `hidden`, removes `.sm-snackbar--open`, and dispatches `close` on `.sm-snackbar`. The auto-dismiss timer pauses on `pointerenter`/`focusin` and restarts on `pointerleave`/`focusout`. |
