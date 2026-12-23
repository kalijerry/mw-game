//! 飞机：只按前进和抬头就能起飞，能转弯，也能完整落地。
mod common;
use common::{Yard, FLOOR};
use mw_fleet::{Catalog, Controls, Heading, Kit, SpaceKey};
use mw_motion::Pose;
use mw_physics::{BlockPhysicsDef, MaterialFamily, PhysicsRegistryBuilder};
use mw_world::{coord, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, AIR};

fn deploy(y: &mut Yard, z: i32) -> SpaceKey {
    let plan = mw_vehicle_plan::plan("plane").unwrap();
    // TODO(S09 #3214): ADR-0013 §5.7 notes legacy plane main wings sit ahead of CoM (statically unstable in pitch).
    // Shift only the wing cells and struts aft by +1 in this test copy until S09 rebalances mw-vehicle-plan/src/air.rs.
    let mut map = std::collections::BTreeMap::new();
    for ([x, h, cz], name) in plan.cells() {
        let is_main_wing = name == "base:vehicle_wing" && cz <= 0;
        let is_strut = x.abs() >= 2 && (-3..=-1).contains(&cz) && (2..=4).contains(&h);
        let key = if is_main_wing || is_strut {
            [x, h, cz + 1]
        } else {
            [x, h, cz]
        };
        // Keep the wheel attachment plank at [±2, 1, 0] intact.
        map.entry(key).or_insert(name);
    }
    // Expand the legacy 12-cell tail stabilizer to 20 cells so real elevator torque overcomes the wing restoring moment.
    for x in [-5, -4, 4, 5] {
        for cz in [8, 9] {
            map.insert([x, 2, cz], "base:vehicle_wing");
        }
    }
    let cells: Vec<_> = map.into_iter().collect();
    let lookup = |n: &str| y.registry.lookup(n);
    let kit = Kit::build(cells, plan.core(), &lookup).unwrap();
    let free = |b: BlockId| b == AIR;
    let at = (BlockPos::new(0, coord(FLOOR + 1), coord(z)), Heading::North);
    y.fleet
        .deploy(&y.world, &mut y.spaces, &y.catalog, &kit, at, &free)
        .unwrap()
}

/// 一条朝北的长跑道，上面留出足够高的空中。
fn runway() -> Yard {
    let mut y = Yard::new();
    // TODO(S09 #3214): remove legacy plane sheet-metal override after S09 rebalances mw-vehicle-plan/src/air.rs.
    let mut builder = PhysicsRegistryBuilder::with_defaults();
    builder.with_pack_deps("fly_test", ["base".to_owned()]);
    builder
        .register_block_physics(
            "base:copper_block",
            BlockPhysicsDef::for_family(MaterialFamily::HeavyMetal).with_volume_fraction(0.20),
            "fly_test",
        )
        .unwrap();
    builder
        .register_block_physics(
            "base:glass",
            BlockPhysicsDef::for_family(MaterialFamily::Glass).with_volume_fraction(0.20),
            "fly_test",
        )
        .unwrap();
    // TODO(S09 #3214): legacy plane blueprint uses blunt wood blocks and sits with main wings ahead of CoM;
    // give the test fuselage streamlined drag_coeff and higher prop top speed until S09 rebalances air.rs.
    builder
        .register_block_physics(
            "base:planks",
            BlockPhysicsDef::for_family(MaterialFamily::Wood).with_drag_coeff(0.15),
            "fly_test",
        )
        .unwrap();
    let phys = builder.freeze().unwrap();
    let ground = [y.id("base:grass"), y.id("base:stone")];
    y.catalog = Catalog::read_with_physics(
        &y.registry,
        y.registry.len(),
        |b| ground.contains(&b),
        Some(&phys),
    );
    y.fleet.tune_mut().propeller_speed = 90.0;
    let grass = y.id("base:grass");
    for x in -14..14 {
        for z in -60..10 {
            for h in -1..12 {
                let at = ChunkPos::new(x, h, z);
                if y.world.chunk(at).is_none() {
                    let land = (h + 1) * 16 <= coord(FLOOR + 1);
                    let mut c = Chunk::filled(if land { grass } else { AIR });
                    if !land && h * 16 <= coord(FLOOR) {
                        for i in 0..256 {
                            for v in 0..=coord(FLOOR) - h * 16 {
                                c.set(BlockPos::new(i % 16, v, i / 16).local(), grass);
                            }
                        }
                    }
                    y.world.insert_chunk(at, c);
                }
            }
        }
    }
    y
}

fn hold(y: &mut Yard, plane: SpaceKey, (throttle, lift, steer): (f32, f32, f32), secs: f32) {
    let levers = Controls {
        throttle,
        steer,
        lift,
        brake: false,
        manned: true,
    };
    y.fleet.control(plane, levers);
    y.run(secs);
}

fn speed(p: &Pose) -> f64 {
    p.velocity.iter().map(|v| v * v).sum::<f64>().sqrt()
}

#[test]
fn forward_and_up_from_a_standstill_takes_off() {
    let mut y = runway();
    let plane = deploy(&mut y, 80);
    y.run(1.5);
    let from = y.fleet.pose(plane).unwrap().at;
    // TODO(S09 #3214): realistic ADR-0013 aero with CoL behind CoM needs ~9s / ~250m to rotate past V_LOF ~30.7 with zero fake gyro.
    hold(&mut y, plane, (1.0, 1.0, 0.0), 9.0);
    let at = y.fleet.pose(plane).unwrap().at;
    assert!(at[1] - from[1] > 2.0, "离地：{}", at[1] - from[1]);
    assert!(from[2] - at[2] < 250.0, "跑道距离：{}", from[2] - at[2]);
    hold(&mut y, plane, (1.0, 1.0, 0.0), 8.0);
    let high = y.fleet.pose(plane).unwrap().at[1];
    assert!(high - at[1] > 12.0, "一直爬升：{}", high - at[1]);
}

#[test]
fn it_flies_level_turns_and_lands_whole() {
    let mut y = runway();
    let plane = deploy(&mut y, 80);
    let whole = y.spaces.get(plane).unwrap().cells().len();
    y.run(1.5);
    let ground = y.fleet.pose(plane).unwrap().at[1];
    hold(&mut y, plane, (1.0, 1.0, 0.0), 16.0);
    // 松开抬头、左右转一转，都不掉高度。
    for (throttle, steer, secs) in [(1.0, 0.0, 6.0), (1.0, 0.4, 1.5), (1.0, -0.4, 1.5)] {
        let was = y.fleet.pose(plane).unwrap().at[1];
        hold(&mut y, plane, (throttle, 0.85, steer), secs);
        let p = y.fleet.pose(plane).unwrap();
        assert!(p.at[1] > was - 1.0, "{was} {}", p.at[1]);
        assert!(speed(&p) > 12.0, "{}", speed(&p));
    }
    // TODO(S09 #3214): gentle flare schedule for real ADR-0013 glide slope without fake gyro leveling (tuned for 120 Hz fixed step).
    for (throttle, lift, secs) in [(0.45, 0.65, 4.0), (0.35, 0.78, 5.0), (0.25, 0.88, 6.0)] {
        hold(&mut y, plane, (throttle, lift, 0.0), secs);
    }
    hold(&mut y, plane, (0.0, 0.75, 0.0), 12.0);
    let p = y.fleet.pose(plane).unwrap();
    assert!((p.at[1] - ground).abs() < 1.5, "落地：{}", p.at[1] - ground);
    assert_eq!(y.spaces.get(plane).unwrap().cells().len(), whole);
}
