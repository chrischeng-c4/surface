# Architecture

## From state to a frame

`UI = f(state)` describes the declarative view. A frame also depends on
focus, scrolling, editing, viewport, fonts and time. The app can receive
several messages before one rebuild. A resize or wake can request a rebuild
with no messages. Keep the app's view safe to run again.

The native window and WebGPU canvas follow the same path. Arrows show
data flow. The host supplies the viewport and clock, then presents the frame.

```mermaid
flowchart LR
    E[Input or wake] --> Q[Queue and Application]
    Q --> V[View]
    V --> B[Candidate DOM and bindings]
    B -->|validated| R[Runtime]
    R --> L[Layout and interaction]
    L --> D[ExtendedDisplayList]
    D --> G[surface-wgpu]
    G --> N[Native window]
    G --> W[WebGPU canvas]
    L -. geometry changed .-> Q
```

Module ownership in [surface-app](../crates/surface-app/src):

- `application.rs` defines host events and callbacks. `queue.rs` keeps
  messages, close requests, scrolling and focus requests in named channels.
- `view.rs` and its child modules describe nodes, gestures, text input,
  keyboard navigation and modal layers. `view/binding.rs` prepares a fresh
  MicroDom and bindings. A rejected candidate leaves the installed tree alive.
- `View::lifetime` returns a non-owning observer. The marker passes to the
  installed binding. Hosts can release old reactive scopes after the last
  binding goes away without taking over a paint callback.
- `runtime.rs` drains messages and installs prepared views.
  `runtime/dispatch.rs` handles input. `runtime/render.rs` settles geometry
  and builds the display list. A geometry hook can request another frame.
  The runtime reports host preferences through the application contract.
  It advances touch momentum before layout and applies overscroll to the
  paint group using the current frame's bounds.

The optional `ui-runtime` owns component hooks. `surface-element` converts
its snapshots to views. Applications can also implement `Application`
directly. HTML consumers use `surface-material-html` and the shared tokens.
The browser lays out the resulting native HTML controls.

For command menus with a separate trigger, keep the original `MenuAnchor`
through rendering. `Theme::command_menu_layout` and
`Theme::command_menu_overlay_with_typeahead_state` share the same
density-aware measurement and placement. A pointer context menu still
uses a point. Converting a trigger rectangle to a point changes the room
available for horizontal placement.

## Out-of-band updates and wake

Input is not the only source of change. Timers, workers and async results
also change state. Two paths cover them.

- **Same thread.** `Runtime::apply(message)` runs `update` and rebuilds.
  `Runtime::queue().post(message)` queues a message. A post made inside
  `update` runs after that `update` returns, in order. It never re-enters
  `update`. Equal messages do not coalesce; each post runs once.
- **Any thread.** `surface_platform::run_with_wake(options, |wake| ...)`
  hands the app a `WakeHandle`. It is `Clone + Send + Sync` and works on
  native and on the web, so
  `let f: Arc<dyn Fn() + Send + Sync> = Arc::new(move || wake.wake());`
  fits a worker callback. The handle carries no message. A wake calls
  `Application::wake(&mut self)` on the event loop thread; poll your worker
  there and drain everything that is ready. Many calls coalesce into one
  pending event, one `wake` call and one redraw. A call made while `wake`
  runs schedules one more, so the last call is never lost.
- **Headless run.** `run_headless_runtime` has no `WakeHandle` and no event
  loop. It calls `Runtime::wake` once before the frame of each devtools
  request, so a snapshot or screenshot shows what other threads produced
  before the request. Nothing runs between requests: a worker must not wait
  for a wake to go on, and `Application::wake` must accept a call with no
  new work. The limit for a hidden window does not apply.

## Window close

On native desktop a close request no longer exits the loop at once. The host
calls `Runtime::request_close`, which calls `Application::close_requested`
once. It returns `CloseDecision::Allow` (the default, so old apps behave as
before) or `CloseDecision::Cancel`. After a cancel the window and the app
state stay, and later events run. The app can close later, for example after
a "discard and close" choice, with `Queue::close()` from `update` or `wake`.
That command skips the hook, and from inside `close_requested` it takes
effect at once. The host checks it in `about_to_wait`, so every path that
runs `update` (input, wake, bridge, cut) is covered, and then ends the event
loop. A close request that arrives after the loop began to exit is ignored. The loop returns normally from
`run_with_wake`, so the app state is dropped by `Drop` and
`std::process::exit` is not used. The host drops the GPU and the window
first, then the app state, so cleanup in `Drop` does not run behind a frozen
window. A caller of `run_runtime` that keeps its own `Rc<RefCell<Runtime>>`
clone delays the app drop until that clone is gone. The web host has no window close and does not use this path.

On macOS, `surface-platform` always rewires the default App menu Quit item
(`Cmd+Q` and App menu Quit) so those exits route through
`Application::close_requested` (honoring `CloseDecision::Cancel`), then exit
the event loop normally and run `Application::drop`. Paths that reach AppKit
`NSApplication terminate:` directly without going through the menu item (system
logout, shutdown, Dock Quit), as well as `SIGTERM`, `SIGHUP`, `SIGKILL`, and
crashes, still bypass `close_requested` and `Drop` because winit 0.30.13's app
delegate does not expose `applicationShouldTerminate:` or an
`applicationWillTerminate:` hook.

## App key handler

