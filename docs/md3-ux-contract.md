# Material Design 3 (M3 Expressive) UI & UX Contract

Status: accepted specification for Phase 1 Docs (Canvas `surface-material` + HTML `surface-material-html`).
Date: 2026-12-16

This document defines the six shared Material Design 3 UI and UX behavior
pillars enforced across both Surface rendering tracks:

- **Canvas track (`surface-material`)**: Desktop native GPU and browser WebGPU.
- **HTML track (`surface-material-html` + `surface-elements.js`)**: Semantic
  Light-DOM HTML, `@layer surface-material` CSS, and zero-dependency Light-DOM
  Custom Elements.

Both tracks read their numeric tokens, spring presets, density step rules, and
component sizing limits from a single source of truth: `surface-material-tokens`.
For component-level APIs and markup, see [material.md](material.md) (Canvas) and
[material-web.md](material-web.md) (HTML).

---

## Pillar 1: M3 Expressive Motion & Reduced-Motion Fallback

Surface defaults to **`MotionScheme::Expressive`** on both tracks while keeping
**`MotionScheme::Standard`** available as an explicit opt-in.

- **Canvas API**: `Theme::default()` / `Theme::light()` / `Theme::dark()` /
  `Theme::from_seed(...)` default to `MotionScheme::Expressive`. Override with
  `Theme::with_motion_scheme(MotionScheme::Standard)`.
- **HTML / CSS API**: `:root` defaults to Expressive motion custom properties.
  Any root or subtree can switch schemes via `data-sm-motion="expressive"` or
  `data-sm-motion="standard"`.

### Spring physics table (`surface-material-tokens::motion`)

All springs use unit mass (`m = 1.0`). Spatial springs animate geometry
(position, size, expand/collapse, press/selection corner morphing). Effects
springs animate non-geometric properties (color, opacity, state layers) and are
critically damped (`damping_ratio = 1.0`, zero overshoot) in both schemes.

| Scheme | Track | Speed | Stiffness (`k`) | Damping Ratio (`ζ`) | Typical Use |
| --- | --- | --- | ---: | ---: | --- |
| **Expressive** (default) | Spatial | Fast | `800.0` | `0.6` | Button/IconButton/Segment press corner morph, chip/switch thumb bounce |
| **Expressive** (default) | Spatial | Default | `380.0` | `0.8` | Menu/Select/Tooltip expand, Search view open, Tab indicator glide |
| **Expressive** (default) | Spatial | Slow | `200.0` | `0.8` | Bottom/Side sheet slide, Navigation drawer, Dialog/Carousel settle |
| **Standard** (opt-in) | Spatial | Fast | `1400.0` | `0.9` | Utilitarian compact press/selection transitions |
| **Standard** (opt-in) | Spatial | Default | `700.0` | `0.9` | Standard menu, tab indicator, and sheet expansion |
| **Standard** (opt-in) | Spatial | Slow | `300.0` | `0.9` | Large surface transitions without expressive bounce |
| **Expressive & Standard** | Effects | Fast | `3800.0` | `1.0` | State layers (hover/focus/press), badge fade, tooltip opacity |
| **Expressive & Standard** | Effects | Default | `1600.0` | `1.0` | Container fill/border color transitions, banner/snackbar opacity |
| **Expressive & Standard** | Effects | Slow | `800.0` | `1.0` | Scrim fade, theme/surface cross-fade |

The "Typical Use" column does not describe every canvas component. In both
schemes the canvas tooltip and tab indicator use the Standard Fast Spatial
spring. The command menu fades and widens from 80 percent with the Standard
Fast Effects spring, when the app passes a `MenuPopupMotion`. Select popups and
point menus do not animate. The canvas bottom sheet settles in 400 ms (opening)
or 350 ms (closing) with emphasized easing, the side sheet in 275 ms, the
navigation drawer in 256 ms and the carousel in 300 ms. The basic dialog fades
with Standard Default Effects.

### Press & selection corner shape morphing

Interactive Expressive controls morph their border radius when pressed or
selected using the Spatial Fast spring (`800 / 0.6`):

- **Buttons & Icon Buttons**: Resting `Round` (`FULL`) or `Square` morphs to
  the size's pressed corner radius (`8dp` for XS/S, `12dp` for M, `16dp` for
  L/XL) on pointer press or keyboard `Enter`/`Space` hold, then rebounds on
  release. Toggle buttons switch between `Round` (unselected) and `Square`
  (selected).
- **Segmented Buttons, Button Groups & Split Buttons**: Connected inner corners
  morph toward `FULL` on selection and tighten to the pressed corner on press.
  The canvas Baseline segmented button takes the 8 dp pressed corner on all
  four corners of the pressed segment. This is a Surface choice; Compose keeps
  the shape.
- **Expressive List Rows & Menu Choice Rows**: Selected rows morph from default
  corners (`4dp`/`8dp`) toward rounded pill or `LARGE` (`16dp`) containers.

### CSS equivalents (`tokens.css` / `surface-material-tokens`)

`MotionScheme::to_css_spatial_transition(speed)` and
`MotionScheme::to_css_effects_transition(speed)` generate the CSS custom
properties emitted in `tokens.css` from the same token definitions:

| Custom Property | Default (`expressive`) | Opt-in (`[data-sm-motion="standard"]`) |
| --- | --- | --- |
| `--sm-motion-spatial-fast` | `150ms cubic-bezier(0.38, 1.21, 0.22, 1.00)` | `150ms cubic-bezier(0.27, 1.06, 0.18, 1.00)` |
| `--sm-motion-spatial-default` | `300ms cubic-bezier(0.38, 1.12, 0.22, 1.00)` | `250ms cubic-bezier(0.27, 1.04, 0.18, 1.00)` |
| `--sm-motion-spatial-slow` | `450ms cubic-bezier(0.38, 1.08, 0.22, 1.00)` | `350ms cubic-bezier(0.27, 1.02, 0.18, 1.00)` |
| `--sm-motion-effects-fast` | `100ms cubic-bezier(0.31, 0.94, 0.34, 1.00)` | `100ms cubic-bezier(0.31, 0.94, 0.34, 1.00)` |
| `--sm-motion-effects-default` | `200ms cubic-bezier(0.34, 0.80, 0.34, 1.00)` | `200ms cubic-bezier(0.34, 0.80, 0.34, 1.00)` |
| `--sm-motion-effects-slow` | `300ms cubic-bezier(0.34, 0.88, 0.34, 1.00)` | `300ms cubic-bezier(0.34, 0.88, 0.34, 1.00)` |

### Reduced-Motion accessibility fallback

- **Web**: `@media (prefers-reduced-motion: reduce)` overrides all
  `--sm-motion-spatial-*` tokens to `0ms linear`, disables corner-morph overshoot,
  scale transforms, and slide translations, and clamps `--sm-motion-effects-*`
  to `0ms` or opacity-only cross-fades (`<= 100ms linear`): component
  transitions keep only `opacity` at `100ms linear`. Expressive loading
  indicators stop morph-spinning and present a calm opacity pulse or static
  indicator.
