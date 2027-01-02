# Terminal frame: measurement

This records issue #663: where the time of one offscreen terminal frame goes,
so that follow-up work targets the costliest parts. It measures only and does
not speed anything up.

## Design

All timing marks and counters sit behind a single opt-in Cargo feature,
`frame-profile` (off by default, native targets only) in `surface-wgpu` and
`glyphon`.

- **Zero cost in normal builds and on `wasm32`.** Without `frame-profile`, or
  on `target_arch = "wasm32"`, no mark is compiled, no extra field exists on
  `Renderer`, `Uploads`, `Rows`, or `TextRenderer`, the public API does not
  change, and `Renderer::new` requests the device with
  `wgpu::Features::empty()` as before. On `wasm32-unknown-unknown`, enabling
  `frame-profile` therefore never calls `std::time::Instant::now()`.
- **With `frame-profile` on native.** `Renderer` exposes `#[doc(hidden)]`
  helpers (`take_frame_profile`, `set_detail_glyph_timing`,
  `supports_gpu_timestamps`, and `read_last_gpu_time_ns`) and `#[doc(hidden)]
  pub struct FrameProfile`.
- **GPU timestamps.** When `frame-profile` is enabled on native and the adapter
  supports `wgpu::Features::TIMESTAMP_QUERY`,
  `Renderer::new_with_raster_cache_limits` requests that feature, attaches
  `timestamp_writes` to the single render pass of a frame, resolves two queries
  into a readback buffer, and reports GPU pass time separately from CPU time.
  Before encoding any frame, `has_result` is cleared so a multi-pass frame that
  skips timestamps never returns a previous frame's GPU time. If the adapter
  lacks `TIMESTAMP_QUERY`, the benchmark still prints every CPU part and
  reports `did not run` for the GPU column. If a timestamp-capable device misses
  any sample, the benchmark prints `incomplete (<got>/300 samples)` and exits
  non-zero.
- **CPU vs GPU wait.** CPU frame phases and `total_cpu_ns` are measured before
  waiting on the GPU. Waiting on the GPU (`device.poll(wgpu::Maintain::Wait)`)
  and reading back timestamps are reported in separate columns and never added
  into the CPU sum.
- **Sum check.** The 10% accounting check compares the sum of the disjoint CPU
  parts inside `Renderer::render_extended_with_clear` against `total_cpu_ns`.
  Any unmeasured remainder (command validation, op loop iteration, scissor
  calculation, `schedule.begin`/`end`, and timer reads) is the 0.2%–1.1% gap.
- **Staging byte counts.** `glyph_bytes` counts bytes written into the staging
  buffer, including 256-byte row alignment and 512-byte glyph start alignment
  (for example, a 15 B glyph image occupies 768 B in staging).
- **Glyph breakdown without clock distortion.** During the main 300-frame runs,
  per-glyph misses (`get_image_uncached` rasterization and atlas
  allocation/upload) and the single vertex-buffer upload are timed directly,
  while atlas hits and vertex construction are grouped into
  `glyphs_lookup_and_vertices_ns` with zero per-glyph `Instant::now()` calls.
  A separate 30-frame pass enables `detail_glyph_timing` to split
  `glyphs_lookup_and_vertices_ns` into atlas lookup, vertex building, and
  `layout_runs` iteration (the per-glyph `Instant::now()` calls add ~2 ms at
  287×158, so that pass is used only for the relative split and never mixed
  into the main 300-frame table).

## Run it

```sh
CARGO_BUILD_JOBS=2 cargo run --locked --release \
  -p surface-wgpu --features frame-profile \
  --example terminal_frame_bench -- [font file [family]]
```

By default it uses `/System/Library/Fonts/Menlo.ttc` (`Menlo`) on macOS. Pass
another font path and family name as positional arguments to measure a
different monospace face. The bundled `Noto Sans CJK TC` supplies the Chinese
glyphs. Each situation requests a fresh adapter before creating its device.

It needs a real GPU adapter (not a software adapter) and runs off screen. With
no usable adapter it prints `did not run` and exits 2. Run only one GPU job at
a time and avoid concurrent builds. It has no threshold and is not part of
`scripts/check.sh` or CI.

## Situations

Each situation runs at **200×60** and **287×158** cells, **13 px**, **scale 2**,
with both **half ASCII / half Chinese** (`half-cjk`) and **ASCII only**
(`ascii`), for **300 frames** each (after warm-up):

1. `scroll_row`: an agent prints without a pause — one new row at the bottom
   of each frame (the most common case).
2. `tab_seen` and `tab_new`: switching tabs to another full screen that was
   already cached (`tab_seen`, warming A, B, A so every one of the 300 measured
   frames switches to the other screen, verified by assertion) and to a
   brand-new screen (`tab_new`).
3. `cursor_only`: nothing changed except the cursor position.
4. `one_cell`: one key press — a single cell changed.

## Results

Machine: Apple M1 Max (`IntegratedGpu`, Metal), 10 CPU cores, `timestamp_query=true`.
Font: `Menlo` 13 px (plus bundled `Noto Sans CJK TC` for Han characters), `scale=2`,
off screen, release build, 300 frames per situation (all 20 situations verified
`n=300/300` GPU timestamp samples and 300/300 alternating `tab_seen` switches),
2027-01-02 (second run, after fixing `tab_seen` warmup and timestamp count checks).

Load averages during this run (macOS background daemons active; a concurrent
session also ran light `rustc`/test processes, which caused a brief spike in
`287×158 half-cjk scroll_row` and `tab_seen` p95):

- `uptime` before: `21:55  up 2 days,  4:31, 2 users, load averages: 14.12 13.70 13.85`
- `uptime` after:  `21:56  up 2 days,  4:32, 2 users, load averages: 11.68 13.18 13.65`

*(For reference, in the first run at `d7537915` with no concurrent `rustc`
process, `287×158 half-cjk scroll_row` was `4.211 / 4.873 ms`, `rows_prepare`
`1.417 ms`, `glyphs_lookup_and_vertices` `2.095 ms`, and `287×158 ascii
scroll_row` was `3.780 / 3.983 ms`, `rows_prepare` `1.508 ms`,
`glyphs_lookup_and_vertices` `1.563 ms`.)*

### Summary (medians in ms unless noted)

