//! 陆地载具转向基准、涉水耦合与重型车辆静止耐久验收测试。
mod common;

use common::{at, fill, place, run, world, Land};
use mw_motion::Pose;
use mw_vehicle::{Cell, Cell3, Controls, Event, Grid, Ground, Part};

fn simple_car(block_mass: f32, engines: i32) -> Grid {
    let mut g = Grid::new();
    let frame = Cell::block(block_mass, 90.0);
    fill(&mut g, [-2, 1, -4], [2, 1, 4], frame);
    for x in [-3, 3] {
        for z in [-4, 4] {
            g.set([x, 1, z], frame);
            g.set([x, 0, z], Cell::part(0.5, 60.0, Part::Wheel));
        }
    }
    for i in 0..engines {
        g.set([0, 2, -2 + i], Cell::part(1.5, 60.0, Part::Engine));
    }
    g
}

fn free_drive(throttle: f32, steer: f32) -> Controls {
    Controls {
        throttle,
        steer,
        brake: false,
        manned: true,
        ..Controls::default()
    }
}

struct ShallowWater;

impl Ground for ShallowWater {
    fn solid(&self, at: Cell3) -> bool {
        at[1] < 0
    }
    fn toughness(&self, _: Cell3) -> f32 {
        1e9
    }
    fn water(&self, _: Cell3, _: i32) -> Option<f32> {
        Some(1.0)
    }
}

#[test]
fn steering_split_follows_real_com_z() {
    let land = Land::flat();
    let make_3axle = |ballast_z: i32| -> Grid {
        let mut g = Grid::new();
        fill(&mut g, [-1, 1, -4], [1, 1, 4], Cell::block(1.0, 60.0));
        for x in [-2, 2] {
            for z in [-4, 0, 4] {
                g.set([x, 1, z], Cell::block(1.0, 60.0));
                g.set([x, 0, z], Cell::part(0.5, 60.0, Part::Wheel));
            }
        }
        g.set([0, 2, ballast_z], Cell::block(60.0, 90.0));
        g
    };

    let axle_steers = |ballast_z: i32| -> (f32, f32, f32) {
        let mut w = world();
        let id = w.add(make_3axle(ballast_z), &at(0.0, 1.4, 0.0)).unwrap();
        w.control(id, free_drive(0.0, 1.0));
        run(&mut w, &land, 20);
        let at_z = |z: i32| {
            w.wheels(id)
                .iter()
                .find(|wh| wh.cell[2] == z)
                .unwrap()
                .steer
        };
        (at_z(-4), at_z(0), at_z(4))
    };

    let (f_front, m_front, r_front) = axle_steers(-3);
    assert!(f_front > 0.1 && m_front.abs() < 1e-4 && r_front.abs() < 1e-4);

    let (f_rear, m_rear, r_rear) = axle_steers(3);
    assert!(
        f_rear > 0.1 && m_rear > 0.1 && r_rear.abs() < 1e-4,
        "rear ballast shifts CoM backward so mid axle steers: ({f_rear:.3},{m_rear:.3},{r_rear:.3})"
    );
}

#[test]
fn water_fording_slows_vehicle_and_separates_wood_vs_iron() {
    let drive_on = |ground: &dyn Ground| -> (f64, f64) {
        let mut w = world();
        let id = w.add(simple_car(1.0, 2), &at(0.0, 1.4, 0.0)).unwrap();
        w.control(id, free_drive(1.0, 0.0));
        run(&mut w, &Land::flat(), 1);
        for _ in 0..180 {
            w.step(ground);
        }
        (-place(&w, id)[2], -w.pose(id).unwrap().velocity[2])
    };

    let (dry_d, dry_v) = drive_on(&Land::flat());
    let (wet_d, wet_v) = drive_on(&ShallowWater);
    assert!(
        wet_d < dry_d * 0.85 && wet_v < dry_v * 0.80,
        "water fording should slow vehicle: dry=({dry_d:.2},{dry_v:.2}), wet=({wet_d:.2},{wet_v:.2})"
    );

    let turn_on = |ground: &dyn Ground| -> f64 {
        let mut w = world();
        let id = w
            .add(
                simple_car(1.0, 1),
                &Pose {
                    velocity: [0.0, 0.0, -20.0],
                    ..at(0.0, 1.4, 0.0)
                },
            )
            .unwrap();
        w.control(id, free_drive(0.0, 1.0));
        for _ in 0..90 {
            w.step(ground);
        }
        place(&w, id)[0].abs()
    };
    let dry_lat = turn_on(&Land::flat());
    let wet_lat = turn_on(&ShallowWater);
    assert!(
        wet_lat < dry_lat * 0.85,
        "wet steering should be duller: dry_lat={dry_lat:.2}, wet_lat={wet_lat:.2}"
    );

    // 深水：轻质木车漂浮，重型铁车沉底。
    let sea = Land::sea();
    let mut w = world();
    let wood_id = w.add(simple_car(0.55, 1), &at(-15.0, -1.0, 0.0)).unwrap();
    let iron_id = w.add(simple_car(7.80, 1), &at(15.0, -1.0, 0.0)).unwrap();
    run(&mut w, &sea, 240);
    let wy = place(&w, wood_id)[1];
    let iy = place(&w, iron_id)[1];
    assert!(
        wy.is_finite() && wy > -4.0,
        "light wood car should float near surface: wy={wy:.2}"
    );
    assert!(
        iy.is_finite() && iy < -10.0,
        "heavy iron truck should sink: iy={iy:.2}"
    );
}

#[test]
fn heavy_truck_resting_on_flat_ground_takes_zero_self_damage() {
    let land = Land::flat();
    let mut w = world();
    let mut heavy = simple_car(7.8, 3);
    for y in 2..=3 {
        heavy.set([0, y, 0], Cell::block(7.8, 90.0));
    }
    fill(&mut heavy, [-1, 3, -1], [1, 3, 1], Cell::block(12.0, 90.0));
    let expected_len = heavy.len();
    let wheeled = w.add(heavy, &at(0.0, 1.4, 0.0)).unwrap();

    let mut slab = Grid::new();
    fill(&mut slab, [-2, 0, -4], [2, 1, 4], Cell::block(7.8, 40.0));
    let static_id = w.add(slab, &at(20.0, 0.0, 0.0)).unwrap();

    w.control(wheeled, Controls::default());
    w.control(static_id, Controls::default());
    let mut broken = 0usize;
    for _ in 0..240 {
        for ev in w.step(&land) {
            if matches!(ev, Event::CellBroken { .. } | Event::GroundBroken(_)) {
                broken += 1;
            }
        }
    }
    assert_eq!(
        broken, 0,
        "resting heavy vehicles must suffer zero self-damage"
    );
    assert_eq!(w.grid(wheeled).unwrap().len(), expected_len);
}
