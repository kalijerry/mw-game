//! 用完整目标列表核对已覆盖的前缀和实际派发次序。
use crate::{ChunkStreamer, StreamConfig};
use mw_world::{Chunk, ChunkPos, ChunkSource, FaceCullMesher, Registry};
use std::sync::{Arc, Mutex};

const HOME: ChunkPos = ChunkPos::new(1 << 32, -3, -(1 << 32));

/// 只记录请求，直到调用方收取空回复之前，请求一直占着在途名额。
#[derive(Default)]
struct Requests(Mutex<Vec<ChunkPos>>);

impl ChunkSource for Requests {
    fn generate(&self, _: ChunkPos) -> Chunk {
        unreachable!()
    }

    fn try_generate(&self, pos: ChunkPos) -> Option<Chunk> {
        self.0.lock().unwrap().push(pos);
        None
    }

    fn deferred(&self) -> bool {
        true
    }
}

fn full(radius_v: i32) -> (ChunkStreamer, Arc<Requests>) {
    let requests = Arc::new(Requests::default());
    let cfg = StreamConfig {
        radius_h: 8,
        radius_v,
        threads: 1,
        max_generating: 1,
        clean_cache_bytes: 0,
        ..StreamConfig::default()
    };
    let mut s = ChunkStreamer::new(
        requests.clone(),
        Arc::new(Registry::new()),
        Arc::new(FaceCullMesher),
        cfg,
    );
    s.center = HOME;
    for p in s.target_chunks(HOME.origin()) {
        s.world.insert_chunk(p, Chunk::default());
    }
    (s, requests)
}

#[test]
fn crossing_each_horizontal_edge_keeps_the_near_prefix() {
    let (mut s, _) = full(1);
    assert_eq!(s.covered_prefix(), s.load_offsets.len());
    for step in [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]] {
        s.center = HOME.offset(step);
        let all = s.target_chunks(s.center.origin());
        let near = all.iter().take_while(|p| p.dist_sq(s.center) <= 49).count();
        assert!(near > 0 && near < all.len());
        assert_eq!(s.covered_prefix(), near, "跨列方向 {step:?}");
        assert!(all[..near].iter().all(|&p| s.world.is_loaded(p)));
        assert!(all[near..].iter().any(|&p| !s.world.is_loaded(p)));
    }
}

#[test]
fn equal_counts_do_not_hide_holes_or_extend_the_prefix() {
    let (mut s, _) = full(1);
    let all = s.target_chunks(HOME.origin());
    let near = all.iter().take_while(|p| p.dist_sq(HOME) <= 49).count();
    let far = ChunkPos::new(HOME.x - (1 << 32), HOME.y, HOME.z);
    for (hole, extra, expected) in [
        (HOME, far, 0),
        // 滞后层也在半径 7 的球内，但不能顶替竖直范围内的区块。
        (HOME.offset([0, 1, 0]), HOME.offset([0, 2, 0]), 0),
        (HOME.offset([0, -1, 0]), HOME.offset([0, -2, 0]), 0),
        (HOME.offset([7, 0, 0]), HOME.offset([9, 0, 0]), 0),
        // 水平距离相同，上一层已在有序前缀之外。
        (HOME.offset([7, 1, 0]), far, near),
    ] {
        let chunk = s.world.remove_chunk(hole).unwrap();
        s.world.insert_chunk(extra, chunk);
        assert_eq!(s.world.loaded_count(), all.len());
        assert_eq!(s.covered_prefix(), expected, "缺块 {hole:?}");
        let chunk = s.world.remove_chunk(extra).unwrap();
        s.world.insert_chunk(hole, chunk);
        assert_eq!(s.covered_prefix(), all.len());
    }
}

#[test]
fn requests_resume_in_order_between_held_chunks_and_tickets() {
    let (mut s, requests) = full(1);
    s.center = HOME.offset([1, 0, 0]);
    let held = HOME.offset([20, 0, 0]);
    let ticket = HOME.offset([21, 0, 0]);
    s.set_hold([held]);
    s.set_tickets([ticket]);
    let mut expected = vec![held];
    let all = s.target_chunks(s.center.origin());
    expected.extend(all.into_iter().filter(|&p| !s.world.is_loaded(p)));
    expected.push(ticket);

    let limit = s.max_generating();
    assert!(limit < expected.len());
    s.request_generation_cursor();
    assert_eq!(requests.0.lock().unwrap().as_slice(), &expected[..limit]);
    let paused = s.load_cursor;
    s.request_generation_cursor();
    assert_eq!(s.load_cursor, paused);

    // 放宽上限，第一批仍在途。剩余前缘全部派发之后才轮到加载票。
    s.cfg.max_generating = 4;
    s.request_generation_cursor();
    assert_eq!(*requests.0.lock().unwrap(), expected);
    assert_eq!(s.load_cursor, s.load_offsets.len());
}

#[test]
fn a_full_watch_budget_leaves_the_center_unchecked_until_dispatch() {
    let (mut s, requests) = full(0);
    s.set_watch(Some(HOME.offset([32, 0, 0]).origin()));
    s.request_generation_cursor();
    assert_eq!(s.generating.len(), s.max_generating());
    assert_eq!(s.load_cursor, 0);

    s.set_watch(None);
    s.revoke(HOME);
    s.cfg.max_generating = 2;
    s.request_generation_cursor();
    assert_eq!(requests.0.lock().unwrap().last(), Some(&HOME));
}

#[test]
fn a_single_layer_can_skip_only_with_normal_order_and_sufficient_radius() {
    let (mut s, _) = full(0);
    assert_eq!(s.covered_prefix(), s.load_offsets.len());
    s.set_motion([60., 0., 0.]);
    s.refresh_load_offsets();
    assert_eq!(s.covered_prefix(), 0);
    s.set_motion([0.; 3]);
    s.refresh_load_offsets();
    assert_eq!(s.covered_prefix(), s.load_offsets.len());
    s.set_view(7, 7);
    assert_eq!(s.covered_prefix(), 0);
}
