# HTML Pickers (Date Picker, Date Range Picker, Docked Date Picker, Time Picker)

Status: specified (Phase 1 Docs). Read the [shared design](../material-web.md),
[MD3 UX Contract](../md3-ux-contract.md), [HTML Dialog](dialog.md), and
[Web Components](web-components.md) first.

This specification covers the two MD3 Picker families for
`surface-material-html`, completing all 40/40 MD3 families:

- `date_picker`, `date_range_picker`, `docked_date_picker` (`crates/surface-material-html/src/date_picker.rs`, `<surface-date-picker>`)
- `time_picker` (`crates/surface-material-html/src/time_picker.rs`, `<surface-time-picker>`)

---

## Date Pickers (`<surface-date-picker>`)

Three builders share a calendar date model (`CalendarDate { year: i32, month: u8, day: u8 }`, validated for real Gregorian dates):

- `date_picker<H: Host>(options: DatePickerOptions<'_, H>) -> Option<Node<H>>` — Modal single-date calendar
- `date_range_picker<H: Host>(options: DateRangePickerOptions<'_, H>) -> Option<Node<H>>` — Modal start/end date range picker
- `docked_date_picker<H: Host>(options: DockedDatePickerOptions<'_, H>) -> Option<Node<H>>` — Inline `<input type="date">` field + calendar button opening an anchored popup panel

Host wrapper: `<surface-date-picker class="sm-date-picker-host">`

### Common options

| Option | Default | Notes |
| --- | --- | --- |
| `id`, `name`, `label` | Required | Valid ID; non-blank form `name` and accessible `label` |
| `value` / `range` | `None` | Selected `CalendarDate` (or `(Option<CalendarDate>, Option<CalendarDate>)` for range) |
| `min`, `max` | `None` | Optional inclusive `CalendarDate` bounds; out-of-range days are disabled |
| `display_month` | Month of the selected date, else of `today`, else of the UTC clock, inside `min` and `max`; December 2026 where there is no clock | `(year, month)` shown in the SSR calendar grid |
| `today` | `None` | The date that the server HTML marks, in the user's time zone. The script uses the browser's date |
| `first_day_of_week` | `0` (Sunday) | `0..=6` (`0 = Sun`, `1 = Mon`, …) |
| `open` | `false` | SSR open state for modal `<dialog>` or docked popup |
| `supporting_text`, `error` | `None` | Linked via `aria-describedby` and `aria-invalid="true"` |
| `disabled`, `required` | `false` | Native `<input>` flags |
| `density` | `None` | Optional `data-sm-density` (day cells scale 40→32dp; coarse pointers keep 48×48dp hit targets) |
| `on_change` | `None` | `Event::Change` attached to the underlying native `<input>` |
| `data_attrs` | `[]` | Validated `data-*` on root container |

### `confirm` (modal and range builders)

`confirm(true)` adds Cancel, OK and an input mode. The docked picker does not
have it. A blank text gives the default.

| Option | Default | Notes |
| --- | --- | --- |
| `confirm` | `false` | A day press marks a draft; only OK writes the inputs |
| `confirm_label`, `cancel_label` | `"OK"`, `"Cancel"` | The two buttons |
| `input_mode_label`, `calendar_mode_label` | `"Switch to text input"`, `"Switch to calendar"` | The name of the header toggle in each mode |
| `input_title` | `"Enter date"`, range: `"Enter dates"` | The title over the fields |
| `empty_date_error` | `"Enter a date"` | |
| `incomplete_date_error` | `"Enter a complete date"` | A partly typed date |
| `min_date_error` | `"Choose a date from {date}."` | `{date}` is `min`, written in the language of the picker |
| `max_date_error` | `"Choose a date up to {date}."` | `{date}` is `max` |
| `end_before_start_error` | `"Choose an end date on or after the start date."` | Range only |

The texts are in the public `DatePickerTexts` (field `texts` of the two option
types). The field labels are the labels of the native inputs.

### HTML structure (Docked Date Picker)

