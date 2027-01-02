//! Per-frame terminal rendering breakdown (issue #663, measurement only).
//!
//! Measures offscreen terminal frames in a release build using the opt-in
//! `frame-profile` feature. Requires a real GPU adapter; prints "did not run"
//! and exits 2 if no usable adapter is available.
//!
//! ```sh
//! CARGO_BUILD_JOBS=2 cargo run --locked --release \
//!   -p surface-wgpu --features frame-profile \
//!   --example terminal_frame_bench -- [font file [family]]
//! ```

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;
use surface::{
    Cell, CellCursor, CellCursorShape, CellFlags, CellGrid, Color, ExtendedDisplayList, FontFamily,
    LayoutEngine, Length, MicroDom, Node, Role, Style, TextMeasurer, TextStyle,
};
use surface_wgpu::{FrameProfile, Renderer};

const FRAMES: usize = 300;
const DETAIL_FRAMES: usize = 30;
const FONT_SIZE: f32 = 13.0;
const SCALE: f32 = 2.0;

static ALLOCATIONS: AtomicU64 = AtomicU64::new(0);
static ALLOC_BYTES: AtomicU64 = AtomicU64::new(0);

struct Counting;

// SAFETY: forwards every call directly to the system allocator.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Relaxed);
        ALLOC_BYTES.fetch_add(layout.size() as u64, Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Relaxed);
        ALLOC_BYTES.fetch_add(new_size as u64, Relaxed);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

#[derive(Clone, Copy)]
enum Script {
    Ascii,
    HalfChinese,
}

impl Script {
    fn label(self) -> &'static str {
        match self {
            Self::Ascii => "ascii",
            Self::HalfChinese => "half-cjk",
        }
    }
}

#[derive(Clone, Copy)]
enum Situation {
    ScrollRow,
    TabSeen,
    TabNew,
    CursorOnly,
    OneCell,
}

impl Situation {
    const ALL: [Self; 5] = [
        Self::ScrollRow,
        Self::TabSeen,
        Self::TabNew,
        Self::CursorOnly,
        Self::OneCell,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::ScrollRow => "scroll_row",
            Self::TabSeen => "tab_seen",
            Self::TabNew => "tab_new",
            Self::CursorOnly => "cursor_only",
            Self::OneCell => "one_cell",
        }
    }
}

fn make_row(columns: usize, seed: u32, row_idx: u32, script: Script) -> Vec<Cell> {
    let mut x = seed
        .wrapping_mul(7919)
        .wrapping_add(row_idx.wrapping_mul(104_729))
        .wrapping_add(1);
    let mut row = Vec::with_capacity(columns);
    let words = columns / 7;
    for word in 0..words {
        x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let fg = Color::rgb(
            (x >> 24) as u8 | 64,
            (x >> 16) as u8 | 64,
            (x >> 8) as u8 | 64,
        );
        // Include occasional backgrounds and underlines like a real terminal UI.
        let bg = if word.is_multiple_of(9) {
            Color::rgb(28, 36, 48)
        } else {
            Color::rgb(16, 18, 24)
        };
        let mut flags = CellFlags::NONE;
        if word.is_multiple_of(11) {
            flags |= CellFlags::UNDERLINE;
        }
        let is_cjk = matches!(script, Script::HalfChinese) && word < words / 2;
        if is_cjk {
            for by in [8, 12, 16] {
                let c = char::from_u32(0x4e00 + (x >> by) % 3000).expect("valid Han");
                row.push(Cell::new(c, fg, bg).flags(flags | CellFlags::WIDE));
                row.push(Cell::new(' ', fg, bg).flags(flags));
            }
        } else {
            let hex = format!("{:06x}", x >> 8);
            for ch in hex.chars() {
                row.push(Cell::new(ch, fg, bg).flags(flags));
            }
        }
        row.push(Cell::new(' ', fg, bg));
    }
    row.resize(
        columns,
        Cell::new(' ', Color::rgb(220, 220, 220), Color::rgb(16, 18, 24)),
    );
    row
}

