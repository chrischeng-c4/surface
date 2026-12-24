# HTML Text field

Status: implemented. Read the [shared design](../material-web.md) first.

A text field takes one line or several lines of text. The numbers come from
[`outlined_text_field.rs`](../../crates/surface-material/src/outlined_text_field.rs),
its adornment and counter files, and the
[text field audit](../stitch-md3/text-fields.md). Google's page is
[Text field specifications](https://m3.material.io/components/text-fields/specs).

## Variants

| Choice | Values |
| --- | --- |
| Appearance | Outlined, Filled |
| Lines | One line, or several |
| Editing | Editable (default), ReadOnly, Disabled |
| Extras | Leading icon, prefix, suffix, supporting text, counter |

There is one size.

| Measure | Value |
| --- | --- |
| Min height of the face | 56 px |
| Default width | 280 px, or the parent if that is narrower |
| Side padding | 16 px. With an icon, 12 px before it and 16 px after |
| Icon | 24 px |
| Corners | Outlined 4 px. Filled 4 px at the top only |
| Border or bottom line | 1 px. 3 px on focus |
| Gap above the supporting text | 4 px |
| Gap between supporting text and counter | 16 px |
| Value, and label at rest | Body Large |
| Floating label, supporting text, counter | Body Small |

## Options

| Option | Canvas | HTML | Reason for a difference |
| --- | --- | --- | --- |
| `id` | Required | Required | |
| `label` | Required | Required | |
| `value` | Current value | First value | The browser owns the text after that |
| `placeholder`, `supporting_text`, `error` | Yes | Same | |
| `editability` | Yes | Same | |
| `appearance` | Argument or method | Option | |
| `direction`, `text_scale` | Yes | Removed | `dir` and `rem` |
| `name` | - | Required | A field without a name is not submitted |
| `required` | - | Optional | Native check |
| `kind` | - | Text (default), Email, Password, Search, Tel, Url, Number | Native keyboard and check |
| `autocomplete` | - | Optional text | Browser fills in the value |
| `autofocus` | - | Optional | For the first wrong field after a failed submit |
| `label_above` | Automatic | Optional, off | CSS alone cannot measure the label |
| Lines | `MultilineTextFieldSize`: `Grow`, `FixedRows` | `TextFieldLines`: `Grow`, `Multiline`, also written `fixed_rows` | |
| Leading icon, prefix, suffix | `TextFieldAdornments` | Same names | |
| `trailing_action` | Yes | Not in the first batch | Most uses need JavaScript |
| Counter | `TextFieldCounterOptions` | Same | Without JavaScript, HTML shows the count of the sent value. `<surface-text-field>` updates it on input |
| `on_input`, `on_submit` | Closures | `on_input`, `on_change`, optional | Submit is native |
| Error icon | `with_error_indicator` | Not in the first batch | The error text carries the meaning |

The builder returns `None` for a blank ID, label or name, and for an ID
with a space. `Password` writes no `value` into the HTML, so a password
never comes back in a page.

## HTML

An outlined field with supporting text:

```html
<div class="sm-text-field sm-text-field--outlined">
  <div class="sm-text-field__face">
    <input id="email" class="sm-text-field__input" type="email"
           name="email" value="" placeholder=" " required
           aria-describedby="email-support">
    <label class="sm-text-field__label" for="email">Email</label>
    <span class="sm-text-field__outline" aria-hidden="true">
      <span class="sm-text-field__notch">Email</span>
    </span>
  </div>
  <div class="sm-text-field__below">
    <p id="email-support" class="sm-text-field__support">We reply here.</p>
  </div>
</div>
```

The same field after a failed submit:

```html
<div class="sm-text-field sm-text-field--outlined sm-text-field--error">
  <div class="sm-text-field__face">
    <input id="email" class="sm-text-field__input" type="email"
           name="email" value="jo@" placeholder=" " required autofocus
           aria-invalid="true" aria-describedby="email-support">
    ...
  </div>
  <div class="sm-text-field__below">
    <p id="email-support" class="sm-text-field__support">Enter a full address.</p>
  </div>
</div>
```

| Case | Change |
| --- | --- |
| Filled | `sm-text-field--filled`. No outline part |
| Several lines | `<textarea rows>` in place of `<input>`. The value is its text |
| `Grow` | `rows="1"` and class `sm-text-field--grow` |
| Read-only | `readonly` |
| Disabled | `disabled` |
| Leading icon | `<span class="sm-text-field__icon">` with an SVG, before the input |
| Prefix, suffix | `<span id="email-prefix" class="sm-text-field__prefix">` with two parts: the visual text with `aria-hidden="true"`, and the spoken name, which only assistive technology gets |
| Counter | `<p id="email-count" class="sm-text-field__count">` in the row below |
| Label above | `sm-text-field--label-above`. The notch stays closed |

- `aria-describedby` lists only the parts that exist, in this order:
  support, prefix, suffix, count.
- The input comes before the label in the HTML. CSS can then move the label
  from the state of the input. The `for` attribute still links them.
- The notch repeats the label in small type. It sets the width of the gap
  and is hidden from assistive technology.

## The floating label

The label floats when the field has focus or has text. CSS finds an empty
field with `:placeholder-shown`, which needs a placeholder. Without one
from the caller, the field writes a single space.

The placeholder is invisible until the field has focus, so it never covers
a resting label. The label also floats when the browser fills in the value.

A label that is too long ends with an ellipsis. Its full text is still the
name of the field. Set `label_above` for long labels. The canvas measures
the label and does this itself.

## Colors

| Part | Rest | Hover | Focus | Error | Disabled |
| --- | --- | --- | --- | --- | --- |
| Filled container | Surface Container Highest | On Surface 8% over it | As rest | As rest | On Surface 4% |
| Outlined border | Outline | On Surface | Primary | Error | On Surface 12% |
| Filled bottom line | On Surface Variant | On Surface | Primary | Error | On Surface 38% |
| Label, Outlined | On Surface Variant | On Surface | Primary | Error | On Surface 38% |
| Label, Filled | On Surface Variant | On Surface Variant | Primary | Error | On Surface 38% |
| Value | On Surface | On Surface | On Surface | On Surface | On Surface 38% |
| Caret | - | - | Primary | Error | - |
| Supporting text, counter | On Surface Variant | Same | Same | Error | On Surface 38% |
| Leading icon, prefix, suffix, placeholder | On Surface Variant | Same | Same | Same | On Surface 38% |

A wrong field without focus uses On Error Container for its border and
label on hover. The counter turns to Error only when the text is over the
limit.

The border grows inward on focus. Nothing moves. The focus border is the
focus mark of this component, so there is no extra ring.

**Forced colors.** The face uses `Field` and `FieldText` with a border in
both appearances. The focus border is 3 px in `CanvasText`. Labels above the field
and text below it use `CanvasText`. Disabled parts use `GrayText`.

## Counter

The counter counts what a reader sees as one character, as the canvas does.
The server writes the count of the value that it sends.
`<surface-text-field>` updates it on each input. Without JavaScript it stays.

The limit is soft. The field does not write `maxlength`, because
[`maxlength`](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Elements/input)
counts UTF-16 units. One emoji can be several. The server checks the limit.

### What a page pays for

This matters for a page that builds its fields in the browser, as WebAssembly.
The count needs the Unicode tables of `unicode-segmentation`.

- Only a page that makes a `TextFieldCounterOptions` pays for the counting.
  `TextFieldOptions::counter` makes one too.
- A page that never makes one gets no code and no tables of
  `unicode-segmentation`, and no code that builds the live over-limit error.
  It still has the few lines that write the count element.

The reason: whether a field has a counter is an option at run time, so the
compiler cannot drop code that `text_field` calls. `text_field` therefore
does not call the counter. `TextFieldCounterOptions::new` keeps a pointer to
the function that does the work, and nothing else names that function.
The test `tests/size_619.rs` builds two small WebAssembly modules and reads
them to check this.

One limit comes with the pointer: a constant that contains a
`TextFieldCounterOptions` cannot be a pattern in `match` or `if let`. This
holds for the value itself and for a value around it, such as
`Some(TextFieldCounterOptions::new(2))`. A `None` constant can still be a
pattern. Compare with `==`.

## Classes

| Class | Use |
| --- | --- |
| `sm-text-field` | Root |
| `sm-text-field--outlined`, `--filled` | Appearance |
| `sm-text-field--error`, `--label-above`, `--grow` | State and layout |
| `sm-text-field__face`, `__input`, `__label`, `__outline`, `__notch` | The field |
| `sm-text-field__icon`, `__prefix`, `__suffix` | Extras |
| `sm-text-field__below`, `__support`, `__count` | The row below |

## Usage

A text field takes one line or several lines of text.

- **Name.** `name` is required. A field without a name is not submitted.
- **Errors.** `error` replaces the supporting text, adds the error class and
  sets `aria-invalid="true"`. A disabled field shows no error and is never
  invalid.
- **After a failed submit.** The server returns the page with the typed text
  and the error. Set `autofocus` on the first wrong field. A screen reader
  then reads its name, state and error.
- **Browser checks.** `required` and `kind` still run in the browser and show
  the browser's own message. Put `novalidate` on the form to leave all checks
  to the server. The server must always check.
- **Password.** The HTML never holds the value.
- **Read-only and disabled.** A read-only field can be focused, selected and
  copied, and it is submitted. The builder leaves
  [`required`](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Attributes/readonly)
  out, because it has no effect. A disabled field cannot be focused and is not
  submitted.
- **Several lines.** `Grow` uses `field-sizing: content`. In a browser without
  it, `<surface-text-field>` sets the rows from the line breaks, not from
  wrapped lines. Without JavaScript there, the field has one row that the user
  can resize. `Multiline` scrolls inside.
- **Without JavaScript** the field is a native input. The counter keeps the
  count that the server sent.
- **Weave.** Do not put a text field in a Weave island before v0.4. The island
  builds the field again and loses the typed text.

## Accessibility

| Input | One line | Several lines |
| --- | --- | --- |
| Tab | Reaches the field once | The same |
| Enter | Submits the form | Adds a line |
| Click on the face or label | Puts the caret in the field | The same |

- **Native input.** Text input, selection, clipboard and Chinese input are
  native.
- **Name.** The `<label>` is linked with `for`.
- **Description.** `aria-describedby` lists the supporting or error text, the
  prefix, the suffix and the counter, when they exist. `aria-errormessage` is
  not used.
- **Prefix and suffix.** The visible text is hidden from assistive technology,
  which gets the spoken name.
- **No live region.** The HTML component writes none. The canvas announces new
  errors at once.
- **Forced colors.** The face keeps a border, and focus makes it 3 px.

## Acceptance

1. Each appearance, line mode, editing mode and extra writes the expected
   HTML.
2. A blank ID, label or name returns `None`.
3. `for`, `id` and every ID in `aria-describedby` match, with no
   duplicates.
4. Sizes, corners and border widths match the table in Chrome. Focus does
   not move the text.
5. Colors equal the token values in light and dark for each column of the
   color table.
6. The label rests in an empty field. It floats on focus, with text, and
   after the browser fills in a value.
7. With JavaScript off, the form sends the typed text under `name`.
8. Enter submits from one line and adds a line in several.
9. A read-only value is sent. A disabled value is not.
10. After an error page, the typed text is still there, and focus is in
    the first wrong field.
11. The accessibility tree shows the label as the name, the error in the
    description, and the invalid, read-only, required and disabled states.
12. A multiline value that starts with a line break comes back unchanged.
13. A value of `</textarea><script>` and one of `"><b>` show as text.
14. A password value does not appear in the HTML.
15. The counter counts a joined emoji as one.
16. Forced colors show the edge, the focus and the disabled state.
17. At 320 px and 200% text, no text overlaps, left to right and right to
    left.

## Material rules

Target for [issue 505](https://github.com/chrischeng-c4/surface/issues/505). The [shared rules](../md3-ux-contract.md#shared-rules-for-html-components) apply too; they also explain the source names. "Met" rows hold today. The computed style check in [verification](../verification.md#html-computed-style-check) guards every row.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Face | 56 min (`text_field::FACE_MIN_HEIGHT`), corner 4 (`CORNER_RADIUS`), side padding 16 (`SIDE_PADDING`) | `OutlinedTextFieldTokens` | Met |
| Outline and floating label | The outline opens behind the floating label: notch padding 4 (`NOTCH_PADDING`). No line crosses the text, on any background. The label has no background fill of its own. The same holds for a field that the browser autofilled | [Text field specs](https://m3.material.io/components/text-fields/specs) | Met |
| Border width | 1 at rest, 3 on focus (`BORDER_WIDTH_REST`, `BORDER_WIDTH_FOCUSED`) | `OutlinedTextFieldTokens` | Met |
| Focus with hover | A focused field keeps the focus colors (`primary`, or `error`) under the pointer, for the outline, the bottom line and the label | `OutlinedTextFieldTokens` FocusOutline, FocusLabel | Met |
| Text start with a leading icon | Value, resting label, prefix and placeholder start at 52 (`LEADING_ICON_INSET`): 12 + icon 24 + 16 | Canvas, Compose `TextFieldDefaults` | Met |
| Prefix and suffix | Hidden from sight while the label rests (empty and not focused). Shown once the label floats. They stay in the accessibility tree. With `label_above` they always show | Canvas `outlined_text_field.rs` | Met |
| Trailing icon, invalid | `error`. On hover without focus: `on-error-container`. The leading icon stays `on-surface-variant` | `OutlinedTextFieldTokens` ErrorTrailingIcon | Met |
| Trailing icon, disabled | `on-surface` 38% | `OutlinedTextFieldTokens` | Met |
| Label and value type | Body Large; floating label Body Small | `OutlinedTextFieldTokens` | Met |
| Long label | One line with an ellipsis, inside the face; the notch is never wider than the face less 24 | Canvas | Met |
| Right-to-left | Icons, affixes, label and notch mirror | Canvas | Met; guard only |
| Forced colors | Face edge 1, focus 3 in `CanvasText`, disabled `GrayText`; the notch stays open | Canvas | Met |
| Hit area | The whole face places the caret, the empty padding included. 48 min on touch. A prefix or suffix glyph does so only with `<surface-text-field>`, see below | [MD3 UX contract](../md3-ux-contract.md#hit-target-routing-targetmodeauto) | Met |

Without the script, a click on the prefix or suffix text does not place the
caret. The text lets the pointer through to the face, and only the script
moves a face click to the input: the input cannot lie under an affix of unknown
width without a change of markup. The icons also let the pointer through. They
are decorative SVG (`IconSource`), so no caller can put a control there.

Markup does not change. The outline is drawn by `.sm-text-field__outline::before`, the notch and `::after`.
