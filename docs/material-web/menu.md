# HTML Menu

Status: implemented; upgraded in Phase 3C with Density, Expressive motion, roving `tabindex`, 500ms typeahead, viewport collision flip, and Escape layer isolation. Read the [shared design](../material-web.md), [MD3 UX Contract](../md3-ux-contract.md), and [Web Components](web-components.md) first.

A menu displays a temporary list of actions anchored to a trigger control.
Source: [`menu.rs`](../../crates/surface-material-html/src/menu.rs).

## Types and builder

- Builder: `menu<H: Host>(options: MenuOptions<'_, H>) -> Option<Node<H>>`
- Host wrapper: `<surface-menu class="sm-menu-host">`
- `MenuPlacement`: `BottomStart` (default), `BottomEnd`, `TopStart`, `TopEnd`
- `MenuItemAction<H>`:
  - `Link(Href)` — renders `<a role="menuitem">`
  - `Submit(SubmitAction)` — renders `<button type="submit" role="menuitem">`
  - `Command(H::Handler)` — renders `<button type="button" role="menuitem">` with `Event::Click`
  - `Script` — renders `<button type="button" role="menuitem">` with no handler, for a script of the page. It sends no form, and does nothing without JavaScript
- `MenuEntry<'a, H>`: `Item(MenuItem<'a, H>)` or `Divider`

### `MenuItem<'a, H>`

| Option | Default | Notes |
| --- | --- | --- |
| `label` | Required | Non-blank visible label |
| `action` | Required | `Link`, `Submit`, `Command` or `Script` |
| `leading_icon`, `trailing_icon` | `None` | Inline SVG icons |
| `trailing_text` | `None` | Shortcut hint or metadata text |
| `disabled` | `false` | `disabled` on `<button>`; omits `href` and sets `aria-disabled="true"` on `<a>` |
| `data_attrs` | `[]` | Validated `data-*` on the item element |

### `MenuOptions<'a, H>`

| Option | Default | Notes |
| --- | --- | --- |
| `id` | Required | Valid HTML ID; list gets `id="{id}-list"` |
| `trigger` | Required | `H::Slot` wrapped in `.sm-menu__trigger` |
| `label` | `None` | `aria-label` on `[role="menu"]`; defaults to `"Menu"` |
| `entries` | `[]` | Must contain at least one `MenuEntry::Item` |
| `open` | `false` | When `false`, sets `hidden` on `.sm-menu__list` |
| `placement` | `BottomStart` | Preferred placement (`.sm-menu--bottom-start` / `--bottom-end` / `--top-start` / `--top-end`); flipped dynamically via `data-sm-placement` when colliding with viewport edges |
| `density` | `None` | Optional per-menu `data-sm-density="0\|-1\|-2\|-3"` (item row height scales 48→44→40→32dp; container vertical padding 8→4dp) |
| `data_attrs` | `[]` | Validated `data-*` on `.sm-menu` |

Returns `None` for an invalid `id`, no item entries, a blank item label, an
invalid `SubmitAction::form` ID, or invalid `data-*` attributes.

## HTML structure

```html
<surface-menu class="sm-menu-host">
  <div id="row-menu" class="sm-menu sm-menu--bottom-start">
    <div class="sm-menu__trigger" data-sm-menu-trigger>
      <!-- caller trigger slot -->
    </div>
    <div id="row-menu-list" class="sm-menu__list" role="menu" aria-label="Row actions" hidden>
      <a class="sm-menu__item" role="menuitem" href="/edit">
        <span class="sm-menu__item-label">Edit</span>
      </a>
      <hr class="sm-menu__divider" role="separator">
      <button class="sm-menu__item" role="menuitem" type="submit" name="op" value="delete">
        <span class="sm-menu__item-label">Delete</span>
      </button>
    </div>
  </div>
</surface-menu>
```

## Classes

| Class | Use |
| --- | --- |
| `sm-menu-host` | `<surface-menu>` custom element host |
| `sm-menu`, `--open` | Root container and open state |
| `sm-menu--bottom-start`, `--bottom-end`, `--top-start`, `--top-end` | Placement modifiers |
| `sm-menu__trigger`, `__list`, `__divider` | Structure |
| `sm-menu__item`, `__item-label`, `__item-trailing-text` | Item parts |
| `sm-menu__item-icon`, `--leading`, `--trailing` | Item icon parts |

## Motion, density, and viewport collision flip

- **Expressive motion**: Opening and closing animate with `--sm-motion-spatial-default` (default `MotionScheme::Expressive`; switches to Standard under `data-sm-motion="standard"` and settles instantaneously under `@media (prefers-reduced-motion: reduce)`).
- **Density**: Inherits ancestor `data-sm-density` or applies its own `.density(Density)`, scaling item height from `48dp` (`0`) down to `32dp` (`-3`). Under `@media (pointer: coarse)`, hit targets remain `48dp`.
- **Viewport collision flip**: On open, on upgrade of a menu that the server rendered open, and on a window resize while it is open, `<surface-menu>` measures `.sm-menu__list`. Vertically it flips `bottom-*` ↔ `top-*` when the list does not fit and the other side has more room. Sideways it uses the preferred edge of the trigger, else the other edge, else it moves the list inside the window (`8px` safe inset). The resolved placement is written to `data-sm-placement`; a move uses a constructable stylesheet (zero inline `style` attributes). Tall lists scroll inside `.sm-menu__list`.

