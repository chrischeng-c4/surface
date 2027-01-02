//! One ordered wgpu renderer for native GPU surfaces and browser WebGPU.
#[cfg(all(test, feature = "bundled-fonts"))]
mod accent_tests;
mod buffers;
mod cell_grid;
#[doc(hidden)]
pub use cell_grid::cached_grid_rows;

/// Per-frame CPU timings, upload counts/bytes, and row/glyph counters collected
/// when the opt-in `frame-profile` feature is enabled (issue 663).
#[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
#[doc(hidden)]
#[derive(Clone, Debug, Default)]
pub struct FrameProfile {
    pub total_cpu_ns: u64,
    pub begin_ns: u64,
    pub grid_setup_ns: u64,
    pub quads_ns: u64,
    pub rows_trim_ns: u64,
    pub rows_prepare_ns: u64,
    pub glyphs_lookup_and_vertices_ns: u64,
    pub glyphs_rasterize_ns: u64,
    pub glyphs_atlas_upload_ns: u64,
    pub glyphs_vertex_upload_ns: u64,
    pub quad_vertex_upload_ns: u64,
    pub staging_copy_ns: u64,
    pub encode_ns: u64,
    pub submit_ns: u64,
    pub atlas_trim_ns: u64,
    pub grid_rows_visible: u64,
    pub grid_rows_hit: u64,
    pub grid_rows_shaped: u64,
    pub grid_rows_evicted: u64,
    pub quad_count: u64,
    pub glyphs_seen: u64,
    pub glyphs_hit: u64,
    pub glyphs_missed: u64,
    pub glyphs_rasterized: u64,
    pub glyphs_drawn: u64,
    pub atlas_grows: u64,
    pub buffer_writes: u64,
    pub buffer_bytes: u64,
    pub glyph_writes: u64,
    pub glyph_bytes: u64,
    pub staging_buffers_created: u64,
    pub target_buffers_created: u64,
    /// Overlapping split of `glyphs_lookup_and_vertices_ns` populated only when
    /// `Renderer::set_detail_glyph_timing(true)` is active.
    pub glyphs_atlas_lookup_ns: u64,
    pub glyphs_build_vertices_ns: u64,
}

#[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
impl FrameProfile {
    /// Sum of the disjoint CPU phases inside `Renderer::render_ops`.
    pub fn sum_cpu_ns(&self) -> u64 {
        self.begin_ns
            + self.grid_setup_ns
            + self.quads_ns
            + self.rows_trim_ns
            + self.rows_prepare_ns
            + self.glyphs_lookup_and_vertices_ns
            + self.glyphs_rasterize_ns
            + self.glyphs_atlas_upload_ns
            + self.glyphs_vertex_upload_ns
            + self.quad_vertex_upload_ns
            + self.staging_copy_ns
            + self.encode_ns
            + self.submit_ns
            + self.atlas_trim_ns
    }

    fn record_glyph_profile(&mut self, gp: glyphon::GlyphProfile) {
        let split = gp.rasterize_ns + gp.atlas_upload_ns + gp.vertex_upload_ns;
        self.glyphs_lookup_and_vertices_ns += gp.total_ns.saturating_sub(split);
        self.glyphs_rasterize_ns += gp.rasterize_ns;
        self.glyphs_atlas_upload_ns += gp.atlas_upload_ns;
        self.glyphs_vertex_upload_ns += gp.vertex_upload_ns;
        self.glyphs_atlas_lookup_ns += gp.atlas_lookup_ns;
        self.glyphs_build_vertices_ns += gp.build_vertices_ns;
        self.glyphs_seen += gp.glyphs_seen;
        self.glyphs_hit += gp.glyphs_hit;
        self.glyphs_missed += gp.glyphs_missed;
        self.glyphs_rasterized += gp.glyphs_rasterized;
        self.glyphs_drawn += gp.glyphs_drawn;
    }
}

#[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
struct GpuTimer {
    query_set: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    readback: wgpu::Buffer,
    period_ns: f32,
    has_result: bool,
}

#[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
impl GpuTimer {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let query_set = device.create_query_set(&wgpu::QuerySetDescriptor {
            label: Some("Surface frame timestamps"),
            ty: wgpu::QueryType::Timestamp,
            count: 2,
        });
        let resolve = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Surface frame timestamp resolve"),
            size: 16,
            usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Surface frame timestamp readback"),
            size: 16,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Self {
            query_set,
            resolve,
            readback,
            period_ns: queue.get_timestamp_period(),
            has_result: false,
        }
    }

    fn read_ns(&mut self, device: &wgpu::Device) -> Option<u64> {
        if !self.has_result {
            return None;
        }
        self.has_result = false;
        let (tx, rx) = std::sync::mpsc::channel();
        self.readback
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |res| {
                let _ = tx.send(res);
            });
        device.poll(wgpu::Maintain::Wait);
        if rx.recv().ok()?.is_err() {
            return None;
        }
        let data = self.readback.slice(..).get_mapped_range();
        let start = u64::from_le_bytes(data[0..8].try_into().ok()?);
        let end = u64::from_le_bytes(data[8..16].try_into().ok()?);
        drop(data);
        self.readback.unmap();
        Some(((end.saturating_sub(start)) as f64 * f64::from(self.period_ns)).round() as u64)
    }
}
mod cell_shapes;
#[cfg(all(test, feature = "bundled-fonts"))]
mod default_face_tests;
#[cfg(all(test, feature = "bundled-fonts"))]
mod han_fallback_tests;
mod opacity;
mod path;
mod raster;
#[cfg(all(test, feature = "bundled-fonts"))]
mod shape_once_tests;
#[cfg(all(test, feature = "bundled-fonts"))]
mod shaping_order_tests;
#[cfg(all(test, feature = "bundled-fonts"))]
mod shaping_robustness_tests;
mod text;
mod text_cache;
mod wrapped_text;
use glyphon::{
    Cache, Resolution, SwashCache, TextArea, TextAtlas, TextBounds, TextRenderer, Viewport,
};
pub use raster::RasterCacheLimits;
use std::borrow::Cow;
use surface::{
    CellFlags, CellGridPaint, Color, Corners, DisplayList, ExtendedDisplayList, ExtendedPaintOp,
    PaintOp, PathFill, RasterPaint, Rect, TextAlignment, TextSelectionPaint, TextStyle,
};
pub use text::TextSystem;

