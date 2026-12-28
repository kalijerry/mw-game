//! 手画机器的整张贴图走图集：几千块（八百台量级）一起装得下，每一档着色器都取到自己那一块。
//! 没有能离屏渲染的设备时自动跳过。
use glam::Vec3;
use mw_graphics::voxel::pack::ShaderPack;
use mw_graphics::voxel::surface::Surface;
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::vertex::{flags, ChunkVertex};
use mw_scene::voxel::{ChunkMesh, MeshPart};

/// 八百台、每台每面单独画时约 114 张小层，16 张拼一块。
const BLOCKS: usize = 800 * 114 / 16;
const PAINTED: usize = BLOCKS - 3;

fn tiles() -> TileSet {
    let mut set = TileSet::placeholder(2);
    set.surfaces = vec![Surface::default(); 2];
    let painted = Surface {
        atlas: true,
        ..Surface::default()
    };
    for k in 0..BLOCKS {
        // 互不相同，免得被去重合掉。
        let mut block = [(k % 251) as u8, (k / 251) as u8, 0, 255].repeat(64 * 64);
        if k == PAINTED {
            // 第二张小层（横 16..32、竖 0..16）是纯绿，其余纯红。
            for (i, p) in block.chunks_exact_mut(4).enumerate() {
                let green = (16..32).contains(&(i % 64)) && i / 64 < 16;
                p.copy_from_slice(&if green {
                    [0, 255, 0, 255]
                } else {
                    [255, 0, 0, 255]
                });
            }
        }
        set.layers.push(block);
        set.surfaces.push(painted.clone());
    }
    set
}

/// 朝上的一个大方面，整面画块里的第二张小层。
fn floor(tile: u16) -> ChunkMesh {
    let corners = [(0., 0.), (0., 16.), (16., 16.), (16., 0.)];
    let part = MeshPart {
        vertices: corners
            .map(|(x, z): (f32, f32)| ChunkVertex {
                pos: [x, 0., z],
                normal: 2,
                u: 32 + (x * 2.) as u8,
                v: (z * 2.) as u8,
                tile,
                block_light: 255,
                sky_light: 255,
                ao: 0,
                flags: flags::FINE_UV,
            })
            .to_vec(),
        indices: vec![0, 1, 2, 0, 2, 3],
    };
    ChunkMesh {
        key: [0; 3],
        revision: 1,
        opaque: part,
        translucent: MeshPart::default(),
        lamps: Vec::new(),
    }
}

/// 画面正中一个点的颜色。
fn middle(tiles: &TileSet, pack: &ShaderPack, name: &str) -> Option<[u8; 3]> {
    let mut r = Renderer::offscreen([96, 96], false).ok()?;
    r.enable_voxels(tiles, pack).expect("着色器包");
    let (v, device) = r.voxels().expect("区块");
    assert!(v.fallback().is_none(), "{:?}", v.fallback());
    assert_eq!(v.atlas_note(), None);
    v.upload(device, &[floor((2 + PAINTED) as u16)]);
    r.time_of_day = 0.5;
    let frame = Frame {
        eye: Vec3::new(8., 5., 8.).into(),
        forward: Vec3::new(0., -1., 0.01).normalize(),
        up: Vec3::Z,
        seconds: 1.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 60.,
        far: 0.,
    };
    let path = std::env::temp_dir().join(format!("mw-atlas-{}-{name}.png", std::process::id()));
    for _ in 0..3 {
        let ctx = egui::Context::default();
        let output = ctx.run_ui(Default::default(), |_| {});
        r.draw(&frame, &ctx, output, Some(&path)).expect("绘制");
    }
    let file = std::io::BufReader::new(std::fs::File::open(&path).expect("截图"));
    let mut reader = png::Decoder::new(file).read_info().expect("截图");
    let mut data = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut data).expect("截图");
    let _ = std::fs::remove_file(path);
    let step = data.len() / (info.width * info.height) as usize;
    let at = (info.height / 2 * info.width + info.width / 2) as usize * step;
    Some([data[at], data[at + 1], data[at + 2]])
}

#[test]
fn every_tier_samples_its_own_block_among_thousands() {
    let tiles = tiles();
    for (name, pack) in [
        ("baseline", ShaderPack::builtin()),
        ("low", ShaderPack::builtin_low()),
        ("top", ShaderPack::builtin_top()),
    ] {
        let Some([red, green, blue]) = middle(&tiles, &pack, name) else {
            return;
        };
        assert!(
            u16::from(green) > 2 * u16::from(red.max(blue)),
            "{name}：{red} {green} {blue}"
        );
    }
}
