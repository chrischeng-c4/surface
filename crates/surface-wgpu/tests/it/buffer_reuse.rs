//! GPU buffers are reused between frames (issue 583).
use surface::{
    Color, Corners, ExtendedDisplayList, ExtendedPaintOp, PaintOp, PathFill, RasterImage,
    RasterPaint, Rect,
};
use surface_wgpu::{ExtendedRenderError, Renderer};

const WIDTH: u32 = 160;
const HEIGHT: u32 = 120;
const VIEWPORT: Rect = Rect {
    x: 0.,
    y: 0.,
    width: 160.,
    height: 120.,
};

async fn renderer() -> Renderer {
    renderer_for(wgpu::TextureFormat::Rgba8Unorm).await
}

async fn renderer_for(format: wgpu::TextureFormat) -> Renderer {
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends: wgpu::Backends::PRIMARY,
        ..Default::default()
    });
    let adapter = Renderer::request(&instance, None)
        .await
        .expect("native GPU adapter is required");
    eprintln!("GPU evidence: {:?}", adapter.get_info());
    Renderer::new(&adapter, format).await.unwrap()
}

fn quad(index: u32) -> ExtendedPaintOp {
    ExtendedPaintOp::Legacy(PaintOp::Quad {
        rect: Rect::new((index % 40) as f32 * 4., (index % 29) as f32 * 4., 3., 3.),
        clip: VIEWPORT,
        radius: 1.,
        color: Color::rgb((index % 251) as u8, 90, 160),
    })
}

fn text(index: u32) -> ExtendedPaintOp {
    ExtendedPaintOp::Legacy(PaintOp::Text {
        rect: Rect::new(2., (index % 8) as f32 * 14., 150., 16.),
        clip: VIEWPORT,
        text: format!("frame text {index}"),
        font_size: 12.,
        color: Color::rgb(20, 20, 20),
    })
}

fn path(index: u32) -> ExtendedPaintOp {
    let x = (index % 30) as f32 * 5.;
    let y = (index % 20) as f32 * 5.;
    ExtendedPaintOp::FillPath(
        PathFill::new(
            [[x, y], [x + 5., y], [x + 2., y + 5.]],
            Color::rgb(200, (index % 251) as u8, 40),
            VIEWPORT,
        )
        .unwrap(),
    )
}

/// A frame with every kind of upload: quads, text, paths, rasters and groups.
fn scene(image: &RasterImage, count: u32, paths: u32) -> ExtendedDisplayList {
    let mut ops: Vec<_> = (0..count).map(quad).collect();
    ops.extend((0..count.min(12)).map(text));
    ops.extend((0..paths).map(path));
    for index in 0..count.min(6) {
        ops.push(ExtendedPaintOp::BeginOpacityGroup { opacity: 0.5 });
        ops.push(quad(index + 7));
        ops.push(ExtendedPaintOp::Raster(
            RasterPaint::new(
                image.clone(),
                Rect::new(index as f32 * 20., 90., 16., 16.),
                VIEWPORT,
                Corners::default(),
            )
            .unwrap(),
        ));
        ops.push(ExtendedPaintOp::EndOpacityGroup);
    }
    ExtendedDisplayList::new(VIEWPORT, ops)
}

fn image() -> RasterImage {
    RasterImage::new(2, 2, [40, 160, 80, 255].repeat(4)).unwrap()
}

fn draw(renderer: &mut Renderer, list: &ExtendedDisplayList) -> (Vec<u8>, u64) {
    let before = renderer.gpu_buffers_created();
    let capture = renderer.capture_extended(list, WIDTH, HEIGHT, 1.).unwrap();
    (capture.rgba, renderer.gpu_buffers_created() - before)
}

#[test]
#[ignore = "requires a native GPU; run explicitly, never skip a missing adapter"]
fn gpu_offscreen_second_identical_frame_creates_no_buffer() {
    pollster::block_on(async {
        let mut renderer = renderer().await;
        let list = scene(&image(), 30, 20);
        let (first, created) = draw(&mut renderer, &list);
        eprintln!("buffers created by the first frame: {created}");
        for frame in 2..=4 {
            let (pixels, created) = draw(&mut renderer, &list);
            eprintln!("buffers created by frame {frame}: {created}");
            assert_eq!(created, 0, "frame {frame}");
            assert_eq!(pixels, first, "frame {frame}");
        }
    });
}

#[test]
#[ignore = "requires a native GPU; run explicitly, never skip a missing adapter"]
fn gpu_offscreen_only_buffers_that_grow_are_created() {
    pollster::block_on(async {
        let mut renderer = renderer().await;
        let quads =
            |count| ExtendedDisplayList::new(VIEWPORT, (0..count).map(quad).collect::<Vec<_>>());
        let (small, large) = (quads(1), quads(2000));
        draw(&mut renderer, &small);
        let (_, grown) = draw(&mut renderer, &large);
        eprintln!("buffers created by the larger frame: {grown}");
        // The vertex buffer, and a staging buffer large enough for it.
        assert_eq!(grown, 2);
        for list in [&large, &small, &large] {
            assert_eq!(draw(&mut renderer, list).1, 0);
        }

        // More paths than one batch holds: further buffers, then none.
        let list = scene(&image(), 30, 300);
        assert!(draw(&mut renderer, &list).1 > 0);
        assert_eq!(draw(&mut renderer, &list).1, 0);
    });
}

