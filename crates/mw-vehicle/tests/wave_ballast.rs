//! 只通过载具公开接口验证动态波浪、开舱口与定深控制。

mod common;

use common::{at, fill, slab, Land};
use mw_physics::medium::Waves;
use mw_physics::UniformMedium;
use mw_vehicle::{BallastControl, Cell, Controls, CraftId, Grid, Part, Tune, World};

const DT: f32 = 1.0 / 120.0;

fn tick(world: &mut World, sea: &Land, step: u64) {
    world.set_time_ms(step * 1000 / 120);
    world.step(sea);
}

#[test]
fn waves_rock_both_axes_drive_drag_at_rest_and_replay_exactly() {
    let run = |sea: &Land, amplitude| {
        let mut w = World::new(DT, Tune::default());
        w.set_medium_field(Waves::new(amplitude, 20.0).over(UniformMedium::overworld()));
        let id = w
            .add(
                slab([5, 1, 9], Cell::block(0.5, 100.0)),
                &at(-2.5, -0.5, -4.5),
            )
            .unwrap();
        let mut log = Vec::new();
        for step in 0..120 {
            tick(&mut w, sea, step);
            log.push((
                w.pose(id).unwrap(),
                w.hydro_status(id).unwrap(),
                w.status(id).unwrap().telemetry.total_drag,
            ));
        }
        log
    };
    let first = run(&Land::sea(), 0.7);
    assert_eq!(first, run(&Land::sea(), 0.7));
    assert!(first[0].2 > 0.01, "水质点的轨道运动拖动静船");
    assert!(first
        .iter()
        .any(|(p, _, _)| p.spin[0].abs() > 0.01 && p.spin[2].abs() > 0.01));
    assert!(first.iter().any(|(p, _, _)| p.velocity[1].abs() > 0.05));
    let still = run(&Land::sea(), 0.0);
    assert_eq!(still[0].2, 0.0);
    assert_eq!(still[0].1.displacement, 22.5);
    assert_eq!(run(&Land::sky(), 0.7), run(&Land::sky(), 0.0));
}

fn hatch_hull() -> Grid {
    let mut g = Grid::new();
    let shell = Cell::block(44.0 / 42.0, 100.0);
    fill(&mut g, [0; 3], [2, 2, 4], shell);
    for z in 1..=3 {
        g.remove([1, 1, z]);
    }
    g.set([0, 1, 2], Cell::part(shell.mass, 100.0, Part::Hatch));
    g
}

#[test]
fn hatch_head_controls_flow_closing_keeps_mass_and_opening_loses_buoyancy() {
    let mut w = World::new(DT, Tune::default());
    let sea = Land::sea();
    let id = w.add(hatch_hull(), &at(0.0, -1.75, 0.0)).unwrap();
    let hatch = [0, 1, 2];
    assert!(!w.set_hatch(id, [2, 1, 2], true));
    tick(&mut w, &sea, 0);
    assert_eq!(w.hydro_status(id).unwrap().flood_mass, 0.0);
    assert!(w.set_hatch(id, hatch, true));
    assert!(w.set_hatch(id, hatch, true));
    w.set_pose(id, &at(0.0, -1.75, 0.0)).unwrap();
    tick(&mut w, &sea, 1);
    // 舱口中心在静水下四分之一格，孔口面积一格²，初始舱内无反压。
    let added = 0.62 * (2.0 * 20.0 * 0.25_f32).sqrt() * DT;
    assert!((w.hydro_status(id).unwrap().flood_mass - added).abs() < 1e-5);
    assert!((w.status(id).unwrap().mass - 44.0 - added).abs() < 1e-4);
    assert!(w.set_hatch(id, hatch, false));
    w.set_pose(id, &at(0.0, -5.0, 0.0)).unwrap();
    for i in 2..20 {
        tick(&mut w, &sea, i);
    }
    assert!((w.hydro_status(id).unwrap().flood_mass - added).abs() < 1e-5);
    assert!(w.set_hatch(id, hatch, true));
    w.set_pose(id, &at(0.0, -5.0, 0.0)).unwrap();
    let before = w.status(id).unwrap().center[1];
    let full_gm = w.hydro_status(id).unwrap().gm_longitudinal;
    for i in 20..50 {
        tick(&mut w, &sea, i);
    }
    assert!(w.status(id).unwrap().center[1] < before);
    assert!(w.hydro_status(id).unwrap().gm_longitudinal < full_gm);
    for i in 50..360 {
        tick(&mut w, &sea, i);
    }
    let h = w.hydro_status(id).unwrap();
    assert!((h.flood_mass - 3.0).abs() < 1e-4, "{h:?}");
    assert!(w.status(id).unwrap().mass > h.displacement);
    assert!(w.pose(id).unwrap().velocity[1] < -0.1);
}

