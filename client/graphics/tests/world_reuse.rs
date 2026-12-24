//! 换世界时沿用的渲染器，画面要和新建的逐像素相同。
//!
//! 需要一块显卡或软件光栅化驱动；都没有时打印原因并跳过。
use glam::Vec3;
use mw_graphics::voxel::{
    pack::{ShaderPack, Tier},
    textures::TileSet,
};
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::{vertex::ChunkVertex, ChunkMesh};
use std::path::Path;

const SOURCE: u64 = 7;

/// 一块朝相机的方片。
fn mesh(key: [i32; 3], tile: u16) -> ChunkMesh {
    let mut m = ChunkMesh {
        key: key.map(i64::from),
        revision: 1,
        ..Default::default()
    };
    for (x, y) in [(2., 2.), (13., 2.), (2., 13.), (13., 13.)] {
        m.opaque.vertices.push(ChunkVertex {
            pos: [x, y, 8.],
            normal: 4,
            u: u8::from(x > 2.),
            v: u8::from(y > 2.),
            tile,
            block_light: 0,
            sky_light: 255,
            ao: 0,
            flags: 0,
        });
    }
    m.opaque
        .indices
        .extend([0, 1, 2, 2, 1, 3, 0, 2, 1, 2, 3, 1]);
    m
}

fn open(tier: Tier) -> Option<Renderer> {
    let mut gpu = match Renderer::offscreen([240, 160], false) {
        Ok(gpu) => gpu,
        Err(e) => {
            eprintln!("没有可用的图形设备，跳过：{e}");
            return None;
        }
    };
    let pack = ShaderPack::builtin_for(tier);
    let built = gpu.voxel_builder().build(&TileSet::placeholder(4), &pack);
    gpu.install_voxels(built.unwrap().from_source(SOURCE))
        .unwrap();
    Some(gpu)
}

fn shoot(gpu: &mut Renderer, meshes: &[ChunkMesh], file: &Path) -> Vec<u8> {
    let (voxels, device) = gpu.voxels().unwrap();
    voxels.upload(device, meshes);
    let frame = Frame {
        eye: Vec3::new(8., 8., 40.).into(),
        forward: Vec3::new(0.1, -0.1, -1.),
        up: Vec3::Y,
        seconds: 0.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 0.,
        far: 0.,
    };
    let ctx = egui::Context::default();
    let ui = ctx.run_ui(Default::default(), |_| {});
    gpu.draw(&frame, &ctx, ui, Some(file)).unwrap();
    std::fs::read(file).unwrap()
}

#[test]
fn a_reused_renderer_draws_the_next_world_like_a_new_one() {
    let dir = std::env::temp_dir().join(format!("mw-reuse-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let old = [mesh([-1, 0, 0], 1), mesh([0, 0, 0], 2), mesh([1, 0, 0], 3)];
    let new = [mesh([0, 1, 0], 3)];
    for tier in [Tier::Baseline, Tier::High] {
        let Some(mut used) = open(tier) else {
            return;
        };
        shoot(&mut used, &old, &dir.join("old.png"));
        assert!(!used.reuse_voxels(SOURCE + 1), "来源不同要重建");
        assert!(used.reuse_voxels(SOURCE));
        assert_eq!(used.voxels().unwrap().0.chunk_count(), 0);
        let got = shoot(&mut used, &new, &dir.join("used.png"));
        let mut fresh = open(tier).unwrap();
        let want = shoot(&mut fresh, &new, &dir.join("fresh.png"));
        assert!(got == want, "{tier:?} 画面不同");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
