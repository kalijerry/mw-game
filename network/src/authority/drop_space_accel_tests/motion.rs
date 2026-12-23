//! 经真实 `ServerSpaceDrops` 推进舱内掉落物：大环、变速环、行驶中的载具、与主世界互不相干。
use crate::authority::block_table::BlockTable;
use crate::authority::decks::Decks;
use crate::authority::drop_space::ServerSpaceDrops;
use mw_fleet::{Controls, UniformGravity};
use mw_mod_drops::{DropLocation, DropView, DropsSnapshot, HostDrops, DROPS_ID};
use mw_motion::{Drive, Quat, Seat};
use mw_runtime::{ModuleSet, RawCmd, World, WorldConfig};
use mw_space_walk::Ring;
use mw_world::NameTable;
use std::sync::Arc;

const DIM: &str = "base:overworld";

fn table() -> (Vec<String>, Arc<BlockTable>) {
    let names: Vec<String> = [
        "base:air",
        "base:stone",
        "base:planks",
        "base:vehicle_wheel",
        "base:vehicle_engine",
        "base:vehicle_core",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    let shared = NameTable::from_names(names.clone());
    let items = mw_sandbox::builtin().unwrap().0;
    let table = Arc::new(BlockTable::build(shared.names(), &items).unwrap());
    (names, table)
}

fn ring(at: [f64; 3], drive: Drive) -> Ring {
    let turn = Quat::IDENTITY;
    Ring {
        seat: Seat { at, turn },
        drive,
    }
}

fn world_with(resolver: &ServerSpaceDrops, tick_ms: u32) -> World {
    let mut modules = ModuleSet::new();
    modules.add(HostDrops::new(true, None).with_space_resolver(Arc::new(resolver.clone())));
    modules
        .build(WorldConfig {
            tick_ms,
            threads: 1,
            ..Default::default()
        })
        .unwrap()
}

fn submit(world: &mut World, op: u64, line: String) {
    world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op,
            expected_revision: world.revision(DROPS_ID).unwrap(),
            payload: line.into_bytes(),
        })
        .unwrap();
}

/// 在 `key` 空间的 `pos`（毫米）放一件零初速、三十秒冷却的掉落物。
fn drop_in(world: &mut World, op: u64, key: u32, pos: [i32; 3]) -> DropLocation {
    let [x, y, z] = pos;
    let line = format!("spawn_in {x} {y} {z} 0 0 0 0 1 30000 {DIM} 1 {key} space:{key}");
    submit(world, op, line);
    DropLocation::in_space(DIM, key)
}

fn only(world: &World, loc: &DropLocation) -> DropView {
    let snap = world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
    let mut found = snap.drops.iter().filter(|d| snap.location_of(d.id) == *loc);
    let first = *found.next().expect("掉落物仍在原空间");
    assert!(found.next().is_none());
    first
}

#[test]
fn ring_drop_moves_in_its_frame_while_the_overworld_one_falls_apart() {
    let (_, table) = table();
    let mut decks = Decks::default();
    let key = decks.add_ring(ring([0.0; 3], Drive::steady(0, 0.0, 1.0 / 120.0)), &[]);
    let resolver = ServerSpaceDrops::default();
    let mut world = world_with(&resolver, 50);
    let loc = drop_in(&mut world, 1, key, [500, 8000, 500]);
    submit(&mut world, 2, "spawn 500 40000 500 0 0 0 0 1 30000".into());
    for _ in 0..10 {
        let now = world.now_ms();
        resolver.sync(DIM, &decks, &table, now, [loc.clone()]);
        world.advance(50).unwrap();
    }
    let aboard = only(&world, &loc);
    let outside = only(&world, &DropLocation::overworld());
    assert!((aboard.pos[1] - 8.0).abs() > 0.1, "{aboard:?}");
    assert!(aboard.age > 0.45 && aboard.delay < 29.6, "{aboard:?}");
    assert!(outside.pos[1] < 40.0 - 0.5, "{outside:?}");
}

