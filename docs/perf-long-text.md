# Long, growing CJK text: measurement

This records part 1 of issue #107: how much a frame costs when the log holds
thousands of CJK characters and grows several times per second. It reports
numbers only. It does not pick a fix.

## Run it

```sh
sh scripts/bench-long-text.sh
```

It builds `crates/surface-wgpu/examples/long_text_bench.rs` in release mode and
runs it. It needs a real GPU adapter. With no adapter, or a software adapter,
it prints `did not run` and exits 2. It has no threshold. It is not part of
`scripts/check.sh` or CI.

## Method

- Text: 5,000 Traditional Chinese characters from a fixed pool and a fixed
  seed, with a full-width comma or stop about every 12th character. No file, no
  download. The bundled Noto Sans CJK TC covers all of it (0 missing glyphs).
- Width: 800 px root, 20 px padding, so text wraps at 760 px. Font 16 px, line
  height 24 px. Scale 1.
- Growth: 8 characters per append, 625 appends. At 20 appends per second that is
  31 seconds of simulated time and 160 characters per second. Each append is
  one frame. Frames are not paced, so the numbers are cost per frame, not a
  frame rate.
- Path per frame, as a real app does it: build the `MicroDom`,
  `LayoutEngine::compute` (one engine kept across frames, one `TextSystem`
  shared with the renderer), `DisplayList::compile`, `Renderer::render` into an
  offscreen `Rgba8Unorm` texture, then wait for the GPU.
- Phases are timed separately: build tree, layout (measure), compile display
  list, render CPU return (shaping, glyph prepare, encode, submit), render
  including the GPU wait. Total frame is build + layout + compile + render with
  the GPU wait.
- Scenarios:
  - chat: 20 message nodes of 250 characters. An append grows the last one. A
    full message opens a new one.
  - one node: all text in one node.
  - tall viewport: 800 x 3600, so every node is visible and painted.
  - 600 px window: 800 x 600 with the root clipped, showing the top of the log.
    Compile and the renderer skip nodes outside the clip.
  - growing: empty to 5,000 characters. static: the full 5,000 characters,
    rendered again each frame with no change.
- A discarded warm-up pass runs first, so no scenario pays the one-time font
  and glyph-atlas cold start. One layout call per scenario is still slower than
  the rest because the layout engine is new. That is the 7 to 10 ms layout
  maximum in every static row.
- Columns: median, p95 and max over all 625 frames; median of the first 10% of
  frames (0 to 500 characters); median of the last 10% (4,500 to 5,000
  characters); and the ratio of the last to the first.

## Results

Machine: Apple M1 Max, 10 CPU cores, macOS (Darwin 25.5.0). Adapter:
`Apple M1 Max` (`IntegratedGpu`), backend Metal. This is a real GPU, not a
software adapter. Release build, 3 runs on 2026-11-15.

**The machine was loaded.** Other build sessions ran at the same time (load
average 25 to 34 on 10 cores). CPU phases are steadier than the GPU wait, and
the GPU wait and the maxima are noisy. Treat the spread between runs as the
error bar. A quiet machine will give lower and tighter numbers. Re-run it on a
quiet machine before you decide.

Values are ms. "range" is the lowest and highest of the three run values.

| scenario | layout median (range) | layout last 10% | render CPU median | render incl. GPU wait median | total frame median | total frame p95 | total frame last 10% |
|---|---|---|---|---|---|---|---|
| chat, tall, growing | 0.26 to 0.65 | 0.27 to 0.68 | 1.7 to 3.5 | 3.1 to 8.4 | 3.4 to 9.7 | 6.5 to 26.9 | 4.9 to 10.4 |
| chat, tall, static | 0.012 to 0.016 | 0.013 to 0.016 | 3.3 to 4.1 | 4.9 to 7.0 | 5.0 to 7.2 | 4.7 to 22.9 | 4.8 to 8.2 |
| chat, 600 px, growing | 0.26 to 0.41 | 0.27 to 0.56 | 0.76 to 0.94 | 2.1 to 4.1 | 2.3 to 4.9 | 3.1 to 15.0 | 2.3 to 8.4 |
| chat, 600 px, static | 0.012 to 0.019 | 0.012 to 0.019 | 0.84 to 1.19 | 2.1 to 3.3 | 2.2 to 3.3 | 2.4 to 13.2 | 2.1 to 2.8 |
| one node, tall, growing | 4.0 to 6.1 | 10.5 to 11.3 | 1.7 to 2.2 | 3.0 to 5.6 | 7.1 to 13.5 | 23.6 to 32.4 | 16.1 to 21.0 |
| one node, tall, static | 0.005 to 0.013 | 0.004 to 0.013 | 3.0 to 6.0 | 4.3 to 11.8 | 4.3 to 11.9 | 5.4 to 28.8 | 4.3 to 12.2 |