- **Canvas**: When OS Reduce Motion (macOS AppKit Reduce Motion, browser
  `prefers-reduced-motion`, or `SURFACE_REDUCED_MOTION=1`) is active, spring
  integrators settle directly to target endpoints with zero overshoot and zero
  press-ripple growth; geometric transitions resolve immediately.

---

## Pillar 2: Two-Tier MD3 Density Scale & `TargetMode::Auto`

Material Design 3 scales vertical and control density in **`-4dp` increments**
per step so high-density desktop tools (settings dialogs, data tables, context
menus, toolbars) fit comfortably without breaking touch ergonomics.

### Density enum (`surface-material-tokens::density::Density`)

| Variant | Step | Offset (`offset_px()`) | HTML Attribute | Primary Use Case |
| --- | ---: | ---: | --- | --- |
| `Density::Standard` (default) | `0` | `0.0 dp` | `data-sm-density="0"` (or unset) | Default Material 3 layout, touch-first & balanced web pages |
| `Density::Comfortable` | `-1` | `-4.0 dp` | `data-sm-density="-1"` | Content-rich web dashboards and moderate desktop panels |
| `Density::Compact` | `-2` | `-8.0 dp` | `data-sm-density="-2"` | Desktop apps, developer tools (e.g. Hangar settings & menus) |
| `Density::Dense` | `-3` | `-12.0 dp` | `data-sm-density="-3"` | High-density data grids, inspector toolbars, dense tables |

### Clamping formula

For any component with base visual height `H_base` and minimum safe visual
height `H_min`:

```text
H_visual = max(H_base + density.offset_px(), H_min)
```

In CSS (`tokens.css` / `base.css`):

```css
:root { --sm-density-step: 0px; }
[data-sm-density="0"]  { --sm-density-step: 0px; }
[data-sm-density="-1"] { --sm-density-step: -4px; }
[data-sm-density="-2"] { --sm-density-step: -8px; }
[data-sm-density="-3"] { --sm-density-step: -12px; }
/* Per-component formula: min-height: max(calc(var(--sm-<comp>-base-height) + var(--sm-density-step)), var(--sm-<comp>-min-height)); */
```

Text line heights and icon glyph sizes are never squashed below legibility
thresholds; vertical padding absorbs the density reduction down to `H_min`.

Families whose row in the table below is not linear (`table` row and header,
`toolbars`, `banner`, small `app-bars`, `navigation-rail` and
`navigation-drawer` items) define their curve once as a `DensityCurve` in
`surface-material-tokens`. Canvas reads it with `Density::resolve`, and
`tokens.css` emits it as `--sm-<family>-density-height` on `:root` and on each
`[data-sm-density]` selector.

### Two-tier cascade (container + per-component override)

1. **Container / Theme tier**:
   - **Canvas**: `Theme::with_density(Density)` sets the default density for all
     components built from that theme.
   - **HTML**: Setting `data-sm-density="0|-1|-2|-3"` on `<html>`, `<body>`, a
     `<dialog>`, a `<section>`, or any wrapper sets `--sm-density-step` for all
     descendants via standard CSS inheritance.
2. **Per-component tier**:
   - **Canvas**: `BannerOptions`, `SelectOptions`, `DataTableOptions` and
     `MenuAtOptions` expose `density: Option<Density>`. `None` inherits
     `theme.density`; `Some(d)` overrides only that control. Any other
     component takes a per-control density from the (`Copy`) theme it is built
     with: `theme.with_density(d).button(..)`.
   - **HTML**: Component option structs expose `.density(Density)` which emits
     `data-sm-density="0|-1|-2|-3"` on that component's root element, overriding
     any ancestor container density.

### Hit-target routing (`TargetMode::Auto`)

| Mode | Canvas (`Theme::with_target_mode`) | HTML / CSS Media Query | Hit Box Rule |
| --- | --- | --- | --- |
| **`TargetMode::Auto`** (default) | Follows `Theme::with_coarse_pointer(bool)` (`hit_target_size_for` takes it directly); without it, `Density::Standard` counts as touch-first and denser scales as fine pointer | `@media (pointer: fine)` vs `@media (pointer: coarse)` | **Fine pointer**: hit box matches compact `H_visual` (`28–36dp`) so adjacent toolbar/table/settings controls never overlap or mis-hit. **Coarse pointer**: transparent hit-target expansion (`::before` / invisible padding layer) enforces a minimum `48 × 48 dp` accessible touch target while preserving `H_visual`. |
| **`TargetMode::Pointer`** | Always uses compact `H_visual` hit box | `[data-sm-target="pointer"]` | Compact hit box matching visual bounds regardless of input pointer. |
| **`TargetMode::Touch`** | Always expands hit box to `>= 48 × 48 dp` | `[data-sm-target="touch"]`; `@media (pointer: none)` also keeps `48 dp` | Enforces `48 × 48 dp` hit target even on desktop fine pointers. |

### 40-family visual height & minimum clamp table

All heights are in logical `dp` (`px` in CSS). Families marked "Layout/Overlay"
scale internal padding, header, or row metrics rather than a single outer height.

