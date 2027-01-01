//! 跨模块接线集成测试：`book`、`stage`、`board`、`roll` 与空间存储/方块注册/物理材质协作。
use mw_coord::Coord;
use mw_motion::Pose;
use mw_passengers::{
    deck_view, steps_between, Deck, Moved, Passengers, Place, Stage, Walker, REST_MS,
};
use mw_physics::PhysicsRegistry;
use mw_player::{CellVec, Medium, VoxelView};
use mw_space::Grid;
use mw_space_store::{SpaceKey, Spaces};
use mw_transport::{BOAT_KIND, CART_KIND, MOUNT_KIND};
use mw_world::{BlockDef, BlockPos, BlockRegistry, Registry};

const DT: f64 = mw_physics::FIXED_DT;
type Aboard = (u64, Option<(SpaceKey, [f64; 3], i32)>);

struct Void;

impl VoxelView for Void {
    fn medium(&self, _: CellVec) -> Medium {
        Medium::Air
    }
}

fn block_registry() -> Registry {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    reg
}

fn add_flat_space(spaces: &mut Spaces, reg: &Registry, hx: Coord, hz: Coord) -> SpaceKey {
    let stone = reg.lookup("base:stone").unwrap();
    let key = spaces.create(None);
    let sp = spaces.get_mut(key).unwrap();
    for x in -hx..=hx {
        for z in -hz..=hz {
            sp.set(BlockPos::new(x, -1, z), stone);
        }
    }
    key
}

fn stage<'a>(
    decks: &'a [Deck<'a>],
    materials: &'a PhysicsRegistry,
    gravity: [f64; 3],
    now_ms: u64,
    steps: u32,
) -> Stage<'a> {
    Stage {
        decks,
        world: &Void,
        materials,
        gravity,
        now_ms,
        steps,
    }
}

fn base_gravity() -> [f64; 3] {
    [0.0, -mw_physics::DEFAULT_BASE_GRAVITY, 0.0]
}

fn advance_pose(pose: &mut Pose, steps: u32) {
    let dt = DT * f64::from(steps);
    for (at, v) in pose.at.iter_mut().zip(&pose.velocity) {
        *at += v * dt;
    }
}

fn make_walker(id: u64, kind: &str, at: [f64; 3], velocity: [f64; 3], speed: i64) -> Walker {
    let place = Place {
        at,
        velocity,
        yaw_mdeg: 0,
    };
    let mut w = Walker::of(id, kind, [350, 1_200], 0, place).expect("非工程单位应入册");
    w.speed_mm_s = speed;
    w
}

#[test]
fn walker_of_filters_crew_and_freezes_vehicles_and_hostiles() {
    assert_eq!(REST_MS, 500);
    let here = Place::from_mm([0, 1_000, 0], [0, 0, 0], 0);
    assert!(Walker::of(1, "base:crew_pilot", [300, 1_800], 2_000, here).is_none());
    for frozen in [
        BOAT_KIND,
        CART_KIND,
        MOUNT_KIND,
        "base:mob_slime",
        "base:fauna_work_hound",
    ] {
        let w = Walker::of(2, frozen, [400, 1_100], 1_500, here).expect("应允许入册");
        assert_eq!(w.speed_mm_s, 0, "{frozen} 不应自行游荡");
        assert!((w.build.radius - 0.4).abs() < 1e-6);
        assert!((w.build.height - 1.1).abs() < 1e-6);
    }
    let w = Walker::of(3, "base:wanderer", [350, 1_200], 1_400, here).expect("应允许");
    assert_eq!(w.speed_mm_s, 1_400);
}

#[test]
fn place_mm_roundtrip_handles_far_64bit_coords() {
    let far_pos: [Coord; 3] = [5_000_000_000_000, 1_050, -3_000_000_000_000];
    let vel = [1_250, -500, 0];
    let place = Place::from_mm(far_pos, vel, 90_000);
    assert_eq!(place.yaw_mdeg, 90_000);
    assert_eq!(place.mm(), (far_pos, vel));
}

#[test]
fn steps_between_handles_zero_normal_and_catch_up_cap() {
    assert_eq!(steps_between(100, 100), 0);
    assert_eq!(steps_between(200, 100), 0);
    assert_eq!(steps_between(0, 9), 1);
    assert_eq!(steps_between(0, 17), 2);
    assert_eq!(steps_between(0, 50), 6);
    assert_eq!(steps_between(0, 10_000), 6);
}

