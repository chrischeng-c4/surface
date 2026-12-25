# HTML Inputs Extended (Slider, Scroll Field, Search)

Status: specified (Phase 1 Docs). Read the [shared design](../material-web.md),
[MD3 UX Contract](../md3-ux-contract.md), [HTML Text Field](text-field.md), and
[Web Components](web-components.md) first.

This specification covers the three remaining MD3 Input & Search families for
`surface-material-html`:

- `slider` (`crates/surface-material-html/src/slider.rs`, `<surface-slider>`)
- `scroll_field` (`crates/surface-material-html/src/scroll_field.rs`, `<surface-scroll-field>`)
- `search` (`crates/surface-material-html/src/search.rs`, `<surface-search>`)

---

## Slider (`<surface-slider>`)

- Builder: `slider<H: Host>(options: SliderOptions<'_, H>) -> Option<Node<H>>`
- Host wrapper: `<surface-slider class="sm-slider-host">`
- `SliderSize`: `ExtraSmall` (16dp track), `Small` (24dp, default), `Medium` (40dp), `Large` (56dp), `ExtraLarge` (96dp)

### `SliderOptions<'a, H>`

| Option | Default | Notes |
| --- | --- | --- |
| `id`, `name`, `label` | Required | Valid ID; non-blank `name` and visible or accessible `label` |
| `min`, `max`, `value` | `0.0`, `100.0`, `0.0` | Returns `None` if `min >= max` or non-finite; `value` clamped to `[min, max]` |
| `step` | `None` | `Some(s)` (`s > 0.0`) enables discrete stops and stop dots (`.sm-slider__stops`) |
| `size` | `Small` | Emits `.sm-slider--extra-small` .. `--extra-large` |
| `show_value_indicator` | `true` | Shows floating value bubble (`.sm-slider__bubble`) while focused or dragging |
| `value_text` | `None` | Optional formatted `aria-valuetext` (e.g. `"50%"`) |
| `leading_icon`, `trailing_icon` | `None` | Optional icons on track ends |
| `disabled` | `false` | Native `disabled` on `<input type="range">` |
| `density` | `None` | Optional `data-sm-density` (handle scales 44→32dp; touch target stays 48dp on coarse pointers) |
| `on_input`, `on_change` | `None` | `Event::Input` / `Event::Change` attached to `<input type="range">` |
| `data_attrs` | `[]` | Validated `data-*` on `.sm-slider` |

### Size tokens (parity with the Canvas slider, issue #446)

The CSS track heights match `StandardSliderSize` in
`crates/surface-material/src/standard_slider.rs`. The handle heights and outer
corner radii match too.

| Size | Track | Handle | Outer radius |
| --- | --- | --- | --- |
| `ExtraSmall` | 16 | 44 | 8 |
| `Small` (default) | 24 | 44 | 8 |
| `Medium` | 40 | 52 | 12 |
| `Large` | 56 | 68 | 16 |
| `ExtraLarge` | 96 | 108 | 28 |

The track and handle are drawn with `appearance: none` pseudo-elements. The
active part ends 6 dp before the 4 dp handle. With JavaScript on, the element
sets the CSS custom property `--sm-slider-fill` (a percentage) through a
constructable style sheet, so a strict `style-src` CSP allows it. With JavaScript off the fill stays at 0% and the native thumb position
still shows the value.

In right-to-left the handle, the painted track and the stops mirror. The
direction is that of the nearest `dir`, so `dir="ltr"` around the slider keeps
it left-to-right.

### Out of scope: range, vertical and centered modes

The HTML slider has only the standard single-value horizontal mode. Range,
vertical and centered modes exist in Canvas (`RangeSliderOptions`,
`VerticalStandardSliderPlacement`, `centered_slider`). They are not in the
HTML slider. A native `<input type="range">` has one thumb, so a range slider
needs a two-input composition and new keyboard and ARIA rules. A vertical and a
centered slider need new layout and fill rules. Issue #446 tracks the
size, wavy and time parity only. These three modes are a separate follow-up.

### HTML, classes, and behavior

```html
<surface-slider class="sm-slider-host">
  <div class="sm-slider sm-slider--small">
    <label class="sm-slider__label" for="vol">Volume</label>
    <div class="sm-slider__control">
      <input id="vol" class="sm-slider__input" type="range" name="volume"
             min="0" max="100" step="5" value="40" aria-valuetext="40%">
      <output class="sm-slider__bubble" for="vol" aria-hidden="true">40</output>
    </div>
  </div>
</surface-slider>
```

