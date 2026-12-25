# HTML Actions Extended (Icon Button, Segmented Button, Button Group, Split Button, FAB, Extended FAB, FAB Menu)

Status: specified (Phase 1 Docs). Read the [shared design](../material-web.md),
[MD3 UX Contract](../md3-ux-contract.md), [HTML Button](button.md), and
[Web Components](web-components.md) first.

This specification covers the seven remaining MD3 Action families for
`surface-material-html`, bringing Actions to full 8/8 parity with
`surface-material`:

- `icon_button` (`crates/surface-material-html/src/icon_button.rs`, `<surface-icon-button>`)
- `segmented_button` (`crates/surface-material-html/src/segmented_button.rs`, `<surface-segmented-button>`)
- `button_group` (`crates/surface-material-html/src/button_group.rs`, `<surface-button-group>`)
- `split_button` (`crates/surface-material-html/src/split_button.rs`, `<surface-split-button>`)
- `fab`, `extended_fab`, `fab_menu` (`crates/surface-material-html/src/fab.rs`, `<surface-fab-menu>`)

All builders accept `.density(Density)` (overriding inherited `data-sm-density`)
and honor Expressive press/selection corner morphing, `@media (hover: hover)`
state layers, `:focus-visible` 3px rings, and `TargetMode::Auto` hit targets.

---

## Icon Button (`<surface-icon-button>`)

- Builder: `icon_button<H: Host>(options: IconButtonOptions<'_, H>) -> Option<Node<H>>`
- Host wrapper: `<surface-icon-button class="sm-icon-button-host">`
- `IconButtonAppearance`: `Standard` (default), `Filled`, `Tonal`, `Outlined`
- `IconButtonSize`: `ExtraSmall` (32dp), `Small` (40dp, default), `Medium` (56dp), `Large` (96dp), `ExtraLarge` (136dp)
- `IconButtonWidth`: `Default`, `Narrow`, `Wide`
- `IconButtonShape`: `Round` (default), `Square`

### `IconButtonOptions<'a, H>`