Growth from an empty log to 5,000 characters (first 10% to last 10%, median of
the three runs):

| scenario | layout | render CPU | total frame |
|---|---|---|---|
| chat, tall, growing | 0.3 to 0.3 ms (flat) | 0.4 to 3.2 ms | 5.4 to 8.9 ms (GPU wait is noisy) |
| one node, tall, growing | 0.5 to 11.1 ms (about 20x) | 0.4 to 3.8 ms | 2.4 to 18.8 ms |

Build tree and compile display list stay under 0.1 ms in every scenario (median
0.01 to 0.03 ms and 0.002 to 0.004 ms). They do not matter here.

The full per-phase tables, with p95, max and the first and last 10%, are the raw
output of each run. One run is in the pull request.

## What the numbers show

- Layout is cached per node. Taffy reruns the measure function only for a node
  whose text or style changed. In the chat shape an append re-measures one
  250-character node: about 0.3 ms at any log length. Unchanged frames cost
  about 0.01 ms.
- In the one-node shape every append re-measures the whole text. Layout grows
  with length: about 0.5 ms for the first 500 characters and about 11 ms at
  5,000 (about 20x).
- Render does not cache. `Renderer::render` builds a new glyphon `Buffer` and
  reshapes every text op on every frame. That cost depends on the total visible
  text, not on what changed. Static frames cost the same as growing frames of
  the same length: about 3 to 4 ms CPU for 5,000 visible characters in the tall
  viewport, about 0.8 ms when 600 px of the log is visible.
- Clipping to the window cut render CPU by about 4x in this test, because ops
  outside the clip are not compiled or shaped. The window here shows the top
  of the log, not the tail. A real chat that shows the tail would cut the same
  way.
- At 20 appends per second there are 50 ms between appends. At 60 Hz the frame
  budget is 16.7 ms. On this loaded machine the chat shape fits in that budget
  at the median in all three runs. Its p95 went over 16.7 ms in one of the three runs. The one-node shape reaches about 16 to 21 ms
  at full length, so it does not fit in the 16.7 ms budget at 5,000 characters.

### What this suggests for the three options in the issue

This is input for the owner's decision. It does not choose.

- **Cache shaped text.** The target is the render phase: 3 to 4 ms of CPU at
  5,000 visible characters, for every frame, changed or not. It would also
  remove the reshaping that layout does for the one-node shape, if the cache
  serves measure as well.
- **Reshape only changed nodes.** Layout already does this for the chat shape,
  so the remaining gain is in render, and in the one-node shape. If an app
  splits its log into message nodes, layout is already cheap.
- **Wait for virtualization** (`docs/migration.md` step 21). A visible window of
  about 600 px cost about a quarter of the tall viewport in render CPU. That is
  the size of the saving for a log that is mostly off screen. It does not help
  when the whole log is visible, and it does not change the one-node layout
  cost unless text is also split.

## Limits

- Real input, scrolling, and the platform window and swap chain are not
  involved. The target is an offscreen texture. A real host adds present time.
- One font size, one font, Traditional Chinese with a little punctuation. No
  Latin runs, no emoji, no bidirectional text, no mixed styles.
- Text is pseudo-random characters, not real prose. Line breaks happen at any
  character because there are no spaces, as for real CJK text.
- The scroll position is fixed. The 600 px window shows the top of the log.
- Frames run back to back and are not paced at 50 ms. A real app leaves idle
  time between frames, so GPU clocks may differ from this run.
- The machine was loaded by other builds during all three runs. The GPU wait
  and the maxima are the least reliable. Other adapters, including Intel and
  discrete GPUs, were not measured.
- The first layout call of each scenario is slower (7 to 10 ms) because the
  engine is new. A real app pays this once.

## Optimization: shaped-text buffer cache in `TextSystem`

`TextSystem` now keeps a bounded LRU cache (512 entries) of shaped `Arc<Buffer>`
keyed by text, resolved style parameters, wrap width, and alignment, shared
between `LayoutEngine` (`measure_text` / `text_layout_styled`) and `Renderer`
(`prepare_text_run`) and cleared whenever `add_shared_font` registers a new
font. Layout and rendered output are unchanged.

Before/after comparison on Apple M1 Max (`IntegratedGpu`, Metal, release build,
2026-12-14, same machine and session, ms):

