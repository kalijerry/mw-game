//! 飞机：只按前进和抬头就能起飞，能转弯，也能完整落地。
mod common;
use common::{Yard, FLOOR};
use mw_fleet::{Controls, Heading, Kit, SpaceKey};
use mw_motion::Pose;
use mw_world::{coord, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, AIR};

fn deploy(y: &mut Yard, z: i32) -> SpaceKey {
    let plan = mw_vehicle_plan::plan("plane").unwrap();
    let cells: Vec<_> = plan.cells().collect();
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
    let st0 = y.fleet.status(plane).unwrap();
    eprintln!(
        "plane start: mass={:.2} com={:?} col={:?} static_margin={:+.3} takeoff={:?}",
        st0.mass, st0.center, st0.centers.col.pos, st0.telemetry.static_margin, st0.takeoff
    );
    assert!(
        st0.telemetry.static_margin > 0.0,
        "plane static margin must be positive: {}",
        st0.telemetry.static_margin
    );
    hold(&mut y, plane, (1.0, 1.0, 0.0), 10.0);
    let at = y.fleet.pose(plane).unwrap().at;
    assert!(at[1] - from[1] > 2.0, "离地：{}", at[1] - from[1]);
    assert!(from[2] - at[2] < 280.0, "跑道距离：{}", from[2] - at[2]);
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
        hold(&mut y, plane, (throttle, 0.90, steer), secs);
        let p = y.fleet.pose(plane).unwrap();
        assert!(p.at[1] > was - 1.0, "{was} {}", p.at[1]);
        assert!(speed(&p) > 12.0, "{}", speed(&p));
    }
    for (throttle, lift, secs) in [(0.45, 0.65, 4.0), (0.35, 0.78, 5.0), (0.25, 0.88, 6.0)] {
        hold(&mut y, plane, (throttle, lift, 0.0), secs);
    }
    hold(&mut y, plane, (0.0, 0.75, 0.0), 12.0);
    let p = y.fleet.pose(plane).unwrap();
    assert!((p.at[1] - ground).abs() < 1.5, "落地：{}", p.at[1] - ground);
    assert_eq!(y.spaces.get(plane).unwrap().cells().len(), whole);
}

/// 没人按键的飞机机头翘着停在平地上，自己不会倒退。
#[test]
fn an_idle_plane_stays_where_it_is() {
    for manned in [true, false] {
        let mut y = runway();
        let plane = deploy(&mut y, -5);
        let idle = Controls {
            throttle: 0.0,
            steer: 0.0,
            lift: 0.0,
            brake: false,
            manned,
        };
        y.fleet.control(plane, idle);
        let from = y.fleet.pose(plane).unwrap().at;
        y.run(20.0);
        let p = y.fleet.pose(plane).unwrap();
        let off = (p.at[0] - from[0]).hypot(p.at[2] - from[2]);
        assert!(off < 1.0, "滑开了 {off}");
        assert!(speed(&p) < 0.05, "还在动：{}", speed(&p));
    }
}
