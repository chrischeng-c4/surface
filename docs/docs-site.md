# Docs site

Status: **built in part** (2026-12-19). Tracked in
[issue 474](https://github.com/chrischeng-c4/surface/issues/474). Not built:
demos of families other than Button, Cards, Checkbox, Dialogs, Icon buttons,
Lists, Menus, Progress indicators, Radio button, Select, Switch, Tabs and Text
fields. The owner approved the choices
below on 2026-12-19.

## Goal and reader

The reader is a developer who uses Surface, or who decides whether to use it.
On the site, the reader can find each Material component, operate the real
component, see its states, and copy Rust code that compiles.

The site shows what the code does now. It does not show planned behavior.

## Three kinds of page

| Page | Content | Source |
| --- | --- | --- |
| Home | What Surface is, the HTML and WebGPU forms of a component, how to add the crates | Text written for the site, checked against the [README](../README.md) and [consuming](consuming.md) |
| Component overview | All families in groups, with the status of each track | [`material-coverage.json`](material-coverage.json) for the families and the status |
| Component page | One for each family; Button, Checkbox, Dialogs, Menus, Switch, Tabs and Text fields have demos | See below |

The status on a page comes from the three tracks in the JSON file:
`canvas_native`, `canvas_web` and `html`. The page also shows what the status
words mean (`statuses`) and what no run covers (`not_run`). Nobody writes a
status by hand.

A component page has these parts.

| Part | Source |
| --- | --- |
| HTML version | Builders in [`surface-material-html`](../crates/surface-material-html/src/lib.rs), run when the site is built. CSS and `surface-elements.js` from the same crate |
| WebGPU version | Components in [`surface-material`](../crates/surface-material/src/lib.rs), drawn by the preview app of [`examples/docs-site`](../examples/docs-site/src/scene.rs) |
| States and variants | HTML: the sample of the current controls. Canvas: the live button, and an Enabled and a Disabled button |
| Rust code | Sample files that CI compiles |
| Usage and accessibility notes | Text for the site, checked against the family's spec in [`material-web/`](material-web.md) and the code |
| Status and links | `material-coverage.json` |

The JSON file has an `id` for each family. It has no display name and no
group.

**Decision:** the site crate holds a table of name and group for each `id`. A
test fails when an `id` has no entry or an entry has no `id`. Every family
then has a page from the start. A family without a demo yet shows its status
and says that the demo is not built.
Alternative: add `name` and `group` to the JSON file. That keeps one list, but
puts site text in an evidence record.

## Where the site code lives

**Decision:** a new package, `examples/docs-site`. It holds the page
generator, the sample files and the wasm entry for the previews. It does not use
[`examples/material-gallery`](../examples/material-gallery/src/lib.rs).

Reason: the approved Button board shows the button that the code block builds,
and its fixed Enabled and Disabled forms. The preview app draws these from the
compiled samples and the canvas builder. The gallery's button demo is a
different screen, with its own controls and state, so the site has no use for
it. The gallery and its browser tests stay as they are.
Alternative: add a docs mode to the gallery. It needs no new package, but one
app then serves two purposes, and the gallery would also depend on
`surface-material-html`.

## HTML and WebGPU on one page

The two versions are side by side. On a narrow screen, the WebGPU version is
below the HTML version. The HTML version is normal HTML in the page. The WebGPU
version is a canvas that the site mounts with `surface_platform::mount`
([embedding](web-embed.md)).

**Decision** (owner, 2026-12-19): one canvas on each component page. On top is
the live preview, which follows every control. Below it are an Enabled and a
Disabled button, which follow every control except Disabled. A page of a
component that opens an overlay (Dialog, Menu) shows only the trigger, because
the approved Dialogs board shows it so.

The States section shows five cards: Enabled, Hover, Focus, Pressed and
Disabled. It is HTML only. The cards are pictures of a state, so they take no
input and are not in the Tab order. The site style sheet forces the looks of
hover and focus on them.

Reason: hover, focus and pressed on the canvas come only from real input, and
the library gets no API to force a state. The reader sees them on the live
button.

Reason for one canvas: each mounted app has its own GPU device and fonts
([embedding](web-embed.md), [architecture](architecture.md)). One canvas is one
device and one start result to handle.
Alternative: one canvas for each example. The layout matches the HTML side more
closely, and `mount` allows it, but the cost grows with each example.

## Controls

One set of controls drives both versions.

| Control | Values for Button | HTML version | WebGPU version |
| --- | --- | --- | --- |
| Variant | Elevated, Filled, Tonal, Outlined, Text | `ButtonAppearance` of the HTML crate | `ButtonAppearance` of the canvas crate |
| Size | Extra small, Small, Medium, Large, Extra large | `ButtonSize` of the HTML crate | `ButtonSize` of the canvas crate |
| Shape | Round, Square | `ButtonShape` of the HTML crate | `ButtonShape` of the canvas crate |
| Density | 0, -1, -2, -3 | `data-sm-density` on the preview container | `Theme::with_density` |
| Theme | Light, dark | CSS `color-scheme` on the preview container | `Theme::light()` or `Theme::dark()` |
| Disabled | On, off | `ButtonOptions::disabled` | `ButtonOptions::disabled` |

The HTML crate and the canvas crate have separate types with the same names
([HTML button](../crates/surface-material-html/src/button.rs),
[canvas button](../crates/surface-material/src/button.rs)). The site maps one
control value to both.

**Decision:** the site build writes the HTML preview for each combination of
variant, size, shape and disabled: 5 × 5 × 2 × 2 = 100 for Button. A small page
script shows one of them and sets density and theme on the container. The same
script sends all six values to the wasm preview.
Reason: we keep this at 100 because one button is about 280 bytes of markup
([measured](#limits)), the browser builds no HTML strings and repeats no
class names of the crate, and the HTML side does not wait for wasm.
Alternative: render the HTML again in wasm on each change. It needs less
prepared markup, but the HTML controls then stop working when wasm does not
load.

## Code samples

The [build script](../examples/docs-site/build.rs) writes one `.rs` file for
each combination of variant, size, shape, density, theme and disabled: 400 for
HTML, which has no theme in code, and 800 for the canvas. The package compiles
each file as a module, and `include_str!` reads the same file as text. The two
previews call the functions in these files. So the page shows the code that
made the preview.

The files are generated, not written by hand as this document first said.
Reason: the code block follows the controls, and each block must be a file that
CI compiles. Hand-written files cannot cover each combination.

The home page shows
[`samples/desktop.Cargo.toml`](../examples/docs-site/samples/desktop.Cargo.toml).
A test parses it and checks that each crate exists in the workspace.

A test fails when a code block on a page is not the text of a sample file. The
[HTML output view](#html-output-view) is the one exception.

The CI workflow ([`ci.yml`](../.github/workflows/ci.yml)) compiles the whole
workspace for the native target and checks the new package for `wasm32`.

## HTML output view

Status: **built** (2026-12-20). Tracked in
[issue 538](https://github.com/chrischeng-c4/surface/issues/538). The owner
confirmed the design on the Surface Design canvas on 2026-12-20. The text is
made by [`markup.rs`](../examples/docs-site/src/markup.rs) and
[`template.rs`](../examples/docs-site/src/template.rs).

A component page shows the markup that the HTML builder writes, so that a
project without Rust can copy it.

### Place and name

**Decision:** in the HTML card of the **Rust code** part, below the Rust code,
a native `<details>` with the summary **HTML output**. It is closed at first.
It holds the note ([below](#the-note)), a **Copy HTML** button and a code
block. The Rust code stays first and open. The canvas card does not change.

- **Without JavaScript** the reader opens it as any `<details>`. It holds the
  markup of the default values. The Copy button is disabled, as on the other
  code blocks.
- **At 390 px** the card is one column. Lines do not wrap, and only the code
  block scrolls sideways.
- **With the keyboard** Tab reaches the summary, and Enter or Space opens it.
  Then Tab reaches the link, the button and the code block.
- A control change writes the new markup and keeps the view open or closed.

Reason: the element needs no script, no new keyboard rules and no layout jump
when the script starts.
Alternative: a "Rust | HTML output" switch in the card. It keeps the card
short when the markup is open, but it needs a script, and a second layout for
the page without one.

The block of this view is not a sample file. Its `<code>` element has the ID
`code-markup`, and two tests of [`site.rs`](../examples/docs-site/tests/site.rs)
take it into account:

- `every_code_block_is_the_text_of_a_sample_file` leaves out the block with
  that ID, and no other. It still asserts that every other block is a sample
  and that every sample is on a page. Another test asserts that each page with an
  HTML demo has exactly one `code-markup` block, that its text is the view of
  the default values, and that no other page has one.
- `the_code_of_every_combination_is_a_compiled_sample` still asserts that each
  of the 800 entries of Button holds the two compiled samples. It counts them
  without the `html` object ([below](#where-the-text-comes-from)).
  [`markup.rs`](../examples/docs-site/tests/markup.rs) checks that object.

The tests of the other families that count or walk the entries of a code file
(`template.rs`, `dialogs.rs`, `menus.rs`, `switch.rs`, `tabs.rs`,
`text_fields.rs`) leave out the `html` key in the same way.

### Where the text comes from

**Decision:** the site build makes the text in Rust, from the same node that
makes the preview of the same values. The page holds the text of the default
values. The code file of the family (`assets/<id>-code.json`), which the page
loads at the first control change, gets one more key, `html`. It holds an
object with one text for each combination of the control values and density.
Its key is the preview key and the density, such as `0|0|0|0|1`. It has no
theme, because the theme is not in the markup. The keys and entries that the
file has now do not change.

Reason: there is one implementation of the line rule, CI tests it for every
combination, and the page without JavaScript shows the same text. A page
grows by the same amount as with the alternative, because both hold the
default text.
Alternative: the page script makes the text from the `<template>` that the
preview already uses. It adds nothing to the code file. But the default text
must still be in the page without a script, so the rule would exist twice, in
Rust and in JavaScript. Only the local browser probe could compare the two.

The text is what a server writes for the chosen values. It is not the live
preview: typed text, a selected tab and an open menu do not change it.

### Line breaks

**Decision:** the text is the output of `render_node`, with line breaks and
indents added in two places only.

1. **Between the children of an element**, when the element is `div`, `dialog`,
   `svg`, `ul`, `fieldset`, `article`, `section` or a `surface-*` element, has at least one child element, and has no
   text child. Each child then has its own line, two spaces further in. Every
   other element is written on one line with everything inside it. So
   `button`, `label`, `span`, `p`, `h2`, `a`, `option`, `pre` and `textarea`
   never get a break between their children.
2. **Inside a start tag**, between attributes. The length of a tag is the
   indent of its line plus the characters of the tag itself, written on one
   line. When the length is more than 80, `<` and the name stay, each attribute
   goes on its own line, four spaces further in than the tag, and `>` (or `/>`)
   follows the last attribute. A nested tag inside an element that is written
   on one line is counted in the same way, with the indent of that element's
   line. What stands before the tag on the line does not count. This is safe in
   every element, because space inside a tag is not content.

Nothing is added inside an attribute value or a text. A `textarea` is written
exactly as `render_node` writes it, with the one line break after the start tag
that the browser drops.

```html
<surface-button class="sm-button-host">
  <button
      id="delete-trigger"
      type="button"
      class="sm-button sm-button--filled sm-button--small sm-button--round"
      data-sm-dialog-open="delete"><span class="sm-button__label">Delete item</span></button>
</surface-button>
```

Inline SVG icons are shown in full. A path stays on one long line, so the code
block scrolls. The copy is then always complete.
Alternative for icons: show a short form and copy the full one. The reader
then copies text that the page did not show.

Reason for a list of elements: a break between two inline elements shows as a
space. The stylesheet decides what is inline, and the list holds only
containers in which the breaks changed nothing in the measurement
([below](#measured)). A new component can break this. The tests are the check,
not the list.
Alternative: break only inside start tags. It can never change the page, but
the nesting of the elements does not show.

### What belongs to the site

**Decision:** the text holds only the trigger, if the component has none of its
own, and the component. These parts of the preview are left out:

| Part of the site | In the text |
| --- | --- |
| `div.ovjs` and `<noscript>` around an overlay, with the open copy and its `-open` IDs | Not there |
| `div.ovtrig` around the dialog trigger | Not there. Its `data-sm-density` moves to the first element of the trigger, which keeps its size |
| `<template data-preview>` | Not there |
| State cards, with the card name at the end of each ID | Not there; the view does not read them |

**Density** differs in how it gets there. The preview templates have no
density; the page script sets `data-sm-density` on the live preview. The text
has it from the builder, which gets the chosen density. The two are equal: the
same element and the same value. A Rust test checks that the text is the
preview markup with that one attribute added. The browser probe picks each
density and compares the elements that carry `data-sm-density` in the live
preview and in the parsed text, and the height of the dialog trigger.

All other attributes come from the builders. The IDs, `name` values and texts
(`save`, `delete`, `settings`) are the example values of the story; the note
says so. The dialog trigger is made by the site, not by the Rust code above it.
It stays, because without it nothing opens the copied dialog, and the note says
so.
Alternative: leave the trigger out. The text then matches the Rust code, but
the copied dialog cannot be opened.

### The note

**Decision:** above the code, in this order:

1. > This is the HTML that the builder writes for the values above. Your page
   > also needs `surface-material.css` and `surface-elements.js`. The IDs, names
   > and texts are examples; each ID must be unique on your page. Buttons and
   > menu entries have `type="submit"`: in a form they send it, so use
   > `type="button"` where you do not want that. Light or dark follows
   > `color-scheme`. The markup can change between versions before 1.0.
2. On a page with a trigger of the site: "The first button opens the dialog.
   The Rust code above does not make it."
3. The link **Use without Rust**, to
   `https://github.com/chrischeng-c4/surface/blob/main/docs/consuming.md#use-the-html-without-rust`.

The sentences about `type="submit"` are only on a page whose markup has such a
button. The template decides that from the markup of the page's combinations.
On 2026-12-22 this is Button only: the stories of dialogs and menus use the
action `Script`. The template takes the trigger sentence from the overlay
declaration and names no component.

The link is absolute, as the other links to the repository are. The link tests
skip `https://` links. A test of its own covers this one: the path below
`blob/main/` must be a file of the repository, and the file must have the
heading of the anchor.
Alternative: only the link. The reader can then copy without seeing that a
stylesheet and a script are needed.

### Tests

The browser probe is
[`scripts/docs-site-probe.mjs`](../scripts/docs-site-probe.mjs). CI does not run
it. The author runs it and writes its result into the pull request by hand.
It drives Chrome through `scripts/lib/cdp.mjs`, as the other probes do. CI tests
with a stand-in for Chrome how it shows an
[error of the protocol](verification.md#a-page-that-navigates-during-a-wait) and
how it ends when it [is stopped](verification.md#a-run-that-is-stopped).

| Acceptance criterion | Rust test (CI) | Browser probe (local) |
| --- | --- | --- |
| Same elements, attributes and text as the preview, for each value | For every story, combination and density: the elements, the attributes of each as a set, and the texts of the view equal those of the preview markup, without the site parts. The page block and each entry of the `html` object equal that text | Chrome parses the shown text and the preview to equal DOM trees, ignoring the added space |
| Breaks do not change what the browser shows | No break inside an element with text or outside the list, with fixtures for `button`, `label`, `p` and a `textarea` that starts with a line break | In an empty document, every element of the laid out and the one line markup has the same box, at 1280 and 390, for each preview |
| Copy gives exactly the shown text, with `<`, `&` and quotes | A node with `<`, `&`, `"` and `'` in text and attribute keeps the entities of `render_node` | Press Copy HTML, read the clipboard, compare with the block |
| No attribute or ID only for the site, or it is named | The site parts and the suffixes are absent; the note of a trigger page is there | - |
| The copied markup works with only the stylesheet and the script | - | Put the shown text of each page in an empty document: the menu and the dialog open and close, the checkbox and the switch toggle, the tab changes, the field takes text, the button gets the click |
| Rust first; keyboard; themes; 390 px | Order of the parts in the page | Tab and Enter open the view; light and dark; no sideways scroll of the page at 390 |
| Without JavaScript | The page holds the default text inside `<details>` | With scripts off, the view opens and its text shows |
| Page size before and after | - | None. The pull request gives the numbers |
| Follows the controls | The texts of the `html` object differ when a control changes the markup | Change controls and density; the block matches the preview |

The Rust tests of this table are in
[`markup.rs`](../examples/docs-site/tests/markup.rs). The box comparison of the
probe uses the previews, which have no density.

The cards of the **Rust code** part are not stretched to one height, as the
confirmed design draws them. So an open view does not add empty space to the
canvas card.

### Measured

The finished pages against the pages before the view, on 2026-12-20 (release
build; gzip level 9; macOS).

| Page | Text of the default values | Page before, raw bytes (gzip) | Page now, raw bytes (gzip) | Added, raw | Added, gzip |
| --- | ---: | ---: | ---: | ---: | ---: |
| Button | 231 B, 6 lines | 51,552 (6,856) | 53,101 (7,248) | 3.0 % | 5.7 % |
| Checkbox | 957 B, 23 lines | 46,441 (5,562) | 48,824 (6,032) | 5.1 % | 8.5 % |
| Dialogs | 1,556 B, 39 lines | 113,397 (7,103) | 116,782 (7,741) | 3.0 % | 9.0 % |
| Menus | 1,028 B, 22 lines | 126,151 (7,543) | 128,857 (8,081) | 2.1 % | 7.1 % |
| Switch | 496 B, 14 lines | 32,394 (5,199) | 34,192 (5,608) | 5.6 % | 7.9 % |
| Tabs | 2,070 B, 52 lines | 108,790 (7,682) | 112,700 (8,248) | 3.6 % | 7.4 % |
| Text fields | 531 B, 15 lines | 55,981 (6,619) | 57,792 (7,008) | 3.2 % | 5.9 % |

No page grows near 20 %, raw or gzip.

The code file, which a page loads only after a control change:

| Page | Texts | Before, raw (gzip) | With `html`, raw (gzip) | Growth, raw | Growth, gzip |
| --- | ---: | ---: | ---: | ---: | ---: |
| Button | 400 | 975 kB (12.0 kB) | 1,093 kB (15.2 kB) | 12.1 % | 26.7 % |
| Checkbox | 96 | 253 kB (3.5 kB) | 370 kB (5.1 kB) | 46.4 % | 42.9 % |
| Dialogs | 256 | 1,378 kB (13.3 kB) | 1,810 kB (18.1 kB) | 31.4 % | 35.7 % |
| Menus | 256 | 1,840 kB (16.9 kB) | 2,338 kB (22.9 kB) | 27.1 % | 35.2 % |
| Switch | 64 | 171 kB (2.7 kB) | 233 kB (3.8 kB) | 36.7 % | 40.6 % |
| Tabs | 128 | 952 kB (10.0 kB) | 1,372 kB (15.9 kB) | 44.0 % | 58.6 % |
| Text fields | 192 | 559 kB (6.7 kB) | 698 kB (8.6 kB) | 24.9 % | 28.9 % |

The longest line of any text is 786 characters, an icon path in Tabs. The
longest text of one combination and density is 71 lines, in Tabs.

## Staying in step with the coverage file

- The overview and the status on each page are built from
  `material-coverage.json`.
- A test fails when a family in the file has no page.
- `cargo xtask coverage` already checks the file itself
  ([`coverage.rs`](../xtask/src/coverage.rs)). The site does not repeat those
  checks.

## Stories and page template

Status: **built** for Button and Checkbox (2026-12-19). Tracked in
[issue 489](https://github.com/chrischeng-c4/surface/issues/489); the other
families are [issue 488](https://github.com/chrischeng-c4/surface/issues/488).
A **story** lets one template make the page of any family. The first families are Button, Checkbox, Text field,
Switch, Dialog, Menu and Tabs. The owner decided the story format, the doc
text, the limits and the overlay behavior. `surface:console` accepted the other
rules as implementation details.

### Story format

**Decision** (owner, 2026-12-19): a story is a folder of Rust files,
`examples/docs-site/stories/<family id>/`.

| File | Content | Compiled by |
| --- | --- | --- |
| `story.rs` | Data: lede, controls, names of the option types, doc section | The build script and the package |
| `html.rs` | One function that builds the HTML version with default values | The package |
| `canvas.rs` | One function that builds the canvas version with default values | The package |
| `preview.rs` | What only the site needs: state, messages, canvas height, size table, state cards, the words of the page. The page does not show it | The package |
| `states.css` | Optional. Forced looks of the state cards | The generator |

A new family needs its folder and its docs, and no other edit. The build script
of the crate [`registry`](../examples/docs-site/registry/build.rs) declares one
module for each folder with a `story.rs`. The build script of the site declares
the demos. A second crate is needed because a build script cannot declare its
own modules.

`preview.rs` reads a control by its ID, with `Selection::chosen`, so the order
of the controls in `story.rs` can change. The values of a selection are
private, so a read by position does not compile. The build fails on an unknown
ID, on an ID held in a variable, and on a story whose family is not in the
family table. The ID check reads the text of `preview.rs`: it sees only calls
of the form `.chosen(..)`. A state card names only the controls that differ from
the default. `PageText.follow` names the controls that the cards take from the
page.

The shared
template (`src/template.rs`, `src/scene.rs`, `assets/site.js`,
`assets/site.css`) names no component, and the build fails when one does.

The build script copies `html.rs` and `canvas.rs` once for each combination of
controls. It replaces the line `//@ options` with the lines of the chosen
values and adds the names to the `use` line. For theme and density it rewrites
the one `Theme::light()` call. The compiler checks each copy, so it checks each
line in `story.rs`. The code block shows the copy without the markers.

A line changes anything that the base file binds with `let` before the builder
call: an option (`options.NAME`), a list of items or actions, or a second
struct such as the confirm options of a dialog. The build adds `mut` to a
binding when a chosen line assigns to it or changes it with `push`, `insert`,
`remove`, `retain`, `truncate`, `pop`, `clear` or `extend`. A line that names
no option and no binding fails the build. So does a line with an unknown
option.

A value can replace the builder call. The base file puts `//@ call` on a line
of its own above the last expression of the function, and the value's code
starts with `//@ call` and holds the other expression. At most one control of a
combination replaces the call. The page names each builder that replaces it
below the code, and does not list it under other builders.

Rules for a story author:

- The sample function is the `pub fn` that holds `//@ options`. A helper may
  stand above or below it.
- There is one `//@ options` line. The lines of the chosen values go there in
  the order of the controls, before the builder call.
- A line is as rustfmt writes it. A test runs `rustfmt --check` on each copy.
- A sample must pass Clippy in each combination. `X::default()` followed by a
  field assignment fails `field_reassign_with_default`: write the struct with
  its fields in the base file, or take the value from a constructor. A
  `Vec::new()` followed by `push` fails `vec_init_then_push`: start from
  `vec![..]`, or add to a list that another call returns.
- A helper that only some values call is dead code in the other copies. It
  needs `#[allow(dead_code)]`, which the reader of the code block sees.
- A compile error in a control line points at a generated file in `OUT_DIR`.
  The file name gives the story and the form, and the text of the file shows
  the line.
- A scene has `type Message = scene::Message`, and wraps each message with
  `Message::new`. Another type does not compile, because the browser mounts one
  app type ([reason](#code-of-the-webgpu-previews)).
- `Scene::fixed` derives every ID inside its component from its `id` argument.
  The same component is on the canvas three times, and a duplicate ID stops the
  app.

Reason: the two base files are normal Rust that an editor and the compiler
check. The only code in strings is one line for each control value.
Alternative: keep one hand-written generator for each family in the build
script, as for Button now. It needs no format, but each family adds about 100
lines of string code.

What a person writes for one component, measured in lines:

| A person writes | Button | Checkbox | Switch (trial, not in the repository) |
| --- | ---: | ---: | ---: |
| `story.rs` | 177 | 113 | 84 |
| `html.rs` | 7 | 7 | 7 |
| `canvas.rs` | 11 | 25 | 22 |
| `preview.rs` | 186 | 183 | 96 |
| `states.css` | 3 | - | - |

Also the `Usage` and `Accessibility` headings, and any option notes, in
`docs/material-web/`. The Switch trial added seven lines of docs and no other
file. Its states, sizes and notes were shorter than a finished page needs.

The build makes the code of each combination, the compiled functions, the HTML
previews, the code file that the page loads, the option table, the list of
other builders and the page itself. Nobody writes these.

A story does not hold:

- status, specification link, family name or group;
- size numbers, the option table, usage or accessibility text;
- HTML, CSS or JavaScript, or the layout of the page;
- a claim about behavior that is not built.

The only prose in `story.rs` is the lede, one sentence, the labels of the controls
and the sample text of the component.

The types:

```rust
/// One change that a value makes to the code of one form.
pub struct Line {
    pub code: &'static str,
    /// Names to add to the `use` line.
    pub uses: &'static [&'static str],
}

pub struct Value {
    pub label: &'static str,
    /// `None`: this value adds nothing to this form.
    pub html: Option<Line>,
    pub canvas: Option<Line>,
}

pub struct Control {
    pub id: &'static str,
    pub label: &'static str,
    /// `Some`: the control changes this form only, and the page says so.
    pub form: Option<Form>,
    pub default: usize,
    pub values: &'static [Value],
}

pub enum Form {
    Html,
    Canvas,
}

/// A story with one form says why.
pub enum Forms {
    Both,
    Only(Form, &'static str),
}

/// Names of option types in the source.
pub struct Types {
    /// Canvas types of the builder that the page shows.
    pub canvas: &'static [&'static str],
    /// HTML types of the builder that the page shows.
    pub html: &'static [&'static str],
    /// Types of the other builders of the family.
    pub other: &'static [&'static str],
}

pub struct Story {
    pub family: &'static str,
    pub lede: &'static str,
    pub forms: Forms,
    /// Markdown file, and the heading that holds this family. `None`: the
    /// page has no usage and accessibility part.
    pub doc: Option<(&'static str, Option<&'static str>)>,
    pub types: Types,
    pub controls: &'static [Control],
}
```

Density and theme are not in a story. The template adds them to each family.

#### Example: Button

The example shows two controls. The real story also has all five variants,
all five sizes and the shape.

`stories/buttons/story.rs`:

```rust
use crate::story::*;

pub const STORY: Story = Story {
    family: "buttons",
    lede: "A button runs one action: it submits a form, follows a link or calls a handler.",
    forms: Forms::Both,
    doc: Some(("docs/material-web/button.md", None)),
    types: Types {
        canvas: &["ButtonOptions"],
        html: &["ButtonOptions"],
        other: &["BaselineButtonOptions"],
    },
    controls: &[
        Control {
            id: "variant",
            label: "Variant",
            form: None,
            default: 0,
            values: &[
                Value {
                    label: "Filled",
                    html: None,
                    canvas: None,
                },
                Value {
                    label: "Tonal",
                    html: Some(Line {
                        code: "let options = options.appearance(ButtonAppearance::Tonal);",
                        uses: &["ButtonAppearance"],
                    }),
                    canvas: Some(Line {
                        code: "options.appearance = ButtonAppearance::Tonal;",
                        uses: &["ButtonAppearance"],
                    }),
                },
            ],
        },
        Control {
            id: "disabled",
            label: "Disabled",
            form: None,
            default: 0,
            values: &[
                Value {
                    label: "Off",
                    html: None,
                    canvas: None,
                },
                Value {
                    label: "On",
                    html: Some(Line {
                        code: "let options = options.disabled(true);",
                        uses: &[],
                    }),
                    canvas: Some(Line {
                        code: "options.disabled = true;",
                        uses: &[],
                    }),
                },
            ],
        },
    ],
};
```

`stories/buttons/html.rs`:

```rust
use surface_material_html::{button, ButtonAction, ButtonOptions, Node, Plain, SubmitAction};

pub fn save_button() -> Node<Plain> {
    let options = ButtonOptions::new("save", "Save", ButtonAction::Submit(SubmitAction::new()));
    //@ options
    button::<Plain>(options).expect("valid button")
}
```

`stories/buttons/canvas.rs`:

```rust
use surface_app::View;
use surface_material::{ButtonOptions, Theme};

pub fn save_button<M>(on_press: M) -> View<M> {
    let theme = Theme::light();
    let options = ButtonOptions::new("save", "Save", 240.);
    //@ options
    theme
        .button_with_options(options, on_press)
        .expect("valid button")
}
```

#### Example: Checkbox

The canvas checkbox is controlled: the application keeps the value and the
motion. So the function takes them, and the **Value** control sets the state of
the preview. It adds no line to the canvas code.

The canvas option `error_description` takes the ID of visible supporting
text, not the text. The application draws that text. The full story also has a
**Supporting text** control, for HTML only.

`stories/checkbox/story.rs`:

```rust
pub const STORY: Story = Story {
    family: "checkbox",
    lede: "A checkbox selects one or more options, or shows a mixed state.",
    forms: Forms::Both,
    doc: Some(("docs/material-web/checkbox.md", None)),
    types: Types {
        canvas: &["CheckboxOptions"],
        html: &["CheckboxOptions"],
        other: &[],
    },
    controls: &[
        Control {
            id: "value",
            label: "Value",
            form: None,
            default: 0,
            values: &[
                Value {
                    label: "Unchecked",
                    html: None,
                    canvas: None,
                },
                Value {
                    label: "Checked",
                    html: Some(Line {
                        code: "let options = options.state(CheckboxState::Checked);",
                        uses: &["CheckboxState"],
                    }),
                    canvas: None,
                },
                Value {
                    label: "Mixed",
                    html: Some(Line {
                        code: "let options = options.state(CheckboxState::Indeterminate);",
                        uses: &["CheckboxState"],
                    }),
                    canvas: None,
                },
            ],
        },
        Control {
            id: "error",
            label: "Error",
            form: None,
            default: 0,
            values: &[
                Value {
                    label: "Off",
                    html: None,
                    canvas: None,
                },
                Value {
                    label: "On",
                    html: Some(Line {
                        code: "let options = options.error(\"Accept the terms to continue\");",
                        uses: &[],
                    }),
                    canvas: Some(Line {
                        code: "options.error = true;\n    options.error_description = Some(\"terms-error\");",
                        uses: &[],
                    }),
                },
            ],
        },
    ],
};
```

`stories/checkbox/html.rs`:

```rust
use surface_material_html::{checkbox, CheckboxOptions, Node, Plain};

pub fn terms_checkbox() -> Node<Plain> {
    let options = CheckboxOptions::new("terms", "terms", "Accept terms");
    //@ options
    checkbox::<Plain>(options).expect("valid checkbox")
}
```

`stories/checkbox/canvas.rs`:

```rust
use surface_app::View;
use surface_material::{
    shape::LayoutDirection, CheckValue, CheckboxMotion, CheckboxOptions, Theme,
};

pub fn terms_checkbox<M>(
    value: CheckValue,
    motion: &CheckboxMotion,
    on_change: impl Fn(CheckValue) -> M,
) -> View<M> {
    let theme = Theme::light();
    let options = CheckboxOptions {
        id: "terms",
        label: "Accept terms",
        name: None,
        value,
        disabled: false,
        error: false,
        error_description: None,
        direction: LayoutDirection::LeftToRight,
        text_scale: 1.,
    };
    //@ options
    theme.checkbox_with_options(options, motion, on_change)
}
```

### Batch 1 pages

Status: **built** for Dialogs, Menus, Switch, Tabs and Text fields
([issue 488](https://github.com/chrischeng-c4/surface/issues/488)). Each page also has the Density and Theme controls. A
control with no mark changes both forms.

**Owner** (2026-12-19): a dialog and a menu open when a trigger button is
pressed. The HTML dialog opens over the whole page as the real component does
(`showModal`). The canvas dialog stays in its pane. With JavaScript off the
page shows the dialog open. The menu page follows the same rules, and its
canvas menu stays in its pane.

A missing option is marked in two places. A control for one form says "HTML
only" or "Canvas only". The option table shows `-` for the form that lacks it.
The note below a preview says what the form does not do, as listed below.

#### Text field

| Part | Content |
| --- | --- |
| Example | An "Email" field with the name `email`. HTML kind Email |
| Builders | `text_field`, `outlined_text_field`; `filled_text_field` for Filled |
| Controls | Appearance: Outlined, Filled. Editing: Editable, Read-only, Disabled. Error: off, on. Supporting text: off, on. Required (HTML only): off, on |
| HTML previews | 2 × 3 × 2 × 2 × 2 = 48 |
| States | Enabled, Read-only, Disabled, Error |
| Sizes | Fixed: face height 56, width 280, side padding 16, icon 24, border 1 and 3 |
| Canvas | The live field with its label and supporting or error text, then an enabled and a disabled field |
| Missing | No Required on the canvas. The canvas has several lines and a counter only in other builders |

The typed text stays when a control changes, in both forms. The canvas fields
keep 8 above the face for the floating label. The state cards hold a sample
value (`PageText.card_value`). The line below the canvas code names both
builders, because Filled replaces the builder call.

#### Switch

| Part | Content |
| --- | --- |
| Example | A "Wi-Fi" switch |
| Builders | `switch`, `switch_with_options` |
| Controls | Selected: off, on. Icons: off, on. Supporting text (HTML only): off, on. Disabled: off, on |
| HTML previews | 2 × 2 × 2 × 2 = 16 |
| States | Off, On, Disabled off, Disabled on. The cards follow Icons |
| Sizes | Fixed. Both forms: track 52 × 32. Thumb, canvas: 16 off, 24 on or with an icon, 28 pressed. Thumb, HTML: 16 off, 24 on or with icons, 28 pressed. Row: 40 in both forms, where no touch target applies. Touch target 48: HTML on a coarse pointer, with no pointer or with `data-sm-target="touch"`; canvas by the target mode of the theme (by default on a coarse pointer, or at standard density when the host does not say) |
| Canvas | The live switch, then an enabled and a disabled one. The application keeps the value |
| Missing | The canvas has no supporting text. It has no `required` and no form value |

#### Dialog

| Part | Content |
| --- | --- |
| Example | A trigger "Delete item" and the dialog "Delete item?" with "This cannot be undone.", Cancel and Delete |
| Builders | `dialog`, `basic_dialog_with_confirm` |
| Controls | Icon: off, on. Supporting text: off, on. Actions: One, Two. Backdrop closes: off, on. Confirm style (Canvas only): Text, Filled. Confirm disabled (Canvas only): off, on |
| HTML previews | 2 to the power 6 = 64. The limit counts every control |
| States | No part: a closed dialog has no state that options set |
| Sizes | Fixed: width 280 to 560, corner 28, padding 24, action gap 8 |
| Canvas | The trigger only. A press opens the dialog inside the canvas, which keeps a height of 420, as on the approved Dialogs board |
| Missing | The HTML version has no confirm style or disabled confirm: the caller passes action buttons. The canvas has no `open` for a server render |

Escape and the dialog buttons close it, and focus goes back to the trigger. So
does a press outside, while "Backdrop closes" is on. "Backdrop closes" off
leaves Escape working. A change of a control closes an open canvas dialog. The
padding of the HTML dialog follows the density (24, 21, 18, 16); the canvas
keeps 24, and the fact line says both. Today the page behind an open dialog is
not locked: a mouse wheel over the backdrop or the canvas scrim scrolls it.
[Issue 509](https://github.com/chrischeng-c4/surface/issues/509) plans the
[page lock](md3-ux-contract.md#page-lock-behind-a-modal) and the
[canvas rule](web-embed.md#input-in-a-host-page).

#### Menu

| Part | Content |
| --- | --- |
| Example | A trigger "Actions" with Edit, Duplicate and Delete |
| Builders | `menu`, `command_menu` |
| Controls | Icons: off, on. Divider: off, on. Disabled item: off, on. Placement (HTML only): Bottom start, Bottom end, Top start, Top end. Shortcut text (HTML only): off, on |
| HTML previews | 2 × 2 × 2 × 4 × 2 = 64 |
| States | No part |
| Sizes | Fixed: item height 48, width 112 to 280, maximum height 384, icon 24 |
| Canvas | The trigger only, at the start of the pane. A press opens the menu inside the canvas |
| Panes | Both keep a height of 440, so that the page does not move when a menu opens. The HTML trigger is at the start of its pane, or at the end for an end placement |
| Missing | The canvas places the menu itself and draws no shortcut text. `command_menu` has no typeahead; `command_menu_with_typeahead` has it. A canvas item has a message, not a link or a form submit |

Escape and a choice close a menu, and focus goes back to the trigger. A press
outside closes it, and focus stays where the reader pressed. A change of a
control closes an open menu. The canvas sample takes one `on_choose` function
for the three items, because a dispatch function of the site cannot have more
than seven parameters under Clippy.

#### Tabs

| Part | Content |
| --- | --- |
| Example | "Settings" tabs General, Billing and Team, each with one line of panel text |
| Builders | `tabs`, `tab_bar` with `tab_panel` |
| Controls | Appearance: Primary, Secondary. Icons: off, on. Disabled tab: off, on. Badge (HTML only): off, on. Activation (Canvas only): Manual, Automatic |
| HTML previews | 2 × 2 × 2 × 2 × 2 = 32 |
| States | Default, Disabled tab |
| Sizes | Fixed: height 48, indicator 3 and 2. With icon and label: 64 for Primary; Secondary stays 48 |
| Canvas | The live tabs and panel, then an enabled tab bar and one with a disabled tab |
| Missing | HTML arrow keys always select at once. The canvas draws badges only with `tab_bar_with_badges`. The Scrollable layout is canvas only and not shown. |

### Batch 2 pages

Status: **built** (2026-12-25). Tracked in
[issue 610](https://github.com/chrischeng-c4/surface/issues/610). The owner chose
this batch on 2026-12-24. The pages use the shared template and need no new
board. Each page also has the Density and Theme controls. A control with no mark
changes both forms.

**Decision:** a page puts the values that one reader is likely to compare in its
controls, at most 100 HTML previews. An option that does not fit is in the option
table and, when it matters, in a note.
Alternative: more than one story for a family. The template makes one page for
one story, and the reader would have two places to look.

A control change writes the HTML preview again. A radio button, a select value
or an icon toggle that the reader changed there does not stay, as for Checkbox
and Switch. A list row that the reader selected stays, as a tab does, and in
Multi select a row that the reader deselected stays off. The canvas
keeps the choice until the control that sets it changes.

The gaps that the pages state have their own issues: [634](https://github.com/chrischeng-c4/surface/issues/634), [635](https://github.com/chrischeng-c4/surface/issues/635), [636](https://github.com/chrischeng-c4/surface/issues/636), [637](https://github.com/chrischeng-c4/surface/issues/637), [638](https://github.com/chrischeng-c4/surface/issues/638), [639](https://github.com/chrischeng-c4/surface/issues/639), and for
colors, sizes and states of the HTML version also issues 509 to 511.

#### Icon buttons

| Part | Content |
| --- | --- |
| Example | A "Favorite" button with a heart, outlined when off and filled when on |
| Builders | `icon_button`, `icon_button_with_options` |
| Controls | Appearance: Standard, Filled, Tonal, Outlined. Type: Command, Toggle off, Toggle on. Size: Extra small, Small, Medium, Large. Disabled: off, on |
| HTML previews | 4 × 3 × 4 × 2 = 96 |
| States | Enabled, Toggle off, Toggle on, Disabled, Toggle on and disabled |
| Sizes | A row for each size, up to Extra large. The current size is marked |
| Canvas | The live button, then an enabled and a disabled one. The application keeps the value of a toggle |
| Missing | The controls have no Extra large, width or shape: they pass the preview limit. The canvas has no link or submit action. The HTML version has no `description`. A toggle in the HTML version needs `surface-elements.js` and the `data-sm-toggle` attribute. The two forms differ in some colors, widths and outlines |

#### Radio button

| Part | Content |
| --- | --- |
| Example | A "Delivery" group with Standard, Express and Store pickup |
| Builders | `radio_group` and `radio_group_with_options` with `radio_with_options` |
| Controls | Selected: Standard, Express, None. Orientation: Vertical, Horizontal. Disabled option: off, on. Disabled: off, on. Supporting text (HTML only): off, on. Error (HTML only): off, on |
| HTML previews | 3 × 2 × 2 × 2 × 2 × 2 = 96 |
| States | Selected, Unselected, Disabled option, Disabled, Error |
| Sizes | Fixed: ring 20, dot 10, state layer 40, row 40 |
| Canvas | The live group, then an enabled and a disabled one. The page draws the visible "Delivery" text, because the canvas group has only an accessible name |
| Missing | The canvas has no legend, supporting text, error, required or form value |

#### Select

| Part | Content |
| --- | --- |
| Example | A "Report period" select with Daily, Weekly and Monthly |
| Builders | `select`, `Theme::select` |
| Controls | Appearance: Outlined, Filled. Value: None, Weekly. Supporting line: None, Supporting text, Error. Disabled: off, on. Disabled option: off, on. Leading icon (HTML only): off, on |
| HTML previews | 2 × 2 × 3 × 2 × 2 × 2 = 96 |
| States | Enabled, Selected, Error, Disabled |
| Sizes | Fixed: face height 56, width 280, side padding 16, icon 24 |
| Canvas | The live field, then an enabled and a disabled one. The popup opens inside the canvas, which keeps room for it |
| Missing | The HTML list is the list of the browser, not a Material menu. The canvas has no leading icon, option groups, required or form value |

#### Lists

| Part | Content |
| --- | --- |
| Example | An "Account" list with Profile, Messages (with "3" at the end) and Preferences |
| Builders | `list`, `Theme::list`; `multi_select_list` for Multi select |
| Controls | Style: Standard, Segmented. Mode: Passive, Action, Single select, Multi select. Lines: One, Two, Three. Icons: off, on. Disabled row: off, on |
| HTML previews | 2 × 4 × 3 × 2 × 2 = 96 |
| States | Action rows, Selected, Multiple selected, Disabled row |
| Sizes | Fixed row heights 56, 72 and 88, and the sizes that the two forms do not share |
| Canvas | The live list, then an enabled one and one with a disabled row |
| Missing | The HTML version draws no radio or checkbox mark, and selection needs `surface-elements.js`. The canvas has no link or submit rows. No control for dividers, expandable, media or reorderable lists |

#### Cards

| Part | Content |
| --- | --- |
| Example | A "Two days in Tainan" card with a subtitle |
| Builders | `card`; `material_card`, `material_action_card` |
| Controls | Kind: Elevated, Filled, Outlined. Use: Passive, With actions, Link, Press, Toggle, Selected. Supporting text: off, on. Disabled: off, on |
| HTML previews | 3 × 6 × 2 × 2 = 72 |
| States | Not selected, Selected, Disabled press, Disabled selected |
| Sizes | Fixed: corner 12, padding 16, gap 8, selection mark 24 |
| Canvas | The live card, then an enabled and a disabled one |
| Missing | The canvas has no link card, heading level or container tag. It ignores density. A toggle card that is off looks as a passive one. A toggle card in the HTML version changes only when the server writes it again. A passive HTML card ignores Disabled. No control for media |

#### Progress indicators

| Part | Content |
| --- | --- |
| Example | "Uploading photos" |
| Builders | `progress_indicator`; `linear_progress_indicator`, `circular_progress_indicator` for Circular |
| Controls | Type: Linear, Circular. Shape: Flat, Wavy. Progress: 25%, 65%, 100%, Indeterminate |
| HTML previews | 2 × 2 × 4 = 16 |
| States | Indeterminate, Determinate, Complete |
| Sizes | Fixed. A number that only one form uses says so |
| Canvas | The live indicator, then a determinate and an indeterminate one. It draws new frames while the page is open, and it stops under reduced motion |
| Missing | The HTML version has no gap, stop dot, thickness or color option. The canvas ignores density and draws a wavy indicator flat at 10% or less and at 95% or more. The two forms differ in the circular size and in the wave |

#### Shared changes for batch 2

The template still names no component.

| Change | Why |
| --- | --- |
| In a state card, the `name` of a radio input also gets the name of the card | Radio inputs with one name outside a form are one group, so only one card could be checked |
| The page code names every builder that the base file calls, not only the first of its form | The radio canvas calls a group builder and an item builder |
| The site style for headings does not reach the titles inside a preview | A card title is an `h3` |
| The HTML output view also breaks between the children of `ul`, `fieldset`, `article` and `section` | A list, a radio group and a card were each one long line. The browser probe compares the boxes, as for the other elements |

### Source of each part

| Part | Source | How the build gets it | When it is missing |
| --- | --- | --- | --- |
| Name, group | [`families.rs`](../examples/docs-site/src/families.rs) | Compiled table | A test fails |
| Status, specification link | [`material-coverage.json`](material-coverage.json) | Read by the generator | The build fails |
| Lede, controls | `story.rs` | Build script and package | No story: the page says that the demo is not built, as now |
| HTML and canvas previews, code | `html.rs`, `canvas.rs`, `preview.rs` | Compiled copies; the page shows their text | A story with one of the two forms shows that form only. The reason is in `forms`, and the page shows it. **Decision** |
| States | HTML builder, and site CSS for forced looks | Calls of the story function | See below |
| Sizes | Token modules of [`surface-material-tokens`](../crates/surface-material-tokens/src/components) | `preview.rs` builds the table from the constants | No size part |
| Usage, accessibility | The `Usage` and `Accessibility` headings of the family in [`docs/material-web/`](material-web) | **Decision** (owner, 2026-12-19): the generator renders the Markdown of those headings | `doc: None`: no such part. With a `doc`, a missing heading fails the build |
| Options | The Rust source of both crates; notes from `docs/material-web/` | The build reads the named types. See [Option table](#option-table) | The types in `story.rs` must exist, or the build fails |
| Sources in the footer | The files above | Derived | - |

### Option table

**Decision** (owner, 2026-12-19): CI makes the option table from the source.

- The build reads the option types that `story.rs` names, from the Rust source
  of both crates. The names differ between the crates for some families, for
  example `BasicDialogOptions` and `DialogOptions`.
- A row is a public field, or a public method that takes `self` and returns
  the type again, as `Self` or by its name. So a private field with a setter
  counts too. A field and a setter with one name make one row. A constructor
  such as `new` makes no row.
- Items with `#[cfg(test)]` or `#[doc(hidden)]` make no row and no builder.
- The columns are: option, canvas type or `-`, HTML type or `-`, and the text
  of the doc comment. For a setter with no field, the type is the types of its
  arguments. If both crates have a comment, the cell shows both, with the form.
- An option with no doc comment shows `-` in the last column. The build does
  not invent text.
- A handwritten note under the family's `Options` heading in the docs can add
  to a row. It never makes a row. A test fails when a note names an option
  that does not exist.

Doc comments on 2026-12-19:

| Family | Rows | Rows with a comment | Public fields with a comment, canvas | Public fields with a comment, HTML |
| --- | ---: | ---: | --- | --- |
| Button | 19 | 5 | 4 of 12 | 1 of 12 |
| Checkbox | 18 | 3 | 3 of 9 | 0 of 12 |

Most rows will show `-` until the comments are written. Button gets rows for
the setters `selected`, `leading_icon`, `trailing_icon` and `data`, which set
a field under another name.

A note is a list item under the `Options` heading that starts with the option
name in backticks and a colon, as in [`button.md`](material-web/button.md).
What is not a field of the named types (the message, `name`, `value`, `form`)
is text there.

Raw HTML in a doc comment or in the docs Markdown shows as text. Links that
start with `http:`, `https:` or `mailto:` stay as they are.

### Gaps in the sources, and the rule for each

Checked in the code on 2026-12-19 for the seven first families. All seven have
an HTML builder, canvas builders, a coverage record (HTML: `partial`), a token
module and a docs page.

| Gap | Where | Rule (**Decision**) | Alternative |
| --- | --- | --- | --- |
| The two forms have different option types and fields. Canvas checkbox has `error: bool` and a description; HTML has `error: Option<&str>`, `supporting_text` and `required`. The value types differ too (`CheckValue`, `CheckboxState`; `ChoiceState`, `checked`) | Compared for Button and Checkbox; Switch, Text field and Dialog differ too | A control value holds one line for each form. A control for one form only is labelled "HTML only" or "Canvas only" | Show only the options that both forms have. Simpler, but it hides real options |
| More than one builder. Canvas: baseline button; filled, multiline, adornment and counter text fields; basic and full-screen dialog; command, context, vertical and submenu menus; tab bar with badges; older `checkbox`, `switch`, `tabs`, `dialog`, `menu_item` helpers. HTML: `baseline_button` | All seven | One story shows one builder for each form: `button_with_options`, `checkbox_with_options`, `outlined_text_field`, `switch_with_options`, `basic_dialog_with_confirm`, `command_menu`, `tab_bar`. The page lists the other builders. See [Other builders](#other-builders) | One demo block for each builder. Complete, but long, and each needs its own limit |
| Canvas variants are separate builders, HTML variants are an option | Text field (`filled_text_field`, HTML `appearance`) | A value may replace the builder call, marked in `canvas.rs` with `//@ call` | A second story for the filled field |
| The application must keep state, and for some advance motion | Checkbox, Switch, Tabs (value, motion); Text field (value); Dialog (open, motion); Menu (open, measurement) | `preview.rs` holds it. The code block shows the builder call with the state as arguments | Show a whole application in the code block. It runs as shown, but the call is harder to find |
| Docs pages cover several families | `selection.md` (Switch, Radio, Select); also `actions-extended.md`, `containment-extended.md`, `feedback.md` | `story.rs` names the file and the heading | Split the files |
| No `Usage` or `Accessibility` heading in any of the docs pages of the seven. The Button page text was in the site itself | All seven | The two headings are in the docs, one original of the text | Keep text in the story. It then has two originals |
| A status line that said "not built" while the builders exist | Button, Text field | Corrected in both pages | Do not show status lines, and leave them |
| The docs pages describe the HTML form | All seven | The page says that usage and accessibility text is for HTML | Write canvas sections too |
| No size choices. The token module has fixed numbers only. Button's type names are written in the generator | All except Button | A table of the fixed numbers | No size part for these families |
| The site forces hover, focus and pressed looks for Button only | All except Button | State cards only for states that options set, such as disabled, error or checked. Button keeps its five cards | Add forced looks to the site CSS for each component. It repeats component CSS |
| Canvas height, navigation and page script are written for Button (`preview::layout` has the label widths of "Save") | Site code | Each `preview.rs` gives a height; navigation lists the families with a story; the script reads control ids from the page | A fixed height for all canvases |

### Other builders

**Decision:** the build finds them in the source. It lists each public function
that takes one of the types in `types` and returns a `View` or a `Node`, other
than those that the base file calls. The table has its name, form, the first
sentence of its doc comment and a link to
the file. This finds `baseline_button` and variants such as
`button_with_target_density`.

It does not find the older canvas helpers that take plain arguments, such as
`checkbox`, `switch`, `tabs`, `dialog` and `menu_item`. The page does not list
them. Alternative: a list of names in `story.rs`, with a test that each name
exists. It can include the helpers, but a new builder can be missed.

### Limits

Measured from the Button page on 2026-12-19 (generator output; gzip level 9).

| Item | Count for Button | Size |
| --- | --- | --- |
| HTML previews in the page (variant × size × shape × disabled) | 100 | 27.8 kB, 278 B each; 0.9 kB gzip |
| Whole Button page | 1 | 48.2 kB; 5.8 kB gzip |
| Code combinations (also density and theme) | 800 | `buttons-code.json` 826 kB, about 1 kB each; 10.9 kB gzip |
| Compiled sample functions | 400 HTML, 800 canvas | See [Code of the WebGPU previews](#code-of-the-webgpu-previews) |

**Decision** (owner, 2026-12-19): the limit for one story is 100 HTML previews,
as for Button. The build fails above it, and the author removes a control or a
value. Density and theme make eight times as many code combinations, so a story
has at most 800. There is one limit, because a second one could never fail.
At most six on/off controls fit (64 previews; seven make 128). The Checkbox
story has 24 previews and 192 canvas combinations. Reason: the gzip sizes are
small, but each combination is compiled, and all families share one wasm
module. Alternative: change one control at a time (a sum, not a product). Many
more controls fit, but the code block cannot show two changes together.

The wasm size is in [Code of the WebGPU previews](#code-of-the-webgpu-previews).
The build time for seven stories is not measured.

**A component that opens an overlay** (Dialog, Menu). The template part is
built; the Menus story uses it.
**Decision** (owner, 2026-12-19): both previews show a trigger button and open
on press. The HTML dialog opens as the real component does, over the whole
page. The canvas dialog stays in its canvas. The story declares no `open`
control. With JavaScript off, the HTML preview shows the `open(true)` form in
place, because the trigger cannot open it. Alternative: always render the
overlay open. No press is needed, but the reader does not see how it opens and
closes.

A story asks for this in `preview.rs`:

- `PageText.overlay`, with no `cfg` gate. `open` is `code::open_node`, which
  the build makes when the HTML option types have `open`. `trigger` is
  the button in front of the component, or `None` when the component holds its
  own, as a menu does.
- `Scene::resize` gets the size of the canvas, which a dialog passes as
  `window_size`. `layout` gives the height that the canvas keeps, and both
  panes are that high. A dialog asks for 420. The open form that shows without
  a script is 32 less high than the pane at most.
- `Scene::fixed` returns `None` for both, and the canvas has no divider and no
  pair row.

With a script, the page holds the closed form. The open form is inside
`<noscript>`, because `surface-elements.js` makes a dialog that the server
renders open modal as soon as it starts.

**The note** below the HTML preview names the native element. A story whose
component needs other words there sets `PageText.html_note`, as Tabs does.

**The pair** below the live component has the captions "Enabled" and
"Disabled". `Scene::CAPTIONS` sets other ones, such as "With a disabled tab".

**A component that holds text** (Text field). **Decision:** the story fixes the
label and the first value; there is no free text control. A control change
keeps what the reader typed, in both forms. Alternative: reset on each change.
It needs no code to copy the value, but the reader loses the text. In the HTML
version the page script copies the text into the new preview. In the canvas
version the scene keeps it.

A control change writes the HTML preview again. It keeps the item that the
reader selected (`aria-selected`), such as a tab: the script clicks it in the
new preview, unless it is gone or disabled. It closes an open HTML menu.

The canvas pane says "WebGPU is not available" only when the browser gives no
adapter. Any other start error, such as a duplicate ID, leaves the pane empty
and goes to the console.

A scene that needs the runtime queue, as tab motion does, gets it from
`Scene::attach_queue`.

In the state cards, each ID and each reference to it (`for`, `aria-controls`,
`aria-labelledby`, `aria-describedby`) has the name of the card at its end.
So does the `name` of a radio input.

### Template

| Order | Part | Required |
| --- | --- | --- |
| 1 | Head: crumbs, name, lede, status of the three tracks | Yes |
| 2 | Try it: controls, HTML preview, canvas preview | With a story |
| 3 | States | Optional |
| 4 | Rust code | With a story |
| 5 | Sizes | Optional |
| 6 | Usage and accessibility | Optional |
| 7 | Options, and other builders | Optional |
| 8 | Sources | Yes |

A missing optional part leaves no heading and no gap. More than 7 controls,
with Density and Theme, take the full width above the previews. The design
answers these questions on the Surface Design canvas:

- How do controls look when there are two, and when there are ten? Where do
  they go at 390 px?
- How is a control for one form only marked?
- How do a trigger and its overlay sit in both panes? How much height does
  the canvas keep?
- What do States show for a family with no forced looks?
- What does a Sizes table of fixed numbers look like?
- Where do "usage text is for HTML" and the other builders go?
- What does a page with one form only, or with no optional part, look like?
- How does the navigation list the families with a story?

## Font of the WebGPU previews

Tracked in [issue 490](https://github.com/chrischeng-c4/surface/issues/490).

**Decision:** the site builds `surface-platform` without its `bundled-fonts`
feature and registers four small fonts with `HostConfig::with_font`: the Latin
part of Noto Sans CJK TC in Regular, Medium and Bold, and then letters of Tuffy
that Noto Sans CJK TC lacks. The default of `surface-platform` does not change
for other users.

Reason: the text of the previews is English. The bundled fonts add about 11 MB
to a module that each reader downloads, most of it Chinese characters. The four
fonts are parts of the bundled fonts, so the previews look the same. The full
files are already in the repository, with their licenses.
Alternative: another Latin font, such as Roboto. It needs a new pinned file and
license, and the text of the previews then changes its look and width.

The files are `NotoSansCJKtc-{Regular,Medium,Bold}-Latin.otf` and
`Tuffy-Letters.ttf`, next to the full fonts in
[`crates/surface-wgpu/assets`](../crates/surface-wgpu/assets).
[Browser font](web-font.md#small-fonts-of-the-docs-site) has the character
sets, the sizes and the command that makes them.

**Limit:** a character that is in none of the fonts shows as an empty box on the
canvas. This concerns only text that a reader types into the canvas text field.
Most Latin, Greek and Cyrillic letters work; those that the Noto files lack are
drawn with Tuffy. Vietnamese works only in part: letters with a hook or a horn,
such as `ả` and `ơ`, show as boxes, as they did with the bundled fonts. Other
scripts do not work. Chinese did with the bundled fonts. The HTML version uses
the fonts of the reader's system.

**Size limit** (owner, 2026-12-24): the wasm module, with its fonts, stays below
4 MB (4,000,000 bytes, before compression). `cargo xtask docs-site build`
fails at that size and keeps the previous site. `build --dev` does not check it,
because that module is not optimized. The limit was 5.5 MB until the code became
smaller. The lower one finds growth early.

The small fonts took the module from 16.1 MB to 5.3 MB. The rest is code, see
[Code of the WebGPU previews](#code-of-the-webgpu-previews).

## Code of the WebGPU previews

Tracked in [issue 599](https://github.com/chrischeng-c4/surface/issues/599). All
pages share one wasm module. The three decisions below
keep its code small. The owner accepted them on 2026-12-24. They change
nothing that a reader sees, no library crate, and not the rule that a preview
[calls the function of its code block](#code-samples).

**Decision: one app type and one message type for all pages.** The browser
mounts `scene::Page`, which holds the app of the page. Each scene of a story has
`type Message = scene::Message`, which can hold a value of any type:

```rust
code::canvas(index, Message::new(Pressed))   // send
if let Some(Pressed) = message.get() { .. }  // receive, in `update`
```

Reason: `Runtime`, the window host and the components are generic. With a type
for each page the compiler made them eight times, about 200 kB for each page
before wasm-opt. The compiler does not check that a scene handles the type that
it sends: `get` returns `None` for another type. The tests of each family send
input and check the result.
`Page` passes on the methods of `Application` that the apps of the site have. A
test fails when an app has a method that `Page` does not pass on.
Alternative: one enum with the messages of all pages. The compiler then checks
the types, but a new family must edit a shared file.

**Decision: wasm-opt merges similar functions first.** The site build runs
`--merge-similar-functions` before `-Oz`. The functions of one sample for each
density, theme and option differ mostly in constants. They become one function
with these constants as arguments, and a small function for each combination. The
order matters: `-Oz` first puts the functions into their callers, and then none
are similar. Only the docs site does this. The other apps keep the
[arguments of the web build](web-build.md#release-build).
Alternative: density and theme as values at run time. It needs another rule for
the code block, and it saves an estimated 0.1 MB more at most.

**Decision: short names for build paths.** A sample with an `expect` holds the
path of its file for the panic message, about 1,100 times. The site build names
the folder of the build script output `/build`. A folder outside the repository
(`build.build-dir` of Cargo) then does not show in the module either, and the
check for paths of the build machine looks for it.

| Optimized module, on a Mac | Bytes | With gzip |
| --- | ---: | ---: |
| Before | 5,296,383 | 1,635,318 |
| One app type | 3,917,024 | 1,397,628 |
| And merged functions | 3,471,664 | 1,389,585 |
| And short build paths | 3,400,841 | 1,389,281 |

Measured on 2026-12-24 with rustc 1.100.0 and wasm-opt 133.

**When a family is added,** the module grows by its scene, its samples and the
components that no other page uses. The first two are about 5 kB (Switch) to
48 kB (Tabs) for each of the seven families, and the build paths of its samples
come on top: about 70 bytes for each `expect` in each combination.

Not done: one module for each family. It changes the structure of the site, and
a second page does not reuse the module of the first. `opt-level = "s"` makes
the module larger, and `--converge` saves 0.1 %.

## Without JavaScript and without WebGPU

| Case | What the reader gets |
| --- | --- |
| JavaScript off | All text, status, code, navigation and the HTML version with its states and variants. The controls do not work and the page says so. There is no canvas, and the page says why |
| No WebGPU | Everything except the canvas. The controls change the HTML version. A message takes the place of the canvas |

The page checks `navigator.gpu` before it loads wasm. It also handles the start
error from `HostConfig::with_on_start`, for a browser that has no adapter. There
is no WebGL2 fallback
([decision 0005](decisions/0005-webgpu-only-canvas.md)).

The pages must work with the keyboard, at a width of 390 px, and in the light
and dark themes.

## What checks a change

| When | What runs |
| --- | --- |
| On a pull request ([CI](../.github/workflows/ci.yml)) | The story checks of the build script; the tests of the site, which render the pages in memory; `cargo check` of the site for `wasm32-unknown-unknown`; fmt and clippy; the release build of the site, with its [size limit](#font-of-the-webgpu-previews) and the check for paths of the build machine |
| After the merge ([`docs-site.yml`](../.github/workflows/docs-site.yml)) | The same release build, and the deployment |
| Only locally | The browser probe, `node scripts/docs-site-probe.mjs`. It also checks that the canvas of each page shows text |

## Run it locally

```sh
cargo xtask docs-site build    # HTML pages and wasm, in target/web/docs-site/
cargo xtask docs-site serve    # serve that folder on 127.0.0.1:8080
node scripts/docs-site-probe.mjs    # browser checks, in headless Chrome
```

`build --dev` skips wasm-opt. The requirements are the same as for a
[web build](web-build.md#requirements).

## Canvas, code and site

Each change follows one order (owner, 2026-12-19):

1. An issue, under its epic.
2. The docs.
3. For a visible change, put the design in Folio, and the owner confirms it
   (owner, 2027-01-02). In the issue and the pull request, name the Folio
   board and the asset with its version number, because a version in Folio
   does not change. This repository is public and Folio is not, so add a
   picture of the confirmed version to the issue or the pull request. Do not
   put a Folio address, token or local path in this repository. When nothing
   is visible, skip this step and say so in the pull request. The
   Claude Design canvas
   [Surface Design](https://claude.ai/artifact/9KWLe6EAppxzNHexgVgeTZ) stays
   as reference only and gets no new boards. Its first boards are home,
   component overview and Button, on the page "Docs site".
4. TDD: tests, then code.
5. An independent review.
6. Merge. The site then shows the change, because it runs the real components.

Folio says what comes next. The site says what the code does now.

## Why not Storybook

Storybook is made for JavaScript components. Surface components are Rust: HTML
builders and canvas views. Storybook would need wrappers in JavaScript and a
Node build, and Surface's web build needs none ([web build](web-build.md)).

## Publishing

The site is published on GitHub Pages at
<https://chrischeng-c4.github.io/surface/>. The workflow
[`docs-site.yml`](../.github/workflows/docs-site.yml) builds it and deploys it
on each push to `main` and by hand. It does not run for pull requests.
[CI](../.github/workflows/ci.yml) builds the site for each pull request and
does not deploy it.

- **Build.** The workflow runs `cargo xtask docs-site build` as a release
  build, with the tool versions of CI: Rust 1.96.1, `wasm-bindgen` 0.2.130 and
  Binaryen 133. A failed build stops the job before the upload, so the
  published site stays as it was.
- **Sub-path.** The site is served below `/surface/`. Every link, style, script
  and wasm reference is relative to its page. A test checks that each one
  resolves inside the site, and the browser probe serves the site below
  `/surface/`.
- **No build paths.** The build gives the paths of the workspace, the Cargo
  home, the Rust sysroot and the output of the build scripts fixed names in the
  wasm module, and then checks every file of the site, the wasm module
  included, for a path of the build machine. A file that holds one stops the
  build. The same check runs locally in `cargo xtask docs-site build`.
- **Permissions.** The build job has `contents: read` only. The deploy job
  also has `pages: write` and `id-token: write`. Actions are pinned to full
  commit ids.
- **Deployments.** One deployment runs at a time. A new push waits for the
  running deployment and does not cancel it.

The repository setting for Pages (source: GitHub Actions) is the owner's
decision and is not part of the workflow.