| # | Category | Family ID | Base (`0`) | `-1` | `-2` | `-3` | Min Clamp (`H_min`) | Notes |
| ---: | --- | --- | ---: | ---: | ---: | ---: | ---: | --- |
| 1 | Actions | `buttons` | 40 (S) | 36 | 32 | 28 | 28 | XS base 32→28 clamp; M/L/XL subtract step (min 44/84/124) |
| 2 | Actions | `icon-buttons` | 40 (S) | 36 | 32 | 28 | 28 | Visual container square/round; coarse pointer expands hit box to 48 |
| 3 | Actions | `segmented-buttons` | 40 | 36 | 32 | 28 | 28 | Shared height across all segments; 18dp check/icon preserved |
| 4 | Actions | `button-groups` | 40 (S) | 36 | 32 | 28 | 28 | Matches `buttons` scale for each size tier |
| 5 | Actions | `split-button` | 40 (S) | 36 | 32 | 28 | 28 | Leading action and trailing menu button share clamped height |
| 6 | Actions | `floating-action-button` | 56 (Std) | 52 | 48 | 48 | 48 | Small FAB base 40→min 36; Large FAB base 96→min 84 |
| 7 | Actions | `extended-fab` | 56 | 52 | 48 | 44 | 44 | Horizontal padding shrinks 2dp per step (min 12dp) |
| 8 | Actions | `fab-menu` | 56 (item) | 52 | 48 | 44 | 44 | Applies to menu action pills; toggle FAB follows FAB clamp |
| 9 | Selection | `text-fields` | 56 | 52 | 48 | 40 | 40 | Single-line face height; multiline min row height scales to 40 |
| 10 | Selection | `checkbox` | 40 (row) | 36 | 32 | 28 | 28 | 18×18dp box fixed; visual row/state halo clamps at 28 (48 touch) |
| 11 | Selection | `radio-button` | 40 (row) | 36 | 32 | 28 | 28 | 20×20dp ring fixed; visual row/state halo clamps at 28 (48 touch) |
| 12 | Selection | `switch` | 40 (row) | 36 | 32 | 28 | 28 | 52×32dp track fixed; row height clamps at 32 (48 touch) |
| 13 | Selection | `select` | 56 | 52 | 48 | 40 | 40 | Exposed dropdown face matches `text-fields`; popup items follow `menus` |
| 14 | Selection | `sliders` | 44 | 40 | 36 | 32 | 32 | Handle height scales down to 32; track thickness stays token-defined |
| 15 | Selection | `chips` | 32 | 32 | 28 | 28 | 28 | Compact pill; 18dp icon preserved; coarse pointer expands target to 48 |
| 16 | Selection | `scroll-fields` | 56 (row) | 52 | 48 | 40 | 40 | Center snap row height; wheel viewport scales proportionally |
| 17 | Menus/Search | `menus` | 48 (item) | 44 | 40 | 32 | 32 | Menu item row height; container vertical padding shrinks 8→4dp |
| 18 | Menus/Search | `search` | 56 (bar) | 52 | 48 | 40 | 40 | Search bar pill height; suggestion rows follow `lists` (`56→36`) |
| 19 | Containment | `cards` | 16 (pad) | 14 | 12 | 10 | 10 (pad) | Layout container: scales content padding (`16→10dp`) and gap (`8→4dp`) |
| 20 | Containment | `dialogs` | 24 (pad) | 20 | 18 | 16 | 16 (pad) | Layout overlay: scales surface padding (`24→16dp`) and action gap |
| 21 | Containment | `bottom-sheets` | 24 (pad) | 20 | 16 | 16 | 16 (pad) | Handle bar stays 48dp drag strip on touch, 32dp on fine pointer |
| 22 | Containment | `side-sheets` | 24 (pad) | 20 | 16 | 16 | 16 (pad) | Header height scales `64→48dp` (min 48) |
| 23 | Containment | `carousel` | 8 (gap) | 8 | 6 | 4 | 4 (gap) | Container layout: item aspect preserved; inter-item gap scales |
| 24 | Containment | `divider` | 1 (line) | 1 | 1 | 1 | 1 (line) | Hairline (1dp) and Heavy (8dp) thicknesses are density-invariant |
| 25 | Containment | `lists` | 56 (1-line) | 52 | 44 | 36 | 36 | 2-line base 72→min 52; 3-line base 88→min 64 |
| 26 | Containment | `tooltips` | 24 (plain) | 24 | 24 | 24 | 24 | Plain tooltip 24dp min height; Rich tooltip padding `16→12dp` |
| 27 | Navigation | `app-bars` | 64 (small) | 60 | 56 | 48 | 48 | Medium 112→96 min; Large 152→128 min |
| 28 | Navigation | `navigation-bar` | 80 | 72 | 64 | 56 | 56 | Horizontal flexible bar base 64→min 48 |
| 29 | Navigation | `navigation-rail` | 56 (item) | 52 | 48 | 40 | 40 | Rail width 80dp (collapsed) stays constant; item vertical pitch clamps |
| 30 | Navigation | `navigation-drawer` | 56 (item) | 52 | 44 | 36 | 36 | Active pill height follows item height (`56→36dp`) |
| 31 | Navigation | `tabs` | 48 | 44 | 40 | 36 | 36 | Tab with icon+label base 64→min 52 |
| 32 | Navigation | `toolbars` | 64 (docked) | 56 | 48 | 40 | 40 | Floating toolbar base 64→min 40; embedded buttons follow `icon-buttons` |
| 33 | Comm/Data | `badges` | 16 (label) | 16 | 16 | 16 | 16 | Dot (6dp) and label badge (16dp) are density-invariant |
| 34 | Comm/Data | `banner` | 52 | 48 | 44 | 36 | 36 | Compact single-line banner clamps to 36dp; multiline grows naturally |
| 35 | Comm/Data | `snackbar` | 48 | 44 | 40 | 36 | 36 | Two-line snackbar base 68→min 56 |
| 36 | Comm/Data | `progress-indicators` | 4 (track) | 4 | 4 | 4 | 4 | Linear track 4dp, Circular diameter 48→32dp at `-3` |
| 37 | Comm/Data | `loading-indicator` | 48 | 44 | 40 | 32 | 32 | Contained indicator scales 48→32dp while preserving 7-shape silhouette |
| 38 | Comm/Data | `table` | 52 (row) | 48 | 40 | 36 | 36 | Header row `56 / 52 / 44 / 36dp`; horizontal cell padding `16→10dp` |
| 39 | Pickers | `date-pickers` | 40 (cell) | 36 | 32 | 32 | 32 | Calendar day cell clamps at 32×32dp (48×48dp touch target on coarse) |
| 40 | Pickers | `time-pickers` | 56 (input) | 52 | 48 | 40 | 40 | Input hour/minute fields clamp at 40dp; clock dial diameter 256→224dp |

On the canvas, density does not change card padding, carousel gap, rich tooltip
padding, the circular progress diameter or side sheets (rows 19, 22, 23, 26 and
36). A canvas app bar shrinks from 112 to 96 dp (medium), from 120 to 104 dp
(large) and from 152 to 136 dp (large with a subtitle), so row 27 does not give
its large minimum.

---

## Pillar 3: Interaction State Layers & Strict `:focus-visible`

All interactive controls share the exact state-layer opacities defined in
`surface-material-tokens::components::state`:

| State | Opacity | Canvas Alpha (`0..255`) | CSS Formula / Media Guard | Notes |
| --- | ---: | ---: | --- | --- |
| **Hover** | `8%` (`0.08`) | `20` | `@media (hover: hover)` + `:hover` | Gated by `@media (hover: hover)` on Web so touch taps never leave sticky hover paint |
| **Focus** | `10%` (`0.10`) | `26` | `:focus-visible` only | Paired with the 3px focus ring; never triggered by mouse click alone |
| **Pressed** | `10%` (`0.10`) | `26` | `:active` / `.sm-*--pressing` | Paired with Expressive corner shape morph (Pillar 1) and Canvas ripple |
| **Dragged** | `16%` (`0.16`) | `41` | `.sm-*--dragging` / Canvas drag state | Elevated cards, reorderable list rows, slider thumbs, sheet drag handles |
| **Disabled (content)** | `38%` (`0.38`) | `97` | `color-mix(in srgb, var(--md-sys-color-on-surface) 38%, transparent)` | Text, icons, borders of disabled controls |
| **Disabled (container)** | `12%` (`0.12`) | `31` | `color-mix(in srgb, var(--md-sys-color-on-surface) 12%, transparent)` | Filled disabled surfaces (Expressive buttons use `10%` / alpha `26` per MD3 Expressive) |

