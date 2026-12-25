# Material components for HTML pages

Status: HTML builders exist for all 40 Material 3 (M3 Expressive default) families. The per-track status of each family is in [`material-coverage.json`](material-coverage.json) (`tracks.html`). That track is `partial` for every family: structural tests are in the repo, and Chromium end-to-end runs are in the `weave` repo and are not pinned here. Safari, Firefox, a real screen reader and live system contrast did not run. Some evidence links point to the archive repository; see [Archive repository](verification.md#archive-repository).
Date: 2026-12-16

Surface has Material components that paint on a canvas. This document
designs the same components as normal HTML. It covers the shared design.
Shared interactive UX rules (M3 Expressive motion, Density `0..-3`,
`TargetMode::Auto`, state layers, roving `tabindex`, viewport collision flip,
typeahead, Escape isolation, and CSP safety) are defined in the
[MD3 UX Contract](md3-ux-contract.md).

Each component group has its own spec (40 MD3 families total):

- [MD3 UI & UX Contract (Canvas + HTML)](md3-ux-contract.md)
- [Light-DOM Web Components (`surface-elements.js`)](material-web/web-components.md)
- [Button](material-web/button.md)
- [Actions Extended (Icon Button, Segmented Button, Button Group, Split Button, FAB, Extended FAB, FAB Menu)](material-web/actions-extended.md)
- [Text field](material-web/text-field.md)
- [Inputs Extended (Slider, Scroll Field, Search)](material-web/inputs-extended.md)
- [Card](material-web/card.md)
- [Checkbox](material-web/checkbox.md)
- [Selection (Switch, Radio, Select)](material-web/selection.md)
- [Dialog](material-web/dialog.md)
- [Menu](material-web/menu.md)
- [Containment Extended (Bottom Sheet, Side Sheet, Carousel, Divider, List, Tooltip)](material-web/containment-extended.md)
- [Tabs](material-web/tabs.md)
- [Table](material-web/table.md)
- [Navigation (Top App Bar, Rail, Drawer, App Scaffold)](material-web/navigation.md)
- [Navigation Extended (Navigation Bar, Toolbar)](material-web/navigation-extended.md)
- [Feedback (Chip, Badge, Snackbar, Banner)](material-web/feedback.md)
- [Progress & Loading Indicators](material-web/progress.md)
- [Pickers (Date Picker, Date Range Picker, Docked Date Picker, Time Picker)](material-web/pickers.md)
- [Acceptance page for the first batch](material-web/acceptance-page.md)
- [Stitch visual boards (Material Web Kit)](stitch-md3/material-web-kit.md)

Facts about Surface come from `main` at `d8323cf8`. Facts about Weave come
from its `feat/forms` branch at `194670d`.

## Planned

Not among the 40 families and not implemented: batch A of the
[component expansion](component-expansion.md).

- [Skeleton](material-web/skeleton.md)
- [Empty state](material-web/empty-state.md)
- [Avatar](material-web/avatar.md)
- [Tag](material-web/tag.md)
- [Breadcrumbs](material-web/breadcrumbs.md)
- [Pagination](material-web/pagination.md)
- [Description list](material-web/description-list.md)

## Summary

| Question | Proposal |
| --- | --- |
| Where does the code live? | A new crate, `surface-material-html` |
| How are Material values shared? | A new plain-data crate, `surface-material-tokens` |
| What does a component return? | A tree of nodes, not an HTML string |
| How is it styled? | Static CSS files in one cascade layer, themed by custom properties |
| Does it need JavaScript? | No. Links, submit buttons and fields are native elements |
| How does Weave use it? | Through `weave-surface`, a crate in the Weave repository |

## Goals

- The same Material look and the same names as the canvas components.
- Pages that work from server HTML alone, with JavaScript off.
- Use without Weave. A Rust program can write a page with Surface only.
- Use with Weave, with no Weave dependency in Surface.
- One source for each Material number and color.

## Non-goals

- Sharing component code with the canvas components. They share values,
  names and rules.
- Pixel equality with the canvas. Browsers shape text with other fonts.
- A CSS parser in Surface. The rule in
  [decision 0001](decisions/0001-positioning.md) stays. This crate only
  writes CSS.
- A framework. State, routing and reactivity belong to the caller.
- Custom elements, dialogs and menus in the first batch.

Decision 0001, D-B, limits new features in the web host until D1 reports.
This work does not touch the web host or the canvas, so D-B does not cover
it. See [decisions](#decisions).

## Crates

```text
material-colors
      |
surface-material-tokens        plain numbers and colors
      |              |
surface-material     surface-material-html      nodes, HTML writer, CSS
(canvas)                   |
                     weave-surface              in the Weave repository
                           |
                         weave-view
```

`surface-material-html` depends on `surface-material-tokens` and nothing
else in this repository. Both crates must build for native targets and for
`wasm32-unknown-unknown`.

### What can be shared

The token modules of `surface-material` do not use `surface-app`. They do
use types from `surface`, which brings in Taffy and serde.

| Module | Types it uses | Can be shared as |
| --- | --- | --- |
| `tokens.rs` | `surface::Color` | RGBA bytes for each role |
| `typography.rs` | `TextStyle`, `FontFamily` | Size, line height, spacing, weight |
| `shape.rs` | `Corners` | Corner radius numbers |
| `elevation.rs` | `BoxShadow`, `Color` | Offset, blur, spread and alpha |
| `motion.rs` | `Transition`, `Easing`, `Node` | Durations, curves and spring numbers |
| `button.rs`, `card.rs`, text field files | `surface_app::View` | Only the private constants and color choices |
| `material_symbols/data.rs` | None for the path text | SVG path text for each symbol |

### Options

| Option | Good | Bad |
| --- | --- | --- |
| A. New token crate with plain data | No canvas code in a server build. One source. | One more crate. Some values exist twice until the canvas side reads them. |
| B. HTML crate depends on `surface-material` | No split | A server build compiles the canvas components, `surface-app` and Taffy. |
| C. Copy the values | Fast | The two sets will drift. |

Recommendation: A.

### Cost, and how the public API stays intact

`ColorScheme` is a public struct with public `surface::Color` fields and
its own methods. `typography::BODY_LARGE` and its siblings are public
`TextStyle` constants. `MaterialSymbol` has methods that return
`VectorIcon`. Rust does not allow such methods on a type from another
crate. So these types stay where they are.

Do the split in two steps:

1. Add the token crate. `surface-material` gets it as a dev-dependency.
   A test compares every shared value on both sides. No canvas code
   changes, apart from making private constants visible to that test.
2. Later, let `surface-material` read its values from the token crate and
   convert them. Public names and types do not change. This step is
   optional and can go one family at a time.

The symbol table moves as raw path text. The `MaterialSymbol` enum stays in
`surface-material`. The type of the same name in the token crate is another one
([decision 0009](decisions/0009-icons-as-constants.md)). The import script and `docs/provenance.json` then need
a new output path, so this is a change of its own.

## The node type

A component returns a tree. The caller decides how to write it.

```rust
/// The program that receives the tree.
pub trait Host {
    /// Content from the caller, for example the body of a card.
    type Slot;
    /// What runs on an event.
    type Handler;
    // Two more methods have a default. See "Live options".
}

pub enum Node<H: Host> {
    Element(Element<H>),
    Text(Cow<'static, str>),
    Slot(H::Slot),
}

pub struct Element<H: Host> {
    pub tag: &'static str,
    pub attributes: Vec<(Cow<'static, str>, Value)>,
    pub events: Vec<(Event, H::Handler)>,
    pub children: Vec<Node<H>>,
}

#[non_exhaustive]
pub enum Value {
    Text(Cow<'static, str>),
    Flag(bool),
}

#[non_exhaustive]
pub enum Event { Click, Input, Change }
```

This is a sketch. The issue for the crate fixes the final names.

- A tree is `Send` when the slot and handler types are `Send`. Weave needs
  this on the server.
- `Value` can grow. An attribute that follows a signal does not need that:
  see [live options](#live-options-issue-576).
- Text inside the tree is never escaped.

| Host | `Slot` | `Handler` |
| --- | --- | --- |
| `Plain`, in `surface-material-html` | `Vec<Node<Plain>>` | `Infallible`, which has no value |
| `WeaveHost`, in `weave-surface` | `weave_view::View` | A boxed closure that takes a Weave event |

With `Plain`, a caller cannot build a button whose only action is a
handler. That button would do nothing.

### Alternatives

| Option | Why not |
| --- | --- |
| Return an HTML string | Weave cannot attach events or place a `View` inside it. Escaping happens in two places. |
| Return `weave_view::View` | Surface would depend on Weave. |
| Write into a trait (`open`, `attribute`, `close`) | Saves memory, but tests and custom elements want a tree. The tree can feed such a trait later. |
| A node without type parameters, slots as numbered holes | The caller must match holes to content by hand. Mistakes show up at run time. |

## Events and state

- The browser owns hover, focus and press. CSS reads them.
- The browser owns the text in a field. The server gives the first value.
- The caller owns everything else: selected, error, disabled, checked.
- A component is a function of its options. It stores nothing.

A button gets one action:

| Action | HTML | Works without JavaScript |
| --- | --- | --- |
| `Submit { name, value }` | `<button type="submit">` | Yes |
| `Link(Href)` | `<a href>` | Yes |
| `Command(handler)` | `<button type="button">` | No |
| `Script` | `<button type="button">` | No |

Use `Script` when the page itself gives the button its action: a `data-sm-*`
attribute that opens or closes a part, or a script of your own. It needs no
handler, so the `Plain` host can write it. It sends no form.

A toggle can also be a submit button. The server changes the state and
sends the page again.

## Live options (issue 576)

A reactive host, such as Weave, can bind a signal to an option of a component.
The host then changes the element in place. The element, its focus and its
scroll position stay. The reasons for this design are in
[decision 0006](decisions/0006-live-bindings-in-html-components.md).

`Live<T>` is a function that gives the current value:

```rust
let busy = Live::new(move || is_busy());
let save = ButtonOptions::new("save", "Save", action).live_disabled(busy);
```

| Component | Live options |
| --- | --- |
| Button, baseline button | `live_disabled` |
| Text field | `live_disabled`, `live_value`, `live_error`, `live_supporting_text` |
| Checkbox, switch, radio | `live_checked`, `live_disabled` |
| Select | `live_disabled`, `live_error` |
| Chip | `live_selected`, `live_disabled` |
| Dialog, navigation drawer, bottom sheet, side sheet | `live_open` |
| Progress indicator | `live_value` |

A live option wins over the fixed option of the same name. `live_error` and
`live_supporting_text` take a `Live<Option<String>>`. `None` shows no text. A
later progress value outside `0.0..=1.0` is clamped, and one that is not finite
counts as 0. Radio groups and the other components have no live options yet.

### What a host does

`Host` has two methods for this. Both have a default, so an old host needs no
change:

| Method | Gets | Default |
| --- | --- | --- |
| `bind_element` | An element with its first values, and a list of `ElementBinding` | The element as it is |
| `bind_text` | A `Live<String>` | The first text |

A reactive host returns its own `Slot` from them. For each binding it reads the
value again when a signal changes, and writes this:

| `ElementBinding` | Write |
| --- | --- |
| `Attribute` | The text, or no attribute for `None` |
| `Flag` | `aria-*` and `data-*` get `true` or `false`. Others are present or absent |
| `Class` | Add or remove this one class. Keep the others: the script adds classes too |
| `Value` | The property `value`, not the attribute. For a `<textarea>` too |
| `Checked` | The property `checked`, not the attribute |

- The text of a binding is raw. The host escapes it when it writes HTML, and a
  DOM call needs no escaping.
- Never write the `Value` of a password field to HTML. The element does not
  hold it either.
- With `Plain`, the tree holds only fixed values. `render_node` and
  `validate_tree` need nothing new.

### Parts that can appear later

A part that a live option can show later is in the HTML from the start, with
`hidden`. Only a component with live options writes such a part. HTML without
live options does not change.

- **Support line.** A live error, a live supporting text, an error that a live
  `disabled` can hide, or an `over_limit_error` with a live value.
  `aria-describedby` names the line at all times. In a text field without a
  counter and in a select, the row around the line is `hidden` too, so that it
  takes no space.
- **Icons of a filter chip.** With `live_selected`, the check icon and the icon
  of the chip are both there, and one of them is `hidden`.

### Rules for the caller

- A field with an `over_limit_error` and a live error needs `live_value` too.
  Without it, the message comes from the first value, not from the typed one.
- The `value_text` of a progress indicator does not follow `live_value`. Leave it
  out, or a screen reader hears an old text.

### Changes of a host (issue 577)

`surface-elements.js` brings a control to the same state that a user action
gives. The reasons are in
[decision 0007](decisions/0007-host-changes-in-surface-elements.md).

**General rules, decided by the owner on 2026-12-24:**

- The last change wins, whoever made it. The host hears the user through
  `close`, `input` and `change`, and updates its signal. A host that ignores
  `close` must go to `false` and back to open the dialog again.
- A host change never fires `input` or `change`.
- The rules hold for each script that changes the element, also without the live
  options.
- HTML that never changes works as before.
- A dialog or modal sheet whose `open` is written after the start becomes modal.
  It gets the look that a trigger gives: scrim, focus inside, Escape and a page
  that does not scroll. An explicit `show()` stays in place, as before.

The board is
`project/html-app-opens-dialog.dc.html` on the canvas
[Surface Design](https://claude.ai/artifact/9KWLe6EAppxzNHexgVgeTZ). The owner
confirmed it on 2026-12-24.

| Component | Change of the host | What follows |
| --- | --- | --- |
| Dialog, modal sheet | Opens | It becomes modal. The focus goes in, and later back to the control that had it |
| Dialog, modal sheet, modal drawer | Closes | The modal layer closes with one `close` event, and the focus returns |
| Two dialogs, sheets or modal drawers | Opens a second one | They stack. The one written last is on top, also in the same task. Escape closes only the top one |
| Two dialogs, sheets or modal drawers | Closes the lower one first | When the upper one closes, the focus goes to the control that opened the lower one |
| A dialog inside another one | Opens or closes the outer one | The inner one goes above it. It waits while the outer one is closed, and closes with it |
| Dialog, modal sheet, modal drawer | Opens in a hidden place, such as a closed panel, tab or `<details>` | It waits, and the page stays free. It becomes modal when its place is shown |
| Dialog, modal sheet, modal drawer | Hides the place around an open one | It closes with one `close` event, and the page is free |
| Standard drawer | Opens or closes | `aria-expanded` of the toggles. On close, the focus returns if it was inside |
| Standard sheet | Closes | One `close` event. The focus returns if it was inside |
| Menu, split button, FAB menu | Shows or hides the list | The class, `aria-expanded` and the position. The focus does not move into the menu. It returns to the trigger if it was in a list that is hidden |
| Text field | `value` or `disabled` | The label, the counter, its color and the height of a `Grow` field |
| Tabs | `aria-selected` on a tab | The class, the Tab stop and the panel. The focus moves only out of a panel that is hidden, to the new tab. Only the new tab needs a write |
| Table | `checked` of a row | The row and "select all" |
| Table | `aria-selected` on a row | The checkbox of the row, so also what a form sends. If both change in one task and disagree, the checkbox wins |
| Checkbox | `data-sm-indeterminate` | The mixed state |
| Snackbar | Shows it again, or hides it, with `hidden` | The time starts again, also when both happen in one task, or stops. No `close` event |

A drawer or sheet returns the focus to the control that opened it, or to the one
that had the focus when the host opened it. If the host opened a standard drawer or
sheet and the user closes it, a focus outside stays where it is.

**Limits that stay:**

- A host that writes only `aria-invalid` or `disabled` on a text field, without
  the class, gets no new color. The live options write both.
- `form.reset()` does not update the counter of a text field, as before.
- The modal date picker does not follow a written `open`. It has no live option.
- To see `value`, `checked`, `show()` and `close()`, the script puts an object
  between that one element and its prototype: the input of a field with a counter,
  the checkbox of a table row, the dialog. A write through the prototype of the
  browser, such as `HTMLDialogElement.prototype.show.call(dialog)`, is not seen.
- A framework may put its own `value` or `checked` on a control after the script
  started, as React does when it takes over the HTML of the server. The script
  watches that one once the attribute is written or the user comes to the
  control. React writes the attribute of a text field at that moment, but not that
  of a checkbox that is not checked. So the row of a table does not follow a
  `checked` that React writes before the user came to it. Write `aria-selected` on
  the row too.
- A trigger of a dialog or modal sheet, or `showModal()`, still opens at once in a
  hidden place, as before. A modal drawer waits there with a trigger too.

## Limits in Weave today

These were checked in the Weave code.

| Limit | Effect on Surface |
| --- | --- |
| An island empties its element and builds it again at start | Text typed before that is lost. Keep forms outside islands until v0.4. |
| A signal cannot remove an attribute | Done in Weave for a signal of type `bool`. A signal of text still cannot remove its attribute. |
| There are no reactive conditions | An error line cannot appear in an island. |
| `Event::target_value` reads only `<input>` | A `<textarea>` gives no value. |
| Islands create elements without the SVG namespace | An inline icon does not draw inside an island. Server HTML is fine. |
| The HTML writer does not add a newline after `<textarea>` | A value that starts with a line break loses it. |

`weave:console` confirmed the last three on 2026-12-12. It proposes one small
change in Weave for them and for attributes that follow a signal, before
stage 5. The user has not approved that change yet.

## Escaping and safety

| Risk | Who handles it |
| --- | --- |
| `<`, `&` and quotes in text | The writer, once. Components pass raw text. |
| Double escaping | `weave-surface` passes raw text to Weave. It never uses Surface's writer. |
| `javascript:` in a link | The `Href` type, before the component sees it |
| `on...` attributes | Components do not write them. Extra attributes from the caller are limited to `data-*`. |
| Raw HTML | There is no way to insert it in the first batch. |
| A line break at the start of a `<textarea>` | The writer adds one newline after the tag, as the [HTML Standard](https://html.spec.whatwg.org/multipage/syntax.html) requires |

Escaping does not stop a bad URL, and Weave does not check `href` values
in views. So link options take an `Href`, not a string:

- `Href::new(text)` accepts relative URLs and the schemes `http`, `https`,
  `mailto` and `tel`. It returns `None` for anything else.
- It removes tabs, line breaks and leading control characters before it
  reads the scheme, because browsers do so too.
- It does not decide if another site is safe. The caller does.

Components write no inline script, no `<style>` and no `style` attribute.
They work under Weave's policy and under a stricter one that also blocks
style attributes. Weave's policy is off until the app turns it on.

## CSS

### Files

| File | Content |
| --- | --- |
| `tokens.css` | System color (`light-dark()`), typography, shape, elevation, M3 Expressive/Standard motion (`--sm-motion-spatial-*`, `--sm-motion-effects-*`), and density scale (`--sm-density-step`, `[data-sm-density="0\|-1\|-2\|-3"]`) |
| `base.css` | Strict `:focus-visible` 3px ring, `@media (hover: hover)` state-layer guard, `@media (pointer: coarse)` 48px touch expansion vs `@media (pointer: fine)` compact hit box, custom element host layout, visually-hidden, `@media (prefers-reduced-motion: reduce)` zero-overshoot fallback |
| Core families (implemented) | `button.css`, `text-field.css`, `card.css`, `checkbox.css`, `selection.css`, `dialog.css`, `menu.css`, `tabs.css`, `table.css`, `navigation.css`, `feedback.css` |
| Extended families (Phase 3C) | `icon-button.css`, `segmented-button.css`, `button-group.css`, `split-button.css`, `fab.css`, `slider.css`, `scroll-field.css`, `search.css`, `sheet.css`, `carousel.css`, `divider.css`, `list.css`, `tooltip.css`, `nav-bar.css`, `toolbar.css`, `progress.css`, `date-picker.css`, `time-picker.css` |
| `surface-material.css` | All of the above, in order, inside `@layer surface-material` |

A component file needs `tokens.css` and `base.css`. It needs no other
component file. The crate holds each file as a string constant and lists
them in a table with name and content.

`cargo xtask` gets a command that writes `tokens.css` and the size tables
from the token crate. The files are committed. CI runs the command again
and fails if the result differs.

### Names

| Thing | Form | Example |
| --- | --- | --- |
| Class | `sm-` prefix, then block, part and variant | `sm-button`, `sm-button__icon`, `sm-button--filled` |
| System value | Google's token name | `--md-sys-color-primary` |
| Component value | `--sm-` prefix | `--sm-button-height` |
| Cascade layer | One name | `@layer surface-material` |

Google's own web library uses the `--md-sys-*` names. A page can then use
one theme for both. The cost is that two libraries on a page share values.
That is usually wanted.

Class names, `--md-sys-*` names and documented `--sm-*` names are public.
A rename is a breaking change.

### The layer rule

CSS outside a layer beats CSS inside one. So an app can override a
component without `!important`. It also means a general rule in the app,
such as `input { padding: 4px }`, changes Surface fields. The Weave todos
example has such a rule. An app should put its general styles in
a layer that comes first:

```css
@layer app-base, surface-material;
```

### Delivery

| Where | How |
| --- | --- |
| Without Weave | The program writes the constants to files or serves them |
| Weave before v0.5 | One linked file. `weave-surface` can offer a route that returns the constant, and the app adds it with `App::merge` |
| Weave from v0.5 | Only the files of the components on the page |

Weave has no way today for a dependency to supply static files. On
2026-12-12 `weave:console` confirmed that the route needs no change in
Weave, and gave these rules:

- The path is `/_surface/<name>.<hash>.css`, not below `/_weave/`.
- The route returns `text/css; charset=utf-8` and sets its own cache
  headers. Weave adds no `etag` to it.
- `weave-surface` exports the path or a `<link>` component. The app does
  not write the path by hand.
- The server code and the CSS text sit behind an `ssr` feature. The
  browser build does not contain them.

## Themes

`tokens.css` holds the default theme, made from the same seed as
`Theme::light()` and `Theme::dark()`: `#6750A4`.

The default scheme is the HCT tonal-spot scheme that
`material-color-utilities` generates from that seed. It is not the static
baseline table in Compose (`lightColorScheme()`: primary `#6750A4`, surface
`#FEF7FF`). The generated light values are primary `#65558F` and surface
`#FDF7FF`. The dark values are primary `#CFBDFE` and surface `#141218`.
Surface chose the generated scheme because the dynamic and seeded themes use
the same code, so a custom seed and the default agree on how roles derive.
`ColorScheme::light()` and `tokens.css` carry the same values, and a test
compares them. Issue #447.

- **Light and dark.** Each color uses `light-dark()`. `:root` sets
  `color-scheme: light dark`, so the page follows the system. A page or a
  section forces one with `color-scheme: light` or `dark`.
- **Own color.** A function in the HTML crate takes a seed and returns the
  CSS text for that theme. It uses the same HCT code as the canvas. The
  app serves it as a file or writes it in a `<style>` in the page head.
  Weave hashes a `<style>` that the server writes, so its policy allows it.
- **More contrast.** `prefers-contrast: more` selects the high-contrast
  scheme, the same as `from_seed_high_contrast`.
- **Forced colors.** Browsers replace colors and remove shadows in this
  mode. Each component spec names its system colors. Every container gets
  a visible edge. A Text button has no edge in our CSS, but Chrome draws its
  transparent border.
- **Reduced motion.** `prefers-reduced-motion: reduce` turns off all
  transitions. The canvas does the same.

Color values with alpha, such as disabled ink at 38%, use `color-mix()`.

### Browser support

Target: features that MDN lists as Baseline "widely available".

| Feature | MDN says | Use |
| --- | --- | --- |
| [`@layer`](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/At-rules/@layer) | March 2022 | Required |
| [`forced-colors`](https://developer.mozilla.org/en-US/docs/Web/CSS/@media/forced-colors) | September 2022 | Required |
| [`color-mix()`](https://developer.mozilla.org/en-US/docs/Web/CSS/color_value/color-mix) | May 2023 | Required |
| [`:has()`](https://developer.mozilla.org/en-US/docs/Web/CSS/:has) | December 2023 | Allowed, not needed yet |
| [`light-dark()`](https://developer.mozilla.org/en-US/docs/Web/CSS/color_value/light-dark) | May 2024 | Required |
| [`scale`](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/scale) | Chrome 104, Firefox 72, Safari 14.1 | Required. Without it a directional symbol does not mirror |
| [`unicode-bidi: plaintext`](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/unicode-bidi) | Chrome 48, Edge 79, Firefox 50, Safari 11 | Required. Without it a right-to-left badge shows "+999" |
| [`:dir()`](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Selectors/:dir) | Chrome 120, Firefox 49, Safari 16.4 | Required. Without it symbols, the slider track, the time picker, the switch handle, the snackbar dismiss hit area and the linear progress keep their left-to-right look in a right-to-left page |
| [`field-sizing`](https://developer.mozilla.org/en-US/docs/Web/CSS/field-sizing) | June 2026, new | Only as an extra |

The versions of `scale`, `unicode-bidi: plaintext` and `:dir()` are those of
[MDN browser-compat-data](https://github.com/mdn/browser-compat-data) 8.1.14.

A browser from before May 2024 loses the theme colors. Some edges and fills
are then missing. Forms and links still work.

## Units, motion, density and direction

- Font sizes and line heights use `rem`: 16 dp is 1 rem. The browser's
  text size setting then works. This replaces `text_scale`.
- Padding, borders and corners use `px`: 1 dp is 1 px.
- Heights are minimum heights clamped by the two-tier MD3 density scale
  (`data-sm-density="0|-1|-2|-3"` on any ancestor or individual component,
  `-4px` per step; see [MD3 UX Contract](md3-ux-contract.md#pillar-2-two-tier-md3-density-scale--targetmodeauto)).
  Text can still wrap and grow the component.
- Layout uses logical properties, so `dir="rtl"` on the page mirrors it.
  This replaces the `direction` option.
- Motion defaults to **M3 Expressive** (`--sm-motion-spatial-*` and
  `--sm-motion-effects-*`, generated from `surface-material-tokens::MotionScheme`),
  with opt-in `data-sm-motion="standard"`. Press and selection corner shape
  morphing runs in CSS; `@media (prefers-reduced-motion: reduce)` removes
  overshoot and geometric displacement.
- There is no JS radial ripple. The pressed state layer (`10%`) and Expressive
  corner morph provide press feedback without inline styles.

## Fonts and icons

- `--md-ref-typeface-plain` and `--md-ref-typeface-brand` hold the font
  lists. The default is `system-ui, sans-serif`. The brand font covers
  Display, Headline and Title Large, as in `TypeFamilies`.
- Surface ships no font for HTML pages. The canvas fonts are 3.6 MB per
  weight, even as subsets. System fonts cover Chinese text.
- The app can set another font. A font from another host needs a source in
  Weave's policy.
- Icons are inline `<svg>` with `fill="currentColor"`,
  `aria-hidden="true"` and `focusable="false"`. They use the path text of
  the 109 built-in symbols, or a path from the caller. A symbol is a constant
  that carries its paths, so a browser file holds only the icons that the
  application and its components name
  ([decision 0009](decisions/0009-icons-as-constants.md)).
- The Material Symbols font is not used. It is large, and its icon names
  show as text until it loads.

## Accessibility

- Native elements come first. ARIA adds only what HTML lacks.
- Every control has a name. Options with a blank name or ID return `None`,
  as the canvas builders do.
- The focus ring is 3 px in Secondary with a 2 px gap. It shows **only** for
  `:focus-visible` (keyboard navigation, never sticky after pointer clicks)
  and is never removed.
- Hit targets follow `TargetMode::Auto` ([MD3 UX Contract](md3-ux-contract.md)):
  `@media (pointer: coarse)` expands compact controls to a 48×48 px accessible
  touch target via transparent hit areas; `@media (pointer: fine)` matches the
  compact visual height (`>= 28px`, above the
  [WCAG 2.2 minimum](https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html)
  of 24 px) to prevent mis-hits in dense desktop bars and tables.
- Composite widgets implement WAI-ARIA APG roving `tabindex`, 500 ms menu
  typeahead, modal focus trapping, Escape layer isolation, and focus restoration.
- Text needs a contrast of 4.5:1. Focus rings and state marks need
  [3:1](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html).
  Tests compute both from the default theme in light and dark.
- Pages must work at 320 px width and 200% text.

## Shared with the canvas, and different

| Topic | Shared | Different in HTML |
| --- | --- | --- |
| Colors, type, shape, elevation | Same numbers from one crate | None |
| Option names | Same where the meaning is the same | `direction`, `text_scale`, `max_width` and `interaction` are gone |
| Sizes | Same minimum sizes | Width comes from the page layout |
| States | Same colors and opacities | CSS finds the state |
| Motion | Same durations and easing | No springs, no ripple |
| Text | Same size and weight | System fonts, so widths differ |
| Forms | Same error and disabled rules | `name`, `value`, `required` and native submit exist |
| Long field labels | Full text stays available | Not moved above the field automatically |

## Tests

| What | How |
| --- | --- |
| Shared values | `surface-material` compares its values with the token crate |
| Generated CSS | CI writes the files again and compares |
| HTML output | Each option set has an expected HTML string in the test |
| HTML rules | A test helper walks the tree. It rejects duplicate IDs, a `for` or `aria-describedby` without a target, and a control inside a button or link |
| Escaping | Text with `<`, `&`, quotes and a leading line break, in every text option |
| Bad URLs | A list of `javascript:` forms with case changes, tabs and control characters |
| Look | Chrome reads computed sizes, colors, corners and shadows and compares them with the tokens. Screenshots are for review, not a pixel gate |
| Canvas parity | The same states in the Gallery and on the HTML page. Compare container size and sampled colors. Skip text pixels |
| No JavaScript | Chrome with scripts turned off fills in the form and submits it |
| Accessibility | Read Chrome's accessibility tree: role, name, description and state |
| Display modes | Dark, more contrast, forced colors, reduced motion, right to left, 320 px, 200% text |

Emulated settings in Chrome do not prove a real system setting or the
speech of a screen reader. Report those as "did not run" until someone
runs them. Safari and Firefox need their own run before a 1.0.

## Custom elements (`surface-elements.js`)

`assets/js/surface-elements.js` ships strict CSP-safe, zero-dependency Light-DOM Custom Elements that progressively enhance the server-rendered semantic HTML without Shadow DOM (see [Web Components](material-web/web-components.md) for the complete registry):

- **Implemented core elements (10):** `<surface-button>`, `<surface-text-field>`, `<surface-card>`, `<surface-checkbox>`, `<surface-dialog>`, `<surface-menu>`, `<surface-tabs>`, `<surface-table>`, `<surface-drawer>`, `<surface-snackbar>`
- **Extended 40-family elements (15, Phase 3C):** `<surface-icon-button>`, `<surface-segmented-button>`, `<surface-button-group>`, `<surface-split-button>`, `<surface-fab-menu>`, `<surface-slider>`, `<surface-scroll-field>`, `<surface-search>`, `<surface-sheet>`, `<surface-carousel>`, `<surface-list>`, `<surface-tooltip>`, `<surface-toolbar>`, `<surface-date-picker>`, `<surface-time-picker>`
- **Pure native/CSS wrappers (no JS class needed):** `<surface-switch>`, `<surface-radio>`, `<surface-select>`, plus pure semantic builders (`divider`, `badge`, `banner`, `fab`, `extended_fab`, `top_app_bar`, `nav_bar`, `nav_rail`, `app_scaffold`, `progress_indicator`, `loading_indicator`)

Each custom element wraps the native semantic markup:

```html
<surface-button class="sm-button-host">
  <button class="sm-button sm-button--filled sm-button--small sm-button--round" type="submit">
    <span class="sm-button__label">Save</span>
  </button>
</surface-button>
```

The native control stays in the Light DOM. Forms, labels, and `@layer surface-material` CSS keep working with JavaScript off. When `surface-elements.js` loads, it upgrades interactive behaviors (roving `tabindex`, 500 ms menu typeahead, viewport boundary flip via `data-sm-placement`, modal focus trap, Escape layer isolation, and trigger focus restoration) with zero `eval`, zero `innerHTML`, and zero inline `style` writes.

A shadow root is not used. It would cut controls off from the page's CSS layer and native form participation.

## Versions

- Both crates use the workspace version. They are not part of
  `consumer_contract.rs`.
- The Rust options can gain fields, so they are `#[non_exhaustive]` and
  built with `new`. This differs from the canvas options.
- HTML structure inside a component can change in a minor version. Root
  classes, documented custom properties and form behavior cannot.
- CSS and HTML must come from the same version. The combined file starts
  with a comment that names it.
- `weave-surface` states which Surface version it supports.

## Stages

| Stage | Result | Status |
| --- | --- | --- |
| 0 | This design | Done on 2026-12-12 |
| 1 | `surface-material-tokens` (color, typography, shape, elevation, motion, 109 symbols, component metrics + canvas parity tests) | Implemented |
| 2 | `surface-material-html` core: `Host`/`Node`/`Element`, HTML renderer, `Href`, `IconSource`, `validate_tree`, `tokens.css`, `base.css`, `cargo xtask material-css` | Implemented |
| 3 | Batch 1: Button (Expressive & Baseline), Text field, Card | Implemented |
| 4 | Core 11-family HTML kit: Checkbox, Selection (`switch`, `radio`/`radio_group`, `select`), Dialog, Menu, Tabs, Table, Navigation (`top_app_bar`, `nav_rail`, `nav_drawer`, `app_scaffold`), Feedback (`chip`/`chip_group`, `badge`, `snackbar`, `banner`) + core Light-DOM Custom Elements (`surface-elements.js`) | Implemented |
| 4B | Full 40-family MD3 Expressive parity: Actions Extended, Inputs Extended, Containment Extended, Navigation Extended, Progress/Loading, Pickers + Density `0..-3`, Expressive motion tokens, `TargetMode::Auto`, and full UX Custom Elements | Builders and structural tests in the repo (`crates/surface-material-html/tests/extended_40_families.rs`); live browser evidence pending, see stage 6 |
| 5 | `weave-surface` (`html` + `desktop` features) and the [acceptance page](material-web/acceptance-page.md) | In Weave repository |
| 6 | Live browser checks (Chrome computed style, a11y tree, keyboard UX, typeahead, viewport flip, focus restoration, strict CSP, no-JS form submit, Safari/Firefox) | Pending browser verification |

### Issues to file after approval

No issue is open yet.

| Repository | Title | Stage |
| --- | --- | --- |
| surface | Add `surface-material-tokens` with parity tests | 1 |
| surface | Share the Material Symbols path text | 1 |
| surface | Add the node tree, HTML writer and `Href` | 2 |
| surface | Generate and check the Material CSS files | 2 |
| surface | HTML Button | 3 |
| surface | HTML Text field | 3 |
| surface | HTML Card | 3 |
| surface | Example page and Chrome checks for HTML components | 4 |
| surface | Specify the HTML Checkbox | 6 |
| weave | Add `weave-surface` with a CSS route | 5 |
| weave | Acceptance page with Surface components | 5 |
| weave | Keep a leading line break in `<textarea>` | 5 |
| weave | Create SVG elements in their namespace in islands | Before icons in islands |
| weave | Read the value of a `<textarea>` in an event | Before text fields in islands |

## Decisions

The owner accepted the recommended default for each question on 2026-12-12.
`weave:console` confirmed question 7 on the same day.

| # | Question | Decision |
| --- | --- | --- |
| 1 | Does D-B in decision 0001 block this work? | No. It covers the canvas web host. Decision 0004 should record that |
| 2 | Are `surface-material-tokens` and `surface-material-html` the right names? | Yes |
| 3 | Use Google's `--md-sys-*` names for system values? | Yes. Use `sm-` for our classes and `--sm-*` for component values |
| 4 | Set May 2024 browsers as the oldest with full styling? | Yes |
| 5 | Build both Baseline and Expressive buttons first? | Yes. The canvas has both, and they differ mostly in CSS |
| 6 | What happens to a field label that is too long? | Cut it with an ellipsis, and let the caller choose a label above the field |
| 7 | Who serves the CSS in a Weave app before v0.5? | A route in `weave-surface`. Confirmed by `weave:console` |

## Not confirmed

- Expressive disabled Outlined and Text buttons have a 10% fill in our
  code. This was not checked against Google's table for this document.
- Full support for `aria-errormessage` in screen readers was not checked.
  The text field uses `aria-describedby` instead.
- `outline` is expected to follow rounded corners in all target browsers.
  Stage 4 checks it.
- Compile time and size savings of the token crate were not measured.
- Nothing here was tried in a browser.
