//! 生成请求、游标和在途上限的测试。

use super::*;
use mw_world::{BlockDef, FaceCullMesher, Registry};
use std::sync::atomic::Ordering;

mod offsets;
mod waiting;

struct EmptySrc;
impl ChunkSource for EmptySrc {
    fn generate(&self, _pos: ChunkPos) -> Chunk {
        Chunk::default()
    }
}

fn test_streamer(threads: usize, rh: i32, rv: i32) -> ChunkStreamer {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let cfg = StreamConfig {
        threads,
        radius_h: rh,
        radius_v: rv,
        max_generating: 2,
        ..StreamConfig::default()
    };
    ChunkStreamer::new(
        Arc::new(EmptySrc),
        Arc::new(reg),
        Arc::new(FaceCullMesher),
        cfg,
    )
}

#[test]
fn stationary_full_range_plans_once_until_its_coordinates_change() {
    let mut s = test_streamer(1, 2, 1);
    let eye = BlockPos::new(8, 8, 8);
    for &offset in &s.load_offsets {
        s.world
            .insert_chunk(eye.chunk().offset(offset), Chunk::default());
    }
    s.update(eye);
    assert!(s.plan_gate.complete.is_some());
    assert_eq!(s.plan_gate.scans, 1);

    // 替换同一坐标的内容、消费事件都不需要重查加载范围。
    s.world.insert_chunk(eye.chunk(), Chunk::default());
    let _ = s.world.drain_events();
    for _ in 0..24 {
        s.update(eye);
    }
    assert_eq!(s.plan_gate.scans, 1);
    assert_eq!(s.load_cursor, s.load_offsets.len());

    s.set_view(3, 2);
    s.update(eye);
    assert_eq!(s.plan_gate.scans, 2);
    assert!(s.plan_gate.complete.is_none());
    assert!(!s.generating.is_empty());
}

#[test]
fn cursor_resets_when_crossing_chunk_boundary_and_set_view() {
    let mut s = test_streamer(1, 3, 2);
    let _ = s.update(BlockPos::new(8, 8, 8));
    let advanced = s.load_cursor;
    assert!(advanced > 0);
    // 跨区块移动：游标必须归零（若生成槽位有空位则从头推进，已满则停在 0）。
    s.generating.clear();
    s.load_cursor = s.load_offsets.len();
    let _ = s.update(BlockPos::new(40, 8, 8));
    assert!(s.load_cursor > 0 && s.load_cursor <= s.cfg.max_generating * depth::MOST);
    s.load_cursor = s.load_offsets.len();
    let _ = s.update(BlockPos::new(72, 8, 8));
    assert!(s.load_cursor <= s.cfg.max_generating * depth::MOST);
    // set_view 改半径：刷新偏移表并重置游标。
    let old_len = s.load_offsets.len();
    s.load_cursor = s.load_offsets.len();
    s.set_view(5, 2);
    assert_eq!(s.view_radius(), 5);
    assert_eq!(s.load_cursor, 0);
    assert!(s.load_offsets.len() > old_len);
}

#[test]
fn a_player_can_start_with_no_rings_then_change_detail_without_moving() {
    let mut s = test_streamer(1, 3, 1);
    let at = |x| ChunkPos::new(x, 0, 0);
    let tracked = [at(0), at(5), at(6), at(19)];
    s.mesh_step.extend(tracked.map(|p| (p, 1)));
    s.retier();

    s.set_player_view(32, 6);
    s.set_player_view(32, 6);
    s.retier();
    assert_eq!(tracked.map(|p| s.mesh_step[&p]), [1, 1, 2, 4]);
    let take_queue =
        |s: &mut ChunkStreamer| std::iter::from_fn(|| s.wanting_mesh.pop()).collect::<Vec<_>>();
    assert_eq!(take_queue(&mut s), [at(5), at(6), at(19)]);

    // 同一帧多次调节，按最后一次设置重建，不能漏掉步长不变的细邻块。
    s.load_cursor = 13;
    s.set_player_view(32, 10);
    s.set_player_view(32, 32);
    s.set_player_view(32, 32);
    s.retier();
    assert_eq!(tracked.map(|p| s.mesh_step[&p]), [1; 4]);
    assert_eq!(take_queue(&mut s), [at(5), at(6), at(19)]);
    assert_eq!(s.load_cursor, 13);
    s.set_player_view(32, 32);
    assert!(!s.lod_changed);
    s.retier();
    assert!(s.wanting_mesh.is_empty());

    s.set_player_view(32, 10);
    s.retier();
    assert_eq!(tracked.map(|p| s.mesh_step[&p]), [1, 1, 1, 2]);
    assert_eq!(take_queue(&mut s), [at(19)]);
}

