//! #4359 光栅着色器热路径与无水跳过逻辑的回归测试。
use crate::effect::FarSea;
use crate::voxel::pack::ShaderPack;
use crate::voxel::textures::TileSet;
use crate::Renderer;
use glam::Vec3;
use mw_scene::scene::Frame;
use mw_scene::voxel::vertex::{flags, ChunkVertex};
use mw_scene::voxel::{ChunkMesh, MeshPart};

fn quad(part: &mut MeshPart, corners: [[f32; 3]; 4], normal: u8, f: u8, both_sides: bool) {
    let base = part.vertices.len() as u32;
    for pos in corners {
        part.vertices.push(ChunkVertex {
            pos,
            normal,
            u: 0,
            v: 0,
            tile: 1,
            block_light: 0,
            sky_light: 255,
            ao: 3,
            flags: f,
        });
    }
    part.indices
        .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    if both_sides {
        part.indices
            .extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);
    }
}

fn draw_n(r: &mut Renderer, eye: Vec3, forward: Vec3, n: usize) {
    let path = std::env::temp_dir().join(format!("mw-hotpath-{}.png", std::process::id()));
    let frame = Frame {
        eye: eye.into(),
        forward: forward.normalize(),
        up: Vec3::Y,
        seconds: 1.0,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 75.,
        far: 0.,
    };
    for _ in 0..n {
        let ctx = egui::Context::default();
        let output = ctx.run_ui(Default::default(), |_| {});
        r.draw(&frame, &ctx, output, Some(&path)).expect("draw");
    }
    let _ = std::fs::remove_file(path);
}

#[test]
fn shader_hotpath_invariants_hold() {
    let air = include_str!("../shaders/top/air.wgsl");
    let air_clouds = include_str!("../shaders/top/air_clouds.wgsl");
    let water = include_str!("../shaders/top/water.wgsl");
    let mirror = include_str!("../shaders/top/water_mirror.wgsl");
    let planar = include_str!("../shaders/top/water_planar.wgsl");
    let far = include_str!("../shaders/top/water_far.wgsl");
    let refract = include_str!("../shaders/top/water_refract.wgsl");
    assert!(air.lines().count() <= 300 && air.len() <= 24 * 1024);
    assert!(water.lines().count() <= 300 && water.len() <= 24 * 1024);
    assert!(!air.contains("(AIR_CELLS + 1) * (AIR_CELLS + 1)"));
    assert!(air.contains("upsample_air(") && air.contains("air_march_jitter("));
    assert!(air_clouds.contains("for (var k = 0; k < 9; k++)"));
    assert!(air_clouds.contains("diff >= 0.002 * here + 0.01"));
    assert!(mirror.contains("const PLANAR_ENOUGH = 0.96;"));
    assert!(mirror.contains("known < PLANAR_ENOUGH || planar.a < PLANAR_ENOUGH"));
    assert!(planar.contains("step_cap"));
    assert!(far.contains("fn water_probe_fs("));
    assert!(refract.contains("fn wave_tap_cap("));
    assert!(refract.contains("if far > 20. || shine > 0.96 { return 2; }"));
}

#[test]
fn occluded_water_and_sub_sea_far_sea_enter_idle_and_recover() {
    let Ok(mut r) = Renderer::offscreen([64, 48], false) else {
        return;
    };
    r.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin_top())
        .expect("shader pack");
    let mut wall = MeshPart::default();
    quad(
        &mut wall,
        [
            [-32., -16., 2.],
            [-32., 32., 2.],
            [32., 32., 2.],
            [32., -16., 2.],
        ],
        5,
        0,
        true,
    );
    let mut pool = MeshPart::default();
    quad(
        &mut pool,
        [[0., 3., 0.], [0., 3., 16.], [16., 3., 16.], [16., 3., 0.]],
        2,
        flags::LIQUID | flags::FINE_UV,
        false,
    );
    let (v, dev) = r.voxels().expect("voxel renderer");
    v.upload(
        dev,
        &[ChunkMesh {
            key: [0, 0, 0],
            revision: 1,
            opaque: wall,
            translucent: MeshPart::default(),
            lamps: Vec::new(),
        }],
    );
    // 只有不透明墙、没有水：无需水面资源，直接视为空闲。
    draw_n(&mut r, Vec3::new(8., 6., -2.), Vec3::Z, 2);
    let (v, _) = r.voxels().unwrap();
    assert!(v.water_is_idle() && v.wet().is_none());

    // 远海启用但镜头低于 sea.height + 0.05：远海整屏弃片，直接判为不可见。
    let far_sea = Some(FarSea {
        height: 10.0,
        area: 1e6,
    });
    assert!(!super::far_sea_visible(far_sea, 10.04));
    assert!(super::far_sea_visible(far_sea, 10.05));
    assert!(!super::far_sea_visible(None, 20.0));

    // 墙后有水：连续遮挡探针为空后进入 idle（跳过 behind 复制与平面倒影）。
    let (v, dev) = r.voxels().unwrap();
    v.upload(
        dev,
        &[ChunkMesh {
            key: [0, 0, 1],
            revision: 1,
            opaque: MeshPart::default(),
            translucent: pool,
            lamps: Vec::new(),
        }],
    );
    draw_n(&mut r, Vec3::new(8., 6., -2.), Vec3::Z, 8);
    let (v, _) = r.voxels().unwrap();
    assert!(v.water_is_idle(), "墙后水体应进入 idle 跳过整屏复制与倒影");

    // 移到墙前直视水面：遮挡探针应快速恢复至非 idle。
    draw_n(&mut r, Vec3::new(8., 6., 10.), Vec3::new(0., -0.4, 0.9), 4);
    let (v, _) = r.voxels().unwrap();
    assert!(!v.water_is_idle(), "水面重新露出后应退出 idle");
}
