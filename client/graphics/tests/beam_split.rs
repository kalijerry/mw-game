//! 固定侧视机位，只在追踪网格里换挡板。设置 MW_BEAM_SPLIT_SHOTS 导出原始画面和读数。
use glam::{DVec3, Vec3};
use mw_graphics::grid::{cell, Material, CELLS, SPAN};
use mw_graphics::voxel::effects::Effects;
use mw_graphics::voxel::lighting::{Beam, LocalLight};
use mw_graphics::voxel::pack::ShaderPack;
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_scene::scene::{Cube, Frame};
use mw_scene::voxel::particles::{Particle, ParticleSource, ParticleSprite};
use mw_scene::voxel::sky::DayCycle;
use std::{env, fs, path::PathBuf};

const SIZE: [u32; 2] = [144, 90];
const LAMP: LocalLight = LocalLight {
    id: 1,
    at: DVec3::new(0., 4., 0.),
    color: Vec3::new(1., 0.78, 0.45),
    intensity: 32.,
    range: 32.,
    beam: Beam::Spot {
        direction: Vec3::Z,
        inner: 10_f32.to_radians(),
        outer: 18_f32.to_radians(),
    },
};

#[derive(Clone, Copy)]
enum Plate {
    Open,
    Far,
    Near,
    Full,
}

// 眼睛在 +X 侧，近半板挡住 X >= 0，远半板挡住 X < 0。空区块也写入，明确网格已就绪。
fn plate(r: &mut Renderer, which: Plate) {
    let mut grid = r.grid_writer().unwrap();
    for x in [-1, 0] {
        let empty = [cell(0, 0, 0); CELLS];
        grid.set([x, 0, 1], &empty);
        // 光锥下沿在远端落到 Y = 0 以下，沿途也要有就绪的网格。
        grid.set([x, -1, 0], &empty);
        grid.set([x, -1, 1], &empty);
        let mut cells = empty;
        if matches!(
            (which, x),
            (Plate::Full, _) | (Plate::Far, -1) | (Plate::Near, 0)
        ) {
            for y in 1..=6 {
                for i in if x < 0 { 13..16 } else { 0..3 } {
                    cells[i + 16 * 8 + 256 * y] = cell(1, 0, 0);
                }
            }
        }
        grid.set([x, 0, 0], &cells);
    }
}

