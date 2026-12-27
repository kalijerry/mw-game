//! 大视距下跨高度切换时，主线程必须有机会处理新位置和下一帧的输入。

use mw_stream::{ChunkStreamer, StreamChunkStage, StreamConfig, StreamDiagEvent};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, ChunkSource, FaceCullMesher, Registry};
use std::sync::Arc;

const HIGH: ChunkPos = ChunkPos::new(0, 63, 4);
const LOW: ChunkPos = ChunkPos::new(2, 4, 6);

struct Remote;

impl ChunkSource for Remote {
    fn deferred(&self) -> bool {
        true
    }

    fn generate(&self, _: ChunkPos) -> Chunk {
        unreachable!()
    }

    fn try_generate(&self, _: ChunkPos) -> Option<Chunk> {
        None
    }
}

fn sky(radius_h: i32, radius_v: i32) -> ChunkStreamer {
    let cfg = StreamConfig {
        radius_h,
        radius_v,
        threads: 1,
        max_generating: 1,
        ..StreamConfig::default()
    };
    let mut registry = Registry::new();
    registry.register(BlockDef::solid("base:stone", 1)).unwrap();
    let mut s = ChunkStreamer::new(
        Arc::new(Remote),
        Arc::new(registry),
        Arc::new(FaceCullMesher),
        cfg,
    );
    for pos in s.target_chunks(HIGH.origin()) {
        s.insert_remote(pos, Chunk::default());
    }
    let _ = s.world_mut().take_dirty();
    let _ = s.world_mut().take_light_dirty();
    let _ = s.world_mut().drain_events();
    s.update(HIGH.origin());
    s.set_diag_enabled(true);
    s
}

#[test]
fn switching_height_keeps_new_requests_visible_and_drains_old_chunks() {
    let mut s = sky(32, 6);
    let total = s.world().loaded_count();
    assert_eq!(total, 41_717);
    let mut max_batch = 0;
    let mut peak = std::time::Duration::ZERO;
    for i in 0..512 {
        let before = s.world().loaded_count();
        let start = std::time::Instant::now();
        s.update(LOW.origin());
        peak = peak.max(start.elapsed());
        let left = s.world().loaded_count();
        let events = s.drain_diag_events();
        max_batch = max_batch.max(before - left);
        if i == 0 {
            eprintln!("首批卸载 {} 块，耗时 {peak:?}", before - left);
            assert!(events.contains(&StreamDiagEvent::Stage(LOW, StreamChunkStage::Requested)));
        }
        if left == 0 {
            eprintln!(
                "共 {} 帧，单帧最多 {max_batch} 块，耗时峰值 {peak:?}",
                i + 1
            );
            break;
        }
    }
    assert_eq!(s.world().loaded_count(), 0);
    assert!(max_batch <= 512);
}

#[test]
fn turning_back_recovers_skipped_mesh_work_but_not_revoked_terrain() {
    let mut s = sky(32, 6);
    s.update(LOW.origin());
    let revoked = HIGH.offset([1, 0, 0]);
    assert!(s.is_chunk_loaded(revoked));
    s.revoke(revoked);
    assert!(!s.is_chunk_loaded(revoked));

    // 旧视野里有一块变脏，远离时它仍在待卸队尾，折返后应补交网格。
    s.world_mut().mark_mesh_dirty(HIGH);
    s.insert_remote(LOW, Chunk::default());
    s.update(LOW.origin());
    assert!(s.is_chunk_loaded(LOW));
    assert!(s.is_chunk_loaded(HIGH));
    assert!(!s.is_chunk_meshed(HIGH));

    s.update(HIGH.origin());
    assert!(s.is_chunk_meshed(HIGH));
    assert!(!s.is_chunk_loaded(revoked));
    assert!(!s.is_chunk_loaded(LOW));
    let retained = s.world().loaded_count();
    for _ in 0..16 {
        s.update(HIGH.origin());
    }
    assert_eq!(s.world().loaded_count(), retained);
}

#[test]
fn a_late_chunk_still_gets_its_mesh_after_the_old_queue_drains() {
    let mut s = sky(8, 2);
    s.update(LOW.origin());
    assert!(s.world().loaded_count() > 0);
    // 中途经过的高度在本轮卸载计划之外。它的网格要等折返后再建。
    let mid = ChunkPos::new(2, 30, 6);
    s.insert_remote(mid, Chunk::filled(BlockId(1)));
    for _ in 0..8 {
        s.update(LOW.origin());
        if s.world().loaded_count() == 1 {
            break;
        }
    }
    assert_eq!(s.world().loaded_count(), 1);
    assert!(s.is_chunk_loaded(mid));
    assert!(!s.is_chunk_meshed(mid));

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !s.draws(mid) && std::time::Instant::now() < deadline {
        s.update(mid.origin());
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(s.draws(mid));
}

#[test]
fn a_watched_chunk_is_retried_while_the_old_queue_is_still_draining() {
    let mut s = sky(18, 3);
    s.set_watch(Some(HIGH.origin()));
    s.update(LOW.origin());
    // 首轮已扫完观察点，这时再撤销中心块，下一次原地重试就要重新申请。
    s.revoke(HIGH);
    let _ = s.drain_diag_events();
    for _ in 0..8 {
        let before = s.world().loaded_count();
        s.update(LOW.origin());
        assert!(s.world().loaded_count() < before);
    }
    let events = s.drain_diag_events();
    assert!(events.contains(&StreamDiagEvent::Stage(HIGH, StreamChunkStage::Requested)));
}

#[test]
fn clearing_the_scene_at_once_matches_revoking_one_by_one() {
    let filled = || {
        let mut s = sky(8, 2);
        for x in -2..3 {
            s.insert_remote(HIGH.offset([x, 0, 0]), Chunk::filled(BlockId(1)));
        }
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !s.draws(HIGH.offset([2, 0, 0])) && std::time::Instant::now() < deadline {
            s.update(HIGH.origin());
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let _ = s.drain_diag_events();
        s
    };
    let (mut each, mut all) = (filled(), filled());
    let loaded: Vec<_> = each.world().loaded().collect();
    loaded.iter().for_each(|&pos| each.revoke(pos));
    all.revoke_all();
    let left = |s: &mut ChunkStreamer| {
        let mut gone = s.take_revoked();
        gone.sort_unstable();
        (gone, s.world().loaded_count(), s.is_chunk_meshed(HIGH))
    };
    let want = left(&mut each);
    assert!(!want.0.is_empty());
    assert_eq!(left(&mut all), want);

    // 清空后同一处还能重新要来、重新画。
    let _ = all.drain_diag_events();
    let asked = StreamDiagEvent::Stage(HIGH, StreamChunkStage::Requested);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !all.drain_diag_events().contains(&asked) {
        assert!(std::time::Instant::now() < deadline, "没有重新请求");
        all.update(HIGH.origin());
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    all.insert_remote(HIGH, Chunk::filled(BlockId(1)));
    while !all.draws(HIGH) {
        assert!(std::time::Instant::now() < deadline, "没有重新画出来");
        all.update(HIGH.origin());
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}
