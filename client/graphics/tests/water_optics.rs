//! 同一视角只切换一个水光学参数。没有可用设备时跳过，加载降档则失败。
use glam::{DVec3, Vec3};
use mw_graphics::grid::{cell, Material, CELLS, WATER};
use mw_graphics::voxel::{
    effects::Effects,
    lighting::{Beam, LocalLight},
    pack::{ShaderPack, Tier},
    textures::TileSet,
    WaterOptics,
};
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::{
    sky::DayCycle,
    submerged::Submerged,
    vertex::{flags, ChunkVertex},
    ChunkMesh, MeshPart,
};
use std::{fs, path::Path};

fn add(part: &mut MeshPart, corners: [[f32; 3]; 4], normal: u8, flags: u8) {
    let first = part.vertices.len() as u32;
    part.vertices.extend(corners.map(|pos| ChunkVertex {
        pos,
        normal,
        u: 0,
        v: 0,
        tile: 1,
        block_light: 0,
        sky_light: 255,
        ao: 0,
        flags,
    }));
    part.indices.extend([0, 1, 2, 0, 2, 3].map(|i| i + first));
}

fn pond(r: &mut Renderer, rain: bool) {
    let mut m = ChunkMesh {
        revision: 1 + u64::from(rain),
        ..Default::default()
    };
    let slab = |y| [[0., y, 0.], [0., y, 16.], [16., y, 16.], [16., y, 0.]];
    add(&mut m.opaque, slab(1.), 2, 0);
    add(
        &mut m.opaque,
        [[0., 1., 1.], [16., 1., 1.], [16., 10., 1.], [0., 10., 1.]],
        4,
        0,
    );
    if !rain {
        add(&mut m.translucent, slab(4.), 2, flags::LIQUID);
        add(
            &mut m.opaque,
            [[0., 7., 1.], [16., 7., 1.], [16., 7., 8.], [0., 7., 8.]],
            3,
            0,
        );
    }
    let (v, dev) = r.voxels().unwrap();
    v.upload(dev, &[m]);
    let mut grid = r.grid_writer().unwrap();
    grid.set_materials(vec![
        Material::default(),
        Material {
            tiles: [1; 6],
            ..Default::default()
        },
    ]);
    let mut cells = [cell(0, 15, 0); CELLS];
    cells[..256].fill(cell(1, 15, 0));
    if !rain {
        cells[256..1024].fill(cell(0, 15, 0) | WATER);
    }
    grid.set([0; 3], &cells);
}

fn lamp(y: f64, direction: Vec3) -> LocalLight {
    LocalLight {
        id: 1,
        at: DVec3::new(8., y, 6.),
        color: Vec3::new(0.35, 0.76, 1.),
        intensity: 22.,
        range: 13.,
        beam: Beam::Spot {
            direction,
            inner: 0.36,
            outer: 0.78,
        },
    }
}

fn draw(r: &mut Renderer, y: f32, pitch: f32, path: Option<&Path>) {
    // 雨后场景回到时间起点，让材质按新的初始湿度设置积水。
    let wet = r
        .voxels()
        .unwrap()
        .0
        .sky_override
        .is_some_and(|s| s.wet > 0.);
    let frame = Frame {
        eye: Vec3::new(8., y, 14.).into(),
        forward: Vec3::new(0., pitch, -1.).normalize(),
        up: Vec3::Y,
        seconds: if wet { 0. } else { 2.4 },
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 60.,
        far: 0.,
    };
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |_| {});
    r.draw(&frame, &ctx, output, path).unwrap();
}

fn shot(r: &mut Renderer, y: f32, pitch: f32, name: &str, o: WaterOptics) -> Vec<u8> {
    let v = r.voxels().unwrap().0;
    v.set_submerged((y < 4.).then_some(Submerged {
        surface: 4.,
        sky: 1.,
        lamp: 0.,
    }));
    v.set_water_optics(o);
    let dir = std::env::var_os("MW_WATER_SHOTS");
    let path = if let Some(folder) = &dir {
        fs::create_dir_all(folder).unwrap();
        Path::new(folder).join(format!("{name}.png"))
    } else {
        std::env::temp_dir().join(format!("water-{}-{name}.png", std::process::id()))
    };
    for _ in 0..4 {
        draw(r, y, pitch, None);
    }
    draw(r, y, pitch, Some(&path));
    let file = fs::read(&path).unwrap();
    if dir.is_none() {
        fs::remove_file(&path).unwrap();
    }
    let mut reader = png::Decoder::new(file.as_slice()).read_info().unwrap();
    let mut data = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut data).unwrap();
    data.truncate(info.buffer_size());
    data
}