fn make_screen(columns: usize, rows: usize, seed: u32, script: Script) -> Vec<Cell> {
    let mut cells = Vec::with_capacity(columns * rows);
    for r in 0..rows {
        cells.extend(make_row(columns, seed, r as u32, script));
    }
    cells
}

fn build_grid(
    columns: usize,
    rows: usize,
    cells: Vec<Cell>,
    family: &FontFamily,
    cursor_col: u32,
    cursor_row: u32,
) -> CellGrid {
    CellGrid::new(columns as u32, rows as u32, cells)
        .expect("valid grid")
        .font_family(family.clone())
        .font_size(FONT_SIZE)
        .ligatures(false)
        .cursor(Some(CellCursor {
            column: cursor_col,
            row: cursor_row,
            shape: CellCursorShape::Block,
            color: Color::rgb(240, 240, 245),
            text_color: Color::rgb(16, 18, 24),
        }))
}

fn percentile(sorted: &[u64], pct: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() - 1) as f64 * pct).round() as usize;
    sorted[idx.min(sorted.len() - 1)] as f64
}

fn stats_ms(values: &mut [u64]) -> (f64, f64) {
    values.sort_unstable();
    (
        percentile(values, 0.50) / 1e6,
        percentile(values, 0.95) / 1e6,
    )
}

fn stats_u64(values: &mut [u64]) -> (u64, u64) {
    values.sort_unstable();
    (
        percentile(values, 0.50).round() as u64,
        percentile(values, 0.95).round() as u64,
    )
}

struct Samples {
    layout_ns: Vec<u64>,
    compile_ns: Vec<u64>,
    total_cpu_ns: Vec<u64>,
    sum_cpu_ns: Vec<u64>,
    begin_ns: Vec<u64>,
    grid_setup_ns: Vec<u64>,
    quads_ns: Vec<u64>,
    rows_trim_ns: Vec<u64>,
    rows_prepare_ns: Vec<u64>,
    glyphs_lv_ns: Vec<u64>,
    glyphs_rast_ns: Vec<u64>,
    glyphs_atlas_up_ns: Vec<u64>,
    glyphs_vert_up_ns: Vec<u64>,
    quad_vert_up_ns: Vec<u64>,
    staging_copy_ns: Vec<u64>,
    encode_ns: Vec<u64>,
    submit_ns: Vec<u64>,
    atlas_trim_ns: Vec<u64>,
    gpu_ts_ns: Vec<u64>,
    gpu_wait_ns: Vec<u64>,
    allocs_render: Vec<u64>,
    alloc_bytes_render: Vec<u64>,
    allocs_total: Vec<u64>,
    alloc_bytes_total: Vec<u64>,
    buffer_writes: Vec<u64>,
    buffer_bytes: Vec<u64>,
    glyph_writes: Vec<u64>,
    glyph_bytes: Vec<u64>,
    rows_visible: Vec<u64>,
    rows_hit: Vec<u64>,
    rows_shaped: Vec<u64>,
    rows_evicted: Vec<u64>,
    glyphs_seen: Vec<u64>,
    glyphs_hit: Vec<u64>,
    glyphs_missed: Vec<u64>,
    glyphs_drawn: Vec<u64>,
    quad_count: Vec<u64>,
    atlas_grows_total: u64,
    staging_created_total: u64,
    target_created_total: u64,
}

