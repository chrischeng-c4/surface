# Using Surface from another repository

Surface crates are not published on crates.io yet. Depend on them by Git
revision (`rev`) or tag from `https://github.com/chrischeng-c4/surface`.

## Toolchain and pins

- **Workspace version:** see `[workspace.package]` in the
  [root manifest](../Cargo.toml) at the revision you use. For a released
  source snapshot, see the [GitHub releases](https://github.com/chrischeng-c4/surface/releases).
- **Tested toolchain:** Rust `1.96.1` via rustup (no `rust-version` MSRV is
  enforced yet).
- **One revision per consumer:** pin every Surface crate in your workspace to
  the exact same Git `rev`.
- **Native pins:** `wgpu = "24.0.5"`, `winit = "0.30.13"`, `taffy = "0.7.7"`,
  and workspace-vendored `third-party/glyphon`, `third-party/cosmic-text`,
  `third-party/accesskit-macos`, and `third-party/accesskit-winit`. A consumer
  that also depends on `wgpu` or `winit` directly should match these versions
  to avoid duplicate crate graphs.
- **WebAssembly pin:** `surface-platform` pins `wasm-bindgen = "=0.2.130"`.
  Host web frameworks (such as `faberline/weave`) that embed a Surface canvas
  must pin the same exact `wasm-bindgen` version.

## Next release (unreleased)

### Theme font families (issue 674)

Applications can now set a Brand and Plain font family once on `Theme`, and
every text drawn by `surface-material` components uses them.

```rust
use std::sync::LazyLock;
use surface::FontFamily;
use surface_material::{typography::TypeFamilies, Theme};

static FONTS: LazyLock<TypeFamilies> = LazyLock::new(|| {
    TypeFamilies::new(
        FontFamily::Named("MyBrand".into()),
        FontFamily::Named("MyPlain".into()),
    )
});

let theme = Theme::light().with_type_families(&FONTS);
```

- **Default unchanged:** without calling `with_type_families`,
  `theme.type_families` is `None` and every component paints exactly as
  before using `FontFamily::Default`.
- **Why `&'static TypeFamilies`:** `Theme` derives `Copy` and its `with_*`
  methods take `self` by value. Storing `Option<&'static TypeFamilies>` keeps
  `Theme: Copy` and avoids breaking existing callers.
- **Preserved across derivations:** `with_color_scheme`, `sync_derived_colors`,
  and forced-colors themes preserve `type_families`.
- **Per-component overrides win:** the special family options from #396
  (`with_value_font`, `headline_font`, `supporting_font`) still override the
  theme family where supplied. With a theme font set, a text field placeholder
  uses the theme's Plain family instead of `FontFamily::Default`.
- **Unknown families:** a named family that no loaded face carries falls back
  to the default family, as before.
- **App-supplied text:** text nodes built by the application and passed to a
  component keep their own style.
- **Impact on struct literals:** `Theme::type_families` is a public field so
  `Theme { ..., ..Theme::light() }` keeps compiling. Applications that start
  from `Theme::light()` or `Theme::from_seed()` need no change. Applications
  that construct `Theme` by naming every field explicitly must add
  `type_families: None`.
- **`surface::Node` addition:** `placeholder_font_family(FontFamily)` and
  `font_family_for_placeholder()` are added alongside the existing
  `placeholder_uses_default_font()` and `uses_default_font_for_placeholder()`.

### VirtualList scrollbar color and full-list range (issue 673)

- Added `VirtualList::foreground(Color)` to set the scrollbar color on the
  list's clipping node. Without calling it, the bar keeps its existing default
  color. No existing API changes. On a dark theme or with forced colors, the
  caller must pass `foreground(...)`, or the scrollbar cannot be seen.
- The scrollbar of `VirtualList` measures the whole list (`VirtualListOptions::total_height()`)
  and follows `state.scroll_offset + style.scroll_y`. Thumb drag and track
  clicks send the existing `VirtualListEvent::Scrolled` event without any new
  event variant or new public method on `surface::Node`.
- `Runtime::scroll_metrics`, `Runtime::scroll_to`, and `LayoutReport::node`
  continue to measure the mounted rows. `VirtualListState::scroll_offset()`
  is the application offset; it can be `0` while the displayed position is
  shifted within the mounted rows.
- `stick_to_bottom` on a `VirtualList` follows the bottom of the mounted rows,
  except that dragging or clicking the scrollbar away from the end of the whole
  list pauses following until the position changes again, reaches the end, or
  receives `Latest` / a position request.
- Offsets remain `f32` (exact for 10,000 rows of 40 px; steps exceed 1 px above
  roughly 16.7 million px).

## Upgrading to v0.28.0

No application needs a change of its code. The public Rust API is the same.
From an older version, read [v0.27.0](#upgrading-to-v0270) too (added fonts
and widths).

- With the HTML components, take the style sheet and the script from this tag,
  together. The first line of the style sheet names `v0.28.0`; nothing else in
  them changed.

### Text shaped once across widths and alignments (issue 685)

`TextSystem` in `surface-wgpu` now shapes plain text and styled spans once per
`(text, style)` and reuses those shaped lines across widths, alignments, and
painting.

- No application code changes, no public API changes, and no visual or layout
  changes.
- Text caches are bounded by a combined budget of about 107 MiB of heap bytes
  (a normal window stays at a few MiB), with two exceptions: each cache's large
  pool may keep one over-budget entry while it is used (dropped once idle for
  4,096 lookups), and the wrapped painted lines cache counts only text bytes
  (256 KiB) while always keeping at least two entries (for the measure and paint
  of one long text), not the heap bytes of its buffers. Actual memory for long
  wrapped texts can therefore exceed 107 MiB. See
  [Shaped text cache](architecture.md#shaped-text-cache).
- Adding a font with `add_font`, `add_shared_font`, or `add_font_file` clears
  all text caches.

### Per-layout text measurement memoization (issue 683)

During a single `LayoutEngine::compute`, each text, wrapped-text, and span node
is now measured at most once per width limit, avoiding repeated shaping inside
deeply nested auto-sized flex containers.

- No application code changes; computed bounds and clips are unchanged.
- Cached answers are cleared at the end of every `compute` call, so adding
  fonts or changing measurer behavior between frames works as before.
- `MeasuredGroupLayout` nodes are not memoized by `LayoutEngine` because the
  trait contract does not guarantee that `measure` depends only on its
  children, available width, and `TextMeasurer`.

### Faster CJK fallback when symbol or emoji faces are added (issue 678)

When an application adds symbol or emoji faces alongside a Latin primary face
(for example a terminal adding Menlo, Apple Symbols, STIX Two Math, Zapf
Dingbats, Apple Braille and Apple Color Emoji), fallback faces whose character
map lacks the missing CJK characters are now skipped without shaping them.

- No application code changes and the shaped layout is unchanged.
- Applies to Han unified ideographs, unvoiced Kana, and in left-to-right runs
  fullwidth forms and non-combining CJK punctuation; characters with canonical
  or Hangul-shaper decompositions, combining marks, variation selectors,
  ideographic space, and fullwidth forms and CJK punctuation in right-to-left
  runs still take full fallback. If any character in the missing clusters is
  outside that safe set, or if there are more than 32 distinct missing
  characters, the full fallback path runs for that run.

## Upgrading to v0.27.0

No application needs a change of its code. The public Rust API is the same.
From an older version, read [v0.24.0](#upgrading-to-v0240) too.

- If your application adds a font, look at its default text: it is drawn with
  the bundled font again, and widths change.
- With the HTML components, take the style sheet and the script from this tag,
  together. The first line of the style sheet names `v0.27.0`; nothing else in
  them changed.

### Character grids and added fonts (issue 652)

After a font is added with `add_font`, `add_shared_font` or `add_font_file`,
the character grids are drawn with it, also the rows that were drawn before.

### Default text and added fonts (issue 670)

With the bundled fonts, a face that an application adds changes default text
only when it carries the name of the default family, Tuffy.

Before, a face could take over default text of normal weight when its name is
in a fallback list of the platform, for example Menlo or Apple Symbols on
macOS, DejaVu Sans on Linux and Segoe UI on Windows.

- An application that added such a face sees its default text change back to
  the bundled Noto Sans CJK TC, also in the character grids, in `TextSpan` and
  in text that wraps at words. Widths change with it.
- To keep the other face, name its family:
  `FontFamily::Named("Menlo".into())` in the `TextStyle`.
- Characters that Noto Sans CJK TC does not have still come from the added
  faces, in the same order as before. A face of the fallback list is tried
  before Tuffy, which has a few letters that Noto lacks (`Ą ę Ł ő`, some
  Greek and Cyrillic).
- A monospace `TextSpan` keeps the added face that it had, for example
  Menlo. It asks for the family `monospace`, so until issue 671 its face
  depends on the added faces when none has that name.
- Text that now uses Noto shows an older fault: U+FE0F after some symbols
  gives an empty box (issue 677).
- Two cases differ for an application that gives `with_cjk_font` a face of
  its own. With a face that is not of weight 400, added faces of weight 400
  are tried for missing characters in the order they were added. With a font
  collection, Chinese text comes from its first regular face once a face is
  added.
- An italic span still takes an added italic face of any name when the
  default family has no italic face, because no bundled face is italic.
- An italic face with the name of the default family no longer changes the
  weight of upright text.
- Without `bundled-fonts` nothing changes.

### Accents over their own letter (issue 676)

The bundled Noto Sans CJK TC has no glyph for letters such as `ź Ć ż`. The
shaper draws them as the letter and a mark, and the face gives no position for
the mark, so it was drawn over the next character. The shaper now places such
a mark over or under its letter. The word keeps its typeface.

- Marks are moved only when the face has a `GPOS` table, they are combining
  diacritical marks (U+0300 to U+036F) above or below a letter or a spacing
  accent such as `¨`, and the middle of the ink of one of them is at or past
  the end of it. A face that places its marks, or draws them back over the
  letter, looks as before.
- Overlays such as U+0338, the horn U+031B, marks at the upper right such as
  U+0358 and marks over two letters such as U+0361 are left where the face
  draws them.
- Added faces change too when they draw another such mark there. About 50 of
  223 faces with `GPOS` on macOS move at least one pair of a letter and a
  mark, among them Hiragino, Times New Roman, Courier New and Tahoma. A
  Chinese character is a letter, so a mark after it is placed over it.
- This is for text from left to right, in the scripts for which the shaper may
  place marks by itself, such as Latin, Greek and Cyrillic. Thai, the Indic
  scripts and Hangul are shaped as before. HarfBuzz leaves the mark where the
  face draws it.

### Scrollbars of Material components (issue 653)

A canvas component paints its scrollbar in the content color of the surface
that the bar is on. Before, it was a fixed dark color, which was hard to see
on a dark surface.

- The color is `on_surface` of the theme. Under forced colors it is
  `CanvasText`.
- A plain tooltip sits on `inverse_surface` and uses `inverse_on_surface`.
  An expressive vertical menu uses the content color of its palette.
- An application needs no color of its own for the bar. To change it, change
  the color scheme of the `Theme`. There is no hook for the color.
- A Basic dialog that scrolls keeps its content out from under the bar. The
  body is 10 dp wider, into the side padding of the dialog. The content does
  not move and keeps its width.
- A command menu at a point already keeps this room. An anchored command menu
  keeps it in the row padding of 12 dp. At `Density::Compact` and
  `Density::Dense` that padding is 8 dp, so the bar covers 2 dp of it.
- There is no option for the space, and no hook for it.
- A panel that can take the focus itself (a dialog, a sheet, a picker or a
  menu panel) shows its focus ring for keyboard and assistive focus only, not
  after a click with the pointer. This holds in every theme. A ring in the
  color of the `foreground` is now light in a dark theme. Before, it was hard
  to see.

An application that draws its own scroll area sets `Style::foreground` on the
node that clips. The bar uses that color.

## Upgrading to v0.26.0

No application needs a change of its code. The public Rust API is the same.
From an older version, read [v0.24.0](#upgrading-to-v0240) too.

- Upgrade if your application shows text of others.
- With the HTML components, take the style sheet and the script from this tag,
  together. The first line of the style sheet names `v0.26.0`; nothing else in
  them changed.

### Very long syllables and words

Some very long text could stop the application. It is laid out now. Upgrade if
your application shows text of others.

### Long text

Some unusual text is shaped in less time. The layout does not change.

### Faster character grids with non-ASCII text

A `CellGrid` row is split into parts when some of its text misses the cell
columns, such as Han characters of a face that are not exactly two cells wide,
emoji or Hebrew. The rows and screens of a renderer now share the shaped
characters and clusters of those parts, so a new screen with such text is ready
sooner. A part with two colors or styles is not shared. The picture and the API
do not change. The limit of the row cache is still 64 MiB, and it counts the
shared parts too.

## Upgrading to v0.25.0

Nothing to do: Surface has no changes, it is the same as `v0.24.0`. The
number follows Weave ([why](releasing.md#rules)). From an older version, read
[v0.24.0](#upgrading-to-v0240) too.

## Upgrading to v0.24.0

Most applications need no change. The public Rust API grew and lost nothing.
From an older version, read [v0.23.0](#upgrading-to-v0230) too.

- Canvas tab labels no longer break inside a word at a text scale up to 1. They
  end in an ellipsis when they do not fit.
- If your code paints `ExtendedPaintOp` itself, it needs an arm for
  [wrapped text](#text-that-wraps-at-words).
- With the HTML components, take the style sheet and the script from this tag,
  together. The first line of the style sheet names `v0.24.0`; nothing else in
  them changed.

### Text that wraps at words

`Node::text_wrap(TextWrap::words().max_lines(2))` wraps static canvas text at
word boundaries only, stops at the line limit and ends what it cuts in an
ellipsis. Nodes without the option are unchanged. See
[decision 0010](decisions/0010-canvas-text-wraps-at-words.md).

- Canvas tab labels use it at a text scale up to 1: at most two lines, and one
  line when the tab has an icon. `TabBarOptions::fit_labels` no longer counts a cut
  label as a fit. Above text scale 1, labels wrap as before. It reserves the
  padding of `tab_bar_with_badges`: with `tab_bar` and
  `tab_bar_with_display_contrast`, a primary icon label within 4 dp of the limit
  can still be cut.
- Such a node paints as `ExtendedPaintOp::WrappedText`. A painter of your own
  that reads extended paint and has a catch-all arm must handle it, or tab
  labels are missing.
- A `TextMeasurer` of your own that does not override `measure_wrapped` sizes
  the box for the line limit, but does not know the painted lines.

## Upgrading to v0.23.0

Most Rust code needs no change. Some uses of
`surface_material_tokens::MaterialSymbol` stop compiling; read
[icons as constants](#icons-as-constants) first. From an older version, read
[v0.22.0](#upgrading-to-v0220) too.

- With the HTML components, take the style sheet and the script from this tag,
  together. The first line of the style sheet names `v0.23.0`.
- The [button of an open FAB menu](#the-close-button-of-the-fab-menu) of the
  HTML components is a close button, and it keeps its name. In HTML markup of
  your own, this button needs an `aria-label`.
- [Canvas menus](#canvas-menus) look different, and the open button of the
  canvas FAB menu keeps its name too.

### Icons as constants

`surface_material_tokens::MaterialSymbol` is no longer an enum. Each symbol is
an associated constant, so that a browser file holds only the icons that your
code names ([decision 0009](decisions/0009-icons-as-constants.md)).
`MaterialSymbol::Add` and the HTML builders compile as before. The icons give the
same HTML.

Code that can stop compiling:

- `use MaterialSymbol::Add;` and `use MaterialSymbol::*;`. Write
  `MaterialSymbol::Add`, or `use surface_material_tokens::MaterialSymbol as S;`
  and `S::Add`.
- A cast such as `symbol as usize`, `as u8` or `as i32`. Use `symbol.index()`.
- A `match`, `matches!`, `if let` or `let else` on a symbol in a `const fn` or in the value of a
  `const` (error E0658). Compare `symbol.index()` with constants such as
  `const ADD: usize = MaterialSymbol::Add.index();`.
- A `match`, `matches!`, `if let` or `let else` on a `&MaterialSymbol`. A constant pattern does not
  look through a reference, so match the value: `match *symbol`.
- The same on an `Option<&MaterialSymbol>`: match `found.copied()`.
- `std::mem::discriminant` of a symbol. The type is not an enum, and a lint
  that is deny by default refuses it.
- `std::mem::transmute` between a symbol and a small integer (error E0512). A
  symbol now has the size of a reference. Use `symbol.index()`, or
  `MaterialSymbol::ALL[index]` for the other way.

Where the size of the file counts, compare `symbol.index()` in your own `match`,
not the symbols: a pattern such as `MaterialSymbol::Home` brings both paths of
that icon into your file.

`MaterialSymbol::ALL` and `MaterialSymbol::from_name` still work, and they bring
the paths of all 109 icons into your file. To pick an icon at run time and keep
the file small, search a list of your own, as in the decision.

`surface_material::MaterialSymbol`, the type of the canvas components, does not
change.

### The close button of the FAB menu

While a FAB menu is open, its button is now a close button
([issue 509](https://github.com/chrischeng-c4/surface/issues/509)): a circle
filled with `primary`, `secondary` or `tertiary`, by the family of the
palette, with a 20 px icon in the matching `on-` color. It keeps the size of the closed button. Take the style sheet and the
script from this revision.

The name of the button does not change any more. A screen reader hears the
menu name and "expanded", not "Close menu, expanded". The markup of a
server-open menu has that name too, so render the markup again with this
revision: a cached server-open menu keeps "Close menu" after it closes. The
script does not write `aria-label` any more, so markup of your own must have it.
Markup of your own with one icon and without the spans
`.sm-fab-menu__icon-open` and `.sm-fab-menu__icon-close` becomes a circle with
that icon.

There is no option for the old name. An application that wants it writes
`aria-label` on the toggle itself each time `aria-expanded` changes.

To keep the old look, add these rules outside a cascade layer. The first is for
the shape. The others give each palette its closed colors; `Primary`,
`Secondary` and `Tertiary` need none, because their color does not change.

```css
.sm-fab-menu__toggle[aria-expanded="true"] { --sm-fab-radius: var(--md-sys-shape-corner-large, 16px); --sm-fab-icon-size: 24px; }
.sm-fab-menu__toggle.sm-fab--primary-container[aria-expanded="true"]:not(:disabled, [aria-disabled="true"]) { --sm-fab-bg: var(--md-sys-color-primary-container); --sm-fab-color: var(--md-sys-color-on-primary-container); }
.sm-fab-menu__toggle.sm-fab--secondary-container[aria-expanded="true"]:not(:disabled, [aria-disabled="true"]) { --sm-fab-bg: var(--md-sys-color-secondary-container); --sm-fab-color: var(--md-sys-color-on-secondary-container); }
.sm-fab-menu__toggle.sm-fab--tertiary-container[aria-expanded="true"]:not(:disabled, [aria-disabled="true"]) { --sm-fab-bg: var(--md-sys-color-tertiary-container); --sm-fab-color: var(--md-sys-color-on-tertiary-container); }
.sm-fab-menu__toggle.sm-fab--surface[aria-expanded="true"]:not(:disabled, [aria-disabled="true"]) { --sm-fab-bg: var(--md-sys-color-surface-container-high); --sm-fab-color: var(--md-sys-color-primary); }
```

If you set `FabMenuOptions::close_label`, it is no longer read out. The builder
still takes it, rejects a blank one and writes it to `data-sm-close-label`. A
test that finds the open button by that name must use the menu name and
`aria-expanded="true"`.

### Canvas menus

Canvas menus follow Material 3 more closely
([issue 511](https://github.com/chrischeng-c4/surface/issues/511)). No public
name is changed or removed; `View::reverse_row` in `surface-app` is new. What an
app shows:

| Place | Before | Now |
| --- | --- | --- |
| `menu_at`, the split button menu, the web FAB menu and the button group overflow menu | Surface Container High | Surface Container |
| Rows of these menus | The menu padding (8 at the default density) from both sides | Reach both sides; the space is above and below only |
| Disabled rows of `menu_item` and `menu_item_with` | Solid outline color | On Surface at 38 % |
| The same rows in a theme from forced colors | The solid text color | 38 % of the text color |
| `menu_item` | No hover layer, no focus layer and no press feedback; a focus ring only | Hover 8 %, focus 10 %, pressed 10 %, with a ripple |
| `menu_item_with` | Hover 8 %, pressed 12 %, no focus layer, no ripple | Hover 8 %, focus 10 %, pressed 10 %, with a ripple |
| Split button menu rows | Hover 8 %, pressed 12 %, no focus layer, no ripple | Hover 8 %, focus 10 %, pressed 10 %, with a ripple |
| Focus ring of `menu_item`, `menu_item_with` and split button rows | Also after a pointer opens the menu | Only after keyboard or assistive focus, like the new focus layer. Web FAB rows did this before |
| Hover layer of `menu_item_with`, split button and web FAB rows | Also without a mouse | With a mouse only, also on `menu_item` |
| Keyboard focus on a menu row | A 2 wide ring; near black in the split button menu | A 3 wide Secondary ring; with system colors, the system text color |
| Focus ring under a persistent vertical scrollbar, in any area | Under the bar | Ends beside the bar. Not for a horizontal bar, and not for a focused scroll area itself |
| Split button and web FAB menu rows | 8 side padding, On Surface icons | 12 side padding, On Surface Variant icons |
| `menu_item_with` trailing text | Label Large | Label Medium |
| `menu_item_with` leading icon | As wide as its glyph, so labels can stand at different places | A place of 24 or more. Labels line up while the glyphs fit in 24; with a text scale above 1 a wide glyph can still move its label |
| `menu_at` with a right-to-left direction | Rows do not mirror | Each item whose root is a `MenuItem` mirrors |
| Overflow menu with system colors | 14 regular | Label Large |
| `fab_menu` while open | The button is named `close_label` | The name stays `open_label`; only the expanded state changes |

A test or an assistive script that finds the open FAB menu button by
`close_label` has to use `open_label`.

In a right-to-left `menu_at`, a wrapped row does not mirror, and a row that
`reverse_row` already reversed stays reversed. An app that mirrored its rows by
hand, by the order of the children, must remove that, or the row is mirrored
twice.

### Rows of a character grid with Chinese text

`surface-wgpu` now splits many rows of `CellGrid` with Han characters at once,
without first shaping the whole row
([issue 650](https://github.com/chrischeng-c4/surface/issues/650)). Your
application needs no change, and the picture is the same. See
[shaped grid rows](architecture.md#shaped-grid-rows).

## Upgrading to v0.22.0

Most Rust code needs no change. The public Rust API grew and lost nothing. From
an older version, read [v0.21.0](#upgrading-to-v0210) too.

- With the HTML components, take the style sheet and the script from this tag,
  together. The first line of the style sheet names `v0.22.0`.
- Five constants of `surface_material_tokens::components` have
  [new values](#five-values-of-googles-component-tokens).
- A canvas [command menu at a point](#command-menus-at-a-point) can be higher,
  and a [terminal with many tabs](#shaped-rows-of-a-character-grid) shapes some
  rows again.

### Close controls

A close control of a dialog, sheet or drawer now belongs to the nearest one of
its kind, so an overlay inside another of the same kind closes alone. This is a
change of `surface-elements.js`, and the markup does not change. Read
[close controls in nested overlays](#close-controls-in-nested-overlays).

### Command menus at a point

This is for the canvas: `command_menu_at`, `command_menu_at_with_typeahead`,
`command_menu_at_with_typeahead_state` and
`command_menu_overlay_with_typeahead_state`
([issue 601](https://github.com/chrischeng-c4/surface/issues/601)). A context
menu that you build from menu entries with these is one of them. `menu_at`,
with rows of `menu_item`, does not change. Your calls do not change.

- A menu is as high as its rows, and it is placed with that height in the same
  frame. Before, a wrapped label cut off the last entries, and so did
  `Density::Dense`. A dense menu is now 4 higher for each row.
- A menu is at most as high as the window less 8 at the top and the bottom. In
  a lower window it scrolls and keeps its scrollbar visible.
  `ScrollbarVisibility::Never` still hides it.
- At `Density::Compact` and `Dense`, the right padding of a row is 10 and not 8,
  also in a menu that does not scroll.
- If your code raised the height of such a menu by itself, remove that.
- `command_menu_layout` cannot measure text and stays an estimate. For the real
  bounds of an open menu, read the computed bounds of the node with the menu ID.

`surface` has two new methods for this, which your own views can use too:
`Node::place_fixed` places a fixed node from the size that layout gave it, and
`Node::persistent_scrollbar` keeps the scrollbar of one scroll area visible.
`Node::has_persistent_scrollbar` reads that setting. See
[the height of a command menu at a point](material.md#height-of-a-command-menu-at-a-point).

### Shaped rows of a character grid

`surface-wgpu` keeps the shaped rows of `CellGrid` in a cache of each
`Renderer`. The cache now has a limit of 64 MiB in place of a limit of 4096
rows ([issue 632](https://github.com/chrischeng-c4/surface/issues/632)). A
cached row is also about four to five times smaller. Your application needs no
change and cannot set the limit.

A terminal with many tabs can notice this:

- About twenty-four screens of 200x60 cells with half of the words Chinese fit,
  or about sixty of 200 columns of ASCII text. With a proportional face as the
  face of the grid, fewer fit: about ten and six screens of 200x60 and 250x70.
- Rows that no grid has drawn for the longest time go first. A tab that was not
  drawn for a long time is shaped again when it comes back. A new screen of
  200x60 half Chinese can then take more than one frame at 60 Hz. It was
  measured on a busy machine only.

See [shaped grid rows](architecture.md#shaped-grid-rows).

### Five values of Google's component tokens

Five values of the HTML components and of `surface-material-tokens` are now the
ones of Google's component tokens
([issue 581](https://github.com/chrischeng-c4/surface/issues/581)). Take the
style sheet from this tag. For this change, the markup and the script do not
change, and the canvas components do not change.

What an existing page shows:

| Place | Before | Now |
| --- | --- | --- |
| Small extended FAB, between icon and label | 12 | 8. Medium and large stay 12 and 16 |
| Date picker, weekday names | Body Small size (12), weight 500 | Body Large (16/24), weight 400 |
| Slider, value bubble | Label Medium (12) | 14/20, weight 400, letter spacing 0.5 |
| Navigation rail, between destinations | 12 | 4 |

So the row of weekday names is higher, the bubble text is larger, and a
navigation rail list is 8 px shorter for each destination after the first.

There is no custom property for one of these values alone. To keep an old look,
add your own rule. The rules of the style sheet are in the cascade layer
`surface-material`, so a rule outside a layer wins. If your own CSS uses layers,
declare your layer after `surface-material`. Add only the rules that you need:

```css
.sm-fab--extended:not(.sm-fab--medium):not(.sm-fab--large) { gap: 12px; }

.sm-date-picker__weekday {
  font-family: var(--md-sys-typescale-body-small-font);
  font-size: var(--md-sys-typescale-body-small-size);
  line-height: inherit;
  letter-spacing: inherit;
  font-weight: 500;
}

.sm-slider__bubble {
  font-family: var(--md-sys-typescale-label-medium-font);
  font-size: var(--md-sys-typescale-label-medium-size);
  line-height: inherit;
  letter-spacing: inherit;
  font-weight: inherit;
}

.sm-nav-rail__list { gap: 12px; }
```

Do not change the `--md-sys-typescale-*` properties for this: many components
read them.

In Rust, these constants of `surface_material_tokens::components` have new
values. Code that reads them gets the new number; to keep an old one, write the
number in your code.

| Constant | Before | Now |
| --- | --- | --- |
| `fab::EXTENDED_GAP` | 12 | 8 |
| `date_picker::WEEKDAY_TYPE_ROLE` | `BodySmall` | `BodyLarge` |
| `slider::VALUE_TYPE_ROLE` | `LabelMedium` | `LabelLarge` |
| `nav_rail::ITEM_GAP` | 12 | 4 |
| `app_bar::ACTION_GAP` | 4 | 0 |

`slider::VALUE_TYPE_ROLE` gives the size and line height of the bubble only. The
bubble has weight 400 and letter spacing 0.5, where `LabelLarge` has 500 and
0.1. Code that draws this text from the role has to set these two itself.

`app_bar::ACTION_GAP` is the space between the 48 px touch targets of the
actions, not between the 40 px buttons. The HTML app bar looks as before.

### States that did not show

Three states of the HTML components are now shown
([issue 642](https://github.com/chrischeng-c4/surface/issues/642)). A rule of a
style, or of the mixed state, won over the rule of the state. Take the style
sheet from this tag. For this change, the markup and the script do not change.

| Place | Before | Now |
| --- | --- | --- |
| Selected row of a segmented list | The fill and the 8 px corner of the other rows | `secondary-container`, corner 16, as in the other list styles |
| Selected item of a connected button group, when it is a link or the group has no selection | Corner 8 where two items meet | Full corners |
| Disabled mixed checkbox in forced colors, without the script | `Highlight` | `GrayText` |

The rules `.sm-list--segmented .sm-list__item` and
`.sm-button-group--connected .sm-button-group__item` now have the specificity of
one class (the style class is inside `:where()`). If your own rules are outside
a layer, or in a layer after `surface-material`, they win as before. A rule of
yours inside the layer `surface-material` with the specificity of one class now
competes with these two by source order.

## Upgrading to v0.21.0

Most Rust code needs no change. The public Rust API grew, and lost one function.
From an older version, read
[v0.20.0](#upgrading-to-v0200) too.

Code that can stop compiling:

- `surface_material_html::small::small_js` is gone. Use
  `surface_material_html::ELEMENTS_MIN_JS`, or serve
  `surface-elements.min.js`. `small_css` stays.
- A constant that contains a `TextFieldCounterOptions` can no longer be a
  pattern in `match` or `if let`, for example a constant of the type or a `Some`
  of it. A `None` constant still can. Compare with `==`. See
  [the text field](material-web/text-field.md).
- On `wasm32`, the option structs that can now hold a live value are no longer
  `Send` or `Sync`, also when you set none: those of the button, baseline button, text field, checkbox,
  switch, radio, select, chip, dialog, navigation drawer, bottom sheet, side
  sheet and progress indicator. On native they are still both.

The HTML components:

- Take the style sheet and the script from this tag, together. The first line of
  the style sheet names `v0.21.0`.
- A dialog or modal sheet whose `open` your code writes after the start is now
  modal. The page gets dark and is locked, as after a click on a button. Before,
  it stayed bright and usable. To keep that, call `show()` on the `<dialog>`.
- Up to `v0.20.0`, a modal that a button or the server had opened already fired
  one `close` event when your code removed its `open`. Three cases are new in
  `v0.21.0`: a dialog or modal sheet that your code opens by writing `open` and
  then closes; a standard sheet that your code closes; and an open modal whose
  place on the page your code hides. Each of them fires one `close` event, and
  the focus returns. So a `close` or `on_close` handler now runs after your own
  write in these cases too.
- The script now follows the other changes that your code or framework makes
  to the elements, too. Two examples: a dialog in a hidden place waits and
  opens when the place is shown, also when the server wrote it open there, and
  a dialog inside another one closes with it. Check the
  [changes of a host](material-web.md#changes-of-a-host-issue-577) and their
  limits, and remove code that did this work for the script.
- You can now replace a part inside an element, as htmx does. Before, most
  elements did nothing with new content. A dialog that is replaced by an open one
  becomes modal, and the replaced one sends no `close` event. See
  [replacing a part of the page](#replacing-a-part-of-the-page).
- In a selectable table, ArrowUp, ArrowDown, Home and End on a row's selection
  checkbox now go to another row. Before, they scrolled the page. The new
  `TableOptions::grid(true)` adds cell focus and is off by default. See
  [table row keys and the grid](#table-row-keys-and-the-grid).
- The exported base class `SurfaceElement` has new members: `static parts`, a
  second argument `again` of `mount`, `contentChanged()`, `_replaced()`,
  `_start()` and `_watchParts()`. If a
  subclass of yours uses one of these names, rename it. See
  [module exports](material-web/web-components.md#module-exports-surface-elementsjs).
- `surface-elements.min.js` now has short local names and very long lines. It is
  still an ES module: load it with `type="module"`. If your build removes the
  `export` words and runs it as a classic script, its short names at the top
  level become global and can clash with yours.
- The full script, `surface-elements.js`, is larger than in `v0.20.0`
  (260,953 bytes, before 206,437). The small one is smaller (112,769 bytes,
  before 139,216).
- Without the new live options, the builders write the same HTML as before.
  `grid` adds `data-sm-grid`. The style sheet has new rules for the grid and for
  parts that a live option hides.
- Your own `Host` needs no change: `bind_element` and `bind_text` are new, with
  defaults that write the first values. A reactive framework overrides them to
  follow its signals through the new `Live` options. See
  [decision 0006](decisions/0006-live-bindings-in-html-components.md).

The canvas side:

- `View::on_composition` tells the application the text that an input method
  composes. See [composed text](text-input.md#composed-text-viewon_composition). In a browser, the
  composed text now reaches Surface only with the `input` event, so a wrong
  range and a repeated state are gone.
- A menu item can fold a part of its own menu with `disclosure_expanded`. Up to
  `v0.20.0` that call cleared the state of a menu item, so an application that
  made it gets a state now. See
  [a menu item that folds a part of its menu](#a-menu-item-that-folds-a-part-of-its-menu).
- On macOS, assistive technology gets `AXExpandedChanged` when an expanded state
  changes. This is new for disclosure buttons, menu triggers, submenu rows and
  selects too. It needs the feature `macos-accessibility` of `surface-platform`,
  which is off by default.

The `wasm-bindgen` pin does not change: it stays `=0.2.130`.

## Upgrading to v0.20.0

Rust code needs no change. The public Rust API of the Surface crates is the same
as in `v0.19.0`. The components did not change either: in the style sheets only
the version line differs, and the script is the same. From an older version,
read [v0.19.0](#upgrading-to-v0190) too. What to know:

- Text that shows new glyphs, such as Chinese input, creates fewer GPU buffers.
  The new glyphs of a frame go through the staging buffer that `surface-wgpu`
  keeps, and no longer through one new buffer for each glyph. The picture is the
  same. Know these points:
  - `Renderer::gpu_buffers_created` counts this staging buffer. Many new glyphs
    in one frame can raise the count, where `v0.19.0` did not count them.
  - The renderer keeps a buffer as large as the largest frame needed. A frame with
    1000 new glyphs of 56 by 56 pixels leaves about 16 MiB.
- In a browser, a new canvas size after startup is set only inside a redraw, together with the
  frame that is drawn for it. Before, the canvas was cleared first and drawn
  later. The page needs no change. A page that sets the `width` or `height` of the
  canvas itself still gets the right size back with the next redraw.
- On native, a surface that is lost or outdated is configured in the redraw that
  finds it, and that redraw draws the frame when it gets a drawable. If not, a
  later redraw draws it. While a frame is still in flight, the redraw is put off,
  but on Windows it waits for the GPU. See
  [When the surface is configured](architecture.md#when-the-surface-is-configured).
- The rules for hooks that run without a drawn frame did not change. The docs of
  `Application::wake_on_redraw` and the notes of
  [v0.19.0](#upgrading-to-v0190) describe them better now.

The `wasm-bindgen` pin does not change: it stays `=0.2.130`.

## Upgrading to v0.19.0

Rust code needs no change. The public Rust API only grew. In
`surface-material-html` the action `Script` is new in `ButtonAction`,
`SegmentAction` and `MenuItemAction`. All three enums are `#[non_exhaustive]`,
so a `match` in your code that has a wildcard arm still compiles. In
`surface-wgpu` the method `Renderer::gpu_buffers_created` is new. The native
host in `surface-platform` changes its behavior, not its API. From an older
version, read [v0.18.0](#upgrading-to-v0180) too. What to do:

- Take the style sheet and the script from this tag, together. The first line of
  the style sheet names `v0.19.0`.
- The clock face of the HTML time picker is one slider for the hour or the
  minute, no longer a list of twelve buttons. Press, drag and release pick a
  value, and the keys of a slider work on it. Markup that you write yourself
  needs the new markup from the builder: `role="option"`, `aria-selected` and
  `data-sm-dial-step` are gone. The classes `sm-time-picker__dial`,
  `__dial-hand`, `__dial-mark`, `__dial-mark--active` and the attribute
  `data-sm-dial-value` stay. The hand and the marks are SVG parts now: use
  `stroke` and `fill` for them, not `background` and `color`. Check your CSS,
  tests and snapshots of the dial.
  See [time picker: the fields are the control](#time-picker-the-fields-are-the-control).
- The scroll mode of the HTML time picker has an hour and a minute column, and
  a period column in the 12 hour form. Before, it looked and worked like the
  input mode. A picker in scroll mode is about 180 px higher than before, so
  check the layout of the page that holds it.
- `ButtonAction::Script`, `SegmentAction::Script` and `MenuItemAction::Script`
  write a `<button type="button">` with no handler. It sends no form, and
  without JavaScript it does nothing. Use it for a button that a script of the
  page gives an action. `Submit`, `Link` and `Command` do not change.
- Dialogs and menus of the stories use `Script`, so their HTML output now has
  `type="button"` on those buttons. Check snapshot tests of them.
- A redraw of the native host no longer waits for a late GPU or, on macOS, for a
  display that has no drawable yet. An app needs no change for this.
  Know these points:
  - A redraw can be put off until a frame can be shown. Layout and drawing run
    then, with the newest state, and states in between are not drawn.
  - Hooks such as `view`, `animation_frame`, `layout_changed` and
    `cell_grid_fit_changed` can run with no frame drawn: for a redraw that runs
    without a frame, and for input while a redraw is put off. Do not count their
    calls as drawn frames, and take the time of an animation from
    `AnimationFrame::now_ms`.
  - Input that arrives meanwhile meets the layout of the current state, as
    before. An action of a screen reader right after a change can be rejected
    until the next redraw (feature `macos-accessibility`).
  - With `wake_on_redraw`, a held `Application::wake` waits for that redraw too.
    After 100 ms without a drawable, or while the GPU is late, such redraws run
    without a frame, about 60 times a second at most. `wake_is_urgent` still
    runs at once.
  - On macOS the host has one more thread, `surface-acquire`.
  - With the feature `devtools`, `Page.screenshot` draws the current state, which
    may not be on screen yet.
  - See [When the GPU is late](architecture.md#when-the-gpu-is-late) and
    [Waiting for a drawable](architecture.md#waiting-for-a-drawable), also for
    what can still wait.
- `surface-wgpu` reuses its GPU buffers between frames, so a normal frame
  creates none. The new public method `Renderer::gpu_buffers_created` counts the
  buffers made so far, for a test or a diagnosis.
- The native host sends the IME candidate area only when the area or the scale of
  the window changes, or after text input was switched or moved to another field.

The `wasm-bindgen` pin does not change: it stays `=0.2.130`.

## Upgrading to v0.18.0

Rust code needs no change. The public Rust API only grew, and only in
`surface-material-html`. The canvas crates are the same as in `v0.17.0`. From an
older version, read [v0.17.0](#upgrading-to-v0170) too. What to do:

- Take the style sheet and the script from this tag, together. Both have a small
  copy now, `surface-material.min.css` and `surface-elements.min.js`: serve
  those to users. See [use the HTML without Rust](#use-the-html-without-rust).
- With the script, the hour and minute fields of the time picker are the
  control, and the native time input is hidden to the eye. Check your CSS, tests
  and snapshots of it, and update markup that you write yourself. See
  [time picker: the fields are the control](#time-picker-the-fields-are-the-control).
  - A picker with no value shows `--`, not 09:00.
  - An hour that the user empties clears the time.
  - `change` fires only when the time is new.
  - A missing or wrong time shows its message under the fields.
  - A disabled picker has pale fields, also when your code disables the native
    input.
- Without the script, the time picker shows only the native time input. The
  fields, AM and PM and the dial were visible before, and are hidden now.

The `wasm-bindgen` pin does not change: it stays `=0.2.130`.

## Upgrading to v0.17.0

Rust code needs no change. The public Rust API only grew, and only in
`surface-material-html`. The canvas crates are the same as in `v0.16.0`. From an
older version, read [v0.16.0](#upgrading-to-v0160) too. What to do:

- Take `surface-material.css` and `surface-elements.js` from this tag, together.
  The first line of the style sheet names `v0.17.0`.
- A pick in search, a date picker or a time picker now reaches a React
  `onChange`. Remove code that read the value in another way. In a range without
  `confirm` only the last day fires an event, as before: use `confirm(true)` for
  a controlled start input. See
  [values that an element writes for the user](#values-that-an-element-writes-for-the-user).
- A `value` setter of your own on such an input node no longer sees these picks.
  Listen to the events.
- Modal and range date pickers (`date_picker`, `date_range_picker`) can have OK,
  Cancel and an input mode. This is off by default. See [date picker: OK, Cancel and input mode](#date-picker-ok-cancel-and-input-mode).
- Check the look of date pickers, also without the new option: a narrow window
  has smaller days, and the two inputs of a range on the page are outlined
  fields in one row, stacked in a window of 360 px or less. The markup did not
  change.

The `wasm-bindgen` pin does not change: it stays `=0.2.130`.

## Upgrading to v0.16.0

The version jumps from `v0.1.139` to `v0.16.0`. There is no `v0.1.140`.
Weave and Surface now release together with the same number, and the number
counts joint releases. A release of one side with no change still gets a
tag. See [releasing](releasing.md). Cargo reads `0.16.0` as newer than
`0.1.139`, so a pin by tag or by `rev` needs no other change.

Rust code needs no change. The public Rust API only grew. The HTML track has
markup, style sheet and script changes. What to do:

- Take `surface-material.css` and `surface-elements.js` from this tag, together.
  The first line of the style sheet names `v0.16.0`. Update markup that you
  write yourself too.
- Look for CSS, tests and snapshots that select the parts that changed:
  - A dialog has a new `div.sm-dialog__content` around its supporting text and
    body. A tab has a new `span.sm-tabs__content` around its icon, label,
    badge and indicator. A selector with `>` on those parts, and a test that
    compares node trees, can notice. See the
    [dialog](material-web/dialog.md#markup-change) and
    [tabs](material-web/tabs.md#markup-change) pages.
  - A symbol with a direction has the class `sm-icon--mirror` and mirrors in
    right-to-left. A custom path gets no class. See
    [use the HTML without Rust](#use-the-html-without-rust) and the
    [mirrored symbols](md3-ux-contract.md#right-to-left-and-forced-colors-issue-508).
  - The server writes no `tabindex` on list actions, menu items, segments,
    button group items, FAB menu entries and search suggestions. The script
    sets the one Tab stop. See
    [how the one stop works](md3-ux-contract.md#how-the-one-stop-works).
  - The sheet handle, the modal drawer and the date picker header have new
    markup. See the sections below.
- Check the look of disabled parts. A disabled FAB menu entry, search and
  scroll field now look disabled, and forced colors have more rules. See
  [right-to-left and forced colors](md3-ux-contract.md#right-to-left-and-forced-colors-issue-508).
- A sheet, drawer or date picker that the server renders with `open` becomes
  modal when its element upgrades, as a dialog does. Check the first focus. See
  [page scroll behind a modal](#page-scroll-behind-a-modal).
- The page behind an open modal does not scroll. Check a page with its own
  scroll container. See [page scroll behind a modal](#page-scroll-behind-a-modal)
  and [modals cover the page layers](#modals-cover-the-page-layers).
- A modal drawer is a `<dialog>`. See [modal drawer](#modal-drawer).
- A link with a close attribute in a dialog, sheet or drawer now navigates. See
  [links in a dialog, sheet or drawer](#links-in-a-dialog-sheet-or-drawer).
- The bottom sheet handle is a button. See
  [bottom sheet handle](#bottom-sheet-handle).
- A tooltip stays inside the window. See
  [tooltip at the window edge](#tooltip-at-the-window-edge).
- The slider shows its value bubble over the handle. See
  [slider value bubble](#slider-value-bubble).
- The scroll field column selects the value. See
  [scroll field column](#scroll-field-column).
- A date picker marks today and has a year selection. Snapshot tests can change
  with the day. See [date picker: today and years](#date-picker-today-and-years).
  The `confirm` button and the input mode of the date picker are not in this
  release.
- A canvas that you embed keeps the wheel and touch while a dialog, sheet or
  drawer is open. A touch swipe no longer dismisses a modal or a menu. See
  [web-embed](web-embed.md).

The `wasm-bindgen` pin does not change: it stays `=0.2.130`.

## Upgrading to v0.1.139

No code change is required.

Hosts now report modifier key changes even when the pointer does not move.
A node that wants them uses `View::on_modifiers_change`. It receives a
`PointerModifiers` value with the pointer position, the node bounds and the
modifier keys. The host calls `Runtime::dispatch_modifiers` on each change.
The built-in native and web hosts already do this.

Text with mixed directions now has the right glyph order and source ranges.

The vendored `rustybuzz` crate is reached through path dependencies:
`surface-wgpu` uses `glyphon`, which uses `cosmic-text`, which uses
`rustybuzz`. A Git pin of this repository includes it, so nothing extra is
needed.

## Upgrading to v0.1.138

Custom hosts should forward both key presses and key releases. Call
`Runtime::key_released` or `Runtime::try_release_key` when a key goes up.
Space activates a control on release if it still has focus in the same
scope. A view that manages its own selection can opt into
`View::translate_command_keys()` for Command shortcuts under an input method.

For a reactive adapter, keep a view's effects alive while its bindings are
installed. Check `ViewLifetime::is_alive()` after replacing the view before
disposing its scope. See [input and rendering](architecture.md).

When serving the HTML components, deploy the generated Material CSS and
the custom element script from the same revision. The stylesheet includes
the package version, so its content hash changes on upgrade. Use the asset
URLs reported by the new build.

## Use the HTML without Rust

A server in any language can write the markup of the HTML components. It needs
no Surface crate. The page needs two files:

| File | What it is |
| --- | --- |
| `surface-material.css` | Tokens and component styles |
| `surface-elements.js` | The custom elements. An ES module with no imports, which registers them itself |

### Where to get them

| Source | Version | Use it for |
| --- | --- | --- |
| By tag, for example [`surface-material.css`](https://raw.githubusercontent.com/chrischeng-c4/surface/v0.28.0/crates/surface-material-html/assets/css/surface-material.css) and [`surface-elements.js`](https://raw.githubusercontent.com/chrischeng-c4/surface/v0.28.0/crates/surface-material-html/assets/js/surface-elements.js) of `v0.28.0` | Fixed | Your application |
| The files of the docs site: [`surface-material.css`](https://chrischeng-c4.github.io/surface/assets/surface-material.css) and [`surface-elements.js`](https://chrischeng-c4.github.io/surface/assets/surface-elements.js) | They follow `main` and change without notice | A trial, together with markup from the site |

From `v0.18.0` on, each file also has a small copy in the same folder of the
tag: `surface-material.min.css` and `surface-elements.min.js`
([issue 569](https://github.com/chrischeng-c4/surface/issues/569)). The docs
site has the full files only. A small copy has no indentation and no comments,
but for the line with the version in the style sheet. The look and the behavior
are the same.

From `v0.21.0` on, the small script also has short local names and very long lines
([issue 616](https://github.com/chrischeng-c4/surface/issues/616)). Its exports
and all names that a page can use stay: elements, attributes, classes, events,
properties and methods. To debug, use "Pretty print" in the browser tools, or
serve `surface-elements.js` of the same tag for that time. See
[the small script](material-web/web-components.md#the-small-script).

- Serve the small copies to users. Read the full files.
- A small file can take the place of its full file with no other change. Take
  both files from one tag, as before.
- In Rust the small copies are `COMBINED_MIN_CSS` and `ELEMENTS_MIN_JS`, each
  with its `_HASH`. `COMBINED_CSS` and `ELEMENTS_JS` do not change.
- Do not edit a small copy. `cargo xtask material-css` writes it from the full
  file. `cargo test -p surface-material-html` fails when the small style sheet
  is old, and `cargo test -p xtask` when the small script is.

Use a tag: download the two files and serve them from your own host. Do not
link the raw links in a page. GitHub sends them as `text/plain` with `nosniff`,
so a browser does not apply them.

The first line of the stylesheet names the version, such as
`surface-material-html v0.21.0`. The script has no version line. The number
changes only at a release, so a file from `main` can show the number of the
last tag and still differ from it.

```html
<link rel="stylesheet" href="surface-material.css">
<script type="module" src="surface-elements.js"></script>
```

- Serve the page over `http` or `https`. A browser does not run a
  `type="module"` script of a page opened from a file.
- Both files work under a strict content security policy,
  `script-src 'self'; style-src 'self'`.
- The stylesheet sets `color-scheme: light dark` on `:root`, so the components
  follow the system. Set `color-scheme` yourself to fix light or dark.
- Write the same elements, classes and attributes as the builders of
  [`surface-material-html`](../crates/surface-material-html/src/lib.rs). An
  empty `<surface-menu>` draws nothing.
- Each `id` must be unique on the page. Attributes such as `for`,
  `aria-controls` and `data-sm-dialog-open` refer to it.
- A symbol with a direction mirrors in right-to-left only when its `<svg>` has
  the class `sm-icon--mirror`. Add it to the
  [mirrored symbols](md3-ux-contract.md#right-to-left-and-forced-colors-issue-508),
  and to no other icon. The builders add it by themselves, but not to an
  `IconSource::custom_path`, also when the path is that of a listed symbol.
- Set the direction with the `dir` attribute. The CSS property `direction` does
  not mirror symbols, sliders, switches or the other parts that follow `:dir()`.
- The stylesheet does not set the font of the page body. Set your own.
- A button or menu entry with `type="submit"` sends the form that it is in. Use
  `type="button"` where you do not want that. It does nothing without a script.
  The builders call these two actions `Submit` and `Script`.
- `data-sm-density="-1"` to `"-3"` on an element makes it and its content
  denser.
- Without the script, native inputs and labels still work. A closed menu or
  dialog does not open, and tabs do not switch.
- The markup can change between versions before 1.0. Update the markup and the
  two files together.

## Which crates to add

Pick the set that matches your target (see
[0004: Weave and Surface](decisions/0004-weave-and-surface.md)):

| Target | Crates | Notes |
| --- | --- | --- |
| **Desktop GPU app** | `surface`, `surface-app`, `surface-material`, `surface-platform`, `surface-wgpu` | `bundled-fonts` is on by default on `surface-platform`; set `default-features = false` if you register your own fonts. Optional `macos-accessibility` enables the macOS AccessKit bridge; optional `devtools` enables the DevTools bridge. |
| **Web Track 1 (SSR HTML + Light-DOM Web Components)** | `surface-material-tokens`, `surface-material-html` | Zero WASM, zero Shadow DOM. Renders semantic HTML, `@layer surface-material` CSS, and `surface-elements.js`. See [material-web.md](material-web.md). |
| **Web Track 2 (WASM + WebGPU canvas)** | `surface`, `surface-app`, `surface-material`, `surface-platform`, `surface-wgpu` | Requires `wasm32-unknown-unknown` and `wasm-bindgen = "=0.2.130"`. See [web-embed.md](web-embed.md) to mount inside an existing page. |
| **Semantic core / layout only** | `surface`, `ui-runtime` | No `wgpu`, `winit`, or platform dependency. |

### Example `Cargo.toml` (desktop app)

```toml
[dependencies]
surface = { git = "https://github.com/chrischeng-c4/surface", rev = "<commit>" }
surface-app = { git = "https://github.com/chrischeng-c4/surface", rev = "<commit>" }
surface-material = { git = "https://github.com/chrischeng-c4/surface", rev = "<commit>" }
surface-platform = { git = "https://github.com/chrischeng-c4/surface", rev = "<commit>" }
```

## Page scroll behind a modal

An open Surface modal of the HTML track locks the scroll of the viewport
([issue 509](https://github.com/chrischeng-c4/surface/issues/509)): dialogs,
modal side and bottom sheets, modal date pickers and modal navigation drawers.
The element sets `data-sm-scroll-lock` and `data-sm-scrollbar` on
`<html>`, and the style sheet sets `overflow` with `!important`. Take the style
sheet and the script from the same revision. Not locked:

- A scroll container of your application, and a `<body>` that scrolls itself.
  Wheel, touch and keys leave them still in Chrome, because the page behind a
  modal is inert. A script can move them.
- A page whose `<html>` or `<body>` has an inline `!important` overflow, or an
  `!important` rule in a layer declared before `surface-material`.
- A modal in a shadow root. A modal in an iframe locks only its own document.
- A browser without `:has()`.

A page with a `::-webkit-scrollbar` style shifts by the scrollbar width, and so
can a modal that you open with your own `showModal()` call. A sheet or date
picker that the server renders with `open` is now modal when its element
upgrades. A modal sheet that a click opens now focuses its `autofocus` element,
else its first control; before, the focus went to the surface that scrolls.
Removing the `open` attribute of a modal that a Surface element manages closes
it, with one `close` event and an empty `returnValue`. See the
[page lock](md3-ux-contract.md#page-lock-behind-a-modal).

## Modal drawer

The modal navigation drawer of the HTML track is a `<dialog>`
([issue 509](https://github.com/chrischeng-c4/surface/issues/509)). Take the
markup, the style sheet and the script from the same revision. What changes for
an existing page:

- The element with the `id` and `.sm-drawer--modal` is a `dialog`, not a `div`.
  It has `aria-label`, and `open` when the server renders it open. The panel has
  no `aria-modal`. A selector such as `div.sm-drawer` no longer matches it.
- Markup that you write yourself must use `<dialog>` too.
- An old `div` fragment, for example from a cache or a server that is not
  updated yet, still opens as an overlay with the new script, and its toggle,
  close controls and scrim work. It has no Escape, no focus move into it, no
  inert page and no page lock. Before, it had Escape, the first focus and a Tab
  trap. Update the markup, the script and the style sheet together.
- The open drawer is in the top layer and the page behind is inert. See
  [modals cover the page layers](#modals-cover-the-page-layers).
- The panel `<nav>` of a modal drawer has no `aria-label`. The dialog has the
  name.
- Tab is no longer wrapped by the script. It does not reach the page, and Chrome
  may give the focus to its own toolbar after the last control.
- The first focus is `autofocus`, else the current destination, else the first
  control. A drawer that the server renders open takes the focus when its
  element upgrades.
- `close` fires on the dialog when the drawer closes.
- Without `surface-elements.js` a server-open modal drawer, which has `open`,
  is in the page flow without a scrim. A closed one that your own script opens
  with `.sm-drawer--open` is an overlay with its scrim, as before.

## Links in a dialog, sheet or drawer

A link that closes an overlay of the HTML track is now followed
([issue 553](https://github.com/chrischeng-c4/surface/issues/553)). Take the
script from this revision; the markup and the style sheet do not change. See
[links in overlays](md3-ux-contract.md#links-in-overlays-issue-553). What
changes for an existing page:

- An `<a href>` with `data-sm-dialog-close`, `data-sm-sheet-close` or, in a modal
  drawer, `data-sm-drawer-close` navigates. Before, it only closed. If such a
  link is only a close button, for example `href="#"`, make it a
  `<button type="button">`. A standard drawer does not change.
- A click with a modifier key, another `target` or `download` on such a link
  leaves the overlay open. Before, it closed and did nothing else.
- A destination (`.sm-drawer__link`) of a modal drawer closes the drawer, also
  for `#section` and when your code calls `preventDefault()` to route by itself.
  Put `data-sm-drawer-keep-open` on a link that must not close it, for example
  one that shows more links:
  `.data("data-sm-drawer-keep-open", "")` on a `NavDestination`.
- A router that stops the propagation of the click before it reaches
  `<surface-drawer>` leaves the drawer open and the page locked. Close the drawer
  in that router, for example with `close()` on its dialog.
- If your code closed the drawer by a click on its toggle, remove that. A
  listener that runs after the drawer's now opens it again. `close()` and
  removing `.sm-drawer--open` stay harmless.
- If your code calls `preventDefault()` on a close link, the overlay closes, as
  before, and the browser stays.
- After a `#section` link the focus does not return to the trigger. After
  another link it returns without scrolling the page, unless your code moved the
  focus after the overlay closed.
- An old `div` fragment of a modal drawer keeps the old behavior.

## Close controls in nested overlays

From `v0.22.0` on, a close control of the HTML track belongs to the nearest
`<surface-dialog>`, `<surface-sheet>` or `<surface-drawer>` of its kind whose
overlay holds it or is open, or, if none does, to the nearest one that has an
overlay ([issue 617](https://github.com/chrischeng-c4/surface/issues/617)).
Take the script from this tag; the markup and the style sheet do not
change. What changes for an existing page:

- A close button, link or scrim in an overlay inside another one of the same
  kind closes only the inner one. Before, both closed, and an outer dialog got
  the same `returnValue`. If your page relied on that, close the outer one in
  your code, for example with `close()` on its dialog.
- A close link in a modal drawer inside a standard drawer now navigates. Before,
  the standard drawer prevented that.
- A button beside an open overlay in its host closes that overlay alone. Once it
  is closed, the button closes the one around the host, if any.

## Bottom sheet handle

The handle of a modal bottom sheet that closes by its scrim now works
([issue 509](https://github.com/chrischeng-c4/surface/issues/509)). Take the
markup, the style sheet and the script from the same revision. See the
[sheet rules](material-web/containment-extended.md#behavior-and-keyboard-issue-509).
What changes for an existing page:

- A press on the handle, or a drag of more than 56 px down, closes the sheet.
  `close` fires once, and `returnValue` is `dismiss` or `drag`. A sheet with
  `close_on_backdrop(false)` and a standard sheet do not change.
- The handle is a `<button class="sm-sheet__handle-wrap">`, not an
  `aria-hidden` `div`. A selector with `div` no longer matches it. It is now the
  first button of the sheet, before the close button.
- It is a new Tab stop. The first focus of a sheet that Surface opens stays as
  it was. A sheet that you open with your own `showModal()` call now focuses the
  handle, unless a control has `autofocus`.
- Its name is `"Dismiss sheet"`. Translate it with
  `BottomSheetOptions::handle_label`.
- A rule of your application for `button` now also matches the handle.
- Without the script the button is not shown.
- The handle has `touch-action: none`, so a finger that starts on it does not
  scroll the sheet. Its pointer is `grab`, then `grabbing`.
- A drag puts the class `sm-sheet__handle-wrap--dragging` on the handle, the
  class `sm-sheet--dragged` on the dialog and the property `--sm-sheet-drag` on
  `.sm-sheet__surface`. All three are removed when the drag ends. Do not set
  them in your application.
- If you added your own drag or click handler to the handle, remove it.

## Tooltip at the window edge

An open HTML tooltip now stays inside the window
([issue 509](https://github.com/chrischeng-c4/surface/issues/509)). Take the
script from the same revision. The markup and the style sheet do not change. See
the [tooltip rules](material-web/containment-extended.md#behavior-and-keyboard-issue-509-2).
What changes for an existing page:

- A `top` or `bottom` popup near a side edge is no longer centered on its
  trigger. A popup that fits does not move.
- A popup that has to move gets the attribute `data-sm-shift`, and `left`,
  `right`, `translate: none` and `inline-size` from a style sheet that the
  script adds. If your own CSS moves the popup, or sets one of these, check it
  at the edges: a more specific rule of yours wins over the script, and the
  two can add up. Remove a rule that was only there to keep the popup inside.
- A popup with no room for its width wraps in a narrower box. A long word in a
  rich popup now breaks too, as in a plain one.
- In a drawer, a sheet or a scrolling dialog the popup stays inside that box,
  and flips at its edges.
- The script computes `data-sm-placement` again each time it places a popup,
  from the value at the upgrade. A value that your code sets later does not
  stay.
- A popup that the server rendered open is now placed when the script starts,
  so it can also flip then.
- A `start` or `end` popup with no room on either side now goes above or below.
  The test uses the full width of the popup, so a popup near the limit can flip
  where it did not.

## Slider value bubble

The bubble of an HTML slider now stands over the handle. It stayed at the end of
the track before. For an existing application:

- With `value_text`, the text is read and shown only while the value is the
  server's value. At another value the bubble shows the number and
  `aria-valuetext` is removed. Use `value_format("{value} %")` for a text at
  each value. An application that writes the text itself during `input` keeps
  it.
- Without the script the bubble is not shown.
- The script listens on `<surface-slider>` in the capture phase. A listener of
  the application on the input or above reads the new `aria-valuetext`.
- A value that the application sets by script needs an `input` event, as before.
- The track of the slider is a size container (`container-type: inline-size`),
  and `.sm-slider__control` is a grid and not a flex row. A slider gets as
  narrow as before, and in a parent that shrinks to its content the track takes
  the width of a native range. Check a rule of your own on the control or on its
  icons.
- The right-to-left and narrow cases need no CSS of the application. Remove a
  rule of your own that places `.sm-slider__bubble`.
- Deploy `surface-material.css` and `surface-elements.js` from one revision.

Markup of your own, without the Rust builders, gets the same behavior. Add
`data-sm-value-format` on the input for a format.

## Scroll field column

The column of an HTML scroll field now shows the selected value in its middle
row and selects with a wheel, a finger or a mouse
([issue 509](https://github.com/chrischeng-c4/surface/issues/509)). Deploy
`surface-material.css` and `surface-elements.js` from one revision. See the
[scroll field rules](material-web/inputs-extended.md#behavior-and-keyboard-issue-509).
For an existing application:

- A scroll of the column changes the value. Your `change` listener now runs for
  it.
- A click on a row and a step button fire `input` and then `change`. They fired
  only `change` before. A press that does not change the value, for example a
  step button at the end, fires nothing.
- A read-only number input is no longer changed by the step buttons or the rows.
- PageUp and PageDown in the field move by 10 steps or choices. Home and End in
  a choice field go to the first and last choice. None of them scrolls the page.
- The column lists each value up to 201. It stopped at 61 before. A range of
  more than 201 values has no column.
- Without the script the column and the step buttons are not shown.
- The column has `tabindex="-1"`, one empty row at each end, no scrollbar,
  `position: relative` and `overscroll-behavior: contain`. A disabled column has
  `overflow-y: hidden`. Check a rule of your own for
  `.sm-scroll-field__wheel`.
- The script sets `value` and `valueAsNumber` (or `selectedIndex`), `stepUp` and
  `stepDown` on the control itself, to see your writes. They do what they did.
  It may replace the rows of the column, so do not keep a reference to a row.
  The column follows a write in a microtask, not at once.
- The events from the script have `isTrusted` `false`. Shift does not change
  PageUp and PageDown. A slow scroll with pauses of more than 150 ms picks
  values on the way.

Markup of your own, without the Rust builders, gets the same behavior. The
column needs the rows as its direct children.

## Date picker: today and years

The HTML date pickers mark today and have a year selection (issue 509). See the
[rules](material-web/pickers.md#behavior-and-keyboard-issue-509).

- **Snapshot tests can change with the day.** A picker with no value and no
  `display_month` showed December 2026. It now shows the month of `today`, else
  of the UTC system clock. When `min` and `max` leave no day in that month, it
  shows the nearest month inside them. Give such a picker `display_month` or `today` in
  tests. `wasm32-unknown-unknown` has no clock and keeps December 2026 without
  `today`.
- `today(CalendarDate)` is new on the three builders. Set it to the date in the
  user's time zone to mark today before the script runs. The script uses the
  browser's date.
- The markup changed. The month title is a button and comes first in the
  header, the month buttons follow in `.sm-date-picker__nav-group`, and the grid
  is in `.sm-date-picker__body`. Update the markup, the script and the style
  sheet together. A style rule of your own for `.sm-date-picker__header` or its
  children may need a change.
- New attributes: `data-sm-today` on the `surface-date-picker` host with
  `today`, and `data-sm-follows-today` on `.sm-date-picker__month-label` when
  there is no value and no `display_month`.
- `aria-live` moved from `.sm-date-picker__month-label` to
  `.sm-date-picker__heading`, around the title button.
- With the script, a calendar that follows today moves to the month of a new
  day at the next opening, until the user changes the month.
- Without the script the calendar toggle and the arrow of the month title are
  not shown.

## Date picker: OK, Cancel and input mode

`confirm(true)` on `date_picker` and `date_range_picker` is new and off by
default (issue 509). Without it the markup and the behavior do not change. See
the [options](material-web/pickers.md#confirm-modal-and-range-builders).

- A day press no longer closes the picker: `input` and `change` come when the
  user presses OK. The first day of a range is not written into the start input.
- OK fires one `input` and one `change` for each input that changes. Without
  `confirm`, a day press fires `change` only, as before.
- All new texts are options. Set them for a page that is not in English.
- The input mode uses the browser's date field, so the order of day, month and
  year is the browser's.
- Update the markup, the script and the style sheet together.

The style sheet also changes date pickers without `confirm`; their markup is the
same:

- A modal picker keeps 16 px to each side of a narrow window.
- On a narrow screen the days get smaller and the header may wrap, so the dialog
  does not scroll sideways, also when its scrollbar takes width.
- The two inputs of a range on the page are outlined fields like the single
  picker (a 1 px `outline` edge, `error` in the error state, a `CanvasText` edge
  in forced colors, the same height and density), in one row under their
  labels, with the toggle in that row. In a window of 360 px or less they
  stack, each under its label, and the toggle stays at the end of the first
  field; nothing leaves the window. This is style only: the markup has no new
  class.

## Time picker: the fields are the control

With the script, the hour and minute fields of the HTML time picker are the
control ([issue 547](https://github.com/chrischeng-c4/surface/issues/547)).
Update the markup, the script and the style sheet together. See the
[time picker rules](material-web/pickers.md#time-picker-surface-time-picker).
For an existing application:

- The native `<input type="time">` is hidden to the eye. It stays in the form,
  with its `name`, value and events. It has `tabindex="-1"` and
  `aria-hidden="true"`. Focus on it, or a press on the label, goes to the hour.
- Without the script only the native input shows.
- A picker with no value shows `--`. It showed 09:00 before and sent nothing.
  Its fields have no `value` and no `aria-valuenow`.
- An hour that the user empties clears the time.
- `change` fires only when the time is new. A step or a second digit that gives
  the same time fired it before.
- A missing or wrong time shows the message of the browser under the fields and
  puts the focus on the hour, if it is the first invalid control of the form.
  `checkValidity()` of the form or the input only asks: the script wraps it on
  both nodes to know such a call. A call through the prototype acts as a submit.
- Home and End set the lowest and highest value. AM and PM are one Tab stop with
  the arrow keys.
- `.sm-time-picker` has `position: relative`. A picker with an error or a
  supporting text names it in `aria-describedby` of its fields.
- The script wraps `value`, `valueAsNumber`, `valueAsDate`, `stepUp`, `stepDown`
  and `setCustomValidity` on the native input itself, to see your writes. They
  do what they did.

## Values that an element writes for the user

A framework such as React defines `value` on the input node, and reports a
change only when the value differs from the one that its own setter saw last. An
element that writes for the user therefore uses the setter of the browser, and
then fires its event
([issue 561](https://github.com/chrischeng-c4/surface/issues/561)). The scroll
field and the date picker with `confirm` did so before. Now these do too:

| Element | What the user does | Events, as before |
| --- | --- | --- |
| Search | picks a suggestion | `change` |
| Search | Escape in the field with no open list | `input` |
| Search | presses the clear button | `input`, then `change` |
| Date picker | presses a day | `change` |
| Date range | presses the last day | `change` on the end input |
| Time picker | keys, digits, AM or PM, dial | `change` on the time input |

For an existing application:

- A React `onChange` on such an input now runs, once for each pick that changes the value. If you read
  the value in another way because it did not run, remove that code.
- The events and their order do not change. A write of your own fires nothing.
- A setter of your own on the input node (`Object.defineProperty(input, "value",
  …)`) no longer sees these writes. Listen to the events.
- The first day of a range is written into the start input with no event, as
  before. Read both inputs when the end input fires `change`, or use `confirm`,
  which fires for each input. A controlled React start input gets its old value
  back at the next render, so use `confirm` there.

## Table row keys and the grid

With `<surface-table>`, a selectable table now takes ArrowUp, ArrowDown, Home
and End on a row's selection checkbox
([issue 509](https://github.com/chrischeng-c4/surface/issues/509)). Before,
they scrolled the page. Tab order does not change.

`TableOptions::grid(true)` adds cell focus: the whole table is one Tab stop and
the arrows move between cells. It is off by default. See the
[table rules](material-web/table.md#behavior-and-keyboard-rules-issue-509)
before you turn it on:

- The focus lands on the control of a cell that has one. A cell with more, or
  with a text field, a select or a menu button, is entered with Enter and left
  with Escape.
- The script writes `tabindex` on the cells and on the controls in them. Do not
  write it yourself inside a grid.
- Without the script the table is a native one.

## Replacing a part of the page

An application may put new server HTML into the page, as htmx does
([issue 549](https://github.com/chrischeng-c4/surface/issues/549)). Each of these
keeps the keys and the one Tab stop:

- the host element, for example `<surface-menu>`,
- the `innerHTML` of the host,
- the part inside with the `id`, for example the `<ul>` of a list,
- the items or the content of that part.

Before, only the first and the last one worked.

- Send the whole markup of the part, as the builders write it. Keep the host
  element of the same component around it.
- The new HTML decides the state. A menu that was open closes, if the new markup
  has it closed.
- A replaced open dialog, sheet or drawer sends no `close` event: the old node
  only left the page. If you keep a state for the open overlay, reset it where
  you replace it.
- In an open menu, dialog, sheet or drawer the focus stays in it. If the host is
  emptied, a dialog, sheet or drawer gives the focus to the control that opened
  it. Elsewhere set the focus yourself, or give the control the same `id`: htmx then keeps it. See
  [focus after a replacement](material-web/web-components.md#focus-after-a-replacement).
- Do not keep a reference to a part that you replace.
- Listeners of your own on a replaced part are gone. Put them on the host or
  above it.
- A part of the page outside the host is not watched. When you replace a button
  that opens a drawer, write its `aria-expanded` yourself.

## A menu item that folds a part of its menu

A row such as "Quiet, 44 tabs" shows or hides other rows of the same menu
([issue 604](https://github.com/chrischeng-c4/surface/issues/604)). Give it
`disclosure_expanded`:

```rust
View::new(Node::new(Role::MenuItem, "Quiet, 44 tabs").id("quiet-fold"))
    .disclosure_expanded(self.quiet_open)
    .on_press(Message::ToggleQuiet)
```

- The application keeps the state and adds or removes the rows. Surface has
  no ready component for this.
- Assistive technology gets "open" or "closed" and each change of it, and no
  menu popup. Use `submenu_expanded` only for a row that opens a child menu.
- The arrow keys, Home, End and the first letter reach the row like any other
  row. Left and Right do not open or close it. Add `View::on_key` for that.
- Up to v0.20.0 `disclosure_expanded` cleared the state of a menu item.

See [expanded state](architecture.md#expanded-state) for the browser and macOS.

## Modals cover the page layers

An open modal dialog, side sheet, bottom sheet, date picker or navigation drawer
of the HTML track is in the top layer of the browser. Its scrim covers the rest
of the page, also a snackbar, and the page takes no input, whatever the
`z-index` of a layer. Put a message that the user must see or act on inside the
modal, or show it after the modal closes.

## Text input stalls on macOS

On macOS, a window with text input can stand still for about 0.3 to 0.5 s while
the user types, most often after a change between input sources such as Chinese
and English ([issue 661](https://github.com/chrischeng-c4/surface/issues/661),
[rusterm#405](https://github.com/chrischeng-c4/rusterm/issues/405)).

The cause is in macOS, not in Surface or the application. macOS shows a small
sign beside the text cursor for the input source and Caps Lock. Before it hands
a key to the application, it closes this sign and waits for its window server
(`TUINSCursorUIController hideCursorAccessory`, `NSWindow close`,
`SLSWindowIsOrderedIn`). Two samples in Rusterm showed waits of 0.33 s and
0.42 s, with late turns of 302 ms and 408 ms, at a load of 8.

An application can turn this sign off for itself by registering
`TSMLanguageIndicatorEnabled` as `false` with `NSUserDefaults registerDefaults:`
before it starts its window. Apple does not document this key. When it is set,
the sign does not show in that application.

Surface does not set this key itself: the sign belongs to macOS, and some people
want it.

Measurements in daily use of Rusterm on one Mac:

- With the sign on: 34 late turns in 70 minutes (0.1 to 0.5 s, median 0.41 s).
- With the sign off: 3 late turns in the first 5 s after the start, and none in
  the 100 minutes after that.

These numbers are from one Mac only. The three late turns at the start are not
explained here
([rusterm#435](https://github.com/chrischeng-c4/rusterm/issues/435)).

## API stability

Surface is pre-1.0. No semver stability guarantee applies until step
8 of [docs/migration.md](migration.md) lands. Until then:

- **`surface` and `ui-runtime` (imported Core/Jet surface):** pinned by
  `crates/ui-runtime/tests/consumer_contract.rs`. Changes stay additive until
  the migration in `docs/migration.md` completes.
- **`surface-app`, `surface-material`, `surface-platform`, `surface-wgpu`:**
  active pre-1.0 APIs. Changes are kept additive where practical, but minor
  revisions may adjust types or options. `surface-app` takes bug fixes and
  what components need; app-level async commands, timers, and subscriptions
  belong in `faberline/weave` per
  [decision 0004](decisions/0004-weave-and-surface.md).
- **`surface-material-tokens` and `surface-material-html`:** pre-1.0 APIs
  sharing one Material 3 token source across canvas and HTML targets.
