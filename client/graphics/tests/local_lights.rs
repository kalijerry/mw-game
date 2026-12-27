//! 同一块夜间地面上对照聚光、点光、体素遮挡和随车移动的灯。设 MW_LIGHT_SHOTS 可保留截图。

use glam::{DQuat, DVec3, Vec3};
use mw_graphics::grid::{cell, Material, CELLS};
use mw_graphics::voxel::effects::Effects;
use mw_graphics::voxel::lighting::{Beam, LocalLight};
use mw_graphics::voxel::pack::{ShaderPack, Tier};
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::lamps::Lamp;
use mw_scene::voxel::vertex::ChunkVertex;
use mw_scene::voxel::{ChunkMesh, MeshPart, Placement, SpaceId};
use std::{env, fs, path::PathBuf};

// 从区块原点量起。这里先转单精度再减原点就会把整块地上的灯挤到同一点。
const CHUNK: [i64; 3] = [1 << 32, 0, -(1 << 32)];
const CAR: SpaceId = SpaceId(11);

fn world(x: f64, y: f64, z: f64) -> DVec3 {
    DVec3::from_array(CHUNK.map(|c| (c * 16) as f64)) + DVec3::new(x, y, z)
}

fn floor() -> ChunkMesh {
    let vertices = [(0., 0.), (0., 16.), (16., 16.), (16., 0.)]
        .map(|(x, z)| ChunkVertex {
            pos: [x, 1., z],
            normal: 2,
            u: 0,
            v: 0,
            tile: 1,
            block_light: 0,
            sky_light: 0,
            ao: 0,
            flags: 0,
        })
        .to_vec();
    ChunkMesh {
        key: CHUNK,
        revision: 1,
        opaque: MeshPart {
            vertices,
            indices: vec![0, 1, 2, 0, 2, 3],
        },
        ..Default::default()
    }
}

// 只在射线网格中放板子，画面上看到的仍然是同一块地板。
fn plate(r: &mut Renderer, present: bool) {
    let mut grid = r.grid_writer().expect("高档要有体素网格");
    grid.set_materials(vec![
        Material::default(),
        Material {
            tiles: [1; 6],
            ..Default::default()
        },
    ]);
    let mut cells = [cell(0, 0, 0); CELLS];
    if present {
        for z in 8..11 {
            for x in 6..10 {
                cells[x + z * 16 + 4 * 256] = cell(1, 0, 0);
            }
        }
    }
    grid.set(CHUNK, &cells);
}

type Pixel = [u8; 3];

fn shot(r: &mut Renderer, name: &str) -> Vec<Pixel> {
    let frame = Frame {
        eye: world(8., 10., -2.),
        forward: Vec3::new(0., -0.7, 0.8).normalize(),
        up: Vec3::Y,
        seconds: 1.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 80.,
        far: 0.,
    };
    let dir = env::var_os("MW_LIGHT_SHOTS").map(PathBuf::from);
    let path = if let Some(folder) = &dir {
        fs::create_dir_all(folder).unwrap();
        folder.join(format!("{name}.png"))
    } else {
        env::temp_dir().join(format!("mw-lights-{}-{name}.png", std::process::id()))
    };
    let ctx = egui::Context::default();
    let ui = ctx.run_ui(Default::default(), |_| {});
    r.draw(&frame, &ctx, ui, Some(&path)).unwrap();
    let bytes = fs::read(&path).unwrap();
    if dir.is_none() {
        fs::remove_file(path).unwrap();
    }
    let mut reader = png::Decoder::new(bytes.as_slice()).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut pixels).unwrap();
    pixels[..info.buffer_size()]
        .chunks_exact(info.color_type.samples())
        .map(|p| [p[0], p[1], p[2]])
        .collect()
}

fn brighter(lit: &[Pixel], dark: &[Pixel]) -> usize {
    let sum = |p: &Pixel| p.iter().map(|&v| u16::from(v)).sum::<u16>();
    lit.iter()
        .zip(dark)
        .filter(|(a, b)| sum(a) > sum(b) + 45)
        .count()
}

fn place(r: &mut Renderer, x: f64, turn: DQuat) {
    // 让灯心始终在同一高度。旋转测试可以单独发现只更新了位置、没转方向的实现。
    let at = world(x, 4.5, 9.5) - turn * DVec3::new(16.5, 0.5, 0.5);
    let (v, device) = r.voxels().unwrap();
    v.place_space(device, CAR, Placement { at, turn }, false);
}

