# Terminal frame: measurement

This records issue #663: where the time of one offscreen terminal frame goes,
so that follow-up work targets the costliest parts. It measures only and does
not speed anything up.

## Design

All timing marks and counters sit behind a single opt-in Cargo feature,
`frame-profile` (off by default) in `surface-wgpu` and `glyphon`.

- **Zero cost in normal builds.** Without `frame-profile`, no mark is compiled,
  no extra field exists on `Renderer`, `Uploads`, `Rows`, or `TextRenderer`,
  the public API does not change, and `Renderer::new` requests the device with
  `wgpu::Features::empty()` as before.
- **With `frame-profile`.** `Renderer` exposes `#[doc(hidden)]` helpers
  (`take_frame_profile`, `set_detail_glyph_timing`, `supports_gpu_timestamps`,
  and `read_last_gpu_time_ns`) and `#[doc(hidden)] pub struct FrameProfile`.
- **GPU timestamps.** When `frame-profile` is enabled and the adapter supports
  `wgpu::Features::TIMESTAMP_QUERY`, `Renderer::new_with_raster_cache_limits`
  requests that feature, attaches `timestamp_writes` to the single render pass
  of a frame, resolves two queries into a readback buffer, and reports GPU pass
  time separately from CPU time. If the adapter lacks `TIMESTAMP_QUERY`, the
  benchmark still prints every CPU part and reports `did not run` for the GPU
  column.
- **CPU vs GPU wait.** CPU frame phases and `total_cpu_ns` are measured before
  waiting on the GPU. Waiting on the GPU (`device.poll(wgpu::Maintain::Wait)`)
  and reading back timestamps are reported in separate columns and never added
  into the CPU sum.
- **Sum check.** The 10% accounting check compares the sum of the disjoint CPU
  parts inside `Renderer::render_extended_with_clear` against `total_cpu_ns`.
  Any unmeasured remainder (command validation, op loop iteration, scissor
  calculation, `schedule.begin`/`end`, and timer reads) is the 0.2%–1.1% gap.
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
glyphs.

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
   already cached (`tab_seen`) and to a brand-new screen (`tab_new`).
3. `cursor_only`: nothing changed except the cursor position.
4. `one_cell`: one key press — a single cell changed.

## Results

Machine: Apple M1 Max (`IntegratedGpu`, Metal), 10 CPU cores, `timestamp_query=true`.
Font: `Menlo` 13 px (plus bundled `Noto Sans CJK TC` for Han characters), `scale=2`,
off screen, release build, 300 frames per situation, 2027-01-02.
No other Rust build ran during the benchmark. Load averages (with macOS
background daemons active):

- `uptime` before: `21:02  up 2 days,  3:38, 2 users, load averages: 16.19 18.08 23.04`
- `uptime` after:  `21:03  up 2 days,  3:39, 2 users, load averages: 11.36 16.53 22.18`

### Summary (medians in ms unless noted)

| size | script | situation | layout | rows_prepare | rows_trim | glyphs_lookup+verts | quads | total_render_cpu (med / p95) | sum/total | gpu_pass (med / p95) | gpu_wait | allocs_render | buf / glyph KiB |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 200x60 | half-cjk | scroll_row | 0.003 | 0.474 | 0.000 | 0.560 | 0.118 | 1.348 / 1.755 | 99.2% | 0.554 / 0.563 | 1.516 | 534 | 439 / 13 |
| 200x60 | half-cjk | tab_seen | 0.002 | 0.314 | 0.000 | 0.451 | 0.117 | 1.002 / 1.202 | 99.1% | 0.555 / 0.563 | 1.516 | 144 | 439 / 0 |
| 200x60 | half-cjk | tab_new | 0.004 | 3.621 | 0.131 | 0.691 | 0.116 | 4.684 / 5.385 | 99.7% | 0.547 / 0.563 | 1.521 | 9084 | 439 / 0 |
| 200x60 | half-cjk | cursor_only | 0.003 | 0.371 | 0.000 | 0.428 | 0.110 | 1.011 / 1.151 | 99.1% | 0.554 / 0.561 | 1.517 | 288 | 439 / 0 |
| 200x60 | half-cjk | one_cell | 0.003 | 0.321 | 0.000 | 0.431 | 0.111 | 0.994 / 1.115 | 99.0% | 0.555 / 0.563 | 1.519 | 144 | 439 / 0 |
| 200x60 | ascii | scroll_row | 0.003 | 0.533 | 0.000 | 0.414 | 0.113 | 1.187 / 1.324 | 99.1% | 0.554 / 0.562 | 1.516 | 608 | 508 / 0 |
| 200x60 | ascii | tab_seen | 0.003 | 0.316 | 0.000 | 0.409 | 0.115 | 0.965 / 1.077 | 99.0% | 0.554 / 0.561 | 1.516 | 144 | 508 / 0 |
| 200x60 | ascii | tab_new | 0.004 | 5.945 | 0.031 | 0.410 | 0.114 | 6.669 / 7.051 | 99.8% | 0.557 / 0.564 | 1.523 | 14006 | 508 / 0 |
| 200x60 | ascii | cursor_only | 0.003 | 0.431 | 0.000 | 0.415 | 0.117 | 1.091 / 1.212 | 99.1% | 0.553 / 0.560 | 1.519 | 379 | 508 / 0 |
| 200x60 | ascii | one_cell | 0.004 | 0.321 | 0.000 | 0.416 | 0.120 | 1.011 / 1.139 | 98.9% | 0.553 / 0.561 | 1.527 | 144 | 508 / 0 |
| 287x158 | half-cjk | scroll_row | 0.005 | 1.417 | 0.000 | 2.095 | 0.407 | 4.211 / 4.873 | 99.3% | 2.076 / 2.083 | 3.031 | 634 | 1582 / 0 |
| 287x158 | half-cjk | tab_seen | 0.005 | 1.226 | 0.000 | 2.001 | 0.411 | 3.930 / 5.147 | 99.2% | 2.084 / 2.089 | 3.045 | 250 | 1582 / 0 |
| 287x158 | half-cjk | tab_new | 0.006 | 14.884 | 0.360 | 2.492 | 0.413 | 18.711 / 22.856 | 99.8% | 2.075 / 2.083 | 3.046 | 31376 | 1582 / 0 |
| 287x158 | half-cjk | cursor_only | 0.004 | 1.288 | 0.000 | 1.712 | 0.397 | 3.658 / 4.081 | 99.3% | 2.082 / 2.088 | 3.043 | 442 | 1582 / 0 |
| 287x158 | half-cjk | one_cell | 0.004 | 1.190 | 0.000 | 1.692 | 0.396 | 3.557 / 4.066 | 99.2% | 2.079 / 2.085 | 3.041 | 250 | 1582 / 0 |
| 287x158 | ascii | scroll_row | 0.005 | 1.508 | 0.000 | 1.563 | 0.405 | 3.780 / 3.983 | 99.2% | 2.035 / 2.041 | 3.038 | 884 | 1841 / 0 |
| 287x158 | ascii | tab_seen | 0.005 | 1.195 | 0.000 | 1.552 | 0.393 | 3.435 / 3.605 | 99.0% | 2.035 / 2.040 | 3.046 | 250 | 1841 / 0 |
| 287x158 | ascii | tab_new | 0.006 | 23.140 | 0.107 | 1.604 | 0.402 | 25.596 / 26.410 | 99.8% | 2.032 / 2.041 | 3.051 | 50180 | 1841 / 0 |
| 287x158 | ascii | cursor_only | 0.006 | 1.416 | 0.000 | 1.612 | 0.411 | 3.753 / 4.178 | 99.2% | 2.036 / 2.041 | 3.039 | 570 | 1841 / 0 |
| 287x158 | ascii | one_cell | 0.005 | 1.198 | 0.000 | 1.565 | 0.400 | 3.474 / 3.710 | 99.1% | 2.036 / 2.042 | 3.040 | 250 | 1841 / 0 |

