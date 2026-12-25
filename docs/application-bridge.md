# Desktop and WASM application bridge

Surface owns the live UI tree and all state changes. The independent
[Jet bridge](https://github.com/faberline/jet-bridge) owns CLI and MCP tools.
Both hosts accept the same version 1 request format. Surface depends only
on `jet-bridge-protocol`, pinned at
`a21f93425f8f27dfc7ab2bea0c34fdebcc71335f`. Its only dependencies are Serde
and JSON. Surface does not import the browser or MCP server.

## Enable the host

The `surface-platform` feature `devtools` is off by default. Enable it in
your app's dependency, or use either example's `devtools` feature.

For a native gallery:

```sh
cap cargo build --locked -p surface-material-gallery --features devtools
SURFACE_BRIDGE_SESSION=/path/to/new-session.json target/debug/surface-material-gallery
jet-bridge --app-session /path/to/new-session.json ui snapshot
jet-bridge --app-session /path/to/new-session.json mcp
```

The Surface devtools protocol has its own client, `surface-devtools`. See
[devtools-protocol.md](devtools-protocol.md), section "Client".

The parent directory must exist. The host creates the session file once.
It will not overwrite an existing file. The file holds the loopback
endpoint, app PID, title and random token. On Unix its mode is 0600.
The host removes its own descriptor on normal window shutdown. A forced
process exit can leave a stale descriptor. Keep the file private.

Requests enter the window event loop. No background thread mutates UI
state. The bridge returns the result after that request is handled.
An action timeout does not prove that the action did not run. The client
does not retry submitted actions automatically.

For a browser gallery:

```sh
cargo xtask web build material-gallery --features devtools --out target/web/devtools/material-gallery
cargo xtask web serve material-gallery --dir target/web/devtools/material-gallery
jet-bridge --root /path/to/browser-session bb launch http://127.0.0.1:8080
jet-bridge --root /path/to/browser-session ui snapshot
jet-bridge --root /path/to/browser-session mcp --ui
```

The WASM host installs `window.__jet_bridge` after GPU initialization.
It has `version` and an asynchronous `request` method. It does not
overwrite an existing adapter. Jet's legacy `window.__jet_debug` API
remains separate. HTML pages still use the normal browser tools.

## Operations

The UI MCP mode exposes seven tools:

| Tool | Result or action |
| --- | --- |
| `ui_capabilities` | App name, protocol and supported operations |
| `ui_snapshot` | Current DOM, matching optional layout, focus and editor state |
| `ui_query` | Exact stable ID, Surface role and accessible name filters |
| `ui_activate` | Normal runtime control activation |
| `ui_fill` | Replace a writable field through `Application::update` |
| `ui_set_value` | Normal slider snapping, clamping and update |
| `ui_key` | Navigation, selection, editing and modal keys |

The `ui` CLI command exposes the same operations. For example:

```sh
jet-bridge --app-session /path/to/new-session.json ui query --role TextInput
jet-bridge --app-session /path/to/new-session.json ui activate open-dialog
jet-bridge --app-session /path/to/new-session.json ui fill dialog-name '中文橋接'
jet-bridge --app-session /path/to/new-session.json ui key tab
jet-bridge --app-session /path/to/new-session.json ui activate dialog-save
```

Role names use the exact Surface enum spelling, such as `TextInput`.
Queries can return background nodes, with `in_scope: false` during a
modal. Actions reject those nodes. Missing or removed IDs do not select
another node by index. Disabled and read-only controls return explicit
errors. Rejected requests preserve focus and composition.

Fill changes focus without firing a field's optional press action.
It rejects active composition. Commit or cancel composition first.
Escape cancels composition before it closes a modal. Selection positions
are UTF-8 byte offsets on grapheme boundaries.

Snapshots use [the DOM export contract](dom-export.md). A node with a
`CellGrid` also has [`cell_grid`](devtools-protocol.md#cell-grids-in-dom-results)
in `ui_snapshot` and `ui_query`, with the text on that screen. The bridge has
no response cap.

That text can be private. The native bridge needs the session token. The web
bridge has no token: each web build with the `devtools` feature installs
`window.__jet_bridge`, and any script on that page can call it and read the
text. A web build for real users must not turn on `devtools` when a grid can
show private content. The platform-neutral
runtime can return absent layout after a change. The running host updates
layout before a query. The renderer and editing code remain shared.

The imported MCP contract is `2025-06-18`. The UI mode has seven tools;
the default browser mode retains its 27 tools.

## Host Runtime APIs

### Raw pointer input (`View::on_pointer_input`)

`View::on_pointer_input` delivers raw pointer events (`PointerInput`) directly
to a node with a `0 px` slop threshold—before `PointDrag`, `on_press`, or
`on_context_menu` run:

- **`PointerInput` fields:** `phase` (`PointerPhase::Down`, `Move`, `Up`,
  `Cancel`), `button: Option<PointerButton>` (`Primary`, `Secondary`, `Middle`,
  `Other(u16)`, with `Back`/`Forward` mapped to `Other(3)`/`Other(4)`),
  logical window `position`, target `bounds`, `modifiers: Modifiers`, and
  `click_count: u8` (`1`, `2`, `3`, ... on `Down` within `500 ms` and `5 px`
  of the previous press on the same button; `0` otherwise).
- **Capture lifecycle:** On `Down`, `Runtime::try_pointer_input` (and
  `Runtime::dispatch_pointer_input`) walks `on_pointer_input` handlers in
  reverse paint order from the hit target up its ancestors, skipping disabled
  nodes, out-of-scope nodes, and nodes protected by an active IME composition.
  Returning `Some(message)` consumes the event, clears any prior `PointDrag` or
  slider capture, cancels active composition, focuses the node on a `Primary`
  press (unless deferred to release), and captures subsequent `Move` and `Up`
  events directly—bypassing the 6 px `PointDrag` drag threshold. Returning
  `None` declines the event so ordinary `PointDrag`, `on_press`, and
  `on_context_menu` routing proceeds.
- **Release and cancellation:** A `PointerPhase::Up` matching the captured
  button completes and releases the capture. On the native host,
  `PointerRoute::note_raw_handled` also suppresses legacy `PointerUp` fallback
  for a consumed primary press even if the capture is cancelled mid-drag. If
  the captured node is removed, changes role, becomes disabled, leaves the
  active scope, or receives `PointerPhase::Cancel`, the runtime dispatches
  `PointerPhase::Cancel` to the handler and clears the capture.

### Modifier changes under a still pointer (`View::on_modifiers_change`)

`View::on_pointer_input` runs only for
pointer events. This handler also runs when a modifier key goes down or up
while the pointer does not move.

```rust,ignore
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct PointerModifiers {
    /// Logical window coordinates. `None`: the pointer left the node.
    pub position: Option<(f32, f32)>,
    /// The node's unclipped logical bounds.
    pub bounds: Rect,
    pub modifiers: Modifiers,
}

impl<M> View<M> {
    pub fn on_modifiers_change(
        self,
        handler: impl Fn(PointerModifiers) -> Option<M> + 'static,
    ) -> Self;
}

impl<A: Application> Runtime<A> {
    /// The host's current modifier keys. Hosts call it on each change.
    pub fn dispatch_modifiers(&mut self, modifiers: Modifiers) -> Result<bool, AppError>;
}
```

The handler is on a node, not on `Application`. A node handler knows its
bounds, follows modal scope and hit testing like `on_pointer_input`, and
needs no node lookup in the application. All names are new, so existing
matches and struct literals still compile.

**When it runs**

- The keys differ from the last `dispatch_modifiers` call, and the pointer
  is over the node or one of its children. The same state twice does nothing.
- Only one node gets the call: the topmost one under the pointer with this
  handler. Another node painted over it hides it. Returning `None` does not
  pass the call to a node below.
- The pointer leaves the node, for another node or out of the window. The
  call has `position: None`, with or without held keys. Give the node a
  stable ID; without one there is no leave call.
- The window or the app loses focus (`Event::Blur`) while a key is held. The
  node under the pointer gets empty `modifiers` once. The runtime then holds
  no key, so a key released in another window leaves nothing behind.

**When it does not run**

- The pointer is outside the window or over no such node.
- The node is disabled or outside the active modal scope. A node that a modal
  covers gets the leave call. A removed node gets no call.
- Touch only: there is no pointer position.
- After a resize or scale change, until the pointer moves.

The runtime checks for a leave on pointer events and modifier changes, not on
a rebuild alone. A rebuild drops the layout until the next frame. A modifier
change in that time goes to the node that the last pointer event found.

**Related behavior**

- Entry with a key already held makes no call. Read `PointerInput::modifiers`
  on the first move. A change that no node received still counts as the last
  state.
- During a raw pointer capture, the captured node gets the calls, also with
  the pointer outside its bounds. If it has no handler, its nearest ancestor
  with one gets them. Other nodes get no call, as they get no pointer events.
  A leave waits for the release.
- After a focus loss, a native window can get the keys again only with the
  first pointer move or key (macOS). The move carries them in
  `PointerInput::modifiers`.
- After the handler's message updates the view, the native host reads
  `View::cursor` again, with no pointer movement.
- Key handlers, shortcuts, text input and IME do not change. Traces and
  replay do not record this call.

**Web canvas host.** When the browser window loses the focus, the host
sends `Event::Blur`, as before. When the page is hidden, or the canvas loses
the focus with the window, it releases the keys only: text focus, composition
and menus stay. Focus that moves inside the page is no loss.

AltGr is not a fifth key. On Windows, the native host and Firefox report it
as Control and Alt (MDN); Chrome on Windows was not checked.

The browser reports keys only while the page has focus
on Surface (canvas, text field or accessibility tree). It can also report
them with a pointer event, so a node can get a call on entry. The web canvas
host sends no raw pointer input and does not apply `View::cursor` today, so the
first-move rule and the cursor refresh are native only. See issue
#500.

**Headless.** Send a pointer move, then the keys, on a rendered runtime
(`Driver::runtime_mut` gives the same one):

```rust,ignore
runtime.dispatch_pointer_input(move_over_link)?;
runtime.dispatch_modifiers(Modifiers { meta: true, ..Default::default() })?;
```

**Example: underline a link while Command is held**

```rust,ignore
// In `view`: `link` has a stable ID. `model.hot` decides the underline.
let mut link = View::new(link_node(model.hot))
    .on_modifiers_change(|input| {
        let hot = input.position.is_some() && input.modifiers.meta;
        Some(Message::LinkHot(hot))
    })
    .on_pointer_input(|input| {
        (input.phase == PointerPhase::Move)
            .then(|| Message::LinkHot(input.modifiers.meta))
    });
if model.hot {
    link = link.cursor(CursorStyle::Pointer);
}
```

The leave call sets `hot` to `false`.

### Text that is being composed (`View::on_composition`)

`on_input` has confirmed text only. A text input with `on_composition` also
tells the application the text that an input method composes and its marked
range, and `None` when the composition ends. See
[Composed text](text-input.md#composed-text-viewon_composition).

### Programmatic caret and selection (`Queue`)

Controlled `TextInput` fields can request caret or selection updates through
`Queue`:

- `Queue::set_text_selection(id, anchor, cursor)` sets the selection (or caret
  when `anchor == cursor`) in UTF-8 byte offsets, clamped to valid grapheme
  boundaries and text length.
- `Queue::move_caret_to_end(id)` collapses the selection to the end of the
  field's text (for example after programmatic autocomplete).

Requests are queued and applied via `apply_text_selection_requests` after the
view rebuild (so controlled value updates from `update` sync into `TextEditor`
first), or before the next input or `render`. Requests are ignored if the target
editor is missing or currently in an active IME composition. Applying a request
clears manual vertical scroll state and, when focused, resets cached IME area
and reveals the caret in multiline viewports.

### Dynamic window titles and `WakeDelivery` coalescing

- **Window title sync:** The native host tracks the last applied title and
  checks `Application::title()` after input dispatch and after
  `Application::wake()`, calling `window.set_title` whenever the title string
  changes.
- **Runloop wake flood prevention (`WakeDelivery`):** When
  `Application::wake_on_redraw` is enabled, `WakeDelivery` (`receive_with`,
  `poll_with`, `take_for_redraw_with`) keeps `WakeHandle` armed while a wake is
  deferred (`WakeMode::NextFrame` or `WakeMode::Limited`). `WakeHandle::acknowledge()`
  is called only immediately before `Application::wake()` runs (`RunNow`,
  `WakePoll::Run`, or `take_for_redraw_with`). Because `WakeHandle::wake()`
  skips `EventLoopProxy::send_event` while armed, background threads cannot
  flood the OS event loop while waiting for the next frame or the hidden-window
  `~60 Hz` (`HIDDEN_WAKE_INTERVAL_MS`) deadline.

### Late frames (`HostConfig::with_late_frames`)

A native application can be told when a frame was shown late, or is still not
shown after 1 s, and what it waited for:

```rust
let config = HostConfig::new(Options::default()).with_late_frames(
    Duration::from_millis(100),
    move |late: LateFrame| {
        // Send it to another thread. Do not write a file here.
        let _ = records.send(late);
    },
);
```

- `presented` is `None` in the report after 1 s. One more report follows when the
  frame is shown. Both have the same `wanted`. The second one does not come when
  the window was hidden or the Mac slept in between, so do not wait for it.
- The report after 1 s needs a free window's thread. While that thread is blocked,
  nothing is reported. A frame that was wanted meanwhile is reported when it is
  shown. Watch the thread itself in the application.
- A thread that does not get the CPU makes each time longer. A long `gpu` or
  `drawable` alone does not prove that the GPU or the display was late.
- `gpu`, `drawable`, `drawable_call`, `configure` and `draw` are times. `skipped`
  and `configured` are counts.
- The callback runs on the window's thread and must return quickly. It must be
  `Send`, so it cannot hold an `Rc`: `HostConfig` stays `Send` and `Sync` on Linux
  and Windows.
- `LateFrame` is `#[non_exhaustive]`: more fields can follow.
- The method and the type do not exist on `wasm32`. The browser paces the frames
  there. Put the call behind `#[cfg(not(target_arch = "wasm32"))]` in code for
  both.

What the times mean, when no report comes, and which clock is used:
[When a frame is late](architecture.md#when-a-frame-is-late).

## Runtime verification

`cargo xtask web e2e` builds the native and WASM gallery with
`devtools`, the compact example and jet-bridge at the revision pinned in
`Cargo.toml`. It then runs the bridge suites with the other browser suites:

```sh
cap cargo xtask web e2e bridge-native bridge-native-compact bridge-web
```

`SURFACE_CHROME` selects Chrome; otherwise a system install is used. The
web test serves `target/web/devtools/material-gallery`. `--bridge-web`
selects another built directory and `--jet-bridge` another binary.

The test creates its own window, browser, server and sessions. It checks
actual controlled Chinese input, saved state, slider snapping, disabled
controls, removed nodes, modal scope, Tab loops, restored focus and shared
CLI/MCP state. The native test checks authentication, file permissions and
normal descriptor cleanup. The web test checks WebGPU readiness, PNG
capture and actual browser exit. The suites live in
[`e2e/src/bridge.rs`](../e2e/src/bridge.rs).

`bridge-native-compact` runs the `compact` example, a small native
viewport, as an explicit focus-scrolling regression.
It requires the slider to start clipped. Tab must reach it and its new
geometry must be visible on both hosts. The fixture uses the same gallery
application and changes only its native viewport size.

Local macOS native and Chrome 157 WASM journeys pass. Linux and Windows
native runtime journeys remain unrun. Semantic Chinese fill is not a
test of OS IME candidate windows. Physical native Zhuyin composition
remains unverified. The Material catalog is still incomplete.
