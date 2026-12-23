//! 联机甲板上骑乘载具与下车的单元测试。
use super::*;
use crate::authority::wildlife::WildlifeLimits;
use mw_motion::Pose;
use mw_player::{CellVec, Medium, VoxelView};
use mw_runtime::MemoryStore;
use mw_transport::{BOAT_KIND, BOAT_SEAT_UP};
use std::collections::BTreeSet;

struct Flat;

impl VoxelView for Flat {
    fn medium(&self, c: CellVec) -> Medium {
        if mw_coord::delta(c.y, 0) == 0
            && (-6..=6).contains(&mw_coord::delta(c.x, 0))
            && (-6..=6).contains(&mw_coord::delta(c.z, 0))
        {
            Medium::Solid
        } else {
            Medium::Air
        }
    }
}

struct Void;

impl VoxelView for Void {
    fn medium(&self, _: CellVec) -> Medium {
        Medium::Air
    }
}

#[test]
fn a_ridden_boat_stays_on_deck_moves_with_rider_and_dismounts() {
    let mut w = Wildlife::open(
        &mut MemoryStore::default(),
        1,
        0,
        &BTreeSet::new(),
        WildlifeLimits::default(),
    )
    .unwrap();
    let boat = w.spawn_vehicle(BOAT_KIND, [500, 1_010, 500], 0).unwrap();
    let physics = mw_physics::PhysicsRegistry::with_defaults();
    let deck = Deck::craft(
        SpaceKey(7),
        &Flat,
        Pose::REST,
        ([-6, 0, -6], [6, 0, 6]),
        [0.0, -mw_physics::DEFAULT_BASE_GRAVITY, 0.0],
    );
    let stage = Stage {
        decks: &[deck],
        world: &Void,
        materials: &physics,
        gravity: [0.0, -mw_physics::DEFAULT_BASE_GRAVITY, 0.0],
        now_ms: 100,
        steps: 1,
    };
    let railed = |_: BlockPos| false;
    w.set_rider(1, Some(boat));
    let walkers = w.walkers(&[deck], &railed, None);
    w.carry(&stage, &walkers);
    assert!(w.carried(boat));

    let seat_y = 1.01 + f64::from(BOAT_SEAT_UP);
    w.follow_deck_rider(1, SpaceKey(7), [1.5, seat_y, 0.5], true);
    let (sp, at, _) = w.carried_aboard(boat).unwrap();
    assert_eq!(sp, SpaceKey(7));
    assert!((at[0] - 1.5).abs() < 1e-6);

    w.leave_vehicle(1);
    // 还没挪开座位时不解除乘坐关系。
    w.follow_deck_rider(1, SpaceKey(7), [1.5, seat_y, 0.5], true);
    assert!(w.rides(1));
    // 挪开后解除乘坐关系，船留在甲板上。
    w.follow_deck_rider(1, SpaceKey(7), [3.0, seat_y, 0.5], true);
    assert!(!w.rides(1));
    assert!(w.carried(boat));
}
