//! 有厚度的透明方块（冰）：看得到后面，越厚越蓝；没有它时水面一点不变。没有能离屏渲染的设备时跳过。
use glam::Vec3;
use mw_graphics::voxel::pack::{ShaderPack, Tier};
use mw_graphics::voxel::surface::Surface;
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_scene::scene::{Cube, Frame};
use mw_scene::voxel::glow::Inside;
use mw_scene::voxel::vertex::{flags, ChunkVertex};
use mw_scene::voxel::{ChunkMesh, MeshPart};

const ICE: u16 = 2;
const WATER: u16 = 1;

fn tiles() -> TileSet {
    let mut set = TileSet::placeholder(4);
    let ice = &mut set.layers[usize::from(ICE)];
    ice.chunks_exact_mut(4).for_each(|p| p[3] = 120);
    set.surfaces = vec![Surface::default(); set.layers.len()];
    set.surfaces[usize::from(ICE)].inside = Some(Inside {
        tint: [0xcf, 0xea, 0xf6],
        cloudy: 50,
    });
    set
}

/// 铺满一个区块、朝上的水平面。
fn sheet(y: f32, tile: u16, flags: u8) -> MeshPart {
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
                flags,
            })
            .to_vec(),
        indices: vec![0, 1, 2, 0, 2, 3],
    }
}

/// 地面在高 1 的地方，上面依次叠着 `clear` 里的面。
fn ground(revision: u64, clear: &[MeshPart]) -> ChunkMesh {
    let mut translucent = MeshPart::default();
    for part in clear {
        let base = translucent.vertices.len() as u32;
        translucent.vertices.extend(&part.vertices);
        let shifted = part.indices.iter().map(|i| i + base);
        translucent.indices.extend(shifted);
    }
    ChunkMesh {
        key: [0; 3],
        revision,
        opaque: sheet(1., 3, 0),
        translucent,
        lamps: Vec::new(),
    }
}

/// 俯视地面拍一张，返回画面中间一块的平均颜色和整张图。
fn shot(r: &mut Renderer, name: &str, scene: &ChunkMesh, moving: &[Cube]) -> ([f32; 3], Vec<u8>) {
    let (v, device) = r.voxels().expect("区块");
    v.upload(device, std::slice::from_ref(scene));
    let path = std::env::temp_dir().join(format!("mw-clear-{}-{name}.png", std::process::id()));
    let frame = Frame {
        eye: Vec3::new(8., 9., 5.),
        forward: Vec3::new(0., -1., 0.4),
        up: Vec3::Y,
        seconds: 1.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving,
        fov: 50.,
        far: 0.,
    };
    for _ in 0..4 {
        let ctx = egui::Context::default();
        let output = ctx.run_ui(Default::default(), |_| {});
        r.draw(&frame, &ctx, output, Some(&path)).expect("绘制");
    }
    let file = std::io::BufReader::new(std::fs::File::open(&path).expect("截图"));
    let mut reader = png::Decoder::new(file).read_info().expect("截图");
    let (w, h) = (reader.info().width as usize, reader.info().height as usize);
    let mut data = vec![0; w * h * 4];
    reader.next_frame(&mut data).expect("截图");
    let _ = std::fs::remove_file(path);
    let mut sum = [0.; 3];
    for y in h / 3..h * 2 / 3 {
        for x in w / 3..w * 2 / 3 {
            for (k, s) in sum.iter_mut().enumerate() {
                *s += f32::from(data[(y * w + x) * 4 + k]);
            }
        }
    }
    let count = ((h * 2 / 3 - h / 3) * (w * 2 / 3 - w / 3)) as f32;
    (sum.map(|s| s / count), data)
}

fn renderer() -> Option<Renderer> {
    let mut r = Renderer::offscreen([240, 160], false).ok()?;
    r.enable_voxels(&tiles(), &ShaderPack::builtin_top())
        .expect("着色器包");
    r.time_of_day = 0.42;
    let (v, _) = r.voxels().expect("区块");
    assert_eq!(v.tier(), Tier::Top, "最高档没编译过");
    Some(r)
}

#[test]
fn thicker_ice_is_bluer_and_shows_what_is_behind_it() {
    let Some(mut r) = renderer() else { return };
    let blue = |c: [f32; 3]| c[2] / c[0].max(1.);
    let ice = |y| [sheet(y, ICE, 0)];
    let (bare, _) = shot(&mut r, "bare", &ground(1, &[]), &[]);
    let (thin, _) = shot(&mut r, "thin", &ground(2, &ice(1.5)), &[]);
    let thick_ice = ground(3, &ice(5.));
    let (thick, clear) = shot(&mut r, "thick", &thick_ice, &[]);
    assert!(
        blue(bare) < blue(thin) && blue(thin) < blue(thick),
        "越厚应当越蓝：{bare:?} {thin:?} {thick:?}"
    );
    let cube = Cube {
        center: [8., 1.6, 8.],
        size: [2.; 3],
        color: 0xff2000,
        glow: 1.,
    };
    let (_, frozen) = shot(&mut r, "frozen", &thick_ice, &[cube]);
    assert!(clear != frozen, "冻在冰里的东西看不见");
}

#[test]
fn ice_over_and_under_water_is_drawn_and_leaves_no_trace_when_gone() {
    let Some(mut r) = renderer() else { return };
    let water = || sheet(3., WATER, flags::LIQUID | flags::FINE_UV);
    let (_, open) = shot(&mut r, "open", &ground(1, &[water()]), &[]);
    let (_, over) = shot(
        &mut r,
        "over",
        &ground(2, &[water(), sheet(4., ICE, 0)]),
        &[],
    );
    let (_, under) = shot(
        &mut r,
        "under",
        &ground(3, &[water(), sheet(2., ICE, 0)]),
        &[],
    );
    assert!(open != over && open != under && over != under);
    // 先后写反也一样：冰和水的次序由深度定，不看网格里的先后。
    let swapped = ground(4, &[sheet(4., ICE, 0), water()]);
    assert!(over == shot(&mut r, "swapped", &swapped, &[]).1);
    assert!(
        open == shot(&mut r, "again", &ground(5, &[water()]), &[]).1,
        "冰没了以后水面没有还原"
    );
}
