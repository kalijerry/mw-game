//! 控制地形到达和光照结算的先后，检查漏唤醒、重复派工与无通知时的兜底。

use mw_stream::{ChunkStreamer, StreamConfig};
use mw_world::{
    BlockDef, BlockId, Chunk, ChunkPos, ChunkSource, FaceCullMesher, LocalPos, Registry,
};
use std::sync::Arc;

const HOME: ChunkPos = ChunkPos::new(0, 0, 0);

struct Pending(bool);

impl ChunkSource for Pending {
    fn generate(&self, _: ChunkPos) -> Chunk {
        unreachable!()
    }

    fn try_generate(&self, _: ChunkPos) -> Option<Chunk> {
        None
    }

    fn deferred(&self) -> bool {
        self.0
    }
}

fn stream(hosted: bool) -> ChunkStreamer {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let cfg = StreamConfig {
        threads: 1,
        radius_h: 2,
        radius_v: 2,
        ..StreamConfig::default()
    };
    ChunkStreamer::new(
        Arc::new(Pending(hosted)),
        Arc::new(reg),
        Arc::new(FaceCullMesher),
        cfg,
    )
}

#[test]
fn late_terrain_recheck_survives_turns_tickets_and_reloads() {
    let mut s = stream(false);
    s.set_light_wakeups(true);
    let p = HOME.offset([2, 0, 0]);
    let side = p.offset([1, 0, 0]);
    for n in p.neighbors26() {
        if n.x * n.x + n.z * n.z <= 4 {
            s.insert_remote(n, Chunk::default());
        }
    }
    // 令周围地形直接可用，中心实心块仅缺右侧地形。
    let _ = s.world_mut().take_light_dirty();
    s.set_tickets([side]);
    s.insert_remote(p, Chunk::filled(BlockId(1)));
    s.update(HOME.origin());
    assert_eq!(s.light_work().parked, 1);
    s.set_facing([-1., 0.]);
    s.set_view(3, 3);
    s.set_tickets([]);
    s.update(HOME.origin());
    assert_eq!(s.light_work().scanned, 1);
    s.set_watch(Some(side.origin()));
    s.set_view(2, 2);
    s.update(HOME.origin());
    assert_eq!(s.light_work().parked, 1);
    s.set_watch(None);
    s.update(HOME.origin());
    assert!(s.world().light_settled(p));
    assert_eq!(s.light_work().parked, 0);

    s.set_tickets([side]);
    s.insert_remote(p, Chunk::filled(BlockId(1)));
    s.update(HOME.origin());
    assert_eq!(s.light_work().parked, 1);
    s.revoke(p);
    assert_eq!(s.light_work().parked, 0);
    s.insert_remote(p, Chunk::filled(BlockId(1)));
    s.update(HOME.origin());
    let before = s.light_work().woken;
    s.insert_remote(side, Chunk::filled(BlockId(1)));
    s.update(HOME.origin());
    assert!(s.light_work().woken > before);
    assert!(s.world().light_settled(p));
}

#[test]
fn sky_rechecks_the_second_layer_after_plain_settlement_then_unload() {
    let mut s = stream(true);
    s.set_light_wakeups(true);
    let a = HOME.offset([-1, 1, -1]);
    let b = HOME.offset([1, 2, 1]);
    for p in [a, b] {
        s.insert_remote(p, Chunk::default());
    }
    let _ = s.world_mut().take_light_dirty();
    let mut mixed = Chunk::default();
    mixed.set(LocalPos::new(0, 0, 0), BlockId(1));
    s.insert_remote(HOME, mixed);
    s.update(HOME.origin());
    assert_eq!(s.light_work().parked, 1);
    s.world_mut().mark_light_dirty(a);
    s.update(HOME.origin());
    assert_eq!(s.light_work().woken, 1);
    assert!(s.world().light_settled(a));
    s.update(HOME.origin());
    assert_eq!(s.light_work().reblocked, 1);
    assert_eq!(s.stats().lighting, 0);
    s.revoke(b);
    s.update(HOME.origin());
    assert_eq!(s.light_work().parked, 0);
    assert_eq!(s.stats().lighting, 1);
}

#[test]
fn a_missing_notification_still_allows_progress() {
    let mut s = stream(true);
    s.set_light_wakeups(true);
    let up = HOME.offset([0, 1, 0]);
    s.insert_remote(up, Chunk::default());
    let _ = s.world_mut().take_light_dirty();
    s.insert_remote(HOME, Chunk::default());
    s.update(HOME.origin());
    assert_eq!(s.light_work().parked, 1);
    // 直接改世界，绕过装卸通知和脏集合。
    s.world_mut().remove_chunk(up);
    let _ = s.world_mut().take_light_dirty();
    for _ in 0..8 {
        s.update(HOME.origin());
    }
    assert_eq!(s.light_work().retries, 1);
    assert!(s.world().light_settled(HOME));
    assert_eq!(s.light_work().parked, 0);
}

/// 稳定缺块时，提示版仍会逐帧排序与复查。对照固定工作量，不按墙钟耗时断言。
#[test]
fn a_stalled_frontier_does_not_reenter_the_order_every_frame() {
    let run = |enabled| {
        let mut s = stream(false);
        if enabled {
            s.set_light_wakeups(true);
        }
        for x in -1..=1 {
            for z in -1..=1 {
                s.insert_remote(ChunkPos::new(x, 0, z), Chunk::default());
            }
        }
        for _ in 0..32 {
            s.update(HOME.origin());
        }
        let work = s.light_work();
        (work.ranked, work.scanned)
    };
    let old = run(false);
    let new = run(true);
    assert_eq!(old, (9 * 32, 9 * 32));
    assert!(new.0 <= 9 * 5 && new.1 <= 9 * 5, "{new:?}");
}

#[test]
fn disabling_wakeups_returns_blocked_work_to_the_default_queue() {
    let mut s = stream(true);
    let up = HOME.offset([0, 1, 0]);
    s.insert_remote(up, Chunk::default());
    let _ = s.world_mut().take_light_dirty();
    s.insert_remote(HOME, Chunk::default());
    s.update(HOME.origin());
    assert_eq!(s.light_work().parked, 0);
    s.set_light_wakeups(true);
    s.update(HOME.origin());
    assert_eq!(s.light_work().parked, 1);
    s.set_light_wakeups(false);
    assert_eq!(s.light_work().parked, 0);
    s.revoke(up);
    s.update(HOME.origin());
    assert!(s.world().light_settled(HOME));
}