| Mode | Behavior |
| --- | --- |
| JavaScript off | Native `<input type="range">` handles pointer drag, keyboard `ArrowLeft`/`ArrowRight`/`ArrowUp`/`ArrowDown`/`Home`/`End`/`PageUp`/`PageDown`, right-to-left mirroring of the native input, and form submission. |
| JavaScript on (`<surface-slider>`) | Keeps the place and text of `.sm-slider__bubble` and `aria-valuetext` in sync on `input` and form reset, toggles `.sm-slider--active` while dragging or keyboard-focused, and updates discrete active stop markers using CSS classes/data attributes (no inline styles; active fill ratio uses CSS range styling or discrete stop attributes). |

The bubble stands over the handle. CSS places it from the ratio that the script
sets together with the fill, so it follows a change of the width with no script.
In a browser without constructable style sheets or container query units (before
Safari 16.4), the bubble stays at the start of the track. At the ends of a track
and with a long text, the shown bubble can cover the label above the slider.

```rust
SliderOptions::new("disk", "disk", "Disk use").value(40.0).value_format("{value} %")
```

`value_format` takes the place of `value_text`. A blank format and one without
`{value}` are ignored: they would read the same text at each value. The number
is the value of the input, and the server writes the format too. The server
takes its value to a step as the browser does, for the text and the fill.

The number has a decimal point, not the decimal comma of a locale. Set the
direction of a right-to-left slider with `dir`: the CSS `direction: rtl` without
it puts the bubble outside the track. A listener on the document that stops
`input` in the capture phase keeps the old text.

A value that the application sets by script, without an event, changes neither
the fill, the bubble nor `aria-valuetext`. The application dispatches `input`
on the slider after it.

### Material rules

