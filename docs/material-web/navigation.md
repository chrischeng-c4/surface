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
| `id`, `label` | Required | Valid ID; non-blank `aria-label` on `<nav>` |
| `kind` | `Standard` | `NavDrawerOptions::modal(id, label)` creates a closed `Modal` drawer |
| `open` | `true` (`Standard`), `false` (`modal`) | Adds `.sm-drawer--open` and `data-sm-open="true"|"false"` |
| `header`, `footer` | `None` | Optional slots in `.sm-drawer__header` / `.sm-drawer__footer` |
| `sections` | `[]` | Must be non-empty; sections are separated by `<hr class="sm-drawer__divider">` |
| `data_attrs` | `[]` | Validated `data-*` on `.sm-drawer` |

- Modal drawers render `<div class="sm-drawer__scrim" data-sm-drawer-close aria-hidden="true">` and set `aria-modal="true"` on `<nav class="sm-drawer__panel">`.
- External toggle buttons use `data-sm-drawer-toggle="{id}"`; close controls inside the drawer use `data-sm-drawer-close`.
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
apply. Today the modal drawer is a `div` with a scrim. The script traps Tab, but
the page behind stays reachable for assistive technology and for a focus call,
and it scrolls. Without the script a server-open modal drawer covers the page,
and its scrim does not close.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Modal dialog | The element with `id`, `.sm-drawer` and `.sm-drawer--modal` is a `<dialog>` named by `label`, opened with `showModal()`. Scrim and panel stay inside it | Contract, pillar 5; [APG modal dialog](https://www.w3.org/WAI/ARIA/apg/patterns/dialog-modal/) | Planned |
| Server-open | A modal drawer that the server rendered open becomes modal when the element upgrades | APG modal dialog | Planned |
| Open state | A toggle, a close control, the scrim, Escape, and a change of `.sm-drawer--open` or `data-sm-open` by the application all go through `showModal()` and `close()`. The class and attribute stay true to it | Shared rule | Planned |
| First focus | `autofocus`, else the current destination, else the first control. Also when the server renders it open | Contract, pillar 5 | Planned |
| Return focus | To the toggle that opened it | Contract, pillar 5 | Met |
| Escape | An inner overlay closes first | Contract, Escape layers | Met |
| Page behind | Inert, and it does not scroll | [Page lock](../md3-ux-contract.md#page-lock-behind-a-modal) | Planned |
| Without the script | A server-open modal drawer sits in the page flow without a scrim, as a server-open dialog does; a closed one stays hidden. An open `<dialog>` is `absolute` by default, so this state (`surface-drawer:not(:defined)`) sets `position: static`, no margin, border or own size, and a `relative` panel. Measured: the drawer is 300 wide and the next element follows it | [Dialog](dialog.md) | Planned |
| Right-to-left | Opens from the right | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Forced colors | The panel keeps its `CanvasText` edge | Platform | Met |

Markup changes: the outer `div` of a modal drawer becomes `dialog`, and the
panel loses `aria-modal`. Builder, option and class names stay. The standard
drawer does not change.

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
| JavaScript off | Top app bar, rail, standard drawer, skip link, and all navigation `<a>` links work natively. |
| JavaScript on (`<surface-drawer>`) | Syncs `aria-expanded` and `aria-controls="{id}"` on `[data-sm-drawer-toggle="{id}"]`. Toggling opens/closes `.sm-drawer--open` and `data-sm-open`. For modal drawers, opening focuses the first focusable element inside `.sm-drawer__panel`, clicking `[data-sm-drawer-close]` (including the scrim) or pressing `Escape` closes it, and closing restores focus to the trigger. |