#[test]
fn a_spinning_up_ring_moves_its_drop_differently_from_a_resting_one() {
    let (_, table) = table();
    let mut decks = Decks::default();
    let rest = decks.add_ring(ring([0.0, 400.0, 0.0], Drive::steady(0, 0.0, 0.0)), &[]);
    let ramp = Drive::steady(0, 0.0, 0.0).retarget(0, 0.1, 2000);
    let ramp = decks.add_ring(ring([500.0, 400.0, 500.0], ramp), &[]);
    let resolver = ServerSpaceDrops::default();
    let mut world = world_with(&resolver, 50);
    let rest = drop_in(&mut world, 1, rest, [500, 8000, 500]);
    let ramp = drop_in(&mut world, 2, ramp, [500, 8000, 500]);
    for _ in 0..20 {
        let now = world.now_ms();
        resolver.sync(DIM, &decks, &table, now, [rest.clone(), ramp.clone()]);
        world.advance(50).unwrap();
    }
    let (rest, ramp) = (only(&world, &rest), only(&world, &ramp));
    let diff = (ramp.pos[0] - rest.pos[0]).abs() + (ramp.pos[1] - rest.pos[1]).abs();
    assert!(diff > 1e-2, "rest={rest:?}, ramp={ramp:?}");
    assert!((ramp.vel[0] - rest.vel[0]).abs() > 1e-2);
}

#[test]
fn ring_drop_state_does_not_depend_on_how_time_is_sliced() {
    let (_, table) = table();
    let run = |tick_ms: u32| {
        let mut decks = Decks::default();
        let key = decks.add_ring(ring([0.0, 400.0, 0.0], Drive::steady(0, 0.0, 0.05)), &[]);
        let resolver = ServerSpaceDrops::default();
        let mut world = world_with(&resolver, tick_ms);
        let loc = drop_in(&mut world, 1, key, [500, 8000, 500]);
        resolver.sync(DIM, &decks, &table, 0, [loc.clone()]);
        for _ in 0..500 / tick_ms {
            world.advance(tick_ms.into()).unwrap();
        }
        let d = only(&world, &loc);
        (d.pos, d.vel, d.age)
    };
    let base = run(50);
    assert!(base.2 > 0.49, "{base:?}");
    assert_eq!(run(20), base);
    assert_eq!(run(100), base);
}

#[test]
fn drop_on_a_driving_car_steps_under_the_real_frame_sample() {
    let (names, table) = table();
    let mut decks = Decks::default();
    let pull = -f64::from(mw_physics::DEFAULT_BASE_GRAVITY);
    let gravity = UniformGravity::with_accel([0.0, pull, 0.0]).unwrap();
    let (key, ground) = decks.launch_car_for_test(&names, gravity);
    decks.control_craft_for_test(
        key,
        Controls {
            throttle: 1.0,
            brake: false,
            manned: true,
            ..Controls::default()
        },
    );
    let resolver = ServerSpaceDrops::default();
    let mut world = world_with(&resolver, 50);
    let loc = drop_in(&mut world, 1, key, [500, 1600, 500]);
    let mut ms = 10_000u64;
    for _ in 0..24 {
        for _ in 0..2 {
            ms += 25;
            decks.step_yard_for_test(&ground, ms);
        }
        resolver.sync(DIM, &decks, &table, ms, [loc.clone()]);
        world.advance(50).unwrap();
    }
    let v = decks.at(key, ms).unwrap().placed.pose.velocity;
    let speed = v[0].hypot(v[2]);
    assert!(speed > 2.0, "车应开起来：{v:?}");
    let dropped = only(&world, &loc);
    assert!(dropped.pos[1] < 2.0, "{dropped:?}");
    assert!(dropped.age > 0.9, "{dropped:?}");
}
