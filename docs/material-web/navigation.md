# HTML Navigation (Top App Bar, Rail, Drawer, App Scaffold)

Status: implemented. Read the [shared design](../material-web.md) and
[Web Components](web-components.md) first.

This family provides four layout and navigation components in
[`navigation.rs`](../../crates/surface-material-html/src/navigation.rs):
`top_app_bar`, `nav_rail`, `nav_drawer`, and `app_scaffold`, sharing
`NavDestination`.

---

## Shared type: `NavDestination<'a>`

| Option | Default | Notes |
| --- | --- | --- |
| `id`, `label`, `href`, `icon` | Required | Valid ID; non-blank label; validated `Href` |
| `active_icon` | `None` | Replaces `icon` when `active` is `true` |
| `active` | `false` | Adds `--active` class and `aria-current="page"` |
| `badge` | `None` | `Some("")` (via `.badge_dot()`) renders a dot in `nav_rail`; `Some("3")` renders a label badge |
| `disabled` | `false` | Omits `href`, sets `role="link"` and `aria-disabled="true"` |
| `data_attrs` | `[]` | Validated `data-*` on `<a>` |

---

## Top App Bar

- Builder: `top_app_bar<H: Host>(options: TopAppBarOptions<'_, H>) -> Option<Node<H>>`
- `TopAppBarAppearance`: `Small` (default), `CenterAligned`, `Medium`, `Large`

| Option | Default | Notes |
| --- | --- | --- |
| `id`, `title` | Required | Valid ID; non-blank title |
| `heading_level` | `1` | Must be in `1..=6` (`<h1>`..`<h6>`) |
| `appearance` | `Small` | `.sm-app-bar--small` / `--center-aligned` / `--medium` / `--large` |
| `elevated` | `false` | Adds `.sm-app-bar--elevated` |
| `leading` | `None` | Optional slot in `.sm-app-bar__leading` (for example a drawer toggle button) |
| `actions` | `[]` | Optional slots in `.sm-app-bar__actions` |
| `data_attrs` | `[]` | Validated `data-*` on `<header>` |

Emits `<header id class="sm-app-bar ...">` with optional `.sm-app-bar__leading`,
`<hN class="sm-app-bar__title">`, and optional `.sm-app-bar__actions`.

### Material rules

