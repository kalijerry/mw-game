//! 未就绪网格再次参加调度时，仍以当前区块和光照为准。

use super::*;
use mw_world::{BlockId, PlainLight};

const HOME: ChunkPos = ChunkPos::new(0, 0, 0);
const SIDE: ChunkPos = ChunkPos::new(1, 0, 0);

#[test]
fn a_missing_neighbor_arriving_wakes_the_mesh_in_the_same_update() {
    let mut s = test_streamer(1, 3, 2);
    s.center = HOME;
    s.world.insert_chunk(HOME, Chunk::filled(BlockId(1)));
    for n in HOME.neighbors26() {
        if n != SIDE {
            s.world.insert_chunk(n, Chunk::default());
        }
    }
    let mut out = StreamUpdate::default();
    s.request_meshes(&mut out);
    assert_eq!(s.meshing, 0);
    assert!(s.wanting_mesh.contains(&HOME));

    s.world.insert_chunk(SIDE, Chunk::default());
    s.request_meshes(&mut out);
    assert_eq!(s.meshing, 1);
    assert!(s.wanting_mesh.is_empty());
}

fn shown_with_unsettled_neighbor() -> ChunkStreamer {
    let mut s = test_streamer(1, 3, 2);
    s.center = HOME;
    for p in std::iter::once(HOME).chain(HOME.neighbors26()) {
        s.world.insert_chunk(p, Chunk::filled(BlockId(1)));
        assert_eq!(
            s.world.settle_plain_light(p, &*s.registry),
            PlainLight::Settled
        );
    }
    let _ = s.world.take_dirty();
    s.live.insert(HOME);
    s.world.mark_mesh_dirty(HOME);
    s.world.mark_light_dirty(SIDE);
    s.request_meshes(&mut StreamUpdate::default());
    assert_eq!(s.meshing, 0);
    assert!(s.wanting_mesh.contains(&HOME));
    s
}

#[test]
fn unchanged_light_can_unblock_a_shown_mesh_without_another_dirty_event() {
    let mut s = shown_with_unsettled_neighbor();
    assert_eq!(
        s.world.settle_plain_light(SIDE, &*s.registry),
        PlainLight::Settled
    );
    assert!(s.world.take_dirty().is_empty());
    let mut out = StreamUpdate::default();
    s.bump_busy(SIDE, true);
    for _ in 0..2 {
        s.request_meshes(&mut out);
    }
    assert_eq!(s.meshing, 0);
    s.bump_busy(SIDE, false);
    for _ in 0..2 {
        s.request_meshes(&mut out);
    }
    assert_eq!(s.meshing, 1);
    assert!(s.wanting_mesh.is_empty());
}

#[test]
fn an_interactive_edit_bypasses_the_wait_for_settled_neighbors() {
    let mut s = shown_with_unsettled_neighbor();
    s.mark_interactive(HOME.origin().offset([8, 8, 8]));
    s.request_meshes(&mut StreamUpdate::default());
    assert_eq!(s.meshing, 1);
    assert!(s.interactive_dirty.is_empty());
    assert!(s.wanting_mesh.is_empty());
}

#[test]
fn revoking_a_waiting_mesh_does_not_block_its_replacement() {
    let mut s = shown_with_unsettled_neighbor();
    s.revoke(HOME);
    assert!(s.wanting_mesh.is_empty());
    assert!(!s.live.contains(&HOME));

    s.world.insert_chunk(HOME, Chunk::filled(BlockId(1)));
    s.request_meshes(&mut StreamUpdate::default());
    assert!(s.latest.contains_key(&HOME));
    assert!(!s.wanting_mesh.contains(&HOME));
    assert_eq!(s.meshing, 1);
}
