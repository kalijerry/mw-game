//! 只在主线程推进卸载，用完整的卸载计划对照每帧交还的区块。

use super::{MAX_PENDING, PER_FRAME};
use crate::{ChunkStreamer, StreamConfig, StreamDiagEvent};
use mw_world::{
    BlockDef, BlockId, Chunk, ChunkLoader, ChunkPos, ChunkSource, Coord, FaceCullMesher, Registry,
    WorldEvent,
};
use std::sync::Arc;

const HOME: ChunkPos = ChunkPos::new(-3_000_000_000, 5, 4_000_000_000);

struct Unused;

impl ChunkSource for Unused {
    fn generate(&self, _: ChunkPos) -> Chunk {
        unreachable!()
    }
}

fn key(p: ChunkPos) -> [Coord; 3] {
    [p.x, p.y, p.z]
}

fn crossing() -> (ChunkStreamer, ChunkPos, Vec<ChunkPos>) {
    let mut registry = Registry::new();
    registry.register(BlockDef::solid("base:stone", 1)).unwrap();
    let cfg = StreamConfig {
        threads: 1,
        radius_h: 8,
        radius_v: 6,
        max_generating: 0,
        max_snapshots: 0,
        ..StreamConfig::default()
    };
    let mut s = ChunkStreamer::new(
        Arc::new(Unused),
        Arc::new(registry),
        Arc::new(FaceCullMesher),
        cfg,
    );
    s.update(HOME.origin());
    let next = HOME.offset([1, 0, 0]);
    // 只放入此次刚离开滞后圈的区块，模拟它们在屏幕上已有网格。
    for d in ChunkLoader::sorted_offsets(9, 6) {
        let p = HOME.offset(d);
        if ChunkPos::new(p.x, next.y, p.z).dist_sq(next) > 9 * 9 {
            s.world.insert_chunk(p, Chunk::default());
            s.live.insert(p);
        }
    }
    let _ = s.world.take_dirty();
    let _ = s.world.take_light_dirty();
    let _ = s.world.drain_events();
    let plan = s.loader.plan_unload(&s.world, next.origin());
    assert!(plan.len() > PER_FRAME);
    (s, next, plan)
}

#[test]
fn standing_still_drains_in_order_and_returns_the_latest_edit_once() {
    let (mut s, next, plan) = crossing();
    let mut removed = s.update(next.origin()).removed;
    assert_eq!(removed.len(), PER_FRAME);
    let dirty = plan[PER_FRAME];
    let edit = dirty.origin().offset([1, 2, 3]);
    s.world.set_block(edit, BlockId(1));
    let mut saved = Vec::new();
    for _ in 1..plan.len().div_ceil(PER_FRAME) {
        let out = s.update(next.origin());
        assert!(out.removed.len() <= PER_FRAME);
        removed.extend(out.removed);
        saved.extend(out.evicted);
    }
    assert!(s.pending_unload.is_empty());
    assert_eq!(removed, plan.iter().copied().map(key).collect::<Vec<_>>());
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].0, dirty);
    assert_eq!(saved[0].1.get(edit.local()), BlockId(1));
    assert_eq!(s.clean_cache_stats().entries, plan.len() - 1);
    assert_eq!(s.world.loaded_count(), 0);
    let events = s.world.drain_events().into_iter().filter_map(|e| match e {
        WorldEvent::ChunkUnloaded(p) => Some(p),
        _ => None,
    });
    assert!(events.eq(plan));
}

#[test]
fn returning_cancels_the_tail_and_a_jump_unloads_immediately() {
    let (mut s, next, plan) = crossing();
    s.update(next.origin());
    assert!(s.update(HOME.origin()).removed.is_empty());
    assert!(s.pending_unload.is_empty());
    for &p in &plan[PER_FRAME..] {
        assert!(s.is_chunk_loaded(p));
    }
    let far = HOME.offset([100, 0, 0]);
    assert_eq!(s.update(far.origin()).removed.len(), plan.len() - PER_FRAME);
    assert_eq!(s.world.loaded_count(), 0);
}

#[test]
fn changed_retention_wins_even_on_another_horizontal_step() {
    for change in 0..4 {
        let (mut s, next, plan) = crossing();
        s.update(next.origin());
        let kept = plan[PER_FRAME];
        match change {
            0 => s.set_watch(Some(kept.origin())),
            1 => s.set_hold([kept]),
            2 => s.set_tickets([kept]),
            _ => s.set_view(12, 12),
        }
        s.update(next.offset([1, 0, 0]).origin());
        assert!(s.pending_unload.is_empty());
        assert!(s.is_chunk_loaded(kept));
        assert!(s.world.loaded().all(|p| s.desired(p)));
    }
}