## Usage

A menu shows a temporary list of actions next to a trigger control. An item is
a link, a form submit button, a command, or a button for a script of the page.

| Mode | Behavior |
| --- | --- |
| JavaScript off | A server-rendered `open(true)` menu displays its links and submit buttons directly; all `Link` and `Submit` items work natively. A `Command` or `Script` item does nothing. |
| JavaScript on (`<surface-menu>`) | Trigger click toggles open/close and focuses the first enabled item. Clicking an enabled item or outside closes the menu. |

## Accessibility

| Input | Result (`<surface-menu>`) |
| --- | --- |
| `ArrowDown`, `ArrowUp` on the trigger | Opens and focuses the first or the last enabled item |
| `ArrowDown`, `ArrowUp` in the menu | Moves over enabled items and wraps |
| `Home`, `End` | First or last enabled item |
| Printable characters | Within 500 ms, moves to the next enabled item whose label starts with them |
| `Escape` | Closes the menu and focuses the trigger. An enclosing dialog, sheet or drawer stays open |
| `Tab` | Closes the menu and moves on |

- List uses `role="menu"` and `aria-label` (default `"Menu"`).
- Items use `role="menuitem"` (or `menuitemradio` / `menuitemcheckbox` for choice menus) and **roving `tabindex`**: with the script, the current stop has `tabindex="0"` while sibling items hold `tabindex="-1"`. Without it, the server writes no `tabindex`.
- Dividers use `<hr role="separator">`.
- When upgraded by `<surface-menu>`, the trigger control receives `aria-haspopup="menu"`, `aria-controls="{id}-list"`, and synced `aria-expanded="true"|"false"`.

## Material rules

Target for [issue 505](https://github.com/chrischeng-c4/surface/issues/505). The [shared rules](../md3-ux-contract.md#shared-rules-for-html-components) apply too; they also explain the source names. "Met" rows hold today. The computed style check in [verification](../verification.md#html-computed-style-check) guards every row.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Container | `surface-container`, corner 4 (`menu::CORNER_RADIUS`), level 2, padding 8 top and bottom (`CONTAINER_PADDING_BLOCK`). `MenuTokens` and `StandardMenuTokens` disagree, and so do `menu_at` and the command menu on the canvas; HTML follows `MenuTokens` and the command menu | `MenuTokens` | Met |
| Width | As wide as the longest item, from 112 to 280 (`MIN_WIDTH`, `MAX_WIDTH`), and never wider than the window less 16 | [Menu specs](https://m3.material.io/components/menus/specs) | Met |
| Item | 48 high (`ITEM_HEIGHT`), side padding 12, gap 12, icon 24, Label Large `on-surface` | [Menu specs](https://m3.material.io/components/menus/specs) | Met. An item whose label wraps because the menu is too narrow is higher; see Width |
| Trailing text | Label Medium (size, line height and tracking) `on-surface-variant` | [Menu specs](https://m3.material.io/components/menus/specs) | Met |
| Long label | One line up to the maximum width. Only a longer label wraps; it is never cut and a short word is never split | Shared rule | Met |
| State layers | `on-surface`: hover 8%, focus 10%, pressed 10% | Shared state layers | Met |
| Focus with hover | Ring 3 inside the item, layer at the focus opacity | Shared rule | Met |
| Disabled | `on-surface` 38%, no layer | `StandardMenuTokens` | Met |
| Right-to-left | The list opens from the start edge; icons and trailing text mirror | Canvas | Met; guard only |
| Window edge | With the script, the open list stays inside the window, 8 from each side. It uses the preferred edge of the trigger, else the other edge, else it moves inside. This also holds for a menu that the server rendered open, after a resize, and inside a dialog that scrolls. Right-to-left is the mirror image | Canvas `place_menu` | Met |
| Forced colors | List edge `CanvasText`, disabled `GrayText`, focus ring visible | Canvas | Met; guard only |

Markup does not change.

### Behavior and keyboard (issue 509)

The [shared rules](../md3-ux-contract.md#behavior-and-keyboard-issue-509)
apply.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Without the script | The server writes no `tabindex` on items. Each enabled item of a server-open menu is a Tab stop. A disabled link has no `href` and is skipped | Pillar 6 | Met |
| With the script | The items have one roving stop from the upgrade on, also after the application changes them | Pillar 4, APG menu | Met |
| Shown or hidden by the application | The class, `aria-expanded` and the position follow. The focus does not move into the menu | [Changes of a host](../material-web.md#changes-of-a-host-issue-577-planned); owner, 2026-12-24 | Planned |

The same holds for the menu of a split button.

### Differences that stay

- Disabled items are skipped by the arrow keys. The canvas keeps them focusable. HTML uses the native `disabled` attribute, which also stops a submit without JavaScript.
- No submenus and no check items in the builder. They would be new options.
- Without JavaScript a closed menu cannot be opened.
- The enter motion grows downward only. It stays as it is.
- Without the script the list does not move. It opens from the start edge of the trigger, or from the end edge for the `bottom-end` and `top-end` variants. Near a window edge it can reach past the window, and the page then scrolls sideways. Choose the variant that fits the place of the trigger.