impl Samples {
    fn with_capacity(n: usize) -> Self {
        Self {
            layout_ns: Vec::with_capacity(n),
            compile_ns: Vec::with_capacity(n),
            total_cpu_ns: Vec::with_capacity(n),
            sum_cpu_ns: Vec::with_capacity(n),
            begin_ns: Vec::with_capacity(n),
            grid_setup_ns: Vec::with_capacity(n),
            quads_ns: Vec::with_capacity(n),
            rows_trim_ns: Vec::with_capacity(n),
            rows_prepare_ns: Vec::with_capacity(n),
            glyphs_lv_ns: Vec::with_capacity(n),
            glyphs_rast_ns: Vec::with_capacity(n),
            glyphs_atlas_up_ns: Vec::with_capacity(n),
            glyphs_vert_up_ns: Vec::with_capacity(n),
            quad_vert_up_ns: Vec::with_capacity(n),
            staging_copy_ns: Vec::with_capacity(n),
            encode_ns: Vec::with_capacity(n),
            submit_ns: Vec::with_capacity(n),
            atlas_trim_ns: Vec::with_capacity(n),
            gpu_ts_ns: Vec::with_capacity(n),
            gpu_wait_ns: Vec::with_capacity(n),
            allocs_render: Vec::with_capacity(n),
            alloc_bytes_render: Vec::with_capacity(n),
            allocs_total: Vec::with_capacity(n),
            alloc_bytes_total: Vec::with_capacity(n),
            buffer_writes: Vec::with_capacity(n),
            buffer_bytes: Vec::with_capacity(n),
            glyph_writes: Vec::with_capacity(n),
            glyph_bytes: Vec::with_capacity(n),
            rows_visible: Vec::with_capacity(n),
            rows_hit: Vec::with_capacity(n),
            rows_shaped: Vec::with_capacity(n),
            rows_evicted: Vec::with_capacity(n),
            glyphs_seen: Vec::with_capacity(n),
            glyphs_hit: Vec::with_capacity(n),
            glyphs_missed: Vec::with_capacity(n),
            glyphs_drawn: Vec::with_capacity(n),
            quad_count: Vec::with_capacity(n),
            atlas_grows_total: 0,
            staging_created_total: 0,
            target_created_total: 0,
        }
    }

    fn push(&mut self, s: &FrameSample) {
        let p = &s.profile;
        self.layout_ns.push(s.layout_ns);
        self.compile_ns.push(s.compile_ns);
        self.total_cpu_ns.push(p.total_cpu_ns);
        self.sum_cpu_ns.push(p.sum_cpu_ns());
        self.begin_ns.push(p.begin_ns);
        self.grid_setup_ns.push(p.grid_setup_ns);
        self.quads_ns.push(p.quads_ns);
        self.rows_trim_ns.push(p.rows_trim_ns);
        self.rows_prepare_ns.push(p.rows_prepare_ns);
        self.glyphs_lv_ns.push(p.glyphs_lookup_and_vertices_ns);
        self.glyphs_rast_ns.push(p.glyphs_rasterize_ns);
        self.glyphs_atlas_up_ns.push(p.glyphs_atlas_upload_ns);
        self.glyphs_vert_up_ns.push(p.glyphs_vertex_upload_ns);
        self.quad_vert_up_ns.push(p.quad_vertex_upload_ns);
        self.staging_copy_ns.push(p.staging_copy_ns);
        self.encode_ns.push(p.encode_ns);
        self.submit_ns.push(p.submit_ns);
        self.atlas_trim_ns.push(p.atlas_trim_ns);
        if let Some(ts) = s.gpu_ts {
            self.gpu_ts_ns.push(ts);
        }
        self.gpu_wait_ns.push(s.gpu_wait_ns);
        self.allocs_render.push(s.allocs_render);
        self.alloc_bytes_render.push(s.alloc_bytes_render);
        self.allocs_total.push(s.allocs_total);
        self.alloc_bytes_total.push(s.alloc_bytes_total);
        self.buffer_writes.push(p.buffer_writes);
        self.buffer_bytes.push(p.buffer_bytes);
        self.glyph_writes.push(p.glyph_writes);
        self.glyph_bytes.push(p.glyph_bytes);
        self.rows_visible.push(p.grid_rows_visible);
        self.rows_hit.push(p.grid_rows_hit);
        self.rows_shaped.push(p.grid_rows_shaped);
        self.rows_evicted.push(p.grid_rows_evicted);
        self.glyphs_seen.push(p.glyphs_seen);
        self.glyphs_hit.push(p.glyphs_hit);
        self.glyphs_missed.push(p.glyphs_missed);
        self.glyphs_drawn.push(p.glyphs_drawn);
        self.quad_count.push(p.quad_count);
        self.atlas_grows_total += p.atlas_grows;
        self.staging_created_total += p.staging_buffers_created;
        self.target_created_total += p.target_buffers_created;
    }
}

