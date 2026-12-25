//! 光栅着色器热路径回归测试：体积雾快速路径、水面反射早退、自适应降采样与遮挡探针。
use glam::Vec3;
use mw_graphics::voxel::pack::ShaderPack;
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::vertex::{flags, ChunkVertex};
use mw_scene::voxel::{ChunkMesh, MeshPart};
use std::sync::atomic::{AtomicU32, Ordering};

fn sheet(y: f32, f: u8) -> MeshPart {
    let corners = [(0., 0.), (0., 16.), (16., 16.), (16., 0.)];
    MeshPart {
        vertices: corners
            .map(|(x, z)| ChunkVertex {
                pos: [x, y, z],
                normal: 2,
                u: 0,
                v: 0,
                tile: 1,
                block_light: 0,
                sky_light: 255,
                ao: 0,
                flags: f,
            })
            .to_vec(),
        indices: vec![0, 1, 2, 0, 2, 3],
    }
}

fn wall(z: f32) -> MeshPart {
    let corners = [(0., 0.), (0., 16.), (16., 16.), (16., 0.)];
    MeshPart {
        vertices: corners
            .map(|(x, y)| ChunkVertex {
                pos: [x, y, z],
                normal: 5,
                u: 0,
                v: 0,
                tile: 0,
                block_light: 0,
                sky_light: 255,
                ao: 0,
                flags: 0,
            })
            .to_vec(),
        indices: vec![0, 1, 2, 0, 2, 3],
    }
}

fn render_frames(r: &mut Renderer, eye: Vec3, forward: Vec3, count: usize) -> Vec<u8> {
    static SHOTS: AtomicU32 = AtomicU32::new(0);
    let id = SHOTS.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("mw-hot-path-{}-{id}.png", std::process::id()));
    let frame = Frame {
        eye: eye.into(),
        forward,
        up: Vec3::Y,
        seconds: 1.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 75.,
        far: 0.,
    };
    for _ in 0..count {
        let ctx = egui::Context::default();
        let output = ctx.run_ui(Default::default(), |_| {});
        r.draw(&frame, &ctx, output, Some(&path)).expect("绘制");
    }
    let bytes = std::fs::read(&path).expect("截图");
    let _ = std::fs::remove_file(path);
    bytes
}

#[test]
fn shader_hot_paths_use_compact_sampling_and_early_exits() {
    let air = include_str!("../src/voxel/shaders/top/air.wgsl");
    assert!(
        !air.contains("(AIR_CELLS + 1) * (AIR_CELLS + 1)"),
        "air.wgsl 不应保留全屏 5×5 双边循环"
    );
    assert!(air.contains("fn sample_air("));
    assert!(air.contains("if is_sky || flat"));

    let mirror = include_str!("../src/voxel/shaders/top/water_mirror.wgsl");
    assert!(mirror.contains("const PLANAR_ENOUGH = 0.96;"));
    assert!(mirror.contains("known >= PLANAR_ENOUGH && planar.a >= PLANAR_ENOUGH"));

    let water = include_str!("../src/voxel/shaders/top/water.wgsl");
    assert!(water.contains("let far_cap = select("));
    assert!(water.contains("let look_cap = select("));

    let planar = include_str!("../src/voxel/shaders/top/water_planar.wgsl");
    assert!(planar.contains("any(min(near.xy, far.xy) >= vec2(1.))"));
}

#[test]
fn occluded_water_switches_to_depth_probe_cleanly() {
    let Ok(mut r) = Renderer::offscreen([192, 128], false) else {
        return;
    };
    r.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin_top())
        .expect("着色器包");
    r.time_of_day = 0.42;
    let eye = Vec3::new(8., 6., -4.);
    let forward = Vec3::new(0., 0., 1.);

    let solid_only = ChunkMesh {
        key: [0, 0, 0],
        revision: 1,
        opaque: wall(1.),
        translucent: MeshPart::default(),
        lamps: Vec::new(),
    };
    let (v, device) = r.voxels().expect("区块");
    v.effects = mw_graphics::voxel::effects::Effects::ALL
        .without(mw_graphics::voxel::effects::Effects::EXPOSURE);
    v.upload(device, &[solid_only]);
    let dry = render_frames(&mut r, eye, forward, 2);

    // 实心墙后放置不可见水面，连续多帧触发遮挡探针路径（跳过背景复制与片元着色）。
    let hidden_pool = ChunkMesh {
        key: [0, 0, 1],
        revision: 2,
        opaque: sheet(1., 0),
        translucent: sheet(3., flags::LIQUID | flags::FINE_UV),
        lamps: Vec::new(),
    };
    let (v, device) = r.voxels().expect("区块");
    v.upload(device, &[hidden_pool]);
    let occluded = render_frames(&mut r, eye, forward, 10);
    assert!(dry == occluded, "被完全遮挡的水面不应影响画面");
}