See [right-to-left and forced colors](../md3-ux-contract.md#right-to-left-and-forced-colors-issue-508) for the target, the source names and the states.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Bubble type | 14/20, weight 400, letter spacing 0.5 ([issue 581](https://github.com/chrischeng-c4/surface/issues/581); it was Label Medium). Compose's token file differs: it names Label Large (500, 0.1), which none of Google's own code draws. Surface follows the spec page, and the canvas draws the same text | `md.comp.slider.value-indicator.label.label-text.*` in the [spec page token table](https://m3.material.io/components/sliders/specs) | Met |
| Right-to-left, track | The active part starts at the right and ends at the handle; the stop colors follow it | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Right-to-left, input | Handle, end icons and native arrow keys mirror | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Active part, forced colors | `Highlight`; the inactive part keeps a `CanvasText` edge | Platform | Met |
| Disabled, forced colors | Handle, edge and active part differ from enabled, in `GrayText` | Platform | Met |

#### Behavior and keyboard (issue 509)

The board is `project/html-behavior.dc.html` on the canvas
[Surface Design](https://claude.ai/artifact/9KWLe6EAppxzNHexgVgeTZ). The owner
confirmed it on 2026-12-21.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Bubble place | Centered over the handle at each value, held between the ends of the track, so also inside the control and clear of its icons. A long text wraps. No sideways scroll | Surface rule | Met |
| Text order | The text of the bubble has the direction of its first letter: "35 %" and "-20" keep their order in a right-to-left page | [Unicode bidirectional algorithm](https://www.w3.org/TR/css-writing-modes-4/#unicode-bidi) | Met |
| Value format | New option `SliderOptions::value_format(&str)`, default none, writes `data-sm-value-format` on the input. `{value}` in it is the number. The script writes the result to the bubble and `aria-valuetext` | Surface rule; the contract allows no script callback | Met |
| `value_text` without a format | It stays while the value is the server's value. At another value the bubble shows the number and `aria-valuetext` is removed; back at the server's value both return, also after a form reset. Text that the application writes during `input`, or later, is kept until the next `input`, and the bubble shows it | ARIA `aria-valuetext`: it must match the value | Met |
| Events | `input` and `change` stay those of the native range | Platform | Met |
| Without the script | The bubble is not shown | Shared rule | Met |
| `value_text` without the script | The server's `aria-valuetext` stays after the value changes. HTML has no way to update it. The same holds for a format | Platform | Stays |
| Right-to-left | The bubble follows the mirrored handle | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Forced colors | The bubble has a `CanvasText` edge | Platform | Met |

A media player keeps its time and volume controls left-to-right ([Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl)). The page does that with `dir="ltr"` around the slider.

---

## Scroll Field (`<surface-scroll-field>`)

- Builder: `scroll_field<H: Host>(options: ScrollFieldOptions<'_, H>) -> Option<Node<H>>`
- Host wrapper: `<surface-scroll-field class="sm-scroll-field-host">`
- `ScrollFieldKind<'a>`:
  - `Numeric { min: i64, max: i64, step: i64, value: i64, unit: Option<&'a str> }`
  - `Choices { options: Vec<ScrollChoice<'a>>, selected_id: Option<&'a str> }`
- `ScrollFieldSize`: `Small`, `Medium` (default), `Large`

### `ScrollFieldOptions<'a, H>`

| Option | Default | Notes |
| --- | --- | --- |
| `id`, `name`, `label`, `kind` | Required | Valid ID; non-blank `name` and `label`; valid numeric range (`min < max`, `step > 0`) or non-empty choices |
| `size` | `Medium` | `.sm-scroll-field--small` / `--medium` / `--large` |
| `looping` | `false` | Wraps `max -> min` and `min -> max` when stepping |
| `supporting_text`, `error` | `None` | Active error sets `aria-invalid="true"` and `.sm-scroll-field--error` |
| `disabled`, `required` | `false` | Native `<input>` / `<select>` flags |
| `density` | `None` | Optional `data-sm-density` (snap row base 56dp, min clamp 40dp) |
| `on_change` | `None` | `Event::Change` on underlying form control |
| `data_attrs` | `[]` | Validated `data-*` on `.sm-scroll-field` |

### HTML, classes, and behavior

For `Numeric`, the Light-DOM fallback is a native `<input type="number" role="spinbutton">`. For `Choices`, it is a native `<select>`. With the script, step buttons (`.sm-scroll-field__step--dec` / `--inc`) and a snap-scroll column (`.sm-scroll-field__wheel`) stand beside it.

| Mode | Behavior |
| --- | --- |
| JavaScript off, or before `<surface-scroll-field>` is defined | Native `<input type="number">` or `<select>` only: typing, arrow stepping, validation and form submission. The step buttons and the column have `display: none`. |
| JavaScript on | A step button, a row of the column, a scroll or a drag of the column, PageUp and PageDown, and Home and End of a choice field select a value. Each value that the user commits fires one `input` and one `change`. The column follows the value from any source. |

### Material rules

See [right-to-left and forced colors](../md3-ux-contract.md#right-to-left-and-forced-colors-issue-508) for the target, the source names and the states.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Right-to-left | Step buttons, unit and text mirror | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Selected number, forced colors | Active wheel option: computed `forced-color-adjust: none`, `color: HighlightText`, `background-color: Highlight`; pixels: the glyph pixels differ from the fill | Platform | Met |
| Disabled, label | `color` `on-surface` 38 % | Contract, pillar 3 | Met |
| Disabled, field body | `background-color` `on-surface` 12 % | Contract, pillar 3 | Met |
| Disabled, field edge | `border-color` `on-surface` 38 % | Contract, pillar 3 | Met |
| Disabled, value (input or select) | `color` `on-surface` 38 % | Contract, pillar 3 | Met |
| Disabled, unit and support text | `color` `on-surface` 38 % | Contract, pillar 3 | Met |
| Disabled, step buttons | Icon `color` `on-surface` 38 %; no hover layer | Contract, pillar 3 | Met |
| Disabled, wheel | `background-color` `on-surface` 12 %, `border-color` `on-surface` 38 % | Contract, pillar 3 | Met |
| Disabled, wheel option | `color` `on-surface` 38 % | Contract, pillar 3 | Met |
| Disabled, active wheel option | `background-color` `on-surface` 12 %, `color` `on-surface` 38 % | Contract, pillar 3 | Met |
| Disabled, forced colors | Label, edges, value, unit, step icons and option text `GrayText`; the active option has a `GrayText` edge | Platform | Met |
| Error, forced colors | The error text carries the state | Platform | Stays: the system palette has no error color |

### Behavior and keyboard (issue 509)

The board is `project/html-behavior.dc.html` on the canvas
[Surface Design](https://claude.ai/artifact/9KWLe6EAppxzNHexgVgeTZ). The owner
confirmed it on 2026-12-21.

The [shared rules](../md3-ux-contract.md#behavior-and-keyboard-issue-509)
apply. The native input or select stays the one control and the form value. The
column is a pointer aid, hidden from assistive technology.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Selected row | The column shows the selected value in its middle row: on upgrade and after each change from any source | Canvas `scroll_field` | Met |
| Column scroll | Wheel, touch and trackpad move the column and it snaps. The row that settles in the middle becomes the value, with one `change` | Canvas `scroll_field` | Met |
| Mouse drag | A mouse drags the column as a finger does. Under 6 px it is a press on a row | Board, canvas `scroll_field`; the [shared press or drag rule](../md3-ux-contract.md#behavior-and-keyboard-issue-509) | Met |
| Ends of the column | `overscroll-behavior: contain`: the page does not move. Measured with the wheel: without it the page moved by 200 px at the bottom and 40 px at the top, with it by nothing | Surface rule | Met |
| Tab order | The column has `tabindex="-1"`; the input or select is the stop | Surface rule | Met |
| Loop | The column stops at its ends. `looping` applies to the step buttons and the arrow keys, as today | Canvas | Met |
| All values | The column has each value of the range. A range of more than 201 values draws no column | Surface rule | Met |
| Home, End, number | They keep moving the caret, as in any editable field (measured). APG lists them as value keys and also asks that the editing keys of a text field work; the field keeps the caret | [APG spinbutton](https://www.w3.org/WAI/ARIA/apg/patterns/spinbutton/), Surface rule | Met |
| Home, End, choice | First and last choice. The page does not move. Today they change nothing on a closed select in Chrome on macOS | [APG listbox](https://www.w3.org/WAI/ARIA/apg/patterns/listbox/) | Met |
| PageUp, PageDown, number | PageUp increases and PageDown decreases by 10 steps, stopping at the ends | APG spinbutton (optional keys); 10 is a Surface rule | Met |
| PageUp, PageDown, choice | PageUp goes 10 choices toward the first, PageDown toward the last, stopping at the ends | Surface rule | Met |
| Arrow keys | As the native control does them: ArrowUp increases a number, and goes toward the first choice in a select | Platform | Met |
| Without the script | Native input or select only. The column and the step buttons are not shown | [Shared rule](../md3-ux-contract.md#parts-that-need-the-script) | Met |
| Disabled | No scroll selection and no keys | Contract, pillar 3 | Met |
| Right-to-left, forced colors | As the rows above; the middle row is the selected row | Platform | Met |

The column lists the lowest number or the first choice at the top, so ArrowUp
brings the row below to the middle in the number form and the row above in the
select form.

Public options and class names stay. A range of 62 to 201 values gets more
rows, and a range of more than 201 values has no `.sm-scroll-field__wheel`.

#### When a scroll picks a value

- A scroll has settled when no scroll event came for 150 ms and no finger or
  mouse holds the column. The script does not use `scrollend`, which some
  browsers do not have, so there is one way in all of them.
- Only a scroll that the user started picks a value: a wheel, a touch or a mouse
  drag that moved the column. A scroll of a script picks nothing, so a value and
  its column do not answer each other.
- A slow scroll with a pause of more than 150 ms picks the value at each pause,
  each with its own `input` and `change`.
- The events that the script sends have `isTrusted` `false`.
- Shift changes nothing: Shift with PageUp or PageDown moves by 10 too.
- The keys are read on the input or select only, not with Ctrl, Alt or Cmd, and
  not while an input method composes. A read-only number field takes PageUp and
  PageDown and does nothing, so the page does not move.

#### When the value changes by a script or the server

The column follows `value`, `valueAsNumber`, `stepUp()` and `stepDown()` of the
input and `value` and `selectedIndex` of the select, with or without an event.
It follows once, in a microtask, after all
writes of a task: read the column after that. It also follows a form reset, the `value`, `min`, `max` and `step` attributes,
replaced options of a select, and new content in the same element. The rows of a
number column are built again when the range changes.

#### Limits

- A frozen control, or one with an own `value` that cannot be redefined, is left
  as it is: the column does not see a write of a script. An event updates it.
- A framework that defines `value` on the input after the element is defined,
  as React does, replaces the wrapper of the element: the column does not see
  later writes of that framework. An event updates it.
- `option.selected = true` on an option of a select fires nothing and changes no
  attribute: the column does not see it. Send `change`, or set `select.value`.
- A number that is out of range or between steps stays in the field. The column
  shows the nearest row and marks none. An empty field marks none, and the
  column stays where it is.
- When the column grows back under 201 values it follows only if the server drew
  a column.

---

## Search (`<surface-search>`)

- Builder: `search<H: Host>(options: SearchOptions<'_, H>) -> Option<Node<H>>`
- Host wrapper: `<surface-search class="sm-search-host">`
- `SearchKind`: `Bar` (inline pill, default) or `View` (bar + docked/modal suggestion combobox panel)
- `SearchSuggestion<'a, H>`: `id`, `label`, `supporting_text`, `leading_icon`, `action` (`Link`, `Submit`, or `SelectValue(&'a str)`)

### `SearchOptions<'a, H>`

| Option | Default | Notes |
| --- | --- | --- |
| `id`, `name`, `label` | Required | Valid ID; non-blank `name` and `aria-label` (or `<label>`) |
| `kind` | `Bar` | `.sm-search--bar` or `.sm-search--view` |
| `placeholder` | `None` | Placeholder hint inside `<input type="search">` |
| `value` | `""` | Initial query string |
| `leading_icon` | `MaterialSymbol::Search` | Rendered in `.sm-search__leading` |
| `clear_label` | `"Clear search"` | `aria-label` on `.sm-search__clear` button |
| `trailing` | `None` | Optional trailing slot (e.g. avatar or filter action) |
| `suggestions` | `[]` | Candidate rows rendered in `<ul id="{id}-listbox" role="listbox">` |
| `open` | `false` | SSR expanded state for `SearchKind::View` |
| `disabled` | `false` | Disables input and clear button |
| `density` | `None` | Optional `data-sm-density` (bar base 56dp, min clamp 40dp; suggestion rows follow `lists` 56→36dp) |
| `on_input`, `on_change` | `None` | Attached to `<input type="search">` |
| `data_attrs` | `[]` | Validated `data-*` on `.sm-search` |

### HTML, classes, and behavior

```html
<surface-search class="sm-search-host">
  <div id="global-search" class="sm-search sm-search--view">
    <div class="sm-search__bar">
      <span class="sm-search__leading" aria-hidden="true"><!-- search svg --></span>
      <input id="global-search-input" class="sm-search__input" type="search" name="q"
             role="combobox" aria-label="Search commands" aria-autocomplete="list"
             aria-expanded="false" aria-controls="global-search-listbox"
             placeholder="Search...">
      <button type="button" class="sm-search__clear" aria-label="Clear search" data-sm-search-clear hidden><!-- close svg --></button>
    </div>
    <ul id="global-search-listbox" class="sm-search__list" role="listbox" aria-label="Suggestions" hidden>
      <li id="global-search-opt-0" class="sm-search__option" role="option" aria-selected="false" data-sm-search-value="theme">
        <span class="sm-search__option-label">Theme settings</span>
      </li>
    </ul>
  </div>
</surface-search>
```

| Mode | Behavior |
| --- | --- |
| JavaScript off | Native `<input type="search">` inside a `<form>` submits queries normally; `open(true)` suggestion links navigate natively. |
| JavaScript on (`<surface-search>`) | Implements WAI-ARIA combobox: typing filters client suggestions (matching `data-sm-search-value` / label) and shows the clear button; `ArrowDown`/`ArrowUp` move `aria-activedescendant` and `.sm-search__option--active` across visible options; `Enter` activates the highlighted link/submit or fills the input; `Escape` closes the open suggestion list first (Escape layer isolation) and only clears/blurs on a subsequent `Escape` while keeping focus on the input. Clicking clear resets value and refocuses the input. |

### Material rules

See [right-to-left and forced colors](../md3-ux-contract.md#right-to-left-and-forced-colors-issue-508) for the target, the source names and the states.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Right-to-left | Leading icon, text, clear button and suggestions mirror | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Active suggestion, forced colors | Active option and its content: computed `forced-color-adjust: none`, `color: HighlightText`, `background-color: Highlight`, icons `color: HighlightText`; pixels: the glyph pixels differ from the fill | Platform | Met |
| Disabled, bar | `background-color` `on-surface` 12 %; no hover layer | Contract, pillar 3 | Met |
| Disabled, leading icon | `color` `on-surface` 38 % | Contract, pillar 3 | Met |
| Disabled, text and placeholder | `color` `on-surface` 38 % | Contract, pillar 3 | Met |
| Disabled, clear button | Icon `color` `on-surface` 38 %; no hover layer | Contract, pillar 3 | Met |
| Disabled, forced colors | Leading icon, text, placeholder, clear icon and bar edge `GrayText` | Platform | Met |

#### Behavior and keyboard (issue 509)

The [shared rules](../md3-ux-contract.md#behavior-and-keyboard-issue-509)
apply.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Without the script | The server writes no `tabindex="-1"` on the suggestion links and buttons: Tab reaches each one of an `open(true)` search. A disabled search keeps `-1` | Pillar 6 | Met |
| With the script | The input is the one Tab stop of the combobox. The element sets `tabindex="-1"` on the suggestions, also on those added later | [APG combobox](https://www.w3.org/WAI/ARIA/apg/patterns/combobox/) | Met |

The markup changes: the suggestion links and buttons have no `tabindex`.

---

## CSS & CSP

- CSS files: `slider.css`, `scroll-field.css`, `search.css` (included in `surface-material.css` inside `@layer surface-material`).
- Zero inline styles, zero Shadow DOM, zero HTML string injection.
