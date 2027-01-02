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
  Any unmeasured remainder (such as command validation, loop overhead, scissor
  calculation, or one-time `TextRenderer::new`) is named explicitly.
- **Glyph breakdown without clock distortion.** During the main 300+ frame
  runs, per-glyph misses (`get_image_uncached` rasterization and atlas
  allocation/upload) and the single vertex-buffer upload are timed directly,
  while atlas hits and vertex construction are grouped into
  `glyphs_lookup_and_vertices_ns` with zero per-glyph `Instant::now()` calls.
  A separate short pass enables `detail_glyph_timing` to split
  `glyphs_lookup_and_vertices_ns` into atlas lookup, vertex building, and
  `layout_runs` iteration.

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
with both **half ASCII / half Chinese** and **ASCII only**, for **300 frames**
each (after warm-up):

1. `scroll_row`: an agent prints without a pause — one new row at the bottom
   of each frame (the most common case).
2. `tab_seen` and `tab_new`: switching tabs to another full screen that was
   already cached (`tab_seen`) and to a brand-new screen (`tab_new`).
3. `cursor_only`: nothing changed except the cursor position.
4. `one_cell`: one key press — a single cell changed.

For each situation the benchmark reports:

- Layout (`LayoutEngine::compute`) and display-list compile
  (`ExtendedDisplayList::compile_with_interaction`), measured outside the
  renderer.
- Renderer CPU total and each disjoint CPU part (median and p95, ms):
  `begin`, `grid_setup`, `quads`, `rows_trim`, `rows_prepare`,
  `glyphs_lookup_and_vertices`, `glyphs_rasterize`, `glyphs_atlas_upload`,
  `glyphs_vertex_upload`, `quad_vertex_upload`, `staging_copy`, `encode`,
  `submit`, `atlas_trim`.
- Sum of CPU parts vs `total_cpu_ns` (must be within 10%).
- GPU render-pass time from timestamp queries (median and p95, ms) and GPU wait
  time (separate columns).
- Allocations (count and bytes) via a `#[global_allocator]` counting wrapper.
- GPU uploads (buffer writes/bytes, glyph writes/bytes, atlas grows, staging
  and target buffers created) and grid row / glyph cache hit counts.

## Results

*(Pending benchmark run on a real adapter.)*