fn smoke(x: f64) -> Particle {
    Particle {
        pos: [x, 4., 16.],
        prev_pos: [x, 4., 16.],
        vel: [0.; 3],
        age: 0.,
        max_life: 1.,
        size: 2.,
        end_size: 2.,
        color: [0.1, 0.1, 0.1, 0.35],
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

struct Shot {
    pixels: Vec<u8>,
    red: [f32; 3],
}

struct Capture {
    folder: Option<PathBuf>,
    log: String,
}

impl Capture {
    fn shot(&mut self, r: &mut Renderer, name: &str) -> Shot {
        self.with_moving(r, name, &[])
    }

    fn with_moving(&mut self, r: &mut Renderer, name: &str, moving: &[Cube]) -> Shot {
        let frame = Frame {
            eye: DVec3::new(16., 4., 16.),
            forward: Vec3::NEG_X,
            up: Vec3::Y,
            seconds: 1.,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving,
            fov: 72.,
            far: 0.,
        };
        let path = match &self.folder {
            Some(dir) => dir.join(format!("{name}.png")),
            None => env::temp_dir().join(format!("mw-beam-split-{}.png", std::process::id())),
        };
        let ctx = egui::Context::default();
        let output = ctx.run_ui(Default::default(), |_| {});
        r.draw(&frame, &ctx, output, Some(&path)).unwrap();
        let file = fs::read(&path).unwrap();
        if self.folder.is_none() {
            fs::remove_file(path).unwrap();
        }
        let mut reader = png::Decoder::new(file.as_slice()).read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut pixels).unwrap();
        assert_eq!([info.width, info.height], SIZE);
        assert_eq!(info.color_type, png::ColorType::Rgba);
        let red = [64, 78, 70].map(|left| {
            let mut sum = 0.;
            for y in 43..47 {
                for x in left..left + 4 {
                    let index = (y * SIZE[0] as usize + x) * info.color_type.samples();
                    sum += f32::from(pixels[index]);
                }
            }
            sum / 16.
        });
        eprintln!("{name} {red:?}");
        if let Some(dir) = &self.folder {
            self.log.push_str(&format!("{name} {red:?}\n"));
            fs::write(dir.join("readings.txt"), &self.log).unwrap();
        }
        Shot { pixels, red }
    }
}

#[test]
fn static_occlusion_splits_the_beam_and_recovers() {
    let folder = env::var_os("MW_BEAM_SPLIT_SHOTS").map(PathBuf::from);
    let mut r = match Renderer::offscreen(SIZE, false) {
        Ok(r) => r,
        Err(error) if folder.is_none() => {
            eprintln!("无可用离屏设备，跳过光束对照 {error}");
            return;
        }
        Err(error) => panic!("无法导出离屏对照 {error}"),
    };
    if let Some(dir) = &folder {
        fs::create_dir_all(dir).unwrap();
    }
    let gpu = r.gpu_report();
    let log = format!(
        "{} {} {} {SIZE:?} 高档，红通道均值 [左、右、中]\n",
        gpu.name, gpu.device_type, gpu.backend,
    );
    eprintln!("{log}");
    let mut capture = Capture { folder, log };
    let pack = ShaderPack::builtin_high();
    let actual = r.enable_voxels(&TileSet::placeholder(4), &pack).unwrap();
    let v = r.voxels().unwrap().0;
    assert_eq!(actual, pack.origin, "{:?}", v.fallback());
    assert_eq!(v.tier(), pack.tier);
    v.effects = Effects::ALL
        .without(Effects::CLOUDS)
        .without(Effects::BLOOM)
        .without(Effects::EXPOSURE)
        .without(Effects::RAIN);
    v.sky_override = Some(DayCycle::new(0.).state());
    r.grid_writer().unwrap().set_materials(vec![
        Material::default(),
        Material {
            tiles: [1; 6],
            ..Default::default()
        },
    ]);

    plate(&mut r, Plate::Open);
    let dark = capture.shot(&mut r, "off");
    r.voxels().unwrap().0.set_local_lights(&[LAMP]);
    let clear = capture.shot(&mut r, "open-original");
    plate(&mut r, Plate::Far);
    let original = capture.shot(&mut r, "far-original");
    r.voxels().unwrap().0.set_split_beam_occlusion(true);
    let split = capture.shot(&mut r, "far-split");

    // 在相机背后加入运动方块，不改变主视图。出现和移除的第一帧都须切到正确路径。
    let cube = Cube {
        center: [20., 4., 16.],
        size: [1.; 3],
        color: 0x493f33,
        glow: 0.,
    };
    let moving = capture.with_moving(&mut r, "far-moving", &[cube]);
    let resumed = capture.shot(&mut r, "far-resumed");
    assert!(moving.pixels == original.pixels, "有运动方块时未回退");
    assert!(resumed.pixels == split.pixels, "移除运动方块后未恢复分段");

    // 近半射线经过的空气区块等待更新、槽位被别处占用、等待首写时都要回到原判定。
    r.grid_writer().unwrap().expect([0; 3]);
    let stale = capture.shot(&mut r, "far-stale");
    r.grid_writer()
        .unwrap()
        .set([SPAN[0].into(), 0, 0], &[cell(0, 0, 0); CELLS]);
    let replaced = capture.shot(&mut r, "far-replaced");
    r.grid_writer().unwrap().expect([0; 3]);
    let missing = capture.shot(&mut r, "far-pending");
    plate(&mut r, Plate::Far);
    r.voxels().unwrap().0.set_split_beam_occlusion(false);
    let restored = capture.shot(&mut r, "far-restored");
    assert!(original.pixels == restored.pixels, "关闭后未恢复原画面");

    plate(&mut r, Plate::Full);
    let full = capture.shot(&mut r, "full-original");
    r.voxels().unwrap().0.set_split_beam_occlusion(true);
    let blocked = capture.shot(&mut r, "full-split");
    plate(&mut r, Plate::Open);
    let open = capture.shot(&mut r, "open-split");
    // 分段可以补回中点判定漏掉的光，无遮挡时不应新增暗点。
    let width = SIZE[0] as usize;
    for (i, (a, b)) in open.pixels.iter().zip(&clear.pixels).step_by(4).enumerate() {
        assert!(
            a >= b,
            "无遮挡时 ({}, {}) 变暗 {b} → {a}",
            i % width,
            i / width
        );
    }

    // 光锥沿 +Z 变宽。画面左侧看向更远的 Z，区间中点落在远半板后，右侧相反。
    // 两侧各取 4×4 像素，要求分段同时纠正左侧误暗和右侧漏光。
    for i in 0..2 {
        let low = dark.red[i];
        let high = clear.red[i];
        assert!(high > low + 10.);
        assert!((open.red[i] - high).abs() <= 1.);
        assert!((full.red[i] - low).abs() <= 1.);
        assert!((blocked.red[i] - low).abs() <= 1.);
        let old = if i == 0 { low } else { high };
        assert!((original.red[i] - old).abs() <= 1.);
        assert!((stale.red[i] - old).abs() <= 1.);
        assert!((replaced.red[i] - old).abs() <= 1.);
        assert!((missing.red[i] - old).abs() <= 1.);
        assert!(split.red[i] > low + 2. && split.red[i] < high - 2.);
    }

    // 同一团烟只换挡板。先挡另一半，再挡烟所在半段，中心亮度应随之下降。
    for (name, x, lit, dim) in [
        ("near", 2., Plate::Far, Plate::Near),
        ("far", -2., Plate::Near, Plate::Far),
    ] {
        r.voxels().unwrap().0.set_particles(&[smoke(x)]);
        plate(&mut r, lit);
        let a = capture.shot(&mut r, &format!("smoke-{name}-lit"));
        plate(&mut r, dim);
        let b = capture.shot(&mut r, &format!("smoke-{name}-dim"));
        assert!(a.red[2] > b.red[2] + 1., "{name} 烟团未随遮挡变化");
    }
    let v = r.voxels().unwrap().0;
    v.clear_particles();
    v.set_local_lights(&[]);
    let off = capture.shot(&mut r, "off-again");
    assert!(off.pixels == dark.pixels, "关灯后仍有残影");
}
