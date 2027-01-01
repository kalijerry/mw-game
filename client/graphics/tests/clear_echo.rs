//! 冰面找倒影时整段跳过空处、裂纹只算可能最近的小块，都不能改变画面，所以和老老实实全算的逐像素相同。
//! 没有能离屏渲染的设备时自动跳过。
use glam::Vec3;
use mw_graphics::voxel::pack::ShaderPack;
use mw_graphics::voxel::surface::Surface;
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_scene::scene::{Cube, Frame};
use mw_scene::voxel::glow::Inside;
use mw_scene::voxel::vertex::ChunkVertex;
use mw_scene::voxel::{ChunkMesh, MeshPart};

const ICE: u16 = 2;
const FAR: i32 = 4;

/// 铺满一个区块、朝上的水平面。
fn sheet(y: f32, tile: u16) -> MeshPart {
    let corners = [(0., 0.), (0., 16.), (16., 16.), (16., 0.)];
    MeshPart {
        vertices: corners
            .map(|(x, z)| ChunkVertex {
                pos: [x, y, z],
                normal: 2,
                u: (x * 16.) as u8,
                v: (z * 16.) as u8,
                tile,
                block_light: 0,
                sky_light: 255,
                ao: 0,
                flags: 0,
            })
            .to_vec(),
        indices: vec![0, 1, 2, 0, 2, 3],
    }
}

fn tiles() -> TileSet {
    let mut set = TileSet::placeholder(4);
    let ice = &mut set.layers[usize::from(ICE)];
    ice.chunks_exact_mut(4).for_each(|p| p[3] = 120);
    set.surfaces = vec![Surface::default(); set.layers.len()];
    set.surfaces[usize::from(ICE)].inside = Some(Inside {
        tint: [207, 234, 246],
        cloudy: 40,
    });
    set
}

/// 冰湖上立着高矮、远近不同的几根柱子，从低处斜着看过去。
fn shot(size: [u32; 2], pack: &ShaderPack, pillars: bool) -> Option<Vec<u8>> {
    let mut r = Renderer::offscreen(size, false).ok()?;
    r.enable_voxels(&tiles(), pack).expect("着色器包");
    let (v, device) = r.voxels().expect("区块");
    let lake: Vec<_> = (-FAR..=FAR)
        .flat_map(|x| (-1..=2 * FAR).map(move |z| [x, 0, z]))
        .map(|key| ChunkMesh {
            key: key.map(i64::from),
            revision: 1,
            opaque: sheet(1., 3),
            translucent: sheet(4., ICE),
            lamps: Vec::new(),
        })
        .collect();
    v.upload(device, &lake);
    r.time_of_day = 0.4;
    let posts = [(6., 9., 3.), (11., 16., 1.), (-3., 30., 6.), (17., 60., 9.)];
    let moving = posts.map(|(x, z, tall): (f64, f64, f32)| Cube {
        center: [x, 4. + f64::from(tall) / 2., z],
        size: [1., tall, 1.],
        color: 0xff4010,
        glow: 1.,
    });
    let frame = Frame {
        eye: Vec3::new(8., 6.2, 0.).into(),
        forward: Vec3::new(0.05, -0.2, 1.).normalize(),
        up: Vec3::Y,
        seconds: 1.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: if pillars { &moving } else { &[] },
        fov: 70.,
        far: 0.,
    };
    let name = format!("mw-echo-{}-{}.png", std::process::id(), size[0]);
    let path = std::env::temp_dir().join(name);
    for _ in 0..3 {
        let ctx = egui::Context::default();
        let output = ctx.run_ui(Default::default(), |_| {});
        r.draw(&frame, &ctx, output, Some(&path)).expect("绘制");
    }
    let file = std::io::BufReader::new(std::fs::File::open(&path).expect("截图"));
    let mut reader = png::Decoder::new(file).read_info().expect("截图");
    let mut data = vec![0; reader.output_buffer_size()];
    reader.next_frame(&mut data).expect("截图");
    let _ = std::fs::remove_file(path);
    Some(data)
}

fn without(line: &str, instead: &str) -> ShaderPack {
    let mut pack = ShaderPack::builtin_top();
    assert_eq!(
        pack.source.matches(line).count(),
        1,
        "着色器里找不到：{line}"
    );
    pack.source = pack.source.replace(line, instead);
    pack
}

#[test]
fn skipping_empty_stretches_and_far_cells_never_changes_the_picture() {
    let slow = [
        without("if echo_clear(line, t, to) {", "if false {"),
        without("if dot(short, short) >= two * two { continue; }", ""),
    ];
    // 边长除不尽 8 时，边上多出来的像素也要算进去。
    std::thread::scope(|scope| {
        for size in [[240, 160], [333, 187]] {
            let slow = &slow;
            scope.spawn(move || {
                let Some(quick) = shot(size, &ShaderPack::builtin_top(), true) else {
                    return;
                };
                for pack in slow {
                    let full = shot(size, pack, true).unwrap();
                    let off = quick.iter().zip(&full).filter(|(a, b)| a != b).count();
                    assert_eq!(off, 0, "{size:?} 有 {off} 处不同");
                }
                assert!(quick != shot(size, &ShaderPack::builtin_top(), false).unwrap());
            });
        }
    });
    // 把找倒影整个关掉，画面要变，说明上面真的比到了倒影。
    // 只改透明块函数内的早退，避免依赖文件换行符，也不禁用水面倒影。
    let blind = without(
        "fn clear_echo(start: vec3<f32>, dir: vec3<f32>, steps: i32) -> Echo {",
        "fn clear_echo(start: vec3<f32>, dir: vec3<f32>, steps: i32) -> Echo { if true { return Echo(vec3(0.), 0., 0., vec3(0.)); }",
    );
    if let Some(quick) = shot([240, 160], &ShaderPack::builtin_top(), true) {
        assert!(quick != shot([240, 160], &blind, true).unwrap());
    }
}