| Option | Default | Notes |
| --- | --- | --- |
| `id`, `accessible_name`, `icon` | Required | Valid ID; non-blank `aria-label` (icon-only control must be named); `IconSource` |
| `selected_icon` | `None` | Replaces `icon` when `selected == Some(true)` |
| `appearance`, `size`, `width`, `shape` | `Standard`, `Small`, `Default`, `Round` | Emits `.sm-icon-button--*` modifiers |
| `action` | Required | `ButtonAction<H>` (`Submit`, `Link`, `Command` or `Script`; see [button](button.md#options)) |
| `selected` | `None` | `Some(bool)` enables toggle semantics (`aria-pressed="true"|"false"`) and Expressive Round↔Square morph; rejected for `Link` |
| `disabled` | `false` | Native `disabled` on `<button>`, or `role="link" aria-disabled="true"` (no `href`) on `<a>` |
| `density` | `None` | Optional per-component `data-sm-density="0|-1|-2|-3"` (clamps Small to 28dp) |
| `data_attrs` | `[]` | Validated `data-*` on root control |

### HTML, classes, and behavior

```html
<surface-icon-button class="sm-icon-button-host">
  <button id="pin-btn" type="button"
          class="sm-icon-button sm-icon-button--tonal sm-icon-button--small sm-icon-button--round"
          aria-label="Pin workspace" aria-pressed="false">
    <svg class="sm-icon-button__icon" viewBox="0 -960 960 960" fill="currentColor" aria-hidden="true" focusable="false"><path d="..."/></svg>
  </button>
</surface-icon-button>
```

| Mode | Behavior |
| --- | --- |
| JavaScript off | Native `<button>` / `<a>` submit and navigation; `aria-pressed` reflects SSR toggle state. |
| JavaScript on (`<surface-icon-button>`) | Toggles `.sm-icon-button--pressing` on pointer press and `Enter`/`Space` for Expressive corner morph; for client-managed toggles (`data-sm-toggle="client"`), flips `aria-pressed`, swaps selected/unselected icon visibility, and dispatches `change`. |

### Usage

An icon button runs one action, or turns one option on or off. It shows an
icon and no visible label.

- **When to use it.** Use it for a common action that its icon makes clear.
  If people need words to understand it, use a [button](button.md).
- **Action.** Pick one: `Submit`, `Link`, `Command` or `Script`. A `Script`
  button does nothing until your page gives it an action.
- **Toggle.** Call `.selected(..)` to make a toggle. Add `.selected_icon(..)`
  if the icon changes too. A `Link` cannot be a toggle.
- **Who keeps the state.** By default, your application changes `selected`
  and renders the button again. To let the script flip it, add
  `.data("data-sm-toggle", "client")` and listen for `change`. Your
  application must still save the new value.
- **Forms.** A `Submit` button sends its form. A client toggle does not add
  its on or off state to a form.
- **Without JavaScript**, submit buttons and links still work. A toggle shows
  the state that the server rendered. A client toggle does not flip.
- **Not supported.** There is no description or tooltip option. The builder
  returns `None` for an invalid ID, a blank name, or `selected` on a link. It
  also does so for an invalid `form` ID or `data-*` name.

### Accessibility

- **Role.** The control is a native `<button>`. With a `Link` action it is a
  native `<a>`.
- **Name.** `accessible_name` becomes `aria-label`. Say what the button does,
  for example "Pin workspace". The icon is `aria-hidden="true"`.
- **Toggle.** A toggle has `aria-pressed`. Keep the same name in both states.
  `aria-pressed` already says whether it is on.
- **Keyboard.** `Tab` moves to the control. `Enter` and `Space` press a
  button. `Enter` follows a link.
- **Disabled.** A disabled button has the native `disabled` attribute. A
  disabled link has `role="link"`, `aria-disabled="true"` and no `href`.
  Neither one is a Tab stop.
- **Focus.** Keyboard focus shows a 3px ring.
- **Target size.** With a touch pointer, the hit area is at least 48px, even
  when the button looks smaller.

### Material rules

See [right-to-left and forced colors](../md3-ux-contract.md#right-to-left-and-forced-colors-issue-508) for the target, the source names and the states.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Right-to-left | Order, icon side and corners mirror | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Selected and disabled, forced colors | `Highlight` when selected, `GrayText` when disabled | Platform | Met |

---

## Segmented Button (`<surface-segmented-button>`)

- Builder: `segmented_button<H: Host>(options: SegmentedButtonOptions<'_, H>) -> Option<Node<H>>`
- Host wrapper: `<surface-segmented-button class="sm-segmented-button-host">`
- `SegmentedSelection`: `Single` (default) or `Multiple`
- `SegmentAction<H>`: `Submit(SubmitAction)`, `Command(H::Handler)` or `Script`, a `type="button"` with no handler that sends no form and does nothing without JavaScript

### `SegmentedButtonOptions<'a, H>` & `SegmentItem<'a, H>`

| Option | Default | Notes |
| --- | --- | --- |
| `id`, `label` | Required | Valid ID; non-blank group `aria-label` |
| `selection` | `Single` | `Single` emits `role="radiogroup"` + `role="radio"` (`aria-checked`); `Multiple` emits `role="group"` + `aria-pressed` |
| `segments` | `[]` | Must contain 2 to 5 valid `SegmentItem` entries; each needs `id`, `label` or `accessible_name`+`icon`, `selected`, `disabled`, `action` |
| `show_check` | `true` | Displays `MaterialSymbol::Check` (`.sm-segmented__check`) on selected segments |
| `density` | `None` | Optional `data-sm-density` (base 40dp, min clamp 28dp) |
| `data_attrs` | `[]` | Validated `data-*` on `.sm-segmented` |

### HTML, classes, and behavior

```html
<surface-segmented-button class="sm-segmented-button-host" data-sm-selection="single">
  <div id="auto-ask" class="sm-segmented" role="radiogroup" aria-label="Auto-Ask mode">
    <button id="auto-ask-inherit" type="button" role="radio" aria-checked="true"
            class="sm-segmented__item sm-segmented__item--selected">
      <svg class="sm-segmented__check" aria-hidden="true" focusable="false"><path d="..."/></svg>
      <span class="sm-segmented__label">Inherit</span>
    </button>
    <button id="auto-ask-on" type="button" role="radio" aria-checked="false"
            class="sm-segmented__item">
      <span class="sm-segmented__label">On</span>
    </button>
    <button id="auto-ask-off" type="button" role="radio" aria-checked="false"
            class="sm-segmented__item">
      <span class="sm-segmented__label">Off</span>
    </button>
  </div>
</surface-segmented-button>
```

| Mode | Behavior |
| --- | --- |
| JavaScript off | Submit segments post their `name`/`value` directly; visual selection reflects SSR attributes. |
| JavaScript on (`<surface-segmented-button>`) | Enforces **roving `tabindex`** (active segment `tabindex="0"`, siblings `"-1"`). `ArrowLeft`/`ArrowRight` (RTL-aware), `Home`, and `End` move focus across enabled segments. `Enter`/`Space` or click updates `aria-checked`/`aria-pressed`, `.sm-segmented__item--selected`, checkmark visibility, and dispatches bubbling `change`. |

### Material rules

See [right-to-left and forced colors](../md3-ux-contract.md#right-to-left-and-forced-colors-issue-508) for the target, the source names and the states.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Right-to-left | Order mirrors; the arrow keys follow the visual order | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Selected, forced colors | Selected button: computed `forced-color-adjust: none`, `color: HighlightText`, `background-color: Highlight`, icons `color: HighlightText`; pixels: the glyph pixels differ from the fill | Platform | Met |
| Disabled, forced colors | `GrayText` label and edge | Platform | Met |

### Behavior and keyboard (issue 509)

The [shared rules](../md3-ux-contract.md#behavior-and-keyboard-issue-509)
apply.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Without the script | The server writes no `tabindex="-1"`: each enabled segment is a Tab stop | Pillar 6 | Met |
| With the script | One roving stop, also after the application changes the segments | Pillar 4, APG | Met |

---

## Button Group (`<surface-button-group>`)

- Builder: `button_group<H: Host>(options: ButtonGroupOptions<'_, H>) -> Option<Node<H>>`
- Host wrapper: `<surface-button-group class="sm-button-group-host">`
- `ButtonGroupKind`: `Standard` (spaced expressive row, default) or `Connected` (shared inner corners that morph on selection)
- A selected item of a connected group has full corners. This holds also for a link and for a group without selection, which have no `aria-pressed`. While pressed it has the pressed corner.
- `ButtonGroupSelection`: `None` (commands), `Single`, or `Multiple`

### `ButtonGroupOptions<'a, H>`

| Option | Default | Notes |
| --- | --- | --- |
| `id`, `label` | Required | Valid ID; non-blank `aria-label` on `role="group"` |
| `kind` | `Standard` | `.sm-button-group--standard` or `.sm-button-group--connected` |
| `size` | `Small` | Matches `ButtonSize` (`ExtraSmall`..`ExtraLarge`) |
| `selection` | `None` | Controls toggle/radio management when upgraded |
| `items` | `[]` | 2+ button items (label/icon, `action` (see [button](button.md#options)), `selected`, `disabled`) |
| `density` | `None` | Optional `data-sm-density` (Small base 40dp, min 28dp) |
| `data_attrs` | `[]` | Validated `data-*` on `.sm-button-group` |

| Mode | Behavior |
| --- | --- |
| JavaScript off | Native submit buttons and links work directly with full visual grouping. A `Command` or `Script` button does nothing. |
| JavaScript on (`<surface-button-group>`) | Enforces roving `tabindex` (`ArrowLeft`/`ArrowRight` RTL-aware, `Home`/`End`, skipping disabled buttons), applies `.sm-button-group__item--pressing` for Expressive connected width/corner morph, and updates `aria-pressed` when `selection` is `Single` or `Multiple`. |

### Material rules

See [right-to-left and forced colors](../md3-ux-contract.md#right-to-left-and-forced-colors-issue-508) for the target, the source names and the states.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Right-to-left | Order mirrors; the arrow keys follow the visual order | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Selected, forced colors | Selected button: computed `forced-color-adjust: none`, `color: HighlightText`, `background-color: Highlight`, icons `color: HighlightText`; pixels: the glyph pixels differ from the fill | Platform | Met |
| Disabled, forced colors | `GrayText` label and edge | Platform | Met |

### Behavior and keyboard (issue 509)

The [shared rules](../md3-ux-contract.md#behavior-and-keyboard-issue-509)
apply.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Without the script | The server writes no `tabindex="-1"`: each enabled item is a Tab stop | Pillar 6 | Met |
| With the script | One roving stop, also after the application changes the items. A group without selection keeps one stop too: a Surface choice | Pillar 4 | Met |

---

## Split Button (`<surface-split-button>`)

- Builder: `split_button<H: Host>(options: SplitButtonOptions<'_, H>) -> Option<Node<H>>`
- Host wrapper: `<surface-split-button class="sm-split-button-host">`
- Pairs a primary action button (`.sm-split-button__leading`) with a trailing
  disclosure button (`.sm-split-button__trailing`) that opens an anchored menu
  (`MenuEntry<'a, H>` list).

### `SplitButtonOptions<'a, H>`

| Option | Default | Notes |
| --- | --- | --- |
| `id`, `label`, `action` | Required | Valid ID; primary button label and `ButtonAction<H>` (see [button](button.md#options)) |
| `menu_label` | `"More options"` | Non-blank `aria-label` on trailing disclosure button and `[role="menu"]` |
| `entries` | `[]` | At least one `MenuEntry::Item` for the trailing popup menu |
| `appearance`, `size` | `Filled`, `Small` | `Elevated`, `Filled`, `Tonal`, `Outlined`; `ExtraSmall`..`ExtraLarge` |
| `icon` | `None` | Optional leading icon on primary button |
| `open`, `disabled` | `false` | SSR open menu state; disabled disables both halves |
| `placement` | `BottomEnd` | Preferred menu placement; flips automatically at viewport edges |
| `density` | `None` | Optional `data-sm-density` (min clamp 28dp) |
| `data_attrs` | `[]` | Validated `data-*` on `.sm-split-button` |

| Mode | Behavior |
| --- | --- |
| JavaScript off | Primary button submits/navigates normally; `open(true)` menu exposes links/submit items directly. A `Command` or `Script` action does nothing. |
| JavaScript on (`<surface-split-button>`) | Trailing button toggles `[role="menu"]` (`aria-expanded`, `aria-controls`), flips chevron rotation (respecting `prefers-reduced-motion`), applies full [Menu](menu.md) UX (roving `tabindex`, `ArrowDown`/`ArrowUp`/`Home`/`End`, 500ms typeahead, viewport collision flip), and restores focus to the trailing button on `Escape` or item activation. |

### Material rules

See [right-to-left and forced colors](../md3-ux-contract.md#right-to-left-and-forced-colors-issue-508) for the target, the source names and the states.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Right-to-left | Both buttons, their corners and the menu side mirror | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Disabled, forced colors | `GrayText` label and edge | Platform | Met |

---

## FAB, Extended FAB & FAB Menu (`<surface-fab-menu>`)

All three live in `crates/surface-material-html/src/fab.rs`:

- `fab<H: Host>(options: FabOptions<'_, H>) -> Option<Node<H>>`
- `extended_fab<H: Host>(options: ExtendedFabOptions<'_, H>) -> Option<Node<H>>`
- `fab_menu<H: Host>(options: FabMenuOptions<'_, H>) -> Option<Node<H>>`
- `FabPalette`: `PrimaryContainer` (default), `Primary`, `SecondaryContainer`, `Secondary`, `TertiaryContainer`, `Tertiary`, `Surface`
- `FabSize`: `Small` (40dp), `Standard` (56dp, default), `Medium` (80dp), `Large` (96dp)

### Options summary

| Builder | Required | Key Optional Fields | Density Clamp |
| --- | --- | --- | --- |
| `FabOptions` | `id`, `accessible_name`, `icon`, `action` | `size` (`Standard`), `palette` (`PrimaryContainer`), `lowered` (`false`), `disabled`, `density`, `data_attrs` | Std 56→48dp (Small 40→36dp) |
| `ExtendedFabOptions` | `id`, `label`, `action` | `icon` (`Option<IconSource>`), `size` (`Standard`), `palette`, `expanded` (`true`), `lowered`, `disabled`, `density`, `data_attrs` | 56→44dp |
| `FabMenuOptions` | `id`, `accessible_name`, `icon`, `entries` (1–6 items) | `close_icon` (`MaterialSymbol::Close`), `close_label` (`"Close menu"`), `palette`, `open` (`false`), `density`, `data_attrs` | Items 56→44dp |

The `action` of a FAB, an extended FAB and a menu entry is a `ButtonAction<H>`;
see [button](button.md#options).

### `<surface-fab-menu>` HTML and behavior

```html
<surface-fab-menu class="sm-fab-menu-host">
  <div id="create-fab" class="sm-fab-menu">
    <ul id="create-fab-list" class="sm-fab-menu__list" role="menu" aria-label="Create" hidden>
      <li class="sm-fab-menu__item" role="none">
        <a class="sm-fab-menu__action" role="menuitem" href="/new/doc">
          <svg class="sm-fab-menu__action-icon" aria-hidden="true" focusable="false"><path d="..."/></svg>
          <span class="sm-fab-menu__action-label">New document</span>
        </a>
      </li>
    </ul>
    <button type="button" class="sm-fab sm-fab--standard sm-fab--primary-container sm-fab-menu__toggle"
            aria-label="Create" aria-haspopup="menu" aria-expanded="false" aria-controls="create-fab-list"
            data-sm-fab-toggle="true" data-sm-open-label="Create" data-sm-close-label="Close menu">
      <span class="sm-fab-menu__icon-open"><svg class="sm-fab__icon" aria-hidden="true" focusable="false"><path d="..."/></svg></span>
      <span class="sm-fab-menu__icon-close" hidden><svg class="sm-fab__icon" aria-hidden="true" focusable="false"><path d="..."/></svg></span>
    </button>
  </div>
</surface-fab-menu>
```

| Mode | Behavior |
| --- | --- |
| JavaScript off | Standalone `fab` and `extended_fab` are native `<button>`/`<a>`. An `open(true)` `fab_menu` displays its action pills directly for native link/submit use. A `Command` or `Script` action does nothing. |
| JavaScript on (`<surface-fab-menu>`) | Toggle button opens/closes `.sm-fab-menu__list`, swaps the icon, becomes a close button (see [close button](#close-button-details-item-12)) and keeps its name, moves focus into the list (`ArrowUp`/`ArrowDown`/`Home`/`End` + 500ms typeahead), checks viewport bounds (`data-sm-placement`), and closes on `Escape`, item activation, or outside click while restoring focus to the toggle FAB. |

### Material rules

Target for [issue 505](https://github.com/chrischeng-c4/surface/issues/505). The [shared rules](../md3-ux-contract.md#shared-rules-for-html-components) apply too; they also explain the source names. "Met" rows hold today. The computed style check in [verification](../verification.md#html-computed-style-check) guards every row.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Standard, gap | 8 between icon and label ([issue 581](https://github.com/chrischeng-c4/surface/issues/581); it was 12) | `ExtendedFabSmallTokens.IconLabelSpace`, canvas `extended_fab.rs` | Met |
| Medium | 80 high, corner 20, icon 28, side space 26, gap 12, Title Large | `ExtendedFabMediumTokens`, canvas `extended_fab.rs` | Met |
| Large | 96 high, corner 28, icon 36, side space 28, gap 16, Headline Small | `ExtendedFabLargeTokens`, canvas `extended_fab.rs` | Met |
| Density | Height follows the FAB rule: Medium not under 68, Large not under 84 (`fab::*_MIN_VISUAL_HEIGHT`) | Contract, pillar 2 | Met |
| Collapsed | A square of the size's height with the size's icon | Canvas | Met |
| Long label | Wraps inside the face and the face grows | [Canvas board record](../stitch-md3/extended-fab.md) | Met |

Issue 505 did not change the standard size. Its gap changed later, with issue 581.
Markup does not change.

### Right-to-left and forced colors

See [right-to-left and forced colors](../md3-ux-contract.md#right-to-left-and-forced-colors-issue-508) for the target, the source names and the states.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Right-to-left | FAB, extended FAB and FAB menu mirror their side and order | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Disabled FAB and extended FAB, forced colors | `GrayText` icon, label and edge | Platform | Met |
| Disabled menu entry, container | `background-color` `on-surface` 12 %; `box-shadow: none`; no hover or pressed layer | Contract, pillar 3 | Met |
| Disabled menu entry, label | `color` `on-surface` 38 % | Contract, pillar 3 | Met |
| Disabled menu entry, icon | `color` `on-surface` 38 % | Contract, pillar 3 | Met |
| Disabled menu entry, forced colors | Label, icon and edge `GrayText` | Platform | Met |
| Focus, forced colors | The focus ring of a menu entry is visible | Platform | Met |

### FAB menu behavior and keyboard (issue 509)

The board is `project/html-behavior.dc.html` on the canvas
[Surface Design](https://claude.ai/artifact/9KWLe6EAppxzNHexgVgeTZ). The owner
confirmed it on 2026-12-21.

The [shared rules](../md3-ux-contract.md#behavior-and-keyboard-issue-509)
apply. A closed toggle is a FAB (56 px and corner 16 at the default density); an
open one is a close button and keeps its name.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Close button | While open, the toggle is a circle of the size of the closed FAB (56 px at the default density) with a 20 px close icon | Compose `ToggleFloatingActionButton`, `FabMenuBaselineTokens` CloseButton; canvas `fab_menu` | Met |
| Color while open | Filled color of the palette's family with its `on` color: `primary` for the primary and surface palettes, `secondary` or `tertiary` for the others. A disabled button keeps the disabled colors | Canvas `fab_menu`; Compose `containerColor` | Met |
| Motion | Shape and color change with spatial fast; at once under reduced motion | Contract, pillar 1 | Met |
| Without the script | The server writes no `tabindex="-1"` on entries: each enabled entry of a server-open menu is a Tab stop | Pillar 6 | Met |
| Close button without the script | A server-open menu shows the close button shape; it cannot close | Pillar 6 | Met |
| With the script | One roving stop; Escape closes and returns focus to the toggle | APG menu button | Met |
| Forced colors | The circle has an edge; the icon says open or closed | Platform | Met |
| Right-to-left | The toggle keeps its side rule; the close icon is symmetric | Surface rule | Met |

No builder option changes. The `close_icon` and `close_label` options stay.

#### Close button, details (item 12)

The board `project/fab-menu-close-509.dc.html` on the same canvas draws the
close button with the builder's markup and this repository's style sheet. The
owner confirmed it on 2026-12-25.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Place | The close button stays in the box of the closed FAB | Compose `FloatingActionButtonMenu` (top end of the FAB's box); [Material 3 FAB menu specs](https://m3.material.io/components/fab-menu/specs) | Met |
| Size under density | The close button has the size of the closed FAB: 56, 52 or 48 px. Material 3 says always 56 dp; the FAB density clamp of the contract wins, so the button does not change size when it opens. A recorded difference | [Density table](../md3-ux-contract.md), "toggle FAB follows FAB clamp" | Met |
| Style key | The open shape follows `aria-expanded="true"` of the toggle, so a server-open menu and a host that shows the list ([decision 0007](../decisions/0007-host-changes-in-surface-elements.md)) get it too | Surface rule | Met |
| Motion | Shape and color use `--sm-motion-spatial-fast`. The icon is swapped at once, at its new size. Under reduced motion all of it changes at once | Compose `ToggleFloatingActionButton` (one `FastSpatial` progress); contract, pillar 1 | Met |
| Accessible name | The name stays `accessible_name` while open; only `aria-expanded` changes. Before item 12 both changed, which said the state twice ("Close menu, expanded") and dropped the name of the menu. `close_label` stays in the builder and in `data-sm-close-label`; no screen reader hears it, see [consuming](../consuming.md#the-close-button-of-the-fab-menu) | [APG menu button](https://www.w3.org/WAI/ARIA/apg/patterns/menu-button/) signals the state with `aria-expanded`; Compose sample (one constant label and a state) | Met |
| Focus on open | The first enabled entry, as today. Material 3 keeps focus on the close button; a `role="menu"` follows APG | [APG menu button](https://www.w3.org/WAI/ARIA/apg/patterns/menu-button/); [Material 3 FAB menu accessibility](https://m3.material.io/components/fab-menu/accessibility) | Met, a recorded difference |
| Without the script | A closed menu cannot be opened and a server-open one cannot be closed, as [pillar 6](../md3-ux-contract.md#pillar-6-progressive-enhancement--strict-csp-safety-html-track) says for every closed menu. A server-open menu shows the close button shape. Item 12 does not change what works | Contract, pillar 6 | Met |

Not part of item 12: the entries stay `primary-container` in every palette,
use Label Large and elevation level 2. Compose uses Title Medium and level 0,
and Material 3 has a color set for each family.

## CSS & CSP

- CSS files: `icon-button.css`, `segmented-button.css`, `button-group.css`, `split-button.css`, `fab.css` (included in `surface-material.css` inside `@layer surface-material`).
- Zero inline styles, zero Shadow DOM, zero HTML string injection.