### Strict `:focus-visible` separation

- **Geometry & color**: `3px` width (`FOCUS_RING_WIDTH`), `2px` outward gap
  (`FOCUS_RING_GAP`), colored with `--md-sys-color-secondary` (or `primary` on
  legacy Canvas buttons where explicitly documented; Forced Colors uses
  `Highlight` / `CanvasText`).
- **Keyboard-only visibility**:
  - **Web**: Focus rings are bound exclusively to `:focus-visible` (never plain
    `:focus` for pointer-clickable buttons, segments, tabs, chips, or menu
    items). Clicking a button with a mouse triggers only Pressed (`10%`) +
    corner morph and leaves **no sticky focus ring** after pointer release.
  - **Canvas**: Focus-ring painting checks one flag on the live DOM,
    `keyboard_focus_visible` (`Dom::set_keyboard_focus_visible` in
    `crates/surface/src/microdom.rs`; `surface-app` sets it). There is no
    `FocusModality` type. A pointer press clears the flag, so non-text controls
    paint no persistent focus ring after release. `Tab`, arrow keys and
    assistive focus set it again and the ring shows at once. Text inputs (`TextField`, `Search`, `ScrollField` edit
    mode) always show their active focus indicator on pointer click because
    keyboard typing immediately follows.

One canvas exception is planned (issue 648): the closed select shows a 3 dp
Primary outline after keyboard or pointer focus, with no focus layer, as the
canvas text field does.

---

## Pillar 4: WAI-ARIA APG Keyboard Navigation & Roving `tabindex`

Composite widgets expose **one `Tab` stop** for the entire group using **Roving
`tabindex`**: the active/focused item has `tabindex="0"` and all other items
have `tabindex="-1"`. `Tab` and `Shift+Tab` enter and leave the group in one
step. Directional keys move within the group, skip disabled items (except where
WAI-ARIA APG specifies discoverable disabled menu items), and mirror horizontal
arrows under `dir="rtl"`.