```html
<surface-date-picker class="sm-date-picker-host" data-sm-picker-mode="docked">
  <div id="due-date" class="sm-date-picker sm-date-picker--docked">
    <div class="sm-date-picker__field">
      <label class="sm-date-picker__label" for="due-date-input">Due date</label>
      <input id="due-date-input" class="sm-date-picker__input" type="date" name="due_date" value="2026-12-16">
      <button type="button" class="sm-date-picker__toggle"
              aria-label="Open calendar" aria-haspopup="dialog" aria-expanded="false"
              aria-controls="due-date-panel" data-sm-date-toggle>
        <!-- calendar icon svg -->
      </button>
    </div>
    <div id="due-date-panel" class="sm-date-picker__panel" role="dialog" aria-label="Choose date" hidden>
      <div class="sm-date-picker__header">
        <div class="sm-date-picker__heading" aria-live="polite">
          <button type="button" class="sm-date-picker__title" aria-expanded="false" data-sm-date-years>
            <span class="sm-date-picker__month-label" data-sm-year="2026" data-sm-month="12">December 2026</span><!-- arrow -->
          </button>
        </div>
        <div class="sm-date-picker__nav-group">
          <button type="button" class="sm-date-picker__nav" data-sm-date-prev aria-label="Previous month"><!-- chevron --></button>
          <button type="button" class="sm-date-picker__nav" data-sm-date-next aria-label="Next month"><!-- chevron --></button>
        </div>
      </div>
      <div class="sm-date-picker__body">
      <table class="sm-date-picker__grid" role="grid" aria-label="December 2026">
        <thead><tr><th scope="col" abbr="Sunday">S</th><!-- ... --></tr></thead>
        <tbody>
          <tr>
            <td role="gridcell" aria-selected="true"><button type="button" class="sm-date-picker__day sm-date-picker__day--selected" tabindex="0" data-sm-date="2026-12-16">16</button></td>
          </tr>
        </tbody>
      </table>
      </div>
    </div>
  </div>
</surface-date-picker>
```

### Behavior (`<surface-date-picker>`)

| Mode | Behavior |
| --- | --- |
| JavaScript off | Native `<input type="date">` (or two date inputs for range) provides browser date entry, min/max validation, and form submission without JS. |
| JavaScript on (`<surface-date-picker>`) | Implements **2D calendar grid roving `tabindex`** per Pillar 4 of [MD3 UX Contract](../md3-ux-contract.md): `ArrowLeft`/`ArrowRight` (`±1 day`, RTL-aware), `ArrowUp`/`ArrowDown` (`±7 days`), `Home`/`End` (week start/end), `PageUp`/`PageDown` (`±1 month`), `Shift+PageUp`/`Shift+PageDown` (`±1 year`), `Enter`/`Space` selects day (or start then end date in range mode), syncs `<input>` value + dispatches `change`, and closes at once. Today has a mark and the month title opens the years (see "Behavior and keyboard" below). A modal or range picker with `confirm(true)` does not close on a day press (see below). Docked panels flip automatically at viewport boundaries (`data-sm-placement`); modal pickers trap focus via `<dialog>.showModal()`. Pressing `Escape` closes the panel/dialog (respecting Escape layer isolation) and **restores focus to the invoking toggle button**. |

### Material rules