fn submarine() -> (World, CraftId) {
    let mut g = Grid::new();
    for x in [-1, 1] {
        g.set([x, 0, 0], Cell::part(0.75, 100.0, Part::Ballast));
    }
    g.set([0, 0, 0], Cell::part(0.5, 100.0, Part::Pump));
    let mut w = World::new(DT, Tune::default());
    let id = w.add(g, &at(-0.5, -6.5, -0.5)).unwrap();
    (w, id)
}

#[test]
fn powered_flow_is_bounded_and_an_unpowered_pump_does_not_move_water() {
    let (mut w, id) = submarine();
    let sea = Land::sea();
    assert!(w.set_ballast(id, BallastControl::Flow(1.0)));
    w.supply_pumps(id, 0.1);
    tick(&mut w, &sea, 0);
    let s = w.ballast_status(id).unwrap();
    assert!(s.requested_power > 0.1);
    assert_eq!((s.used_power, s.volume), (0.0, 0.0));
    w.supply_pumps(id, 1000.0);
    for i in 1..=40 {
        tick(&mut w, &sea, i);
    }
    let s = w.ballast_status(id).unwrap();
    assert!((s.volume - 0.5).abs() < 1e-5 && s.used_power > 0.0);
    assert!((w.status(id).unwrap().mass - 2.5).abs() < 1e-4);
    assert_eq!(w.hydro_status(id).unwrap().flood_mass, 0.0);
    assert!(w.set_ballast(id, BallastControl::Flow(-1.0)));
    tick(&mut w, &sea, 41);
    let draining = w.ballast_status(id).unwrap();
    assert!(draining.used_power > s.used_power && draining.flow < 0.0);
    for i in 42..=85 {
        tick(&mut w, &sea, i);
    }
    assert_eq!(w.ballast_status(id).unwrap().volume, 0.0);
}

#[test]
fn depth_feedback_converges_and_pilot_locks_depth_on_release() {
    let (mut w, id) = submarine();
    let sea = Land::sea();
    assert!(w.set_ballast(id, BallastControl::Depth(9.0)));
    w.supply_pumps(id, 1000.0);
    for i in 0..1800 {
        tick(&mut w, &sea, i);
    }
    let s = w.ballast_status(id).unwrap();
    assert!((s.depth.unwrap() - 9.0).abs() < 0.05, "{s:?}");
    eprintln!("定深 15 秒后 {s:?}");
    assert!(
        (s.volume - 1.0).abs() < 0.005 && s.used_power > 0.0,
        "{s:?}"
    );
    assert!(w.pose(id).unwrap().velocity[1].abs() < 0.01);
    assert!(w.set_ballast(id, BallastControl::Pilot));
    let mut ctl = Controls {
        lift: 1.0,
        manned: true,
        ..Controls::default()
    };
    w.control(id, ctl);
    for i in 1800..1920 {
        tick(&mut w, &sea, i);
    }
    assert!(w.pose(id).unwrap().velocity[1] > 0.1);
    ctl.lift = 0.0;
    w.control(id, ctl);
    tick(&mut w, &sea, 1920);
    let locked = w.ballast_status(id).unwrap().target_depth.unwrap();
    assert!(locked < 8.9);
    for i in 1921..3600 {
        tick(&mut w, &sea, i);
    }
    let s = w.ballast_status(id).unwrap();
    assert_eq!(s.target_depth, Some(locked));
    eprintln!("松杆后 {s:?}");
    assert!((s.depth.unwrap() - locked).abs() < 0.05, "{s:?}");
}

#[test]
fn large_ballast_bank_keeps_all_mass_through_an_edit() {
    let mut g = slab([20, 1, 20], Cell::part(1.0, 100.0, Part::Ballast));
    for z in 0..20 {
        g.set([20, 0, z], Cell::part(1.0, 100.0, Part::Pump));
    }
    let mut w = World::new(DT, Tune::default());
    let id = w.add(g, &at(0.0, -8.0, 0.0)).unwrap();
    w.set_ballast(id, BallastControl::Flow(1.0));
    w.supply_pumps(id, 2000.0);
    for step in 0..40 {
        tick(&mut w, &Land::sea(), step);
    }
    // 20 台泵各注水每秒 1.5 格³，1/3 秒共 10 格³，分给 400 格。
    let s = w.status(id).unwrap();
    assert!((s.mass - 430.0).abs() < 0.001);
    assert!((s.center[0] - (420.0 * 10.5 + 10.0 * 10.0) / 430.0).abs() < 1e-4);
    w.edit(id, [0, 0, 0], None).unwrap();
    let b = w.ballast_status(id).unwrap();
    assert_eq!(b.capacity, 399.0);
    assert!((b.volume - 9.975).abs() < 1e-4);
    assert!((w.status(id).unwrap().mass - 428.975).abs() < 0.001);
}
