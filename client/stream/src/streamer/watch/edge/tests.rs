//! 逐项比对平移后的边缘查询和遍历已加载集合的规划。

use super::*;
use crate::StreamConfig;
use mw_world::{Chunk, ChunkLoader, ChunkSource, FaceCullMesher, Registry};
use std::sync::Arc;

const HOME: ChunkPos = ChunkPos::new(-5_000_000_000, -8, 4_000_000_000);

struct Empty;
impl ChunkSource for Empty {
    fn generate(&self, _: ChunkPos) -> Chunk {
        Chunk::default()
    }
}

fn stream(radius_h: i32, radius_v: i32) -> ChunkStreamer {
    let mut s = ChunkStreamer::new(
        Arc::new(Empty),
        Arc::new(Registry::new()),
        Arc::new(FaceCullMesher),
        StreamConfig {
            radius_h,
            radius_v,
            threads: 1,
            ..StreamConfig::default()
        },
    );
    s.center = HOME;
    s
}

#[test]
fn edge_matches_complete_plan_in_all_directions_with_holes_and_pins() {
    for (radius, height) in [(8, 0), (11, 2), (32, 1)] {
        let mut s = stream(radius, height);
        let r = radius + s.loader.hysteresis;
        for (i, d) in ChunkLoader::sorted_offsets(r, height + s.loader.hysteresis)
            .into_iter()
            .enumerate()
        {
            if i % 5 != 0 {
                s.world.insert_chunk(HOME.offset(d), Chunk::default());
            }
        }
        let held = [HOME.offset([-r, 0, 0]), HOME.offset([5 * r, 0, 0])];
        let tickets = [HOME.offset([0, 0, r]), HOME.offset([1, 3 * r, 2])];
        for p in held.into_iter().chain(tickets) {
            s.world.insert_chunk(p, Chunk::default());
        }
        s.set_hold(held);
        s.set_tickets(tickets);
        s.plan_gate.complete = Some(s.world.loaded_stamp());
        for d in [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]] {
            s.center = HOME.offset(d);
            let edge = s.unload_edge(true, HOME);
            assert_eq!(edge, Some(HOME));
            let expected = s.planned_unload(None);
            assert!(!expected.is_empty());
            assert_eq!(s.planned_unload(edge), expected);
        }
    }
}

#[test]
fn only_a_completed_unchanged_set_can_use_the_edge() {
    let mut s = stream(8, 0);
    for d in s.load_offsets.clone() {
        s.world.insert_chunk(HOME.offset(d), Chunk::default());
    }
    assert_eq!(s.unload_edge(true, HOME), None);
    s.update(HOME.origin());
    assert_eq!(s.unload_edge(false, HOME), None);
    assert_eq!(s.unload_edge(true, HOME), Some(HOME));
    s.world.insert_chunk(HOME, Chunk::default());
    assert_eq!(s.unload_edge(true, HOME), Some(HOME));
    let extra = HOME.offset([50, 0, 0]);
    s.world.insert_chunk(extra, Chunk::default());
    assert_eq!(s.unload_edge(true, HOME), None);
    s.update(HOME.offset([1, 0, 0]).origin());
    assert!(!s.world.is_loaded(extra));
}

#[test]
fn dropping_a_hold_during_a_step_must_recheck_the_whole_world() {
    let mut s = stream(8, 0);
    for d in s.load_offsets.clone() {
        s.world.insert_chunk(HOME.offset(d), Chunk::default());
    }
    let extra = HOME.offset([80, 0, 0]);
    s.world.insert_chunk(extra, Chunk::default());
    s.set_hold([extra]);
    s.update(HOME.origin());
    assert!(s.plan_gate.complete.is_some());
    assert!(s.world.is_loaded(extra));
    s.set_hold([]);
    s.update(HOME.offset([0, 0, 1]).origin());
    assert!(!s.world.is_loaded(extra));
}