One `Tab` stop holds while the script runs. Without JavaScript there is no arrow
key handling, so each control is a `Tab` stop of its own
([behavior and keyboard](#behavior-and-keyboard-issue-509)). The table states
the target. Where the HTML track does not meet a row, its component page says
so.

| Widget | ARIA Role Structure | `Tab` Entry Target | Directional Keys | `Home` / `End` | Activation & Selection | Special Keys |
| --- | --- | --- | --- | --- | --- | --- |
| **Tabs** | `tablist` > `tab` + `tabpanel` | Active selected tab (`aria-selected="true"`) | `ArrowLeft` / `ArrowRight` (wrap, RTL-aware) | First / last enabled tab | Click or `Enter`/`Space` activates (manual or auto) | `Tab` moves from active tab into `tabpanel` |
| **SegmentedButton** | `group` or `radiogroup` > `button` (`aria-pressed`) or `radio` (`aria-checked`) | Selected segment (or first enabled) | `ArrowLeft` / `ArrowRight` (wrap, RTL-aware) | First / last enabled segment | `Enter` / `Space` selects (single-select radios may select on arrow move) | Skips `disabled` segments |
| **ButtonGroup** | `group` > `button` | First enabled or last active button | `ArrowLeft` / `ArrowRight` (wrap, RTL-aware) | First / last enabled button | `Enter` / `Space` invokes or toggles `aria-pressed` | Skips `disabled` buttons |
| **ChipGroup** | `group` / `grid` > chip actions | First enabled or last focused chip | `ArrowLeft` / `ArrowRight` (and `Up`/`Down` in grid) | First / last chip | `Enter` / `Space` activates or toggles filter chip | `Backspace` / `Delete` triggers remove action on removable Input chips |
| **RadioGroup** | `radiogroup` > `radio` (`<input type="radio">`) | Checked radio (or first enabled) | `ArrowUp`/`ArrowDown` & `ArrowLeft`/`ArrowRight` (wrap) | — (native radio behavior) | Arrow keys move focus **and** check the radio | Skips `disabled` radios |
| **Menu** | `menu` > `menuitem` / `menuitemradio` / `menuitemcheckbox` | First enabled item (`ArrowDown` from trigger) or last (`ArrowUp`) | `ArrowDown` / `ArrowUp` (wrap); `ArrowRight` opens submenu, `ArrowLeft` closes submenu (RTL mirrored) | First / last item | `Enter` / `Space` activates; single/command closes menu, multi-checkbox keeps open | **500ms Typeahead**, `Escape` closes & restores focus, `Tab` closes menu |
| **Toolbar** | `toolbar` > controls | Last focused control (or first enabled) | `ArrowLeft`/`ArrowRight` (horizontal) or `ArrowUp`/`ArrowDown` (vertical) | First / last enabled control | `Enter` / `Space` activates control | Embedded menu/split triggers follow Menu rules |
| **Carousel** | `region` (`aria-roledescription="carousel"`) > slides | Active/first focusable slide or nav control | `ArrowLeft` / `ArrowRight` scrolls & aligns next/prev item (RTL-aware) | First / last slide | `Enter` / `Space` activates interactive slide | `PageUp` / `PageDown` jumps one visible viewport |
| **List** | `list` / `listbox` > interactive rows or `option` | Active/selected row (or first enabled) | `ArrowDown` / `ArrowUp` (wrap optional; stays in list) | First / last enabled row | `Enter` / `Space` activates primary action or toggles selection | Expandable rows: `ArrowRight` expands, `ArrowLeft` collapses |
| **DataTable** | `table` / `grid` > `row` > `columnheader` / `gridcell` | Scroll region or active row/header control | `ArrowDown` / `ArrowUp` moves across selectable rows; `ArrowLeft` / `ArrowRight` across interactive cells in grid mode | `Home` / `End` (first/last cell or row) | `Space` toggles row selection; `Enter` activates sort header or cell link | Select-all checkbox syncs `checked` / `indeterminate` (`Mixed`) |
| **DatePicker** (2D grid) | `grid` > `row` > `gridcell` (day buttons) | Selected date (or today, or 1st of month) | `ArrowLeft`/`Right` (`±1 day`), `ArrowUp`/`Down` (`±1 week`, 7 days) | `Home`/`End` (start/end of week) | `Enter` / `Space` selects date (or start/end of range) | `PageUp`/`PageDown` (`±1 month`), `Shift+PageUp`/`Down` (`±1 year`), `Escape` closes modal/docked panel & restores focus |
| **TimePicker** | `dialog` / `group` > hour/minute spinbuttons or dial | Active hour input/segment | `ArrowUp`/`ArrowDown` increments/decrements unit; `ArrowLeft`/`ArrowRight` switches Hour ↔ Minute ↔ AM/PM | `Home`/`End` min/max value | `Enter` confirms time; `Tab` moves between period & action buttons | Direct numeric typing advances Hour → Minute; `Escape` cancels & restores focus |

---

## Pillar 5: Overlays, Viewport Collision Flip, Typeahead & Focus Lifecycle

### Viewport collision flip & safe clamping

Anchored overlays (**Canvas**: `Theme::menu_at`, `Theme::command_menu`,
`Theme::select`, `Theme::plain_tooltip`, `Theme::rich_tooltip`,
`Theme::docked_date_picker`; **HTML**: `<surface-menu>`, `<surface-select>`,
`<surface-tooltip>`, `<surface-split-button>`, `<surface-fab-menu>`,
`<surface-date-picker>` docked) must never clip off-screen when opened near a
viewport edge:

1. **Anchor geometry**:
   - Trigger-anchored overlays use the trigger bounding `Rect`.
   - Point-anchored context menus (`Theme::menu_at(.., (x, y), ..)`) place the
     popup at the click point `(x, y)` with `place_menu_at_point`, inside the
     viewport the runtime reports to the view (`surface_app::view_viewport`)
     unless `MenuAtOptions::with_viewport` names a smaller region. The runtime
     rebuilds a view that read the viewport when the window is resized.
2. **Primary vertical flip (`Below ↔ Above`)**:
   - Preferred placement is below the anchor (`BottomStart` / `BottomEnd`).
   - If the popup overflows the bottom safe inset (`viewport.bottom - safe_inset`)
     and there is strictly more room above the anchor, flip to `Above`
     (`TopStart` / `TopEnd`).
3. **Secondary horizontal flip (`Trailing ↔ Leading` / `Start ↔ End`)**:
   - Preferred alignment follows the logical start edge (`Start` in LTR,
     mirrored in RTL).
   - If the popup overflows the trailing viewport edge and fits better on the
     leading side, flip `Start ↔ End` (`data-sm-placement` updated on Web).
4. **Safe viewport inset clamp & internal scroll**:
   - After flipping, clamp `x` and `y` within `[safe_inset, viewport - safe_inset]`
     (default `safe_inset = 8dp`).
   - If content height still exceeds available viewport height, constrain
     `max-height` to the available band and enable vertical scrolling inside the
     popup panel.

### 500ms Menu & Select typeahead buffer

When a `Menu` or exposed `Select` popup is open:

- Typing any printable character (without `Ctrl` / `Meta` / `Alt`) appends the
  lowercased character to an ephemeral typeahead buffer and resets a **500 ms**
  inactivity timer.
- Focus immediately moves to the first enabled item whose visible label starts
  with the buffer. A single character searches forward cyclically from the item
  after the focused one (WAI-ARIA APG); a longer prefix keeps the focused item
  when it still matches. Repeating the same single letter cycles through items
  starting with that letter.
- After 500 ms without keystrokes the buffer clears. Web clears it when the
  menu closes. Canvas keeps the buffer per menu ID (or in a caller-owned
  `SharedMenuTypeahead`), so it survives the rebuild that each typeahead focus
  message causes, and times it with the host clock (`Runtime::set_time`), never
  `std::time::Instant::now`, which panics on `wasm32-unknown-unknown`.
- Canvas builders with typeahead: `command_menu_with_typeahead`,
  `command_menu_at_with_typeahead`, `select_with_typeahead` (each with a
  `*_state` variant), and `menu_at` / `menu_at_with_options` for item views
  whose root is a `MenuItem` with a stable ID.
- Pressing `Space` while the buffer is active continues matching multi-word
  labels instead of immediately activating the item; pressing `Space` with an
  empty buffer activates the focused item.

### Modal focus trap & mandatory focus restoration

- **Modal overlays** (`Dialog`, Modal `NavigationDrawer`, Modal `BottomSheet`,
  Modal `SideSheet`, Full-Screen `SearchView`, Modal `DatePicker` / `TimePicker`):
  - Opening traps keyboard focus inside the modal surface (`<dialog>.showModal()`
    on Web; modal focus scope in Canvas) so background controls cannot receive
    focus or pointer activation.
  - Initial focus moves to the designated primary focus target (e.g. first
    interactive input, active date cell, or close button).
  - A dialog that the server renders open becomes modal when
    `<surface-dialog>` upgrades it. Without JavaScript it
    stays in place and is not modal.
- **Focus restoration**:
  - Closing **any** overlay (modal or anchored popup) via `Escape`, scrim /
    outside click, dismiss button, or selecting a command **must restore focus
    to the invoking trigger element** (or explicit `restore_focus_to` fallback ID
    when the trigger was removed from the tree).
  - Exception: pressing `Tab` inside a non-modal anchored menu closes the menu
    and lets focus advance naturally to the next/previous control in document
    order.

### Escape layer isolation

Overlays maintain an active-layer discipline so inner popups never accidentally
dismiss their parent modal:

- When a `Tooltip`, `Menu`, `Select`, or `Combobox` suggestion list is open
  inside a `Dialog`, `BottomSheet`, `SideSheet`, or Modal `NavigationDrawer`:
  - Pressing `Escape` **once** closes **only the innermost open overlay**, calls
    `event.stopPropagation()` / `event.preventDefault()` (Web) or consumes the
    key event in the inner layer (Canvas), and restores focus to the inner
    trigger inside the parent modal.
  - Pressing `Escape` a **second time** (when no inner overlay is open) closes
    the parent `Dialog` / `Sheet` / `Drawer` and restores focus to its opener.
- On Web only an open inner overlay that contains the focused element blocks
  the outer layer, and the outer layer also skips an Escape whose
  `defaultPrevented` is set. `<surface-search>` and the docked
  `<surface-date-picker>` close when focus leaves them, so no stale open state
  is left behind. A visible tooltip takes the first Escape in the capture
  phase. A `cancel` close request (no key) on a modal sends Escape to the
  focused inner overlay first.

---

## Pillar 6: Progressive Enhancement & Strict CSP Safety (HTML Track)

All 40 HTML families in `surface-material-html` follow strict progressive
enhancement and Content Security Policy rules:

1. **Zero-JS semantic HTML fallback**:
   - Every control emits standard semantic Light-DOM elements (`<button>`, `<a>`,
     `<input>`, `<select>`, `<dialog>`, `<details>`, `<nav>`, `<table>`,
     `<progress>`, `<hr>`).
   - Without JavaScript, links navigate, submit buttons and forms validate and
     submit, radios/checkboxes/switches/selects/ranges work natively, and
     server-rendered `open(true)` dialogs, standard drawers, sheets, menus, and
     tabs display. Their links and submit buttons work. Their other controls do
     nothing: a close button, a tab button, a calendar day. A closed menu,
     modal drawer or modal sheet cannot be opened. A server-open modal drawer
     is in the page flow without a scrim (see
     [navigation](material-web/navigation.md)).
   - Custom element wrappers (`<surface-*>`) live in the Light DOM with **zero
     Shadow DOM** so native `<label for>`, form participation, and
     `@layer surface-material` CSS always work.
2. **Strict CSP compliance (`surface-elements.js` & HTML builders)**:
   - Zero `eval()`, zero `new Function()`, zero `setTimeout(string)`.
   - Zero dynamic HTML string injection (`innerHTML`, `outerHTML`,
     `insertAdjacentHTML`, `document.write`).
   - Zero inline `<script>`, zero inline `<style>`, and zero `style="..."`
     attributes emitted by components or written by `surface-elements.js`.
   - All runtime visual and placement updates happen strictly through CSS
     classes (`.sm-*`), semantic ARIA attributes, and `data-sm-*` attributes
     (e.g., `data-sm-placement`, `data-sm-density`, `data-sm-motion`,
     `data-sm-open`).
   - All event listeners attach through an `AbortController` created in
     `connectedCallback()` and aborted in `disconnectedCallback()` to guarantee
     leak-free lifecycle cleanup.

---

## Shared rules for HTML components

Added for [issue 505](https://github.com/chrischeng-c4/surface/issues/505).
Each page in [`material-web/`](material-web.md) has a "Material rules" table
for its family. A rule marked "planned" is not met by the code yet.
The rules below apply to the families of that batch now, and to the other
families when [epic 504](https://github.com/chrischeng-c4/surface/issues/504)
reaches them.

Source names: **Compose** and `…Tokens` are files in androidx commit
[`2a557f0e`](https://github.com/androidx/androidx/tree/2a557f0e20dbad3033b81022a291279effeead1d/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3).
**Canvas** is `surface-material`. Where the canvas and Google differ, HTML
follows the canvas, and the rule says so.

| Topic | Rule | State |
| --- | --- | --- |
| State order | One state layer at a time. Pressed, then focus, then hover. Disabled has no layer | Met for the families of issue 505 |
| Focus with hover | A keyboard-focused control shows its focus color and ring under the pointer too. A hover rule must not override a focus rule | Met for the families of issue 505 |
| Contrast | Each label and action is at least 4.5:1 against what is behind it, in light and dark. Disabled parts are left out | Met for the families of issue 505 |
| Forced colors | Text and edges use system colors. Selected uses `Highlight`, disabled uses `GrayText`, focus stays visible. A state is never shown by a fill alone | Met for the families of issues 505 and 508; the tables on the component pages say what stays |
| Right-to-left | Layout, motion and fills mirror under `dir="rtl"`. Clocks, circular progress and media controls do not ([Material 3](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl)) | Met; see each family table |
| Long text | Text wraps or ends in an ellipsis inside its component. It never leaves its box, and the page has no sideways scroll at 390 wide. Each family table says which | Met for the families of issue 505 |
| Hit area | What looks like one target is one target. On a coarse pointer or `data-sm-target="touch"` it is at least 48 × 48 | Met for the families of issue 505 |

### Right-to-left and forced colors (issue 508)

Each component page has a table for
[issue 508](https://github.com/chrischeng-c4/surface/issues/508). The shared
rules above apply.

- **States.** "Met" rows are met by the code. The
  [computed style check](verification.md#html-computed-style-check) has cases
  for the forced colors and disabled rows, and for the right-to-left rows that
  issue 508 changed. The list keys are checked in
  `scripts/elements-js-probe.mjs`. Some right-to-left rows that needed no
  change were only seen in headless Chrome on 2026-12-20 and have no case.
- **Direction** comes from the nearest `dir` attribute, read with `:dir()`, also
  `dir="auto"`. It does not come from the CSS property `direction`. A part with
  its own `dir` in a page of the other direction follows its own. The arrow keys
  of `surface-elements.js` read the computed direction, so set `dir` and do not
  set `direction` alone.
- **Platform** as a source means the forced colors palette: selected is a
  `Highlight` fill with `HighlightText`, or a `Highlight` edge; disabled is
  `GrayText`; links are `LinkText`; edges are `CanvasText` or `ButtonText`.
- **Highlight fill.** Chrome paints a backplate behind text in forced colors.
  Computed style does not show it. An element with a `Highlight` fill sets
  `forced-color-adjust: none`. Icons inside it then need `HighlightText` too,
  and its focus ring names a system color. One rule in `base.css` does this for
  every family. A test checks the computed values and the pixels.
- **Selected and disabled.** No `Highlight` fill: text and icons are
  `GrayText`, and `forced-color-adjust` stays `auto`. A check mark or a shape
  tells the selected one apart where the family has one. Other parts have a
  1 px `GrayText` edge. One rule in `base.css` does this for every family.
- **Slots of a selected row.** Buttons, fields, labels and links keep the
  system colors, with all that they hold. Other content is `HighlightText`.
- **Errors.** The palette has no error color, so the error text carries the
  state.
- **Disabled in normal colors** follows the table of
  [pillar 3](#pillar-3-interaction-state-layers--strict-focus-visible):
  content and edges `on-surface` 38 %, filled containers `on-surface` 12 %,
  written as `color-mix(in srgb, var(--md-sys-color-on-surface) N%, transparent)`.

**Mirrored symbols.** A directional `MaterialSymbol` mirrors in right-to-left,
whether the component draws it or the caller passes it. A custom SVG is the
app's job. The icon markup of a listed symbol has the class `sm-icon--mirror`,
and one rule in `base.css` flips it. `MaterialSymbol::mirrors_in_rtl` says which
symbols are listed. The list starts from the symbols, of the 109 in
the token crate, that Google marks `matchTextDirection` in
[Flutter's icon list](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/packages/flutter/lib/src/material/icons.dart).

| Mirrors | Reason |
| --- | --- |
| `ArrowBack`, `ArrowForward`, `ChevronLeft`, `ChevronRight` | Back and forward follow reading order |
| `Send` | Material names it |
| `Undo`, `Redo` | The arrow points back or forward in reading order |
| `OpenInNew` | The arrow leaves toward the end side |
| `List`, `Sort` | Bullets and line starts sit on the start side |
| `Label` | The tag points toward the end side |

| Does not mirror | Reason |
| --- | --- |
| `Help` | Material mirrors it for some languages only; HTML knows only the direction |
| `CallSplit` | Flutter marks it, but a fork has no reading order |
| `Login`, `Logout` | Doubtful: an arrow and a door. Flutter does not mark them |
| `PlayArrow`, `Pause`, `SkipNext`, `SkipPrevious`, `VolumeUp`, `VolumeOff` | Material keeps media controls left-to-right |
| `Refresh`, `Sync`, `History`, `Schedule` | Material keeps clocks and circular movement |

All other symbols do not mirror: their meaning has no reading direction.

The HTML style sheets write their sizes as CSS values. They do not read the
token crate. The [computed style check](verification.md#html-computed-style-check)
is what keeps them equal to it.

---


## Behavior and keyboard (issue 509)

Each component page has a "Material rules" table for
[issue 509](https://github.com/chrischeng-c4/surface/issues/509). These rules
are shared. "Planned" rows are not met by the code yet. What the code did was
measured in headless Chrome on 2026-12-20 with mouse, wheel, key and touch
input, with and without the script.

Source names: **APG** is the
[WAI-ARIA Authoring Practices](https://www.w3.org/WAI/ARIA/apg/). **ARIA** is
[WAI-ARIA 1.2](https://www.w3.org/TR/wai-aria-1.2/).

| Topic | Rule | Source | State |
| --- | --- | --- | --- |
| Tab order without the script | Tab reaches each enabled link and button that does something. The server writes no `tabindex="-1"` on it. One exception: the calendar of a date picker with `open(true)` keeps its buttons as Tab stops though they do nothing, because hiding them would hide the calendar that the application asked to show | Pillar 6 | Met for lists, menus, split buttons, FAB menus, segmented buttons and button groups |
| Before the script runs | Tab stops are the native ones. When the element upgrades, a focused row or item keeps its focus and becomes the one stop | Surface rule | Met for lists, menus, split buttons, FAB menus, segmented buttons and button groups |
| One Tab stop with the script | Each list, menu, segmented button and button group has one. The script sets it when the element upgrades | Pillar 4; [APG listbox](https://www.w3.org/WAI/ARIA/apg/patterns/listbox/), [APG menu](https://www.w3.org/WAI/ARIA/apg/patterns/menubar/). For a button group without selection it is a Surface rule | Met |
| Items added later | Each of those elements watches its own subtree with a `MutationObserver` (children, `disabled`, `hidden`, `aria-disabled`, and `open` for a disclosure) and sets `tabindex` again. The stop is the focused item, else the current one if it is still there, enabled and shown, else the selected one, else the first | Surface rule | Met for lists, menus, split buttons, FAB menus, segmented buttons and button groups; also the toolbar |
| Parts that need the script | A part that does nothing without the script has `display: none` until its custom element is defined (`:not(:defined)`). See [parts that need the script](#parts-that-need-the-script) | Surface rule | Met for the slider bubble, the bottom sheet handle, the scroll field, the date picker toggle and the new buttons of its `confirm`; planned for the rest |
| Server-open modals | A modal sheet, drawer or date picker that the server rendered open becomes modal when its element upgrades, as a dialog does. It happens in the same task as the upgrade; only the first focus waits a microtask | [APG modal dialog](https://www.w3.org/WAI/ARIA/apg/patterns/dialog-modal/) | Met for dialogs, sheets, date pickers and the modal drawer |
| Server changes | An element that the application re-renders in place follows the new open state and value | Pillar 6 | Met for the components in [changes of a host](material-web.md#changes-of-a-host-issue-577), the value of a scroll field, a new calendar of a date picker and the value under its `confirm` draft |
| Events | A value that the user commits fires `input` where the native control does, then one `change`. A draft that is cancelled fires none | Platform | Met for the scroll field and the date picker with `confirm`. Planned for the other new paths |
| Page behind a modal | It does not scroll. See below | [APG modal dialog](https://www.w3.org/WAI/ARIA/apg/patterns/dialog-modal/): content outside is inert | Met for dialogs, sheets, date pickers and the modal drawer |
| Press or drag | On a handle that can be dragged, a pointer that moves under 6 px on each axis is a press; from 6 px on it is a drag. It is the `SLOP` of the canvas (`surface-app/src/drag_motion.rs`) | Surface rule | Met for the bottom sheet handle |
| `aria-haspopup` | A menu trigger has `menu`, and the date picker toggle has `dialog`, as today. The script adds nothing to a trigger that the application owns, also not one that opens a dialog, sheet or drawer. The application may write `aria-haspopup="dialog"`, and the script keeps it | ARIA `aria-haspopup`: it fits a trigger that shows it opens a popup, and authors are advised to avoid it otherwise | Met |
| Links in an overlay | A link that closes a dialog, sheet or modal drawer also goes to its address. See [links in overlays](#links-in-overlays-issue-553) | HTML link behavior; [APG modal dialog](https://www.w3.org/WAI/ARIA/apg/patterns/dialog-modal/) | Met |

### How the one stop works

`surface-elements.js` has one helper for it. The observer does not watch
`tabindex`, which is all the helper writes, and it stops when the element
leaves the page.

- A menu and a FAB menu start on the first enabled item, also when a later one
  is checked.
- A segmented button or button group inside a `<surface-toolbar>` has no stop
  of its own. The toolbar has one for all its controls.
- A list in a row of another list shares the stop of the outer list.
- The `<summary>` of a disclosure row is a native Tab stop of its own, so a list
  with disclosure rows has more than one Tab stop. The rows of a closed
  disclosure take no stop, and the arrow keys skip them.
- The combobox of a search has one stop, its input. Without the script, Tab
  reaches the link or button of each suggestion of an open search.
- The elements watch the list, menu or group inside them. An application may
  replace the items or the whole container; the new one gets one stop too. See
  [content that the application replaces](material-web/web-components.md#content-that-the-application-replaces-issue-549).
- An application that replaces the focused item loses its focus, as with any
  DOM change. The group keeps one stop. A menu and the other overlays put the
  focus back.
- A dialog that the server rendered open becomes modal at once. Only the focus
  waits a microtask, until the groups inside it upgraded, so it goes to the stop
  of a group. That also holds for a dialog that the application inserts later.
  Focus that the application put inside it stays.

### Parts that need the script

`@media (scripting: none)` is not enough: it misses a script that is blocked,
late or failed. The rule uses `:not(:defined)` on the host, for example
`surface-time-picker:not(:defined) .sm-time-picker__segments`.

Measured in Chrome 159 with the time picker, a module script from a local
server:

| Rule | Script | Result |
| --- | --- | --- |
| `display: none` | On time, 10 loads | No paint before the element was defined, no layout shift |
| `display: none` | 600 ms late | The parts appear later; layout shift 0.026 |
| `display: none` | Not loaded | The native input only, no shift |
| `visibility: hidden` | On time, 10 loads | A shift in 1 load (0.103) |
| `visibility: hidden` | 600 ms late | Layout shift 0.103 |

So the choice is `display: none`. A late script still moves the layout once.
Each code change measures its own part. The time picker is in the table. Two
scroll fields with text below them and a late script: layout shift 0.009 in
headless Chrome at 1280 by 700.

### Links in overlays (issue 553)

One rule for the HTML dialog, the sheet (modal or standard) and the modal drawer
([issue 553](https://github.com/chrischeng-c4/surface/issues/553)). A *close
link* is an `<a href>` that has the close attribute of the overlay
(`data-sm-dialog-close`, `data-sm-sheet-close`, `data-sm-drawer-close`), or is
inside or around the element that has it. A *destination* is a
`.sm-drawer__link` with `href` in a modal drawer.

- A plain click or Enter on a close link closes the overlay, and the browser
  follows the link. The script does not call `preventDefault()`. A close
  `<button>` stays as it is and submits no form.
- A click that the browser sends somewhere else leaves the overlay open: a
  modifier key, the middle button, a `target` other than this page, or
  `download`.
- A destination closes the modal drawer on a plain click, with no close
  attribute. The standard drawer does not change.
- A destination also closes the drawer when the application handles the click
  and calls `preventDefault()`. A single-page application does that to route by
  itself, and `defaultPrevented` cannot tell that from "keep the drawer open".
  A route that left the drawer open would leave the new page inert, so the
  drawer closes. To keep it open, give the link
  `data-sm-drawer-keep-open`.
- The overlay closes during the click, so the page lock ends before the browser
  scrolls.
- Focus after a link to a part of the same page (`#section`): the browser moves
  the position and the start of the Tab order to the target. The script does not
  move the focus, so neither is undone. It returns the focus to the trigger when
  the target is not shown, for example a hash route or a target inside the
  overlay that closed, and when the application called `preventDefault()`. An
  empty `#` and `#top` count as shown: the browser goes to the top of the page.
  In a modal overlay the browser has then already put the focus back on the
  trigger.
- In the other cases the focus returns to the trigger, as before. After a link,
  that focus does not scroll the page. If the application moved the focus after
  the overlay closed, it stays there.

### Page lock behind a modal

The page does not scroll behind a modal dialog, side sheet, bottom sheet,
date picker or navigation drawer of the HTML track.

- The lock acts on the element that gives the viewport its overflow: `<html>`,
  or `<body>` when the computed overflow of `<html>` is `visible` and that of
  `<body>` is not. Locking the wrong one can move the page: with
  `html, body { height: 100% }` and `body { overflow: auto }`, a rule on
  `:root` moved the page from 500 to 0.
- CSS cannot read which element it is. When the element upgrades (once for all
  elements that upgrade together), and before each `showModal()` of the
  element, it reads both and sets
  `data-sm-scroll-lock="body"` on `<html>`, or removes it. While a Surface
  modal is open it reads nothing, because the lock itself changes the answer.
- Two rules in `base.css` set `overflow: hidden !important` on that element
  while `:root` `:has()` a `.sm-dialog`, `.sm-sheet`,
  `.sm-date-picker__dialog` or `.sm-drawer--modal` that matches `:modal`. An `!important` declaration
  in a cascade layer wins over every application rule outside a layer. No
  inline style is used, so a strict `style-src` policy allows it.
- The lock follows the modals that are open, not a count. It ends when the last
  one closes or leaves the document. Nested modals keep it, also when the outer
  one closes first. A modal that the application opens itself locks too.
- The scroll position does not change. A long modal still scrolls its own
  content.
- A scrollbar that takes width must not make the page jump. In the same read,
  the element sets `data-sm-scrollbar` on `<html>` if `innerWidth` is larger
  than the client width and the computed `scrollbar-gutter` of `<html>` is
  `auto`, and removes it if not. A third rule then adds
  `scrollbar-gutter: stable !important` on `<html>`. Behind the scrim the
  scrollbar becomes an empty gutter. A page with a gutter of its own keeps it.
- A server-open modal inside another server-open one waits a microtask, so that
  the outer one opens first and the inner one stays on top. The page behind is
  inert in that moment too.
- A browser hides a modal `<dialog>` whose `open` attribute is removed, and
  keeps it modal: the page would stay inert and locked. A re-render of the
  server can do that. The dialog, sheet, date picker and drawer elements watch
  the attribute: they set it again and call `close("")`, so `close` fires and the
  focus returns once. It holds however the modal was opened.
- When `showModal()` throws on a server-open modal, it keeps its `open`
  attribute and stays as the server rendered it.

Measured with these rules in a test page: Chrome 159, classic 15 px scrollbar,
wheel over the scrim and over the surface, Page Down, Arrow Down, End, and a
touch drag on the scrim.

| Page | Without the lock | With the lock |
| --- | --- | --- |
| Plain; `html { overflow-y: scroll }`; `html { overflow: auto !important }` | The page moves | Stays at 500 |
| `height: 100%`, `body { overflow: auto }`, `<html>` visible | The page moves | Stays at 500; the lock is on `<body>` |
| The same with `html { overflow-y: auto }`: `<body>` scrolls itself | Does not move | Does not move, no jump |
| The application's own scroll container, modal inside or outside it | Does not move | Does not move |
| Nested modals, outer closed first; open modal removed from the document | - | Locked while one is open, then free |

The elements probe holds these cases: the pages above, `overflow-x: hidden` on
`<body>` and on both elements, a gutter of the page's own and an app shell with
the modal outside it. It crosses each page with the dialog, and each other kind
of modal with the plain page.

Without the gutter the content width went from 985 to 1000; with it, it stayed
985, also when the lock was on `<body>`. A test measures the width with
`document.body.getBoundingClientRect()`: the `clientWidth` of the root changes
with `scrollbar-gutter`.

What stays:

- A scroll container that is not the viewport is not locked: a `<body>` that
  scrolls itself, or a panel of the application. Wheel, touch and keys leave it
  still in Chrome because the page behind a modal is inert, not because of the
  rule; a script can move it.
- An inline `!important` overflow on `<html>` or `<body>` wins.
- An application rule with `!important` in a cascade layer that is declared
  before `surface-material` wins too.
- The rules do not see a modal in a shadow root.
- A modal in an iframe locks only its own document.
- A page that styles its scrollbar with `::-webkit-scrollbar` shifts by the
  scrollbar width. Chrome ignores `scrollbar-gutter` there.
- A browser without `:has()` does not lock.
- A modal `<dialog>` that no Surface element manages is not watched: removing
  its `open` attribute leaves the page inert. Close it with `close()`.
- The target element and the scrollbar are read when the element upgrades and
  before each `showModal()` of the element, not before the application's own
  `showModal()` call. Such a modal is locked with what was read last.
- Elements that upgrade together share one reading. If the CSS of the page
  changes in that same task, a `showModal()` that the application calls uses
  the older reading. Every modal that Surface opens reads again.
- Safari, Firefox and touch hardware were not measured.

The canvas track has its own rule: see
[input in a host page](web-embed.md#input-in-a-host-page).

---

## Cross-references

- [Material components (Canvas)](material.md)
- [Material components for HTML pages](material-web.md)
- [Light-DOM Web Components (`surface-elements.js`)](material-web/web-components.md)
- [Context menu (Canvas)](context-menu.md)
- [Expressive UX & Density Stitch boards](stitch-md3/expressive-ux-density.md)
- [Roadmap](roadmap.md)