| scenario | layout median (before -> after) | render CPU median (before -> after) | render CPU last 10% (before -> after) | total frame median (before -> after) | total frame last 10% (before -> after) |
|---|---:|---:|---:|---:|---:|
| chat, tall, growing | 0.223 -> 0.091 | 1.516 -> 0.198 | 2.873 -> 0.344 | 3.066 -> 1.576 | 4.454 -> 1.770 |
| chat, tall, static | 0.006 -> 0.005 | 3.014 -> 0.340 | 3.001 -> 0.339 | 4.343 -> 1.661 | 4.319 -> 1.662 |
| chat, 600 px, growing | 0.228 -> 0.097 | 0.643 -> 0.113 | 0.662 -> 0.113 | 2.153 -> 1.498 | 2.191 -> 1.507 |
| chat, 600 px, static | 0.006 -> 0.005 | 0.658 -> 0.124 | 0.677 -> 0.102 | 1.967 -> 1.426 | 2.012 -> 1.399 |
| one node, tall, growing | 3.991 -> 1.413 | 1.537 -> 0.178 | 2.785 -> 0.266 | 6.822 -> 2.891 | 11.495 -> 4.229 |
| one node, tall, static | 0.003 -> 0.002 | 2.901 -> 0.256 | 2.940 -> 0.313 | 4.206 -> 1.537 | 4.245 -> 1.593 |

Render CPU dropped **5.3x to 11.3x** across all six scenarios (8.4x–10.5x in
the last 10% of growing frames), and layout dropped **2.5x to 2.8x** because
repeated Taffy measure probes reuse the cached shaped buffer. Every scenario
now stays well below the 16.7 ms 60 Hz frame budget at 5,000 CJK characters.

## Optimization: shape once per style, lay out per width (issue 685)

The 512-entry cache above keyed on `(text, style, width, alignment)` with no
byte bound: measuring one text at several widths shaped it again for each
width, windows with more than 512 `(text, width)` pairs thrashed, and a
growing 5,000-character chat kept hundreds of old versions in memory.