#[test]
fn deck_craft_covers_and_deck_view_boards_from_space_store() {
    let reg = block_registry();
    let mut spaces = Spaces::new();
    let key = add_flat_space(&mut spaces, &reg, 2, 2);
    let materials = PhysicsRegistry::with_defaults();
    let view = deck_view(spaces.get(key).unwrap(), &reg, Grid::Straight, &materials);
    let g = base_gravity();
    let mut pose = Pose {
        velocity: [4.0, 0.0, 0.0],
        ..Pose::REST
    };
    let bounds = ([-2, -1, -2], [2, 0, 2]);
    let probe = Deck::craft(key, &view, pose, bounds, g);
    assert!(probe.covers([0.0, 0.5, 0.0]) && probe.covers([0.0, 4.0, 0.0]));
    assert!(!probe.covers([0.0, 4.1, 0.0]) && !probe.covers([0.0, -2.1, 0.0]));
    assert!(!probe.covers([4.1, 0.5, 0.0]));

    let mut crew = Passengers::new(11);
    let mut who = make_walker(7, "base:wanderer", [0.5, 0.01, 0.5], pose.velocity, 0);
    for tick in 1..=30u64 {
        advance_pose(&mut pose, 1);
        let deck = [Deck::craft(key, &view, pose, bounds, g)];
        let moved = crew.step(&stage(&deck, &materials, g, tick * 25 / 3, 1), &[who]);
        assert_eq!(moved.len(), 1);
        assert!(!moved[0].released);
        who.place = moved[0].place;
    }
    assert!(crew.holds(7) && crew.load(7).is_some_and(|n| n > 0.0));
    let (space, local, _) = crew.aboard(7).expect("应在实心方块甲板上");
    assert_eq!(space, key);
    assert!((local[0] - 0.5).abs() < 0.05 && (local[2] - 0.5).abs() < 0.05);
    assert!(who.place.at[0] > 0.8, "应随甲板前进：{:?}", who.place.at);
}

#[test]
fn rejection_paths_zero_steps_upward_leap_and_unknown_ids() {
    let (reg, mut spaces) = (block_registry(), Spaces::new());
    let key = add_flat_space(&mut spaces, &reg, 2, 2);
    let (mat, g) = (PhysicsRegistry::with_defaults(), base_gravity());
    let view = deck_view(spaces.get(key).unwrap(), &reg, Grid::Straight, &mat);
    let b = ([-2, -1, -2], [2, 0, 2]);
    let decks = [Deck::craft(key, &view, Pose::REST, b, g)];
    let mut crew = Passengers::new(3);
    assert!(crew.is_empty() && !crew.holds(99));
    assert!(crew.aboard(99).is_none() && crew.load(99).is_none());
    assert!(!crew.set_steer(99, Some(([1.0, 0.0], 0))));
    assert!(!crew.set_aboard_pose(99, key, [0.0; 3], 0));
    let hopper = make_walker(1, "base:wanderer", [0.5, 0.2, 0.5], [0.0, 0.5, 0.0], 0);
    let grounded = make_walker(2, "base:wanderer", [0.5, 0.01, 0.5], [0.0; 3], 0);
    assert!(crew.step(&stage(&[], &mat, g, 10, 1), &[hopper]).is_empty());
    let zero = stage(&decks, &mat, g, 10, 0);
    assert!(crew.step(&zero, &[grounded]).is_empty() && crew.is_empty());
    let live = stage(&decks, &mat, g, 10, 1);
    assert!(crew.step(&live, &[hopper]).is_empty() && !crew.holds(1));
    assert_eq!(crew.step(&live, &[grounded]).len(), 1);
    assert!(crew.holds(2) && crew.step(&live, &[]).is_empty() && !crew.holds(2));
}

#[test]
fn host_teleport_drops_rider_while_small_kick_transfers_to_deck() {
    let (reg, mut spaces) = (block_registry(), Spaces::new());
    let key = add_flat_space(&mut spaces, &reg, 4, 4);
    let (mat, g) = (PhysicsRegistry::with_defaults(), base_gravity());
    let view = deck_view(spaces.get(key).unwrap(), &reg, Grid::Straight, &mat);
    let b = ([-4, -1, -4], [4, 0, 4]);
    let decks = [Deck::craft(key, &view, Pose::REST, b, g)];
    let s = stage(&decks, &mat, g, 10, 1);
    let mut crew = Passengers::new(5);
    let mut who = make_walker(10, "base:wanderer", [0.5, 0.01, 0.5], [0.0; 3], 0);
    who.place = crew.step(&s, &[who])[0].place;
    assert!(crew.holds(10));
    who.place.velocity[0] += 2.0;
    let kicked = crew.step(&s, &[who]);
    assert_eq!(kicked.len(), 1);
    assert!(crew.holds(10) && kicked[0].place.velocity[0] > 1.5);
    who.place.at[0] += 12.0;
    assert!(crew.step(&s, &[who]).is_empty());
    assert!(!crew.holds(10) && crew.aboard(10).is_none());
}

