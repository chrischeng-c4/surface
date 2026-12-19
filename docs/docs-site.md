# Docs site

Status: **built in part** (2026-12-19). Tracked in
[issue 474](https://github.com/chrischeng-c4/surface/issues/474). Not built:
demos of the other families, and publishing. The owner approved the choices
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
| Component page | One for each family, Button first | See below |

The status on a page comes from the three tracks in the JSON file:
`canvas_native`, `canvas_web` and `html`. The page also shows what the status
words mean (`statuses`) and what no run covers (`not_run`). Nobody writes a
status by hand.

A component page has these parts.

| Part | Source |
| --- | --- |
| HTML version | Builders in [`surface-material-html`](../crates/surface-material-html/src/lib.rs), run when the site is built. CSS and `surface-elements.js` from the same crate |
| WebGPU version | Components in [`surface-material`](../crates/surface-material/src/lib.rs), drawn by the preview app of [`examples/docs-site`](../examples/docs-site/src/preview.rs) |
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
Disabled button, which follow every control except Disabled.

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
Reason: we keep this at 100 because one button is a few hundred bytes of markup
(an estimate, not measured), the browser builds no HTML strings and repeats no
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

A test fails when a code block on a page is not the text of a sample file.

The CI workflow ([`ci.yml`](../.github/workflows/ci.yml)) compiles the whole
workspace for the native target and checks the new package for `wasm32`.

## Staying in step with the coverage file

- The overview and the status on each page are built from
  `material-coverage.json`.
- A test fails when a family in the file has no page.
- `cargo xtask coverage` already checks the file itself
  ([`coverage.rs`](../xtask/src/coverage.rs)). The site does not repeat those
  checks.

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

## Run it locally

```sh
cargo xtask docs-site build    # HTML pages and wasm, in target/web/docs-site/
cargo xtask docs-site serve    # serve that folder on 127.0.0.1:8080
node scripts/docs-site-probe.mjs    # browser checks, in headless Chrome
```

`build --dev` skips wasm-opt. The requirements are the same as for a
[web build](web-build.md#requirements). CI does not run the browser checks.

## Canvas, code and site

1. A visible change starts on the Claude Design canvas
   [Surface Design](https://claude.ai/artifact/9KWLe6EAppxzNHexgVgeTZ). The
   first boards are home, component overview and Button, on the page
   "Docs site".
2. The owner reviews the design.
3. Tests, then code.
4. The site shows the change because it runs the real components.

The canvas says what comes next. The site says what the code does now.

## Why not Storybook

Storybook is made for JavaScript components. Surface components are Rust: HTML
builders and canvas views. Storybook would need wrappers in JavaScript and a
Node build, and Surface's web build needs none ([web build](web-build.md)).

## Publishing

The site is published on GitHub Pages at
<https://chrischeng-c4.github.io/surface/>. The workflow
[`docs-site.yml`](../.github/workflows/docs-site.yml) builds it and deploys it
on each push to `main` and by hand. It does not run for pull requests, and
[CI](../.github/workflows/ci.yml) and its required checks do not change.

- **Build.** The workflow runs `cargo xtask docs-site build` as a release
  build, with the tool versions of CI: Rust 1.96.1, `wasm-bindgen` 0.2.130 and
  Binaryen 133. A failed build stops the job before the upload, so the
  published site stays as it was.
- **Sub-path.** The site is served below `/surface/`. Every link, style, script
  and wasm reference is relative to its page. A test checks that each one
  resolves inside the site, and the browser probe serves the site below
  `/surface/`.
- **No build paths.** The build remaps the workspace and Cargo home paths in
  the wasm module, and then checks every file of the site, the wasm module
  included, for a path of the build machine. A file that holds one stops the
  build. The same check runs locally in `cargo xtask docs-site build`.
- **Permissions.** The build job has `contents: read` only. The deploy job
  also has `pages: write` and `id-token: write`. Actions are pinned to full
  commit ids.
- **Deployments.** One deployment runs at a time. A new push waits for the
  running deployment and does not cancel it.

The repository setting for Pages (source: GitHub Actions) is the owner's
decision and is not part of the workflow.