#[test]
fn early_far_ring_survives_a_small_start_and_live_view_changes() {
    let cfg = StreamConfig {
        threads: 1,
        ..StreamConfig::for_view(4, 4, true)
    };
    assert!(cfg.lod.is_empty());
    let mut s = ChunkStreamer::new(
        Arc::new(EmptySrc),
        Arc::new(Registry::new()),
        Arc::new(FaceCullMesher),
        cfg,
    );
    let tracked = [5, 6, 12, 13].map(|x| ChunkPos::new(x, 0, 0));
    s.mesh_step.extend(tracked.map(|p| (p, 1)));
    for (radius, detail, expected) in [
        (32, 6, [1, 2, 2, 4]),
        (32, 32, [1; 4]),
        (24, 6, [1, 2, 4, 4]),
        (14, 14, [1; 4]),
        (32, 6, [1, 2, 2, 4]),
    ] {
        s.set_player_view(radius, detail);
        s.retier();
        assert_eq!(s.cfg.lod, StreamConfig::for_view(radius, detail, true).lod);
        assert_eq!(tracked.map(|p| s.mesh_step[&p]), expected);
        assert_eq!(s.view_radii(), (radius, 6));
    }
}

#[test]
fn switching_to_full_detail_discards_an_old_job_before_collecting_it() {
    for next_batch in [false, true] {
        let mut s = test_streamer(1, 3, 1);
        let p = ChunkPos::new(6, 0, 0);
        s.world.insert_chunk(p, Chunk::filled(mw_world::BlockId(1)));
        s.set_player_view(12, 6);
        s.retier();
        let (_, job) = s.prepare_mesh_job(p, false);
        assert_eq!(s.mesh_step[&p], 2);
        if next_batch {
            s.world.mark_mesh_dirty(p);
            s.swap_together();
            assert!(s.groups.holds(&p));
        }
        s.set_player_view(12, 12);
        job();
        let out = s.update(BlockPos::new(8, 8, 8));
        assert_eq!(s.meshing, 0);
        assert!(out.meshes.is_empty() && !s.is_chunk_meshed(p));
        assert_eq!(s.mesh_step[&p], 1);
        assert!(s.wanting_mesh.contains(&p), "等邻居到齐后补细网格");
    }
}

#[test]
fn max_meshing_caps_non_interactive_while_interactive_bypasses() {
    let mut s = test_streamer(1, 3, 2);
    s.center = ChunkPos::new(0, 0, 0);
    let max_m = s.max_meshing();
    assert_eq!(max_m, 4);
    // 放入 5×5×5 实心区块，保证 (0,0,0) 与 (1,0,0) 的 26 邻都齐全。
    for dy in -2..=2 {
        for dz in -2..=2 {
            for dx in -2..=2 {
                let cp = ChunkPos::new(dx, dy, dz);
                s.world
                    .insert_chunk(cp, Chunk::filled(mw_world::BlockId(1)));
            }
        }
    }
    // 非交互重建应严格受 max_meshing = 4 约束。
    let mut out = StreamUpdate::default();
    s.request_meshes(&mut out);
    assert!(s.meshing <= max_m, "meshing={} > max={max_m}", s.meshing);
    // 模拟已达上限：常规脏区块被挡住，显式 mark_interactive 的区块仍可旁路派发。
    s.meshing = max_m;
    let p_normal = BlockPos::new(4, 4, 4);
    let p_inter = BlockPos::new(16 + 4, 4, 4);
    s.world.set_block(p_normal, mw_world::BlockId(1));
    s.world.mark_mesh_dirty(p_normal.chunk());
    s.request_meshes(&mut out);
    assert_eq!(s.meshing, max_m);
    s.world.mark_mesh_dirty(p_inter.chunk());
    s.mark_interactive(p_inter);
    s.request_meshes(&mut out);
    assert_eq!(s.meshing, max_m + 1);
}

/// 只发请求、结果以后才到的来源，仿联机。
struct Remote(Arc<std::sync::atomic::AtomicUsize>);
impl ChunkSource for Remote {
    fn generate(&self, _pos: ChunkPos) -> Chunk {
        Chunk::default()
    }
    fn try_generate(&self, _pos: ChunkPos) -> Option<Chunk> {
        self.0.fetch_add(1, Ordering::Relaxed);
        None
    }
    fn deferred(&self) -> bool {
        true
    }
}

#[test]
fn a_remote_source_is_asked_for_a_full_batch_each_frame_but_no_more() {
    // 小机器一帧也要报得够多（只按生成上限报，铺世界会卡在帧率上）；核多的机器不能越报越多。
    for (base, most) in [(2, 32), (12, 192), (48, jobs::DEFERRED_MOST)] {
        let asked = Arc::default();
        let mut s = test_streamer(1, 8, 6);
        s.cfg.max_generating = base;
        s.source = Arc::new(Remote(Arc::clone(&asked)));
        s.update(BlockPos::new(8, 8, 8));
        assert_eq!(asked.load(Ordering::Relaxed), most, "基数 {base}");
        for _ in 0..20 {
            s.update(BlockPos::new(8, 8, 8));
            assert!(s.generating.len() <= most, "基数 {base}");
        }
    }
}
