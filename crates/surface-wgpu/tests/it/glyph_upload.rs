//! New glyphs and atlas growth use the staging buffer of the frame (issue 586).
//!
//! `Renderer::gpu_buffers_created` cannot see the buffers that wgpu makes inside
//! a call such as `write_texture`. The buffer counter of wgpu sees all of them.
use surface::{Color, ExtendedDisplayList, ExtendedPaintOp, PaintOp, Rect};
use surface_wgpu::Renderer;

const WIDTH: u32 = 320;
const HEIGHT: u32 = 640;
const VIEWPORT: Rect = Rect {
    x: 0.,
    y: 0.,
    width: WIDTH as f32,
    height: HEIGHT as f32,
};
const ROW: usize = 10;
const SIZE: f32 = 24.;
const LINE: u32 = 32;

/// 500 different characters.
const CHARACTERS: [&str; 20] = [
    "昇服朋杭枋枕東果杳杷枇枝林杯杰板枉松析杵枚枓杼杪杲",
    "欣武歧歿氓氛泣注泳沱泌泥河沽沾沼波沫法泓沸泄油況沮",
    "泗泅泱沿治泡泛泊沬泯泜泖泠炕炎炒炊炙爬爭爸版牧物狀",
    "狎狙狗狐玩玨玟玫玥甽疝疙疚的盂盲直知矽社祀祁秉秈空",
    "穹竺糾罔羌羋者肺肥肢肱股肫肩肴肪肯臥臾舍芳芝芙芭芽",
    "芟芹花芬芥芯芸芣芰芾芷虎虱初表軋迎返近邵邸邱邶采金",
    "長門阜陀阿阻附陂隹雨青非亟亭亮信侵侯便俠俑俏保促侶",
    "俘俟俊俗侮俐俄係俚俎俞侷兗冒冑冠剎剃削前剌剋則勇勉",
    "勃勁匍南卻厚叛咬哀咨哎哉咸咦咳哇哂咽咪品哄哈咯咫咱",
    "咻咩咧咿囿垂型垠垣垢城垮垓奕契奏奎奐姜姘姿姣姨娃姥",
    "姪姚姦威姻孩宣宦室客宥封屎屏屍屋峙峒巷帝帥帟幽庠度",
    "建弈弭彥很待徊律徇後徉怒思怠急怎怨恍恰恨恢恆恃恬恫",
    "恪恤扁拜挖按拼拭持拮拽指拱拷拯括拾拴挑挂政故斫施既",
    "春昭映昧是星昨昱昤曷柿染柱柔某柬架枯柵柩柯柄柑枴柚",
    "查枸柏柞柳枰柙柢柝柒歪殃殆段毒毗氟泉洋洲洪流津洌洱",
    "洞洗活洽派洶洛泵洹洧洸洩洮洵洎洫炫為炳炬炯炭炸炮炤",
    "爰牲牯牴狩狠狡玷珊玻玲珍珀玳甚甭畏界畎畋疫疤疥疢疣",
    "癸皆皇皈盈盆盃盅省盹相眉看盾盼眇矜砂研砌砍祆祉祈祇",
    "禹禺科秒秋穿突竿竽籽紂紅紀紉紇約紆缸美羿耄耐耍耑耶",
    "胖胥胚胃胄背胡胛胎胞胤胝致舢苧范茅苣苛苦茄若茂茉苒",
];

fn characters() -> Vec<char> {
    CHARACTERS.iter().flat_map(|line| line.chars()).collect()
}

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

fn row(index: usize, text: String) -> ExtendedPaintOp {
    ExtendedPaintOp::Legacy(PaintOp::Text {
        rect: Rect::new(4., (index as u32 * LINE) as f32, 312., LINE as f32),
        clip: VIEWPORT,
        text,
        font_size: SIZE,
        color: Color::rgb(20, 20, 20),
    })
}

/// Rows of ten characters from the top.
fn page(characters: &[char]) -> ExtendedDisplayList {
    let rows = characters.chunks(ROW).enumerate();
    ExtendedDisplayList::new(
        VIEWPORT,
        rows.map(|(index, text)| row(index, text.iter().collect()))
            .collect::<Vec<_>>(),
    )
}

/// Two physical pixels for each logical one. 200 glyphs are then about 44 by 44
/// pixels each. That is more than an atlas of 512 by 512 holds, so an atlas of
/// 256 by 256 must grow twice for them.
const SCALE: u32 = 2;

fn pixels(renderer: &mut Renderer, list: &ExtendedDisplayList) -> Vec<u8> {
    renderer
        .capture_extended(list, WIDTH * SCALE, HEIGHT * SCALE, SCALE as f32)
        .unwrap()
        .rgba
}