fn changed(label: &str, a: &[u8], b: &[u8]) {
    let count = a.iter().zip(b).filter(|(l, r)| l != r).count();
    eprintln!("{label} 变化通道数 {count}");
    assert!(count > 100, "{label}");
}

#[test]
fn underwater_lighting_and_wet_wall() {
    let Ok(mut r) = Renderer::offscreen([320, 200], false) else {
        return;
    };
    let tier = Tier::Cinema;
    r.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin_for(tier))
        .unwrap();
    let v = r.voxels().unwrap().0;
    assert_eq!(v.tier(), tier, "{:?}", v.fallback());
    v.effects = Effects::ALL
        .without(Effects::BLOOM)
        .without(Effects::EXPOSURE)
        .without(Effects::CLOUDS);
    v.sky_override = Some(DayCycle::new(0.52).state());
    r.keep_offscreen_target();
    pond(&mut r, false);
    let on = WaterOptics::default();
    let full = shot(&mut r, 8., -0.71, "day", on);
    let flat = WaterOptics { sun: false, ..on };
    let clear = shot(&mut r, 8., -0.71, "sun", flat);
    changed("日月焦散", &full, &clear);
    let off = WaterOptics {
        dispersion: false,
        ..flat
    };
    assert!(
        clear == shot(&mut r, 8., -0.71, "flat", off),
        "关掉焦散后不能残留色散"
    );
    for (name, opts) in [
        (
            "edges",
            WaterOptics {
                dispersion: false,
                ..on
            },
        ),
        (
            "bend",
            WaterOptics {
                bending: false,
                ..on
            },
        ),
        (
            "trace",
            WaterOptics {
                refraction: false,
                ..on
            },
        ),
        ("range", WaterOptics { range: 8., ..on }),
    ] {
        changed(name, &full, &shot(&mut r, 8., -0.71, name, opts));
    }
    let v = r.voxels().unwrap().0;
    v.sky_override = Some(DayCycle::new(0.).state());
    v.set_local_lights(&[lamp(6., Vec3::NEG_Y)]);
    let a = shot(&mut r, 8., -0.71, "down", on);
    changed(
        "水上灯",
        &a,
        &shot(
            &mut r,
            8.,
            -0.71,
            "no-down",
            WaterOptics {
                from_above: false,
                ..on
            },
        ),
    );
    r.voxels().unwrap().0.set_local_lights(&[LocalLight {
        beam: Beam::Point,
        ..lamp(2., Vec3::Y)
    }]);
    let a = shot(&mut r, 4.5, 0.28, "up", on);
    changed(
        "水下灯",
        &a,
        &shot(
            &mut r,
            4.5,
            0.28,
            "no-up",
            WaterOptics {
                from_below: false,
                ..on
            },
        ),
    );
    let mut spot = lamp(2., Vec3::X);
    spot.at.x = 3.;
    spot.beam = Beam::Spot {
        direction: Vec3::X,
        inner: 0.10,
        outer: 0.19,
    };
    r.voxels().unwrap().0.set_local_lights(&[spot]);
    let a = shot(&mut r, 2., 0.08, "beam", on);
    changed(
        "光柱",
        &a,
        &shot(
            &mut r,
            2.,
            0.08,
            "no-beam",
            WaterOptics { beams: false, ..on },
        ),
    );
    pond(&mut r, true);
    let v = r.voxels().unwrap().0;
    let mut sky = DayCycle::new(0.52).state();
    sky.wet = 1.;
    v.sky_override = Some(sky);
    v.set_local_lights(&[lamp(5., Vec3::new(0., -1., -0.85))]);
    let a = shot(&mut r, 5., -0.14, "wet", on);
    changed(
        "积水",
        &a,
        &shot(
            &mut r,
            5.,
            -0.14,
            "no-wet",
            WaterOptics {
                puddles: false,
                ..on
            },
        ),
    );
}
