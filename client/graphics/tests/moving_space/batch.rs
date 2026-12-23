//! 远处多区块附着空间合批测试：验证绘制调用大幅下降、近处不变、远近切换和像素一致。
use super::difference;
use super::scene::{open, settled, slab, ID};
use glam::{DQuat, DVec3, Vec3};
use mw_graphics::voxel::pack::Tier;
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::{ChunkMesh, Placement, SpaceId};
use std::path::PathBuf;

/// 一座 4×4 区块的纯不透明多区块结构（每块有多个朝向的面，足够触发合批门槛）。
fn structure() -> Vec<ChunkMesh> {
    (0..4i64)
        .flat_map(|x| (0..4i64).map(move |y| [x - 2, y, 0]))
        .map(|key| {
            let mut m = ChunkMesh {
                key,
                revision: 1,
                ..Default::default()
            };
            slab(&mut m.opaque, [1., 1., 1.], [14., 14., 14.], 1);
            slab(&mut m.opaque, [2., 2., 14.], [8., 8., 15.], 2);
            m
        })
        .collect()
}

fn shoot_far(gpu: &mut Renderer, eye: Vec3, target: Vec3, far: f32) -> Vec<u8> {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let file: PathBuf =
        std::env::temp_dir().join(format!("mw-batch-{}-{n}.png", std::process::id()));
    let frame = Frame {
        eye: eye.into(),
        forward: (target - eye).normalize(),
        up: Vec3::Y,
        seconds: 0.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 0.,
        far,
    };
    let ctx = egui::Context::default();
    let ui = ctx.run_ui(Default::default(), |_| {});
    gpu.draw(&frame, &ctx, ui, Some(&file)).unwrap();
    let mut reader = png::Decoder::new(std::fs::File::open(&file).unwrap())
        .read_info()
        .unwrap();
    let mut pixels = vec![0; reader.output_buffer_size()];
    reader.next_frame(&mut pixels).unwrap();
    std::fs::remove_file(&file).unwrap();
    pixels
}

#[test]
fn distant_multi_chunk_space_batches_to_one_draw_call_and_matches_reference() {
    for compat in [true, false] {
        let Some(mut gpu) = open(Tier::Baseline, compat) else {
            return;
        };
        let meshes = structure();
        let at = Placement {
            at: DVec3::new(0., 60., -420.),
            turn: DQuat::IDENTITY,
        };
        let eye = Vec3::new(0., 80., 0.);
        let target = Vec3::new(0., 92., -420.);
        {
            let (voxels, device) = gpu.voxels().unwrap();
            voxels.clear();
            voxels.fog = [1200., 1600.];
            voxels.upload_space(device, ID, &meshes);
            voxels.place_space(device, ID, at, true);
        }
        shoot_far(&mut gpu, eye, target, 1000.);
        let got = shoot_far(&mut gpu, eye, target, 1000.);
        let stats = gpu.voxels().unwrap().0.voxel_stats();
        assert_eq!(stats.drawn_chunks, meshes.len(), "compat={compat}");
        assert_eq!(
            stats.draw_calls, 1,
            "远处 16 区块纯不透明结构应合批为 1 次绘制（compat={compat}），实际 {}",
            stats.draw_calls
        );

        let mut still = open(Tier::Baseline, compat).unwrap();
        {
            let (voxels, device) = still.voxels().unwrap();
            voxels.clear();
            voxels.fog = [1200., 1600.];
            voxels.upload(device, &settled(&meshes, at));
        }
        shoot_far(&mut still, eye, target, 1000.);
        let want = shoot_far(&mut still, eye, target, 1000.);

        let mut empty = open(Tier::Baseline, compat).unwrap();
        {
            let (voxels, _) = empty.voxels().unwrap();
            voxels.clear();
            voxels.fog = [1200., 1600.];
        }
        let blank = shoot_far(&mut empty, eye, target, 1000.);
        let (seen, _) = difference(&blank, &want);
        assert!(seen > 100, "参照画面应看得见远处的结构：{seen}");
        let (diff, most) = difference(&got, &want);
        if compat {
            assert_eq!(
                diff, 0,
                "compat=true 合批画面应与静止参照逐像素一致（{diff} 像素不同，最大 {most}）"
            );
        } else {
            assert!(
                diff <= seen / 200,
                "compat=false 合批画面应与静止参照一致（{diff}/{seen} 像素不同，最大 {most}）"
            );
        }

        // 拉近到 288 格以内自动切回逐区块路径，并可安全移除空间。
        let near = Placement {
            at: DVec3::new(0., 60., -180.),
            turn: DQuat::IDENTITY,
        };
        {
            let (voxels, device) = gpu.voxels().unwrap();
            voxels.place_space(device, ID, near, true);
        }
        shoot_far(&mut gpu, eye, Vec3::new(0., 92., -180.), 1000.);
        let near_stats = gpu.voxels().unwrap().0.voxel_stats();
        assert_eq!(near_stats.drawn_chunks, meshes.len());
        gpu.voxels().unwrap().0.remove_space(SpaceId(ID.0));
        shoot_far(&mut gpu, eye, target, 1000.);
    }
}