struct FrameSample {
    layout_ns: u64,
    compile_ns: u64,
    profile: FrameProfile,
    gpu_ts: Option<u64>,
    gpu_wait_ns: u64,
    allocs_render: u64,
    alloc_bytes_render: u64,
    allocs_total: u64,
    alloc_bytes_total: u64,
}

struct TargetSurface<'a> {
    view: &'a wgpu::TextureView,
    width_px: u32,
    height_px: u32,
    width_lp: f32,
    height_lp: f32,
}

struct BenchEnv<'a> {
    instance: &'a wgpu::Instance,
    adapter_info: &'a wgpu::AdapterInfo,
    expected_timestamps: bool,
    format: wgpu::TextureFormat,
    font_bytes: &'a [u8],
    family: &'a FontFamily,
}

fn render_one(
    renderer: &mut Renderer,
    layout: &mut LayoutEngine,
    target: &TargetSurface<'_>,
    grid: CellGrid,
) -> FrameSample {
    let alloc_t0 = (ALLOCATIONS.load(Relaxed), ALLOC_BYTES.load(Relaxed));
    let node = Node::new(Role::Group, "terminal")
        .id("term")
        .cell_grid(grid)
        .styled(
            Style::column()
                .width(Length::Px(target.width_lp))
                .height(Length::Px(target.height_lp)),
        );
    let dom = MicroDom::new(node);
    let l0 = Instant::now();
    let computed = layout
        .compute(&dom, target.width_lp, target.height_lp, &mut renderer.text)
        .expect("layout");
    let layout_ns = l0.elapsed().as_nanos() as u64;
    let c0 = Instant::now();
    let list = ExtendedDisplayList::compile_with_interaction(
        &dom,
        &computed,
        None,
        &Default::default(),
        Default::default(),
    );
    let compile_ns = c0.elapsed().as_nanos() as u64;

    let alloc_r0 = (ALLOCATIONS.load(Relaxed), ALLOC_BYTES.load(Relaxed));
    renderer
        .render_extended(&list, target.view, target.width_px, target.height_px, SCALE)
        .expect("render");
    let alloc_r1 = (ALLOCATIONS.load(Relaxed), ALLOC_BYTES.load(Relaxed));
    let profile = renderer.take_frame_profile().expect("frame profile");

    let wait_start = Instant::now();
    let gpu_ts = if renderer.supports_gpu_timestamps() {
        renderer.read_last_gpu_time_ns()
    } else {
        renderer.device.poll(wgpu::Maintain::Wait);
        None
    };
    let gpu_wait_ns = wait_start.elapsed().as_nanos() as u64;

    FrameSample {
        layout_ns,
        compile_ns,
        profile,
        gpu_ts,
        gpu_wait_ns,
        allocs_render: alloc_r1.0 - alloc_r0.0,
        alloc_bytes_render: alloc_r1.1 - alloc_r0.1,
        allocs_total: alloc_r1.0 - alloc_t0.0,
        alloc_bytes_total: alloc_r1.1 - alloc_t0.1,
    }
}

