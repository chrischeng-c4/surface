#[cfg(not(feature = "frame-profile"))]
#[test]
fn default_build_compiles_without_frame_profile() {
    // Public API keeps no frame-profile items when the feature is off.
}

#[cfg(feature = "frame-profile")]
mod enabled {
    use surface::{
        Cell, CellGrid, Color, ExtendedDisplayList, LayoutEngine, Length, MicroDom, Node, Role,
        Style,
    };
    use surface_wgpu::{FrameProfile, Renderer};

    #[test]
    fn frame_profile_sum_cpu_ns_adds_each_disjoint_part_once() {
        let profile = FrameProfile {
            total_cpu_ns: 999,
            begin_ns: 1,
            grid_setup_ns: 2,
            quads_ns: 4,
            rows_trim_ns: 8,
            rows_prepare_ns: 16,
            glyphs_lookup_and_vertices_ns: 32,
            glyphs_rasterize_ns: 64,
            glyphs_atlas_upload_ns: 128,
            glyphs_vertex_upload_ns: 256,
            quad_vertex_upload_ns: 512,
            staging_copy_ns: 1024,
            encode_ns: 2048,
            submit_ns: 4096,
            atlas_trim_ns: 8192,
            // Overlapping detail breakdown must not be added into sum_cpu_ns.
            glyphs_atlas_lookup_ns: 100_000,
            glyphs_build_vertices_ns: 200_000,
            ..FrameProfile::default()
        };
        assert_eq!(profile.sum_cpu_ns(), 16_383);
    }

    #[test]
    #[ignore = "requires a native GPU; run explicitly, never skip a missing adapter"]
    fn gpu_offscreen_frame_profile_reports_each_part_once() {
        pollster::block_on(async {
            let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
                backends: wgpu::Backends::PRIMARY,
                ..Default::default()
            });
            let adapter = Renderer::request(&instance, None)
                .await
                .expect("native GPU adapter is required");
            let format = wgpu::TextureFormat::Rgba8Unorm;
            let mut renderer = Renderer::new(&adapter, format).await.expect("renderer");
            assert!(renderer.take_frame_profile().is_none());

            let cols = 20u32;
            let rows = 2u32;
            let mut cells = Vec::with_capacity((cols * rows) as usize);
            for r in 0..rows {
                let text = if r == 0 {
                    "Hello Surface grid! "
                } else {
                    "Row two 0123456789  "
                };
                for ch in text.chars() {
                    cells.push(Cell::new(
                        ch,
                        Color::rgb(240, 240, 240),
                        Color::rgb(20, 24, 30),
                    ));
                }
            }
            let grid = CellGrid::new(cols, rows, cells)
                .unwrap()
                .font_size(13.)
                .ligatures(false);
            let node = Node::new(Role::Group, "term")
                .id("term")
                .cell_grid(grid)
                .styled(
                    Style::column()
                        .width(Length::Px(400.))
                        .height(Length::Px(80.)),
                );
            let dom = MicroDom::new(node);
            let computed = LayoutEngine::default()
                .compute(&dom, 400., 80., &mut renderer.text)
                .unwrap();
            let list = ExtendedDisplayList::compile_with_interaction(
                &dom,
                &computed,
                None,
                &Default::default(),
                Default::default(),
            );
            let texture = renderer.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("frame_profile test"),
                size: wgpu::Extent3d {
                    width: 800,
                    height: 160,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let view = texture.create_view(&Default::default());

            renderer
                .render_extended(&list, &view, 800, 160, 2.)
                .expect("first render");
            let first = renderer.take_frame_profile().expect("first frame profile");
            assert!(renderer.take_frame_profile().is_none());
            assert!(first.total_cpu_ns > 0);
            assert_eq!(first.grid_rows_visible, 2);
            assert_eq!(first.grid_rows_shaped, 2);
            assert_eq!(first.grid_rows_hit, 0);
            assert!(first.glyphs_seen > 0);
            assert!(first.glyphs_missed > 0);
            assert!(first.glyphs_drawn > 0);
            assert!(first.buffer_writes > 0);
            assert!(first.buffer_bytes > 0);
            assert!(first.glyph_writes > 0);
            assert!(first.glyph_bytes > 0);
            assert!(first.sum_cpu_ns() <= first.total_cpu_ns.saturating_mul(11) / 10);
            if renderer.supports_gpu_timestamps() {
                renderer.device.poll(wgpu::Maintain::Wait);
                assert!(renderer.read_last_gpu_time_ns().is_some());
            }

            // Second identical frame hits the row cache and glyph atlas.
            renderer
                .render_extended(&list, &view, 800, 160, 2.)
                .expect("second render");
            let second = renderer.take_frame_profile().expect("second frame profile");
            assert_eq!(second.grid_rows_visible, 2);
            assert_eq!(second.grid_rows_shaped, 0);
            assert_eq!(second.grid_rows_hit, 2);
            assert_eq!(second.glyphs_missed, 0);
            assert_eq!(second.glyph_writes, 0);
            assert!(second.glyphs_hit > 0);
        });
    }
}