#[test]
#[ignore = "requires a native GPU; run explicitly, never skip a missing adapter"]
fn gpu_offscreen_larger_then_smaller_frames_draw_the_same_pixels() {
    pollster::block_on(async {
        let image = image();
        let small = scene(&image, 2, 3);
        let large = scene(&image, 300, 300);
        let fresh_small = draw(&mut renderer().await, &small).0;
        let fresh_large = draw(&mut renderer().await, &large).0;
        assert_ne!(fresh_small, fresh_large);

        let mut renderer = renderer().await;
        for (list, expected) in [
            (&small, &fresh_small),
            (&large, &fresh_large),
            (&small, &fresh_small),
            (&large, &fresh_large),
        ] {
            assert!(&draw(&mut renderer, list).0 == expected);
        }
    });
}

#[test]
#[ignore = "requires a native GPU; run explicitly, never skip a missing adapter"]
fn gpu_offscreen_failed_frames_do_not_accumulate_buffers() {
    pollster::block_on(async {
        // Isolated groups are not supported on this format, so the last
        // operation fails after the text before it was prepared.
        let mut renderer = renderer_for(wgpu::TextureFormat::Rgb10a2Unorm).await;
        let mut ops: Vec<_> = (0..200).map(text).collect();
        ops.push(ExtendedPaintOp::BeginOpacityGroup { opacity: 0.5 });
        ops.push(ExtendedPaintOp::EndOpacityGroup);
        let list = ExtendedDisplayList::new(VIEWPORT, ops);
        let fail = |renderer: &mut Renderer| -> ExtendedRenderError {
            renderer
                .capture_extended(&list, WIDTH, HEIGHT, 1.)
                .expect_err("the group is not supported")
        };
        fail(&mut renderer);
        let before = renderer.gpu_buffers_created();
        for _ in 0..50 {
            fail(&mut renderer);
        }
        assert_eq!(renderer.gpu_buffers_created(), before);
    });
}

/// A host with a swapchain does not wait for the frame it just submitted, but
/// it does not run more than two frames ahead of the GPU.
#[test]
#[ignore = "requires a native GPU; run explicitly, never skip a missing adapter"]
fn gpu_offscreen_frames_in_flight_stop_creating_buffers() {
    pollster::block_on(async {
        let mut renderer = renderer().await;
        let list = scene(&image(), 30, 20);
        let view = target(&renderer);
        let mut submitted = Vec::new();
        let mut created = Vec::new();
        for frame in 0..60 {
            if frame >= 2 {
                let index = wgpu::SubmissionIndex::clone(&submitted[frame - 2]);
                renderer
                    .device
                    .poll(wgpu::Maintain::WaitForSubmissionIndex(index));
            }
            renderer
                .render_extended(&list, &view, WIDTH, HEIGHT, 1.)
                .unwrap();
            submitted.push(renderer.queue.submit([]));
            created.push(renderer.gpu_buffers_created());
        }
        eprintln!("buffers created after each of 60 frames: {created:?}");
        // At most one more staging buffer, for the frame still in flight.
        assert!(created[59] - created[0] <= 1);
        assert_eq!(created[59], created[4]);
    });
}

/// More paths than one point batch holds, each a square at a known place.
/// Paths that share a buffer would draw with the points of another batch.
#[test]
#[ignore = "requires a native GPU; run explicitly, never skip a missing adapter"]
fn gpu_offscreen_paths_of_two_batches_keep_their_own_points() {
    const RED: [u8; 4] = [255, 0, 0, 255];
    const GREEN: [u8; 4] = [0, 255, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];
    const GREY: [u8; 4] = [90, 90, 90, 255];
    let corner = |index: u32| ((index % 40) * 4, (index / 40) * 4);
    let color = |index| match index {
        0 => RED,
        100 => GREEN,
        256 => BLUE,
        _ => GREY,
    };
    let ops = (0..300)
        .map(|index| {
            let (x, y) = corner(index);
            let (x, y) = (x as f32, y as f32);
            let [r, g, b, _] = color(index);
            let square = [[x, y], [x + 4., y], [x + 4., y + 4.], [x, y + 4.]];
            ExtendedPaintOp::FillPath(PathFill::new(square, Color::rgb(r, g, b), VIEWPORT).unwrap())
        })
        .collect::<Vec<_>>();
    let list = ExtendedDisplayList::new(VIEWPORT, ops);
    pollster::block_on(async {
        let mut renderer = renderer().await;
        for _ in 0..2 {
            let pixels = draw(&mut renderer, &list).0;
            for index in [0, 100, 255, 256, 299] {
                let (x, y) = corner(index);
                let at = (((y + 2) * WIDTH + x + 2) * 4) as usize;
                assert_eq!(pixels[at..at + 4], color(index), "path {index}");
            }
        }
    });
}

fn target(renderer: &Renderer) -> wgpu::TextureView {
    let texture = renderer.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    texture.create_view(&Default::default())
}

/// Not a check. It prints the CPU time of `render` for the pull request.
#[test]
#[ignore = "requires a native GPU; run explicitly, never skip a missing adapter"]
fn gpu_offscreen_report_frame_time() {
    pollster::block_on(async {
        let mut renderer = renderer().await;
        let list = scene(&image(), 200, 100);
        let view = target(&renderer);
        let mut times = Vec::new();
        for _ in 0..300 {
            let start = std::time::Instant::now();
            renderer
                .render_extended(&list, &view, WIDTH, HEIGHT, 1.)
                .unwrap();
            times.push(start.elapsed());
            renderer.device.poll(wgpu::Maintain::Wait);
        }
        times.sort();
        eprintln!(
            "render_extended CPU time: median {:?}, p95 {:?}",
            times[150], times[285]
        );
    });
}