`View::on_key(|press| ...)` lets an app see a key press in the focused
node, for example a chat field (#103). A `KeyPress` holds a Surface `Key`
and `Modifiers` (`shift`, `control`, `alt` for Option, `meta` for Command).
The hosts map winit and DOM keys to these types inside `surface-platform`
(`key_route.rs`); no platform type leaves it. `Key` is `non_exhaustive`.

- **Function keys and Insert.** `Key::F1` to `Key::F12` and `Key::Insert`
  reach the handler on both hosts. The system can keep a function key, for
  example as a media key on macOS. On the web the handler runs during the
  DOM keydown, so a function key that it takes does not also reach the
  browser, and one that it leaves keeps the browser action. Devtools
  semantic keys have no function keys; a test calls `Runtime::key`.
- **Option as Meta (native macOS only).** By default Option types special
  characters, so Option+b reaches the handler as `"∫"` with `alt`.
  `HostConfig::with_option_as_meta` treats both Option keys as Meta, and
  `HostConfig::with_left_option_as_meta` treats only the left Option key as
  Meta while keeping the right Option key on the macOS layout for accented and
  special characters. When active for the pressed Option key, Option+b gives
  `Character("b")` with `alt` and types no character into a field.
- **Control chords under a non-Latin input source (native macOS).** The
  Zhuyin layout gives `"ㄏ"` for the C key, also with Control. The handler
  gets the printable ASCII character of the last used ASCII-capable layout:
  `"c"`, or `"["` for Control+[. Chords with Option as Meta do the same.
  Latin layouts keep their own characters. Control+Alt is AltGr on some
  platforms and is not translated. Other platforms and the web do not
  translate.

- **Order.** The handler runs first, before the field's own key handling
  (newline, Activate, Escape, caret moves, Tab, shortcuts). It returns
  `Some(message)` to consume the press: the field does not see it and
  `message` runs. `None` passes the press to the field unchanged.
- **Menu case.** A slash menu that is open while the field keeps focus is
  app state. The field's handler reads it and consumes ArrowUp, ArrowDown,
  Enter and Escape; the field value, the caret and a `modal` panel do not see
  them. When the menu is closed, the handler passes these keys.
- **Composition.** The handler is not called during an IME composition.
  The composition owns the key, and Enter commits the candidate; it never
  becomes "send". The runtime checks its own editor state, and the host
  adds its platform state: the native IME snapshot, the DOM composition
  flags, and `keyCode` 229, which Safari sends for the Enter that commits
  after `compositionend`.
- **Defaults.** `KeyPress::text_action()` maps Enter with no modifier to
  `TextAction::Submit` and Shift+Enter to `TextAction::NewLine`. Apps may
  use it or read the raw key.
- **No handler.** The host path is the same as before. Enter inserts a
  newline in a multiline field and activates elsewhere.

## Key order without a window

`Runtime::key_stroke(&stroke, ascii)` in `surface-app` holds the order of
the native host, so a test without a window gets the same result:

1. A composition in the focused field owns the key.
2. `Runtime::key`, the handler of the focused node.
3. `Runtime::shortcut`, the app shortcuts (not on `wasm32`).
4. The default action of the field or the focused control.

A `KeyStroke` holds the logical `Key`, the text that the press types, the
modifiers, the repeat flag and Option-as-Meta. Build it with
`KeyStroke::new` or from a `KeyPress`. Set the text with `with_text`; a
press without it types nothing. `ascii` returns the key of the same physical
press on an ASCII-capable layout, and is called only when a chord needs it.

Steps 1 to 3 run inside the call. The `KeyOutcome` says what is left:

```rust
match runtime.key_stroke(&stroke, || None)? {
    KeyOutcome::Dispatch(event) => { runtime.dispatch(event)?; }
    KeyOutcome::Copy | KeyOutcome::Cut => { /* selected_text, cut_selection */ }
    KeyOutcome::Paste => { /* dispatch Event::Text */ }
    KeyOutcome::Composing | KeyOutcome::Consumed | KeyOutcome::Unused => {}
}
```

Call `Runtime::key_released` when a key goes up. Hosts that need to report
an activation error can call `Runtime::try_release_key` instead. Space
activates on release only if the control still has focus in the same scope.

The hosts map their platform keys in `surface-platform`, `key_route.rs`.
The winit path (`native_key`) calls `key_stroke`; `key_input` applies the
outcome and owns the clipboard. The web textarea and embedded paths run the
composition check and `Runtime::key`, then the browser's own field handling
(`web_key`).
Real-device IME evidence (macOS Zhuyin and Cangjie) is tracked in #48.

`NodeId` is an arena index for the current tree. It is not durable identity.
Use a stable ID for an interactive node. Duplicate IDs return `DomError`.
Focus and pending pointer presses store stable IDs. Disabling a container
also disables its descendants. Text input is controlled by application
state. It must return the current value on each view call.

## MicroDOM and geometry

`MicroDom` stores node records in one `Vec`. Parent, first-child,
last-child, and next-sibling links are typed indices. Stable IDs and
role/name selectors have deterministic indexes. Snapshots contain semantic
data and styles, with no closures or platform handles. Schema version 1 is
separate from the pre-existing `SurfaceSnapshot` schema. `MicroDom::from_snapshot` rebuilds a tree from a snapshot and returns `DomError` for a bad version, a duplicate ID or broken links.

`Runtime::snapshot()` adds current interaction and editor state, with
matching layout when available. `Runtime::export_dom()` serializes it as
versioned JSON. See [DOM export](dom-export.md).

`LayoutEngine` retains a Taffy tree. With unchanged topology it updates only
changed layout inputs and text contexts. Taffy caches the measurements.
A topology change rebuilds that layout tree. This is not a keyed Virtual
DOM diff. Text measurement and paint use the same font system and width.
Coordinates use logical pixels. Only the host converts them to device
pixels.

During a single `LayoutEngine::compute`, the engine remembers the measured size
for each text, wrapped-text, and span node and width limit (issue 683). Every
remembered size is cleared when `compute` finishes (including on error) and only
the backing `Vec` buffers are kept, while Taffy still keeps the sizes of
unchanged nodes between frames as before. `MeasuredGroupLayout` nodes are left
out because their trait contract does not guarantee that `measure` depends only
on the children, the available width, and the measurer. Within one `compute`,
the `TextMeasurer` must return the same answer for the same input. The cache
uses 4 bytes per node plus 20 bytes per distinct `(node, width)` pair measured
in that call.

`ComputedDom` holds absolute bounds and ancestor clips. Scroll offsets
shift descendants. Stable sibling sorting by `z_index` defines paint order.
Fixed layers use viewport coordinates and escape ancestor clips and scroll.
They paint after flow content, ordered by `z_index`.
Hit testing walks that order backwards and checks bounds, clipping, and
enabled control roles. This supports the current layout model; it is not
the full CSS stacking-context model. `ComputedDom::changed_since` lists the nodes whose bounds or clip differ from an earlier frame.

The display list contains ordered rounded quads, borders and text. It has no wgpu
types. The backend preserves order when mixing text and rectangles.
There is no incremental GPU damage optimization yet; each dirty frame
paints a full display list. `DisplayList::damage` returns the visible rectangles of the ops that differ from an earlier list.

## Platform boundary

`surface-platform` owns winit windows, a browser canvas, GPU initialization,
resize, scale changes, and device surface recovery. It translates native
and web events into the same `surface_app::Event` values.

`surface-wgpu` owns the device, queue, shaders, font database, glyph atlas,
and text renderers. It supports native and WebGPU adapters through wgpu.
Its default font database contains bundled Tuffy and Noto Sans CJK TC. The
browser build bundles a Big5-common subset of the CJK font; see
`docs/web-font.md`. Call `TextSystem::add_font` before the first render for
other script coverage.

An application registers its own fonts on the host. Pass the bytes of each
font file to `HostConfig::with_font` and start the app with
`run_with_host_config`. The native and the web host add the fonts to the
renderer's text system before the first frame. The headless host takes the
same bytes through `run_headless_runtime_with_fonts`. Text selects a
registered font with `Style::font_family(FontFamily::Named(..))` and the
family name that the font file declares. Layout and painting read the same
text system, so they use the same face.

`mount` takes the same config. Each app has its own fonts: a second app on
the page, or an app mounted again after an unmount, needs its own
`with_font` calls.

```rust
let config = HostConfig::new(Options::default())
    .with_font(include_bytes!("../assets/MyMono-Regular.ttf").to_vec())
    .with_font(include_bytes!("../assets/MyMono-Bold.ttf").to_vec());
surface_platform::run_with_host_config(config, |_, _| build_runtime())
```

Surface loads no system fonts and bundles no monospace face. A family name
that no registered face carries shapes like the default family.
The editor and renderer share shaped caret and selection geometry.
See [text input](text-input.md) for the tested input paths and remaining gates.

### Fallback skipping for CJK characters

When an application adds symbol or emoji faces alongside a Latin primary face,
each Chinese character would otherwise be shaped in full by every fallback face
before reaching the CJK face (issue 678). In the local `cosmic-text`
(`shape_run`), when every character in the missing clusters is in a safe CJK
set that the shaper cannot synthesize from decomposed parts, a fallback face
whose character map has none of those characters is skipped without shaping:

- **Included:** Han unified ideographs (`U+3400–U+4DBF`, `U+4E00–U+9FFF`,
  `U+20000–U+2EE5F`, `U+30000–U+323AF`), unvoiced Hiragana and Katakana
  (including phonetic extensions and halfwidth Katakana), and in left-to-right
  runs fullwidth forms (`U+FF01–U+FF60`, `U+FFE0–U+FFE6`) and non-combining CJK
  punctuation (`U+3001–U+3029`, `U+3030–U+303F`, `U+FE30–U+FE4F`,
  `U+FE50–U+FE6B`).
- **Excluded:** CJK compatibility ideographs, voiced/semi-voiced Kana, and
  Hangul syllables (all have canonical or Hangul-shaper decompositions that a
  face can draw from parts not in its map for the precomposed codepoint),
  ideographic space `U+3000`, combining marks, variation selectors (such as
  IVS or `U+FE0F` after a Han character), and fullwidth forms and CJK
  punctuation in right-to-left runs.

### Shaped text cache

`TextSystem` in `surface-wgpu` separates measured sizes, shaped lines, and
laid-out buffers so a text is shaped once per style and laid out again only for
a new width or alignment (issue 685). Painting, caret geometry, selection, and
hit testing reuse the same shaped lines that layout produced.

- **Sizes.** Plain text and styled spans each have a small size cache keyed by
  text (or spans) and style, with no width or alignment. Each entry stores the
  unbounded size, `no_wrap_width` (the largest prefix width across paragraphs),
  and up to 8 narrow-width sizes. Keys share `Arc<str>` (plain) or
  `Arc<[CachedSpan]>` (spans) with the other caches. When a width limit is at
  least `no_wrap_width`, measurement returns the unbounded size without running
  line layout. This shortcut stays inside `TextSystem` and does not apply to
  `TextWrap` text.
- **Shaped lines.** Keyed by text (or spans) and style, holding trimmed
  `Arc<ShapeLine>` paragraphs. Needed only for a new narrow width or the first
  paint.
- **Laid-out buffers.** Keyed by text (or spans), style, width, alignment, and
  (for spans) default color, returned as immutable `Arc<Buffer>` without
  shaping spans or scratch memory. A cold `measure_text` miss also populates
  the plain laid-out buffer for its measured width with `alignment = None`, so
  an immediate first paint after layout or an edit hits `layout_cache`. For
  plain LTR text (`!has_rtl`) with `alignment = None`, any width at least
  `no_wrap_width` shares the `width = None` laid-out buffer to avoid duplicate
  entries on nested flex layouts. Warm width probes never build a laid-out
  buffer, keeping resize and drag fast. `measure_spans` still does not build a
  `Buffer` because it has no default color.
- **Wrapped text.** `WrappedCache` keeps finished `TextWrap::words()` buffers
  and a bounded cache of paragraph advances and `Arc<ShapeLine>`s keyed by
  `(text, style)`. Aligned wrapped buffers share the base buffer's
  `Arc<ShapeLine>`s.
- **Eviction.** Lookups hash borrowed inputs with a fast non-cryptographic
  64-bit word-wise hash (deriving `layout_hash` from `shaped_hash` so text is
  hashed once, and reusing `PlainStyleRef` inside `buffer_with_alignment`),
  index the main `HashMap<u64, usize>` with a fast 3-op bit mix over that
  precomputed 64-bit hash rather than re-hashing it through SipHash (still
  verifying full key equality via `CacheKey::matches` on every hit so
  collisions never return a wrong entry),
  and check the main hash table before the disjoint large pool, with no
  allocation on a hit. Each main pool evicts in O(1) by 2-random recency
  sampling (pick two slots, drop the older `last_used`), avoiding full-cache
  thrashing just past the limit. Entries larger than the per-entry threshold
  go into a separate byte-budgeted large pool so long texts do not push out
  normal UI labels. Each large pool tracks its own per-pool access counter
  (`oversized_tick`, unaffected by small main-pool lookups) and uses aging-MRU
  eviction on overflow: if the oldest entry has not been used for more than
  `2 * pool_len` large-pool accesses (stale from a previous working set), it
  is evicted oldest-first (LRU) so a new working set that fits in the pool
  converges to full hits. Otherwise (all entries are actively cycling), the
  single most recently used entry is protected and the second newest is
  evicted to avoid the 100%-miss cliff of strict LRU on cyclic scans.
- **Limits.** The sum of all heap-byte limits below is **107 MiB** in the worst
  case (plus 256 KiB of text bytes for wrapped lines). A normal window uses
  only the main pools and stays at a few MiB. Plain shaped lines and plain
  laid-out buffers **share** a single **40 MiB** large-pool budget (and styled
  span shaped lines and span laid-out buffers share their own **40 MiB**
  large-pool budget). When a pair exceeds 40 MiB, the other cache in the pair
  evicts first via aging-MRU so single-width painting can keep up to 40 MiB of
  laid-out buffers (over twenty 20,000-character Chinese texts) without being
  crowded out by duplicate shaped lines, while multi-width layouts can use the
  full 40 MiB for shaped lines. The 40 MiB cap is the retained limit at the
  end of each paired cache operation, not a peak bound during temporary
  construction. Plain text and styled spans never evict each other.

| Cache | Main entries | Main bytes | Large over | Large bytes |
| --- | ---: | ---: | ---: | ---: |
| Plain sizes | 8,192 | 4 MiB | 256 KiB | 1 MiB |
| Span sizes | 2,048 | 2 MiB | 256 KiB | 1 MiB |
| Plain shaped lines | 4,096 | 8 MiB | 512 KiB | 40 MiB (shared*) |
| Plain laid-out buffers | 2,048 | 4 MiB | 256 KiB | 40 MiB (shared*) |
| Span shaped lines | 1,024 | 2 MiB | 512 KiB | 40 MiB (shared*) |
| Span laid-out buffers | 1,024 | 2 MiB | 256 KiB | 40 MiB (shared*) |
| Wrapped paragraph advances | 512 | 2 MiB | 256 KiB | 1 MiB |
| Wrapped painted lines | 512 | 256 KiB* | — | — |

*(Each `(shaped, laid-out)` pair shares one 40 MiB large-pool cap, so the
combined heap limit stays 107 MiB.)*

- **Exceptions to the byte limits:**
  - **Large-pool idle expiry / one huge text:** At most one entry larger than a
    cache's large-pool limit may stay while it is used (evicting other
    large-pool entries, never the main pool). For shaped and laid-out caches,
    idle expiry reuses the `24 MiB` (shaped) and `16 MiB` (laid-out)
    thresholds: when a large pool exceeds its threshold and every entry in it
    has been unused for 4,096 `TextSystem` lookups, those entries are cleared.
    Other caches expire their over-budget entry after 4,096 idle lookups.
  - **Wrapped painted lines (`*`):** This cache counts only the text bytes
    (256 KiB) and always keeps at least two entries (for the measure and paint
    of one long text), not the heap bytes of its buffers; 600 paragraphs of
    3,000 characters keep about 25 MiB.
- **Font invalidation.** `add_font`, `add_shared_font`, and `add_font_file`
  clear every text cache and advance `font_set`. (`with_cjk_font` creates a
  fresh `TextSystem` with empty caches.)

### Expanded state

A node says whether the part that it opens is open:

| Builder | Role | The node opens | Popup |
| --- | --- | --- | --- |
| `disclosure_expanded` | `Button`, `MenuItem` | A part of the same view | none |
| `menu_expanded` | `Button` | A menu | menu |
| `submenu_expanded` | `MenuItem` | A child menu | menu |

`Node::expanded_state` reads the state and `Node::has_menu_popup` the popup.
`disclosure_expanded` and `menu_expanded` clear the state on every other
role. `submenu_expanded` leaves another role as it is.

The browser host writes `aria-expanded`, and `aria-haspopup="menu"` only for
a node that opens a menu.

The macOS bridge (`third-party/accesskit-macos`) answers `AXExpanded`. It is
built only with the feature `macos-accessibility` of `surface-platform`, which is
off by default. When the state of a node changes, it posts `AXExpandedChanged`
once, on that node.
A button and a menu item get the same notification. A state that is added or
removed counts as a change. An update without a change posts nothing, and
neither does a node that appears with a state.

Source of the name, read in the macOS 27.3 SDK on 2026-12-24:

- `HIServices/AXWebConstants.h` defines `kAXExpandedChangedNotification` as
  `AXExpandedChanged`. It names no role. The header says that its constants
  are specific to web content. Surface already posts one of them for the
  current page, `AXCurrentStateChanged`.
- AppKit (`NSAccessibilityConstants.h`) has no constant of its own for a
  button or a menu item. It has only `NSAccessibilityRowExpandedNotification`
  and `NSAccessibilityRowCollapsedNotification`. `AXNotificationConstants.h`
  defines these two for a row in an outline. `NSAccessibility.h` says that
  macOS looks for their observers on the parent of the row. They are wrong for
  a button or a menu item. Surface has no row with an expanded state.
- WebKit ([`handleAriaExpandedChange`](https://github.com/WebKit/WebKit/blob/61d2355bf73423ed87f75d1d1ba6375eb7939e5d/Source/WebCore/accessibility/AXObjectCache.cpp#L4463))
  and Chromium ([`browser_accessibility_manager_mac.mm`](https://github.com/chromium/chromium/blob/aeab66a5ae52180fed801f26fb2fd15d7b092373/ui/accessibility/platform/browser_accessibility_manager_mac.mm#L209))
  make the same choice: the row notifications for a row and a tree item,
  `AXExpandedChanged` for every other role.

The header does not say what VoiceOver speaks. Only a check by hand with
VoiceOver shows that.

### GPU buffers between frames

A normal frame creates no GPU buffer. Creating a buffer is a call into the
driver. When the GPU is busy that call can wait, and it runs on the thread
that also takes the keys.

The renderer keeps one target buffer for each use: quad vertices, path
instances, one point buffer for each batch of 256 paths, raster instances,
and the instances of isolated groups. Text renderers keep one vertex buffer
each. No two uses in a frame share a buffer, so a later upload cannot change
what an earlier pass reads.

`Queue::write_buffer` is not used for these uploads. In wgpu 24 it creates a
staging buffer on every call. The renderer instead collects the bytes of the
frame, writes them into one staging buffer, and records
`copy_buffer_to_buffer` for each target before the first pass:

- A staging buffer is used again only after the GPU is done with the frame
  that used it. So a frame in flight is never overwritten.
- The renderer never waits for a staging buffer. When all of them are busy it
  creates one, and that call can itself wait in the driver.
- So the second of two identical frames creates a staging buffer when the
  first is still in flight. Once the ring holds as many buffers as there are
  frames in flight, a frame of the same size creates none. A host with a
  swapchain has a small, limited number of frames in flight.
- The vendored glyphon has `TextRenderer::prepare_with_upload`, so text
  vertices and new glyphs go the same way.
- A frame that fails before its submit leaves no buffer data behind. Its new
  glyphs are kept, see below.

A buffer grows when a frame needs more. The new size is the next power of
two, limited by the device's largest buffer. Target and text vertex buffers
never shrink. Staging buffers are released in two cases:

- A frame needs a larger one than any free one. The free ones are released.
- More than three are free, after a burst of frames. The three largest stay.

All are freed with the renderer. Sizes and offsets are multiples of 4
(`COPY_BUFFER_ALIGNMENT`).

The vertex and instance data and the new glyphs of one frame share one staging
buffer. Glyphs kept from a frame that failed count too. So their
total must not be larger than the device's largest buffer (`max_buffer_size`,
256 MiB with the default limits). A larger total is a wgpu validation error.
The copy is not split, because no frame comes near this size.

`Renderer::gpu_buffers_created` counts the buffers that frames made: target,
staging and text vertex buffers. It does not see allocations inside wgpu, such
as the staging buffer of each `write_texture` call for a new image. It does not
count the texture and readback buffer of `capture`. The tests also read the
buffer counter of wgpu (`counters`, a test-only feature). It sees every buffer.

A frame can still create other things:

- A raster image over the cache limit is uploaded again in each frame.
- A new image, a larger glyph atlas and a new surface size for isolated groups
  create textures.
- A change of the surface size writes glyphon's viewport with
  `write_buffer`, once.
- Command encoders and command buffers are new in each frame. wgpu owns
  them.

### New glyphs and the glyph atlas

`Queue::write_texture` creates a staging buffer on every call, like
`write_buffer`. Text with many new characters, such as Chinese, would make one
driver call for each of them (issue 586). So new glyphs use the staging buffer
of the frame, with one `copy_buffer_to_texture` for each glyph. A frame with 50
new glyphs fills one staging buffer, the same one that carries the vertices.

- Each row of a glyph takes a multiple of 256 bytes in the staging buffer
  (`COPY_BYTES_PER_ROW_ALIGNMENT`). Each glyph starts at a multiple of 512
  bytes. Direct3D 12 needs that start, and wgpu 24 does not check it. A glyph of
  28 by 28 pixels takes 7 KiB, and 50 of them about 350 KiB.
- The atlas remembers a glyph as soon as it is prepared. So a frame that fails
  before its submit keeps its glyph copies, and the next frame records them.
  Without this the glyph would stay empty.
- Copies are recorded in the order in which they were made, before the first
  pass. So a glyph that takes the place of an older one is written last.

There is one atlas for masks (1 byte for each pixel) and one for color glyphs
(4 bytes). Each starts at 256 by 256 pixels. An atlas first takes the place of
glyphs that the frame does not use. It grows only when the glyphs of one frame
do not fit. Then both sides double, so it has room for four times as many
glyphs. It never shrinks. The limit is the largest texture of the adapter
(`max_texture_dimension_2d`). With a limit of 8192 it can grow 5 times in the
life of a renderer, and with 16384 it can grow 6 times. It can grow more than
once in one frame.

Growth creates a texture, a view and a bind group. The GPU copies the old atlas
to the same place in the new one (`copy_texture_to_texture`). No glyph is
rasterized or uploaded again.

A frame with very many new glyphs leaves a large staging buffer, and the
renderer keeps it with the memory that collects the bytes. For example, 1000
glyphs of 56 by 56 pixels take about 14 MB, so the buffer has 16 MiB. Later
small frames use it again.

### When the surface is configured

`Surface::configure` sets the size of the drawables. In wgpu 24 it waits on
native until the device is idle. In a browser it sets the size of the canvas and
clears it at once. So the host configures only inside a redraw, right
before it gets the drawable (issue 587):

- An event for a new window size only asks for a redraw. The redraw reads the
  newest size. Many size events before one frame give one configure, with the
  last size.
- A size that equals the configured one gives no configure.
- `Lost` or `Outdated` means that the surface must be configured again. The same
  redraw does that, asks for a drawable once more and draws when it gets one. If
  not, a later redraw draws. While a frame is
  still in flight, the redraw is skipped and a later one configures, as for a
  new size. Windows does not skip it and waits for the GPU.
- In a browser the host changes the size of the canvas nowhere else. When the
  page sets its `width` or `height`, the next redraw configures again. A frame
  for another size would stay black.
- One redraw configures at most once. When the new drawable is outdated too,
  the host asks for the next redraw.
- Between the size event and the redraw the old picture stays, scaled by the
  system or the browser.

### When the GPU is late

On native, the window thread does not send a new frame while 2 frames are not
done. It skips the GPU work and handles the next event.

- A frame is in flight from its `present` until the callback of
  `Queue::on_submitted_work_done` runs.
- The limit is 2. A surface keeps 3 drawables at most (wgpu's default frame
  latency is 2), so one can be on screen while 2 are in flight. With a limit
  of 1 the CPU and the GPU could not work at the same time.
- A redraw still runs layout, the title, the IME caret, the cursor and the
  accessibility tree. So input meets the geometry of the current state. Only
  `get_current_texture`, render and present are skipped.
- A skipped frame stays needed. The next draw uses the newest state, so states
  in between are never drawn. Animations take their time from the clock.
- A change of the surface size waits for no frame in flight, because
  `Surface::configure` in wgpu 24 waits until the device is idle.
- In wgpu 24 the callback runs only inside `Device::poll` or `Queue::submit`.
  While a frame is skipped, the event loop wakes every 4 ms and calls
  `poll(Maintain::Poll)`. The callback then asks for one redraw. The window
  thread never calls `Maintain::Wait` for a frame.
- While no frame can be shown, at most about 60 redraws a second run without
  the GPU work, as for a hidden window. So an app with much output does not lay
  out each change. A frame that becomes possible is drawn at once.
- On Windows a change of the surface size waits for the GPU, as before. While
  the user drags an edge, Windows runs its own loop, and winit gives the host no
  turn to look again. An animation can stand still there while the GPU is late
  and the edge does not move.
- The web build does not count frames. The browser paces them.

### Waiting for a drawable

A frame that the GPU has finished can still hold its drawable: the display
shows it first. So the limit above does not stop `get_current_texture` from
blocking. On a 4K display at 30 Hz, an app that drew without a pause spent
about 71 % of its main thread there, with a GPU that was almost idle (issue
585). For a hidden or covered window or a sleeping display the wait can have no
end, because the Metal backend of wgpu 24 turns off the drawable timeout.

On macOS a small thread, `surface-acquire`, calls `get_current_texture`.

- A redraw asks it for a drawable first and waits at most 2 ms, once for each
  request. An idle window gets its drawable in that time.
- With no drawable by then, the whole redraw is put off: no held wake, no
  layout, no GPU work. The thread asks for one redraw when the drawable is
  there. That redraw draws the newest state. So an app that asks for more
  frames than the display shows does one layout for each shown frame, as
  before, and not one for each request.
- A change of the state drops the layout, and a redraw that is put off makes no
  new one. So input that arrives meanwhile first lays out the current state,
  also after a change of the window size. A quick tap whose press changes the
  state still finds its button, and an arrow key finds the next chip of a grid.
  This costs one layout for a change that is followed by input, and none
  without it.
- Typed text and the events of an input method make no layout. They need none,
  and a layout between the two events of one IME commit would end the
  composition early and lose the text.
- The action of a screen reader names a node of the last published tree. While a
  redraw is put off after a change, such an action is still rejected.
- After 100 ms without an answer, redraws run again without the GPU work, as
  for a late GPU and at the same pace. So the title, the held wakes and the
  accessibility tree go on while a display sleeps.
- There is one request at a time, and none without a redraw that needs it.
- While the thread waits, wgpu 24 holds the fence lock of the device and the
  lock of the layer. So the window thread submits nothing and does not
  configure the surface until the request is answered. A redraw needs the
  drawable first, so it follows this by itself. A change of the surface size
  waits for the answer, drops that drawable and then configures.
- The thread does not own the window. It asks for a redraw through the event
  loop, and its surface does not keep the window. So a request without an answer
  does not keep a closed window on screen while the app cleans up. The host
  drops its own reference to the surface after the window.
- A panic in the thread is raised again on the window thread.
- A drawable that nobody used is dropped before its surface. wgpu 24 panics
  otherwise.

Other native systems still call `get_current_texture` on the window thread. The
wait was not measured there.

What can still wait:

- At most 2 ms for a drawable, once for each redraw on macOS.
- `get_current_texture` on Windows and Linux.
- `Surface::configure` on Windows, for a new size and after a `Lost` or
  `Outdated` surface.
- A DevTools screenshot while the thread waits for a drawable.
- Submit, present and resource creation inside a driver call.
- DevTools screenshots render offscreen and wait for the GPU.

So this does not show that every input stall is gone. A late GPU was not
reproduced on a real device. The tests use a stand-in for the GPU and
for the display. One runs an event loop without a window on a stand-in display
with 30 frames a second, and compares the time that input waits with a loop
that waits for each drawable. A layer without a window always gives a drawable,
so a test without a window cannot show the wait for the display.

A GPU that never finishes a frame leaves the old picture on screen. Input is
still handled. There is no time limit. An application can ask to be told: see
[When a frame is late](#when-a-frame-is-late).

Another option is to render on a thread that owns the renderer and the
surface. It helps with every kind of GPU wait. It is not built: the display
list would be copied for each frame, `TextSystem` would need a lock or a
second copy of the fonts, resize and the macOS layer would have to stay in
step across two threads, and the web would keep a second path.

### When a frame is late

While the GPU or the display is late, the window goes on and the picture stands
still. `HostConfig::with_late_frames(limit, report)` tells the application, on
native hosts only (issue 614). `report` gets a `LateFrame`:

- When a frame is shown later than `limit` after it was wanted: one report, with
  `presented`. A frame that needed 1 s or more is always reported, also when
  `limit` is longer.
- When a frame is still not shown 1 s after it was wanted: one report without
  `presented`. It needs no event. When that frame comes, the report with
  `presented` follows.

The report without `presented` needs a turn of the event loop. While the window's
thread is blocked or busy, it comes later. When the frame is shown before the loop
turns, only the report with `presented` comes. A thread that never comes back
reports nothing. So no report does not prove that nothing stood still: the
application must watch its own thread too. On Windows the loop has no turn while
the user drags an edge.

A frame is wanted from the start of the first redraw that the picture on screen
does not have yet, before that redraw can be put off. It ends when `present()`
returned. Two times are outside of this:

- The time before the redraw, while the window's thread is busy. The application
  can measure its own thread.
- The time from `present()` to the light on the screen. wgpu 24 does not give it.

What the times say, and what they do not say. All of them are the time that
passed, not the work that was done. **A thread that does not get the CPU makes
each of them longer, and the report cannot show that.** So a long `gpu` or
`drawable` alone does not prove that the GPU or the display was late. Compare it
with the load of the computer.

- `gpu` is the time in which the frame limit held the frame: 2 frames were not
  done, or 1 before the surface is configured. It ends when the host sees that a
  frame is done. The host looks every 4 ms, and only while the window's thread
  runs. So a thread that was busy meanwhile, or did not get the CPU, makes this
  time longer than the work of the GPU was.
- `drawable` is the time in which a request for a drawable had no answer. On
  macOS the thread `surface-acquire` takes the time of the answer itself, so a
  busy window's thread does not make it longer. On other systems it is the time
  of `get_current_texture` on the window's thread. It does not say why there was
  no drawable. The display can still show the old ones, the GPU can still draw
  into them, the system can hold them back, or the thread did not get the CPU.
- `drawable_call` is the part of `drawable` inside `get_current_texture`. The rest
  is the time until the thread `surface-acquire` started the call. That part is
  not the display. The other way round it proves nothing: when both are about the
  same, the display can be late, or the thread did not get the CPU inside the
  call, also after the drawable was there. On other systems both are the same.
- `skipped` counts the redraws that ran layout and no GPU work, also those that
  got an error instead of a drawable and are tried again. A redraw that was put
  off did not run and is not counted. The redraw that shows the frame is not
  counted either.
- `configured` and `configure` say how often the surface was configured, for a
  new size or because it was lost or outdated, and how long that took on the
  window's thread. wgpu 24 waits in it until the device is idle. On Windows a late
  GPU can be in this time. On other systems the host configures only when no frame
  is in flight, so a long time here is not a late frame of the GPU.
- `draw` is the time to render, submit and present on the window's thread, with
  the update of a native layer. It is zero while the frame is not shown. It is
  not the time in which the GPU draws.
- All values count only from `wanted` on, also when a request was already open
  then. Several waits of one frame are added up. `gpu` can run at the same time as
  `drawable`, when the size changes while a request is open, and as `configure` on
  Windows. So the sum can be longer than the whole time.
- The rest of the time belongs to no field. Examples are the layout, a window's
  thread that is busy or without the CPU between two redraws, and the time from
  the answer of `surface-acquire` until the window's thread takes the drawable.

There is no report for a frame when the window was hidden, minimized or covered
at any time since the frame was wanted. The frame is forgotten then, and the next
redraw starts a new one. So the second report does not come when the window is
hidden after the first one.

No report reaches back over a sleep of a Mac. When the event loop turns after the
sleep and the window is visible, the measurement starts again at that time, with a
new `wanted`. So a picture that still does not move after the sleep is reported,
with the time since then only.

- On macOS the host reads the occlusion state of the `NSWindow`. It looks at the
  start of a redraw, before the event loop sleeps, and before a report. It also
  hears of each change. On other systems it knows only what winit tells, and a
  frame of a window that nobody sees can be reported: Windows says nothing about a
  covered window, and Wayland says nothing about a hidden, minimized or covered
  one.
- For a sleeping display the host relies on macOS to say that the window is not
  visible. This was not tested.
- The times come from `std::time::Instant`. On macOS this is
  `CLOCK_UPTIME_RAW`, which stands still while the Mac sleeps. The host compares
  it with `CLOCK_MONOTONIC_RAW`, which goes on. When the second one moved more,
  the Mac slept. On Linux `Instant` also stands still during sleep, but the host
  does not see the sleep. On Windows it may go on, so a sleep can look like a late
  frame there.

The report after 1 s needs one timer. The event loop sleeps until that time and
not longer. There is no timer without a wanted frame, for a window that is not
visible, or after the report. Without the callback there is no timer at all and
no report, and nothing else changes.

The callback runs on the window's thread, after the redraw or before the event
loop sleeps. No lock is held then and the runtime is not borrowed. A slow callback
holds up the window. A panic in it ends the event loop like any other panic there.

### Character grid

A terminal draws its screen with one node, not one node per cell.
`Node::cell_grid(CellGrid)` attaches a grid of fixed-width cells. Each
`Cell` has a character, a foreground, a background and flags (bold,
underline, strikethrough, inverse, wide). The grid also has a font family, a font size, a
row height and an optional `CellCursor`.

```rust
let cells: Vec<Cell> = screen.cells().map(to_cell).collect();
let grid = CellGrid::new(columns, rows, cells)
    .unwrap()
    .font_family(FontFamily::Named("MyMono".into()))
    .font_size(13.)
    .cursor(Some(cursor));
View::new(
    Node::new(Role::Group, "Terminal")
        .id("terminal")
        .cell_grid(grid)
        .styled(Style::column().width(Length::Percent(1.)).height(Length::Percent(1.))),
)
```

- The node takes its size from its style. Content never runs a layout
  measure. Cells outside the node are cut off.
- The cell width is the advance of "0" in the grid's face
  (`TextMeasurer::cell_metrics`). Register a monospace font with
  `HostConfig::with_font`. With a proportional face, each character is
  still placed on its own column.
- After layout, the runtime calls
  `Application::cell_grid_fit_changed(id, CellGridFit)` for a grid node
  that has a stable ID. It reports the columns and rows that fit. Return
  true to rebuild the view; the new grid is drawn on the next frame.
- The box-drawing and block characters, U+2500 to U+259F, are shapes that
  fill the cell. They need no font, they join at every row height and scale,
  and `BOLD` does not change them. See "Box and block characters" below.
- `CellFlags::STRIKETHROUGH` draws a light line at the middle of the
  lowercase letters of the grid's face, across the whole cell, blank cells
  included. It takes the cell's text color.
- The grid is one `ExtendedPaintOp::CellGrid`. The legacy `DisplayList`
  omits it. The renderer draws merged background quads and the box and block
  shapes, then the glyphs, then underlines, strikethroughs and the cursor. It
  keeps shaped rows between frames by content,
  so a frame shapes only rows whose characters, colors or weights changed.
  A scrolled row is reused. `Renderer::cell_grid_rows_shaped` counts the
  shaped rows.
  [The shaped rows have a limit in bytes](#shaped-grid-rows).
- Build a new `CellGrid` for each screen update. The application toggles
  the cursor to blink it.
- Limits: one `char` per cell (no combining marks), no italic, at most
  `CellGrid::MAX_SIDE` cells per side. The font size does not follow
  `Application::text_scale`. Accessibility does not see the cells; it sees
  the node's label. `CellGrid::text` gives the rows as plain text for that.
  `Runtime::export_dom` omits the grid. The devtools methods `DOM.snapshot`
  and `DOM.query` add its
  [text, size and cursor](devtools-protocol.md#cell-grids-in-dom-results).
  Selection and copy belong to the application.
  See [decision 0003](decisions/0003-terminal-cell-grid.md).

#### Box and block characters

All positions are whole physical pixels, taken from the cell edges that
neighbors share. The light line is the scale rounded to a whole pixel, at
least 1. At scale 1.25 it is 1 pixel; at 1.5 and 2 it is 2 pixels.

| Characters | Drawing |
|---|---|
| Light lines | One light line, centered |
| Heavy lines | Twice the light line |
| Double lines | Two light lines with one light line between them, where a single light line would run |
| Mixed junctions | Each arm keeps its own weight. A single arm runs through a double line when the opposite arm exists. It stops at the near line of a double line that runs past it, and reaches the far line at a corner. Double arms turn into each other, so the inside of `╬`, `╠` and `╔` stays open |
| `╌╍╎╏`, `┄┅┆┇`, `┈┉┊┋` | 2, 3 or 4 dashes in the cell. The gap is a quarter of a period, at least one light line, with half a gap at each end |
| `╭╮╯╰` | A quarter circle with a radius of half the cell width, less the part of a pixel needed to end inside the cell, then straight lines |
| `╱╲╳` | Light lines from corner to corner, cut to the cell. Where two diagonals meet at a corner, the join is thinner than the line |
| `╴╵╶╷` and `╸╹╺╻╼╽╾╿` | Half lines from the center to an edge |
| Eighth and half blocks | The boundary is the rounded eighth of the cell, at least 1 pixel, so complementary blocks share it |
| Quadrants `▖` to `▟` | The halves of the same boundaries |
| `░▒▓` | A flat fill with 25, 50 or 75 percent of the text color's alpha |

A `WIDE` cell draws its shape across both columns. The text of the grid,
from `CellGrid::text`, still holds the character.

### Shaped grid rows

A `Renderer` keeps the shaped rows of all its grids in one cache, so that an
unchanged row is not shaped again.

- **How a row is shaped.** A row is one run when its glyphs land on the cell
  columns. Otherwise it is split, and each part starts at its own column:
  each ASCII stretch, and each character or emoji cluster that is not ASCII.
  In a row that is all ASCII, as with a proportional face, each character is
  a part of its own.
- **Splitting at once.** With Chinese from a fallback face the whole run is
  nearly always thrown away, and shaping it cost about 43 % of a new screen
  with half of the words Chinese. So the renderer first shapes one Han
  character of the row. When that alone proves that the whole run cannot be
  kept, the row is split at once, and the shaped character is used in it. The
  picture does not change. It is proof only when all of this is true; in every
  other row the whole run is shaped first:
  - The character is in U+3400–U+4DBF or U+4E00–U+9FFF. Kana, Hangul,
    full-width forms, punctuation and the other ideograph blocks are not.
  - Its cell is wide and not italic, and has no combining text. An italic run
    can change its face because of another character of the row.
  - It is a word of its own, because words are shaped one at a time: on each
    side, blanks aside, is another such ideograph or an ASCII letter or digit,
    also without combining text. On the left the row can also start there.
  - Something follows it in the row: it is not the last glyph.
  - The row holds no right-to-left character and no direction control.
  - Its width differs from two cells by more than twice the tolerance of a
    column. Then the glyph after it is off its column, wherever it starts.

  A face in which these ideographs are exactly two cells wide keeps the whole
  run, at the cost of shaping one more character for the first row that has it.
- **Shared pieces.** A part that is not ASCII, and whose cells have one
  color, bold and italic, is shaped without a color. It is kept by its text,
  bold, italic, ligatures, the style of the grid and the set of fonts, and all rows and
  screens use it. The color of the cells is given when the part is drawn, so
  the picture does not change. A part with two colors or styles, such as an
  emoji with a skin tone of another color, is shaped for its row only. ASCII
  stretches and whole runs are not shared. After a font is added, the rows and
  the pieces of the old fonts are dropped at the next row with text that is
  prepared, so each row is shaped again with the new fonts. The row key holds
  the set of fonts too, so a row of the new fonts never finds one of the old
  fonts.
  The cache finds a piece by a 64-bit hash, and each piece keeps what it was
  shaped from. A hit compares it. When two pieces have one hash, the second
  is shaped for its row only, so a wrong character is never drawn.
  To see whether a row must be split, one of its characters is shaped first,
  and it stays in the cache also when the row is then kept as one run. With a
  face whose Han characters are exactly two cells, the next row or screen with
  that character does not shape it again to see that; a row kept as one run
  still shapes it as a part of that run. These characters take more bytes: 5
  to 10 % on the screens of the measuring program (`grid_shaping_bench`), and
  more where rows are short. They are unused pieces, so they are inside the
  limit and can go like any other.
- **What a row holds.** For each run of the row: its text and the positioned
  glyphs, which is all that drawing reads. What only shaping and a new layout
  need is dropped as soon as the row is shaped (`Buffer::discard_shaping` in
  the local `cosmic-text`, see
  [`third-party/TEXT-SOURCES.md`](../third-party/TEXT-SOURCES.md)). This
  makes a row about four to five times smaller. The picture does not change.
- **The limit.** 64 MiB, counted from the capacities of what the rows and
  the shared pieces hold. The pieces have no limit of their own, so the cache
  as a whole holds no more than before. A piece goes only when no row holds
  it, so the count stays true. Over the limit, the rows and the unused pieces
  that were not needed for the longest time go first. A piece whose last row
  goes is next, before any row that was drawn later.
  Each `Renderer` has its own cache, so two windows have 64 MiB each. An
  application cannot change the number.
- **Which rows go.** At the end of a frame over the limit, the rows that no
  grid has drawn for the longest time go first, only as many as needed. The
  rows of the frame stay, also when they alone are over the limit. A frame
  therefore drops about as many bytes as it added, and there is no pause to
  empty the cache. The one exception is the frame after a frame that alone
  was over the limit: it drops the rest of that one.
  A terminal that stays open fills the cache, and then each new row makes
  another one go. So the cache does not search all it holds in each frame. It
  lists the 4,096 oldest rows and unused pieces, takes from that list, and
  makes a new list when it is empty. An entry that was needed again since is
  passed over. Rows and pieces still go by the frame that last needed them,
  but the pieces of a row that goes now go before the other rows of that
  frame, so not the same entries stay as when the cache searched all it held.
  The list is about 100 KiB when it is made; the pieces that a row adds as it
  goes can double that. It is not part of the 64 MiB.
- **Why 64 MiB.** Rusterm measured the limit in its own windows
  ([chrischeng-c4/rusterm#321](https://github.com/chrischeng-c4/rusterm/issues/321#issuecomment-8059892796)).
  In a window of 287x158 cells a full screen of ASCII text has 3.5 MiB and
  one with half of the words Chinese 9.1 MiB, so 32 MiB was too low for a
  large window. These are the numbers from before pieces were shared, and
  the limit was chosen with them. With shared pieces, shaping a new screen of
  200x60 cells with half of the words Chinese takes about 7 ms on an M1 Max,
  and one of 287x158 about 20 ms (the rows only, not the whole frame; it was
  about 20 ms and 60 ms before issue 650). The limit is still chosen to hold
  the last screens. Of 200x60 with half of the words Chinese, the first screen
  holds about 2.4 MB and each further screen with the same characters about
  1.1 MB, so about sixty fit; about sixty screens of 200 columns of ASCII
  text fit too. A terminal that goes back and forth between a few tabs shapes
  nothing again. A tab that was not drawn for longer is shaped once more.
  These numbers are for a monospace face. With a proportional face each
  ASCII character is a run of its own, a row is several times larger and
  fewer screens fit: about ten of 200x60, and about six of 250x70.

## Upstream references

- [Taffy 0.7.7](https://docs.rs/taffy/0.7.7/taffy/) supplies layout and caching.
- [wgpu 24](https://docs.rs/wgpu/24.0.5/wgpu/) supplies native GPU and WebGPU.
- [glyphon 0.8](https://docs.rs/glyphon/0.8.0/glyphon/) supplies GPU text.
- [Material color roles](https://m3.material.io/styles/color/roles) guide the
  initial light/dark palette.

Product positioning is a proposal: see [decision 0001](decisions/0001-positioning.md).

Material components for HTML pages are implemented in `surface-material-tokens`
and `surface-material-html` (HTML builders for all 40 Material 3 families, static
`@layer surface-material` CSS, and strict CSP-safe Light-DOM Custom Elements):
see [Material components for HTML pages](material-web.md).
