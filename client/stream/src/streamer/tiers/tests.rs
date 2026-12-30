//! 以原来逐块查步长、逐个枚举 26 邻块的做法核对分环和接缝。
use crate::{rings_for, ChunkStreamer, StreamConfig, StreamUpdate};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, ChunkSource, FaceCullMesher, Registry};
use std::collections::BTreeSet;
use std::sync::Arc;

struct Empty;

impl ChunkSource for Empty {
    fn generate(&self, _: ChunkPos) -> Chunk {
        Chunk::default()
    }

    fn deferred(&self) -> bool {
        true
    }
}

fn stream(center: ChunkPos) -> ChunkStreamer {
    let mut registry = Registry::new();
    registry.register(BlockDef::solid("base:stone", 1)).unwrap();
    let cfg = StreamConfig {
        threads: 1,
        radius_h: 12,
        radius_v: 1,
        lod: rings_for(12, 4),
        ..StreamConfig::default()
    };
    let mut s = ChunkStreamer::new(
        Arc::new(Empty),
        Arc::new(registry),
        Arc::new(FaceCullMesher),
        cfg,
    );
    s.center = center;
    s
}

/// 参照和实际更新从同一份旧步长出发。不开附加画法，队列里只有步长和接缝的变化。
fn compare(s: &mut ChunkStreamer) -> BTreeSet<ChunkPos> {
    assert!(s.wanting_mesh.is_empty());
    let mut steps = s.mesh_step.clone();
    let mut rebuild = BTreeSet::new();
    if s.lod_changed || (s.center != s.tiered_at && !s.cfg.lod.is_empty()) {
        for (&p, &old) in &s.mesh_step {
            let new = s.step_at(p);
            if new != old {
                steps.insert(p, new);
                rebuild.insert(p);
                for n in p.neighbors26() {
                    if s.mesh_step.get(&n) == Some(&1) {
                        rebuild.insert(n);
                    }
                }
            }
        }
    }
    let mut latest = s.latest.clone();
    if s.lod_changed && s.meshing > 0 {
        for p in &rebuild {
            if latest.get(p) != s.groups.requested(p) {
                latest.remove(p);
            }
        }
    }
    s.retier();
    assert_eq!(s.mesh_step, steps);
    assert_eq!(s.latest, latest);
    assert_eq!(s.tiered_at, s.center);
    assert!(!s.lod_changed);
    let got: BTreeSet<_> = std::iter::from_fn(|| s.wanting_mesh.pop()).collect();
    assert_eq!(got, rebuild);
    assert!(s.wanting_mesh.is_empty());
    got
}

#[test]
fn moving_across_both_hysteresis_bands_uses_each_old_step() {
    let center = ChunkPos::new(-3_000_000_000, -2, -90);
    let mut s = stream(center);
    // 水平距离相同，旧步长不同。在 4 和 8 两条环的滞后带内都应保持原状。
    let [a, b, c, d] = [[3, 0, 0], [3, 1, 0], [7, 0, 0], [7, 1, 0]].map(|v| center.offset(v));
    s.mesh_step.extend([(a, 1), (b, 2), (c, 2), (d, 4)]);
    s.latest.extend([(a, 1), (b, 2), (c, 3), (d, 4)]);
    s.meshing = 4;
    assert!(compare(&mut s).is_empty());
    s.center = center.offset([1, 0, 0]);
    assert_eq!(compare(&mut s), BTreeSet::from([a, b, d]));
    assert_eq!(s.latest.len(), 4, "单纯移动不撤销在途任务");
    s.center = center;
    assert!(compare(&mut s).is_empty());
    s.center = center.offset([-1, 0, 0]);
    assert_eq!(compare(&mut s), BTreeSet::from([a, b, c, d]));
}

