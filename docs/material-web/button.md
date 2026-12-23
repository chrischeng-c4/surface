# HTML Button

Status: implemented. Read the [shared design](../material-web.md) first.

A button runs one action: it submits a form, follows a link or calls a
handler. The numbers come from
[`button.rs`](../../crates/surface-material/src/button.rs) and the
[button audit](../stitch-md3/buttons.md). Google's page is
[Button specifications](https://m3.material.io/components/buttons/specs).

## Variants

Like the canvas, there are two builders.

| | Expressive: `ButtonOptions` | Baseline: `BaselineButtonOptions` |
| --- | --- | --- |
| Appearance | Elevated, Filled (default), Tonal, Outlined, Text | The same five |
| Size | ExtraSmall, Small (default), Medium, Large, ExtraLarge | One |
| Shape | Round (default), Square | Round |
| Toggle | All except Text | No |
| Corners change on press | Yes | No |

### Expressive sizes

| Size | Min height | Side padding | Icon | Gap | Square corner | Pressed corner | Border | Type |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| ExtraSmall | 32 | 12 | 20 | 4 | 12 | 8 | 1 | Label Large |
| Small | 40 | 16 | 20 | 8 | 12 | 8 | 1 | Label Large |
| Medium | 56 | 24 | 24 | 8 | 16 | 12 | 1 | Title Medium |
| Large | 96 | 48 | 32 | 12 | 28 | 16 | 2 | Headline Small |
| ExtraLarge | 136 | 64 | 40 | 16 | 28 | 16 | 3 | Headline Large |

### Baseline size

Min height 40, icon 18, gap 8, Label Large, border 1.

Google's token for the Baseline icon (`BaselineButtonTokens.IconSize`) is 20.
Surface keeps 18, which Compose also draws (`ButtonDefaults.IconSize`).

| Content | Icon side padding | Label side padding |
| --- | ---: | ---: |
| Text button, with icon | 12 | 16 |
| Text button, no icon | - | 12 |
| Other, with icon | 16 | 24 |
| Other, no icon | - | 24 |

## Options

Both forms take `id`, `label`, `appearance`, `size`, `shape`, `disabled` and
`checked`. In HTML, `name`, `value` and `form` are part of
`ButtonAction::Submit`, all optional, and `form` is the ID of a form that the
button is outside of. The canvas takes the message as an argument of the
builder. A browser has three kinds of button, so HTML has `action`.

- `accessible_name`: Must contain the visible label.
- `icon`: Canvas takes a `VectorIcon`. HTML takes SVG path text, which keeps real curves.
- `action`: `Submit` sends a form and `Link` goes to a page; both work without
  JavaScript. `Command` calls a handler of the host. `Script` writes
  `type="button"` and no handler, for a `data-sm-*` attribute or a script of the
  page. `Command` and `Script` do nothing without JavaScript.
- `density`: On the canvas, set it on the theme with `Theme::with_density`.
- `direction`: HTML has no such option. Use `dir` on the page.
- `text_scale`: HTML has no such option. It uses `rem` units.
- `max_width`: HTML has no such option. The page layout sets the width.

The builder returns `None` for:

- a blank ID or label, or an ID with a space;
- a Text button with `checked`;
- a `Link` with `checked`. A link has no pressed state.

## HTML

A submit button with a leading icon:

```html
<button id="save" type="submit" name="intent" value="save"
        class="sm-button sm-button--filled sm-button--small sm-button--round">
  <svg class="sm-button__icon" viewBox="0 -960 960 960" fill="currentColor"
       aria-hidden="true" focusable="false"><path d="..."/></svg>
  <span class="sm-button__label">Save</span>
</button>
```

| Case | Change |
| --- | --- |
| Link | `<a id href class>` with the same children |
| Command | `type="button"`, no `name` or `value`, and a click handler in the tree |
| Script | `type="button"`, no `name` or `value`, and no handler |
| Trailing icon | The `<svg>` comes after the label |
| Toggle | `aria-pressed="true"` or `"false"` |
| Other accessible name | `aria-label` |
| Disabled button | `disabled` |
| Disabled link | `<a role="link" aria-disabled="true">` without `href` |
| Baseline | `sm-button--baseline` in place of the size and shape classes |

Attributes always come in this order: `id`, `type`, `href`, `name`,
`value`, `form`, `class`, ARIA, `disabled`. Tests can then compare text.

A button always has a `type`. Without one, the browser submits the form.

The disabled link follows
[ARIA in HTML](https://www.w3.org/TR/html-aria/), which advises against
`aria-disabled="true"` on a link with `href`.

## Classes

| Class | Use |
| --- | --- |
| `sm-button` | Root |
| `sm-button--elevated`, `--filled`, `--tonal`, `--outlined`, `--text` | Appearance |
| `sm-button--extra-small`, `--small`, `--medium`, `--large`, `--extra-large` | Size |
| `sm-button--round`, `--square` | Shape at rest |
| `sm-button--baseline` | Baseline |
| `sm-button__icon`, `sm-button__label` | Parts |

## Colors

Names are Material color roles.

| Appearance | Container | Label and icon | Border |
| --- | --- | --- | --- |
| Elevated | Surface Container Low | Primary | - |
| Filled | Primary | On Primary | - |
| Tonal | Secondary Container | On Secondary Container | - |
| Outlined, Expressive | None | On Surface Variant | Outline Variant |
| Outlined, Baseline | None | Primary | Outline. Primary on focus |
| Text | None | Primary | - |

| Toggle | Off | On |
| --- | --- | --- |
| Elevated | Same as the command | Primary, On Primary |
| Filled | Surface Container, On Surface Variant | Primary, On Primary |
| Tonal | Same as the command | Secondary, On Secondary |
| Outlined | Same as the command | Inverse Surface, Inverse On Surface, no border |

Outlined, Expressive uses a light border. The label identifies the button,
so WCAG does not ask for 3:1 on that border.

## States

| State | Change |
| --- | --- |
| Hover | Label color over the container at 8%. Only where the device can hover |
| Focus | The same at 10%, plus the focus ring |
| Pressed | The same at 10%. Expressive uses the pressed corner |
| On | Toggle colors. Round becomes square, and square becomes round |
| Disabled, Expressive | Container On Surface at 10%. Label On Surface at 38%. No shadow |
| Disabled, Baseline | Container On Surface at 12%, none for Outlined and Text. Label 38%. Border On Surface at 12% |

Shadow: Elevated has level 1 and level 2 on hover. Filled and Tonal have
level 0 and level 1 on hover. Outlined and Text have none.

Changes take 200 ms with the Standard curve. This is Surface's choice, not
a Google mapping.

A button has no error state. Use a message or a field error.

**Forced colors.** Enabled buttons use `ButtonFace` and `ButtonText` with a
border. Text uses `Canvas` and `CanvasText` without one. An on toggle uses
`Highlight` and `HighlightText`. Disabled uses `Canvas` and `GrayText`.

## Material rules

See [right-to-left and forced colors](../md3-ux-contract.md#right-to-left-and-forced-colors-issue-508) for the target, the source names and the states.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Right-to-left | Order, icon side and corners mirror | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Caller icon | A [mirrored symbol](../md3-ux-contract.md#right-to-left-and-forced-colors-issue-508) mirrors, also when the caller passes it. A custom SVG is the app's job | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Checked, forced colors | Button: computed `forced-color-adjust: none`, `color: HighlightText`, `background-color: Highlight`, icons `color: HighlightText`; pixels: the glyph pixels differ from the fill | Platform | Met |
| Disabled, forced colors | `GrayText` label and edge | Platform | Met |
| Text button, forced colors | Chrome draws its transparent edge, so it has an edge too | Platform | Stays: the browser does this, and it makes the button easier to find |

## Behavior

| Input | Button | Link |
| --- | --- | --- |
| Tab | Reaches it once | Reaches it once |
| Enter | Activates | Follows the link |
| Space | Activates | Scrolls the page, as any link does |
| Disabled | Not in the Tab order | Not in the Tab order |

- All of this is native. The crate adds no key handling.
- The target is at least 48 × 48 px. An invisible part of the button
  extends a 32 or 40 px face. It takes no space in the layout, so leave at
  least 16 px between rows of ExtraSmall buttons and 8 px between rows of
  Small ones. The canvas reserves this space itself.
- A long label wraps and the button grows. It is never cut.
- The server receives `name` and `value` only from the button that
  submitted the form. A disabled button sends nothing.
- A `Command` or a `Script` does nothing without JavaScript. Use `Command` only
  in an island, and `Script` where a script of the page acts on the button.
- A toggle that submits works without JavaScript. The server saves the new
  state and returns the page.

The role, the name and `aria-pressed` follow the
[WAI button pattern](https://www.w3.org/WAI/ARIA/apg/patterns/button/).
Keep the name of a toggle the same when its state changes.

## Usage

- **One of four actions.** `Submit` is a native submit button. `Link` is a
  native link. `Command` calls a handler. `Script` leaves the button to a script
  of the page.
- **Command and Script need JavaScript.** They do nothing without it. Use
  `Command` only in an island.
- **Always typed.** A button always has a `type`. Without one, the browser
  submits the form.
- **Toggle.** `checked` writes `aria-pressed`. A toggle that submits works
  without JavaScript: the server saves the new state and returns the page.
- **The builder returns None** for a blank ID or label, an ID with a space, a
  Text button with `checked`, and a Link with `checked`.
- **Long labels wrap.** The button grows. It is never cut.
- **Spacing.** On a touch screen the HTML target is at least 48 by 48 px; with
  a mouse it can be smaller. Leave at least 16 px between rows of Extra small
  buttons and 8 px between rows of Small ones.
- **No error state.** Use a message or a field error.

## Accessibility

| Input | Button | Link |
| --- | --- | --- |
| Tab | Reaches it once | Reaches it once |
| Enter | Activates | Follows the link |
| Space | Activates | Scrolls the page, as any link does |
| Disabled | Not in the Tab order | Not in the Tab order |

- **Native keys.** The crate adds no key handling.
- **Name.** `accessible_name` must contain the visible label. Keep the name of
  a toggle the same when its state changes.
- **Focus.** Tab shows a 3 px ring with a 2 px gap. A mouse click shows no
  ring.
- **Disabled link.** `<a role="link" aria-disabled="true">` without `href`.
- **Forced colors.** All but Text show an edge. An on toggle stays visible.
- **Reduced motion.** The end state shows at once.
- **RTL and zoom.** With `dir="rtl"` a leading icon is on the right. At 320 px
  and 200% text a long label is complete and stays inside.

## Acceptance

1. Each appearance, size, shape and toggle state writes the expected HTML.
2. Every option set that must return `None` does.
3. Each size has the height, padding, icon, gap, corner and font in the
   tables, in Chrome, at normal text size.
4. Container, label and border colors equal the token values in light and
   dark, at rest, hover, focus, press, on and disabled.
5. With JavaScript off, a click, Enter and Space each submit the form once
   with the right `name` and `value`.
6. With JavaScript off, a link button opens its URL.
7. Tab shows a 3 px ring with a 2 px gap. A mouse click shows no ring.
8. A click 23 px above the center of an ExtraSmall button activates it.
9. The accessibility tree shows role, name, pressed and disabled.
10. Forced colors show an edge on all but Text, and a visible on state.
11. Reduced motion shows the end state at once.
12. With `dir="rtl"`, a leading icon is on the right.
13. At 320 px and 200% text, a long label is complete and stays inside.
14. A label of `<b>&"` shows as text.
