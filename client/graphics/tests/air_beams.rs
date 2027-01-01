//! 看同一束光横穿暗室。背墙和挡板均在锥外，只统计空气里的光，避免混入墙面光斑。
//! 设置 MW_BEAM_SHOTS 保留各档对照图，设置 MW_BEAM_BENCH 另测空气通道时间。
use glam::{DVec3, Vec3};
use mw_graphics::grid::{cell, Material, CELLS};
use mw_graphics::voxel::effects::Effects;
use mw_graphics::voxel::lighting::{Beam, LocalLight};
use mw_graphics::voxel::pack::{ShaderPack, Tier};
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::particles::{Particle, ParticleSource, ParticleSprite};
use mw_scene::voxel::sky::DayCycle;
use mw_scene::voxel::vertex::ChunkVertex;
use mw_scene::voxel::ChunkMesh;
use std::{env, fs, path::Path};

const EYE: DVec3 = DVec3::new(8., 8., 20.);
const SIZE: [u32; 2] = [320, 200];

fn wall(blocked: bool) -> ChunkMesh {
    let mut mesh = ChunkMesh {
        revision: 1 + u64::from(blocked),
        ..Default::default()
    };
    let mut quad = |low, high, z| {
        let first = mesh.opaque.vertices.len() as u32;
        for (x, y) in [(low, 0.), (high, 0.), (high, 16.), (low, 16.)] {
            mesh.opaque.vertices.push(ChunkVertex {
                pos: [x, y, z],
                normal: 4,
                u: 0,
                v: 0,
                tile: 1,
                block_light: 0,
                sky_light: 0,
                ao: 0,
                flags: 0,
            });
        }
        mesh.opaque
            .indices
            .extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
    };
    quad(0., 16., 0.);
    if blocked {
        quad(7., 9., 13.);
    }
    mesh
}

// 仅在追踪网格里放一块侧板，截断灯到光束的路径，不改变相机看到的墙。
fn side_plate(r: &mut Renderer, present: bool) {
    let mut grid = r.grid_writer().unwrap();
    let solid = Material {
        tiles: [1; 6],
        ..Default::default()
    };
    grid.set_materials(vec![Material::default(), solid]);
    let mut cells = [cell(0, 0, 0); CELLS];
    if present {
        for y in 5..11 {
            for z in 6..12 {
                cells[4 + 16 * z + 256 * y] = cell(1, 0, 0);
            }
        }
    }
    grid.set([0; 3], &cells);
}

fn lamp(direction: Vec3) -> LocalLight {
    LocalLight {
        id: 1,
        at: DVec3::new(2., 8., 9.),
        color: Vec3::new(1., 0.78, 0.45),
        intensity: 9.,
        range: 12.,
        beam: Beam::Spot {
            direction,
            inner: 0.12,
            outer: 0.23,
        },
    }
}

fn smoke() -> Particle {
    Particle {
        pos: [8., 8., 9.],
        prev_pos: [8., 8., 9.],
        vel: [0.; 3],
        age: 0.,
        max_life: 1.,
        size: 1.,
        end_size: 1.,
        color: [0.1, 0.1, 0.1, 1.],
        source: ParticleSource::Sprite(ParticleSprite::Smoke),
        gravity: 0.,
        drag: 0.,
        collide: false,
        block_light: 0,
        sky_light: 0,
        spin: 0.,
        uv: [0., 0., 1., 1.],
        flat: false,
    }
}

fn draw(r: &mut Renderer, target: Option<&Path>) {
    let frame = Frame {
        eye: EYE,
        forward: Vec3::NEG_Z,
        up: Vec3::Y,
        seconds: 1.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 60.,
        far: 0.,
    };
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |_| {});
    r.draw(&frame, &ctx, output, target).unwrap();
}

fn shot(r: &mut Renderer, name: &str, lights: &[LocalLight]) -> Vec<u8> {
    let v = r.voxels().unwrap().0;
    v.set_local_lights(lights);
    let dir = env::var_os("MW_BEAM_SHOTS");
    let path = if let Some(folder) = &dir {
        fs::create_dir_all(folder).unwrap();
        let tier = if v.fast_raster() {
            "Fast".to_owned()
        } else {
            format!("{:?}", v.tier())
        };
        Path::new(folder).join(format!("{tier}-{name}.png"))
    } else {
        env::temp_dir().join(format!("mw-beams-{}.png", std::process::id()))
    };
    draw(r, Some(&path));
    let file = fs::read(&path).unwrap();
    if dir.is_none() {
        fs::remove_file(&path).unwrap();
    }
    let mut reader = png::Decoder::new(file.as_slice()).read_info().unwrap();
    let mut data = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut data).unwrap();
    data[..info.buffer_size()]
        .chunks_exact(info.color_type.samples())
        .map(|p| p[0])
        .collect()
}

// 取画面正中 8×8 的红通道平均增量，排除背景和烟本身的亮度。
fn gain(lit: &[u8], dark: &[u8]) -> f32 {
    let mut sum = 0.;
    for y in 96..104 {
        for x in 156..164 {
            let p = y * SIZE[0] as usize + x;
            sum += f32::from(lit[p]) - f32::from(dark[p]);
        }
    }
    sum / 64.
}

fn visible(lit: &[u8], dark: &[u8]) -> usize {
    lit.iter()
        .zip(dark)
        .filter(|(a, b)| **a > b.saturating_add(5))
        .count()
}