*(Every situation satisfies the 10% sum check: `sum / total_render_cpu` is
98.9%–99.8%. The unmeasured 0.2%–1.1% is `render_ops` loop dispatch, scissor
math, and `Instant::now()` calls.)*

### Key findings

- **Situation 1 (`scroll_row`) — largest cost: `glyphs_lookup_and_vertices` (in `glyphon::TextRenderer::prepare_and_upload`).**
  - At 287×158 `half-cjk`, `glyphs_lookup_and_vertices` takes **2.095 ms** med / **2.686 ms** p95 (49.8% of `4.211 ms` total render CPU; 32,548 glyphs seen, 29,388 drawn).
  - At 287×158 `ascii`, it takes **1.563 ms** med / **1.649 ms** p95 (41.3% of `3.780 ms`; 45,188 seen, 38,868 drawn).
  - At 200×60 `half-cjk`, it takes **0.560 ms** med / **0.829 ms** p95 (41.5% of `1.348 ms`).
  - Every frame re-iterates `layout_runs`, looks up every glyph in the atlas map, inserts into `glyphs_in_use`, and rebuilds/uploads 1.54–1.80 MiB of total vertex data at 287×158 (0.76 MiB for the 2,213 quads, plus 0.78 MiB for half-cjk or 1.04 MiB for ascii glyph vertices) even when only 1–2 rows changed.
  - The separate `detail_glyph_split` pass shows `atlas_lookup` is ~1.5–1.9× `build_vertices` (`1.043` vs `0.552 ms` half-cjk, `1.089` vs `0.718 ms` ascii at 287×158).
- **Situation 2 (`tab_new`) — largest cost: `rows_prepare` (shaping all visible rows).**
  - At 287×158 `ascii`, `rows_prepare` takes **23.140 ms** med / **23.835 ms** p95 (**90.4%** of `25.596 ms` render CPU; 158 rows shaped, 158 evicted, **50,180 allocs / 17.5 MiB**).
  - At 287×158 `half-cjk`, it takes **14.884 ms** med / **18.310 ms** p95 (**79.5%** of `18.711 ms`; **31,376 allocs / 12.6 MiB**).
  - `ascii` is slower than `half-cjk` here because `half-cjk` reuses single-character Han pieces from the shared `Pieces` cache, whereas every random six-digit ASCII word is unshared. Color does not split shaping (`Attrs::compatible` in `third-party/cosmic-text/src/attrs.rs` does not compare color); isolating what dominates ASCII `rows_prepare` is left to the follow-up profile.
  - Even on 100% cache-hit frames (`tab_seen`, `one_cell`, 287×158), `rows_prepare` still takes **1.190–1.226 ms** building `Vec<Ink>` and hashing every cell of every row every frame.
- **Situations 3 (`cursor_only`) and 4 (`one_cell`).**
  - Both spend ~3.5–3.8 ms render CPU at 287×158 (~1.0–1.1 ms at 200×60), dominated by the same two fixed per-frame costs: `glyphs_lookup_and_vertices` (1.56–1.71 ms) and `rows_prepare` (1.19–1.42 ms), plus `quads` (~0.40 ms).
- **What is small.**
  - `layout` (0.002–0.006 ms), `display_list_compile` (0.001–0.003 ms), `begin` (0.000–0.001 ms), `grid_setup` (0.006–0.026 ms), `glyphs_vertex_upload` + `quad_vertex_upload` (0.009–0.044 ms), `staging_copy` (0.013–0.062 ms), `encode` (0.054–0.141 ms), `submit` (0.017–0.039 ms), and `atlas_trim` (0.000 ms).
  - `rows_trim` is 0.000 ms except during `tab_new` eviction (`0.031–0.360 ms`).
  - `gpu_pass` (timestamp query) is `0.55 ms` at 200×60 (3132×2340 px) and `2.03–2.08 ms` at 287×158 (4494×6162 px).
  - `gpu_wait` (separate `poll(Wait)`) is `1.52 ms` at 200×60 and `3.04 ms` at 287×158.

### Detailed per-situation tables

<details>
<summary>Full output of all 20 situations (300 frames each)</summary>

