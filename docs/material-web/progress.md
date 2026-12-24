# HTML Progress & Loading Indicators

Status: specified (Phase 1 Docs). Read the [shared design](../material-web.md),
[MD3 UX Contract](../md3-ux-contract.md), and [HTML Feedback](feedback.md) first.

This specification covers the two progress/loading families for
`surface-material-html` (`crates/surface-material-html/src/progress.rs`),
completing all 6/6 Communication & Data families:

- `progress_indicator` (Linear and Circular, determinate and indeterminate, Flat and Wavy)
- `loading_indicator` (M3 Expressive morphing shape loader, Default and Contained)

Both components are pure semantic HTML + `@layer surface-material` CSS and
require no JavaScript.

---

## Progress Indicator (`progress_indicator`)

- Builder: `progress_indicator<H: Host>(options: ProgressIndicatorOptions<'_>) -> Option<Node<H>>`
- `ProgressKind`: `Linear` (default) or `Circular`
- `ProgressShape`: `Flat` (default) or `Wavy` (M3 Expressive wavy track)

### `ProgressIndicatorOptions<'a>`

| Option | Default | Notes |
| --- | --- | --- |
| `id`, `label` | Required | Valid ID; non-blank `aria-label` describing the operation |
| `kind` | `Linear` | `.sm-progress--linear` or `.sm-progress--circular` |
| `shape` | `Flat` | `.sm-progress--flat` or `.sm-progress--wavy` |
| `value` | `None` | `None` = indeterminate; `Some(v)` in `0.0..=1.0` = determinate (non-finite or out-of-range returns `None`) |
| `value_text` | `None` | Optional `aria-valuetext` (e.g. `"3 of 5 files"`) |
| `density` | `None` | Optional `data-sm-density` (Linear track stays 4dp; Circular scales 48→32dp at `-3`) |
| `data_attrs` | `[]` | Validated `data-*` on root element |

### HTML structure

The root has `role="progressbar"`, with `aria-valuemin="0"`,
`aria-valuemax="100"` and `aria-valuenow` when determinate; all three are
omitted when indeterminate. Linear progress holds a native `<progress>`:

```html
<!-- Linear determinate -->
<div id="upload-progress" class="sm-progress sm-progress--linear sm-progress--flat sm-progress--determinate"
     role="progressbar" aria-label="Uploading archive"
     aria-valuemin="0" aria-valuemax="100" aria-valuenow="65" data-sm-progress="65">
  <progress class="sm-progress__native" max="100" aria-hidden="true" value="65">65%</progress>
</div>

<!-- Circular indeterminate -->
<div id="sync-progress" class="sm-progress sm-progress--circular sm-progress--flat sm-progress--indeterminate"
     role="progressbar" aria-label="Syncing workspace">
  <svg class="sm-progress__svg" viewBox="0 0 48 48" aria-hidden="true" focusable="false">
    <circle class="sm-progress__track-circle" cx="24" cy="24" r="20"/>
    <circle class="sm-progress__indicator-circle" cx="24" cy="24" r="20" pathLength="100"/>
  </svg>
</div>
```

### Wavy shape (issue #446)

`ProgressShape::Wavy` draws a wave in HTML. It matches the Canvas wavy
indicator: 10 dp high, 4 dp stroke, round caps.

- Linear: `.sm-progress--wavy.sm-progress--linear` is 10 dp high. A CSS mask of
  gradient arcs (no `url()` and no data URI, so it is CSP-safe) cuts the track
  and the fill into a wave. Determinate and indeterminate both show the wave.
- Circular: the builder draws the track and the indicator as `<path>` elements
  with a sampled wave around the 20 dp radius. They keep `pathLength="100"`, so
  the same `stroke-dashoffset` rules apply.
- Motion: the wave of a linear indicator scrolls, determinate or
  indeterminate. Under `prefers-reduced-motion: reduce` the wave is static.

To stay strict CSP-safe (zero inline `style` attributes), determinate progress
uses native `<progress value="..." max="100">` for Linear indicators and
discrete quantized percentage classes/attributes (`data-sm-progress="0..100"`)
or SVG `stroke-dashoffset` attributes (`pathLength="100"`) for Circular
indicators.

### Usage

A progress indicator shows how far an operation has come, or that it is still
running.

- **Determinate or indeterminate.** Set `value` from `0.0` to `1.0` when you
  know the progress. Leave it out when you do not. A value outside the range
  makes the builder return `None`.
- **Linear or circular.** Linear is the default and fills the width of its
  container. Circular has a fixed size.
- **The application does the updates.** The component does not measure or
  advance anything. Render it again with a new `value`, or use `live_value`
  with a host that follows live values. A live indicator stays determinate.
- **End of the work.** The indicator stays at 100%. The application removes or
  replaces it, and shows errors itself.
- **Visible text.** The `label` is not drawn on the page. Add your own text if
  users need to read what is running.
- **Without JavaScript** it looks and animates the same, because all motion is
  CSS. A plain server-rendered value stays until the page is rendered again.