`TextSystem` now separates lightweight measured sizes, shaped lines
(`Arc<ShapeLine>`), and laid-out buffers (`Arc<Buffer>`), all bounded by both
entries and bytes (see [Shaped text cache](architecture.md#shaped-text-cache)):

- Plain text and styled spans each keep a lightweight size cache (unbounded
  size, `no_wrap_width`, `has_rtl`, and up to 8 narrow-width sizes) so repeated
  layouts answer without retaining heavy shaped lines.
- Warm width probes and `measure_spans` never allocate or store a laid-out
  `Buffer`; widths at least `no_wrap_width` return the unbounded size directly,
  and narrow widths run line breaking without constructing `LayoutGlyph`s
  (computing letter-spaced unbounded and wrapped measurements in one tracking
  pass). A cold `measure_text` miss also populates the plain laid-out `Buffer`
  for `alignment = None` (sharing the `width = None` entry for LTR text at
  widths `>= no_wrap_width`) so an immediate first paint after layout or an
  edit hits `layout_cache`.
- Laid-out `Arc<Buffer>`s store no shaping spans or scratch memory.
- Entries above the per-entry threshold (512 KiB shaped, 256 KiB laid-out) use
  a separate byte-budgeted large pool: plain `(shaped, laid-out)` shares one
  **40 MiB** budget and span `(shaped, laid-out)` shares its own **40 MiB**
  budget (same 107 MiB worst-case total). When a pair exceeds 40 MiB, the other
  cache in the pair evicts first so duplicate shaped lines do not crowd out
  laid-out buffers (or vice versa on multi-width layouts). Large pools use
  aging-MRU eviction: stale entries (idle for more than `2 * pool_len`
  large-pool accesses) are evicted oldest-first (LRU) so working-set shifts
  converge to full hits, while active cyclic scans protect the newest entry and
  evict the second newest to avoid strict-LRU 100%-miss cliffs. One active
  entry larger than the large-pool budget may stay while used and is dropped
  after 4,096 idle `TextSystem` lookups.
- All caches use zero-allocation hit lookups, fast 64-bit word-wise hashing
  with full key comparison on hits, main-table-first lookup, O(1) 2-random
  recency eviction in the main pools, and clear on `add_font`,
  `add_shared_font`, and `add_font_file`.

### Before/after measurements (issue 685, initial PR `1b24f77b`)

*(Historical table below from the initial PR `1b24f77b` vs `origin/main`
`f1e7fadc`, before the aging-MRU large-pool and cold-layout repair on
`perf-686-repair`.)*

Machine: Apple M1 Max, 10 CPU cores, macOS. Release build, 11 interleaved
rounds (`before` = unmodified `origin/main` at `f1e7fadc`, `after` = this
branch), load average 4.79 to 18.03 (median ~7.5).

#### Layout and paint-prepare speed (ms, min / median over 11 interleaved rounds)

| scenario | before (`origin/main`) | after | ratio |
|---|---:|---:|---:|
| 48-question panel: full layout | 38.68 / 39.50 | **12.09 / 12.37** | 0.31x |
| 48-question panel: 1 changed text | 23.64 / 24.42 | **3.27 / 3.41** | 0.14x |
| 48-question panel: nothing changed (x20) | 3.47 / 3.67 | 3.49 / 3.64 | 1.00x |
| 48-question panel: drag 200 widths | 5,543 / 5,640 | **633 / 643** | 0.11x |
| Flat window (760): full layout | 12.77 / 13.46 | **6.01 / 6.12** | 0.45x |
| Flat window (760): 1 changed text | 6.27 / 6.73 | **0.30 / 0.32** | 0.05x |
| Flat window (760): nothing changed (x20) | 123.3 / 129.3 | **4.45 / 4.82** | 0.04x |
| Flat window (760): drag 200 widths | 2,548 / 2,718 | **114.5 / 116.6** | 0.04x |
| Small window (20): full layout | 0.288 / 0.304 | **0.159 / 0.165** | 0.54x |
| Small window (20): first paint after layout | 0.005 / 0.005 | 0.013 / 0.015 | 2.75x |
| Small window (20): 1 changed text | 0.032 / 0.034 | **0.025 / 0.026** | 0.77x |
| Small window (20): nothing changed (x20) | 0.118 / 0.123 | 0.120 / 0.123 | 1.01x |

*(First paint after a cold layout costs slightly more — 0.005 → 0.015 ms for 20
elements — because `measure_text` no longer builds a painted `Buffer`.)*

#### Long growing CJK text (5,000 chars, 625 frames, CPU layout + paint-prepare, total ms min / median)

| scenario | before (`origin/main`) | after | ratio |
|---|---:|---:|---:|
| chat 20x250 growing | 62.16 / 65.02 | **61.65 / 63.06** | 0.97x |
| chat 20x250 static | 23.52 / 24.09 | 23.63 / 24.25 | 1.00x |
| one-node 5,000 growing | 936.8 / 955.9 | **897.7 / 921.3** | 0.96x |
| one-node 5,000 static | 11.99 / 12.44 | 12.30 / 12.49 | 1.00x |

#### Long texts painted with nothing changed (ms per frame, load average 4.78)

| scenario (CJK at 600 px) | paint frame (`origin/main` -> after) | measure + paint frame (`origin/main` -> after) |
|---|---:|---:|
| 3 x 8,000 chars | 0.024 -> 0.028 | 0.052 -> 0.057 |
| 8 x 8,000 chars | 0.064 -> 0.065 | 0.139 -> 0.133 |
| 2 x 20,000 chars | 0.041 -> 0.041 | 0.086 -> 0.082 |
| 8 x 20,000 chars | 0.159 -> 0.163 | 0.345 -> 0.331 |

#### Rich spans and letter-spaced long text

| scenario | before (`origin/main`) | after |
|---|---:|---:|
| 200 rich texts, drag 50 widths (11-round median) | 627.3 ms | **24.59 ms** (0.04x) |
| 200 rich texts, static x100 (11-round median) | 1,252.7 ms | **7.97 ms** (0.01x) |
| 40,000 CJK chars, tracked spans at 100 px (cold) | 36.3 ms | **32.4 ms** |

#### Cache memory (live heap delta via global allocator counter, `origin/main` vs after)

| scenario | before (`origin/main`) | after |
|---|---:|---:|
| latin grows by 1 (5,000 steps) | 734.52 MiB | **55.67 MiB** |
| CJK grows by 1 (5,000 steps) | 1,473.50 MiB | **54.85 MiB** |
| 8 long lines of 100,000 chars | 259.57 MiB | **37.15 MiB** |
| 1 long line of 500,000 chars (while active) | 160.07 MiB | **92.00 MiB** (dropped after 4,096 idle lookups) |
| window drag 3,000 widths x 20 texts | 19.17 MiB (3.56s) | **4.26 MiB** (0.16s) |
| 600 wrapped paragraphs of 3,000 chars | 40.02 MiB | **25.69 MiB** |
| wrapped grows by 1 (5,000 steps) | 24.09 MiB | **11.93 MiB** |

A typical UI window (240–760 texts) uses only the main pools (a few MiB). The
sum of all heap-byte limits is 107 MiB in the worst case (see
[Shaped text cache](architecture.md#shaped-text-cache)).