| size | script | situation | layout | rows_prepare | rows_trim | glyphs_lookup+verts | quads | total_render_cpu (med / p95) | sum/total | gpu_pass (med / p95) | gpu_wait | allocs_render | buf / glyph KiB |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 200x60 | half-cjk | scroll_row | 0.004 | 0.519 | 0.000 | 0.703 | 0.123 | 1.583 / 1.791 | 99.3% | 0.555 / 0.564 (n=300/300) | 1.532 | 534 | 439 / 13 |
| 200x60 | half-cjk | tab_seen | 0.004 | 0.344 | 0.000 | 0.530 | 0.119 | 1.175 / 1.424 | 98.9% | 0.555 / 0.562 (n=300/300) | 1.528 | 144 | 439 / 0 |
| 200x60 | half-cjk | tab_new | 0.006 | 3.906 | 0.145 | 0.901 | 0.125 | 5.305 / 7.119 | 99.8% | 0.547 / 0.563 (n=300/300) | 1.538 | 9084 | 439 / 0 |
| 200x60 | half-cjk | cursor_only | 0.004 | 0.423 | 0.000 | 0.457 | 0.116 | 1.142 / 1.264 | 99.1% | 0.554 / 0.561 (n=300/300) | 1.531 | 288 | 439 / 0 |
| 200x60 | half-cjk | one_cell | 0.004 | 0.341 | 0.000 | 0.448 | 0.119 | 1.077 / 1.210 | 99.0% | 0.555 / 0.562 (n=300/300) | 1.529 | 144 | 439 / 0 |
| 200x60 | ascii | scroll_row | 0.004 | 0.585 | 0.000 | 0.421 | 0.119 | 1.309 / 1.695 | 99.1% | 0.554 / 0.561 (n=300/300) | 1.531 | 608 | 508 / 0 |
| 200x60 | ascii | tab_seen | 0.004 | 0.342 | 0.000 | 0.415 | 0.115 | 1.038 / 2.066 | 99.0% | 0.553 / 0.561 (n=300/300) | 1.532 | 144 | 508 / 0 |
| 200x60 | ascii | tab_new | 0.006 | 6.169 | 0.030 | 0.426 | 0.119 | 6.962 / 7.373 | 99.8% | 0.557 / 0.562 (n=300/300) | 1.537 | 14006 | 508 / 0 |
| 200x60 | ascii | cursor_only | 0.004 | 0.471 | 0.000 | 0.420 | 0.117 | 1.185 / 1.378 | 99.0% | 0.553 / 0.560 (n=300/300) | 1.531 | 379 | 508 / 0 |
| 200x60 | ascii | one_cell | 0.004 | 0.342 | 0.000 | 0.415 | 0.120 | 1.056 / 2.354 | 99.0% | 0.552 / 0.560 (n=300/300) | 1.533 | 144 | 508 / 0 |
| 287x158 | half-cjk | scroll_row | 0.012 | 1.590 | 0.000 | 2.660 | 0.630 | 6.654 / 21.366 | 99.5% | 2.077 / 2.082 (n=300/300) | 4.607 | 634 | 1582 / 0 |
| 287x158 | half-cjk | tab_seen | 0.007 | 1.306 | 0.000 | 2.432 | 0.410 | 4.551 / 8.353 | 99.1% | 2.078 / 2.083 (n=300/300) | 4.495 | 250 | 1582 / 0 |
| 287x158 | half-cjk | tab_new | 0.007 | 15.361 | 0.380 | 2.965 | 0.420 | 19.588 / 22.045 | 99.8% | 2.038 / 2.084 (n=300/300) | 3.308 | 31376 | 1582 / 0 |
| 287x158 | half-cjk | cursor_only | 0.006 | 1.437 | 0.000 | 1.947 | 0.417 | 4.104 / 4.830 | 99.2% | 2.085 / 2.090 (n=300/300) | 3.056 | 442 | 1582 / 0 |
| 287x158 | half-cjk | one_cell | 0.006 | 1.302 | 0.000 | 1.908 | 0.419 | 3.948 / 4.491 | 99.2% | 2.077 / 2.082 (n=300/300) | 3.050 | 250 | 1582 / 0 |
| 287x158 | ascii | scroll_row | 0.006 | 1.645 | 0.000 | 1.605 | 0.409 | 3.986 / 4.101 | 99.2% | 2.031 / 2.036 (n=300/300) | 3.048 | 884 | 1841 / 0 |
| 287x158 | ascii | tab_seen | 0.006 | 1.304 | 0.000 | 1.593 | 0.410 | 3.635 / 3.712 | 99.1% | 2.038 / 2.042 (n=300/300) | 3.048 | 250 | 1841 / 0 |
| 287x158 | ascii | tab_new | 0.006 | 23.601 | 0.102 | 1.665 | 0.410 | 26.141 / 26.733 | 99.8% | 1.866 / 2.040 (n=300/300) | 3.052 | 50180 | 1841 / 0 |
| 287x158 | ascii | cursor_only | 0.006 | 1.485 | 0.000 | 1.590 | 0.408 | 3.804 / 3.895 | 99.2% | 2.032 / 2.037 (n=300/300) | 3.047 | 570 | 1841 / 0 |
| 287x158 | ascii | one_cell | 0.006 | 1.305 | 0.000 | 1.593 | 0.409 | 3.642 / 4.043 | 99.1% | 2.034 / 2.039 (n=300/300) | 3.046 | 250 | 1841 / 0 |

*(Every situation satisfies the 10% sum check: `sum / total_render_cpu` is
98.9%–99.8%. The unmeasured 0.2%–1.1% is `render_ops` loop dispatch, scissor
math, and `Instant::now()` calls. `glyph KiB` counts padded staging bytes, not
raw bitmap bytes.)*

### Key findings

- **Situation 1 (`scroll_row`) — depends on screen size and script:**
  - `287×158 half-cjk`: `glyphs_lookup_and_vertices` is the largest cost (**2.660 ms** med / 40.0% of `6.654 ms`, vs `rows_prepare` **1.590 ms**; earlier quieter run: **2.095 ms** / 49.8% of `4.211 ms`).
  - `200×60 half-cjk`: `glyphs_lookup_and_vertices` is the largest cost (**0.703 ms** med / 44.4% of `1.583 ms`, vs `rows_prepare` **0.519 ms**).
  - `200×60 ascii`: **`rows_prepare` is the largest cost** (**0.585 ms** med / 44.7% of `1.309 ms`, vs `glyphs_lookup_and_vertices` **0.421 ms** / 32.2%; earlier quieter run: `0.533 ms` vs `0.414 ms`).
  - `287×158 ascii`: `rows_prepare` (**1.645 ms** / 41.3%) and `glyphs_lookup_and_vertices` (**1.605 ms** / 40.3%) are nearly tied (earlier quieter run: `1.508 ms` vs `1.563 ms`).
  - Every frame re-iterates `layout_runs`, looks up every glyph in the atlas map, inserts into `glyphs_in_use`, and rebuilds/uploads 1.54–1.80 MiB of total vertex data at 287×158 (0.76 MiB for the 2,213 quads, plus 0.78 MiB for half-cjk or 1.04 MiB for ascii glyph vertices) even when only 1–2 rows changed.
- **Situation 2 (`tab_new`) — largest cost: `rows_prepare` (shaping all visible rows).**
  - At 287×158 `ascii`, `rows_prepare` takes **23.601 ms** med / **24.124 ms** p95 (90.3% of `26.141 ms` render CPU; 158 rows shaped, 158 evicted, **50,180 allocs / 17.5 MiB**; earlier run: `23.140 ms` / `25.596 ms`).
  - At 287×158 `half-cjk`, it takes **15.361 ms** med (78.4% of `19.588 ms`; **31,376 allocs / 12.6 MiB**; earlier run: `14.884 ms` / `18.711 ms`).
  - `ascii` is slower than `half-cjk` here because `half-cjk` reuses single-character Han pieces from the shared `Pieces` cache, whereas every random six-digit ASCII word is unshared. Color does not split shaping (`Attrs::compatible` in `third-party/cosmic-text/src/attrs.rs` does not compare color); isolating what dominates ASCII `rows_prepare` is left to the follow-up profile.
  - Even on 100% cache-hit frames (`tab_seen`, `one_cell`, 287×158), `rows_prepare` still takes **1.30–1.31 ms** (earlier run: `1.19–1.23 ms`) building `Vec<Ink>` and hashing every cell of every row every frame.
- **Situations 3 (`cursor_only`) and 4 (`one_cell`).**
  - Both spend `3.642–4.104 ms` render CPU at 287×158 (`1.056–1.185 ms` at 200×60), dominated by the same two fixed per-frame costs: `glyphs_lookup_and_vertices` (`1.590–1.947 ms` at 287×158, `0.415–0.457 ms` at 200×60) and `rows_prepare` (`1.302–1.485 ms` at 287×158, `0.341–0.471 ms` at 200×60), plus `quads` (`0.408–0.419 ms` at 287×158, `0.116–0.120 ms` at 200×60).