- **Not supported.** There is no disabled or error state, and no option for
  color, thickness or diameter. There is no track gap or stop dot. `density`
  changes the circular size only.

### Accessibility

- **Role.** The root has `role="progressbar"`.
- **Name.** `label` becomes `aria-label`. Name the operation, for example
  "Uploading photos".
- **Value.** A determinate indicator has `aria-valuenow` as a whole percent
  from 0 to 100. An indeterminate one has no value.
- **Value text.** `value_text` sets `aria-valuetext`, for example
  "3 of 5 files". It does not follow `live_value`.
- **Keyboard.** The indicator is not focusable and takes no input.
- **Announcements.** The builder adds no live region. If users must hear that
  the work ended or failed, the application writes a status message.
- **Reduced motion.** The animations stop. A still indeterminate indicator can
  look like a fixed value, so add visible text when that matters.
- **Drawing.** The native `<progress>` and the `<svg>` are
  `aria-hidden="true"`, so the root carries the name and the value.

### Material rules

Target for [issue 505](https://github.com/chrischeng-c4/surface/issues/505). The [shared rules](../md3-ux-contract.md#shared-rules-for-html-components) apply too; they also explain the source names. "Met" rows hold today. The computed style check in [verification](../verification.md#html-computed-style-check) guards every row.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Linear determinate | 4 high (`progress::LINEAR_TRACK_HEIGHT`), round ends, value `primary` on `secondary-container`. The native `<progress>` draws no look of its own | `ProgressIndicatorTokens`, canvas | Met |
| Right-to-left | Determinate fills from the right. The indeterminate bar moves inside the track, right to left | Compose `ProgressIndicator`, canvas | Met |
| Forced colors | The value is visible in `Highlight` inside a `CanvasText` edge | Canvas | Met |

The 4 gap and the stop dot of Material stay a difference of a later batch. Markup does not change.

#### Right-to-left and forced colors

See [right-to-left and forced colors](../md3-ux-contract.md#right-to-left-and-forced-colors-issue-508) for the target, the source names and the states.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Circular, right-to-left | Turns clockwise, as in left-to-right | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Linear, right-to-left | Mirrors. Material: "Linear progress indicators should move from right to left for most RTL languages, except Hebrew where it should remain LTR." | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met. Hebrew stays mirrored: HTML knows only the direction |
| Circular, forced colors | The value uses `Highlight` and no track ring is drawn | Platform | Met |

---

## Expressive Loading Indicator (`loading_indicator`)

- Builder: `loading_indicator<H: Host>(options: LoadingIndicatorOptions<'_>) -> Option<Node<H>>`
- `LoadingIndicatorKind`: `Default` (uncontained primary glyph) or `Contained` (primary-container circular surface)

### `LoadingIndicatorOptions<'a>`

| Option | Default | Notes |
| --- | --- | --- |
| `id`, `label` | Required | Valid ID; non-blank `aria-label` (e.g. `"Loading results"`) |
| `kind` | `Default` | `.sm-loading--default` or `.sm-loading--contained` |
| `density` | `None` | Optional `data-sm-density` (diameter scales 48→32dp at `-3`) |
| `data_attrs` | `[]` | Validated `data-*` on root element |

### HTML structure

```html
<div id="fetch-loader" class="sm-loading sm-loading--contained"
     role="progressbar" aria-label="Loading results" aria-busy="true">
  <svg class="sm-loading__svg" viewBox="0 0 48 48" aria-hidden="true" focusable="false">
    <path class="sm-loading__shape" d="..."/>
  </svg>
</div>
```

### Motion & reduced-motion fallback

- Default Expressive motion animates the M3 Expressive multi-shape sequence
  (7-shape CSS `@keyframes` morph + clockwise rotation) using
  `--sm-motion-spatial-default`.
- Under `@media (prefers-reduced-motion: reduce)` or
  `[data-sm-motion="standard"]` reduced mode, rotation and shape morphing halt
  immediately and fall back to a calm low-frequency opacity pulse (or static
  shape with `aria-busy="true"`), complying with Pillar 1 of the
  [MD3 UX Contract](../md3-ux-contract.md).
- Under `@media (forced-colors: active)`, the linear track has a `CanvasText`
  edge and active indicators use `Highlight`. The circular indicator draws no
  track ring, and the contained loading indicator has a `CanvasText` edge.

### Material rules

See [right-to-left and forced colors](../md3-ux-contract.md#right-to-left-and-forced-colors-issue-508) for the target, the source names and the states.

| Part | Rule | Source | State |
| --- | --- | --- | --- |
| Right-to-left | The rotation does not mirror | [Material 3 bidirectionality](https://m3.material.io/foundations/layout/understanding-layout/bidirectionality-rtl) | Met |
| Contained, forced colors | The container has a `CanvasText` edge | Platform | Met |

## CSS & CSP

- CSS file: `progress.css` (included in `surface-material.css` inside `@layer surface-material`).
- Zero JavaScript required, zero inline styles, zero Shadow DOM.
