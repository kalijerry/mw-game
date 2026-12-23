//! 六大默认载具蓝图在生产默认 `PhysicsRegistry` 下的端到端物理配平回归测试。
mod common;

use common::{Yard, FLOOR};
use mw_fleet::{Catalog, Controls, Heading, Kit, SpaceKey, TelemetryView, Tune};
use mw_motion::{Pose, Quat};
use mw_physics::PhysicsRegistryBuilder;
use mw_vehicle::{Cell3, Grid, Ground, World as VehicleWorld};
use mw_world::{coord, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, AIR};

struct Sea(f32);

impl Ground for Sea {
    fn solid(&self, _: Cell3) -> bool {
        false
    }
    fn toughness(&self, _: Cell3) -> f32 {
        0.0
    }
    fn water(&self, _: Cell3, _: i32) -> Option<f32> {
        Some(self.0)
    }
    fn empty(&self, _: Cell3, _: Cell3) -> bool {
        true
    }
}

fn default_catalog(y: &Yard) -> Catalog {
    let phys = PhysicsRegistryBuilder::with_defaults().freeze().unwrap();
    let ground = [y.id("base:grass"), y.id("base:stone")];
    Catalog::read_with_physics(
        &y.registry,
        y.registry.len(),
        |b| ground.contains(&b),
        Some(&phys),
    )
}

fn deploy_plan(y: &mut Yard, id: &str, at: BlockPos) -> SpaceKey {
    let plan = mw_vehicle_plan::plan(id).unwrap();
    let cells: Vec<_> = plan.cells().collect();
    let kit = Kit::build(cells, plan.core(), &|n| y.registry.lookup(n)).unwrap();
    let free = |b: BlockId| b == AIR;
    y.fleet
        .deploy(
            &y.world,
            &mut y.spaces,
            &y.catalog,
            &kit,
            (at, Heading::North),
            &free,
        )
        .unwrap()
}

fn vehicle_grid(y: &Yard, cat: &Catalog, id: &str) -> Grid {
    let plan = mw_vehicle_plan::plan(id).unwrap();
    let mut grid = Grid::new();
    for (cell, name) in plan.cells() {
        grid.set(cell, cat.cell(y.registry.lookup(name).unwrap()).unwrap());
    }
    grid
}

fn speed(p: &Pose) -> f64 {
    p.velocity.iter().map(|v| v * v).sum::<f64>().sqrt()
}

fn up_y(t: Quat) -> f64 {
    1.0 - 2.0 * (t.0[0] * t.0[0] + t.0[2] * t.0[2])
}

fn roll_deg(t: Quat) -> f64 {
    let [x, y, z, w] = t.0;
    (2.0 * (w * z + x * y))
        .atan2(1.0 - 2.0 * (x * x + z * z))
        .to_degrees()
}

fn extend_flat_ground(y: &mut Yard) {
    let grass = y.id("base:grass");
    for cx in -8..8 {
        for cz in -12..8 {
            let cp = ChunkPos::new(cx, -1, cz);
            if y.world.chunk(cp).is_none() {
                y.world.insert_chunk(cp, Chunk::filled(grass));
            }
            let cp0 = ChunkPos::new(cx, 0, cz);
            if y.world.chunk(cp0).is_none() {
                let mut c = Chunk::filled(AIR);
                for i in 0..256 {
                    for vy in 0..=FLOOR {
                        c.set(BlockPos::new(i % 16, coord(vy), i / 16).local(), grass);
                    }
                }
                y.world.insert_chunk(cp0, c);
            }
        }
    }
}

#[test]
fn all_six_blueprints_have_finite_centers_and_rebalanced_masses() {
    let mut y = Yard::new();
    y.catalog = default_catalog(&y);
    for (i, id) in mw_vehicle_plan::PLANS.iter().enumerate() {
        let key = deploy_plan(
            &mut y,
            id,
            BlockPos::new(coord(-40 + i as i32 * 16), coord(FLOOR + 1), 0),
        );
        let st = y.fleet.status(key).unwrap();
        let c = st.centers;
        assert!(
            [c.com, c.col, c.cot, c.cob, c.cod]
                .iter()
                .all(|fc| fc.pos.iter().all(|v| v.is_finite())),
            "{id} centers non-finite: {c:?}"
        );
        let rt = TelemetryView::from_status(&st).to_status(st.telemetry.altitude);
        assert!((rt.mass - st.mass).abs() < 1e-4, "{id}");
        eprintln!(
            "{id:8}: mass={:6.2} com=({:+.2},{:+.2},{:+.2}) sm={:+.2} takeoff={:?}",
            st.mass,
            c.com.pos[0],
            c.com.pos[1],
            c.com.pos[2],
            st.telemetry.static_margin,
            st.takeoff
        );
        match *id {
            "car" => assert!(st.mass < 200.0, "car mass={}", st.mass),
            "truck" => assert!(st.mass < 220.0, "truck mass={}", st.mass),
            "digger" => assert!(st.mass < 250.0, "digger mass={}", st.mass),
            "plane" => {
                assert!(st.telemetry.static_margin > 0.0);
                let v_lof = st.takeoff.expect("plane takeoff speed");
                assert!(v_lof < Tune::default().propeller_speed, "v_lof={v_lof}");
            }
            _ => {}
        }
    }
}