- **What is small.**
  - `layout` (`0.004–0.012 ms`), `display_list_compile` (`0.002–0.005 ms`), `begin` (`0.001–0.004 ms`), `grid_setup` (`0.006–0.043 ms`), `glyphs_vertex_upload` + `quad_vertex_upload` (`0.010–0.046 ms`), `staging_copy` (`0.014–0.062 ms`), `encode` (`0.088–0.150 ms`), `submit` (`0.030–0.046 ms`), and `atlas_trim` (`0.000 ms`).
  - `rows_trim` is `0.000 ms` except during `tab_new` eviction (`0.030–0.380 ms`).
  - `gpu_pass` (timestamp query, all `n=300/300`) is `0.547–0.557 ms` at 200×60 (3132×2340 px) and `1.866–2.085 ms` at 287×158 (4494×6162 px).
  - `gpu_wait` (separate `poll(Wait)`) is `1.528–1.538 ms` at 200×60 and `3.046–4.607 ms` at 287×158 (`287×158 half-cjk scroll_row`: `4.607 ms`, `tab_seen`: `4.495 ms`, `tab_new`: `3.308 ms`; the remaining 7 `287×158` situations are `3.046–3.056 ms`).

### Detailed per-situation tables

<details>
<summary>Full output of all 20 situations (300 frames each, n=300/300 GPU timestamps)</summary>