See [right-to-left and forced colors](../md3-ux-contract.md#right-to-left-and-forced-colors-issue-508) for the target, the source names and the states.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Gap between actions | 8 between the 40 px buttons. `app_bar::ACTION_GAP` is 0: it is the space between the 48 px touch targets, and two targets side by side show their buttons 8 apart ([issue 581](https://github.com/chrischeng-c4/surface/issues/581)) | `AppBarTokens.IconButtonSpace`. Its meaning is inferred from the layout of Compose, which puts the targets side by side; no definition of the token was found | Met |
| Right-to-left | Leading, title and actions mirror | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Back arrow, right-to-left | `ArrowBack` is a [mirrored symbol](../md3-ux-contract.md#right-to-left-and-forced-colors-issue-508), so it points right, also when the caller passes it | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Forced colors | `CanvasText` bottom edge | Platform | Met |

---

## Navigation Rail

- Builder: `nav_rail<H: Host>(options: NavRailOptions<'_, H>) -> Option<Node<H>>`
- Options: `id`, `label` (`aria-label`), `header` (optional slot), `destinations` (must be non-empty), `footer` (optional slot), `data_attrs`.
- Emits `<nav id class="sm-nav-rail" aria-label>` containing optional `.sm-nav-rail__header`, `<ul class="sm-nav-rail__list">` -> `<li class="sm-nav-rail__item">` -> `<a class="sm-nav-rail__link">` (with `.sm-nav-rail__indicator`, `.sm-nav-rail__icon`, optional `.sm-nav-rail__badge--dot` or `--label`, and `.sm-nav-rail__label`), and optional `.sm-nav-rail__footer`.

### Material rules

See [right-to-left and forced colors](../md3-ux-contract.md#right-to-left-and-forced-colors-issue-508) for the target, the source names and the states.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Gap between destinations | 4 ([issue 581](https://github.com/chrischeng-c4/surface/issues/581); it was 12) | `NavigationRailCollapsedTokens.ItemVerticalSpace` | Met |
| Right-to-left | The rail is on the right | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Active, forced colors | `Highlight` edge on the indicator | Platform | Met |
| Link items, forced colors | Icon and label use `LinkText`. This is the platform rule for links and stays | Platform | Met |
| Disabled, forced colors | `GrayText` icon and label | Platform | Met |
| Badge, forced colors | Has an edge and does not cut the icon | Platform | Met |

---

## Navigation Drawer (`<surface-drawer>`)

- Builder: `nav_drawer<H: Host>(options: NavDrawerOptions<'_, H>) -> Option<Node<H>>`
- Host wrapper: `<surface-drawer class="sm-drawer-host" data-sm-drawer-id="{id}">`
- `NavDrawerKind`: `Standard` (default, `.sm-drawer--standard`), `Modal` (`.sm-drawer--modal`)
- `NavDrawerSection<'a>`: optional `heading` (`.sm-drawer__section-heading`) and non-empty `destinations` (`Vec<NavDestination<'a>>`).

| Option | Default | Notes |
| --- | --- | --- |
| `id`, `label` | Required | Valid ID; non-blank `aria-label`, on `<nav>` for a standard drawer and on the `<dialog>` for a modal one |
| `kind` | `Standard` | `NavDrawerOptions::modal(id, label)` creates a closed `Modal` drawer |
| `open` | `true` (`Standard`), `false` (`modal`) | Adds `.sm-drawer--open` and `data-sm-open="true"|"false"` |
| `header`, `footer` | `None` | Optional slots in `.sm-drawer__header` / `.sm-drawer__footer` |
| `sections` | `[]` | Must be non-empty; sections are separated by `<hr class="sm-drawer__divider">` |
| `data_attrs` | `[]` | Validated `data-*` on `.sm-drawer` |

- A modal drawer is a `<dialog id="{id}" class="sm-drawer sm-drawer--modal" aria-label="{label}">`, with `open` when the server renders it open. A standard drawer is a `div`.
- A modal drawer holds `<div class="sm-drawer__scrim" data-sm-drawer-close aria-hidden="true">` and `<nav class="sm-drawer__panel">`, which has no `aria-label`: the name is given once.
- External toggle buttons use `data-sm-drawer-toggle="{id}"`; close controls inside the drawer use `data-sm-drawer-close`. From `v0.22.0` on, a close control, the scrim included, belongs to the nearest `<surface-drawer>` whose drawer holds it or is open (else to the nearest one that has a drawer). A button beside the drawer closes it while it is open; once it is closed, the button closes the drawer around the host, if any. So a drawer inside a drawer closes alone (issue 617). A destination is not a close control: it closes each modal drawer around it. In a modal drawer, a link with `data-sm-drawer-close` closes it and the browser follows the link; a destination (`.sm-drawer__link`) closes it too. In a standard drawer the script prevents the default action of a close control, so such a link does not navigate. See [links in overlays](../md3-ux-contract.md#links-in-overlays-issue-553).
- Drawer links use `.sm-drawer__link` (`--active`, `--disabled`), `.sm-drawer__icon`, `.sm-drawer__label`, and optional non-empty `.sm-drawer__badge`.

### Material rules

See [right-to-left and forced colors](../md3-ux-contract.md#right-to-left-and-forced-colors-issue-508) for the target, the source names and the states.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Right-to-left | Standard and modal drawers open from the right | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Active, forced colors | `Highlight` edge | Platform | Met |
| Link items, forced colors | Icon and label use `LinkText`. This is the platform rule for links and stays | Platform | Met |
| Disabled, forced colors | `GrayText` icon and label | Platform | Met |
| Modal panel, forced colors | The panel has a 1 px `CanvasText` edge | Platform | Met |

### Behavior and keyboard (issue 509)

The board is `project/html-behavior.dc.html` on the canvas
[Surface Design](https://claude.ai/artifact/9KWLe6EAppxzNHexgVgeTZ). The owner
confirmed it on 2026-12-21.

The [shared rules](../md3-ux-contract.md#behavior-and-keyboard-issue-509)
apply.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Modal dialog | The element with `id`, `.sm-drawer` and `.sm-drawer--modal` is a `<dialog>` named by `label`, opened with `showModal()`. Scrim and panel stay inside it | Contract, pillar 5; [APG modal dialog](https://www.w3.org/WAI/ARIA/apg/patterns/dialog-modal/) | Met |
| Server-open | A modal drawer that the server rendered open becomes modal when the element upgrades | APG modal dialog | Met |
| Open state | A toggle, a close control, the scrim, Escape, a change of `.sm-drawer--open` or `data-sm-open` by the application or a re-render, and the application's own `showModal()` and `close()` all end in the same state. The class, `data-sm-open` and the toggles stay true to it. A removed `open` attribute closes the drawer | Shared rule | Met |
| First focus | `autofocus`, else the current destination, else the first control. Also when the server renders it open. A current destination low in a long drawer is scrolled into view | Contract, pillar 5 | Met |
| Return focus | To the toggle that opened it | Contract, pillar 5 | Met |
| Standard drawer changed by the application | `aria-expanded` of the toggles follows. On close, the focus returns if it was inside | [Changes of a host](../material-web.md#changes-of-a-host-issue-577) | Met |
| Escape | An inner overlay closes first | Contract, Escape layers | Met |
| Links | A close link closes the modal drawer and the browser follows it. A click that opens somewhere else leaves it open. A destination (`.sm-drawer__link`) closes it too, also for `#section` and a route of the application, unless it has `data-sm-drawer-keep-open` | [Links in overlays](../md3-ux-contract.md#links-in-overlays-issue-553) | Met |
| Page behind | Inert, and it does not scroll. Tab does not reach it. At the last control Chrome may give the focus to its own toolbar; the script no longer wraps Tab | [Page lock](../md3-ux-contract.md#page-lock-behind-a-modal) | Met |
| Without the script | A server-open modal drawer (`[open]`) sits in the page flow without a scrim, as a server-open dialog does; a closed one stays hidden, and `.sm-drawer--open` that a script of the application sets alone gives the overlay. An open `<dialog>` is `absolute` by default, so this state (`surface-drawer:not(:defined)`) sets `position: static`, no margin, border or own size, and a `relative` panel. Measured: the drawer is 300 wide and the next element follows it | [Dialog](dialog.md) | Met |
| Right-to-left | Opens from the right | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Forced colors | The panel keeps its `CanvasText` edge | Platform | Met |

Markup changes: the outer `div` of a modal drawer is a `dialog` with
`aria-label`, and the panel has no `aria-modal` and no `aria-label`. Builder, option and class names
stay. The standard drawer does not change. The script makes only a `<dialog>`
modal: hand-written markup with a `div` gets the toggles and close controls, and
no Escape or focus handling. See [consuming](../consuming.md#modal-drawer).

The drawer has no enter or exit motion, before or after this change.

---

## App Scaffold

- Builder: `app_scaffold<H: Host>(options: AppScaffoldOptions<'_, H>) -> Option<Node<H>>`
- Options: `id`, `main` (required slot), `main_id` (defaults to `"{id}-main"`), `skip_link_label` (defaults to `Some("Skip to main content")`), `top_bar` (optional slot), `navigation` (optional slot), `data_attrs`.
- Emits `<div id class="sm-scaffold">` with:
  1. Optional skip link `<a class="sm-scaffold__skip" href="#{main_id}">`
  2. Optional `<div class="sm-scaffold__top-bar">`
  3. `<div class="sm-scaffold__body">` containing optional `<div class="sm-scaffold__nav">` and `<main id="{main_id}" class="sm-scaffold__main" tabindex="-1">`.

## Behavior

| Mode | Behavior |
| --- | --- |
| JavaScript off | Top app bar, rail, standard drawer, skip link, and all navigation `<a>` links work natively. A server-open modal drawer is in the page flow without a scrim; a closed one is hidden. |
| JavaScript on (`<surface-drawer>`) | Syncs `aria-expanded` and `aria-controls="{id}"` on `[data-sm-drawer-toggle="{id}"]`. Toggling opens/closes `.sm-drawer--open` and `data-sm-open`. A modal drawer opens with `showModal()`: see [behavior and keyboard](#behavior-and-keyboard-issue-509). Clicking `[data-sm-drawer-close]` (including the scrim), a destination of a modal drawer, or pressing `Escape` closes it, and closing restores focus to the trigger, except after a `#section` link ([links in overlays](../md3-ux-contract.md#links-in-overlays-issue-553)). |
