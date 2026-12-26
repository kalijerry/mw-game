//! 已经加载齐全后，原地换块或跨入相邻区块都要重新检查缺口并重试。

use mw_stream::{ChunkStreamer, StreamConfig};
use mw_world::{BlockPos, Chunk, ChunkPos, ChunkSource, FaceCullMesher, Registry};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

const EYE: BlockPos = BlockPos::new(8, 8, 8);
const FAR: BlockPos = BlockPos::new(8 + 20 * 16, 8, 8);

/// 指定区块的前两次请求拿不到内容，其余请求都能立即取到空区块。
struct Remote {
    delayed: Option<ChunkPos>,
    attempts: AtomicUsize,
}

impl ChunkSource for Remote {
    fn generate(&self, _pos: ChunkPos) -> Chunk {
        Chunk::default()
    }

    fn try_generate(&self, pos: ChunkPos) -> Option<Chunk> {
        if self.delayed == Some(pos) && self.attempts.fetch_add(1, Ordering::Relaxed) < 2 {
            return None;
        }
        Some(self.generate(pos))
    }

    fn deferred(&self) -> bool {
        true
    }
}

/// 跨过多轮原地规划。请求在主线程应答，单层空区块也无需等待后台光照或网格。
fn stay(s: &mut ChunkStreamer, eye: BlockPos) {
    for _ in 0..32 {
        s.update(eye);
    }
}

fn loaded_stream(delayed: Option<ChunkPos>) -> ChunkStreamer {
    let source = Remote {
        delayed,
        attempts: AtomicUsize::new(0),
    };
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 0,
        threads: 1,
        ..StreamConfig::default()
    };
    let mut s = ChunkStreamer::new(
        Arc::new(source),
        Arc::new(Registry::new()),
        Arc::new(FaceCullMesher),
        cfg,
    );
    for pos in s.target_chunks(EYE) {
        s.insert_remote(pos, Chunk::default());
    }
    stay(&mut s, EYE);
    assert!(s.is_idle());
    s
}

#[test]
fn swapping_a_target_for_a_distant_chunk_preserves_count_but_requires_replanning() {
    let mut s = loaded_stream(None);
    let count = s.stats().loaded;
    let chunk = s.world_mut().remove_chunk(EYE.chunk()).unwrap();
    s.world_mut().insert_chunk(FAR.chunk(), chunk);
    assert_eq!(s.stats().loaded, count);

    stay(&mut s, EYE);
    assert!(!s.is_chunk_loaded(FAR.chunk()), "远处区块未卸载");
    assert!(s.is_chunk_loaded(EYE.chunk()), "视距内的缺块未补回");
    assert_eq!(s.stats().loaded, count);
}

#[test]
fn a_revoked_target_is_retried_without_moving() {
    let home = EYE.chunk();
    let mut s = loaded_stream(Some(home));
    s.revoke(home);
    assert!(!s.is_chunk_loaded(home));

    stay(&mut s, EYE);
    assert!(s.is_chunk_loaded(home), "撤销后应重试直到区块到达");
    assert!(s.is_chunk_meshed(home));
}

#[test]
fn crossing_one_chunk_retries_the_new_edge_without_other_loads_or_unloads() {
    let next = EYE.offset([16, 0, 0]);
    let edge = next.chunk().offset([1, 0, 0]);
    let mut s = loaded_stream(Some(edge));
    // 先补好新视距两侧，旧视距的区块都在卸载滞后圈里。跨界后只有前缘一块没到。
    for pos in s.target_chunks(next) {
        if pos != edge && !s.is_chunk_loaded(pos) {
            s.insert_remote(pos, Chunk::default());
        }
    }
    stay(&mut s, EYE);
    let count = s.stats().loaded;
    s.update(next);
    assert_eq!(s.stats().loaded, count);
    assert!(!s.is_chunk_loaded(edge));

    stay(&mut s, next);
    assert!(s.is_chunk_loaded(edge), "跨界后停下仍应重试前缘缺块");
    assert_eq!(s.stats().loaded, count + 1);
}

#[test]
fn a_watch_retries_its_missing_chunk_even_when_the_player_area_is_complete() {
    let mut s = loaded_stream(Some(FAR.chunk()));
    s.set_watch(Some(FAR));
    stay(&mut s, EYE);
    assert!(s.is_chunk_loaded(FAR.chunk()), "观察点仍有缺块");

    s.set_watch(None);
    stay(&mut s, EYE);
    assert!(!s.is_chunk_loaded(FAR.chunk()), "撤掉观察点后仍在保留");
}
