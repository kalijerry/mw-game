//! 光照阻塞提示只改变检查次序。每次重试都按当前世界和视距决定。

use super::*;
use mw_world::{BlockDef, BlockId, FaceCullMesher, LocalPos, Registry};

struct Source(bool);

impl ChunkSource for Source {
    fn generate(&self, _: ChunkPos) -> Chunk {
        Chunk::default()
    }

    fn deferred(&self) -> bool {
        self.0
    }
}

fn stream(deferred: bool) -> (ChunkStreamer, BlockId) {
    let mut reg = Registry::new();
    let stone = reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let cfg = StreamConfig {
        threads: 1,
        radius_h: 2,
        radius_v: 1,
        max_snapshots: 1,
        ..StreamConfig::default()
    };
    let s = ChunkStreamer::new(
        Arc::new(Source(deferred)),
        Arc::new(reg),
        Arc::new(FaceCullMesher),
        cfg,
    );
    (s, stone)
}

#[test]
fn collision_loses_the_hint_without_borrowing_another_positions_blocker() {
    let mut hints = LightHints::default();
    let a = ChunkPos::new(-5_000_000_001, -9, 5_000_000_002);
    let b = a.offset([0, 0, SLOTS as i32]);
    assert_eq!(LightHints::slot(a), LightHints::slot(b));
    let n = a.offset([-1, 2, 1]);
    hints.remember(a, Check::Sky, n);
    assert_eq!(hints.get(a, Check::Sky), Some(n));
    assert_eq!(hints.get(a, Check::Neighbour), None);
    assert_eq!(hints.get(b, Check::Sky), None);
    hints.remember(b, Check::Sky, b.offset([1, 1, 1]));
    assert_eq!(hints.get(a, Check::Sky), None);
}

#[test]
fn arrival_rechecks_other_neighbours_and_remote_chunks_do_not_wait() {
    let (mut s, _) = stream(false);
    let p = s.center;
    let a = p.offset([-1, -1, -1]);
    let b = p.offset([1, 1, 1]);
    for n in p.neighbors26() {
        if n != a && n != b {
            s.world.insert_chunk(n, Chunk::default());
        }
    }
    for n in [a, b] {
        assert!(s.missing_light_neighbour(p));
        assert_eq!(s.light_hints.get(p, Check::Neighbour), Some(n));
        assert!(s.missing_light_neighbour(p));
        s.world.insert_chunk(n, Chunk::default());
    }
    assert!(!s.missing_light_neighbour(p));
    s.world.remove_chunk(a).unwrap();
    assert!(s.missing_light_neighbour(p));
    s.source = Arc::new(Source(true));
    assert!(!s.missing_light_neighbour(p));
}

#[test]
fn missing_neighbour_is_rechecked_against_the_current_load_range() {
    let (mut s, _) = stream(false);
    let p = ChunkPos::new(2, 0, 0);
    let edge = p.offset([1, 0, 0]);
    for n in p.neighbors26().into_iter().filter(|&n| n != edge) {
        s.world.insert_chunk(n, Chunk::default());
    }
    s.set_view(3, 3);
    assert!(s.missing_light_neighbour(p));
    s.set_view(2, 2);
    assert!(!s.missing_light_neighbour(p));
    s.set_watch(Some(edge.origin()));
    assert!(s.missing_light_neighbour(p));
    s.set_watch(None);
    assert!(!s.missing_light_neighbour(p));
    s.set_tickets([edge]);
    assert!(s.missing_light_neighbour(p));
    s.set_tickets([]);
    assert!(!s.missing_light_neighbour(p));
}

#[test]
fn sky_rechecks_both_layers_after_settlement_and_unload() {
    let (mut s, _) = stream(true);
    let p = s.center;
    let a = p.offset([-1, 1, -1]);
    let b = p.offset([1, 2, 1]);
    for n in [p, a, b] {
        s.world.insert_chunk(n, Chunk::default());
    }
    assert!(s.waits_for_sky(p));
    assert_eq!(s.light_hints.get(p, Check::Sky), Some(a));
    assert!(s.waits_for_sky(p));
    assert_eq!(
        s.world.settle_plain_light(a, &*s.registry),
        PlainLight::Settled
    );
    assert!(s.waits_for_sky(p));
    assert_eq!(s.light_hints.get(p, Check::Sky), Some(b));
    s.world.remove_chunk(b).unwrap();
    assert!(!s.waits_for_sky(p));
}

#[test]
fn sky_hint_preserves_conflicts_plain_settlement_and_edit_priority() {
    let (mut s, stone) = stream(true);
    let edit = ChunkPos::new(5, 0, 0);
    let above = edit.offset([1, 2, 1]);
    let mut mixed = Chunk::default();
    mixed.set(LocalPos::new(0, 0, 0), stone);
    s.world.insert_chunk(edit, mixed.clone());
    s.world.insert_chunk(above, Chunk::default());
    let _ = s.world.take_light_dirty();
    s.waiting_light.insert(edit);
    s.request_light();
    assert_eq!(s.light_hints.get(edit, Check::Sky), Some(above));

    // 替换后可直接结算。写区有冲突时仍须等，解除后不受旧的天光提示阻挡。
    s.world.insert_chunk(edit, Chunk::default());
    s.lighting.insert(above, 1);
    s.request_light();
    assert!(s.waiting_light.contains(&edit));
    assert!(!s.world.light_settled(edit));
    s.lighting.remove(&above);
    s.request_light();
    assert!(s.world.light_settled(edit));
    assert!(!s.waiting_light.contains(&edit));

    // 编辑沿用已结算的基线，不等上方，要最先派出去。
    s.world.set_block(edit.origin(), stone).unwrap();
    s.world.insert_chunk(s.center, mixed);
    s.request_light();
    let first = s.lighting.iter().min_by_key(|(_, &serial)| serial);
    assert_eq!(first.map(|(&pos, _)| pos), Some(edit));
}