fn bench(r: &mut Renderer, tier: Tier) {
    if env::var_os("MW_BEAM_BENCH").is_none() {
        return;
    }
    r.keep_offscreen_target();
    let hand = LocalLight {
        at: EYE,
        ..lamp(Vec3::NEG_Z)
    };
    let mut times = [vec![], vec![], vec![]];
    for i in 0..12 {
        for j in 0..3 {
            let k = (i + j) % 3;
            let lamp = [None, Some(hand), Some(lamp(Vec3::X))][k];
            r.voxels().unwrap().0.set_local_lights(lamp.as_slice());
            draw(r, None);
            r.wait_idle().unwrap();
            if let Some(pass) = r.gpu_passes().iter().find(|p| p.name == "air") {
                if i > 0 {
                    times[k].push(pass.ms);
                }
            }
        }
    }
    for (name, mut samples) in ["关灯", "手持", "侧看"].into_iter().zip(times) {
        samples.sort_by(f32::total_cmp);
        eprintln!(
            "{tier:?} {name} air 中位数 {:?} ms，{} 帧",
            samples.get(samples.len() / 2),
            samples.len()
        );
    }
}

#[test]
fn beams_follow_cones_weather_smoke_and_depth() {
    let Ok(mut r) = Renderer::offscreen(SIZE, false) else {
        eprintln!("无可用离屏设备，跳过光束测试");
        return;
    };
    let tiles = TileSet::placeholder(4);
    for build in [
        ShaderPack::builtin,
        ShaderPack::fast_raster,
        ShaderPack::builtin_high,
        ShaderPack::builtin_top,
    ] {
        let pack = build();
        let tier = pack.tier;
        let actual = r.enable_voxels(&tiles, &pack).unwrap();
        let mut sky = DayCycle::new(0.).state();
        let (v, device) = r.voxels().unwrap();
        assert_eq!(actual, pack.origin, "{:?}", v.fallback());
        assert_eq!(v.tier(), tier);
        assert_eq!(v.fast_raster(), pack.caps().fast_raster);
        let effects = Effects::ALL
            .without(Effects::CLOUDS)
            .without(Effects::BLOOM)
            .without(Effects::EXPOSURE);
        v.effects = effects;
        v.sky_override = Some(sky);
        v.upload(device, &[wall(false)]);
        let lights = [lamp(Vec3::X)];
        let off = shot(&mut r, "off", &[]);
        let clear = shot(&mut r, "clear", &lights);
        let night = gain(&clear, &off);
        if tier == Tier::Baseline {
            assert_eq!(night, 0.);
            assert_eq!(visible(&clear, &off), 0);
            continue;
        }
        let turned = shot(&mut r, "turned", &[lamp(Vec3::Y)]);
        let mut hand = lamp(Vec3::NEG_Z);
        hand.at = EYE;
        let aim = gain(&shot(&mut r, "hand", &[hand]), &off);
        eprintln!("{tier:?} 晴夜 {night}，手持 {aim}");
        assert!(night > 12. && (5. ..80.).contains(&aim));
        assert!(gain(&turned, &off).abs() < 1.);
        assert!(visible(&turned, &off) > 60);
        r.voxels().unwrap().0.set_particles(&[smoke()]);
        let smoke_off = shot(&mut r, "smoke-off", &[]);
        let smoky = gain(&shot(&mut r, "smoke", &lights), &smoke_off);
        let v = r.voxels().unwrap().0;
        v.clear_particles();
        sky.overcast = 1.;
        // 近墙在雨柱起算距离以内，单独打开阴云也不能让前方光束消失。
        v.sky_override = Some(sky);
        let grey_off = shot(&mut r, "overcast-off", &[]);
        let grey = gain(&shot(&mut r, "overcast", &lights), &grey_off);
        assert!(grey > night + 2., "{tier:?} 阴天 {grey}，晴夜 {night}");
        sky.storm = 1.;
        r.voxels().unwrap().0.sky_override = Some(sky);
        let wet_off = shot(&mut r, "rain-off", &[]);
        let rain = gain(&shot(&mut r, "rain", &lights), &wet_off);
        eprintln!("{tier:?} 烟 {smoky}，雨雾 {rain}");
        assert!(rain > night + 2. && smoky > night + 2.);
        for switch in [Effects::SHAFTS, Effects::LAMP] {
            r.voxels().unwrap().0.effects = effects.without(switch);
            let dark = shot(&mut r, "disabled-off", &[]);
            assert_eq!(visible(&shot(&mut r, "disabled", &lights), &dark), 0);
        }
        r.voxels().unwrap().0.effects = effects;
        if matches!(tier, Tier::High | Tier::Top) {
            side_plate(&mut r, false);
        }
        bench(&mut r, tier);
        if matches!(tier, Tier::High | Tier::Top) {
            side_plate(&mut r, true);
            let dark = shot(&mut r, "side-off", &[]);
            let side = shot(&mut r, "side", &lights);
            assert!(gain(&side, &dark).abs() < 1., "光束绕过侧板");
            side_plate(&mut r, false);
        }
        let (v, device) = r.voxels().unwrap();
        v.upload(device, &[wall(true)]);
        let dark = shot(&mut r, "blocked-off", &[]);
        let blocked = shot(&mut r, "blocked", &lights);
        assert!(gain(&blocked, &dark).abs() < 1., "光束穿透挡板");
        assert!(visible(&blocked, &dark) > 60);
        assert_eq!(visible(&shot(&mut r, "cleared", &[]), &dark), 0);
    }
}
