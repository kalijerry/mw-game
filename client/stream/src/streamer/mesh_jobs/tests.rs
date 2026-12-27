//! 核对常规网格的估光标记，以及成批任务带着在途光照派发时的补光。

use super::*;
use mw_world::{
    BlockAccess, BlockDef, BlockId, FaceCullMesher, MeshDetail, PlainLight, Registry, AIR,
};

pub(super) const HOME: ChunkPos = ChunkPos::new(-4_000_000_000, 1, 6);

struct Empty;

impl ChunkSource for Empty {
    fn generate(&self, _: ChunkPos) -> Chunk {
        Chunk::default()
    }

    fn deferred(&self) -> bool {
        true
    }
}

pub(super) fn stream() -> ChunkStreamer {
    let mut registry = Registry::new();
    registry.register(BlockDef::solid("base:stone", 1)).unwrap();
    let mut s = ChunkStreamer::new(
        Arc::new(Empty),
        Arc::new(registry),
        Arc::new(FaceCullMesher),
        StreamConfig {
            threads: 1,
            ..StreamConfig::default()
        },
    );
    s.center = HOME;
    s
}

pub(super) fn settled(s: &mut ChunkStreamer, pos: ChunkPos) {
    s.world.insert_chunk(pos, Chunk::filled(BlockId(1)));
    assert_eq!(
        s.world.settle_plain_light(pos, &*s.registry),
        PlainLight::Settled
    );
}

/// 以原先逐块查两张表的规则核对。旧亮度本身留在快照里，只有基线标记会变。
fn compare(s: &ChunkStreamer, interactive: bool) -> Vec<ChunkPos> {
    let original = s.world.share_around(HOME, 1);
    let mut parts = original.clone();
    let edited = s.estimate_stale(&mut parts, interactive);
    let mut expected = Vec::new();
    for (old, new) in original.iter().zip(parts) {
        let stale = s.waiting_light.contains(&old.pos) || s.lighting.contains_key(&old.pos);
        assert_eq!(new.lit.is_some(), old.lit.is_some() && !stale);
        assert_eq!(new.light, old.light);
        if interactive && stale && old.light.is_some() {
            expected.push(old.pos);
        }
    }
    assert_eq!(edited, expected);
    edited
}

#[test]
fn ready_mesh_keeps_the_same_sky_estimates_without_collecting_spread_targets() {
    let mut s = stream();
    let settled_neighbor = HOME.offset([-1, 0, 0]);
    let relight = HOME.offset([1, 0, 0]);
    let fresh = HOME.offset([1, 1, 1]);
    for p in [HOME, settled_neighbor, relight] {
        settled(&mut s, p);
    }
    let _ = s.world.take_light_dirty();
    // 远处有任务在途，不影响这个网格。
    let far = HOME.offset([3, 0, 0]);
    s.lighting.insert(far, 1);
    s.bump_busy(far, true);
    assert!(s.ready(HOME));
    assert!(compare(&s, false).is_empty());

    s.world.set_block(HOME.origin().offset([8, 8, 8]), AIR);
    s.world.mark_light_dirty(relight);
    s.world.insert_chunk(fresh, Chunk::default());
    s.waiting_light.extend(s.world.take_light_dirty());
    assert!(s.world.light_settled(HOME));
    assert!(!s.world.light_settled(relight));
    assert!(s.ready(HOME));
    assert!(compare(&s, false).is_empty());
    // 即使编辑基线已清除，只要还有旧光，交互任务仍需要传播。新块没有旧光。
    assert_eq!(compare(&s, true), [HOME, relight]);
}

#[test]
fn interactive_mesh_includes_in_flight_edits_only_once() {
    let mut s = stream();
    let corner = HOME.offset([-1, -1, -1]);
    settled(&mut s, corner);
    settled(&mut s, HOME);
    s.lighting.insert(corner, 1);
    s.bump_busy(corner, true);
    s.waiting_light.insert(HOME);
    assert!(!s.ready(HOME));
    assert_eq!(compare(&s, true), [corner, HOME]);
    s.waiting_light.insert(corner);
    assert_eq!(compare(&s, true), [corner, HOME]);
}

struct ReadSky(Sender<u8>);

impl ChunkMesher for ReadSky {
    fn mesh_detail(
        &self,
        world: &dyn BlockAccess,
        _: &dyn BlockRegistry,
        chunk: ChunkPos,
        _: MeshDetail,
    ) -> mw_world::ChunkMesh {
        let under_roof = chunk.origin().offset([9, 14, 8]);
        self.0.send(world.light(under_roof).sky).unwrap();
        mw_world::ChunkMesh::default()
    }
}

#[test]
fn a_timed_out_batch_spreads_sky_from_the_hole_while_light_is_in_flight() {
    let mut s = stream();
    settled(&mut s, HOME);
    for offset in [[8, 15, 8], [8, 14, 8], [9, 14, 8]] {
        s.world.set_block(HOME.origin().offset(offset), AIR);
    }
    assert_eq!(s.world.take_light_dirty(), [HOME]);
    s.lighting.insert(HOME, 1);
    s.bump_busy(HOME, true);
    let (tx, rx) = channel();
    s.mesher = Arc::new(ReadSky(tx));
    s.swap_together();
    let mut out = StreamUpdate::default();
    s.step_group(&mut out);
    assert_eq!(s.meshing, 0);
    // 只推进批次的等待轮数，光照始终不返回。
    for _ in 0..64 {
        s.step_group(&mut out);
        if s.meshing > 0 {
            break;
        }
    }
    assert_eq!(s.meshing, 1);
    assert!(s.waiting_light.is_empty());
    s.mesher = Arc::new(FaceCullMesher);
    // 洞口直射天光 15，向旁边屋顶下传播一格后是 14。世界本身仍保留旧光。
    assert_eq!(rx.recv().unwrap(), 14);
    assert_eq!(s.world.light(HOME.origin().offset([9, 14, 8])).sky, 0);
}

#[test]
fn a_held_interaction_does_not_keep_the_whole_scan_running() {
    let mut s = stream();
    settled(&mut s, HOME);
    s.swap_together();
    let other = HOME.offset([8, 0, 0]);
    s.interactive_dirty.extend([HOME, other]);
    s.wanting_mesh.extend([HOME, other]);
    assert!(s.groups.holds(&HOME));
    assert_eq!(s.queued_interactions(), 1);
    s.wanting_mesh.remove(&other);
    assert_eq!(s.queued_interactions(), 0);
    assert!(s.interactive_dirty.contains(&HOME));
    assert!(!s.interactive_dirty.contains(&other));
}
