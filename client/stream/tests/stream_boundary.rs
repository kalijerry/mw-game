//! 补光和卸载后的网格状态。用实心地层区分没有面可画和仍在等网格。

mod mesh_diff;

use mw_scene::voxel::ChunkMesh;
use mw_stream::{ChunkStreamer, StreamChunkStage, StreamConfig};
use mw_world::{
    BlockDef, BlockId, BlockPos, Chunk, ChunkPos, ChunkSource, FaceCullMesher, Registry,
};
use std::sync::Arc;
use std::time::{Duration, Instant};

struct Solid;

impl ChunkSource for Solid {
    fn generate(&self, _pos: ChunkPos) -> Chunk {
        Chunk::filled(BlockId(1))
    }
}

fn buried() -> ChunkStreamer {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let cfg = StreamConfig {
        threads: 2,
        radius_h: 3,
        radius_v: 1,
        ..StreamConfig::default()
    };
    let mut s = ChunkStreamer::new(
        Arc::new(Solid),
        Arc::new(reg),
        Arc::new(FaceCullMesher),
        cfg,
    );
    s.set_diag_enabled(true);
    settle(&mut s, BlockPos::new(8, 8, 8));
    s
}

fn settle(s: &mut ChunkStreamer, eye: BlockPos) -> Vec<ChunkMesh> {
    let mut uploaded = Vec::new();
    let end = Instant::now() + Duration::from_secs(90);
    loop {
        let out = s.update(eye);
        s.mark_uploaded(&out.meshes.iter().map(|m| m.key).collect::<Vec<_>>());
        s.drain_diag_events();
        uploaded.extend(out.meshes);
        if s.is_idle() {
            return uploaded;
        }
        assert!(Instant::now() < end, "{:?}", s.stats());
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn relighting_a_buried_chunk_does_not_restart_mesh_wait() {
    let mut s = buried();
    let p = ChunkPos::new(0, 0, 0);
    assert!(s.is_chunk_meshed(p) && !s.draws(p));
    assert_eq!(s.chunk_stage_at(p).stage, StreamChunkStage::Shown);
    let jobs = s.timings().worker_jobs[2];
    s.world_mut().mark_light_dirty(p);
    settle(&mut s, p.origin());
    assert_eq!(s.timings().worker_jobs[2], jobs);
    assert!(s.is_chunk_meshed(p) && !s.draws(p));
    assert_eq!(
        s.chunk_stage_at(p).stage,
        StreamChunkStage::Shown,
        "{:?}",
        s.stats()
    );
}

#[test]
fn crossing_outer_edge_does_not_leave_idle_chunks_waiting() {
    let mut s = buried();
    let p = ChunkPos::new(-1, 0, 0);
    let outside = ChunkPos::new(-2, 0, 0);
    assert!(s.is_chunk_loaded(outside));
    assert_eq!(s.chunk_stage_at(p).stage, StreamChunkStage::Shown);
    for x in 1..=3 {
        settle(&mut s, ChunkPos::new(x, 0, 0).origin());
    }
    assert!(!s.is_chunk_loaded(outside));
    assert!(s.is_chunk_loaded(p) && s.is_chunk_meshed(p));
    assert_eq!(s.chunk_stage_at(p).stage, StreamChunkStage::Shown);
    assert!(s.draws(p));
    // 折返后原来的遮挡恢复，不再保留边界面。
    settle(&mut s, ChunkPos::new(0, 0, 0).origin());
    assert!(s.is_chunk_loaded(outside));
    assert!(!s.draws(p));
    assert_eq!(s.chunk_stage_at(p).stage, StreamChunkStage::Shown);
}

#[test]
fn revoking_a_retained_neighbor_exposes_its_face() {
    let mut s = buried();
    let eye = ChunkPos::new(1, 0, 0).origin();
    let p = ChunkPos::new(-2, 0, 0);
    let outside = p.offset([-1, 0, 0]);
    settle(&mut s, eye);
    assert!(s.is_chunk_loaded(outside) && !s.draws(p));
    s.revoke(outside);
    settle(&mut s, eye);
    assert!(!s.is_chunk_loaded(outside));
    assert!(s.draws(p));
    assert_eq!(s.chunk_stage_at(p).stage, StreamChunkStage::Shown);
}

#[test]
fn ticketed_edge_rebuilds_only_when_visible_again() {
    let mut s = buried();
    let p = ChunkPos::new(0, 0, 0);
    let side = p.offset([1, 0, 0]);
    assert!(s.is_chunk_meshed(p) && !s.draws(p));
    s.set_tickets([p, side]);
    let far = ChunkPos::new(20, 0, 0).origin();
    settle(&mut s, far);
    assert!(s.is_chunk_loaded(p) && !s.draws(p));
    assert_eq!(s.chunk_stage_at(p).stage, StreamChunkStage::Shown);

    // 撤销其中一块后，旁边保活的区块不能被同帧的成批更新带上。
    s.set_tickets([p]);
    s.revoke(side);
    s.swap_together();
    assert!(!s.swap_pending());

    // 只让这一个区块可见，避免新载入的邻块顺带触发重建。
    s.set_hold([p]);
    settle(&mut s, far);
    assert!(s.draws(p));
    assert_eq!(s.chunk_stage_at(p).stage, StreamChunkStage::Shown);
}

// 保留视距 32 的两层相邻卸载边界。只在要观察的区域模拟实心地层。
struct Seam;

impl ChunkSource for Seam {
    fn generate(&self, p: ChunkPos) -> Chunk {
        if (-29..=-27).contains(&p.x) && (-2..=0).contains(&p.y) && (4..=7).contains(&p.z) {
            Chunk::filled(BlockId(1))
        } else {
            Chunk::default()
        }
    }
}

// 先在原处重建，再移动到下一步。同一视点、同一分环，确保比较期间没有换区块或改光照。
fn check_edge(s: &mut ChunkStreamer, eye: BlockPos, p: ChunkPos, batch: &[ChunkMesh]) {
    let key = [p.x, p.y, p.z];
    let stamp = s.world_mut().loaded_stamp();
    let before = s.world().share_around(p, 1);
    s.remesh([p]);
    let rebuilt = settle(s, eye);
    assert!(stamp.matches(s.world()), "加载集合改变，不能对照");
    let after = s.world().share_around(p, 1);
    let core = before.iter().position(|c| c.pos == p).unwrap();
    let empty = ChunkMesh {
        key,
        ..Default::default()
    };
    let actual = batch.iter().rfind(|m| m.key == key).unwrap_or(&empty);
    let reference = rebuilt.iter().rfind(|m| m.key == key).unwrap_or(&empty);
    mesh_diff::check(reference, actual, (&after[core].chunk, &before[core].chunk));
    for (a, b) in before.iter().zip(&after) {
        assert_eq!(a.pos, b.pos);
        assert!(Arc::ptr_eq(&a.chunk, &b.chunk), "方块代次变化 {:?}", a.pos);
        assert_eq!(
            a.light_revision, b.light_revision,
            "邻接光照变化 {:?}",
            a.pos
        );
    }
}

#[test]
fn outer_two_steps_at_radius_32() {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let cfg = StreamConfig {
        threads: 4,
        max_generating: 256,
        ..StreamConfig::for_view(32, 8, false)
    };
    let mut s = ChunkStreamer::new(Arc::new(Seam), Arc::new(reg), Arc::new(FaceCullMesher), cfg);
    s.set_diag_enabled(true);
    let a = ChunkPos::new(-28, -1, 6);
    let b = ChunkPos::new(-28, -1, 5);
    for x in [2, 3] {
        settle(&mut s, ChunkPos::new(x, 4, 5).origin());
    }
    // 移动前强制重建一次，排除加载途中已有的等待标记。
    s.remesh([a, b]);
    settle(&mut s, ChunkPos::new(3, 4, 5).origin());
    for p in [a, b] {
        assert_eq!(s.chunk_stage_at(p).stage, StreamChunkStage::Shown);
        assert!(s.is_chunk_loaded(p.offset([-1, 0, 0])));
        assert!(s.is_chunk_meshed(p) && !s.draws(p));
    }
    let edge = ChunkPos::new(4, 4, 5).origin();
    let first = settle(&mut s, edge);
    assert!(!s.is_chunk_loaded(a.offset([-1, 0, 0])));
    assert!(s.is_chunk_loaded(b.offset([-1, 0, 0])));
    let first_draws = s.draws(a) && !s.draws(b);
    check_edge(&mut s, edge, a, &first);
    assert!(first_draws);
    let here = ChunkPos::new(4, 4, 6).origin();
    let second = settle(&mut s, here);
    assert!(!s.is_chunk_loaded(b.offset([-1, 0, 0])));
    let second_draws = s.draws(a) && s.draws(b);
    for p in [a, b] {
        // 完成后可能已被有限容量的诊断表淘汰。
        assert!(matches!(
            s.chunk_stage_at(p).stage,
            StreamChunkStage::Shown | StreamChunkStage::Unrequested
        ));
    }

    check_edge(&mut s, here, b, &second);
    assert!(second_draws);
}