## 200x60 half-cjk scroll_row (300 frames, 3132x2340 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.003 | 0.005 |
| display_list_compile (outside) | 0.001 | 0.003 |
| begin (viewport+uploads.begin) | 0.000 | 0.001 |
| grid_setup | 0.008 | 0.010 |
| quads (bg+underline+cursor) | 0.118 | 0.129 |
| rows_trim | 0.000 | 0.000 |
| rows_prepare | 0.474 | 0.533 |
| glyphs_lookup_and_vertices | 0.560 | 0.829 |
| glyphs_rasterize | 0.032 | 0.153 |
| glyphs_atlas_upload | 0.003 | 0.011 |
| glyphs_vertex_upload | 0.004 | 0.006 |
| quad_vertex_upload | 0.006 | 0.007 |
| staging_copy | 0.013 | 0.017 |
| encode (cmd+pass+draws) | 0.072 | 0.134 |
| submit (submit+recall) | 0.020 | 0.035 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **1.338** | **1.743** |
| **total_render_cpu** | **1.348** | **1.755** |
| sum / total_render_cpu | 99.2% | — |
| gpu_pass (timestamp query) | 0.554 / 0.563 ms | (med / p95) |
| gpu_wait (separate poll wait) | 1.516 | 1.552 |
detail_glyph_split (30 frames, med ms): atlas_lookup=0.244, build_vertices=0.140, layout_iter_and_other=0.690
allocs_render: med=534 p95=1171 (1297398 / 1352047 B) | allocs_total: med=548 p95=1185 (1303643 / 1358292 B)
uploads: buffer_writes=2/2 (449640/449640 B), glyph_writes=2/15 (13312/97280 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=661, rows vis=60 hit=58 shaped=2 evicted=0, glyphs seen=8340 hit=8338 missed=2 drawn=7560

## 200x60 half-cjk tab_seen (300 frames, 3132x2340 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.002 | 0.004 |
| display_list_compile (outside) | 0.001 | 0.002 |
| begin (viewport+uploads.begin) | 0.000 | 0.001 |
| grid_setup | 0.006 | 0.007 |
| quads (bg+underline+cursor) | 0.117 | 0.124 |
| rows_trim | 0.000 | 0.000 |
| rows_prepare | 0.314 | 0.330 |
| glyphs_lookup_and_vertices | 0.451 | 0.606 |
| glyphs_rasterize | 0.000 | 0.000 |
| glyphs_atlas_upload | 0.000 | 0.000 |
| glyphs_vertex_upload | 0.004 | 0.005 |
| quad_vertex_upload | 0.006 | 0.008 |
| staging_copy | 0.013 | 0.017 |
| encode (cmd+pass+draws) | 0.054 | 0.091 |
| submit (submit+recall) | 0.017 | 0.030 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **0.993** | **1.192** |
| **total_render_cpu** | **1.002** | **1.202** |
| sum / total_render_cpu | 99.1% | — |
| gpu_pass (timestamp query) | 0.555 / 0.563 ms | (med / p95) |
| gpu_wait (separate poll wait) | 1.516 | 1.540 |
detail_glyph_split (30 frames, med ms): atlas_lookup=0.249, build_vertices=0.140, layout_iter_and_other=0.509
allocs_render: med=144 p95=144 (1215238 / 1215238 B) | allocs_total: med=158 p95=158 (1221483 / 1221483 B)
uploads: buffer_writes=2/2 (449640/449640 B), glyph_writes=0/0 (0/0 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=661, rows vis=60 hit=60 shaped=0 evicted=0, glyphs seen=8340 hit=8340 missed=0 drawn=7560

## 200x60 half-cjk tab_new (300 frames, 3132x2340 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.004 | 0.006 |
| display_list_compile (outside) | 0.002 | 0.004 |
| begin (viewport+uploads.begin) | 0.000 | 0.001 |
| grid_setup | 0.007 | 0.009 |
| quads (bg+underline+cursor) | 0.116 | 0.126 |
| rows_trim | 0.131 | 0.168 |
| rows_prepare | 3.621 | 4.007 |
| glyphs_lookup_and_vertices | 0.691 | 1.002 |
| glyphs_rasterize | 0.000 | 0.000 |
| glyphs_atlas_upload | 0.000 | 0.000 |
| glyphs_vertex_upload | 0.004 | 0.006 |
| quad_vertex_upload | 0.006 | 0.008 |
| staging_copy | 0.014 | 0.018 |
| encode (cmd+pass+draws) | 0.084 | 0.133 |
| submit (submit+recall) | 0.026 | 0.040 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **4.669** | **5.372** |
| **total_render_cpu** | **4.684** | **5.385** |
| sum / total_render_cpu | 99.7% | — |
| gpu_pass (timestamp query) | 0.547 / 0.563 ms | (med / p95) |
| gpu_wait (separate poll wait) | 1.521 | 1.563 |
detail_glyph_split (30 frames, med ms): atlas_lookup=0.269, build_vertices=0.140, layout_iter_and_other=0.808
allocs_render: med=9084 p95=9084 (3478198 / 3478198 B) | allocs_total: med=9098 p95=9098 (3484443 / 3484443 B)
uploads: buffer_writes=2/2 (449640/449640 B), glyph_writes=0/0 (0/0 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=661, rows vis=60 hit=0 shaped=60 evicted=60, glyphs seen=8340 hit=8340 missed=0 drawn=7560

## 200x60 half-cjk cursor_only (300 frames, 3132x2340 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.003 | 0.004 |
| display_list_compile (outside) | 0.001 | 0.002 |
| begin (viewport+uploads.begin) | 0.000 | 0.001 |
| grid_setup | 0.006 | 0.008 |
| quads (bg+underline+cursor) | 0.110 | 0.118 |
| rows_trim | 0.000 | 0.000 |
| rows_prepare | 0.371 | 0.414 |
| glyphs_lookup_and_vertices | 0.428 | 0.476 |
| glyphs_rasterize | 0.000 | 0.000 |
| glyphs_atlas_upload | 0.000 | 0.000 |
| glyphs_vertex_upload | 0.004 | 0.005 |
| quad_vertex_upload | 0.005 | 0.008 |
| staging_copy | 0.013 | 0.017 |
| encode (cmd+pass+draws) | 0.060 | 0.101 |
| submit (submit+recall) | 0.019 | 0.032 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **1.002** | **1.139** |
| **total_render_cpu** | **1.011** | **1.151** |
| sum / total_render_cpu | 99.1% | — |
| gpu_pass (timestamp query) | 0.554 / 0.561 ms | (med / p95) |
| gpu_wait (separate poll wait) | 1.517 | 1.543 |
detail_glyph_split (30 frames, med ms): atlas_lookup=0.260, build_vertices=0.143, layout_iter_and_other=0.513
allocs_render: med=288 p95=292 (1251962 / 1252206 B) | allocs_total: med=302 p95=306 (1258207 / 1258451 B)
uploads: buffer_writes=2/2 (449640/449640 B), glyph_writes=0/0 (0/0 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=661, rows vis=60 hit=59 shaped=1 evicted=0, glyphs seen=8340 hit=8340 missed=0 drawn=7560

## 200x60 half-cjk one_cell (300 frames, 3132x2340 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.003 | 0.005 |
| display_list_compile (outside) | 0.001 | 0.003 |
| begin (viewport+uploads.begin) | 0.000 | 0.001 |
| grid_setup | 0.006 | 0.008 |
| quads (bg+underline+cursor) | 0.111 | 0.120 |
| rows_trim | 0.000 | 0.000 |
| rows_prepare | 0.321 | 0.373 |
| glyphs_lookup_and_vertices | 0.431 | 0.486 |
| glyphs_rasterize | 0.000 | 0.008 |
| glyphs_atlas_upload | 0.000 | 0.001 |
| glyphs_vertex_upload | 0.004 | 0.005 |
| quad_vertex_upload | 0.005 | 0.007 |
| staging_copy | 0.013 | 0.016 |
| encode (cmd+pass+draws) | 0.063 | 0.103 |
| submit (submit+recall) | 0.019 | 0.033 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **0.984** | **1.102** |
| **total_render_cpu** | **0.994** | **1.115** |
| sum / total_render_cpu | 99.0% | — |
| gpu_pass (timestamp query) | 0.555 / 0.563 ms | (med / p95) |
| gpu_wait (separate poll wait) | 1.519 | 1.546 |
detail_glyph_split (30 frames, med ms): atlas_lookup=0.265, build_vertices=0.146, layout_iter_and_other=0.532
allocs_render: med=144 p95=338 (1215238 / 1264933 B) | allocs_total: med=158 p95=352 (1221483 / 1271178 B)
uploads: buffer_writes=2/2 (450000/450000 B), glyph_writes=0/1 (0/4864 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=662, rows vis=60 hit=60 shaped=0 evicted=0, glyphs seen=8340 hit=8340 missed=0 drawn=7560

## 200x60 ascii scroll_row (300 frames, 3132x2340 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.003 | 0.005 |
| display_list_compile (outside) | 0.002 | 0.003 |
| begin (viewport+uploads.begin) | 0.000 | 0.001 |
| grid_setup | 0.006 | 0.009 |
| quads (bg+underline+cursor) | 0.113 | 0.124 |
| rows_trim | 0.000 | 0.000 |
| rows_prepare | 0.533 | 0.577 |
| glyphs_lookup_and_vertices | 0.414 | 0.437 |
| glyphs_rasterize | 0.000 | 0.000 |
| glyphs_atlas_upload | 0.000 | 0.000 |
| glyphs_vertex_upload | 0.005 | 0.007 |
| quad_vertex_upload | 0.005 | 0.008 |
| staging_copy | 0.015 | 0.020 |
| encode (cmd+pass+draws) | 0.064 | 0.113 |
| submit (submit+recall) | 0.020 | 0.034 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **1.177** | **1.313** |
| **total_render_cpu** | **1.187** | **1.324** |
| sum / total_render_cpu | 99.1% | — |
| gpu_pass (timestamp query) | 0.554 / 0.562 ms | (med / p95) |
| gpu_wait (separate poll wait) | 1.516 | 1.544 |
detail_glyph_split (30 frames, med ms): atlas_lookup=0.288, build_vertices=0.191, layout_iter_and_other=0.620
allocs_render: med=608 p95=608 (1329804 / 1329804 B) | allocs_total: med=622 p95=622 (1336049 / 1336049 B)
uploads: buffer_writes=2/2 (520200/520200 B), glyph_writes=0/0 (0/0 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=661, rows vis=60 hit=58 shaped=2 evicted=0, glyphs seen=11700 hit=11700 missed=0 drawn=10080

## 200x60 ascii tab_seen (300 frames, 3132x2340 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.003 | 0.005 |
| display_list_compile (outside) | 0.001 | 0.003 |
| begin (viewport+uploads.begin) | 0.000 | 0.001 |
| grid_setup | 0.006 | 0.008 |
| quads (bg+underline+cursor) | 0.115 | 0.125 |
| rows_trim | 0.000 | 0.000 |
| rows_prepare | 0.316 | 0.331 |
| glyphs_lookup_and_vertices | 0.409 | 0.429 |
| glyphs_rasterize | 0.000 | 0.000 |
| glyphs_atlas_upload | 0.000 | 0.000 |
| glyphs_vertex_upload | 0.005 | 0.007 |
| quad_vertex_upload | 0.006 | 0.008 |
| staging_copy | 0.015 | 0.019 |
| encode (cmd+pass+draws) | 0.059 | 0.107 |
| submit (submit+recall) | 0.018 | 0.034 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **0.955** | **1.065** |
| **total_render_cpu** | **0.965** | **1.077** |
| sum / total_render_cpu | 99.0% | — |
| gpu_pass (timestamp query) | 0.554 / 0.561 ms | (med / p95) |
| gpu_wait (separate poll wait) | 1.516 | 1.540 |
detail_glyph_split (30 frames, med ms): atlas_lookup=0.291, build_vertices=0.190, layout_iter_and_other=0.614
allocs_render: med=144 p95=144 (1215194 / 1215194 B) | allocs_total: med=158 p95=158 (1221439 / 1221439 B)
uploads: buffer_writes=2/2 (520200/520200 B), glyph_writes=0/0 (0/0 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=661, rows vis=60 hit=60 shaped=0 evicted=0, glyphs seen=11700 hit=11700 missed=0 drawn=10080

## 200x60 ascii tab_new (300 frames, 3132x2340 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.004 | 0.007 |
| display_list_compile (outside) | 0.003 | 0.004 |
| begin (viewport+uploads.begin) | 0.000 | 0.001 |
| grid_setup | 0.007 | 0.009 |
| quads (bg+underline+cursor) | 0.114 | 0.128 |
| rows_trim | 0.031 | 0.040 |
| rows_prepare | 5.945 | 6.240 |
| glyphs_lookup_and_vertices | 0.410 | 0.437 |
| glyphs_rasterize | 0.000 | 0.000 |
| glyphs_atlas_upload | 0.000 | 0.000 |
| glyphs_vertex_upload | 0.005 | 0.008 |
| quad_vertex_upload | 0.006 | 0.008 |
| staging_copy | 0.016 | 0.020 |
| encode (cmd+pass+draws) | 0.097 | 0.141 |
| submit (submit+recall) | 0.028 | 0.041 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **6.656** | **7.035** |
| **total_render_cpu** | **6.669** | **7.051** |
| sum / total_render_cpu | 99.8% | — |
| gpu_pass (timestamp query) | 0.557 / 0.564 ms | (med / p95) |
| gpu_wait (separate poll wait) | 1.523 | 2.196 |
detail_glyph_split (30 frames, med ms): atlas_lookup=0.286, build_vertices=0.188, layout_iter_and_other=0.608
allocs_render: med=14006 p95=14006 (4649956 / 4649956 B) | allocs_total: med=14020 p95=14020 (4656201 / 4656201 B)
uploads: buffer_writes=2/2 (520200/520200 B), glyph_writes=0/0 (0/0 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=661, rows vis=60 hit=0 shaped=60 evicted=60, glyphs seen=11700 hit=11700 missed=0 drawn=10080

## 200x60 ascii cursor_only (300 frames, 3132x2340 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.003 | 0.005 |
| display_list_compile (outside) | 0.002 | 0.003 |
| begin (viewport+uploads.begin) | 0.000 | 0.001 |
| grid_setup | 0.007 | 0.010 |
| quads (bg+underline+cursor) | 0.117 | 0.127 |
| rows_trim | 0.000 | 0.000 |
| rows_prepare | 0.431 | 0.464 |
| glyphs_lookup_and_vertices | 0.415 | 0.430 |
| glyphs_rasterize | 0.000 | 0.000 |
| glyphs_atlas_upload | 0.000 | 0.000 |
| glyphs_vertex_upload | 0.005 | 0.007 |
| quad_vertex_upload | 0.006 | 0.008 |
| staging_copy | 0.016 | 0.020 |
| encode (cmd+pass+draws) | 0.073 | 0.113 |
| submit (submit+recall) | 0.022 | 0.034 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **1.081** | **1.201** |
| **total_render_cpu** | **1.091** | **1.212** |
| sum / total_render_cpu | 99.1% | — |
| gpu_pass (timestamp query) | 0.553 / 0.560 ms | (med / p95) |
| gpu_wait (separate poll wait) | 1.519 | 1.550 |
detail_glyph_split (30 frames, med ms): atlas_lookup=0.292, build_vertices=0.192, layout_iter_and_other=0.622
allocs_render: med=379 p95=379 (1272682 / 1272682 B) | allocs_total: med=393 p95=393 (1278927 / 1278927 B)
uploads: buffer_writes=2/2 (520200/520200 B), glyph_writes=0/0 (0/0 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=661, rows vis=60 hit=59 shaped=1 evicted=0, glyphs seen=11700 hit=11700 missed=0 drawn=10080

## 200x60 ascii one_cell (300 frames, 3132x2340 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.004 | 0.005 |
| display_list_compile (outside) | 0.002 | 0.003 |
| begin (viewport+uploads.begin) | 0.001 | 0.001 |
| grid_setup | 0.007 | 0.009 |
| quads (bg+underline+cursor) | 0.120 | 0.125 |
| rows_trim | 0.000 | 0.000 |
| rows_prepare | 0.321 | 0.436 |
| glyphs_lookup_and_vertices | 0.416 | 0.429 |
| glyphs_rasterize | 0.000 | 0.013 |
| glyphs_atlas_upload | 0.000 | 0.001 |
| glyphs_vertex_upload | 0.006 | 0.007 |
| quad_vertex_upload | 0.007 | 0.008 |
| staging_copy | 0.016 | 0.020 |
| encode (cmd+pass+draws) | 0.081 | 0.112 |
| submit (submit+recall) | 0.024 | 0.035 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **1.000** | **1.129** |
| **total_render_cpu** | **1.011** | **1.139** |
| sum / total_render_cpu | 98.9% | — |
| gpu_pass (timestamp query) | 0.553 / 0.561 ms | (med / p95) |
| gpu_wait (separate poll wait) | 1.527 | 1.553 |
detail_glyph_split (30 frames, med ms): atlas_lookup=0.284, build_vertices=0.187, layout_iter_and_other=0.603
allocs_render: med=144 p95=388 (1215194 / 1281493 B) | allocs_total: med=158 p95=402 (1221439 / 1287738 B)
uploads: buffer_writes=2/2 (520560/520560 B), glyph_writes=0/1 (0/4864 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=662, rows vis=60 hit=60 shaped=0 evicted=0, glyphs seen=11700 hit=11700 missed=0 drawn=10080

## 287x158 half-cjk scroll_row (300 frames, 4494x6162 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.005 | 0.007 |
| display_list_compile (outside) | 0.003 | 0.004 |
| begin (viewport+uploads.begin) | 0.001 | 0.002 |
| grid_setup | 0.024 | 0.028 |
| quads (bg+underline+cursor) | 0.407 | 0.428 |
| rows_trim | 0.000 | 0.000 |
| rows_prepare | 1.417 | 1.484 |
| glyphs_lookup_and_vertices | 2.095 | 2.686 |
| glyphs_rasterize | 0.000 | 0.036 |
| glyphs_atlas_upload | 0.000 | 0.004 |
| glyphs_vertex_upload | 0.016 | 0.023 |
| quad_vertex_upload | 0.023 | 0.029 |
| staging_copy | 0.052 | 0.061 |
| encode (cmd+pass+draws) | 0.107 | 0.143 |
| submit (submit+recall) | 0.030 | 0.039 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **4.181** | **4.841** |
| **total_render_cpu** | **4.211** | **4.873** |
| sum / total_render_cpu | 99.3% | — |
| gpu_pass (timestamp query) | 2.076 / 2.083 ms | (med / p95) |
| gpu_wait (separate poll wait) | 3.031 | 4.117 |
detail_glyph_split (30 frames, med ms): atlas_lookup=1.043, build_vertices=0.552, layout_iter_and_other=2.845
allocs_render: med=634 p95=736 (4863814 / 4872526 B) | allocs_total: med=648 p95=750 (4870059 / 4878771 B)
uploads: buffer_writes=2/2 (1619544/1619544 B), glyph_writes=0/2 (0/13312 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=2213, rows vis=158 hit=156 shaped=2 evicted=0, glyphs seen=32548 hit=32548 missed=0 drawn=29388

## 287x158 half-cjk tab_seen (300 frames, 4494x6162 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.005 | 0.008 |
| display_list_compile (outside) | 0.003 | 0.004 |
| begin (viewport+uploads.begin) | 0.001 | 0.002 |
| grid_setup | 0.025 | 0.034 |
| quads (bg+underline+cursor) | 0.411 | 0.453 |
| rows_trim | 0.000 | 0.000 |
| rows_prepare | 1.226 | 1.343 |
| glyphs_lookup_and_vertices | 2.001 | 3.078 |
| glyphs_rasterize | 0.000 | 0.000 |
| glyphs_atlas_upload | 0.000 | 0.000 |
| glyphs_vertex_upload | 0.016 | 0.024 |
| quad_vertex_upload | 0.023 | 0.029 |
| staging_copy | 0.052 | 0.062 |
| encode (cmd+pass+draws) | 0.111 | 0.149 |
| submit (submit+recall) | 0.033 | 0.042 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **3.897** | **5.114** |
| **total_render_cpu** | **3.930** | **5.147** |
| sum / total_render_cpu | 99.2% | — |
| gpu_pass (timestamp query) | 2.084 / 2.089 ms | (med / p95) |
| gpu_wait (separate poll wait) | 3.045 | 4.196 |
detail_glyph_split (30 frames, med ms): atlas_lookup=1.023, build_vertices=0.558, layout_iter_and_other=2.467
allocs_render: med=250 p95=250 (4758342 / 4758342 B) | allocs_total: med=264 p95=264 (4764587 / 4764587 B)
uploads: buffer_writes=2/2 (1619544/1619544 B), glyph_writes=0/0 (0/0 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=2213, rows vis=158 hit=158 shaped=0 evicted=0, glyphs seen=32548 hit=32548 missed=0 drawn=29388

## 287x158 half-cjk tab_new (300 frames, 4494x6162 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.006 | 0.008 |
| display_list_compile (outside) | 0.003 | 0.004 |
| begin (viewport+uploads.begin) | 0.001 | 0.003 |
| grid_setup | 0.026 | 0.034 |
| quads (bg+underline+cursor) | 0.413 | 0.502 |
| rows_trim | 0.360 | 0.554 |
| rows_prepare | 14.884 | 18.310 |
| glyphs_lookup_and_vertices | 2.492 | 3.711 |
| glyphs_rasterize | 0.000 | 0.000 |
| glyphs_atlas_upload | 0.000 | 0.000 |
| glyphs_vertex_upload | 0.017 | 0.025 |
| quad_vertex_upload | 0.022 | 0.028 |
| staging_copy | 0.051 | 0.062 |
| encode (cmd+pass+draws) | 0.141 | 0.175 |
| submit (submit+recall) | 0.039 | 0.052 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **18.673** | **22.810** |
| **total_render_cpu** | **18.711** | **22.856** |
| sum / total_render_cpu | 99.8% | — |
| gpu_pass (timestamp query) | 2.075 / 2.083 ms | (med / p95) |
| gpu_wait (separate poll wait) | 3.046 | 4.106 |
detail_glyph_split (30 frames, med ms): atlas_lookup=0.975, build_vertices=0.541, layout_iter_and_other=2.399
allocs_render: med=31376 p95=31376 (13247366 / 13247366 B) | allocs_total: med=31390 p95=31390 (13253611 / 13253611 B)
uploads: buffer_writes=2/2 (1619544/1619544 B), glyph_writes=0/0 (0/0 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=2213, rows vis=158 hit=0 shaped=158 evicted=158, glyphs seen=32548 hit=32548 missed=0 drawn=29388

## 287x158 half-cjk cursor_only (300 frames, 4494x6162 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.004 | 0.007 |
| display_list_compile (outside) | 0.002 | 0.004 |
| begin (viewport+uploads.begin) | 0.001 | 0.001 |
| grid_setup | 0.025 | 0.031 |
| quads (bg+underline+cursor) | 0.397 | 0.419 |
| rows_trim | 0.000 | 0.000 |
| rows_prepare | 1.288 | 1.371 |
| glyphs_lookup_and_vertices | 1.712 | 2.049 |
| glyphs_rasterize | 0.000 | 0.000 |
| glyphs_atlas_upload | 0.000 | 0.000 |
| glyphs_vertex_upload | 0.015 | 0.022 |
| quad_vertex_upload | 0.024 | 0.028 |
| staging_copy | 0.052 | 0.062 |
| encode (cmd+pass+draws) | 0.102 | 0.137 |
| submit (submit+recall) | 0.029 | 0.037 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **3.631** | **4.052** |
| **total_render_cpu** | **3.658** | **4.081** |
| sum / total_render_cpu | 99.3% | — |
| gpu_pass (timestamp query) | 2.082 / 2.088 ms | (med / p95) |
| gpu_wait (separate poll wait) | 3.043 | 4.128 |
detail_glyph_split (30 frames, med ms): atlas_lookup=0.933, build_vertices=0.541, layout_iter_and_other=1.991
allocs_render: med=442 p95=446 (4811078 / 4811322 B) | allocs_total: med=456 p95=460 (4817323 / 4817567 B)
uploads: buffer_writes=2/2 (1619544/1619544 B), glyph_writes=0/0 (0/0 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=2213, rows vis=158 hit=157 shaped=1 evicted=0, glyphs seen=32548 hit=32548 missed=0 drawn=29388

## 287x158 half-cjk one_cell (300 frames, 4494x6162 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.004 | 0.007 |
| display_list_compile (outside) | 0.002 | 0.004 |
| begin (viewport+uploads.begin) | 0.001 | 0.001 |
| grid_setup | 0.024 | 0.031 |
| quads (bg+underline+cursor) | 0.396 | 0.420 |
| rows_trim | 0.000 | 0.000 |
| rows_prepare | 1.190 | 1.313 |
| glyphs_lookup_and_vertices | 1.692 | 2.082 |
| glyphs_rasterize | 0.000 | 0.015 |
| glyphs_atlas_upload | 0.000 | 0.003 |
| glyphs_vertex_upload | 0.014 | 0.023 |
| quad_vertex_upload | 0.024 | 0.028 |
| staging_copy | 0.052 | 0.060 |
| encode (cmd+pass+draws) | 0.098 | 0.140 |
| submit (submit+recall) | 0.029 | 0.041 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **3.528** | **4.030** |
| **total_render_cpu** | **3.557** | **4.066** |
| sum / total_render_cpu | 99.2% | — |
| gpu_pass (timestamp query) | 2.079 / 2.085 ms | (med / p95) |
| gpu_wait (separate poll wait) | 3.041 | 4.094 |
detail_glyph_split (30 frames, med ms): atlas_lookup=0.955, build_vertices=0.544, layout_iter_and_other=2.020
allocs_render: med=250 p95=492 (4758342 / 4824049 B) | allocs_total: med=264 p95=506 (4764587 / 4830294 B)
uploads: buffer_writes=2/2 (1619904/1619904 B), glyph_writes=0/1 (0/4864 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=2214, rows vis=158 hit=158 shaped=0 evicted=0, glyphs seen=32548 hit=32548 missed=0 drawn=29388

## 287x158 ascii scroll_row (300 frames, 4494x6162 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.005 | 0.006 |
| display_list_compile (outside) | 0.003 | 0.004 |
| begin (viewport+uploads.begin) | 0.001 | 0.001 |
| grid_setup | 0.025 | 0.030 |
| quads (bg+underline+cursor) | 0.405 | 0.428 |
| rows_trim | 0.000 | 0.000 |
| rows_prepare | 1.508 | 1.585 |
| glyphs_lookup_and_vertices | 1.563 | 1.649 |
| glyphs_rasterize | 0.000 | 0.000 |
| glyphs_atlas_upload | 0.000 | 0.000 |
| glyphs_vertex_upload | 0.020 | 0.028 |
| quad_vertex_upload | 0.023 | 0.028 |
| staging_copy | 0.061 | 0.070 |
| encode (cmd+pass+draws) | 0.101 | 0.131 |
| submit (submit+recall) | 0.030 | 0.041 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **3.749** | **3.950** |
| **total_render_cpu** | **3.780** | **3.983** |
| sum / total_render_cpu | 99.2% | — |
| gpu_pass (timestamp query) | 2.035 / 2.041 ms | (med / p95) |
| gpu_wait (separate poll wait) | 3.038 | 4.060 |
detail_glyph_split (30 frames, med ms): atlas_lookup=1.089, build_vertices=0.718, layout_iter_and_other=2.312
allocs_render: med=884 p95=884 (4931012 / 4931012 B) | allocs_total: med=898 p95=898 (4937257 / 4937257 B)
uploads: buffer_writes=2/2 (1884984/1884984 B), glyph_writes=0/0 (0/0 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=2213, rows vis=158 hit=156 shaped=2 evicted=0, glyphs seen=45188 hit=45188 missed=0 drawn=38868

## 287x158 ascii tab_seen (300 frames, 4494x6162 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.005 | 0.006 |
| display_list_compile (outside) | 0.003 | 0.004 |
| begin (viewport+uploads.begin) | 0.001 | 0.001 |
| grid_setup | 0.025 | 0.031 |
| quads (bg+underline+cursor) | 0.393 | 0.415 |
| rows_trim | 0.000 | 0.000 |
| rows_prepare | 1.195 | 1.247 |
| glyphs_lookup_and_vertices | 1.552 | 1.620 |
| glyphs_rasterize | 0.000 | 0.000 |
| glyphs_atlas_upload | 0.000 | 0.000 |
| glyphs_vertex_upload | 0.020 | 0.028 |
| quad_vertex_upload | 0.024 | 0.029 |
| staging_copy | 0.062 | 0.072 |
| encode (cmd+pass+draws) | 0.101 | 0.135 |
| submit (submit+recall) | 0.031 | 0.041 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **3.402** | **3.573** |
| **total_render_cpu** | **3.435** | **3.605** |
| sum / total_render_cpu | 99.0% | — |
| gpu_pass (timestamp query) | 2.035 / 2.040 ms | (med / p95) |
| gpu_wait (separate poll wait) | 3.046 | 4.110 |
detail_glyph_split (30 frames, med ms): atlas_lookup=1.107, build_vertices=0.725, layout_iter_and_other=2.327
allocs_render: med=250 p95=250 (4758298 / 4758298 B) | allocs_total: med=264 p95=264 (4764543 / 4764543 B)
uploads: buffer_writes=2/2 (1884984/1884984 B), glyph_writes=0/0 (0/0 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=2213, rows vis=158 hit=158 shaped=0 evicted=0, glyphs seen=45188 hit=45188 missed=0 drawn=38868

## 287x158 ascii tab_new (300 frames, 4494x6162 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.006 | 0.007 |
| display_list_compile (outside) | 0.003 | 0.004 |
| begin (viewport+uploads.begin) | 0.001 | 0.002 |
| grid_setup | 0.026 | 0.031 |
| quads (bg+underline+cursor) | 0.402 | 0.424 |
| rows_trim | 0.107 | 0.218 |
| rows_prepare | 23.140 | 23.835 |
| glyphs_lookup_and_vertices | 1.604 | 1.704 |
| glyphs_rasterize | 0.000 | 0.000 |
| glyphs_atlas_upload | 0.000 | 0.000 |
| glyphs_vertex_upload | 0.020 | 0.030 |
| quad_vertex_upload | 0.021 | 0.024 |
| staging_copy | 0.058 | 0.067 |
| encode (cmd+pass+draws) | 0.132 | 0.157 |
| submit (submit+recall) | 0.038 | 0.049 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **25.552** | **26.370** |
| **total_render_cpu** | **25.596** | **26.410** |
| sum / total_render_cpu | 99.8% | — |
| gpu_pass (timestamp query) | 2.032 / 2.041 ms | (med / p95) |
| gpu_wait (separate poll wait) | 3.051 | 4.138 |
detail_glyph_split (30 frames, med ms): atlas_lookup=1.107, build_vertices=0.729, layout_iter_and_other=2.418
allocs_render: med=50180 p95=50191 (18393188 / 18589700 B) | allocs_total: med=50194 p95=50205 (18399433 / 18595945 B)
uploads: buffer_writes=2/2 (1884984/1884984 B), glyph_writes=0/0 (0/0 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=2213, rows vis=158 hit=0 shaped=158 evicted=158, glyphs seen=45188 hit=45188 missed=0 drawn=38868

## 287x158 ascii cursor_only (300 frames, 4494x6162 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.006 | 0.007 |
| display_list_compile (outside) | 0.003 | 0.004 |
| begin (viewport+uploads.begin) | 0.001 | 0.002 |
| grid_setup | 0.026 | 0.035 |
| quads (bg+underline+cursor) | 0.411 | 0.466 |
| rows_trim | 0.000 | 0.000 |
| rows_prepare | 1.416 | 1.620 |
| glyphs_lookup_and_vertices | 1.612 | 1.824 |
| glyphs_rasterize | 0.000 | 0.000 |
| glyphs_atlas_upload | 0.000 | 0.000 |
| glyphs_vertex_upload | 0.021 | 0.030 |
| quad_vertex_upload | 0.024 | 0.029 |
| staging_copy | 0.062 | 0.074 |
| encode (cmd+pass+draws) | 0.116 | 0.152 |
| submit (submit+recall) | 0.034 | 0.047 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **3.722** | **4.143** |
| **total_render_cpu** | **3.753** | **4.178** |
| sum / total_render_cpu | 99.2% | — |
| gpu_pass (timestamp query) | 2.036 / 2.041 ms | (med / p95) |
| gpu_wait (separate poll wait) | 3.039 | 4.091 |
detail_glyph_split (30 frames, med ms): atlas_lookup=1.126, build_vertices=0.740, layout_iter_and_other=2.380
allocs_render: med=570 p95=570 (4844838 / 4844838 B) | allocs_total: med=584 p95=584 (4851083 / 4851083 B)
uploads: buffer_writes=2/2 (1884984/1884984 B), glyph_writes=0/0 (0/0 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=2213, rows vis=158 hit=157 shaped=1 evicted=0, glyphs seen=45188 hit=45188 missed=0 drawn=38868

## 287x158 ascii one_cell (300 frames, 4494x6162 px, cell 7.83x19.50 lp)
| part | median (ms) | p95 (ms) |
|---|---:|---:|
| layout (outside renderer) | 0.005 | 0.006 |
| display_list_compile (outside) | 0.003 | 0.004 |
| begin (viewport+uploads.begin) | 0.001 | 0.001 |
| grid_setup | 0.025 | 0.031 |
| quads (bg+underline+cursor) | 0.400 | 0.418 |
| rows_trim | 0.000 | 0.000 |
| rows_prepare | 1.198 | 1.396 |
| glyphs_lookup_and_vertices | 1.565 | 1.625 |
| glyphs_rasterize | 0.000 | 0.016 |
| glyphs_atlas_upload | 0.000 | 0.002 |
| glyphs_vertex_upload | 0.020 | 0.029 |
| quad_vertex_upload | 0.024 | 0.028 |
| staging_copy | 0.061 | 0.070 |
| encode (cmd+pass+draws) | 0.104 | 0.134 |
| submit (submit+recall) | 0.031 | 0.043 |
| atlas_trim | 0.000 | 0.000 |
| **sum_cpu_parts** | **3.443** | **3.677** |
| **total_render_cpu** | **3.474** | **3.710** |
| sum / total_render_cpu | 99.1% | — |
| gpu_pass (timestamp query) | 2.036 / 2.042 ms | (med / p95) |
| gpu_wait (separate poll wait) | 3.040 | 4.032 |
detail_glyph_split (30 frames, med ms): atlas_lookup=1.101, build_vertices=0.722, layout_iter_and_other=2.316
allocs_render: med=250 p95=579 (4758298 / 4853649 B) | allocs_total: med=264 p95=593 (4764543 / 4859894 B)
uploads: buffer_writes=2/2 (1885344/1885344 B), glyph_writes=0/1 (0/4864 B), atlas_grows_total=0, staging_created_total=0, target_created_total=0
counts (med): quads=2214, rows vis=158 hit=158 shaped=0 evicted=0, glyphs seen=45188 hit=45188 missed=0 drawn=38868

uptime_after: 21:03  up 2 days,  3:39, 2 users, load averages: 11.36 16.53 22.18

</details>

## Limits

- Offscreen `Rgba8Unorm` target only; does not include swapchain acquire or
  present time.
- Synthetic screens use random hex words (and random Han codepoints from a
  3,000-character range) with frequent color changes. Color does not split
  shaping (`Attrs::compatible` ignores color), though random words hit a word
  cache far less than real terminal output.
- Tested on one adapter (Apple M1 Max / Metal) while macOS background daemons
  were active (load average 16.19 → 11.36 on 10 cores); other adapters,
  Linux, and Windows were not measured.
- `scroll_row` shifts the bottom row under a fixed cursor coordinate, so
  `rows_shaped` is 2 per frame (the new bottom row and the row that moved off
  the cursor).
- `detail_glyph_split` calls `Instant::now()` twice per glyph across
  8,340–45,188 glyphs/frame, which inflates `layout_iter_and_other` in that
  30-frame pass; the main 300-frame timings do not enable `detail_glyph_timing`.