fn vehicle(r: &mut Renderer, dark: &[Pixel]) {
    let mesh = ChunkMesh {
        key: [1, 0, 0],
        revision: 1,
        lamps: vec![Lamp {
            panel: [0; 2],
            at: [0.5; 3],
            side: [0, -1, 0],
            color: [255, 192, 112],
            level: 14,
        }],
        ..Default::default()
    };
    let (v, device) = r.voxels().unwrap();
    v.upload_space(device, CAR, &[mesh]);
    place(r, 4., DQuat::IDENTITY);
    let first = shot(r, "car-x4");
    place(r, 12., DQuat::IDENTITY);
    let second = shot(r, "car-x12");
    assert!(brighter(&first, &second) > 100, "原处的灯还亮着");
    assert!(brighter(&second, &first) > 100, "灯没跟着车走");
    place(r, 12., DQuat::from_rotation_z(std::f64::consts::PI));
    assert_eq!(brighter(&shot(r, "car-up"), dark), 0, "灯转向后还照到地面");
    place(r, 12., DQuat::IDENTITY);
    r.voxels().unwrap().0.hide_space(CAR);
    assert_eq!(brighter(&shot(r, "hidden"), dark), 0);
    place(r, 12., DQuat::IDENTITY);
    assert!(brighter(&shot(r, "shown"), dark) > 100);
    r.voxels().unwrap().0.remove_space(CAR);
    assert_eq!(brighter(&shot(r, "removed"), dark), 0);
}

fn lamp(id: u64, beam: Beam) -> LocalLight {
    LocalLight {
        id,
        at: world(7.5, 6.5, 9.5),
        range: 16.,
        color: Vec3::new(1., 0.86, 0.63),
        intensity: 5.,
        beam,
    }
}

fn crowded(r: &mut Renderer, dark: &[Pixel]) {
    let mut lights: Vec<_> = (0..256)
        .map(|i| LocalLight {
            at: world(0.5 + (i % 16) as f64, 3., 0.5 + (i / 16) as f64),
            intensity: 0.5,
            range: 4.,
            ..lamp(i, Beam::Point)
        })
        .collect();
    r.voxels().unwrap().0.set_local_lights(&lights);
    let before = shot(r, "crowded");
    // 短程灯遍布整块地，不应只保留蹲在区块正中的一小团。
    assert!(brighter(&before, dark) > 3000);
    lights.reverse();
    r.voxels().unwrap().0.set_local_lights(&lights);
    let after = shot(r, "reversed");
    assert_eq!(brighter(&after, &before) + brighter(&before, &after), 0);
    let (v, _) = r.voxels().unwrap();
    let effects = v.effects;
    v.effects = effects.without(Effects::LAMP);
    assert_eq!(brighter(&shot(r, "disabled"), dark), 0);
    r.voxels().unwrap().0.effects = effects;
}

#[test]
fn moving_lights_follow_their_sources_and_stop_at_walls() {
    let mut r = match Renderer::offscreen([320, 200], false) {
        Ok(gpu) => gpu,
        Err(e) => {
            eprintln!("没有可用的离屏设备，跳过：{e}");
            return;
        }
    };
    let mut tiles = TileSet::placeholder(4);
    for pixel in tiles.layers[1].chunks_exact_mut(4) {
        pixel.copy_from_slice(&[200, 200, 200, 255]);
    }
    r.enable_voxels(&tiles, &ShaderPack::builtin_high())
        .unwrap();
    r.time_of_day = 0.;
    r.follow(world(8., 10., -2.));
    let (v, device) = r.voxels().unwrap();
    assert_eq!(v.tier(), Tier::High, "未启用高档光影");
    // 这里只比较地面的受光。朝上的灯也会照亮空中的雾，另见 air_beams。
    v.effects = Effects::ALL
        .without(Effects::SHAFTS)
        .without(Effects::CLOUDS)
        .without(Effects::EXPOSURE)
        .without(Effects::BLOOM);
    v.upload(device, &[floor()]);
    plate(&mut r, false);
    let dark = shot(&mut r, "off");
    let spot = |direction| {
        lamp(
            1,
            Beam::Spot {
                direction,
                inner: 0.18,
                outer: 0.42,
            },
        )
    };
    let mut set = |lights: &[LocalLight], name| {
        r.voxels().unwrap().0.set_local_lights(lights);
        shot(&mut r, name)
    };
    let cone = set(&[spot(Vec3::NEG_Y)], "spot");
    assert!(brighter(&cone, &dark) > 200, "正面没有光斑");
    let away = set(&[spot(Vec3::Y)], "away");
    assert_eq!(brighter(&away, &dark), 0, "背面透光");
    // 同位置同亮度的第九盏灯触发细分，每处仍应恰好取八盏。
    let tied: Vec<_> = (0..9)
        .map(|id| LocalLight {
            intensity: 2.5,
            ..lamp(id, Beam::Point)
        })
        .collect();
    let eight = set(&tied[..8], "eight");
    assert!(brighter(&eight, &dark) > 200);
    let nine = set(&tied, "nine");
    assert!(eight == nine, "细分前后地面像素不同");
    let point = set(&[lamp(1, Beam::Point)], "point");
    assert!(brighter(&point, &cone) > 200, "聚光与点光范围相同");
    plate(&mut r, true);
    assert!(brighter(&point, &shot(&mut r, "shadow")) > 200, "板下无影");
    plate(&mut r, false);
    crowded(&mut r, &dark);
    r.voxels().unwrap().0.set_local_lights(&[]);
    assert_eq!(brighter(&shot(&mut r, "cleared"), &dark), 0);
    vehicle(&mut r, &dark);
}