/// The buffers that exist in wgpu now.
fn live(renderer: &Renderer) -> isize {
    let counters = renderer.device.get_internal_counters();
    let live = counters.hal.buffers.read();
    assert!(live > 0, "this adapter does not count its buffers");
    live
}

struct Made {
    /// Buffers that wgpu holds more than before the frame.
    live: isize,
    /// Buffers that the renderer counted.
    counted: isize,
}

/// Draw a frame, and wait for it only after the buffers are counted.
fn draw(renderer: &mut Renderer, list: &ExtendedDisplayList) -> Made {
    let view = target(renderer);
    let (live_before, counted) = (live(renderer), renderer.gpu_buffers_created());
    renderer
        .render_extended(list, &view, WIDTH, HEIGHT, 1.)
        .unwrap();
    let made = Made {
        live: live(renderer) - live_before,
        counted: (renderer.gpu_buffers_created() - counted) as isize,
    };
    renderer.device.poll(wgpu::Maintain::Wait);
    made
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

#[test]
#[ignore = "requires a native GPU; run explicitly, never skip a missing adapter"]
fn gpu_offscreen_fifty_new_glyphs_create_no_buffer() {
    pollster::block_on(async {
        let mut renderer = renderer().await;
        let characters = characters();
        for page_of in [0..50, 50..100, 100..150] {
            draw(&mut renderer, &page(&characters[page_of]));
        }
        let made = draw(&mut renderer, &page(&characters[150..200]));
        eprintln!(
            "50 new glyphs: {} in wgpu, {} counted",
            made.live, made.counted
        );
        assert_eq!(made.counted, 0);
        assert!(made.live <= 0, "{} buffers inside wgpu", made.live);
    });
}

#[test]
#[ignore = "requires a native GPU; run explicitly, never skip a missing adapter"]
fn gpu_offscreen_typing_new_characters_creates_no_buffer() {
    pollster::block_on(async {
        let mut renderer = renderer().await;
        let characters = characters();
        // Each frame shows the last characters, and one of them is new.
        let typed = |count: usize| page(&characters[count - ROW..count]);
        for count in ROW..ROW + 4 {
            draw(&mut renderer, &typed(count));
        }
        let before = live(&renderer);
        for count in ROW + 4..ROW + 204 {
            let made = draw(&mut renderer, &typed(count));
            assert_eq!(made.counted, 0, "character {count}");
            assert!(
                made.live <= 0,
                "character {count}: {} inside wgpu",
                made.live
            );
        }
        assert!(live(&renderer) <= before);
    });
}

/// The glyphs of the second page do not fit the first atlas, and those of the
/// first page are in use. So the atlas grows.
#[test]
#[ignore = "requires a native GPU; run explicitly, never skip a missing adapter"]
fn gpu_offscreen_atlas_growth_uploads_no_glyph_again() {
    pollster::block_on(async {
        let mut renderer = renderer().await;
        let characters = characters();
        draw(&mut renderer, &page(&characters[..50]));
        let made = draw(&mut renderer, &page(&characters[..200]));
        eprintln!("growth: {} in wgpu, {} counted", made.live, made.counted);
        // 15 more rows with a vertex buffer each, and one staging buffer.
        assert!(made.counted <= 16, "{} counted", made.counted);
        assert!(
            made.live <= made.counted,
            "{} buffers in wgpu, {} counted",
            made.live,
            made.counted
        );
    });
}

/// Each row is also drawn by its own renderer, whose atlas never grows.
#[test]
#[ignore = "requires a native GPU; run explicitly, never skip a missing adapter"]
fn gpu_offscreen_glyphs_have_the_same_pixels_after_atlas_growth() {
    pollster::block_on(async {
        let characters = characters();
        let (first, all) = (page(&characters[..50]), page(&characters[..200]));
        let mut grown = renderer().await;
        let before = pixels(&mut grown, &first);
        let large = pixels(&mut grown, &all);
        assert!(pixels(&mut grown, &first) == before, "after the growth");
        assert!(pixels(&mut grown, &all) == large, "with a warm atlas");
        // The first frame of a renderer, where the atlas grows twice.
        assert!(pixels(&mut renderer().await, &all) == large, "in one frame");

        let line = (WIDTH * LINE * SCALE * SCALE * 4) as usize;
        for (index, text) in characters[..200].chunks(ROW).enumerate() {
            let list = ExtendedDisplayList::new(VIEWPORT, vec![row(index, text.iter().collect())]);
            let alone = pixels(&mut renderer().await, &list);
            let range = index * line..(index + 1) * line;
            assert!(alone[range.clone()].iter().any(|&byte| byte != alone[0]));
            assert!(alone[range.clone()] == large[range], "row {index}");
        }
    });
}

#[test]
#[ignore = "requires a native GPU; run explicitly, never skip a missing adapter"]
fn gpu_offscreen_glyphs_of_a_failed_frame_are_drawn_later() {
    const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgb10a2Unorm;
    pollster::block_on(async {
        let characters = characters();
        // 200 glyphs, so the atlas also grows twice in the frame that fails.
        let list = page(&characters[..200]);
        let expected = pixels(&mut renderer_for(FORMAT).await, &list);

        let mut renderer = renderer_for(FORMAT).await;
        // Isolated groups are not supported on this format, so the frame fails
        // after its text was prepared.
        let mut ops = list.ops().to_vec();
        ops.push(ExtendedPaintOp::BeginOpacityGroup { opacity: 0.5 });
        ops.push(ExtendedPaintOp::EndOpacityGroup);
        let failing = ExtendedDisplayList::new(VIEWPORT, ops);
        for _ in 0..2 {
            renderer
                .capture_extended(&failing, WIDTH * SCALE, HEIGHT * SCALE, SCALE as f32)
                .expect_err("the group is not supported");
        }
        assert!(pixels(&mut renderer, &list) == expected);
    });
}

/// `TextRenderer::prepare` writes with the queue. Nothing here uses it, but it
/// is a public function of the vendored crate, and its atlas grows in the same
/// way.
#[test]
#[ignore = "requires a native GPU; run explicitly, never skip a missing adapter"]
fn gpu_offscreen_prepare_with_the_queue_keeps_glyphs_when_the_atlas_grows() {
    use glyphon::{Attrs, Buffer, Family, Metrics, Shaping};
    pollster::block_on(async {
        let gpu = renderer().await;
        let (device, queue) = (&gpu.device, &gpu.queue);
        let mut fonts = glyphon::FontSystem::new_with_locale_and_db("en".into(), {
            let mut db = glyphon::fontdb::Database::new();
            db.load_font_data(include_bytes!("../../assets/NotoSansCJKtc-Subset.otf").to_vec());
            db
        });
        let characters = characters();
        let mut buffer = |count: usize| {
            let text: String = characters[..count].iter().collect();
            let mut buffer = Buffer::new(&mut fonts, Metrics::new(SIZE, LINE as f32));
            buffer.set_size(&mut fonts, Some(WIDTH as f32), Some(HEIGHT as f32));
            let family = Attrs::new().family(Family::Name("Noto Sans CJK TC"));
            buffer.set_text(&mut fonts, &text, family, Shaping::Advanced);
            buffer.shape_until_scroll(&mut fonts, false);
            buffer
        };
        let (first, all) = (buffer(50), buffer(200));
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let cache = glyphon::Cache::new(device);
        let mut viewport = glyphon::Viewport::new(device, &cache);
        viewport.update(
            queue,
            glyphon::Resolution {
                width: WIDTH,
                height: HEIGHT,
            },
        );
        let mut atlas = glyphon::TextAtlas::new(device, queue, &cache, format);
        let mut text = glyphon::TextRenderer::new(&mut atlas, device, Default::default(), None);
        let mut swash = glyphon::SwashCache::new();
        let mut draw = |buffer: &Buffer| {
            let area = glyphon::TextArea {
                buffer,
                left: 0.,
                top: 0.,
                scale: 1.,
                bounds: Default::default(),
                default_color: glyphon::Color::rgb(255, 255, 255),
                custom_glyphs: &[],
            };
            text.prepare(
                device,
                queue,
                &mut fonts,
                &mut atlas,
                &viewport,
                [area],
                &mut swash,
            )
            .unwrap();
            let pixels = read(device, queue, |pass| {
                text.render(&atlas, &viewport, pass).unwrap();
            });
            atlas.trim();
            pixels
        };
        let before = draw(&first);
        assert!(before.iter().any(|&byte| byte != before[0]));
        let large = draw(&all);
        assert!(large != before);
        assert!(draw(&first) == before, "after the growth");
        assert!(draw(&all) == large, "with a warm atlas");
    });
}

fn read(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    draw: impl FnOnce(&mut wgpu::RenderPass<'_>),
) -> Vec<u8> {
    let size = wgpu::Extent3d {
        width: WIDTH,
        height: HEIGHT,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    // A row of 320 pixels is a multiple of 256 bytes.
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (WIDTH * HEIGHT * 4) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let view = texture.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    draw(&mut encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: None,
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &view,
            resolve_target: None,
            ops: Default::default(),
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
    }));
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(WIDTH * 4),
                rows_per_image: None,
            },
        },
        size,
    );
    queue.submit(Some(encoder.finish()));
    buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    device.poll(wgpu::Maintain::Wait);
    let pixels = buffer.slice(..).get_mapped_range().to_vec();
    pixels
}