## 200x60 half-cjk scroll_row (300 frames, 3132x2340 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.004 | 0.006 |
| display_list_compile (outside) | 0.002 | 0.003 |
| begin (viewport+uploads.begin) | 0.001 | 0.001 |
| grid_setup | 0.006 | 0.010 |
| quads (bg+underline+cursor) | 0.123 | 0.133 |
| rows_trim | 0.000 | 0.000 |
| rows_prepare | 0.519 | 0.572 |
| glyphs_lookup_and_vertices | 0.703 | 0.877 |
| glyphs_rasterize | 0.037 | 0.174 |
| glyphs_atlas_upload | 0.004 | 0.013 |
| glyphs_vertex_upload | 0.004 | 0.005 |
| quad_vertex_upload | 0.006 | 0.007 |
| staging_copy | 0.014 | 0.017 |
| encode (cmd+pass+draws) | 0.105 | 0.139 |
| submit (submit+recall) | 0.032 | 0.041 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **1.572** | **1.777** |
| **total_render_cpu** | **1.583** | **1.791** |
| sum / total_render_cpu | 99.3% | — |
| gpu_pass (timestamp query) | 0.555 / 0.564 ms (n=300/300) | (med / p95) |
| gpu_wait (separate poll wait) | 1.532 | 1.566 |
detail_glyph_split (30 frames, med ms): atlas_lookup=0.289, build_vertices=0.148, layout_iter_and_other=0.885
allocs_render: med=534 p95=1171 (1297398 / 1352047 B) | allocs_total: med=548 p95=1185 (1303643 / 1358292 B)
uploads: buffer_writes=2/2 (449640/449640 B), glyph_writes=2/15 (13312/97280 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=661, rows vis=60 hit=58 shaped=2 evicted=0, glyphs seen=8340 hit=8338 missed=2 drawn=7560

## 200x60 half-cjk tab_seen (300 frames, 3132x2340 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.004 | 0.006 |
| display_list_compile (outside) | 0.002 | 0.003 |
| begin (viewport+uploads.begin) | 0.001 | 0.002 |
| grid_setup | 0.006 | 0.010 |
| quads (bg+underline+cursor) | 0.119 | 0.136 |
| rows_trim | 0.000 | 0.000 |
| rows_prepare | 0.344 | 0.389 |
| glyphs_lookup_and_vertices | 0.530 | 0.760 |
| glyphs_rasterize | 0.000 | 0.000 |
| glyphs_atlas_upload | 0.000 | 0.000 |
| glyphs_vertex_upload | 0.004 | 0.006 |
| quad_vertex_upload | 0.006 | 0.007 |
| staging_copy | 0.014 | 0.017 |
| encode (cmd+pass+draws) | 0.091 | 0.119 |
| submit (submit+recall) | 0.030 | 0.048 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **1.161** | **1.412** |
| **total_render_cpu** | **1.175** | **1.424** |
| sum / total_render_cpu | 98.9% | — |
| gpu_pass (timestamp query) | 0.555 / 0.562 ms (n=300/300) | (med / p95) |
| gpu_wait (separate poll wait) | 1.528 | 1.551 |
detail_glyph_split (30 frames, med ms): atlas_lookup=0.273, build_vertices=0.144, layout_iter_and_other=0.665
allocs_render: med=144 p95=144 (1215238 / 1215238 B) | allocs_total: med=158 p95=158 (1221483 / 1221483 B)
uploads: buffer_writes=2/2 (449640/449640 B), glyph_writes=0/0 (0/0 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=661, rows vis=60 hit=60 shaped=0 evicted=0, glyphs seen=8340 hit=8340 missed=0 drawn=7560

## 200x60 half-cjk tab_new (300 frames, 3132x2340 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.006 | 0.009 |
| display_list_compile (outside) | 0.003 | 0.006 |
| begin (viewport+uploads.begin) | 0.001 | 0.003 |
| grid_setup | 0.007 | 0.013 |
| quads (bg+underline+cursor) | 0.125 | 0.160 |
| rows_trim | 0.145 | 0.218 |
| rows_prepare | 3.906 | 5.461 |
| glyphs_lookup_and_vertices | 0.901 | 1.132 |
| glyphs_rasterize | 0.000 | 0.000 |
| glyphs_atlas_upload | 0.000 | 0.000 |
| glyphs_vertex_upload | 0.005 | 0.006 |
| quad_vertex_upload | 0.007 | 0.008 |
| staging_copy | 0.015 | 0.018 |
| encode (cmd+pass+draws) | 0.128 | 0.171 |
| submit (submit+recall) | 0.040 | 0.051 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **5.293** | **7.099** |
| **total_render_cpu** | **5.305** | **7.119** |
| sum / total_render_cpu | 99.8% | — |
| gpu_pass (timestamp query) | 0.547 / 0.563 ms (n=300/300) | (med / p95) |
| gpu_wait (separate poll wait) | 1.538 | 2.642 |
detail_glyph_split (30 frames, med ms): atlas_lookup=0.326, build_vertices=0.149, layout_iter_and_other=1.071
allocs_render: med=9084 p95=9084 (3478198 / 3478198 B) | allocs_total: med=9098 p95=9098 (3484443 / 3484443 B)
uploads: buffer_writes=2/2 (449640/449640 B), glyph_writes=0/0 (0/0 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=661, rows vis=60 hit=0 shaped=60 evicted=60, glyphs seen=8340 hit=8340 missed=0 drawn=7560

## 200x60 half-cjk cursor_only (300 frames, 3132x2340 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.004 | 0.005 |
| display_list_compile (outside) | 0.002 | 0.003 |
| begin (viewport+uploads.begin) | 0.001 | 0.002 |
| grid_setup | 0.006 | 0.010 |
| quads (bg+underline+cursor) | 0.116 | 0.130 |
| rows_trim | 0.000 | 0.000 |
| rows_prepare | 0.423 | 0.453 |
| glyphs_lookup_and_vertices | 0.457 | 0.500 |
| glyphs_rasterize | 0.000 | 0.000 |
| glyphs_atlas_upload | 0.000 | 0.000 |
| glyphs_vertex_upload | 0.004 | 0.005 |
| quad_vertex_upload | 0.006 | 0.007 |
| staging_copy | 0.014 | 0.016 |
| encode (cmd+pass+draws) | 0.091 | 0.118 |
| submit (submit+recall) | 0.031 | 0.041 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **1.131** | **1.253** |
| **total_render_cpu** | **1.142** | **1.264** |
| sum / total_render_cpu | 99.1% | — |
| gpu_pass (timestamp query) | 0.554 / 0.561 ms (n=300/300) | (med / p95) |
| gpu_wait (separate poll wait) | 1.531 | 1.555 |
detail_glyph_split (30 frames, med ms): atlas_lookup=0.272, build_vertices=0.146, layout_iter_and_other=0.532
allocs_render: med=288 p95=292 (1251962 / 1252206 B) | allocs_total: med=302 p95=306 (1258207 / 1258451 B)
uploads: buffer_writes=2/2 (449640/449640 B), glyph_writes=0/0 (0/0 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=661, rows vis=60 hit=59 shaped=1 evicted=0, glyphs seen=8340 hit=8340 missed=0 drawn=7560

## 200x60 half-cjk one_cell (300 frames, 3132x2340 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.004 | 0.005 |
| display_list_compile (outside) | 0.002 | 0.003 |
| begin (viewport+uploads.begin) | 0.001 | 0.001 |
| grid_setup | 0.008 | 0.010 |
| quads (bg+underline+cursor) | 0.119 | 0.135 |
| rows_trim | 0.000 | 0.000 |
| rows_prepare | 0.341 | 0.424 |
| glyphs_lookup_and_vertices | 0.448 | 0.492 |
| glyphs_rasterize | 0.000 | 0.014 |
| glyphs_atlas_upload | 0.000 | 0.002 |
| glyphs_vertex_upload | 0.004 | 0.005 |
| quad_vertex_upload | 0.006 | 0.007 |
| staging_copy | 0.014 | 0.016 |
| encode (cmd+pass+draws) | 0.088 | 0.116 |
| submit (submit+recall) | 0.030 | 0.040 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **1.067** | **1.193** |
| **total_render_cpu** | **1.077** | **1.210** |
| sum / total_render_cpu | 99.0% | — |
| gpu_pass (timestamp query) | 0.555 / 0.562 ms (n=300/300) | (med / p95) |
| gpu_wait (separate poll wait) | 1.529 | 1.545 |
detail_glyph_split (30 frames, med ms): atlas_lookup=0.275, build_vertices=0.148, layout_iter_and_other=0.535
allocs_render: med=144 p95=338 (1215238 / 1264933 B) | allocs_total: med=158 p95=352 (1221483 / 1271178 B)
uploads: buffer_writes=2/2 (450000/450000 B), glyph_writes=0/1 (0/4864 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=662, rows vis=60 hit=60 shaped=0 evicted=0, glyphs seen=8340 hit=8340 missed=0 drawn=7560

## 200x60 ascii scroll_row (300 frames, 3132x2340 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.004 | 0.007 |
| display_list_compile (outside) | 0.002 | 0.004 |
| begin (viewport+uploads.begin) | 0.001 | 0.004 |
| grid_setup | 0.007 | 0.012 |
| quads (bg+underline+cursor) | 0.119 | 0.157 |
| rows_trim | 0.000 | 0.000 |
| rows_prepare | 0.585 | 0.772 |
| glyphs_lookup_and_vertices | 0.421 | 0.478 |
| glyphs_rasterize | 0.000 | 0.000 |
| glyphs_atlas_upload | 0.000 | 0.000 |
| glyphs_vertex_upload | 0.006 | 0.007 |
| quad_vertex_upload | 0.006 | 0.008 |
| staging_copy | 0.016 | 0.021 |
| encode (cmd+pass+draws) | 0.095 | 0.144 |
| submit (submit+recall) | 0.031 | 0.050 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **1.297** | **1.664** |
| **total_render_cpu** | **1.309** | **1.695** |
| sum / total_render_cpu | 99.1% | — |
| gpu_pass (timestamp query) | 0.554 / 0.561 ms (n=300/300) | (med / p95) |
| gpu_wait (separate poll wait) | 1.531 | 1.825 |
detail_glyph_split (30 frames, med ms): atlas_lookup=0.293, build_vertices=0.192, layout_iter_and_other=0.617
allocs_render: med=608 p95=608 (1329804 / 1329804 B) | allocs_total: med=622 p95=622 (1336049 / 1336049 B)
uploads: buffer_writes=2/2 (520200/520200 B), glyph_writes=0/0 (0/0 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=661, rows vis=60 hit=58 shaped=2 evicted=0, glyphs seen=11700 hit=11700 missed=0 drawn=10080

## 200x60 ascii tab_seen (300 frames, 3132x2340 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.004 | 0.008 |
| display_list_compile (outside) | 0.002 | 0.004 |
| begin (viewport+uploads.begin) | 0.001 | 0.002 |
| grid_setup | 0.007 | 0.013 |
| quads (bg+underline+cursor) | 0.115 | 0.284 |
| rows_trim | 0.000 | 0.000 |
| rows_prepare | 0.342 | 0.810 |
| glyphs_lookup_and_vertices | 0.415 | 0.499 |
| glyphs_rasterize | 0.000 | 0.000 |
| glyphs_atlas_upload | 0.000 | 0.000 |
| glyphs_vertex_upload | 0.006 | 0.007 |
| quad_vertex_upload | 0.005 | 0.007 |
| staging_copy | 0.015 | 0.020 |
| encode (cmd+pass+draws) | 0.089 | 0.127 |
| submit (submit+recall) | 0.030 | 0.043 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **1.027** | **2.039** |
| **total_render_cpu** | **1.038** | **2.066** |
| sum / total_render_cpu | 99.0% | — |
| gpu_pass (timestamp query) | 0.553 / 0.561 ms (n=300/300) | (med / p95) |
| gpu_wait (separate poll wait) | 1.532 | 2.543 |
detail_glyph_split (30 frames, med ms): atlas_lookup=0.291, build_vertices=0.192, layout_iter_and_other=0.615
allocs_render: med=144 p95=144 (1215194 / 1215194 B) | allocs_total: med=158 p95=158 (1221439 / 1221439 B)
uploads: buffer_writes=2/2 (520200/520200 B), glyph_writes=0/0 (0/0 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=661, rows vis=60 hit=60 shaped=0 evicted=0, glyphs seen=11700 hit=11700 missed=0 drawn=10080

## 200x60 ascii tab_new (300 frames, 3132x2340 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.006 | 0.008 |
| display_list_compile (outside) | 0.003 | 0.004 |
| begin (viewport+uploads.begin) | 0.001 | 0.002 |
| grid_setup | 0.007 | 0.011 |
| quads (bg+underline+cursor) | 0.119 | 0.137 |
| rows_trim | 0.030 | 0.046 |
| rows_prepare | 6.169 | 6.554 |
| glyphs_lookup_and_vertices | 0.426 | 0.445 |
| glyphs_rasterize | 0.000 | 0.000 |
| glyphs_atlas_upload | 0.000 | 0.000 |
| glyphs_vertex_upload | 0.006 | 0.007 |
| quad_vertex_upload | 0.007 | 0.008 |
| staging_copy | 0.016 | 0.019 |
| encode (cmd+pass+draws) | 0.128 | 0.154 |
| submit (submit+recall) | 0.042 | 0.051 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **6.947** | **7.356** |
| **total_render_cpu** | **6.962** | **7.373** |
| sum / total_render_cpu | 99.8% | — |
| gpu_pass (timestamp query) | 0.557 / 0.562 ms (n=300/300) | (med / p95) |
| gpu_wait (separate poll wait) | 1.537 | 1.581 |
detail_glyph_split (30 frames, med ms): atlas_lookup=0.296, build_vertices=0.196, layout_iter_and_other=0.637
allocs_render: med=14006 p95=14006 (4649956 / 4649956 B) | allocs_total: med=14020 p95=14020 (4656201 / 4656201 B)
uploads: buffer_writes=2/2 (520200/520200 B), glyph_writes=0/0 (0/0 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=661, rows vis=60 hit=0 shaped=60 evicted=60, glyphs seen=11700 hit=11700 missed=0 drawn=10080

## 200x60 ascii cursor_only (300 frames, 3132x2340 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.004 | 0.006 |
| display_list_compile (outside) | 0.002 | 0.004 |
| begin (viewport+uploads.begin) | 0.001 | 0.002 |
| grid_setup | 0.007 | 0.010 |
| quads (bg+underline+cursor) | 0.117 | 0.144 |
| rows_trim | 0.000 | 0.000 |
| rows_prepare | 0.471 | 0.532 |
| glyphs_lookup_and_vertices | 0.420 | 0.482 |
| glyphs_rasterize | 0.000 | 0.000 |
| glyphs_atlas_upload | 0.000 | 0.000 |
| glyphs_vertex_upload | 0.006 | 0.009 |
| quad_vertex_upload | 0.006 | 0.008 |
| staging_copy | 0.016 | 0.021 |
| encode (cmd+pass+draws) | 0.094 | 0.135 |
| submit (submit+recall) | 0.032 | 0.051 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **1.173** | **1.364** |
| **total_render_cpu** | **1.185** | **1.378** |
| sum / total_render_cpu | 99.0% | — |
| gpu_pass (timestamp query) | 0.553 / 0.560 ms (n=300/300) | (med / p95) |
| gpu_wait (separate poll wait) | 1.531 | 1.572 |
detail_glyph_split (30 frames, med ms): atlas_lookup=0.294, build_vertices=0.193, layout_iter_and_other=0.623
allocs_render: med=379 p95=379 (1272682 / 1272682 B) | allocs_total: med=393 p95=393 (1278927 / 1278927 B)
uploads: buffer_writes=2/2 (520200/520200 B), glyph_writes=0/0 (0/0 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=661, rows vis=60 hit=59 shaped=1 evicted=0, glyphs seen=11700 hit=11700 missed=0 drawn=10080

## 200x60 ascii one_cell (300 frames, 3132x2340 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.004 | 0.011 |
| display_list_compile (outside) | 0.002 | 0.006 |
| begin (viewport+uploads.begin) | 0.001 | 0.002 |
| grid_setup | 0.007 | 0.014 |
| quads (bg+underline+cursor) | 0.120 | 0.294 |
| rows_trim | 0.000 | 0.000 |
| rows_prepare | 0.342 | 0.794 |
| glyphs_lookup_and_vertices | 0.415 | 1.121 |
| glyphs_rasterize | 0.000 | 0.013 |
| glyphs_atlas_upload | 0.000 | 0.001 |
| glyphs_vertex_upload | 0.006 | 0.009 |
| quad_vertex_upload | 0.006 | 0.010 |
| staging_copy | 0.016 | 0.023 |
| encode (cmd+pass+draws) | 0.091 | 0.230 |
| submit (submit+recall) | 0.030 | 0.061 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **1.046** | **2.321** |
| **total_render_cpu** | **1.056** | **2.354** |
| sum / total_render_cpu | 99.0% | — |
| gpu_pass (timestamp query) | 0.552 / 0.560 ms (n=300/300) | (med / p95) |
| gpu_wait (separate poll wait) | 1.533 | 4.034 |
detail_glyph_split (30 frames, med ms): atlas_lookup=0.301, build_vertices=0.197, layout_iter_and_other=0.632
allocs_render: med=144 p95=388 (1215194 / 1281493 B) | allocs_total: med=158 p95=402 (1221439 / 1287738 B)
uploads: buffer_writes=2/2 (520560/520560 B), glyph_writes=0/1 (0/4864 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=662, rows vis=60 hit=60 shaped=0 evicted=0, glyphs seen=11700 hit=11700 missed=0 drawn=10080

## 287x158 half-cjk scroll_row (300 frames, 4494x6162 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.012 | 0.014 |
| display_list_compile (outside) | 0.005 | 0.007 |
| begin (viewport+uploads.begin) | 0.004 | 0.008 |
| grid_setup | 0.043 | 0.204 |
| quads (bg+underline+cursor) | 0.630 | 4.855 |
| rows_trim | 0.000 | 0.000 |
| rows_prepare | 1.590 | 7.721 |
| glyphs_lookup_and_vertices | 2.660 | 12.383 |
| glyphs_rasterize | 0.000 | 0.044 |
| glyphs_atlas_upload | 0.000 | 0.005 |
| glyphs_vertex_upload | 0.019 | 0.025 |
| quad_vertex_upload | 0.022 | 0.025 |
| staging_copy | 0.051 | 0.060 |
| encode (cmd+pass+draws) | 0.147 | 0.171 |
| submit (submit+recall) | 0.044 | 0.050 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **6.619** | **21.313** |
| **total_render_cpu** | **6.654** | **21.366** |
| sum / total_render_cpu | 99.5% | — |
| gpu_pass (timestamp query) | 2.077 / 2.082 ms (n=300/300) | (med / p95) |
| gpu_wait (separate poll wait) | 4.607 | 13.178 |
detail_glyph_split (30 frames, med ms): atlas_lookup=1.123, build_vertices=0.565, layout_iter_and_other=3.277
allocs_render: med=634 p95=736 (4863814 / 4872526 B) | allocs_total: med=648 p95=750 (4870059 / 4878771 B)
uploads: buffer_writes=2/2 (1619544/1619544 B), glyph_writes=0/2 (0/13312 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=2213, rows vis=158 hit=156 shaped=2 evicted=0, glyphs seen=32548 hit=32548 missed=0 drawn=29388

## 287x158 half-cjk tab_seen (300 frames, 4494x6162 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.007 | 0.013 |
| display_list_compile (outside) | 0.004 | 0.007 |
| begin (viewport+uploads.begin) | 0.002 | 0.005 |
| grid_setup | 0.022 | 0.050 |
| quads (bg+underline+cursor) | 0.410 | 1.037 |
| rows_trim | 0.000 | 0.000 |
| rows_prepare | 1.306 | 2.432 |
| glyphs_lookup_and_vertices | 2.432 | 3.825 |
| glyphs_rasterize | 0.000 | 0.000 |
| glyphs_atlas_upload | 0.000 | 0.000 |
| glyphs_vertex_upload | 0.019 | 0.025 |
| quad_vertex_upload | 0.023 | 0.025 |
| staging_copy | 0.052 | 0.059 |
| encode (cmd+pass+draws) | 0.141 | 0.159 |
| submit (submit+recall) | 0.043 | 0.049 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **4.512** | **8.318** |
| **total_render_cpu** | **4.551** | **8.353** |
| sum / total_render_cpu | 99.1% | — |
| gpu_pass (timestamp query) | 2.078 / 2.083 ms (n=300/300) | (med / p95) |
| gpu_wait (separate poll wait) | 4.495 | 9.006 |
detail_glyph_split (30 frames, med ms): atlas_lookup=1.125, build_vertices=0.563, layout_iter_and_other=2.700
allocs_render: med=250 p95=250 (4758342 / 4758342 B) | allocs_total: med=264 p95=264 (4764587 / 4764587 B)
uploads: buffer_writes=2/2 (1619544/1619544 B), glyph_writes=0/0 (0/0 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=2213, rows vis=158 hit=158 shaped=0 evicted=0, glyphs seen=32548 hit=32548 missed=0 drawn=29388

## 287x158 half-cjk tab_new (300 frames, 4494x6162 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.007 | 0.008 |
| display_list_compile (outside) | 0.004 | 0.004 |
| begin (viewport+uploads.begin) | 0.002 | 0.002 |
| grid_setup | 0.023 | 0.034 |
| quads (bg+underline+cursor) | 0.420 | 0.447 |
| rows_trim | 0.380 | 0.499 |
| rows_prepare | 15.361 | 17.570 |
| glyphs_lookup_and_vertices | 2.965 | 3.487 |
| glyphs_rasterize | 0.000 | 0.000 |
| glyphs_atlas_upload | 0.000 | 0.000 |
| glyphs_vertex_upload | 0.021 | 0.026 |
| quad_vertex_upload | 0.022 | 0.026 |
| staging_copy | 0.051 | 0.060 |
| encode (cmd+pass+draws) | 0.150 | 0.169 |
| submit (submit+recall) | 0.046 | 0.053 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **19.550** | **22.003** |
| **total_render_cpu** | **19.588** | **22.045** |
| sum / total_render_cpu | 99.8% | — |
| gpu_pass (timestamp query) | 2.038 / 2.084 ms (n=300/300) | (med / p95) |
| gpu_wait (separate poll wait) | 3.308 | 6.386 |
detail_glyph_split (30 frames, med ms): atlas_lookup=1.220, build_vertices=0.565, layout_iter_and_other=3.701
allocs_render: med=31376 p95=31376 (13247366 / 13247366 B) | allocs_total: med=31390 p95=31390 (13253611 / 13253611 B)
uploads: buffer_writes=2/2 (1619544/1619544 B), glyph_writes=0/0 (0/0 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=2213, rows vis=158 hit=0 shaped=158 evicted=158, glyphs seen=32548 hit=32548 missed=0 drawn=29388

## 287x158 half-cjk cursor_only (300 frames, 4494x6162 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.006 | 0.008 |
| display_list_compile (outside) | 0.004 | 0.004 |
| begin (viewport+uploads.begin) | 0.002 | 0.002 |
| grid_setup | 0.022 | 0.034 |
| quads (bg+underline+cursor) | 0.417 | 0.461 |
| rows_trim | 0.000 | 0.000 |
| rows_prepare | 1.437 | 1.540 |
| glyphs_lookup_and_vertices | 1.947 | 2.487 |
| glyphs_rasterize | 0.000 | 0.000 |
| glyphs_atlas_upload | 0.000 | 0.000 |
| glyphs_vertex_upload | 0.019 | 0.025 |
| quad_vertex_upload | 0.024 | 0.028 |
| staging_copy | 0.053 | 0.061 |
| encode (cmd+pass+draws) | 0.133 | 0.162 |
| submit (submit+recall) | 0.041 | 0.053 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **4.071** | **4.798** |
| **total_render_cpu** | **4.104** | **4.830** |
| sum / total_render_cpu | 99.2% | — |
| gpu_pass (timestamp query) | 2.085 / 2.090 ms (n=300/300) | (med / p95) |
| gpu_wait (separate poll wait) | 3.056 | 5.267 |
detail_glyph_split (30 frames, med ms): atlas_lookup=1.077, build_vertices=0.581, layout_iter_and_other=2.403
allocs_render: med=442 p95=446 (4811078 / 4811322 B) | allocs_total: med=456 p95=460 (4817323 / 4817567 B)
uploads: buffer_writes=2/2 (1619544/1619544 B), glyph_writes=0/0 (0/0 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=2213, rows vis=158 hit=157 shaped=1 evicted=0, glyphs seen=32548 hit=32548 missed=0 drawn=29388

## 287x158 half-cjk one_cell (300 frames, 4494x6162 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.006 | 0.007 |
| display_list_compile (outside) | 0.003 | 0.004 |
| begin (viewport+uploads.begin) | 0.001 | 0.002 |
| grid_setup | 0.021 | 0.034 |
| quads (bg+underline+cursor) | 0.419 | 0.445 |
| rows_trim | 0.000 | 0.000 |
| rows_prepare | 1.302 | 1.455 |
| glyphs_lookup_and_vertices | 1.908 | 2.257 |
| glyphs_rasterize | 0.000 | 0.020 |
| glyphs_atlas_upload | 0.000 | 0.004 |
| glyphs_vertex_upload | 0.018 | 0.024 |
| quad_vertex_upload | 0.023 | 0.026 |
| staging_copy | 0.051 | 0.058 |
| encode (cmd+pass+draws) | 0.126 | 0.154 |
| submit (submit+recall) | 0.039 | 0.047 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **3.916** | **4.454** |
| **total_render_cpu** | **3.948** | **4.491** |
| sum / total_render_cpu | 99.2% | — |
| gpu_pass (timestamp query) | 2.077 / 2.082 ms (n=300/300) | (med / p95) |
| gpu_wait (separate poll wait) | 3.050 | 4.195 |
detail_glyph_split (30 frames, med ms): atlas_lookup=1.045, build_vertices=0.560, layout_iter_and_other=2.344
allocs_render: med=250 p95=492 (4758342 / 4824049 B) | allocs_total: med=264 p95=506 (4764587 / 4830294 B)
uploads: buffer_writes=2/2 (1619904/1619904 B), glyph_writes=0/1 (0/4864 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=2214, rows vis=158 hit=158 shaped=0 evicted=0, glyphs seen=32548 hit=32548 missed=0 drawn=29388

## 287x158 ascii scroll_row (300 frames, 4494x6162 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.006 | 0.007 |
| display_list_compile (outside) | 0.003 | 0.004 |
| begin (viewport+uploads.begin) | 0.001 | 0.002 |
| grid_setup | 0.022 | 0.033 |
| quads (bg+underline+cursor) | 0.409 | 0.423 |
| rows_trim | 0.000 | 0.000 |
| rows_prepare | 1.645 | 1.690 |
| glyphs_lookup_and_vertices | 1.605 | 1.637 |
| glyphs_rasterize | 0.000 | 0.000 |
| glyphs_atlas_upload | 0.000 | 0.000 |
| glyphs_vertex_upload | 0.022 | 0.031 |
| quad_vertex_upload | 0.024 | 0.027 |
| staging_copy | 0.062 | 0.069 |
| encode (cmd+pass+draws) | 0.122 | 0.147 |
| submit (submit+recall) | 0.038 | 0.047 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **3.954** | **4.069** |
| **total_render_cpu** | **3.986** | **4.101** |
| sum / total_render_cpu | 99.2% | — |
| gpu_pass (timestamp query) | 2.031 / 2.036 ms (n=300/300) | (med / p95) |
| gpu_wait (separate poll wait) | 3.048 | 4.132 |
detail_glyph_split (30 frames, med ms): atlas_lookup=1.128, build_vertices=0.741, layout_iter_and_other=2.390
allocs_render: med=884 p95=884 (4931012 / 4931012 B) | allocs_total: med=898 p95=898 (4937257 / 4937257 B)
uploads: buffer_writes=2/2 (1884984/1884984 B), glyph_writes=0/0 (0/0 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=2213, rows vis=158 hit=156 shaped=2 evicted=0, glyphs seen=45188 hit=45188 missed=0 drawn=38868

## 287x158 ascii tab_seen (300 frames, 4494x6162 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.006 | 0.007 |
| display_list_compile (outside) | 0.003 | 0.004 |
| begin (viewport+uploads.begin) | 0.001 | 0.002 |
| grid_setup | 0.022 | 0.032 |
| quads (bg+underline+cursor) | 0.410 | 0.422 |
| rows_trim | 0.000 | 0.000 |
| rows_prepare | 1.304 | 1.336 |
| glyphs_lookup_and_vertices | 1.593 | 1.620 |
| glyphs_rasterize | 0.000 | 0.000 |
| glyphs_atlas_upload | 0.000 | 0.000 |
| glyphs_vertex_upload | 0.022 | 0.029 |
| quad_vertex_upload | 0.024 | 0.027 |
| staging_copy | 0.061 | 0.070 |
| encode (cmd+pass+draws) | 0.123 | 0.147 |
| submit (submit+recall) | 0.038 | 0.047 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **3.603** | **3.680** |
| **total_render_cpu** | **3.635** | **3.712** |
| sum / total_render_cpu | 99.1% | — |
| gpu_pass (timestamp query) | 2.038 / 2.042 ms (n=300/300) | (med / p95) |
| gpu_wait (separate poll wait) | 3.048 | 4.153 |
detail_glyph_split (30 frames, med ms): atlas_lookup=1.127, build_vertices=0.740, layout_iter_and_other=2.374
allocs_render: med=250 p95=250 (4758298 / 4758298 B) | allocs_total: med=264 p95=264 (4764543 / 4764543 B)
uploads: buffer_writes=2/2 (1884984/1884984 B), glyph_writes=0/0 (0/0 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=2213, rows vis=158 hit=158 shaped=0 evicted=0, glyphs seen=45188 hit=45188 missed=0 drawn=38868

## 287x158 ascii tab_new (300 frames, 4494x6162 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.006 | 0.008 |
| display_list_compile (outside) | 0.003 | 0.004 |
| begin (viewport+uploads.begin) | 0.002 | 0.002 |
| grid_setup | 0.023 | 0.033 |
| quads (bg+underline+cursor) | 0.410 | 0.422 |
| rows_trim | 0.102 | 0.196 |
| rows_prepare | 23.601 | 24.124 |
| glyphs_lookup_and_vertices | 1.665 | 1.709 |
| glyphs_rasterize | 0.000 | 0.000 |
| glyphs_atlas_upload | 0.000 | 0.000 |
| glyphs_vertex_upload | 0.023 | 0.030 |
| quad_vertex_upload | 0.021 | 0.025 |
| staging_copy | 0.058 | 0.066 |
| encode (cmd+pass+draws) | 0.143 | 0.159 |
| submit (submit+recall) | 0.044 | 0.053 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **26.101** | **26.691** |
| **total_render_cpu** | **26.141** | **26.733** |
| sum / total_render_cpu | 99.8% | — |
| gpu_pass (timestamp query) | 1.866 / 2.040 ms (n=300/300) | (med / p95) |
| gpu_wait (separate poll wait) | 3.052 | 4.100 |
detail_glyph_split (30 frames, med ms): atlas_lookup=1.130, build_vertices=0.743, layout_iter_and_other=2.462
allocs_render: med=50180 p95=50191 (18393188 / 18589700 B) | allocs_total: med=50194 p95=50205 (18399433 / 18595945 B)
uploads: buffer_writes=2/2 (1884984/1884984 B), glyph_writes=0/0 (0/0 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=2213, rows vis=158 hit=0 shaped=158 evicted=158, glyphs seen=45188 hit=45188 missed=0 drawn=38868

## 287x158 ascii cursor_only (300 frames, 4494x6162 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.006 | 0.007 |
| display_list_compile (outside) | 0.003 | 0.004 |
| begin (viewport+uploads.begin) | 0.001 | 0.002 |
| grid_setup | 0.021 | 0.032 |
| quads (bg+underline+cursor) | 0.408 | 0.421 |
| rows_trim | 0.000 | 0.000 |
| rows_prepare | 1.485 | 1.515 |
| glyphs_lookup_and_vertices | 1.590 | 1.621 |
| glyphs_rasterize | 0.000 | 0.000 |
| glyphs_atlas_upload | 0.000 | 0.000 |
| glyphs_vertex_upload | 0.022 | 0.030 |
| quad_vertex_upload | 0.024 | 0.027 |
| staging_copy | 0.061 | 0.070 |
| encode (cmd+pass+draws) | 0.124 | 0.145 |
| submit (submit+recall) | 0.038 | 0.046 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **3.773** | **3.864** |
| **total_render_cpu** | **3.804** | **3.895** |
| sum / total_render_cpu | 99.2% | — |
| gpu_pass (timestamp query) | 2.032 / 2.037 ms (n=300/300) | (med / p95) |
| gpu_wait (separate poll wait) | 3.047 | 4.173 |
detail_glyph_split (30 frames, med ms): atlas_lookup=1.138, build_vertices=0.757, layout_iter_and_other=2.398
allocs_render: med=570 p95=570 (4844838 / 4844838 B) | allocs_total: med=584 p95=584 (4851083 / 4851083 B)
uploads: buffer_writes=2/2 (1884984/1884984 B), glyph_writes=0/0 (0/0 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=2213, rows vis=158 hit=157 shaped=1 evicted=0, glyphs seen=45188 hit=45188 missed=0 drawn=38868

## 287x158 ascii one_cell (300 frames, 4494x6162 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.006 | 0.007 |
| display_list_compile (outside) | 0.003 | 0.004 |
| begin (viewport+uploads.begin) | 0.001 | 0.003 |
| grid_setup | 0.021 | 0.034 |
| quads (bg+underline+cursor) | 0.409 | 0.458 |
| rows_trim | 0.000 | 0.000 |
| rows_prepare | 1.305 | 1.528 |
| glyphs_lookup_and_vertices | 1.593 | 1.647 |
| glyphs_rasterize | 0.000 | 0.017 |
| glyphs_atlas_upload | 0.000 | 0.002 |
| glyphs_vertex_upload | 0.022 | 0.029 |
| quad_vertex_upload | 0.024 | 0.026 |
| staging_copy | 0.061 | 0.069 |
| encode (cmd+pass+draws) | 0.121 | 0.148 |
| submit (submit+recall) | 0.038 | 0.050 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **3.611** | **4.009** |
| **total_render_cpu** | **3.642** | **4.043** |
| sum / total_render_cpu | 99.1% | — |
| gpu_pass (timestamp query) | 2.034 / 2.039 ms (n=300/300) | (med / p95) |
| gpu_wait (separate poll wait) | 3.046 | 4.183 |
detail_glyph_split (30 frames, med ms): atlas_lookup=1.143, build_vertices=0.757, layout_iter_and_other=2.393
allocs_render: med=250 p95=579 (4758298 / 4853649 B) | allocs_total: med=264 p95=593 (4764543 / 4859894 B)
uploads: buffer_writes=2/2 (1885344/1885344 B), glyph_writes=0/1 (0/4864 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=2214, rows vis=158 hit=158 shaped=0 evicted=0, glyphs seen=45188 hit=45188 missed=0 drawn=38868

uptime_after: 21:56  up 2 days,  4:32, 2 users, load averages: 11.68 13.18 13.65

</details>

## Limits

- Offscreen `Rgba8Unorm` target only; does not include swapchain acquire or
  present time.
- Synthetic screens use random hex words (and random Han codepoints from a
  3,000-character range) with frequent color changes. Color does not split
  shaping (`Attrs::compatible` ignores color), though random words hit a word
  cache far less than real terminal output.
- Tested on one adapter (Apple M1 Max / Metal) while macOS background daemons
  and a concurrent session's tests/rustc were active (load average 14.12 →
  11.68 on 10 cores); other adapters, Linux, and Windows were not measured.
- `scroll_row` shifts the bottom row under a fixed cursor coordinate, so
  `rows_shaped` is 2 per frame (the new bottom row and the row that moved off
  the cursor).
- `detail_glyph_split` calls `Instant::now()` twice per glyph across
  8,340–45,188 glyphs/frame, which inflates `layout_iter_and_other` in that
  30-frame pass; the main 300-frame timings do not enable `detail_glyph_timing`.
- `glyph_bytes` counts staging-buffer bytes including 256-byte row alignment
  and 512-byte glyph start alignment, not raw bitmap sizes.

## After issue 696 (direct printable ASCII)

Measured on 2027-01-02 in two opposite-order turns (`2af2aa14` before vs
`5cdfe5c8` after) with the same `Menlo` 13 px + bundled `Noto Sans CJK TC`
setup, `scale=2`, off screen, release build, 300 frames per situation.
Every run verified `n=300/300` GPU timestamp samples. The benchmark uses
random hex words; the direct printable-ASCII path does not depend on
repeated words, so it gets the same speedup on random and real output.

Load averages (another session was running tests/builds concurrently on the
10-core M1 Max; allocation counts are unaffected by load):

- Turn 1 (before -> after): before `26.61 33.55 29.85`, mid `42.64 36.36 31.10`, after `34.12 34.92 30.78`.
  A brief spike hit right as Turn 1 `after` started (`200x60 half-cjk`
  `scroll_row` p95 `9.462 ms` and `tab_seen` p95 `6.295 ms`); Turn 2 ran
  `after` first and did not show that spike.
- Turn 2 (after -> before): after `44.67 37.42 31.88`, mid `38.31 36.86 31.94`, before `25.37 33.61 31.01`.

### Turn 2 (`after` first, then `before`, medians in ms unless noted)

| situation | before `rows_prepare` | after `rows_prepare` | before CPU (med / p95) | after CPU (med / p95) | CPU change | before allocs | after allocs |
|---|---:|---:|---:|---:|---:|---:|---:|
| 200x60 half-cjk scroll_row | 0.493 | 0.380 | 1.390 / 1.658 | 1.289 / 1.551 | -7.3% | 534 | 270 |
| 200x60 half-cjk tab_seen | 0.339 | 0.318 | 1.036 / 1.206 | 1.046 / 1.268 | +1.0% | 144 | 144 |
| 200x60 half-cjk tab_new | 3.615 | 0.807 | 4.608 / 5.244 | 1.762 / 2.314 | -61.8% | 9,084 | 1,164 |
| 200x60 half-cjk cursor_only | 0.399 | 0.327 | 1.053 / 1.175 | 1.031 / 1.154 | -2.1% | 288 | 156 |
| 200x60 half-cjk one_cell | 0.340 | 0.324 | 0.997 / 1.110 | 1.089 / 2.173 | +9.2% | 144 | 144 |
| 200x60 ascii scroll_row | 0.563 | 0.335 | 1.241 / 1.342 | 1.036 / 1.142 | -16.5% | 608 | 160 |
| 200x60 ascii tab_seen | 0.340 | 0.322 | 0.994 / 1.055 | 1.013 / 1.116 | +1.9% | 144 | 144 |
| 200x60 ascii tab_new | 6.153 | 0.467 | 6.940 / 7.564 | 1.245 / 1.572 | -82.1% | 14,006 | 624 |
| 200x60 ascii cursor_only | 0.466 | 0.330 | 1.155 / 2.253 | 1.065 / 4.682 | -7.8% | 379 | 152 |
| 200x60 ascii one_cell | 0.343 | 0.321 | 1.050 / 2.806 | 1.006 / 1.133 | -4.2% | 144 | 144 |
| 287x158 half-cjk scroll_row | 1.562 | 1.279 | 4.786 / 6.066 | 4.143 / 4.638 | -13.4% | 634 | 274 |
| 287x158 half-cjk tab_seen | 1.313 | 1.227 | 4.158 / 5.044 | 4.012 / 4.750 | -3.5% | 250 | 250 |
| 287x158 half-cjk tab_new | 14.907 | 3.007 | 18.446 / 20.431 | 6.349 / 7.325 | -65.6% | 31,376 | 2,936 |
| 287x158 half-cjk cursor_only | 1.425 | 1.242 | 4.020 / 6.661 | 3.767 / 4.139 | -6.3% | 442 | 262 |
| 287x158 half-cjk one_cell | 1.306 | 1.233 | 3.878 / 4.268 | 3.866 / 4.936 | -0.3% | 250 | 250 |
| 287x158 ascii scroll_row | 1.640 | 1.282 | 3.964 / 4.187 | 3.807 / 12.643 | -4.0% | 884 | 266 |
| 287x158 ascii tab_seen | 1.317 | 1.217 | 3.688 / 4.206 | 3.586 / 6.976 | -2.8% | 250 | 250 |
| 287x158 ascii tab_new | 23.302 | 1.693 | 25.757 / 32.392 | 4.144 / 4.429 | -83.9% | 50,180 | 1,514 |
| 287x158 ascii cursor_only | 1.469 | 1.221 | 3.761 / 4.322 | 3.580 / 3.759 | -4.8% | 570 | 258 |
| 287x158 ascii one_cell | 1.305 | 1.228 | 3.641 / 6.463 | 3.618 / 3.756 | -0.6% | 250 | 250 |

### Turn 1 (`before` first, then `after`, key situations)

| situation | before `rows_prepare` | after `rows_prepare` | before CPU (med / p95) | after CPU (med / p95) | CPU change | before allocs | after allocs |
|---|---:|---:|---:|---:|---:|---:|---:|
| 287x158 ascii tab_new | 23.420 | 1.750 | 25.865 / 37.228 | 4.300 / 4.786 | -83.4% | 50,180 | 1,514 |
| 287x158 half-cjk tab_new | 15.040 | 2.755 | 18.580 / 22.950 | 5.739 / 7.076 | -69.1% | 31,376 | 2,936 |
| 200x60 ascii tab_new | 6.348 | 0.454 | 7.129 / 8.048 | 1.145 / 1.280 | -83.9% | 14,006 | 624 |
| 200x60 half-cjk tab_new | 4.069 | 0.797 | 5.309 / 6.140 | 1.722 / 2.409 | -67.6% | 9,084 | 1,164 |
| 287x158 ascii scroll_row | 1.701 | 1.205 | 4.152 / 5.335 | 3.524 / 3.827 | -15.1% | 884 | 266 |
| 287x158 half-cjk scroll_row | 1.545 | 1.246 | 4.465 / 5.180 | 3.930 / 4.646 | -12.0% | 634 | 274 |
| 200x60 ascii scroll_row | 0.626 | 0.332 | 1.387 / 1.731 | 0.995 / 1.104 | -28.3% | 608 | 160 |
| 200x60 half-cjk scroll_row | 0.527 | 0.498 | 1.566 / 1.952 | 2.211 / 9.462 | +41.2% | 534 | 270 |