#[test]
fn ground_blueprints_accelerate_steer_brake_without_resting_damage() {
    for id in ["car", "truck", "digger"] {
        let mut y = Yard::new();
        y.catalog = default_catalog(&y);
        extend_flat_ground(&mut y);
        let key = deploy_plan(&mut y, id, BlockPos::new(0, coord(FLOOR + 1), 40));
        let whole = y.spaces.get(key).unwrap().cells().len();
        assert!(y.run(1.5).lost.is_empty(), "{id} resting damage");
        let start = y.fleet.pose(key).unwrap();
        assert!(up_y(start.turn) > 0.98, "{id} not upright at rest");
        let ctl = |throttle, steer, brake| Controls {
            throttle,
            steer,
            lift: 0.0,
            brake,
            manned: true,
        };
        y.fleet.control(key, ctl(1.0, 0.0, false));
        assert!(y.run(2.5).lost.is_empty(), "{id} accel damage");
        let moved = y.fleet.pose(key).unwrap();
        let dist = start.at[2] - moved.at[2];
        assert!(
            dist > if id == "car" { 10.0 } else { 6.0 },
            "{id} dist={dist:.2}"
        );
        y.fleet.control(key, ctl(0.8, 0.5, false));
        assert!(y.run(1.0).lost.is_empty(), "{id} turn damage");
        let turned = y.fleet.pose(key).unwrap();
        assert!(up_y(turned.turn) > 0.85, "{id} rolled");
        y.fleet.control(key, ctl(0.0, 0.0, true));
        y.run(2.5);
        let stopped = y.fleet.pose(key).unwrap();
        assert!(
            speed(&stopped) < 2.5,
            "{id} brake spd={:.2}",
            speed(&stopped)
        );
        assert_eq!(y.spaces.get(key).unwrap().cells().len(), whole, "{id}");
        eprintln!(
            "{id:6} ok: dist={dist:.2}m turn_dx={:+.2}m brake_spd={:.2}",
            turned.at[0] - moved.at[0],
            speed(&stopped)
        );
    }
}

#[test]
fn boat_floats_has_positive_gm_recovers_from_roll_and_turns() {
    let mut y = Yard::new();
    y.catalog = default_catalog(&y);
    let water = y.id("base:water");
    let top = FLOOR + 4;
    for x in -18..=18 {
        for z in -48..=16 {
            for h in FLOOR + 1..=top {
                y.set(BlockPos::new(coord(x), coord(h), coord(z)), water);
            }
        }
    }
    let key = deploy_plan(&mut y, "boat", BlockPos::new(0, coord(top - 1), 0));
    assert!(y.run(4.0).lost.is_empty(), "boat settle damage");
    let st = y.fleet.status(key).unwrap();
    let t = st.telemetry;
    eprintln!(
        "boat settled: mass={:.2} draft={:.2} freeboard={:.2} flood={:.2} GM_T={:.2} GM_L={:.2}",
        st.mass, t.draft, t.freeboard, t.flood_mass, t.gm_transverse, t.gm_longitudinal
    );
    assert!(
        t.draft > 0.4 && t.freeboard > 0.8 && t.gm_transverse > 0.0 && !t.capsize_warn,
        "boat hydro={t:?}"
    );
    let rec0 = y.fleet.pose(key).unwrap();
    y.fleet.control(
        key,
        Controls {
            throttle: 1.0,
            steer: 0.6,
            lift: 0.0,
            brake: false,
            manned: true,
        },
    );
    assert!(y.run(4.0).lost.is_empty(), "boat sail damage");
    let now = y.fleet.pose(key).unwrap();
    let (dx, dz) = (now.at[0] - rec0.at[0], now.at[2] - rec0.at[2]);
    eprintln!("boat sail/turn: dx={dx:+.2} dz={dz:+.2}");
    assert!(
        dz < -4.0 && dx.abs() > 0.3,
        "boat sail/turn dx={dx:+.2} dz={dz:+.2}"
    );

    let cat = default_catalog(&y);
    let mut w = VehicleWorld::new(1.0 / 120.0, Tune::default());
    let half = 15.0_f64.to_radians() * 0.5;
    let rolled = Pose {
        at: [0.0, 0.0, 0.0],
        turn: Quat([0.0, 0.0, half.sin(), half.cos()]),
        velocity: [0.0; 3],
        spin: [0.0; 3],
    };
    let bid = w.add(vehicle_grid(&y, &cat, "boat"), &rolled).unwrap();
    let sea = Sea(2.0);
    for _ in 0..(120 * 10) {
        w.step(&sea);
    }
    let final_roll = roll_deg(w.pose(bid).unwrap().turn).abs();
    eprintln!("boat 15deg roll recovery -> {final_roll:.2}deg");
    assert!(final_roll < 5.0, "boat failed to right: {final_roll:.2}deg");
}