#[test]
fn multi_deck_transfer_moves_rider_between_spaces_without_release() {
    let reg = block_registry();
    let mut spaces = Spaces::new();
    let key_a = add_flat_space(&mut spaces, &reg, 2, 2);
    let key_b = add_flat_space(&mut spaces, &reg, 4, 2);
    let materials = PhysicsRegistry::with_defaults();
    let view_a = deck_view(spaces.get(key_a).unwrap(), &reg, Grid::Straight, &materials);
    let view_b = deck_view(spaces.get(key_b).unwrap(), &reg, Grid::Straight, &materials);
    let g = base_gravity();
    let pose_b = Pose {
        at: [5.0, -1.0, 0.0],
        ..Pose::REST
    };
    let mut crew = Passengers::new(13);
    let mut who = make_walker(21, MOUNT_KIND, [1.5, 0.01, 0.0], [0.0; 3], 0);
    let mut switched = false;
    for tick in 1..=240u64 {
        let ba = ([-2, -1, -2], [2, 0, 2]);
        let bb = ([-4, -1, -2], [4, 0, 2]);
        let decks = [
            Deck::craft(key_a, &view_a, Pose::REST, ba, g),
            Deck::craft(key_b, &view_b, pose_b, bb, g),
        ];
        let moved = crew.step(&stage(&decks, &materials, g, tick * 25 / 3, 1), &[who]);
        assert_eq!(moved.len(), 1);
        assert!(!moved[0].released, "换乘期间不应交还主世界");
        who.place = moved[0].place;
        if tick == 1 {
            assert_eq!(crew.aboard(21).unwrap().0, key_a);
            assert!(crew.set_steer(21, Some(([4.0, 0.0], 90_000))));
        }
        if crew.aboard(21).is_some_and(|(k, _, _)| k == key_b) {
            switched = true;
            break;
        }
    }
    assert!(switched, "应从甲板 A 直接换乘至 B：{:?}", crew.aboard(21));
    assert!(crew.holds(21));
}

#[test]
fn deterministic_replay_preserves_order_and_state() {
    let reg = block_registry();
    let mut spaces = Spaces::new();
    let key = add_flat_space(&mut spaces, &reg, 6, 6);
    let materials = PhysicsRegistry::with_defaults();
    let view = deck_view(spaces.get(key).unwrap(), &reg, Grid::Straight, &materials);
    let g = base_gravity();
    let bounds = ([-6, -1, -6], [6, 0, 6]);
    let run = || -> (Vec<Moved>, Vec<Aboard>) {
        let mut crew = Passengers::new(99);
        let mut pose = Pose {
            velocity: [3.0, 0.0, -1.0],
            ..Pose::REST
        };
        let mut walkers = [
            make_walker(1, BOAT_KIND, [-1.5, 0.01, -0.5], pose.velocity, 0),
            make_walker(2, "base:wanderer", [0.5, 0.01, 0.5], pose.velocity, 1_200),
            make_walker(3, "base:wanderer", [1.5, 0.3, 1.5], [0.0, 0.5, 0.0], 0),
        ];
        let mut last = Vec::new();
        for tick in 1..=60u64 {
            advance_pose(&mut pose, 1);
            let decks = [Deck::craft(key, &view, pose, bounds, g)];
            last = crew.step(&stage(&decks, &materials, g, tick * 25 / 3, 1), &walkers);
            for m in &last {
                if let Some(w) = walkers.iter_mut().find(|w| w.id == m.id) {
                    w.place = m.place;
                }
            }
        }
        let aboard = [1, 2, 3].into_iter().map(|id| (id, crew.aboard(id)));
        (last, aboard.collect())
    };
    let (moved_a, aboard_a) = run();
    let (moved_b, aboard_b) = run();
    assert_eq!(moved_a, moved_b);
    assert_eq!(aboard_a, aboard_b);
    let ids: Vec<u64> = moved_a.iter().map(|m| m.id).collect();
    assert_eq!(ids, vec![1, 2]);
    assert!(aboard_a[0].1.is_some() && aboard_a[1].1.is_some() && aboard_a[2].1.is_none());
}