#[test]
fn coarse_chunks_without_fine_neighbors_still_change_step_and_return_to_full_detail() {
    let center = ChunkPos::new(0, 0, 0);
    let mut s = stream(center);
    let a = center.offset([0, 1, -4]);
    let b = center.offset([0, -1, -8]);
    s.mesh_step.extend([(a, 4), (b, 2)]);
    s.latest.insert(a, 7);
    assert_eq!(compare(&mut s), BTreeSet::from([a, b]));
    s.set_player_view(12, 12);
    assert_eq!(compare(&mut s), BTreeSet::from([a, b]));
    assert_eq!([s.mesh_step[&a], s.mesh_step[&b]], [1, 1]);
    assert_eq!(s.latest[&a], 7, "没有在途任务时保留原序号");
    s.set_player_view(12, 4);
    assert_eq!(compare(&mut s), BTreeSet::from([a, b]));
    assert_eq!([s.mesh_step[&a], s.mesh_step[&b]], [2, 4]);
    assert!(compare(&mut s).is_empty());
}

#[test]
fn distant_watch_and_hold_keep_the_outermost_corner_seam() {
    let mut s = stream(ChunkPos::new(-4_294_967_296, 0, 0));
    let watch = ChunkPos::new(-4, 5, 9);
    let fine = watch.offset([3, 0, 0]);
    let corner = fine.offset([1, 1, 1]);
    s.mesh_step.extend([(fine, 1), (corner, 4)]);
    // 细块到玩家的 X 轴距离是 2³² - 1，恰好向外一圈的角邻块也要核对。
    s.set_watch(Some(watch.origin()));
    assert_eq!(compare(&mut s), BTreeSet::from([fine, corner]));
    assert_eq!(s.mesh_step[&corner], 2);
    s.set_watch(None);
    s.set_hold([fine]);
    assert_eq!(compare(&mut s), BTreeSet::from([fine, corner]));
    assert_eq!(s.mesh_step[&corner], 4);
    s.set_hold([]);
    assert_eq!(compare(&mut s), BTreeSet::from([fine]));
}

#[test]
fn changing_rings_cancels_old_seams_except_for_jobs_sent_as_a_group() {
    for grouped_ready in [false, true] {
        let center = ChunkPos::new(0, 0, 0);
        let mut s = stream(center);
        let grouped = center.offset([4, 0, 0]);
        let normal = center.offset([-4, 0, 0]);
        let seam = normal.offset([1, 1, 1]);
        let solid = || Chunk::filled(BlockId(1));
        s.world.insert_chunk(grouped, solid());
        let _ = s.world.take_light_dirty();
        s.swap_together();
        // 只派发，不收结果，当前批次的序号不受工作线程快慢影响。
        s.step_group(&mut StreamUpdate::default());
        let serial = s.latest[&grouped];
        if grouped_ready {
            assert!(s.groups.answers(grouped, serial));
            s.groups.keep(
                grouped,
                serial,
                Some(mw_scene::voxel::ChunkMesh {
                    key: [grouped.x, grouped.y, grouped.z],
                    revision: serial,
                    ..Default::default()
                }),
            );
        }
        assert_eq!(s.groups.requested(&grouped), Some(&serial));
        s.world.insert_chunk(normal, solid());
        s.world.insert_chunk(seam, solid());
        s.world.insert_chunk(center, solid());
        let (_, _normal_job) = s.prepare_mesh_job(normal, false);
        let (_, _seam_job) = s.prepare_mesh_job(seam, false);
        let (untouched, _center_job) = s.prepare_mesh_job(center, false);
        s.swap_together();
        assert!(s.groups.holds(&normal) && s.groups.requested(&normal).is_none());
        s.set_player_view(12, 12);
        assert_eq!(compare(&mut s), BTreeSet::from([grouped, normal, seam]));
        assert_eq!(s.latest[&grouped], serial);
        assert_eq!(s.latest[&center], untouched);
        assert!(!s.latest.contains_key(&normal) && !s.latest.contains_key(&seam));
        if grouped_ready {
            let mut out = StreamUpdate::default();
            assert!(s.step_group(&mut out));
            assert_eq!(out.meshes.len(), 1);
            assert_eq!(out.meshes[0].revision, serial);
        }
    }
}