#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error("no compatible GPU adapter")]
    NoAdapter,
    #[error("GPU device request failed: {0}")]
    Device(#[from] wgpu::RequestDeviceError),
    #[error("text preparation failed: {0}")]
    Prepare(#[from] glyphon::PrepareError),
    #[error("text render failed: {0}")]
    Text(#[from] glyphon::RenderError),
    #[error("invalid render dimensions or scale")]
    Dimensions,
    #[error("capture of {width}x{height} exceeds the {max} pixel side limit")]
    CaptureTooLarge { width: u32, height: u32, max: u32 },
    #[error("capture readback failed: {0}")]
    Readback(String),
}
/// Error returned by the renderer's extended display-list entry points.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ExtendedRenderError {
    #[error(transparent)]
    Render(#[from] RenderError),
    #[error("this renderer does not support an operation in the extended display list")]
    UnsupportedOperation,
    #[error("invalid opacity group: {0}")]
    InvalidOpacityGroup(&'static str),
    #[error("isolated paint groups are not supported on target format {0:?}")]
    OpacityTargetFormat(wgpu::TextureFormat),
    #[error("invalid paint transform: {0}")]
    InvalidPaintTransform(&'static str),
    #[error("raster image of {width}x{height} exceeds the device's {max} pixel side limit")]
    RasterTooLarge { width: u32, height: u32, max: u32 },
}

/// The alignment of a text run, and its option if it wraps at words.
type TextPaint = (Option<TextAlignment>, Option<surface::TextWrap>);

/// The run of a wrapped text with the alignment and the option that paint it.
/// `None` for what the renderer cannot paint: it paints static text only.
fn wrapped_run(text: &surface::WrappedTextPaint) -> Option<(TextRun<'_>, TextPaint)> {
    let fixed = matches!(
        text.run(),
        PaintOp::Text { .. }
            | PaintOp::StyledText {
                multiline: true,
                editable: false,
                ..
            }
    );
    let run = text_run(text.run()).filter(|_| fixed)?;
    Some((run, (text.alignment(), Some(text.wrap()))))
}

/// Largest width or height `Renderer::capture` accepts.
pub const MAX_CAPTURE_SIDE: u32 = 8192;
/// Tightly packed RGBA8 pixels, row 0 at the top.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}
impl Capture {
    /// Reject a size `Renderer::capture` would refuse. Needs no GPU.
    pub fn check_size(width: u32, height: u32) -> Result<(), RenderError> {
        if width == 0 || height == 0 {
            return Err(RenderError::Dimensions);
        }
        if width > MAX_CAPTURE_SIDE || height > MAX_CAPTURE_SIDE {
            return Err(RenderError::CaptureTooLarge {
                width,
                height,
                max: MAX_CAPTURE_SIDE,
            });
        }
        Ok(())
    }
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    position: [f32; 2],
    local: [f32; 2],
    size: [f32; 2],
    color: [f32; 4],
    /// Top-left, top-right, bottom-right, bottom-left.
    radius: [f32; 4],
    stroke: f32,
}
const ATTRS: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![0=>Float32x2,1=>Float32x2,2=>Float32x2,3=>Float32x4,4=>Float32x4,5=>Float32];
const QUAD_UV: [(f32, f32); 6] = [(0., 0.), (1., 0.), (0., 1.), (0., 1.), (1., 0.), (1., 1.)];

fn corner_array(c: &Corners) -> [f32; 4] {
    [c.top_left, c.top_right, c.bottom_right, c.bottom_left]
}
fn color_channels(color: Color, srgb: bool) -> [f32; 4] {
    let channel = |byte: u8| {
        let c = byte as f32 / 255.;
        if !srgb {
            c
        } else if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    [
        channel(color.0),
        channel(color.1),
        channel(color.2),
        color.3 as f32 / 255.,
    ]
}

#[derive(Clone, Copy)]
struct RasterSpace {
    width: u32,
    height: u32,
    scale: f32,
}

impl RasterSpace {
    fn scissor(self, clip: Rect) -> Option<[u32; 4]> {
        let left = (clip.x * self.scale).floor().max(0.).min(self.width as f32) as u32;
        let top = (clip.y * self.scale)
            .floor()
            .max(0.)
            .min(self.height as f32) as u32;
        let right = ((clip.x + clip.width) * self.scale)
            .ceil()
            .max(left as f32)
            .min(self.width as f32) as u32;
        let bottom = ((clip.y + clip.height) * self.scale)
            .ceil()
            .max(top as f32)
            .min(self.height as f32) as u32;
        (right > left && bottom > top).then(|| [left, top, right - left, bottom - top])
    }

    fn text_bounds(self, [left, top, width, height]: [u32; 4], origin_y: f32) -> TextBounds {
        let clip_top = top as f32;
        let clip_bottom = (top + height) as f32;
        // Glyphon compares a physical text origin plus unscaled line offsets
        // to these bounds before clipping its physical glyphs. Expand the
        // bounds in both spaces so visible runs survive that first check.
        let run_edge = |edge| origin_y + (edge - origin_y) / self.scale;
        TextBounds {
            left: left as i32,
            right: (left + width) as i32,
            top: clip_top.min(run_edge(clip_top)).floor() as i32,
            bottom: clip_bottom.max(run_edge(clip_bottom)).ceil() as i32,
        }
    }
}

enum RenderOp<'a> {
    Paint(&'a PaintOp, Option<TextAlignment>),
    BeginGroup(opacity::Effect),
    EndOpacityGroup,
    Fill(&'a PathFill),
    Raster(&'a RasterPaint),
    CellGrid(&'a CellGridPaint),
    TextSelection(&'a TextSelectionPaint),
    RichText(&'a surface::RichTextPaint),
    WrappedText(&'a surface::WrappedTextPaint),
}

#[derive(Clone, Copy)]
enum Draw {
    Quad {
        start: u32,
        scissor: [u32; 4],
    },
    /// `count` vertices of solid quads in one draw call.
    Quads {
        start: u32,
        count: u32,
        scissor: [u32; 4],
    },
    Text {
        index: usize,
        scissor: [u32; 4],
    },
    Fill {
        index: u32,
        clip: Rect,
    },
    Raster {
        index: u32,
        clip: Rect,
    },
}
/// A solid quad covering the render target. Everything samples the
/// interior of the quad shader, so the integer scissors own the edges
/// without introducing antialiasing at a boundary between two regions.
fn solid_selection_quad(vertices: &mut Vec<Vertex>, color: Color, srgb: bool) -> u32 {
    let start = vertices.len() as u32;
    let color = color_channels(color, srgb);
    vertices.extend(QUAD_UV.map(|(u, v)| Vertex {
        position: [u * 2. - 1., 1. - v * 2.],
        local: [0.5; 2],
        size: [1.; 2],
        color,
        radius: [0.; 4],
        stroke: 0.,
    }));
    start
}

/// The `stroke` of a quad that the shader fills with no soft border.
const CRISP_STROKE: f32 = -1.0e9;

/// The triangles of one piece of a character grid.
fn cell_vertices(
    quad: &cell_grid::Quad,
    space: RasterSpace,
    srgb: bool,
    vertices: &mut Vec<Vertex>,
) {
    let [left, top, right, bottom] = quad.edges;
    let color = color_channels(quad.color, srgb);
    let vertex = |[x, y]: [f32; 2], local, size, radius: f32, stroke| Vertex {
        position: [
            x / space.width as f32 * 2. - 1.,
            1. - y / space.height as f32 * 2.,
        ],
        local,
        size,
        color,
        radius: [radius; 4],
        stroke,
    };
    // The shape the shader measures: its origin, size, radius and stroke.
    let (origin, size, radius, stroke) = match quad.kind {
        cell_grid::Kind::Fill => ([left, top], [right - left, bottom - top], 0., CRISP_STROKE),
        cell_grid::Kind::Outline(width) => ([left, top], [right - left, bottom - top], 0., width),
        cell_grid::Kind::Arc {
            frame,
            radius,
            width,
        } => (
            [frame[0], frame[1]],
            [frame[2] - frame[0], frame[3] - frame[1]],
            radius,
            width,
        ),
        cell_grid::Kind::Line { ref points, width } => {
            // A very long box, so only its two long sides are near a pixel.
            let size = [2.0e4, width];
            let point = |index: usize| {
                let (position, side) = points[index];
                vertex(position, [1.0e4, side], size, 0., 0.)
            };
            for index in 1..points.len().saturating_sub(1) {
                vertices.extend([point(0), point(index), point(index + 1)]);
            }
            return;
        }
    };
    vertices.extend(QUAD_UV.map(|(u, v)| {
        let position = [left + u * (right - left), top + v * (bottom - top)];
        let local = [position[0] - origin[0], position[1] - origin[1]];
        vertex(position, local, size, radius, stroke)
    }));
}

/// The paint-time view shared by `Text`, `EditableText` and `StyledText`.
struct TextRun<'a> {
    rect: &'a Rect,
    clip: &'a Rect,
    text: &'a str,
    style: Cow<'a, TextStyle>,
    color: &'a Color,
    scroll: (f32, f32),
    wrap: bool,
}
fn text_run(op: &PaintOp) -> Option<TextRun<'_>> {
    match op {
        PaintOp::Quad { .. }
        | PaintOp::Stroke { .. }
        | PaintOp::Shape { .. }
        | PaintOp::ShapeStroke { .. }
        | PaintOp::Image { .. } => None,
        PaintOp::Text {
            rect,
            clip,
            text,
            font_size,
            color,
        } => Some(TextRun {
            rect,
            clip,
            text,
            style: Cow::Owned(TextStyle::new(*font_size)),
            color,
            scroll: (0., 0.),
            wrap: true,
        }),
        PaintOp::EditableText {
            rect,
            clip,
            text,
            font_size,
            color,
            scroll,
            multiline,
        } => Some(TextRun {
            rect,
            clip,
            text,
            style: Cow::Owned(TextStyle::new(*font_size)),
            color,
            scroll: *scroll,
            wrap: *multiline,
        }),
        PaintOp::StyledText {
            rect,
            clip,
            text,
            style,
            color,
            scroll,
            multiline,
            ..
        } => Some(TextRun {
            rect,
            clip,
            text,
            style: Cow::Borrowed(style),
            color,
            scroll: *scroll,
            wrap: *multiline,
        }),
    }
}
pub struct Renderer {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub text: TextSystem,
    pipeline: wgpu::RenderPipeline,
    path_pipeline: Option<path::Pipeline>,
    raster_pipeline: Option<raster::Pipeline>,
    raster_cache_limits: RasterCacheLimits,
    opacity_compositor: Option<opacity::Compositor>,
    atlas: TextAtlas,
    viewport: Viewport,
    cache: SwashCache,
    text_renderers: Vec<TextRenderer>,
    grid_rows: cell_grid::Rows,
    srgb: bool,
    format: wgpu::TextureFormat,
    uploads: buffers::Uploads,
    vertices: buffers::Target,
    #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
    last_frame_profile: Option<FrameProfile>,
    #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
    detail_glyph_timing: bool,
    #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
    gpu_timer: Option<GpuTimer>,
}
impl Renderer {
    pub async fn request(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
    ) -> Result<wgpu::Adapter, RenderError> {
        instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                compatible_surface: surface,
                force_fallback_adapter: false,
            })
            .await
            .ok_or(RenderError::NoAdapter)
    }
    pub async fn new(
        adapter: &wgpu::Adapter,
        format: wgpu::TextureFormat,
    ) -> Result<Self, RenderError> {
        Self::new_with_raster_cache_limits(adapter, format, RasterCacheLimits::default()).await
    }

    /// Create a renderer with app-specific limits for cached raster textures.
    /// A zero entry or byte limit disables reuse across frames.
    pub async fn new_with_raster_cache_limits(
        adapter: &wgpu::Adapter,
        format: wgpu::TextureFormat,
        raster_cache_limits: RasterCacheLimits,
    ) -> Result<Self, RenderError> {
        #[cfg(any(not(feature = "frame-profile"), target_arch = "wasm32"))]
        let required_features = wgpu::Features::empty();
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        let has_timestamps = adapter.features().contains(wgpu::Features::TIMESTAMP_QUERY);
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        let required_features = if has_timestamps {
            wgpu::Features::TIMESTAMP_QUERY
        } else {
            wgpu::Features::empty()
        };
        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("Surface"),
                    required_features,
                    required_limits: wgpu::Limits::downlevel_defaults()
                        .using_resolution(adapter.limits()),
                    memory_hints: wgpu::MemoryHints::MemoryUsage,
                },
                None,
            )
            .await?;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Surface rounded rectangles"),
            source: wgpu::ShaderSource::Wgsl(include_str!("quad.wgsl").into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Surface quads"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &ATTRS,
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let cache = Cache::new(&device);
        let viewport = Viewport::new(&device, &cache);
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        let gpu_timer = has_timestamps.then(|| GpuTimer::new(&device, &queue));
        let atlas = TextAtlas::with_color_mode(
            &device,
            &queue,
            &cache,
            format,
            if format.is_srgb() {
                glyphon::ColorMode::Accurate
            } else {
                glyphon::ColorMode::Web
            },
        );
        Ok(Self {
            device,
            queue,
            text: TextSystem::default(),
            pipeline,
            path_pipeline: None,
            raster_pipeline: None,
            raster_cache_limits,
            opacity_compositor: None,
            atlas,
            viewport,
            cache: SwashCache::new(),
            text_renderers: Vec::new(),
            grid_rows: cell_grid::Rows::default(),
            srgb: format.is_srgb(),
            format,
            uploads: Default::default(),
            vertices: Default::default(),
            #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
            last_frame_profile: None,
            #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
            detail_glyph_timing: false,
            #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
            gpu_timer,
        })
    }

    /// Take and clear the profile recorded by the most recent frame.
    #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
    #[doc(hidden)]
    pub fn take_frame_profile(&mut self) -> Option<FrameProfile> {
        self.last_frame_profile.take()
    }

    /// Toggle per-glyph `Instant::now()` splits for atlas lookup vs vertex building.
    #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
    #[doc(hidden)]
    pub fn set_detail_glyph_timing(&mut self, enabled: bool) {
        self.detail_glyph_timing = enabled;
        for renderer in &mut self.text_renderers {
            renderer.set_detail_glyph_timing(enabled);
        }
    }

    /// Whether GPU timestamp queries are available on this renderer's device.
    #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
    #[doc(hidden)]
    pub fn supports_gpu_timestamps(&self) -> bool {
        self.gpu_timer.is_some()
    }

    /// Wait for the GPU and read back the render-pass timestamp duration of the
    /// last profiled frame. Keep this separate from CPU frame timings.
    #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
    #[doc(hidden)]
    pub fn read_last_gpu_time_ns(&mut self) -> Option<u64> {
        self.gpu_timer
            .as_mut()
            .and_then(|timer| timer.read_ns(&self.device))
    }
    /// The number of GPU buffers that frames made since this renderer was
    /// created: target, staging and text vertex buffers. A frame of the same
    /// size as an earlier one adds no target or text buffer. It adds a staging
    /// buffer only when all of them are still in use by the GPU.
    ///
    /// The count does not see allocations inside wgpu, such as the staging
    /// buffer of each `write_texture` call for a new image. The texture and
    /// readback buffer of `capture` are not counted either.
    pub fn gpu_buffers_created(&self) -> u64 {
        let text = self
            .text_renderers
            .iter()
            .map(TextRenderer::buffers_created);
        self.uploads.created + text.sum::<u64>()
    }
    /// Render offscreen in the renderer's own format and read back RGBA8.
    pub fn capture(
        &mut self,
        list: &DisplayList,
        width: u32,
        height: u32,
        scale: f32,
    ) -> Result<Capture, RenderError> {
        self.capture_with(width, height, |renderer, target| {
            renderer.render(list, target, width, height, scale)
        })
    }

    /// Render an extended frame offscreen in the renderer's own format and
    /// read back RGBA8.
    pub fn capture_extended(
        &mut self,
        list: &ExtendedDisplayList,
        width: u32,
        height: u32,
        scale: f32,
    ) -> Result<Capture, ExtendedRenderError> {
        self.capture_with(width, height, |renderer, target| {
            renderer.render_extended(list, target, width, height, scale)
        })
    }

    fn capture_with<E: From<RenderError>>(
        &mut self,
        width: u32,
        height: u32,
        draw: impl FnOnce(&mut Self, &wgpu::TextureView) -> Result<(), E>,
    ) -> Result<Capture, E> {
        Capture::check_size(width, height)?;
        let limit = self.device.limits().max_texture_dimension_2d;
        if width > limit || height > limit {
            return Err(RenderError::CaptureTooLarge {
                width,
                height,
                max: limit,
            }
            .into());
        }
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Surface capture"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        draw(self, &texture.create_view(&Default::default()))?;
        let row = width as usize * 4;
        let padded = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Surface capture readback"),
            size: (padded * height as usize) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: Default::default(),
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded as u32),
                    rows_per_image: Some(height),
                },
            },
            size,
        );
        self.queue.submit(Some(encoder.finish()));
        let (tx, rx) = std::sync::mpsc::channel();
        buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.device.poll(wgpu::Maintain::Wait);
        rx.recv()
            .map_err(|e| RenderError::Readback(e.to_string()))?
            .map_err(|e| RenderError::Readback(e.to_string()))?;
        let mapped = buffer.slice(..).get_mapped_range();
        let bgra = matches!(
            self.format,
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
        );
        let mut rgba = Vec::with_capacity(row * height as usize);
        for line in mapped.chunks_exact(padded).take(height as usize) {
            rgba.extend_from_slice(&line[..row]);
        }
        drop(mapped);
        buffer.unmap();
        if bgra {
            for px in rgba.chunks_exact_mut(4) {
                px.swap(0, 2);
            }
        }
        Ok(Capture {
            width,
            height,
            rgba,
        })
    }
    /// Paint every command in order. Text never jumps above later rectangles.
    pub fn render(
        &mut self,
        list: &DisplayList,
        target: &wgpu::TextureView,
        width: u32,
        height: u32,
        scale: f32,
    ) -> Result<(), RenderError> {
        self.render_ops(
            list.ops.iter().map(|op| Ok(RenderOp::Paint(op, None))),
            target,
            width,
            height,
            scale,
            wgpu::Color::BLACK,
        )
    }

    /// Paint ordered commands, including vector fills, rasters and isolated groups.
    pub fn render_extended(
        &mut self,
        list: &ExtendedDisplayList,
        target: &wgpu::TextureView,
        width: u32,
        height: u32,
        scale: f32,
    ) -> Result<(), ExtendedRenderError> {
        self.render_extended_with_clear(list, target, width, height, scale, wgpu::Color::BLACK)
    }

    /// Paint the display list over the supplied clear color.
    pub fn render_extended_with_clear(
        &mut self,
        list: &ExtendedDisplayList,
        target: &wgpu::TextureView,
        width: u32,
        height: u32,
        scale: f32,
        clear: wgpu::Color,
    ) -> Result<(), ExtendedRenderError> {
        opacity::validate(list.ops())?;
        let format = self.format;
        let supports_isolation = opacity::supports_format(format);
        let space = RasterSpace {
            width,
            height,
            scale,
        };
        let begin = |effect: opacity::Effect| {
            if effect.needs_surface() && !supports_isolation {
                return Err(ExtendedRenderError::OpacityTargetFormat(format));
            }
            Ok(RenderOp::BeginGroup(effect))
        };
        let max = self.device.limits().max_texture_dimension_2d;
        self.render_ops(
            list.ops().iter().map(|op| match op {
                ExtendedPaintOp::Legacy(op) => Ok(RenderOp::Paint(op, None)),
                ExtendedPaintOp::AlignedText(text)
                    if matches!(
                        text.run(),
                        PaintOp::Text { .. }
                            | PaintOp::StyledText {
                                multiline: true,
                                ..
                            }
                    ) =>
                {
                    Ok(RenderOp::Paint(text.run(), Some(text.alignment())))
                }
                ExtendedPaintOp::WrappedText(text) if wrapped_run(text).is_some() => {
                    Ok(RenderOp::WrappedText(text))
                }
                ExtendedPaintOp::FillPath(fill) => Ok(RenderOp::Fill(fill)),
                ExtendedPaintOp::BeginOpacityGroup { opacity } => {
                    begin(opacity::Effect::Opacity(*opacity))
                }
                ExtendedPaintOp::BeginTransformGroup { transform } => {
                    begin(opacity::Effect::transform(*transform, space)?)
                }
                ExtendedPaintOp::EndOpacityGroup
                | ExtendedPaintOp::EndRoundedClip
                | ExtendedPaintOp::EndEdgeFade => Ok(RenderOp::EndOpacityGroup),
                ExtendedPaintOp::BeginRoundedClip { rect, clip, radius } => {
                    begin(opacity::Effect::rounded(*rect, *clip, *radius, space)?)
                }
                ExtendedPaintOp::BeginEdgeFade { rect, clip, fade } => {
                    begin(opacity::Effect::edge_fade(*rect, *clip, *fade, space)?)
                }
                ExtendedPaintOp::CellGrid(paint) => Ok(RenderOp::CellGrid(paint)),
                ExtendedPaintOp::RichText(paint) => Ok(RenderOp::RichText(paint)),
                ExtendedPaintOp::Raster(paint) => {
                    let width = paint.image().width();
                    let height = paint.image().height();
                    if width > max || height > max {
                        Err(ExtendedRenderError::RasterTooLarge { width, height, max })
                    } else {
                        Ok(RenderOp::Raster(paint))
                    }
                }
                ExtendedPaintOp::TextSelection(selection)
                    if matches!(
                        selection.run(),
                        PaintOp::EditableText { .. } | PaintOp::StyledText { editable: true, .. }
                    ) && (selection.alignment().is_none()
                        || matches!(
                            selection.run(),
                            PaintOp::StyledText {
                                multiline: true,
                                ..
                            }
                        )) =>
                {
                    Ok(RenderOp::TextSelection(selection))
                }
                _ => Err(ExtendedRenderError::UnsupportedOperation),
            }),
            target,
            width,
            height,
            scale,
            clear,
        )
    }

    fn render_ops<'a, E: From<RenderError>>(
        &mut self,
        ops: impl IntoIterator<Item = Result<RenderOp<'a>, E>>,
        target: &wgpu::TextureView,
        width: u32,
        height: u32,
        scale: f32,
        clear: wgpu::Color,
    ) -> Result<(), E> {
        if width == 0 || height == 0 || !scale.is_finite() || scale <= 0. {
            return Err(RenderError::Dimensions.into());
        }
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        let total_start = std::time::Instant::now();
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        let mut frame_profile = FrameProfile::default();
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        let begin_start = std::time::Instant::now();
        self.viewport
            .update(&self.queue, Resolution { width, height });
        self.uploads.begin(&self.device);
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        {
            let _ = self.uploads.take_profile();
            frame_profile.begin_ns += begin_start.elapsed().as_nanos() as u64;
        }
        let mut vertices = Vec::new();
        let mut draws = Vec::new();
        let space = RasterSpace {
            width,
            height,
            scale,
        };
        let mut paths = path::Frame::default();
        let mut rasters = raster::Frame::default();
        let mut next_text_renderer = 0;
        let mut schedule = opacity::Schedule::new();
        self.grid_rows.begin_frame();
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        {
            let rp = self.grid_rows.take_profile();
            frame_profile.rows_trim_ns += rp.trim_ns;
            frame_profile.grid_rows_evicted += rp.rows_evicted;
        }
        for op in ops {
            let (op, alignment) = match op? {
                RenderOp::BeginGroup(effect) => {
                    schedule.begin(effect, draws.len());
                    continue;
                }
                RenderOp::EndOpacityGroup => {
                    schedule.end(draws.len());
                    continue;
                }
                _ if schedule.hidden() => continue,
                RenderOp::Paint(op, alignment) => (op, alignment),
                RenderOp::WrappedText(text) => {
                    let (run, paint) = wrapped_run(text).expect("validated static text run");
                    if let Some(scissor) = space.scissor(*run.clip) {
                        self.prepare_text_run(
                            space,
                            &run,
                            paint,
                            [(scissor, *run.color)],
                            &mut next_text_renderer,
                            &mut draws,
                            #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
                            &mut frame_profile,
                        )?;
                    }
                    continue;
                }
                RenderOp::TextSelection(selection) => {
                    let regions = selection.pixel_regions(scale, (width, height));
                    if regions.is_empty() {
                        continue;
                    }
                    let colors = selection.colors();
                    if colors.background.3 != 0 && regions.iter().any(|region| region.selected) {
                        let start =
                            solid_selection_quad(&mut vertices, colors.background, self.srgb);
                        draws.extend(regions.iter().filter(|region| region.selected).map(
                            |region| Draw::Quad {
                                start,
                                scissor: region.scissor,
                            },
                        ));
                    }
                    let run = text_run(selection.run()).expect("validated editable text run");
                    let ordinary = *run.color;
                    self.prepare_text_run(
                        space,
                        &run,
                        (selection.alignment(), None),
                        regions.into_iter().map(|region| {
                            let ink = if region.selected {
                                colors.foreground
                            } else {
                                ordinary
                            };
                            (region.scissor, ink)
                        }),
                        &mut next_text_renderer,
                        &mut draws,
                        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
                        &mut frame_profile,
                    )?;
                    continue;
                }
                RenderOp::Fill(fill) => {
                    if let Some(index) = paths.push(fill, space, self.srgb) {
                        draws.push(Draw::Fill {
                            index,
                            clip: fill.clip(),
                        });
                    }
                    continue;
                }
                RenderOp::Raster(paint) => {
                    let pipeline = self.raster_pipeline.get_or_insert_with(|| {
                        raster::Pipeline::new(&self.device, self.format, self.raster_cache_limits)
                    });
                    if let Some(index) =
                        rasters.push(paint, space, pipeline, &self.device, &self.queue)
                    {
                        draws.push(Draw::Raster {
                            index,
                            clip: paint.clip(),
                        });
                    }
                    continue;
                }
                RenderOp::CellGrid(paint) => {
                    self.prepare_cell_grid(
                        space,
                        paint,
                        &mut vertices,
                        &mut next_text_renderer,
                        &mut draws,
                        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
                        &mut frame_profile,
                    )?;
                    continue;
                }
                RenderOp::RichText(paint) => {
                    let Some(scissor) = space.scissor(paint.clip) else {
                        continue;
                    };
                    let buffer = self.text.rich_buffer(
                        &paint.spans,
                        &paint.style,
                        paint.default_color,
                        Some(paint.rect.width),
                    );
                    let left = paint.rect.x * space.scale;
                    let top = paint.rect.y * space.scale;
                    let index = next_text_renderer;
                    next_text_renderer += 1;
                    while self.text_renderers.len() <= index {
                        #[cfg_attr(
                            any(not(feature = "frame-profile"), target_arch = "wasm32"),
                            allow(unused_mut)
                        )]
                        let mut tr = TextRenderer::new(
                            &mut self.atlas,
                            &self.device,
                            Default::default(),
                            None,
                        );
                        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
                        tr.set_detail_glyph_timing(self.detail_glyph_timing);
                        self.text_renderers.push(tr);
                    }
                    let c = paint.default_color;
                    self.text_renderers[index]
                        .prepare_with_upload(
                            &self.device,
                            &mut self.text.fonts,
                            &mut self.atlas,
                            &self.viewport,
                            [TextArea {
                                buffer: &buffer,
                                left,
                                top,
                                scale: space.scale,
                                bounds: space.text_bounds(scissor, top),
                                default_color: glyphon::Color::rgba(c.0, c.1, c.2, c.3),
                                custom_glyphs: &[],
                            }],
                            &mut self.cache,
                            &mut self.uploads,
                        )
                        .map_err(RenderError::from)?;
                    #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
                    frame_profile
                        .record_glyph_profile(self.text_renderers[index].take_glyph_profile());
                    draws.push(Draw::Text { index, scissor });
                    continue;
                }
            };
            match op {
                PaintOp::Quad { .. }
                | PaintOp::Stroke { .. }
                | PaintOp::Shape { .. }
                | PaintOp::ShapeStroke { .. } => {
                    let (rect, clip, radii, stroke, color) = match op {
                        PaintOp::Quad {
                            rect,
                            clip,
                            radius,
                            color,
                        } => (rect, clip, [*radius; 4], 0., color),
                        PaintOp::Stroke {
                            rect,
                            clip,
                            radius,
                            width,
                            color,
                        } => (rect, clip, [*radius; 4], *width, color),
                        PaintOp::Shape {
                            rect,
                            clip,
                            corners,
                            color,
                        } => (rect, clip, corner_array(corners), 0., color),
                        PaintOp::ShapeStroke {
                            rect,
                            clip,
                            corners,
                            width,
                            color,
                        } => (rect, clip, corner_array(corners), *width, color),
                        _ => unreachable!("only rectangle ops reach this arm"),
                    };
                    let Some(scissor) = space.scissor(*clip) else {
                        continue;
                    };
                    // The shader clamps again. Clamping here keeps fully rounded
                    // radii (f32::MAX) out of vertex interpolation.
                    let limit = rect.width.min(rect.height) * 0.5;
                    let radius = radii.map(|r| r.min(limit));
                    let start = vertices.len() as u32;
                    for (u, v) in QUAD_UV {
                        let x = (rect.x + u * rect.width) * scale;
                        let y = (rect.y + v * rect.height) * scale;
                        vertices.push(Vertex {
                            position: [x / width as f32 * 2. - 1., 1. - y / height as f32 * 2.],
                            local: [u * rect.width, v * rect.height],
                            size: [rect.width, rect.height],
                            color: color_channels(*color, self.srgb),
                            radius,
                            stroke,
                        });
                    }
                    draws.push(Draw::Quad { start, scissor });
                }
                PaintOp::Text { .. }
                | PaintOp::EditableText { .. }
                | PaintOp::StyledText { .. } => {
                    let Some(run) = text_run(op) else {
                        continue;
                    };
                    let Some(scissor) = space.scissor(*run.clip) else {
                        continue;
                    };
                    self.prepare_text_run(
                        space,
                        &run,
                        (alignment, None),
                        [(scissor, *run.color)],
                        &mut next_text_renderer,
                        &mut draws,
                        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
                        &mut frame_profile,
                    )?;
                }
                PaintOp::Image { .. } => {
                    // External image handle ids are opaque to the default
                    // renderer; skip cleanly without panicking (#69).
                }
            }
        }
        self.grid_rows.end_frame();
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        {
            let rp = self.grid_rows.take_profile();
            frame_profile.rows_trim_ns += rp.trim_ns;
            frame_profile.grid_rows_evicted += rp.rows_evicted;
        }
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        let upload_start = std::time::Instant::now();
        let path_buffers = (!paths.is_empty()).then(|| {
            let pipeline = self
                .path_pipeline
                .get_or_insert_with(|| path::Pipeline::new(&self.device, self.format));
            (
                paths.upload(&self.device, &mut self.uploads, pipeline),
                pipeline,
            )
        });
        let raster_buffers = self
            .raster_pipeline
            .as_mut()
            .and_then(|pipeline| rasters.upload(&self.device, &mut self.uploads, pipeline));
        // A list with only text has no vertices, and draws no quad.
        let vertex_buffer = (!vertices.is_empty()).then(|| {
            let (buffer, _) = self.vertices.upload(
                &self.device,
                &mut self.uploads,
                "Surface frame vertices",
                wgpu::BufferUsages::VERTEX,
                bytemuck::cast_slice(&vertices),
            );
            buffer
        });
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        {
            frame_profile.quad_vertex_upload_ns += upload_start.elapsed().as_nanos() as u64;
        }
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        let enc_create_start = std::time::Instant::now();
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Surface frame"),
            });
        schedule.finish(draws.len());
        let groups = &schedule.groups;
        let compositor = if groups.is_empty() {
            None
        } else {
            let max = self.device.limits().max_texture_dimension_2d;
            if width > max || height > max {
                return Err(RenderError::Dimensions.into());
            }
            Some(
                self.opacity_compositor
                    .get_or_insert_with(|| opacity::Compositor::new(&self.device, self.format))
                    .prepare(
                        &self.device,
                        &mut self.uploads,
                        self.format,
                        width,
                        height,
                        groups,
                    ),
            )
        };
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        {
            frame_profile.encode_ns += enc_create_start.elapsed().as_nanos() as u64;
        }
        self.uploads.record(&self.device, &mut encoder);
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        {
            let up = self.uploads.take_profile();
            frame_profile.staging_copy_ns += up.staging_copy_ns;
            frame_profile.encode_ns += up.record_encode_ns;
            frame_profile.buffer_writes += up.buffer_writes;
            frame_profile.buffer_bytes += up.buffer_bytes;
            frame_profile.glyph_writes += up.glyph_writes;
            frame_profile.glyph_bytes += up.glyph_bytes;
            frame_profile.atlas_grows += up.atlas_grows;
            frame_profile.staging_buffers_created += up.staging_created;
            frame_profile.target_buffers_created += up.target_created;
        }
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        let pass_enc_start = std::time::Instant::now();
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        let record_timestamp = schedule.passes.len() == 1 && self.gpu_timer.is_some();
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        if let Some(timer) = &mut self.gpu_timer {
            timer.has_result = false;
        }
        for stage in schedule.passes {
            let view = if stage.depth == 0 {
                target
            } else {
                compositor
                    .as_ref()
                    .expect("group surface prepared")
                    .view(stage.depth)
            };
            let load = if stage.clear {
                wgpu::LoadOp::Clear(if stage.depth == 0 {
                    clear
                } else {
                    wgpu::Color::TRANSPARENT
                })
            } else {
                wgpu::LoadOp::Load
            };
            let range = stage.draws;
            let composite = stage.composite;
            #[cfg(any(not(feature = "frame-profile"), target_arch = "wasm32"))]
            let timestamp_writes = None;
            #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
            let timestamp_writes = if record_timestamp {
                self.gpu_timer
                    .as_ref()
                    .map(|timer| wgpu::RenderPassTimestampWrites {
                        query_set: &timer.query_set,
                        beginning_of_pass_write_index: Some(0),
                        end_of_pass_write_index: Some(1),
                    })
            } else {
                None
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Surface paint"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes,
                occlusion_query_set: None,
            });
            if let Some(index) = composite {
                compositor
                    .as_ref()
                    .expect("group surface prepared")
                    .composite(&mut pass, index, &groups[index]);
            }
            for &draw in &draws[range] {
                match draw {
                    Draw::Quad {
                        start,
                        scissor: [left, top, width, height],
                    } => {
                        pass.set_scissor_rect(left, top, width, height);
                        pass.set_pipeline(&self.pipeline);
                        let vertex_buffer = vertex_buffer.as_ref().expect("quad vertices");
                        pass.set_vertex_buffer(0, vertex_buffer.slice(..));
                        pass.draw(start..start + 6, 0..1);
                    }
                    Draw::Quads {
                        start,
                        count,
                        scissor: [left, top, width, height],
                    } => {
                        pass.set_scissor_rect(left, top, width, height);
                        pass.set_pipeline(&self.pipeline);
                        let vertex_buffer = vertex_buffer.as_ref().expect("quad vertices");
                        pass.set_vertex_buffer(0, vertex_buffer.slice(..));
                        pass.draw(start..start + count, 0..1);
                    }
                    Draw::Fill { index, clip } => {
                        let Some([left, top, width, height]) = space.scissor(clip) else {
                            continue;
                        };
                        if let Some((buffers, pipeline)) = &path_buffers {
                            pass.set_scissor_rect(left, top, width, height);
                            buffers.draw(&mut pass, pipeline, index);
                        }
                    }
                    Draw::Raster { index, clip } => {
                        let Some([left, top, width, height]) = space.scissor(clip) else {
                            continue;
                        };
                        if let (Some(buffers), Some(pipeline)) =
                            (&raster_buffers, &self.raster_pipeline)
                        {
                            pass.set_scissor_rect(left, top, width, height);
                            buffers.draw(&mut pass, pipeline, index);
                        }
                    }
                    Draw::Text {
                        index,
                        scissor: [left, top, width, height],
                    } => {
                        // Clip to the true physical bounds after Glyphon's
                        // expanded run and glyph selection.
                        pass.set_scissor_rect(left, top, width, height);
                        self.text_renderers[index]
                            .render(&self.atlas, &self.viewport, &mut pass)
                            .map_err(RenderError::from)?;
                    }
                }
            }
        }
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        if record_timestamp {
            if let Some(timer) = &mut self.gpu_timer {
                encoder.resolve_query_set(&timer.query_set, 0..2, &timer.resolve, 0);
                encoder.copy_buffer_to_buffer(&timer.resolve, 0, &timer.readback, 0, 16);
                timer.has_result = true;
            }
        }
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        let cmd_buf = encoder.finish();
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        {
            frame_profile.encode_ns += pass_enc_start.elapsed().as_nanos() as u64;
        }
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        let submit_start = std::time::Instant::now();
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        self.queue.submit(Some(cmd_buf));
        #[cfg(any(not(feature = "frame-profile"), target_arch = "wasm32"))]
        self.queue.submit(Some(encoder.finish()));
        self.uploads.recall();
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        {
            frame_profile.submit_ns += submit_start.elapsed().as_nanos() as u64;
        }
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        let trim_start = std::time::Instant::now();
        self.atlas.trim();
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        {
            frame_profile.atlas_trim_ns += trim_start.elapsed().as_nanos() as u64;
            frame_profile.total_cpu_ns = total_start.elapsed().as_nanos() as u64;
            self.last_frame_profile = Some(frame_profile);
        }
        Ok(())
    }

    /// The number of character-grid rows shaped since this renderer was
    /// created. A frame that draws an unchanged grid adds nothing.
    pub fn cell_grid_rows_shaped(&self) -> u64 {
        self.grid_rows.shaped()
    }

    fn prepare_cell_grid(
        &mut self,
        space: RasterSpace,
        paint: &CellGridPaint,
        vertices: &mut Vec<Vertex>,
        next_renderer: &mut usize,
        draws: &mut Vec<Draw>,
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        frame_profile: &mut FrameProfile,
    ) -> Result<(), RenderError> {
        let Some(scissor) = space.scissor(paint.clip()) else {
            return Ok(());
        };
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        let setup_start = std::time::Instant::now();
        let grid = paint.grid();
        let (style, cell) = cell_grid::metrics(&mut self.text, grid);
        let rows = cell_grid::visible_rows(paint, cell);
        let struck = rows.clone().any(|row| {
            grid.row(row)
                .iter()
                .any(|cell| cell.flags.contains(CellFlags::STRIKETHROUGH))
        });
        let strike = if struck {
            self.text.strike(&style)
        } else {
            cell_grid::Strike {
                baseline: 0.,
                rise: 0.,
            }
        };
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        {
            frame_profile.grid_setup_ns += setup_start.elapsed().as_nanos() as u64;
        }
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        let quads_start = std::time::Instant::now();
        let (under, over) = cell_grid::quads(paint, cell, space.scale, rows.clone(), strike);
        let srgb = self.srgb;
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        let mut quad_count = 0u64;
        let mut push = |quads: &[cell_grid::Quad], draws: &mut Vec<Draw>| {
            if quads.is_empty() {
                return;
            }
            #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
            {
                quad_count += quads.len() as u64;
            }
            let start = vertices.len() as u32;
            for quad in quads {
                cell_vertices(quad, space, srgb, vertices);
            }
            draws.push(Draw::Quads {
                start,
                count: vertices.len() as u32 - start,
                scissor,
            });
        };
        push(&under, draws);
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        {
            frame_profile.quads_ns += quads_start.elapsed().as_nanos() as u64;
        }
        let keys: Vec<(u32, u64)> = rows
            .filter_map(|row| {
                let key = self
                    .grid_rows
                    .prepare(&mut self.text, &style, cell.width, grid, row)?;
                Some((row, key))
            })
            .collect();
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        {
            let rp = self.grid_rows.take_profile();
            frame_profile.rows_prepare_ns += rp.prepare_ns;
            frame_profile.grid_rows_visible += rp.rows_visible;
            frame_profile.grid_rows_hit += rp.rows_hit;
            frame_profile.grid_rows_shaped += rp.rows_shaped;
        }
        if !keys.is_empty() {
            let index = *next_renderer;
            *next_renderer += 1;
            while self.text_renderers.len() <= index {
                #[cfg_attr(
                    any(not(feature = "frame-profile"), target_arch = "wasm32"),
                    allow(unused_mut)
                )]
                let mut tr =
                    TextRenderer::new(&mut self.atlas, &self.device, Default::default(), None);
                #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
                tr.set_detail_glyph_timing(self.detail_glyph_timing);
                self.text_renderers.push(tr);
            }
            let rect = paint.rect();
            let cached = &self.grid_rows;
            // Start rows and runs on physical pixels, like their backgrounds.
            let areas = keys.iter().flat_map(|(row, key)| {
                let top = ((rect.y + *row as f32 * cell.height) * space.scale).round();
                cached.segments(*key).iter().map(move |segment| {
                    let bounds = space.text_bounds(scissor, top);
                    segment.text_area(rect.x, top, cell.width, space.scale, bounds)
                })
            });
            self.text_renderers[index].prepare_with_upload(
                &self.device,
                &mut self.text.fonts,
                &mut self.atlas,
                &self.viewport,
                areas,
                &mut self.cache,
                &mut self.uploads,
            )?;
            #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
            frame_profile.record_glyph_profile(self.text_renderers[index].take_glyph_profile());
            draws.push(Draw::Text { index, scissor });
        }
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        let over_start = std::time::Instant::now();
        push(&over, draws);
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        {
            frame_profile.quads_ns += over_start.elapsed().as_nanos() as u64;
            frame_profile.quad_count += quad_count;
        }
        Ok(())
    }

    #[cfg_attr(
        all(feature = "frame-profile", not(target_arch = "wasm32")),
        allow(clippy::too_many_arguments)
    )]
    fn prepare_text_run(
        &mut self,
        space: RasterSpace,
        run: &TextRun<'_>,
        (alignment, wrap): TextPaint,
        regions: impl IntoIterator<Item = ([u32; 4], Color)>,
        next_renderer: &mut usize,
        draws: &mut Vec<Draw>,
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        frame_profile: &mut FrameProfile,
    ) -> Result<(), RenderError> {
        // Shape the complete run before splitting ink. Glyphon keeps its
        // prepared vertices, so every region can borrow the same buffer.
        let width = run.wrap.then_some(run.rect.width);
        let buffer = self
            .text
            .run_buffer(run.text, &run.style, width, alignment, wrap);
        let left = (run.rect.x - run.scroll.0) * space.scale;
        let top = (run.rect.y - run.scroll.1) * space.scale;
        for (scissor, color) in regions {
            let index = *next_renderer;
            *next_renderer += 1;
            while self.text_renderers.len() <= index {
                #[cfg_attr(
                    any(not(feature = "frame-profile"), target_arch = "wasm32"),
                    allow(unused_mut)
                )]
                let mut tr =
                    TextRenderer::new(&mut self.atlas, &self.device, Default::default(), None);
                #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
                tr.set_detail_glyph_timing(self.detail_glyph_timing);
                self.text_renderers.push(tr);
            }
            self.text_renderers[index].prepare_with_upload(
                &self.device,
                &mut self.text.fonts,
                &mut self.atlas,
                &self.viewport,
                [TextArea {
                    buffer: &buffer,
                    left,
                    top,
                    scale: space.scale,
                    bounds: space.text_bounds(scissor, top),
                    default_color: glyphon::Color::rgba(color.0, color.1, color.2, color.3),
                    custom_glyphs: &[],
                }],
                &mut self.cache,
                &mut self.uploads,
            )?;
            #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
            frame_profile.record_glyph_profile(self.text_renderers[index].take_glyph_profile());
            draws.push(Draw::Text { index, scissor });
        }
        Ok(())
    }
}