See [right-to-left and forced colors](../md3-ux-contract.md#right-to-left-and-forced-colors-issue-508) for the target, the source names and the states.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Weekday names | Body Large ([issue 581](https://github.com/chrischeng-c4/surface/issues/581); it was Body Small at weight 500). In a panel of 288 px at 200% text the seven names stay inside the panel | `DatePickerModalTokens.WeekdaysLabelTextFont` | Met |
| Right-to-left, grid | The calendar grid mirrors and the arrow keys follow it | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Right-to-left, chevrons | Previous and next month chevrons mirror | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Selected day, forced colors | Selected day: computed `forced-color-adjust: none`, `color: HighlightText`, `background-color: Highlight`; pixels: the glyph pixels differ from the fill | Platform | Met |
| Range, forced colors | Each day in the range has a 1 px `Highlight` line above and below on its cell. The first and last day are filled like a selected day (the pair above) | Platform | Met |
| Disabled days and field, forced colors | `GrayText` | Platform | Met |
| Error, forced colors | The error text carries the state | Platform | Stays: the system palette has no error color |

### Behavior and keyboard (issue 509)

The board is `project/html-pickers-behavior.dc.html` on the canvas
[Surface Design](https://claude.ai/artifact/9KWLe6EAppxzNHexgVgeTZ). The owner
confirmed it on 2026-12-21.

The [shared rules](../md3-ux-contract.md#behavior-and-keyboard-issue-509)
apply. "Modal" means the modal and the range picker. Material 3 modal pickers
confirm with OK. That changes when an application gets `change`, so it is an
option, off by default, with no planned date to change that (owner,
2026-12-20). The docked picker keeps committing at once, as the canvas docked picker
does.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Today | A 1 px `primary` outline and `primary` number, and `aria-current="date"`. A selected day keeps its fill and has no outline, except in forced colors. A disabled day that is today is marked too. The years have no mark for the present year | `DatePickerModalTokens` DateTodayContainerOutline | Met |
| Which day is today | With the script, the browser's local date. Option `today(CalendarDate)` on all three builders, default none, writes `data-sm-today` and draws the mark in the server HTML, for the first paint and for pages without JavaScript; the application sets it in the user's time zone. The script replaces it. The script reads the date when the element upgrades and at each opening, so a page that is open past midnight marks the new day at the next opening, or at the next month change. A picker that stays open keeps its mark until then. A cached page shows the date of its render until the script runs, and keeps it without JavaScript | Canvas `today`; Surface rule | Met |
| Month with no value | Without a value and `display_month`, the month shown is the month of today. When `min` and `max` leave no day in it, the nearest month inside them is shown, and opening focuses its first enabled day; a new day follows the same rule. With the script: the browser's. In the server HTML: the month of `today`, else the UTC date of the system clock. `wasm32-unknown-unknown` has no clock: there, without `today`, December 2026 stays. The server marks such a calendar with `data-sm-follows-today`; at an opening in a new month it moves there, until the user changes the month. `display_month` keeps the month fixed; `today` keeps the server HTML fixed, but the script uses the browser's date | Surface rule | Met |
| Modal OK and Cancel | New option `confirm(bool)` on the modal and range builders, default `false`: a day press commits and closes, as before. With `true` the footer has Cancel and OK, and a day press or a typed date changes a draft. OK writes each native input whose value differs, fires one `input` and one `change` for each, and closes; with no difference it fires nothing. Cancel, Escape and a press on the backdrop close and leave the inputs as they were. A range enables OK when both ends are set and the end is not before the start | [Material 3 date picker guidelines](https://m3.material.io/components/date-pickers/guidelines): OK confirms, Cancel and outside dismiss; canvas | Met |
| Draft | It is not the value: the inputs, `FormData`, `input` and `change` see nothing before OK. Each opening starts from the inputs and shows the month of their date. A day earlier than the start, or a press after both ends, starts a new range | Surface rule | Met |
| Draft and the application | A dialog that the application opens, with `showModal()` or `open`, starts a draft as the toggle does. A script or the server writes another value into an input, or the form is reset: the draft is replaced by what the inputs then hold, and the picker stays open. It shows at once; a write that nothing reports (`stepUp`, the setter of the prototype) shows within 100 ms, as the script compares the inputs while a draft is open. A write of the same value, new rows, new inputs, a new `min` or `max`, a moved element and a whole picker that is written again with `open` keep the draft. New markup without `open`, a `close()` call or the removal of `open` closes the picker and drops the draft, as Cancel does. A `close()` and a new opening in the same task keep it | Surface rule | Met |
| Button names | New options `confirm_label`, default `"OK"`, and `cancel_label`, default `"Cancel"`, used with `confirm(true)`. Cancel keeps `data-sm-date-close`; OK has `data-sm-date-confirm`. OK is `disabled` when it cannot confirm, also in the server HTML; if it had the focus, the focus goes to Cancel | Canvas labels | Met |
| Year selection | The month title is a button with `aria-expanded`; the live region is around it. It shows a grid of years, 3 in a row, in place of the days, at the same size, scrolled to the shown year, which has the focus and the fill: the years of `min` to `max`, else 1900 to 2100. With one bound outside that range, a hundred years from the bound. Arrows move by 1 and 3, Home and End go to the first and last. PageUp and PageDown (optional keys of the APG grid) move by 15, five rows, and stop at the first and last; 15 is a Surface rule. The grid is named with the browser's word for "year" in the language of the picker (`Intl.DisplayNames`), else by the month title. Enter or a press picks the year, keeps the month inside `min` and `max` and the day inside the month, and returns to the days. The title closes the years too. Escape leaves the year grid, with the focus on the title, before it closes the picker. Each opening starts with the days. The month buttons are hidden while the years show | Compose `DatePicker` `YearRange`; canvas year mode; APG grid | Met |
| Input mode, with `confirm(true)` only | A toggle in the header swaps the grid for one date field, or two for a range. They are `<input type="date">` with `min` and `max`, no `name` and `form=""`, so no form sends or checks them. Their `input` and `change` stop at the picker for listeners that bubble; a capture listener on the document or the window sees them. The dialog keeps its name "Choose {label}" in both modes, as the canvas picker keeps one dialog name; the visible title says "Enter date". A year over 9999 is an error: a form and a server take four digits, so the fields have `max="9999-12-31"` when there is no earlier `max`. OK is disabled while a field is empty, partly typed, out of bounds or the end is before the start. The toggle keeps the draft both ways, and the grid shows the month of the draft. Enter in a field confirms when the draft is complete, else it shows the errors; it never submits a form, and a repeated Enter does nothing | [Material 3 date picker accessibility](https://m3.material.io/components/date-pickers/accessibility); canvas | Met |
| Input errors | A field shows its error after the focus left it, or after Enter or OK: not while the user types it the first time. From then on the text follows the field. The error of an end before the start shows when either field was left. The first error is in one line under the fields (`aria-live="polite"`), and each wrong field has `aria-invalid` and `aria-describedby`. The line is kept when empty (two lines in a window of 360 px or less), so with the default texts the buttons do not move under the pointer. A longer text of your own may wrap and move them | Surface rule | Met |
| Toggle names | New options `input_mode_label`, default `"Switch to text input"`, and `calendar_mode_label`, default `"Switch to calendar"`. The name says the mode that a press gives | Canvas | Met |
| Focus | Opening focuses the selected day, else today, else the first enabled day; in a month with no enabled day, the first control. Each opening starts with the days. The toggle to input mode focuses the first field; the toggle back keeps the focus. Closing returns to the toggle | Contract, pillars 4 and 5 | Met |
| Page behind | A modal picker does not let the page scroll | [Page lock](../md3-ux-contract.md#page-lock-behind-a-modal) | Met |
| Server-open | A modal picker that the server rendered open becomes modal when the element upgrades | [APG modal dialog](https://www.w3.org/WAI/ARIA/apg/patterns/dialog-modal/) | Met |
| Range, first press | Without `confirm`, as before: the first day writes the start input and empties the end, with no `change`, and Escape keeps that (measured). With `confirm(true)` it only marks the draft, and Escape leaves both inputs | Surface rule | Met |
| Without the script | The native inputs; the calendar toggle and the arrow of the month title are not shown. A picker with `open(true)` still shows its calendar in place, with the server's mark, to read: its buttons have no effect. With `confirm(true)`, Cancel, OK and the mode toggle are not shown and the fields stay hidden. This is an exception to "Tab reaches each control that does something": hiding the buttons would hide the calendar that the application asked to show | [Shared rule](../md3-ux-contract.md#parts-that-need-the-script) | Met |
| Right-to-left | Year grid and its arrows mirror; the header, the fields, their labels and the buttons follow the page. The digits of a date field stay as the browser writes them | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Forced colors | Today has a 1 px `ButtonText` edge; the selected year is `Highlight` with `HighlightText`; a disabled OK is `GrayText`; a field has a `CanvasText` edge, and the error text carries the error | Platform | Met |

A range on the page draws each of its two inputs as the outlined field of the
single picker: the same edge, radius, fill and height (so density follows), the
`error` edge with `error`, and a `CanvasText` edge in forced colors. The label
stays above and the toggle sits in the row of the inputs. In a window of 360 px
or less the two fields stack, label over field, with the toggle at the end of the
first field. The markup is the same; the rules are style only.

On a narrow screen (under about 372 px) the seven columns do not fit at 40 px:
the day stays a circle and gets smaller (about 33 px at 320 px), while its row
and touch target stay 40 px high. When the month title and the header buttons
do not fit in one row, the last button goes to a second row, at the end. A modal dialog is at most 32 px narrower than
the window.

Markup changes: the month title is a `button`, and comes first in the header,
with the two month buttons in a `.sm-date-picker__nav-group` after it. The grid
is in a `.sm-date-picker__body`. The year grid is made by the script. With
`confirm(true)` the root has `.sm-date-picker--confirm`, the footer has two
buttons, the header has the mode toggle (`data-sm-date-mode`) and a hidden
input title, and the body has the hidden fields (`data-sm-date-field`).

---

## Time Picker (`<surface-time-picker>`)

- Builder: `time_picker<H: Host>(options: TimePickerOptions<'_, H>) -> Option<Node<H>>`
- Host wrapper: `<surface-time-picker class="sm-time-picker-host">`
- `TimePickerMode`: `Input` (two spinbutton fields, default), `Dial`, `Scroll`. `Dial` adds a clock face, `Scroll` adds columns
- `TimeClockFormat`: `Hour24` (default) or `Hour12` (adds AM/PM segmented period selector)

### `TimePickerOptions<'a, H>`

| Option | Default | Notes |
| --- | --- | --- |
| `id`, `name`, `label` | Required | Valid ID; non-blank form `name` and accessible `label` |
| `mode` | `Input` | `.sm-time-picker--input`, `--dial`, or `--scroll` |
| `format` | `Hour24` | `Hour24` (`00..23`) or `Hour12` (`01..12` + AM/PM) |
| `hour`, `minute` | `None` | Valid `0..=23` and `0..=59`; out-of-range returns `None` |
| `open` | `false` | Adds `.sm-time-picker--open` only. The time picker is inline; it has no modal form |
| `supporting_text`, `error` | `None` | Linked via `aria-describedby` and `aria-invalid="true"` |
| `disabled`, `required` | `false` | Native `<input>` flags |
| `density` | `None` | Optional `data-sm-density` (input fields scale 56→40dp; dial diameter 256→224dp) |
| `on_change` | `None` | `Event::Change` attached to native `<input type="time">` |
| `data_attrs` | `[]` | Validated `data-*` on `.sm-time-picker` |

### HTML structure & behavior (`<surface-time-picker>`)

The Light-DOM fallback is a native `<input type="time" name="{name}" value="HH:MM">`
paired with structured hour/minute spinbutton fields (`.sm-time-picker__hour`,
`.sm-time-picker__minute`), optional AM/PM toggle buttons
(`.sm-time-picker__period`), and an optional `.sm-time-picker__dial` clock face or
`.sm-time-picker__columns` with the parts of a scroll field.

| Mode | Behavior |
| --- | --- |
| JavaScript off | Native `<input type="time">` handles time entry, validation, and form submission natively. The hour and minute fields, AM and PM, the dial and the columns are not shown. |
| JavaScript on (`<surface-time-picker>`) | The fields are the control, and the native `<input type="time">` is hidden to the eye and keeps the form value. Keys: see [behavior and keyboard](#behavior-and-keyboard-issue-509-1). Two typed digits in the hour field move to the minute. The dial sets the hour and then the minute, by pointer or by keys. The columns set each part by pointer. |

### Time input size (parity with Canvas, issue #446)

The Input mode fields are 72 dp high with the Display Medium type role,
matching `time_input.rs` in Canvas (`FIELD_HEIGHT` 72 dp, `DISPLAY_MEDIUM`).
The token is `components::time_picker::FIELD_HEIGHT` and the CSS custom
property is `--sm-time-field-height`. The native fallback input is also 72 dp
high. The older 56 dp `INPUT_HEIGHT` token stays for existing callers.

Google has separate tokens for the input field and for the dial's time
selector. The token crate keeps one value of each. `FIELD_HEIGHT` (72) and
`DISPLAY_TYPE_ROLE` (Display Medium) are the input field's; Google's selector
has 80 and Display Large. `PERIOD_SELECTOR_HEIGHT` (80) is the dial's; Google's
input form has 72, and no component reads this constant. The widths are the
same in both forms.

### Material rules

See [right-to-left and forced colors](../md3-ux-contract.md#right-to-left-and-forced-colors-issue-508) for the target, the source names and the states.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Right-to-left, time | Hour, colon, minute and the dial stay left-to-right | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Right-to-left, period | AM and PM sit to the left of the time | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Selected period and number, forced colors | Selected AM or PM: computed `forced-color-adjust: none`, `color: HighlightText`, `background-color: Highlight`. The dial is a drawing: handle and hand `fill` or `stroke` `Highlight`, the number under the handle `HighlightText`. Pixels: the glyph pixels differ from the fill | Platform | Met |
| Disabled, forced colors | `GrayText` values | Platform | Met |
| Error, forced colors | The error text carries the state | Platform | Stays: the system palette has no error color |

### Behavior and keyboard (issue 509)

The board is `project/html-pickers-behavior.dc.html` on the canvas
[Surface Design](https://claude.ai/artifact/9KWLe6EAppxzNHexgVgeTZ). The owner
confirmed it on 2026-12-21.

The [shared rules](../md3-ux-contract.md#behavior-and-keyboard-issue-509)
apply. The dial and scroll mode are large and get a sub-issue of their own. The
form value stays the native input's `HH:MM`, with `input` while a pointer drags
and one `change` for each commit.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Dial face | A 256 px circle, 224 when dense, with a hand, a 48 px handle and a center dot. It shows hours or minutes: the field that last had focus says which. The numbers and the hand are one SVG with positions in percent, so a dense face is smaller while the handle stays 48 px. A part of a number under the handle has the `on-primary` color | `TimePickerTokens`; canvas `time_dial` | Met |
| Dial role | The face is one `slider` for the unit shown, named "Hour" or "Minute", with `aria-valuemin`, `aria-valuemax`, `aria-valuenow` and `aria-valuetext` "Hour 7 of 12", "Hour 23" or "Minute 24 of 60". The numbers on the face are `aria-hidden`. With no value `aria-valuetext` is "No time" and there is no hand. A disabled face has `aria-disabled` and no Tab stop, also in a disabled `fieldset`; its numbers have `on-surface` 38 %, its hand and handle 12 %. The hour and minute fields stay the other way to set the value | [APG slider](https://www.w3.org/WAI/ARIA/apg/patterns/slider/), [`aria-valuetext`](https://www.w3.org/TR/wai-aria-1.2/#aria-valuetext); texts from [Material 3](https://m3.material.io/components/time-pickers/accessibility) | Met |
| 12 hour values | 12, 1 to 11 on one ring; AM and PM as today | Compose `TimePicker`; canvas | Met |
| 24 hour values | Outer ring 00, 1 to 11; inner ring 12 to 23; no AM and PM | [Material 3 time picker guidelines](https://m3.material.io/components/time-pickers/guidelines); canvas | Met |
| Minutes | Labels each 5; a pointer picks any minute | Canvas `time_dial` | Met |
| Pointer | Press, drag and release pick: `input` for each new value, one `change` at the release. A press within 24 px of the center or outside the circle does nothing; a drag may leave the circle. A gesture that the browser cancels puts the old value back, or what the application wrote since, with an `input` event if the form value changes. A release writes what the user picked, also over a write of the application during the press. Releasing an hour shows minutes. Keys do not switch | Compose `autoSwitchToMinute`, off for keyboard and assistive use | Met |
| Dial keys | One Tab stop. Right and Down add one (clockwise), Left and Up subtract, and they wrap. Home gives 12 in the 12 hour form and 0 in the 24 hour form; End gives 11 and 23; for minutes 0 and 59. PageUp adds and PageDown subtracts 5 minutes; for hours they do nothing. A key shows the focus ring, also after a press. Tab comes from the minute field, so by keyboard the face shows minutes; the hour field is the way to the hour. With no value, Right and Down give the first value and Left and Up the last | [Material 3](https://m3.material.io/components/time-pickers/accessibility) and canvas for the clockwise arrows, which APG slider allows to reverse; APG slider for the rest | Met |
| Field keys | Home and End set the lowest and highest. ArrowLeft and ArrowRight go hour, minute, AM and PM. ArrowUp in the hour or minute field adds one, while on the dial it subtracts one: on purpose, the field is a number and the dial runs clockwise. Up and Down change AM and PM there | Contract, pillar 4 | Met |
| Scroll mode | An hour and a minute column, and a period column in 12 hour form, with the column rules of the [scroll field](inputs-extended.md#scroll-field-surface-scroll-field): the value in the middle row, wheel, touch, mouse drag or a press on a row, and one `change`. The columns are a pointer aid, hidden from assistive technology, and no Tab stop. The fields above stay for typing and keys | Canvas `time_scroll`; [Material 3](https://m3.material.io/components/time-pickers/accessibility): text input beside the scroll selector | Met |
| Column rows | Three rows of 56 px, 40 at least when dense. Hours are 1 to 12, or 00, 1 to 23; minutes 00 to 59. The columns do not loop. With no value no hour and no minute is selected; the period column shows AM, as the buttons do. A minute that is picked first waits for the hour, and goes when the focus leaves the picker or the form is sent. A new value of one column, or the 00 that the first hour gives, does not stop a scroll of another one | Board; what stands after the loop is a Surface rule | Met |
| Native input | With the script it stays in the form and is hidden to the eye only: not `display: none`, not `hidden`. It has `tabindex="-1"` and `aria-hidden="true"`, so there is no second Tab stop or screen reader field. On `invalid` the script calls `preventDefault()`, focuses the hour field if this is the first invalid control of the form, sets `aria-invalid` there and shows `validationMessage` in the picker's error text, until the value is valid or the form is reset. A `checkValidity()` call of the form or the input moves no focus and shows nothing, as in the browser | Owner, 2026-12-20; measured below | Met |
| No value | The fields show `--` and have no `aria-valuenow`; the form value is empty. The first hour sets the minute to 00. A minute typed first waits for the hour, and goes when the focus leaves the picker. ArrowUp gives the lowest value of an empty field, ArrowDown the highest. An hour that the user empties and leaves clears the time, so an optional time can be taken back. An emptied minute gets its value back, and so does a field with a text that has no digit. Enter in a picker with a minute only takes the minute away, as the form sends no time | Board, "Required time without a value"; the rest is a Surface rule | Met |
| Commit | One `change`, only when the form value differs from the last commit. Digits reach the form value at once, also full-width ones. A click selects the field, so the next digits replace it. Passing through a time with seconds keeps them | Surface rule | Met |
| The application | The fields follow a write to `value`, `valueAsNumber`, `valueAsDate`, `stepUp` or `stepDown`, a new `value` attribute and a form reset, and no event fires. `disabled` and `required` of the native input are copied to the fields. A write between two digits of the user keeps the digits, and the next commit writes them; the other field follows. A framework that defines `value` on the input after the element is defined replaces the wrapper: an event updates the fields then. A press on the label, or `focus()` on the native input, goes to the hour field | Surface rule | Met |
| Disabled look | With the script: fields, colon, labels, AM and PM `on-surface` 38 %, the chosen period filled with `on-surface` 12 %; `GrayText` in forced colors. Also when the application disables the native input | Contract, pillar 3 | Met |
| Period keys | AM and PM are one Tab stop. ArrowRight in the minute field goes to the chosen one, ArrowLeft goes back | [Shared rule](../md3-ux-contract.md#behavior-and-keyboard-issue-509) | Met |
| Without the script | The native input only. The style sheet hides it, and shows the fields, only when the script has set `aria-hidden` on it | [Shared rule](../md3-ux-contract.md#parts-that-need-the-script) | Met |
| Right-to-left | Dial, columns and fields stay left to right, and the dial runs clockwise; AM and PM sit left | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Forced colors | Face edge `CanvasText`; hand and handle `Highlight`; the number under the handle `HighlightText`. The value of a column is `Highlight`; when off, a `GrayText` outline | Platform | Met |

Measured with an empty `required` time input in a form, on a click and on Enter:
every form of hiding blocks the submit, and with the `invalid` handler the hour
field gets the focus, also with `display: none`. So the handler does the work.
The clipped form is still the choice: if the handler does not run, Chrome can
focus the input, while with `display: none` a click leaves the focus on the
button and nothing shows.

The dial has changed role, from `listbox` with `option` buttons to `slider`. Class
names and `data-sm-dial-value` stay. There is no modal time picker, so the
contract's Enter to confirm and Escape to cancel do not apply here.

## CSS & CSP

- CSS files: `date-picker.css`, `time-picker.css` (included in `surface-material.css` inside `@layer surface-material`).
- Zero inline styles (the ends of the dial hand are attributes of the drawing), zero Shadow DOM, zero HTML string injection.