#[test]
fn revoke_is_immediate_and_the_tail_does_not_revoke_again() {
    let (mut s, next, plan) = crossing();
    s.update(next.origin());
    let p = plan[PER_FRAME];
    s.set_diag_enabled(true);
    s.revoke(p);
    assert!(!s.is_chunk_loaded(p));
    let _ = s.drain_diag_events();
    let out = s.update(next.origin());
    assert_eq!(out.removed.iter().filter(|&&k| k == key(p)).count(), 1);
    assert!(!s.drain_diag_events().contains(&StreamDiagEvent::Removed(p)));
}

#[test]
fn completed_generation_does_not_hide_unfinished_unloads() {
    let (mut s, next, _) = crossing();
    for p in s.target_chunks(next.origin()) {
        s.world.insert_chunk(p, Chunk::default());
    }
    let _ = s.world.take_dirty();
    let _ = s.world.take_light_dirty();
    s.cfg.max_generating = 1;
    s.update(next.origin());
    assert_eq!(s.load_cursor, s.load_offsets.len());
    assert!(s.plan_gate.complete.is_none());
    s.waiting_light.clear();
    assert!(!s.is_idle());

    // 维度停放时只撤下仍在屏幕上的网格。换回后继续卸载，不再交一遍撤销键。
    assert_eq!(s.withdraw_meshes().len(), s.pending_unload.len());
    s.remesh_all();
    for _ in 0..MAX_PENDING.div_ceil(PER_FRAME) {
        assert!(s.update(next.origin()).removed.is_empty());
    }
    assert!(s.pending_unload.is_empty());
    assert_eq!(s.world.loaded_count(), s.load_offsets.len());
    assert!(s.plan_gate.complete.is_some());
    assert!(s.is_idle());
}

#[test]
fn repeated_steps_bound_the_queue_and_replace_the_old_order() {
    let (mut s, next, _) = crossing();
    s.update(next.origin());
    let length = MAX_PENDING + 2 * PER_FRAME;
    let plan: Vec<_> = (0..length as Coord)
        .map(|dz| ChunkPos::new(HOME.x, HOME.y, HOME.z + dz))
        .collect();
    let first = s.start_unload(plan.clone(), true);
    assert_eq!(s.pending_unload.len(), MAX_PENDING);
    assert_eq!(first, plan[..2 * PER_FRAME]);
    assert!(s.pending_unload.iter().eq(&plan[2 * PER_FRAME..]));
}

#[test]
fn boundary_light_and_mesh_wait_until_completion_or_replanning() {
    for replan in [false, true] {
        let (mut s, _, _) = crossing();
        let neighbor = HOME.offset([1, 0, 0]);
        let opposite = HOME.offset([2, 0, 0]);
        let edited = HOME.offset([0, 1, 0]);
        let tail = HOME.offset([-1, 0, 0]);
        for p in [HOME, opposite, edited, tail] {
            s.world.insert_chunk(p, Chunk::default());
        }
        s.world.insert_chunk(neighbor, Chunk::filled(BlockId(1)));
        let _ = s.world.take_dirty();
        let _ = s.world.take_light_dirty();
        s.world.mark_light_dirty(edited);
        s.pending_unload.push_back(tail);
        let mut out = super::StreamUpdate::default();
        s.unload_slice(&[HOME], &mut out);
        assert!(s.waiting_light.contains(&edited));
        assert!(!s.waiting_light.contains(&neighbor));
        assert!(!s.wanting_mesh.contains(&neighbor));
        assert!(s.boundary_light.contains(&neighbor));
        // 同一块的另一侧下一帧才移出，不能在边界里再记一次。
        let count = s.boundary_light.len();
        s.unload_slice(&[opposite], &mut out);
        assert_eq!(s.boundary_light.len(), count);
        assert!(s.boundary_light.contains(&tail));
        if replan {
            s.start_unload(Vec::new(), false);
            assert!(s.waiting_light.contains(&tail));
        } else {
            s.revoke(tail);
            assert!(!s.boundary_light.contains(&tail));
            let last = s.resume_unload();
            assert!(last.is_empty());
            s.unload_slice(&last, &mut out);
            assert!(!s.waiting_light.contains(&tail));
        }
        assert!(s.waiting_light.contains(&neighbor));
        assert!(s.wanting_mesh.contains(&neighbor));
        assert_eq!(s.wanting_mesh.len(), 1);
        assert!(s.boundary_light.is_empty());
    }
}