/// The paint of a wrapped node, from the compiled list to the chosen buffer.
/// Needs no adapter.
#[cfg(all(test, feature = "bundled-fonts"))]
mod wrapped_paint {
    use super::*;
    use surface::{InteractionState, LayoutEngine, MicroDom, Node, Role, Style, TextWrap};

    #[test]
    fn a_compiled_wrapped_node_is_painted_with_its_lines() {
        let text = "General settings for the whole application";
        let style = Style::column().width(surface::Length::Px(100.));
        let node = Node::new(Role::Text, text)
            .text(text)
            .text_wrap(TextWrap::words().max_lines(2))
            .styled(style);
        let mut dom = MicroDom::new(Node::new(Role::Group, "").styled(Style::column()));
        let root = dom.root();
        dom.append(root, node).unwrap();
        let mut system = TextSystem::default();
        let computed = LayoutEngine::default()
            .compute(&dom, 400., 400., &mut system)
            .unwrap();
        let list = surface::ExtendedDisplayList::compile_with_interaction(
            &dom,
            &computed,
            None,
            &Default::default(),
            InteractionState::default(),
        );
        let wrapped = list
            .ops()
            .iter()
            .find_map(|op| match op {
                ExtendedPaintOp::WrappedText(wrapped) => Some(wrapped),
                _ => None,
            })
            .expect("the node paints as wrapped text");
        let (run, (alignment, wrap)) = wrapped_run(wrapped).expect("a static text run");
        let buffer = system.run_buffer(
            run.text,
            &run.style,
            run.wrap.then_some(run.rect.width),
            alignment,
            wrap,
        );
        let lines: Vec<_> = buffer.lines.iter().map(|line| line.text()).collect();
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(lines[1].ends_with("..."), "{lines:?}");
    }
}