fn run_situation(
    env: &BenchEnv<'_>,
    columns: usize,
    rows: usize,
    script: Script,
    situation: Situation,
) -> bool {
    let adapter = pollster::block_on(Renderer::request(env.instance, None))
        .expect("native GPU adapter is required");
    let info = adapter.get_info();
    assert_eq!(info.name, env.adapter_info.name, "adapter changed");
    assert_eq!(
        info.device_type, env.adapter_info.device_type,
        "adapter device_type changed"
    );
    assert_eq!(
        info.backend, env.adapter_info.backend,
        "adapter backend changed"
    );
    assert_eq!(
        adapter.features().contains(wgpu::Features::TIMESTAMP_QUERY),
        env.expected_timestamps,
        "adapter TIMESTAMP_QUERY changed"
    );
    let mut renderer = pollster::block_on(Renderer::new(&adapter, env.format)).expect("renderer");
    renderer.text.add_font(env.font_bytes.to_vec());
    let style = TextStyle {
        family: env.family.clone(),
        ..TextStyle::new(FONT_SIZE)
    };
    let cell = renderer.text.cell_metrics(&style);
    let width_lp = (columns as f32 * cell.width).ceil();
    let height_lp = (rows as f32 * cell.height).ceil();
    let width_px = (width_lp * SCALE).ceil() as u32;
    let height_px = (height_lp * SCALE).ceil() as u32;
    let texture = renderer.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("terminal_frame_bench"),
        size: wgpu::Extent3d {
            width: width_px,
            height: height_px,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: env.format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let target = TargetSurface {
        view: &view,
        width_px,
        height_px,
        width_lp,
        height_lp,
    };
    let mut layout = LayoutEngine::default();

    // Prepare deterministic screen buffers for each situation.
    let base_a = make_screen(columns, rows, 1, script);
    let base_b = make_screen(columns, rows, 2, script);
    let scroll_pool: Vec<Cell> = if matches!(situation, Situation::ScrollRow) {
        let mut pool = Vec::with_capacity(columns * (rows + FRAMES + DETAIL_FRAMES + 4));
        for r in 0..(rows + FRAMES + DETAIL_FRAMES + 4) {
            pool.extend(make_row(columns, 100, r as u32, script));
        }
        pool
    } else {
        Vec::new()
    };

    let make_grid = |frame: usize| -> CellGrid {
        match situation {
            Situation::ScrollRow => {
                let start = frame * columns;
                let cells = scroll_pool[start..start + rows * columns].to_vec();
                build_grid(columns, rows, cells, env.family, 0, (rows - 1) as u32)
            }
            Situation::TabSeen => {
                let cells = if frame.is_multiple_of(2) {
                    base_a.clone()
                } else {
                    base_b.clone()
                };
                build_grid(columns, rows, cells, env.family, 0, (rows - 1) as u32)
            }
            Situation::TabNew => {
                let cells = make_screen(columns, rows, 10_000 + frame as u32, script);
                build_grid(columns, rows, cells, env.family, 0, (rows - 1) as u32)
            }
            Situation::CursorOnly => {
                let col = (frame % columns) as u32;
                let row = ((frame / columns) % rows) as u32;
                build_grid(columns, rows, base_a.clone(), env.family, col, row)
            }
            Situation::OneCell => {
                let mut cells = base_a.clone();
                let idx = (rows - 1) * columns;
                let ch = (b'A' + (frame % 26) as u8) as char;
                cells[idx] = Cell::new(ch, Color::rgb(255, 220, 120), Color::rgb(16, 18, 24));
                build_grid(columns, rows, cells, env.family, 1, (rows - 1) as u32)
            }
        }
    };

    // Warm up renderer pipelines, glyph atlas (for seen situations), and row cache.
    // For `tab_seen`, end warmup on screen A (frame 2) so measured frame 1 starts on B (3).
    let mut last_tab: Option<usize> = None;
    match situation {
        Situation::TabSeen => {
            for w in 0..3 {
                last_tab = Some(w % 2);
                let _ = render_one(&mut renderer, &mut layout, &target, make_grid(w));
            }
        }
        Situation::TabNew => {
            let _ = render_one(
                &mut renderer,
                &mut layout,
                &target,
                build_grid(columns, rows, base_a.clone(), env.family, 0, 0),
            );
        }
        _ => {
            for _ in 0..3 {
                let _ = render_one(&mut renderer, &mut layout, &target, make_grid(0));
            }
        }
    }

    let mut samples = Samples::with_capacity(FRAMES);
    for frame in 1..=FRAMES {
        if matches!(situation, Situation::TabSeen) {
            let tab = frame % 2;
            assert_ne!(
                last_tab,
                Some(tab),
                "tab_seen must switch to the other cached screen on every measured frame"
            );
            last_tab = Some(tab);
        }
        let s = render_one(&mut renderer, &mut layout, &target, make_grid(frame));
        samples.push(&s);
    }

    // Separate short pass to split glyphs_lookup_and_vertices into atlas lookup vs vertices.
    renderer.set_detail_glyph_timing(true);
    let mut det_lookup = Vec::with_capacity(DETAIL_FRAMES);
    let mut det_build = Vec::with_capacity(DETAIL_FRAMES);
    let mut det_rest = Vec::with_capacity(DETAIL_FRAMES);
    for i in 0..DETAIL_FRAMES {
        let frame = FRAMES + 1 + i;
        let s = render_one(&mut renderer, &mut layout, &target, make_grid(frame));
        let p = &s.profile;
        det_lookup.push(p.glyphs_atlas_lookup_ns);
        det_build.push(p.glyphs_build_vertices_ns);
        let rest = p
            .glyphs_lookup_and_vertices_ns
            .saturating_sub(p.glyphs_atlas_lookup_ns + p.glyphs_build_vertices_ns);
        det_rest.push(rest);
    }
    renderer.set_detail_glyph_timing(false);

    let (tot_med, tot_p95) = stats_ms(&mut samples.total_cpu_ns);
    let (sum_med, sum_p95) = stats_ms(&mut samples.sum_cpu_ns);
    let sum_pct = if tot_med > 0.0 {
        sum_med / tot_med * 100.0
    } else {
        100.0
    };
    let (lay_med, lay_p95) = stats_ms(&mut samples.layout_ns);
    let (cmp_med, cmp_p95) = stats_ms(&mut samples.compile_ns);
    let (beg_med, beg_p95) = stats_ms(&mut samples.begin_ns);
    let (gst_med, gst_p95) = stats_ms(&mut samples.grid_setup_ns);
    let (qds_med, qds_p95) = stats_ms(&mut samples.quads_ns);
    let (trm_med, trm_p95) = stats_ms(&mut samples.rows_trim_ns);
    let (rpr_med, rpr_p95) = stats_ms(&mut samples.rows_prepare_ns);
    let (glv_med, glv_p95) = stats_ms(&mut samples.glyphs_lv_ns);
    let (grs_med, grs_p95) = stats_ms(&mut samples.glyphs_rast_ns);
    let (gau_med, gau_p95) = stats_ms(&mut samples.glyphs_atlas_up_ns);
    let (gvu_med, gvu_p95) = stats_ms(&mut samples.glyphs_vert_up_ns);
    let (qvu_med, qvu_p95) = stats_ms(&mut samples.quad_vert_up_ns);
    let (stg_med, stg_p95) = stats_ms(&mut samples.staging_copy_ns);
    let (enc_med, enc_p95) = stats_ms(&mut samples.encode_ns);
    let (sub_med, sub_p95) = stats_ms(&mut samples.submit_ns);
    let (atr_med, atr_p95) = stats_ms(&mut samples.atlas_trim_ns);
    let (wat_med, wat_p95) = stats_ms(&mut samples.gpu_wait_ns);
    let ts_supported = renderer.supports_gpu_timestamps();
    let ts_count = samples.gpu_ts_ns.len();
    let mut complete = true;
    let gpu_str = if !ts_supported {
        "did not run".to_owned()
    } else if ts_count != FRAMES {
        complete = false;
        format!("incomplete ({ts_count}/{FRAMES} samples)")
    } else {
        let (gm, gp) = stats_ms(&mut samples.gpu_ts_ns);
        format!("{gm:.3} / {gp:.3} ms (n={ts_count}/{FRAMES})")
    };

    let (ar_med, ar_p95) = stats_u64(&mut samples.allocs_render);
    let (abr_med, abr_p95) = stats_u64(&mut samples.alloc_bytes_render);
    let (at_med, at_p95) = stats_u64(&mut samples.allocs_total);
    let (abt_med, abt_p95) = stats_u64(&mut samples.alloc_bytes_total);
    let (bw_med, bw_p95) = stats_u64(&mut samples.buffer_writes);
    let (bb_med, bb_p95) = stats_u64(&mut samples.buffer_bytes);
    let (gw_med, gw_p95) = stats_u64(&mut samples.glyph_writes);
    let (gb_med, gb_p95) = stats_u64(&mut samples.glyph_bytes);
    let (rv_med, _) = stats_u64(&mut samples.rows_visible);
    let (rh_med, _) = stats_u64(&mut samples.rows_hit);
    let (rs_med, _) = stats_u64(&mut samples.rows_shaped);
    let (re_med, _) = stats_u64(&mut samples.rows_evicted);
    let (gs_med, _) = stats_u64(&mut samples.glyphs_seen);
    let (gh_med, _) = stats_u64(&mut samples.glyphs_hit);
    let (gm_med, _) = stats_u64(&mut samples.glyphs_missed);
    let (gd_med, _) = stats_u64(&mut samples.glyphs_drawn);
    let (qc_med, _) = stats_u64(&mut samples.quad_count);

    let (dl_med, _) = stats_ms(&mut det_lookup);
    let (db_med, _) = stats_ms(&mut det_build);
    let (dr_med, _) = stats_ms(&mut det_rest);

    println!(
        "\n## {columns}x{rows} {} {} ({FRAMES} frames, {width_px}x{height_px} px, cell {cell:.2}x{cell_h:.2} lp)",
        script.label(),
        situation.label(),
        cell = cell.width,
        cell_h = cell.height,
    );
    println!("| part | median (ms) | p95 (ms) |");
    println!("|---|---:|---:|");
    println!("| layout (outside renderer) | {lay_med:.3} | {lay_p95:.3} |");
    println!("| display_list_compile (outside) | {cmp_med:.3} | {cmp_p95:.3} |");
    println!("| begin (viewport+uploads.begin) | {beg_med:.3} | {beg_p95:.3} |");
    println!("| grid_setup | {gst_med:.3} | {gst_p95:.3} |");
    println!("| quads (bg+underline+cursor) | {qds_med:.3} | {qds_p95:.3} |");
    println!("| rows_trim | {trm_med:.3} | {trm_p95:.3} |");
    println!("| rows_prepare | {rpr_med:.3} | {rpr_p95:.3} |");
    println!("| glyphs_lookup_and_vertices | {glv_med:.3} | {glv_p95:.3} |");
    println!("| glyphs_rasterize | {grs_med:.3} | {grs_p95:.3} |");
    println!("| glyphs_atlas_upload | {gau_med:.3} | {gau_p95:.3} |");
    println!("| glyphs_vertex_upload | {gvu_med:.3} | {gvu_p95:.3} |");
    println!("| quad_vertex_upload | {qvu_med:.3} | {qvu_p95:.3} |");
    println!("| staging_copy | {stg_med:.3} | {stg_p95:.3} |");
    println!("| encode (cmd+pass+draws) | {enc_med:.3} | {enc_p95:.3} |");
    println!("| submit (submit+recall) | {sub_med:.3} | {sub_p95:.3} |");
    println!("| atlas_trim | {atr_med:.3} | {atr_p95:.3} |");
    println!("| **sum_cpu_parts** | **{sum_med:.3}** | **{sum_p95:.3}** |");
    println!("| **total_render_cpu** | **{tot_med:.3}** | **{tot_p95:.3}** |");
    println!("| sum / total_render_cpu | {sum_pct:.1}% | — |");
    println!("| gpu_pass (timestamp query) | {gpu_str} | (med / p95) |");
    println!("| gpu_wait (separate poll wait) | {wat_med:.3} | {wat_p95:.3} |");
    println!(
        "detail_glyph_split ({DETAIL_FRAMES} frames, med ms): atlas_lookup={dl_med:.3}, build_vertices={db_med:.3}, layout_iter_and_other={dr_med:.3}"
    );
    println!(
        "allocs_render: med={ar_med} p95={ar_p95} ({abr_med} / {abr_p95} B) | allocs_total: med={at_med} p95={at_p95} ({abt_med} / {abt_p95} B)"
    );
    println!(
        "uploads: buffer_writes={bw_med}/{bw_p95} ({bb_med}/{bb_p95} B), glyph_writes={gw_med}/{gw_p95} ({gb_med}/{gb_p95} B), atlas_grows_total={}, staging_created_total={}, target_created_total={}",
        samples.atlas_grows_total, samples.staging_created_total, samples.target_created_total
    );
    println!(
        "counts (med): quads={qc_med}, rows vis={rv_med} hit={rh_med} shaped={rs_med} evicted={re_med}, glyphs seen={gs_med} hit={gh_med} missed={gm_med} drawn={gd_med}"
    );
    complete
}

fn main() {
    let mut args = std::env::args().skip(1);
    let font_path = args
        .next()
        .unwrap_or_else(|| "/System/Library/Fonts/Menlo.ttc".to_owned());
    let family_name = args.next().unwrap_or_else(|| "Menlo".to_owned());
    let font_bytes = match std::fs::read(&font_path) {
        Ok(bytes) => bytes,
        Err(err) => {
            eprintln!("did not run: cannot read font {font_path}: {err}");
            std::process::exit(2);
        }
    };
    let family = FontFamily::Named(family_name.clone());

    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends: wgpu::Backends::PRIMARY,
        ..Default::default()
    });
    let adapter = match pollster::block_on(Renderer::request(&instance, None)) {
        Ok(adapter) => adapter,
        Err(err) => {
            eprintln!("did not run: no GPU adapter ({err})");
            std::process::exit(2);
        }
    };
    let info = adapter.get_info();
    if info.device_type == wgpu::DeviceType::Cpu {
        eprintln!(
            "did not run: software adapter {:?} ({:?})",
            info.name, info.device_type
        );
        std::process::exit(2);
    }
    let has_ts = adapter.features().contains(wgpu::Features::TIMESTAMP_QUERY);
    println!(
        "adapter: {} ({:?}, {:?}), timestamp_query={has_ts}, font={font_path} ({family_name}), font_size={FONT_SIZE}, scale={SCALE}, frames={FRAMES}",
        info.name, info.device_type, info.backend
    );

    let format = wgpu::TextureFormat::Rgba8Unorm;
    let env = BenchEnv {
        instance: &instance,
        adapter_info: &info,
        expected_timestamps: has_ts,
        format,
        font_bytes: &font_bytes,
        family: &family,
    };
    let mut all_complete = true;
    for (columns, rows) in [(200usize, 60usize), (287usize, 158usize)] {
        for script in [Script::HalfChinese, Script::Ascii] {
            for situation in Situation::ALL {
                all_complete &= run_situation(&env, columns, rows, script, situation);
            }
        }
    }
    if !all_complete {
        eprintln!("incomplete GPU timestamp samples detected");
        std::process::exit(1);
    }
}
