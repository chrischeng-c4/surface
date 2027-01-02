# Framework verification

Evidence from before the history rebuild is in the archived repository,
`chrischeng-c4/surface-old`. See [Archive repository](#archive-repository).
Commit ids on `main` use their new ids in `chrischeng-c4/surface`.

## Archive repository

The archive `chrischeng-c4/surface-old` holds test evidence that is not on
`main`: screenshots, logs and result files. It is not copied to this
repository, because it is large and neither the build nor users of the library
need it. Links to commits that are not on `main` point there. Those links may
not open for readers without access to the archive.

A status in these documents can be checked again by running the tests of this
repository. See [Re-run the browser tests](#re-run-the-browser-tests).

## Deliberate GPU breaks

Some checks break the code on purpose to show that a test catches it. A break
that can make the GPU read wrong data (offsets, sizes, bindings, indices) runs
only on a software or fake adapter. Never run it on a real GPU: one such break
hung the GPU of a development machine and forced a restart. The same holds for
stress runs of this kind.

Run `sh scripts/check-gpu.sh` only on code you believe is correct, and only one
GPU run at a time on a machine.

## Frames in flight

The tests in `crates/surface-platform/src/frame_gate.rs` use a stand-in GPU
that finishes frames only when the test says so. They show the limit, the
skip, one wake when a frame finishes, input applied in order while frames are
skipped, and the newest state drawn once.

One ignored test there, run by `scripts/check-gpu.sh`, checks on a real adapter
that `poll` finishes a skipped frame. It passed on Apple M1 Max / Metal
together with the other GPU tests.

The tests in `acquire.rs` use a stand-in display. They show that a redraw does
not wait for it, that no drawable, wake or panic is lost, and that a drawable
goes before its surface. One runs an event loop without a window at 30 frames a
second. One ignored test, run by `scripts/check-gpu.sh`, uses the thread with
wgpu and a layer without a window.

The tests in `pacing.rs` show the steps of a redraw with a stand-in for both:
no configure while a request is open, no request while the GPU is late, and the
pace while no frame can be shown. They show that a redraw configures the surface
at most once, for the newest size or after `Lost` or `Outdated`. They also show
that a tap, a wheel and the focus work while a redraw is put off.

Step S35 of `cargo xtask web e2e smoke` shows for the browser that a new size
configures the canvas once, in the same task that draws the frame.

Did not run: a late GPU, a hidden or minimized window, a sleeping display, and
live resize. The calls from the window events into these parts have no
automated test, because they need a window.

## Native coverage scope

CI runs the tests of the selected packages. It has no line coverage
threshold. A line coverage percentage counts lines that ran. It does not show
which outcomes of a decision were exercised. Use the interaction checks below
to test both outcomes when the same input handler can produce them.

The `build-and-behavior` job checks ten headless packages. Native
coverage leaves out the platform and GPU packages, browser JavaScript,
shaders and hardware presentation. Keep browser, native window and physical
adapter results separate. Run `sh scripts/check-gpu.sh` on a real adapter.

To reproduce CI, use Rust 1.96.1. Run these commands from the workspace root.

```sh
export RUSTUP_TOOLCHAIN=1.96.1 CARGO_BUILD_JOBS=2
cap cargo test --locked \
  -p surface -p ui-runtime -p surface-app -p surface-element -p surface-driver \
  -p surface-devtools -p surface-devtools-protocol -p surface-material-tokens \
  -p surface-material-html -p surface-material \
  --features ui-runtime/debug,surface-app/devtools,surface-app/bridge
```

Line coverage is optional and is not part of CI. To measure it locally, use
`cargo-llvm-cov` 0.9.4 with the same packages and features. This command only
reports the number. It does not fail below any percentage.

```sh
export RUSTUP_TOOLCHAIN=1.96.1 CARGO_BUILD_JOBS=2
rustup component add llvm-tools-preview --toolchain 1.96.1
cap cargo llvm-cov --locked \
  -p surface -p ui-runtime -p surface-app -p surface-element -p surface-driver \
  -p surface-devtools -p surface-devtools-protocol -p surface-material-tokens \
  -p surface-material-html -p surface-material \
  --features ui-runtime/debug,surface-app/devtools,surface-app/bridge
```

### Interaction checks

For [#435](https://github.com/chrischeng-c4/surface/issues/435), compare the same
input sequence before and after a change in state or layout. A focus test
should check which control owns focus and which rectangles are visible.
For an invalid field, include its description when the field and description
fit together. If they do not, keep the field visible.

Drive wheel, touch and pointer events through the runtime. Include a frame
between events and a sequence without that frame. Check the final scroll
offset, the control that receives the input and whether a release commits
the action. In a replacement view, verify that a new control cannot inherit
an old contact. For a layout change, compare the measured positions with
the bounds used by the next input event.

An unchanged line count can conceal a missed outcome. When reviewing a
test, change one relevant decision in an isolated copy. Confirm the test
fails for the expected reason and passes again with the original code.

## Real-device verification (reach cu-agent)

Surface owns the UI framework and decides what to verify. Generic macOS
computer-use tools (window listing, accessibility tree reads, window capture,
OCR, and input) live in [`faberline/reach`](https://github.com/faberline/reach)
(`cu-agent`, `docs/AGENT-CLI.md`).

- Real-device verification invokes `cu-agent` as an external test tool. No
  Surface crate depends on `reach`.
- A missing macOS computer-use capability is tracked as a `faberline/reach`
  issue, not added to Surface.
- Real input injection requires explicit owner approval.
- The external local `SurfaceQualRunner.app` (not tracked in this repository)
  retires once `reach` covers the remaining foreground pointer and IME input
  checks (see issue #99).

## macOS media viewer

Run the example on a Mac with a Metal adapter. Give it a local movie
that AVPlayer can play.

```sh
cap cargo run --locked -p surface-platform --example media_viewer -- /absolute/path/movie.mp4
```

- Click **Open movie** to open the macOS file picker. Click **Cancel** and
  check that the selected movie stays the same. Open a different movie and
  check that the title and file list update.
- Click **Play** over the movie. Check that the picture and elapsed time
  advance. Click **Pause** in the playback controls and check that both stop.
- Drag the seek slider while paused and while playing. Check that the
  picture and elapsed time move to the chosen position.
- Use a movie with sound. Move the volume slider. Mute and unmute the
  movie, then check that the sound returns at the set volume.
- Check the minimum window size and titlebar. Enter and leave fullscreen
  with the playback control and with Cmd+Shift+F.
- Resize the window and drag the sidebar divider. Choose **Verification →
  Change Sidebar Width** and check that the menu action moves the divider.
  Move the window to a display with a different scale factor and check
  that the movie and playback controls stay aligned.
- Choose **Verification → Scroll Video Slot**. Check that the movie stays
  aligned and crops at the scroll edge. Choose it again to restore the
  slot. Choose **Verification → Toggle Video Slot** to hide and show it.
- Check zoom input over the movie. Pinch and hold Command while scrolling.
  Check ordinary scrolling in the viewport during the slot scroll test.
- Package the example in a macOS app bundle with movie document types
  declared in its Info.plist. In Finder, choose Open With for one movie
  while the app is closed. Repeat with a different movie while it runs.
  Drop a movie onto the Dock icon and then onto the window. Check the path
  and, for the window drop, the point in logical pixels.
- Choose **Verification → Toggle Quit Guard**. Check that Cmd+Q and menu
  Quit each call the close hook and leave the window open. Turn off the
  guard and quit. Check that app cleanup runs once.
- Run `sh scripts/check-gpu.sh` on the Mac. The raster tests cover
  default eviction and reuse of 70 thumbnails with 128 entries and 32 MiB.
  Use a window capture to check native video. The offscreen capture tests
  check pixels that Surface renders.

Refs #266, #267, #268, #269, and #270.

### Mac run on 2026-11-29

The test used macOS 27.2.1, Apple M1 Max, Metal, and a 2× display.

- The Surface example showed moving video through a partly transparent
  playback control. It received the playback click and a Command-wheel event
  over its video slot.
- The example handled a split drag, scroll, and slot hide and show. A
  window resize stopped at the configured minimum of 650 × 360 points.
- A temporary display mode change took the same window from 2× to 1× and
  back to 2×. The 920 × 640-point window kept the 718 × 588-point video
  frame and clip. The captures showed the playback control over moving
  video at each scale. The display returned to its original mode.
- Launch Services opened files on launch and while the app was running,
  including a Unicode path. A pointer drag from Finder delivered a movie
  at the expected window point (400, 250). A drop on the app's Dock icon
  opened a second movie. An AppKit test double also delivered two paths in
  order through the native window at (137, 88).
- A native menu item changed the sidebar width. Cmd+Q and menu Quit both
  reached the close hook and honored a veto. After the veto was cleared,
  menu Quit ran app cleanup once.
- The View menu opened fullscreen. In a signed test app, two AppKit
  Cmd+Shift+F events reached the Surface shortcut handler. The window
  entered fullscreen and then returned to 920 × 640 points.
- The workspace check passed 1,665 tests, native checks, and WebAssembly
  checks. The wheel regression test verifies that a declining handler can
  leave the pointer without losing a queued scroll on the same parent.
- The GPU script passed all 18 tests on Metal. The two separate GPU
  text-selection tests also passed.

Finder Open With opened the expected movie in the running app. The
cold-start run used Launch Services and delivered the file before the
first window. The physical trackpad pinch did not run. The headless
tests verified the pinch handler and node-local coordinates.

### Finder run on 2026-11-30

On macOS 27.2.1, Finder Open With launched the signed media viewer example
with a test movie. Finder opened a different test movie while the app was
still running. The same process logged both file-open events and selected
the full path that Finder sent each time.

## Offscreen capture

`Renderer::capture(list, width, height, scale)` renders a display list into an
offscreen texture of the renderer's own format and returns a `Capture` with
tightly packed RGBA8 bytes. It removes the 256-byte row padding and swaps BGRA
to RGBA when the renderer was built for a BGRA format, as the host prefers on
macOS. A side above `MAX_CAPTURE_SIDE` (8192) or the device limit returns
`RenderError::CaptureTooLarge`; `Capture::check_size` checks it without a GPU.
The library does not encode PNG. The GPU test
`gpu_offscreen_capture_reads_rgba_in_both_formats` saves `gpu-capture.png`
through the test-only `png` dev-dependency. Refs #126.

## Native DevTools screenshot

Run this on a Mac with a usable Metal adapter. The native Gallery journey
compares pixels to the expected Material colors, checks that theme changes
appear in the next PNG, and checks the scaled dimensions. It compares the
bytes from the raw API, CLI and MCP on the same frame. The CLI test also
checks the private file mode and an existing destination.

```sh
cap sh scripts/check-gpu.sh
cap cargo xtask web e2e devtools-native bridge-native bridge-native-compact bridge-web
```

The suite writes the native and scaled captures to its artifact directory.
See the [protocol and commands](devtools-protocol.md#native-screenshots).

## Native close smoke (real device only)

Recorded on 2026-11-13, on macOS (Darwin 25.5.0, Apple Silicon, Metal). This
check opens a real window. It cannot run in CI, so CI is not evidence for it.
Refs #104.

```text
cap cargo run --locked -p surface-showcase -- --smoke-close
Surface close smoke: run_with_wake returned Ok; app Drop ran 1 time(s); window and gpu dropped before app state: true
```

What the smoke does: it runs the showcase inside a wrapper app. After 1.5 s
a thread calls the `WakeHandle`. The app's `wake` then calls
`Queue::close()`. The process exits non-zero if any of these fail:

- `run_with_wake` returns `Ok`. This proves `about_to_wait` calls
  `event_loop.exit()`, which no headless test reaches.
- The app's `Drop` runs exactly once.
- The window and gpu are gone before the app `Drop` runs. The host checks a
  `Weak<Window>` after it drops its `Arc`, and the app reads the result
  from the hidden `surface_platform::WINDOW_RELEASED`. A run with no window
  fails, so the check cannot pass vacuously.
- A 10 s watchdog fails the run if the loop does not exit.

What it does not show:

- The `CloseRequested` + `Allow` → `event_loop.exit()` path (`HostStep::Exit`
  in `lib.rs`) is still not covered natively. It needs the reach check under
  #99.
- The `Err`-path drop order has no test.
- It does not press Cmd+Q, use the app menu Quit, log out or shut down.
  Reading the winit 0.30.13 source says Cmd+Q and Quit skip
  `close_requested` and the app `Drop`. See the follow-up issue linked from
  the pull request.
- It does not prove the window leaves the screen at once on macOS. Check
  that by eye.

Manual steps for the owner (not run by this session):

1. `cap cargo run --locked -p surface-showcase`, then press Cmd+Q. Expect
   the process to end with no `Drop` side effect. Use a test app that writes
   a file in `Drop` to see it.
2. Same, with the app menu Surface > Quit.
3. Same, with a log out or a shutdown.

## Motion, shapes and typography combined

Recorded on 2026-11-05, on macOS / Apple M1 Max (Metal) and Rust 1.96.1.
The three sections below this one (Motion, Shapes, Typography) were each
recorded with only that feature present. Their test counts and wording
describe those separate runs. This section records the combined tree.

| Check | Observed result |
| --- | --- |
| `./scripts/check.sh` | PASS: format, Clippy with warnings denied, 116 Rust tests passed and 4 GPU tests ignored, native compilation and both example WASM libraries |
| `./scripts/check-gpu.sh` | PASS on Apple M1 Max / Metal: `gpu_offscreen_paints_clips_rounding_text_and_order`, `gpu_offscreen_per_corner_shapes`, `gpu_offscreen_bottom_corners_are_not_swapped` and `gpu_offscreen_motion_animates_color_and_corners` all ran with 0 ignored, and each printed a `GPU evidence: AdapterInfo` line |

No existing test assertion changed when the features were combined.
`Style` now holds `corners`, `transition` and four text fields. All six are
omitted from JSON at their defaults. The per-feature JSON tests run against
the combined `Style`, so a style that uses none of them exports as before.

Two new tests in `crates/surface-app/tests/features.rs` run all three
features in one `Runtime`. A node has `corners`, a `radius` that changes, a
styled label and a color `transition`. They check that:

- the blended display copy keeps the corner shape and paints a `Shape` op
  whose color is part-way between the two targets;
- the label paints as `StyledText` with its size, line height and weight,
  and its color blends too;
- layout keeps the target style and the 32 pixel line height while colors
  blend, so the bounds do not move.

The Material components now carry a shape token, a state change transition
and a type role together. Their `corners` are blended too. See
[Material motion](material.md#motion).

What this does not show:

- The GPU tests draw per-corner shapes, the older rounded, clipped and
  text scene, and a part-way color and corner transition (see the Motion
  section). No GPU run drew `StyledText`.
- No browser run was made for the combined tree. The WASM check proves
  compilation only.
- The headless clock tests do not measure frame pacing.
- No screenshot of the combined Material components was taken.

## Motion

Recorded on 2026-11-04, on macOS / Apple M1 Max and Rust 1.96.1. This is
a partial motion checkpoint. It does not complete the Material motion
foundation. See [Material components](material.md#motion) for the gaps.

| Check | Observed result |
| --- | --- |
| `./scripts/check.sh` | PASS: format, Clippy with warnings denied, 62 Rust tests (1 GPU test ignored), native compilation and both example WASM libraries |
| `./scripts/check-gpu.sh` | PASS on Apple M1 Max / Metal. This is the existing offscreen paint test. It does not draw a transition. |

17 of the 62 tests cover motion: 5 for easing, validity, JSON and layout in
`surface`, 10 for the runtime in `surface-app`, and 2 for the Material
tokens and component adoption.

The runtime tests use a headless clock. They call `Runtime::set_time` with
chosen millisecond values and read the display list from `render()`. They
prove the blending, retargeting, reduced-motion and export rules. They do
not prove frame pacing. No test measures how often a native window or a
browser asks for and presents frames.

Corner motion was added later on 2026-11-05. Corners now blend, and `FULL`
resolves against the node size on each frame. Eleven runtime tests (C1 to C11)
in `crates/surface-app/tests/motion.rs` check this with the headless clock.
One GPU test, `gpu_offscreen_motion_animates_color_and_corners`, drives a
`Runtime` with the real offscreen renderer. It ran on Apple M1 Max / Metal
with 0 ignored and printed a `GPU evidence: AdapterInfo` line. At t=100 ms
the center pixel was within 3 per channel of (128, 0, 128). The corner
probes matched radius 20, between the start (0) and end (40) radii. With
`SURFACE_GPU_EVIDENCE` set, it also writes `gpu-motion-midpoint.png`.

Not verified:

- The native redraw loop (`needs_frame` then `request_redraw`) and the
  native clock were compiled, not run in a window.
- The browser clock, the `requestAnimationFrame` loop and the
  `prefers-reduced-motion` change listener passed the WASM compile check.
  They were not run in a browser.
- `SURFACE_REDUCED_MOTION=1` on native was not exercised by a test.
- No browser or native window screenshot shows a part-way transition.
- Linux and Windows hosts are unchecked.

## Shapes: per-corner radii and Material shape tokens

Recorded on 2026-11-04, on macOS / Apple M1 Max (Metal), Rust 1.96.1.
This covers `surface::Corners`, the `PaintOp::Shape` and
`PaintOp::ShapeStroke` commands, the per-corner shader and the
`surface_material::shape` tokens.

| Check | Observed result |
| --- | --- |
| `./scripts/check.sh` | PASS: format, Clippy with warnings denied, workspace tests, WASM compilation of both example libraries |
| `./scripts/check-gpu.sh` | PASS on Apple M1 Max / Metal at the time of this section: the two GPU tests that existed then ran and passed. The script now runs 4 tests; see the first table in this file |

New Rust cases: 11 in `crates/surface/tests/it/shape.rs` (constructors,
resolve clamping, validation, JSON, legacy fallback, paint ops, state layer,
focus ring on legacy and corner nodes, parent clip) and 3 in `crates/surface-material/tests/shape.rs`
(token values, component mapping, a rendered top-rounded text field).

`gpu_offscreen_per_corner_shapes` renders a filled shape with two diagonal
rounded corners and a stroked shape with the other two. It reads back pixels.
It checks that rounded corners are empty, square corners are filled, and
that the interior and stroke edges are the expected color. The older
`gpu_offscreen_paints_clips_rounding_text_and_order` test is unchanged and
still passes, so uniform radii keep their pixels. `check-gpu.sh` now runs
every ignored test whose name contains `gpu_offscreen`. With
`SURFACE_GPU_EVIDENCE` set, the new test also writes `gpu-shapes.png`
next to `gpu-offscreen.png` under `artifacts/`.

These results do not show:

- Browser WebGPU behavior. The shader change was run on native Metal only.
  `scripts/browser-material.mjs` was not re-run for this change.
- Any adapter other than the Apple M1 Max.
- Rounded clipping. Children and text are still clipped by the rectangular
  parent clip.
- RTL mirroring of the `start` and `end` tokens.

## Typography and Material type scale

Recorded on 2026-11-04, on macOS / Apple M1 Max and Rust 1.96.1. This
covers text styles, line height, weights and the Material type scale.

| Check | Observed result |
| --- | --- |
| `./scripts/check.sh` | PASS: format, Clippy with warnings denied, workspace all-feature tests (56 run, 1 GPU test excluded) and the WASM check for both examples |
| `./scripts/check-gpu.sh` | PASS on Apple M1 Max / Metal: the existing offscreen test, explicitly run |

The new Rust tests cover:

- `TextStyle` defaults, and `Style` JSON that omits the new fields at their
  defaults and round-trips.
- Layout rejection of an invalid weight, line height or letter spacing.
- A size-only `TextMeasurer` still compiling and measuring as before, with
  the line height rescaling its height.
- Layout measuring with each node's own text style.
- Paint keeping the old `Text` ops for size-only styles and emitting
  `StyledText` for any other style.
- Editing caret height following the styled line height.
- `TextSystem` applying line height, weight and family. The weight test loads
  a patched copy of the bundled font, built in memory, whose glyphs are
  twice as wide, and checks the measured width. The family test measures the
  same text in Tuffy and in Noto Sans CJK TC and requires different widths.
  It also checks that a named family picks the nearest weight inside its own
  family, that an unknown name measures like the default family, and that
  Han text in a Tuffy request still falls back to a face that has the glyphs.
- All 30 type scale constants against the androidx values, and the theme's
  component adoption of those roles.

Existing tests needed no assertion changes for the Material adoption.

What this does not show:

- The GPU test is the existing one. It does not paint `StyledText` or a
  weighted face, so styled text on a GPU is unverified.
- No browser run was made. The WASM check proves compilation only.
- Letter spacing is not rendered, and Medium and Bold render with the
  regular face. See [Material components](material.md#typography).
- Measured widths show that a named family reaches a different face. No
  screenshot was taken of Tuffy text or of a mix of the two typefaces.
- The default family treats the bundled Tuffy as a regular face even though
  it declares weight 500. The test does not judge whether that is the right
  look. It pins that every default-family weight measures the same until a
  heavier face is added.
- Native and browser screenshots of the new type scale were not taken.

The behavior of weight and family matching was read from the cosmic-text
0.12.1 source and checked with a throwaway shaping run before the fix. In
that run `Family::Name("Tuffy")` at weight 400 shaped with Noto Sans CJK TC.
At weights 500 and 700 the same request shaped with Tuffy. That is why the
text system resolves the exact face weight itself.

## Material controls and current DOM export

Recorded on 2026-11-04, on macOS / Apple M1 Max, Rust 1.96.1 and
Chrome 157.0.8103.38. This is a partial Material checkpoint.

| Check | Observed result |
| --- | --- |
| `./scripts/check.sh` | PASS: format, Clippy with warnings denied, 38 Rust cases, native compilation and both example WASM libraries |
| `./scripts/check-gpu.sh` | PASS on Metal: rounded stroke edge/interior, filled shapes, text, clipping and paint order |
| `cap cargo run --locked -p surface-material-gallery -- --smoke` | PASS: two native GPU frames |
| `./scripts/build-web.sh` and `./scripts/build-gallery.sh` | PASS: both browser packages built |
| `node scripts/browser-smoke.mjs` | PASS: original pointer/keyboard/theme/resize/scroll journey, no errors |
| `node scripts/browser-ime.mjs` | PASS: 40 composition/input events; current DOM export before and after Chinese commit; no errors |
| `node scripts/browser-material.mjs` | PASS: choices, disabled skip, manual groups, slider pointer/keys, button release, chips, both themes, dialogs/menus, mobile panel sizing and DOM export; no errors |

The 38-case run excludes one GPU test. That test was then explicitly run
and passed. Generated evidence is under `artifacts/`: `dom-export.json`,
`material-dom-export.json`, the browser JSON logs and gallery screenshots.
The export test also checks current tree links, deterministic reads,
controlled preedit/commit isolation and missing geometry after invalidation.
The dialog browser test repeats forward and reverse Tab cycles. It checks
both Rust focus and the actual canvas/textarea focus. Returning from an
input keeps keyboard focus on the canvas. Internal focus transfers do not
clear the runtime focus.

Linux hosted CI also passed at implementation commit
`7a57f4c65ad93569b735a86e6e5160f67792ea1d` in
[run 41773509204](https://github.com/chrischeng-c4/surface-old/actions/runs/41773509204).
It ran format, Clippy with warnings denied, workspace all-feature tests
and WASM checks for both examples. The push run 41773481274 passed too.

The native gallery smoke proves window presentation, not every component
interaction. The own-window macOS Zhuyin prototype failed to produce a
preedit event. Native composition and its candidate popup remain unverified.
No Material family or full native editing acceptance is claimed.

## Chinese editing update

Recorded on 2026-11-04 on the same macOS environment below.

| Check | Observed result |
| --- | --- |
| `./scripts/check.sh` | PASS: format, Clippy with warnings denied, 28 Rust tests, native and WASM compilation |
| `./scripts/check-gpu.sh` | PASS: explicitly executed on Apple M1 Max / Metal |
| `cap cargo run --locked -p surface-showcase -- --smoke` | PASS: two presented native GPU frames |
| `node scripts/browser-smoke.mjs` | PASS: original pointer/keyboard/theme/resize/scroll journey; no errors |
| `node scripts/browser-ime.mjs` | PASS: Chrome 157.0.8103.38 composition, replacement, focus cancellation, grapheme deletion, undo/redo, and caret host placement; 40 events, no errors |

Native paste, caret movement, deletion and undo were observed in a visible
macOS window. Native OS composition and the candidate popup remain unverified.
See [text input](text-input.md) for the exact limits. This update does not
complete the full Material catalog or Core/Jet migration.

## Initial framework

Recorded on 2026-11-03, Asia/Taipei. This is evidence for the initial
standalone framework, not production acceptance of the Core/Jet backlog.

Environment: macOS on Apple M1 Max, Rust 1.96.1, wgpu 24.0.5,
glyphon 0.8.0, Taffy 0.7.7, wasm-bindgen CLI 0.2.129, Chrome 156.0.8078.80.

| Check | Observed result |
| --- | --- |
| `./scripts/check.sh` | PASS: format, Clippy with warnings denied, 19 Rust behavior tests, native compilation, WASM compilation |
| `./scripts/build-web.sh` | PASS: WASM binary and matching browser bindings generated |
| `./scripts/check-gpu.sh` | PASS: one explicitly executed GPU test on Apple M1 Max / Metal |
| `cap cargo run --locked -p surface-showcase -- --smoke` | PASS: real native window presented two GPU frames and exited successfully |
| `node scripts/browser-smoke.mjs` | PASS: real WASM/WebGPU journey, no page or console errors |

The ordinary Rust run deliberately excludes the GPU test. That test was
then run explicitly and passed. It verifies color pixels, rounded corners,
clipping, visible font rasterization, and rectangle/text paint order.
GPU access is required. A restricted-process run returned `NoAdapter`;
the run with OS GPU access passed. No missing adapter was treated as a skip.

The browser used a real Apple `metal-3` adapter, with
`isFallbackAdapter=false`. The browser smoke run uses a fresh headless
profile and the `--enable-unsafe-webgpu` test flag. It tested:

- Counter updates through pointer and keyboard input.
- Tab focus and disabled-control behavior.
- Controlled text input and backspace.
- Light/dark theme state.
- Device scale factor 2, with the canvas buffer matching its CSS size times
  the device scale. UI coordinates and pointer coordinates agree.
- Resize from 1000×900 to 480×600, followed by a successful control click.
- Wheel input that changed the actual semantic node position.

The final browser state was
`count=3;dark=true;name=Chri;nodes=18;focused=increment`.
Local generated evidence lives under `artifacts/`. The screenshot in
[`images/showcase.png`](images/showcase.png) is from that browser run.

## Re-run the browser tests

The browser and bridge tests are Rust, in [`e2e/`](../e2e). They drive
Chrome through jet-bridge's CDP client; there is no Node or Python step.
One command builds every input and runs every suite:

```sh
cap cargo xtask web e2e
```

The suites are `smoke`, `ime`, `material`, `bridge-native`,
`bridge-native-compact`, `bridge-web`, `devtools-native` and
`devtools-headless`. Name some to run only those. `devtools-headless`
checks PNG output without a window. `devtools-native` opens the native
gallery window and speaks the devtools protocol over raw TCP. See
[devtools-protocol.md](devtools-protocol.md#native-transport).

For a failed bridge CLI command, read the suite's `*-stderr.log` under
the artifacts directory. The native bridge test
`large_snapshot_reaches_a_slow_reader_as_one_complete_line` checks that
a 3 MiB response reaches a slow client with its final newline intact.
On macOS an accepted socket can inherit the listener's nonblocking mode.
The bridge uses blocking I/O with timeouts for each connected client.

`--no-build` reuses the last build. `SURFACE_CHROME` selects Chrome and
`SURFACE_CHROME_ARGS` adds browser flags. Each browser suite starts its own
local HTTP server on a free port; `--url` tests an already running server
instead. Each case prints its step IDs and check count. The run fails when
a case fails, skips a step, runs no check, or when no case runs.

The rows above that name `node scripts/*.mjs` or `scripts/bridge-e2e.py`
record runs of the earlier scripts, which these suites replace (#62).

### A run that is stopped

`surface-e2e` and the Node probes (`elements-js-probe.mjs`,
`small-assets-probe.mjs`, `material-style-probe.mjs`, `docs-site-probe.mjs`)
start their own headless Chrome. When one of them gets `SIGINT`, `SIGTERM` or
`SIGHUP` (issue 603), it does this. A terminal sends `SIGHUP` when it closes.

1. It closes each browser that it started. A browser that does not end within
   1 second is ended by force.
2. It waits for the helper processes of that browser. They end a moment later,
   and a file that they still write would bring a removed folder back. A Node
   probe waits for all of them, 5 seconds at most. `surface-e2e` waits only for
   those that have the profile folder in their command line. Then it removes the
   temporary profile folder.
3. It ends with the usual exit code: 130 for `SIGINT`, 143 for `SIGTERM`, 129
   for `SIGHUP`.

A further signal during these steps, as when Ctrl-C is pressed twice, does not
stop them. `surface-e2e` runs `ps` and `kill` for step 1, so it starts them in a
process group of their own. A signal can still end one of them while it starts
(on macOS the group is set only once the program is loaded); then it runs again,
for 1 second at most. When `ps` does not succeed, `surface-e2e` does not take
that as "no browser is left": it says that the folder is left.

A signal also stops `surface-e2e` while it waits for `surface-devtools` to end
(issue 621), and it ends that program by force. A read from the app under test
over TCP is different: it has a limit of its own, 10 seconds at most, and a
signal waits for it.

After a hangup the terminal is gone, so each write to it fails. That does not
stop the steps above. A failed write never changes how a run ends, also not when
the reader of a pipe has ended: the run goes on, without its output. `nohup`
does not keep such a run alive: `surface-e2e` sets its own handler for
`SIGHUP`, and Node sets `SIGHUP` back to its default when it starts.

It never closes another Chrome. A Node probe knows its browser by the pid.
`surface-e2e` gets no pid while `jet_bridge` starts the browser, so it looks
for the processes whose command line has `--user-data-dir` with its own profile
folder. No program looks for a browser by its name.

`surface-e2e` makes the folder itself. `jet_bridge` makes one too when it gets
none, but does not remove it. For `bridge-web`, where the `jet-bridge` program
starts Chrome, `surface-e2e` gives that program its own folder as `TMPDIR`.

A run that is not stopped removes the profile folder too, also when a check
fails. The exception is a Node probe that breaks off after its browser has
started, at its own time limit or on an error that it does not catch: it sends
the browser `SIGTERM`, does not wait for its end, and leaves the folder. The
docs site probe catches the errors of its run and removes the folder.

Not covered:

- `SIGKILL`: no program can handle it. A crash of the machine is the same.
- `SIGQUIT`, which `Ctrl-\` sends: it is not handled.
- A signal to `cargo xtask web e2e` or to `node --test` alone. The program that
  they started goes on, and closes its browser at its own end. Ctrl-C in a
  terminal, and closing the terminal, reach all of them.
- The folder `com.google.Chrome.*` that Chrome on a Mac makes for its socket at
  each start and often leaves. It holds no profile.

To find what is left, look for the profile folders of the table below:

```sh
ps -axww -o pid=,ppid=,etime=,args= | grep -E -- '--user-data-dir=[^ ]*/surface-(e2e-chrome|bridge-web|elements-probe|lock-probe|small-assets|style-probe|docs-probe)-' | grep -v -- '--type='
```

A line with 1 as its second number has lost its parent. A line with another
number there can belong to a run that is still going on. Close a browser by its
pid, `kill <pid>`, then remove its folder. Do not use `pkill` or `killall`: they
also close the Chrome that you work in.

| Folder in the temporary folder | Program |
| --- | --- |
| `surface-e2e-chrome-*` | `surface-e2e`, all suites but `bridge-web` |
| `surface-bridge-web-*` | `surface-e2e`, suite `bridge-web` |
| `surface-elements-probe-*`, `surface-lock-probe-*` | `elements-js-probe.mjs` |
| `surface-small-assets-*` | `small-assets-probe.mjs` |
| `surface-style-probe-*` | `material-style-probe.mjs` |
| `surface-docs-probe-*` | `docs-site-probe.mjs` |

| Test | What it shows |
| --- | --- |
| `scripts/lib/stopped.test.mjs` | Each probe gets each signal while its browser starts and while it runs. Also a signal inside the launch, a helper process that writes after the end of the browser, a terminal that closes, and a launch after the signal or one that breaks off |
| `e2e/tests/stopped.rs` | The same for `surface-e2e`, with and without the `jet-bridge` program, a closed output, further signals to the process group, a `ps` or `kill` that a signal ends once, a `ps` that it ends each time or that fails, and a `surface-devtools` that does not end |

Both use a stand-in for Chrome, so they need no browser and run in CI.
`scripts/lib/hangup.py` gives them a real terminal that closes.

The Node tests wait 30 seconds at most for a probe to end. Then they end the
probe and its browsers by their pids, and the test fails with what took too
long.

### Shards in CI

The `material` suite takes about 36 minutes on a CI runner, which has no GPU.
CI runs it in 6 parts at the same time (#558). `--shard <n>` selects a part:

```sh
cap cargo xtask web e2e --shard 2
```

Shard `n` runs its part of `material`. Shard 1 also runs the other seven
suites, and a new suite goes to it too. With `--shard 2` or higher,
`cargo xtask web e2e` builds only the material gallery. Without `--shard`, one run does
everything in the usual order.

The `material` suite is one list, `CASES` in `e2e/src/material.rs`. An entry
names a module or one journey of a module, its shard and its steps. Each
entry opens its own page, so it does not depend on the entry before it. The
steps of the suite are the steps of the entries. A shard fails when it does
not reach one of its steps.

The shards follow the measured time of each entry, not the step numbers.
The log of a run prints `module <name>: ok (<checks> checks, <seconds>s)`
after each entry. Balance the shards again when one takes much longer than
the others.

To add a module or a journey:

1. Add it to `CASES` with its steps. Give it the shard with the lowest time.
2. Run `cargo test -p surface-e2e`. A test fails when a step in a
   `material*.rs` file is in no shard, or when a step is listed twice.

To change the number of shards, change `SHARDS` in `e2e/src/shard.rs` and the
matrix in `.github/workflows/ci.yml`. A test compares the two.

The workflow runs for each pull request, and on a push to `main` only. A new
push to a pull request cancels its old run. Runs of `main` are not cancelled.
A branch without a pull request gets no CI run. Open a draft pull request to
get one.

| Job | What it does |
| --- | --- |
| `build-and-behavior` | Format, Clippy, tests and wasm32 checks |
| `html-checks` | The `surface-elements.js` probe, with the full and with the small files, and the HTML style checks |
| `docs-site` | The release build of the [docs site](docs-site.md#font-of-the-webgpu-previews), with its size limit. It does not publish the site |
| `e2e shard <n> of 6` | Builds its inputs and runs one shard |
| `browser-e2e` | Passes only when each job above passed |

`browser-e2e` and `build-and-behavior` are the required checks of `main`.
`browser-e2e` always runs, because GitHub counts a skipped required job as
passed. It fails when a job failed, was cancelled or was skipped.

Each shard builds for itself. Tools and builds take 5 to 8 minutes of shards
2 to 6, and about 9 minutes of shard 1, which builds every input. One build
for all would build every input before the first test, and add an upload and
a download. No job uses a cache.

CI runners differ in speed. In the first sharded run, the same entries took 1.0
to 1.4 times their earlier time on different runners. That is why there are 6
shards and not 4.

## Comparison with Google's component tokens

`cargo xtask material-tokens` compares `surface-material-tokens` with the
component token files that Google generates for Compose
([issue 512](https://github.com/chrischeng-c4/surface/issues/512)). Run it by
hand, for example before a batch of Material work. It is no required check: a
change at Google must not stop our merges.

```sh
cargo xtask material-tokens                  # the pinned commit, fetched once
cargo xtask material-tokens --all            # also each equal and missing value
cargo xtask material-tokens --commit <sha>   # another commit of androidx
cargo xtask material-tokens --dir <folder>   # files that are already on disk
```

It needs `git` and the network once for each commit. The files go to
`target/material-tokens/<sha>/` in the checkout, about 14 MB for each commit.
They are not part of this repository. A fetch that did not finish is removed and
started again by the next run. The command ignores `GIT_DIR` and the other
variables that point git at another repository.

### What it compares

`xtask/src/material_tokens/map.rs` says which constant of ours has the same
meaning as which token of Google. The command reads the Kotlin files, follows
their references (`MeasurementTokens.Space100` is 8) and prints a line for each
family.

The command compares constants. It does not compare what a component draws. A
component can write its own number, or not read the constant at all: the HTML
select draws 2 on focus where the constant is 3. An equal line is therefore no
proof that the screen is right. The computed style check and the canvas tests
cover what is drawn.

A line has these counts. "Different" counts each pair whose values differ, and
says how many of them the list explains:

| Result | Meaning |
| --- | --- |
| equal | Both have the same value |
| different | The values differ. If the list does not say so, the command fails |
| intended | The part of "different" that the list explains |
| missing | Google has a size, a shape, an opacity or a type role that no constant of ours stands for. It does not fail |

Google often has a Baseline token and an Expressive token. If the Expressive
token names the same part and property in the same layout as a constant, the map
has the row, also when the constant has the Baseline value; the list then says
why they differ. A token of another layout or size that has no constant of its
own, for example the horizontal navigation item, counts as missing.

A component corner is compared corner by corner. Where Google rounds only some
corners, the map says which corners our radius is for.

It also fails when a token of the map is gone at Google, when a file cannot be
read, and when an entry of the list no longer applies.

Not compared:

- **Color roles.** The token crate has no color role for a component; the canvas
  and the HTML components choose them. They are counted apart.
- **The default color scheme.** It is generated from the seed color, and
  Google's files have a palette that was made by hand.
- **Elevation in dp.** Our levels are shadows. Google has one number for each.
- **Our own constants**, for example the smallest height at the highest density.

### The list of differences

`docs/material-token-differences.json` has the pinned commit and one entry for
each difference: the constant, the token, both values, the reason, and where it
is recorded. An entry applies only while both values are the ones it names. A
difference that is a fault has the number of its issue as the place.

### Move the pin

1. Find the last commit that changed the folder:
   `gh api "repos/androidx/androidx/commits?path=compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens&per_page=1" --jq '.[0].sha'`
2. Run `cargo xtask material-tokens --commit <sha>`.
3. For each line that is different, decide with the Material specification: an
   issue for a fault, or an entry with a reason.
4. Write the new commit and its date in the list, and a line below.

### Runs

| Date | Commit | Result |
| --- | --- | --- |
| 2026-12-22 | `3dba9d2e51fe31cd6e23c5910284f232ad1f40cb` of 2026-12-14 | Equal 568, different 37 (intended 37, not in the list 0), missing 568; not compared: 1215 color roles, 146 elevations |

## HTML computed style check

Status: in place, issues 505 and 508. All families of issue 505 have cases: text field,
switch, dialog, menu, tabs, snackbar, progress, list, tooltip and extended FAB,
and `shared.rs` for the shared rules that need one check in many families.
`forced_colors.rs` has the forced colors rows of issue 508 for the other
families, and the disabled look of FAB menu, search and scroll field.
`drawer.rs` has the modal drawer of issue 509, with and without the script.
`values_581.rs` has the five values of issue 581 that come from Google's
component tokens, and for the slider bubble from the token table of its spec
page.
`fab_close.rs` has the close button of the FAB menu (issue 509); its name,
keys and motion are in `scripts/lib/fab-close.mjs`, which
`scripts/elements-js-probe.mjs` runs.
Links in a dialog, sheet or drawer (issue 553) are checked by behavior in
`scripts/lib/links.mjs`, which `scripts/elements-js-probe.mjs` runs.
The adaptive rail and bottom navigation recipe for `app_scaffold` (issue 444)
has the `adaptive-nav` family in `examples/style_check/`, the parity test
`tests/adaptive_nav_444.rs`, and the browser probe
`scripts/lib/adaptive-navigation.mjs` (run by `scripts/elements-js-probe.mjs`).
`rtl.rs` has the right-to-left rows of issue 508 and the mirrored symbols. All
pass. It guards the "Material rules" tables in
[`material-web/`](material-web.md). It extends the two checks that exist:
`tests/html_parity_446.rs` (CSS text) and `scripts/elements-js-probe.mjs`
(behavior, and computed styles of the slider, wavy progress and time input).
Both stay.

### Parts

| Part | File | Work |
| --- | --- | --- |
| Fixtures and expected values | `crates/surface-material-html/examples/style_check/` | A Rust example. It builds each case with the public builders and writes one HTML file for each page and `cases.json`. Numbers come from `surface-material-tokens` |
| Family list | `main.rs` in that folder, one module per family | A new family is one new module and one line in the list. `case.rs` holds the types, `snackbar.rs` is the example. `shared.rs` uses the pages of the others, so it is last |
| Browser driver | `scripts/lib/cdp.mjs` | The Chrome launch, DevTools calls, trusted keys, mouse and `check` helper, moved out of `elements-js-probe.mjs`. That probe imports it; its checks do not change. It closes its browser when the run [is stopped](#a-run-that-is-stopped) |
| Browser driver tests | `scripts/lib/cdp.test.mjs`, `docs-site-probe.test.mjs` and `stopped.test.mjs` in the same folder | Run with `node --test`. They need no Chrome: a stand-in (`scripts/lib/stand-in.mjs`) answers for the protocol. See [A page that navigates during a wait](#a-page-that-navigates-during-a-wait) |
| Runner | `scripts/material-style-probe.mjs <dir>` | Loads each page with the built `surface-material.css` and `surface-elements.js`, runs the cases, prints PASS or FAIL, exits 1 on a failure. It also fails when no case runs, when a selector finds nothing, and when a case is not measured |
| Runner tests | `scripts/material-style-probe.test.mjs` | Run with `node --test`. They prove those failures, and that each kind of check can pass and fail |

It needs no npm package. `serde_json`, already in the workspace, becomes a
dev-dependency of `surface-material-html`.

### A page that navigates during a wait

After each click the driver waits for two frames. A click on a link can take
the page away in that moment. Chrome then answers the wait with the error
`Inspected target navigated or closed`, and no result (issue 595).

- The wait after a click accepts this error only when the page has another
  document than before the click. The driver compares the `loaderId` of
  `Page.getFrameTree`. The message alone is no proof, because its text allows
  a closed page too. A change of the hash keeps the document.
- Each other error of the wait fails, with the message of the protocol. So
  does this error in any other call that evaluates in the page.
- The driver does not read the errors of input calls, such as a mouse event.
  The check after the click must show that the click had its effect.
- The driver does not check where the page went. The "another page" checks in
  `scripts/lib/links.mjs` do that, and fail when the link does not navigate.

`scripts/docs-site-probe.mjs` uses the same driver (issue 608), with its own
click, key and wait. They do not wait for frames, because a page draws none for
its script when JavaScript is off. Its wait for a page to load follows the rule
above: it goes on after this error only when the page has another document than
before. Each other error of the protocol fails the check "probe ran to the end"
with the method and the message of the protocol.

### A case

Commands:

```sh
cargo run --locked -p surface-material-html --example style_check -- artifacts/material-style
node scripts/material-style-probe.mjs artifacts/material-style
node scripts/material-style-probe.mjs artifacts/material-style --family snackbar
node scripts/material-style-probe.mjs artifacts/material-style --no-reuse --values
node --test scripts/material-style-probe.test.mjs
```

A case names a selector, a state, a mode, an optional pseudo element
(`::before`, `::after`, `::backdrop`) and what to expect:

| Kind | How it is read | Tolerance |
| --- | --- | --- |
| Length, radius, border | `getComputedStyle` or `getBoundingClientRect` | 0.5 px |
| Type role | Font size, line height, weight and tracking, compared with a probe element that uses `var(--md-sys-typescale-…)` | exact |
| Color role | The computed color and `var(--md-sys-color-…)` (with its opacity), both painted on a 1 px canvas | 1 of 255 per channel |
| Contrast | Text color over the composited background of its ancestors | at least 4.5:1 |
| Position | Rectangles compared with each other: inside the box, start or end side, past the center of the other, physically left of the other, no overlap, not clipped by an ancestor or the window, no sideways scroll | 1 px |
| Hit area | `elementFromPoint` at the corners and center of the row or the 48 px box returns the control; one trusted click runs it once | none |
| Painted text | The share of fill and text color pixels in the box of the text. It shows the backplate that Chrome paints behind text in forced colors, which computed styles do not | fill 2 of 255 and at least 40 %; text color 60 of 255 and at least 4 % |
| Symbol facing | The pixels of an `<svg>` symbol against its own path, drawn as it is and flipped. It passes only when the expected one differs much less | under 2/3 of the other |
| Text order | The first character of a text is painted left of the last one | none |
| Exact value | A computed value as a string (opacity, display), or `element.matches` (`:modal`) | none |
| Painted pixels | A clipped `Page.captureScreenshot`, decoded on a canvas in the page. Used where Chrome gives no computed style (`::-webkit-progress-value`) and for a line behind a label | 2 of 255 |

Expected values that are a choice of role (for example `inverse-primary`) are
written in the family module with the Material source as a comment. A number
that the token crate lacks is added to the crate first. Known ones: the tab
indicator minimum and inset, and the side space, gap and type role of the
medium and large extended FAB.

### States and modes

- States: rest, hover (mouse moved), keyboard focus (Tab), focus with hover,
  pressed (button held), autofill (forced with DevTools, because headless
  Chrome fills no form by itself), disabled, invalid, open, selected.
- Modes: light, dark, forced colors (both), right-to-left, 390 px wide, long
  text, `data-sm-target="touch"`, density `-3` where a height depends on it.
- A case lists only the modes that can change its result.
- Chrome starts as a desktop with a mouse on every machine
  (`scripts/lib/cdp.mjs`). Headless Chrome on Linux reports no pointer, and
  then `(hover: hover)` rules do not apply and `(pointer: none)` rules do.
- Sizes and colors are read with reduced motion on, so that no transition is in
  flight. The dialog exit and the indeterminate bar have cases with motion on.
- Server-rendered dialog: loaded with and without the script.

### Where it runs

- CI: the `html-checks` job, after the `surface-elements.js` probe: the
  driver tests, the runner tests, then the check in two steps. The required
  check `browser-e2e` needs this job. The `surface-html-artifacts` upload keeps
  the pages of both steps. See [Shards in CI](#shards-in-ci).
- Local: `scripts/check.sh`, when Chrome is found.
- Two steps: all families but `forced-colors` (`--skip-family`), then
  `forced-colors` (`--family`). Each writes its pages to its own folder under
  `artifacts/`. Together they run every case of `cases.json`.
- Time limit and parallel workers (issue 667): each step keeps its 180 s
  overall limit (`LIMIT_MS`, overrideable with `STYLE_PROBE_LIMIT_MS` for
  tests). Once it fires, the exit code is always 1 even if a normal report
  finish races with it, and it lists both any pages that already timed out
  and any active page(s). Each case also has a 30 s limit (`CASE_LIMIT_MS`,
  overrideable with `STYLE_PROBE_CASE_LIMIT_MS` for tests), and each `until`
  poll loop during page load checks a `min(10 s, CASE_LIMIT_MS)` deadline
  between non-truthy answers (a single hung poll is still stopped by the 30 s
  case limit). If a page hangs or times out while loading, the probe closes
  that worker's browser, fails the case and any remaining cases in the same
  shared group with the page name, and keeps running other pages. If a
  worker later fails fatally (for example, a relaunched browser fails to
  start), the probe still prints any failed cases, previously timed-out
  pages, and the failing page with its error before exiting 1. Before a
  normal exit, the probe waits for the full stdout report to flush so a slow
  reader does not lose trailing failures or the summary.
  Work units run across up to `min(4, availableParallelism())` Chrome workers
  (matching `scripts/lib/page-lock.mjs`), largest shared groups first, while
  reporting stays in the original `cases.json` order. Page HTML is cached in
  memory, and the redundant `settle()` after load or `before` actions is
  skipped for `rest` cases. We chose parallel workers and fewer waits over
  raising `LIMIT_MS` so the check has real headroom instead of hiding growth.
- Baseline before issue 667 (five `main` CI runs: `e51cb2cd`, `3b271a62`,
  `7764b76d`, `f1e7fadc`, `9152cd00`):
  - Non-forced step (1,546 cases, 21 families, 137 pages, 17 modes:
    light/dark, forced colors, 800 px and 390 px plus `resize` to 560/320 px,
    RTL, touch, density, motion; 346 distinct `(page, mode)` pairs):
    161.0 s, 171.2 s, 173.2 s, 175.2 s, 161.6 s. A single browser ran
    885 `load()` calls and 2,542 `settle()` calls (5,084 animation frames),
    including 1,131 redundant `settle()` calls on rest cases (938 shared, 118
    non-shared without `before`, and 75 non-shared whose `before` action
    already settled).
  - Forced-colors step (622 cases, 1 family, 49 pages, 4 modes, all 800 px;
    108 distinct `(page, mode)` pairs): 43.8 s, 44.2 s, 46.3 s, 47.4 s,
    44.0 s. It ran 233 `load()` calls and 879 `settle()` calls (569 redundant
    on rest cases: 487 shared, 70 non-shared without `before`, and 12
    non-shared whose `before` action already settled).
  - Earlier baseline (2026-12-20, busy macOS arm64): 698 cases in 102 s and
    608 cases in 56 s. Before the split, 663 cases took 70 s on Linux CI
    (89 s shared vs 115 s `--no-reuse` locally under load 80 to 210).
- `elements-js-probe.mjs` timing check (issue 667): across the same five
  `main` CI runs, the full-files step took 222 s, 227 s, 226 s, 230 s, 224 s
  and the small-files step (which includes `small-assets-probe.mjs`) took
  220 s, 222 s, 224 s, 227 s, 220 s against its 300 s limit (1.30x to 1.32x,
  below 1.5x). Its `page-lock` tasks already run across up to 4 workers with a
  60 s per-task limit, while the top-level checks share only the 300 s limit.
  It is left unchanged here because it is not failing, and should be watched
  if more checks are added.
- Cases that only read, on the same page in the same mode at rest, share one
  load. A new kind of check that changes the page must stay out of that list
  (`shared` in the runner).

It reads headless Chrome only. It says nothing about Safari, Firefox or a
screen reader.

### Add a case

A case is one `Check` in the module of its family:

```rust
family.check(
    Check::new(RULE, "corner", "snackbar-action", "#sb",
        Expect::px("border-top-left-radius", tokens::CORNER_RADIUS))
        .modes(SCHEMES),
);
```

- `RULE` is `Rule::planned(text)` or `Rule::met(text)`, after the row of the
  "Material rules" table. A `met` case must pass before any CSS change. A
  `planned` case must fail before the change, for the reason that the row gives.
  Read the `got` part of the line.
- The arguments are the rule, an id, the page, the selector and what to expect
  (`Expect` in `case.rs`). Write `role("primary")`, `role_at("on-surface", 0.38)`
  or a system color such as `"CanvasText"` for a color.
- `.pseudo("::before")`, `.state(State::Hover)`, `.target(selector)` when another
  element takes the state, `.modes(&[...])`, and `.before(Action::Click(..))` to
  open something first.
- The runner loads the page new for each case that needs it (see above). It waits for the transitions to
  end; in a `motion` mode it does not wait.
- `.before(Action::Resize(560))` changes the window width.
- A page is `family.page(id, &nodes)`, or `page_without_script`, or
  `page_with_css` to put the component in a place. The nodes come
  from the public builders. Page ids are unique across families.

### Add a family

Add a module with `pub fn family() -> Family`, a `mod` line and one line in the
list in `main.rs`. A family without cases is reported as "no cases yet".

A new kind of check is a variant of `Expect` in `case.rs`, its branch in
`measure` in the runner, and a runner test that shows it pass and fail.



## macOS tests in CI

The other CI jobs run on Linux. The workflow `.github/workflows/macos.yml`
(issue #611) runs on a `macos-26` arm64 runner the macOS accessibility tests,
which only a Mac can run. It is not a required check, and `browser-e2e` does
not depend on it.

### What it runs

```sh
export RUSTUP_TOOLCHAIN=1.96.1 CARGO_BUILD_JOBS=2
cargo test --locked -p accesskit_macos
cargo test --locked -p surface-platform --features macos-accessibility --lib -- macos host_config::
```

The first command runs the unit tests of `third-party/accesskit-macos` and its
two tests, `expanded_changed` and `menu_item_mark_char`. The second command
runs the tests of `surface-platform` that have `macos` in their path, and
`host_config`. The log names each test.

These are the same commands on a Mac. They open no window, use no GPU and need
no accessibility permission.

A new test that needs macOS must have `macos` in its path (module or test
name). If it does not, add it to the filter of the second command.

### When it runs

It runs when a person starts it by hand, and for a pull request that changes
one of these paths. It does not run on a push to `main`.

| Path | Why |
|---|---|
| `third-party/accesskit-macos/**` | The adapter. |
| `third-party/accesskit-winit/**` | It connects the adapter to the window. |
| `crates/surface-platform/**` | The macOS code and its tests. |
| `crates/surface/src/**`, `crates/surface-app/src/**` and their `Cargo.toml` | The adapter reads these types. A new role can stop its build, and Linux does not build it. |
| `crates/surface-material/src/**` and its `Cargo.toml` | The adapter tests build views with it. |
| `Cargo.toml`, `Cargo.lock` | The versions of the dependencies. |
| `.github/workflows/macos.yml`, `scripts/macos-ci-needed.mjs`, `scripts/macos-ci.test.mjs` | The job itself. |

`surface-wgpu` and the vendored text crates are not in the list. The job builds
them, but a change there does not start it.

A release changes `Cargo.toml` and `Cargo.lock` only to set the version of our
own packages. `scripts/macos-ci-needed.mjs` checks this. When nothing else in
the list changed, and the two files differ only in that version, the job runs
no Rust step: it ends after the checks of its own rules. Any other change of the two files runs the tests, also for
a dependency that the adapter does not use.

To start it by hand (the workflow file must be on `main`):

```sh
gh workflow run macos.yml --ref <branch>
```

The job first runs `node --test scripts/macos-ci.test.mjs`, which checks the
rules above. No other job runs it. So a change of the Rust version in `ci.yml`
must change `macos.yml` too: that change does not start this job.

The build is cached. A pull request can read the cache of `main`, and `main`
gets one only from a run by hand. So the first run of a pull request can be a
full build.

### What it does not cover

- The macOS tests of `surface-wgpu` (fonts and emoji, in `src/text.rs`). No CI
  job runs them.
- `third-party/cosmic-text/src/font/fallback/macos.rs`: only macOS compiles it,
  and a change to it does not start the job.
- VoiceOver. The tests show what the adapter reports and posts, not what a
  screen reader says.
- A window: menus, the title bar, file opening from the Finder, live layers.
- The GPU. The ignored tests do not run here.
- The test that writes the real clipboard. It is ignored.
- x86_64 Macs.

## Remaining qualification

Windows/Linux native GPU runtime, other browsers, full IME editing,
screen readers, performance/load and release packaging remain open.
Core and Jet have draft migration PRs with local evidence. Hosted
consumer acceptance is separate. Linux builds and Rust behavior passed
at the input checkpoint below. This does not prove a Linux GPU/window journey.

The pinned dependency `block 0.1.6` reports a Rust future-compatibility
warning through the native graphics stack. Current Rust 1.96.1 checks pass.
Upgrade the graphics stack before claiming support for later toolchains.

## Hosted CI

Surface is public. [Run 41762321151](https://github.com/chrischeng-c4/surface-old/actions/runs/41762321151)
passed at `1754a2e96e487ea693be558041abdf21ffc63d27`: Linux format,
Clippy, workspace all-feature tests and WASM check. This is the input
checkpoint, before the Material/export changes above. Later commits need
their own run.

[Run 42172139938](https://github.com/chrischeng-c4/surface-old/actions/runs/42172139938)
passed at `1efb5be0a3235acfebf5c232d9c3d4be76bddbbc`, which tag `v0.1.0`
points at. It ran the provenance check, format, Clippy, workspace
all-feature tests (117 passed, 0 failed, 4 ignored) and the wasm32 checks.
The wasm32 checks cover both examples, and `ui-runtime` with all features
and with no default features. The 4 ignored GPU tests did not run.

### Historical startup block

[Initial run 41668157876](https://github.com/chrischeng-c4/surface-old/actions/runs/41668157876)
ended with `failure` before executing any job step. GitHub's check
annotation states:

> The job was not started because recent account payments have failed or your spending limit needs to be increased.

That initial run remains a failed, unrun gate. The later successful run
above supplies separate evidence at its exact head.

## Headless driver (`surface-driver`)

The unpublished `crates/surface-driver` dev crate drives any `surface_app::Application`
in-process with deterministic `surface::testing::FixedMetrics`, virtual-time and
real-time (`Runtime::wake`) waits, semantic selectors, typed actions, and non-overwriting
evidence bundles (without `winit` or `surface-platform`). Run `cargo test --locked -p surface-driver`
for CPU journeys; enable `--features gpu` and run `sh scripts/check-gpu.sh` on a real adapter
for the optional offscreen PNG screenshot step.
