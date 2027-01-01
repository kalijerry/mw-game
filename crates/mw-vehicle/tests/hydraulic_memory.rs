//! 泵口位置、局地水线、隔舱不串水与冻结恢复回归。
mod common;
use common::fill;
use common::{at, slab, Land};
use mw_physics::{medium::Waves, UniformMedium};
use mw_vehicle::{BallastControl, Cell, Controls, Grid, Part, Tune, World};

fn physics() -> World {
    World::new(1.0 / 120.0, Tune::default())
}

#[test]
fn pump_uses_its_own_intake_even_when_the_center_is_on_the_other_side_of_the_waterline() {
    for pump_y in [0, 1] {
        let mut w = physics();
        let mut g = Grid::new();
        g.set([0, pump_y, 0], Cell::part(0.3, 100.0, Part::Pump));
        g.set([0, 1 - pump_y, 0], Cell::part(1.7, 100.0, Part::Ballast));
        let id = w.add(g, &at(0.0, -1.0, 0.0)).unwrap();
        w.set_ballast(id, BallastControl::Flow(1.0));
        w.supply_pumps(id, 1000.0);
        w.step(&Land::sea());
        let status = w.ballast_status(id).unwrap();
        assert_eq!(status.depth.unwrap() < 0.0, pump_y == 0);
        assert_eq!(status.volume > 0.0, pump_y == 0);
    }
}

#[test]
fn pumped_mass_and_control_follow_the_vehicle_when_the_world_is_rebuilt() {
    let mut w = physics();
    let mut g = slab([3, 1, 1], Cell::part(0.5, 100.0, Part::Ballast));
    g.set([1, 0, 0], Cell::part(1.0, 100.0, Part::Pump));
    let id = w.add(g.clone(), &at(0.0, -5.0, 0.0)).unwrap();
    w.set_ballast(id, BallastControl::Depth(8.0));
    w.supply_pumps(id, 1000.0);
    for _ in 0..30 {
        w.step(&Land::sea());
    }
    let memory = w.memory(id).unwrap();
    let mass = w.status(id).unwrap().mass;
    let mut restored = physics();
    let new = restored.add(g, &w.pose(id).unwrap()).unwrap();
    restored.recall(new, &memory);
    assert_eq!(restored.ballast_status(new), w.ballast_status(id));
    assert!((restored.status(new).unwrap().mass - mass).abs() < 1e-5);
    restored.step(&Land::sea());
    let next = restored.ballast_status(new).unwrap();
    assert_eq!(next.target_depth, Some(8.0));
    assert!(next.used_power > 0.0 && next.volume > w.ballast_status(id).unwrap().volume);
}

#[test]
fn only_an_exterior_facing_open_hatch_admits_water_and_remains_open_after_recall() {
    let mut g = slab([5, 3, 3], Cell::block(1.0, 100.0));
    g.remove([1, 1, 1]);
    g.remove([3, 1, 1]);
    for x in [0, 2, 4] {
        g.set([x, 1, 1], Cell::part(1.0, 100.0, Part::Hatch));
    }
    let mut w = physics();
    let id = w.add(g.clone(), &at(0.0, -4.0, 0.0)).unwrap();
    assert!(!w.set_hatch(id, [2, 1, 1], true));
    assert!(w.set_hatch(id, [4, 1, 1], true));
    let memory = w.memory(id).unwrap();
    let mut restored = physics();
    let new = restored.add(g, &w.pose(id).unwrap()).unwrap();
    restored.recall(new, &memory);
    restored.step(&Land::sea());
    let volumes = restored.hold_flood_volumes(new);
    assert_eq!(volumes.len(), 2);
    assert_eq!(volumes[0], 0.0);
    assert!(volumes[1] > 0.0);
}

#[test]
fn swells_cross_the_hatch_at_the_same_time_as_the_shared_water_surface() {
    let mut g = slab([3, 3, 3], Cell::block(1.0, 100.0));
    g.remove([1, 1, 1]);
    g.set([0, 1, 1], Cell::part(1.0, 100.0, Part::Hatch));
    let mut w = physics();
    w.set_medium_field(Waves::new(0.9, 20.0).over(UniformMedium::overworld()));
    let id = w.add(g, &at(0.0, -1.5, 0.0)).unwrap();
    assert!(w.set_hatch(id, [0, 1, 1], true));
    let dry = w.memory(id).unwrap();
    let (mut crests, mut troughs) = (0, 0);
    for time in (0..6000).step_by(125) {
        w.recall(id, &dry);
        w.set_pose(id, &at(0.0, -1.5, 0.0)).unwrap();
        w.set_time_ms(time);
        w.step(&Land::sea());
        let head = w
            .medium_sample([0.0, 0.0, 1.5], time)
            .water_surface(0.0)
            .height;
        let flooded = w.hydro_status(id).unwrap().flood_mass > 0.0;
        assert_eq!(flooded, head > 0.0);
        if flooded {
            crests += 1;
        } else {
            troughs += 1;
        }
    }
    assert!(crests > 0 && troughs > 0);
}

#[test]
fn inner_water_head_stops_a_submerged_hatch_before_the_hold_fills() {
    let mut g = slab([3, 3, 3], Cell::block(1.0, 100.0));
    g.remove([1, 1, 1]);
    g.set([0, 1, 1], Cell::part(1.0, 100.0, Part::Hatch));
    let mut w = physics();
    let pose = at(0.0, -1.75, 0.0);
    let id = w.add(g, &pose).unwrap();
    assert!(w.set_hatch(id, [0, 1, 1], true));
    w.step(&Land::sea());
    let first = w.hydro_status(id).unwrap();
    let expected = 0.62 * (2.0 * 20.0 * 0.25_f32).sqrt() / 120.0;
    assert!((first.flood_mass - expected).abs() < 1e-5, "{first:?}");
    // 固定壳体，舱底在水下 0.75 格，舱口在水下 0.25 格。液面等高时应停止灌水。
    for _ in 1..120 {
        w.set_pose(id, &pose).unwrap();
        w.step(&Land::sea());
    }
    let settled = w.hydro_status(id).unwrap();
    assert!((settled.flood_mass - 0.75).abs() < 0.001, "{settled:?}");
    assert!((settled.freeboard + 0.25).abs() < 0.001);
}

#[test]
fn level_hover_needs_idle_power_and_a_closed_hold_is_separate_from_ballast() {
    // 封闭体排水 27 格³，26 格外壳里只有泵额外重一格水，恰好中性浮力。
    let mut g = slab([3, 3, 3], Cell::block(1.0, 100.0));
    g.remove([1, 1, 1]);
    g.set([1, 0, 1], Cell::part(2.0, 100.0, Part::Pump));
    g.set([1, 2, 1], Cell::part(1.0, 100.0, Part::Ballast));
    g.set([0, 1, 1], Cell::part(1.0, 100.0, Part::Hatch));
    let mut w = physics();
    let id = w.add(g, &at(0.0, -7.5, 0.0)).unwrap();
    w.control(
        id,
        Controls {
            manned: true,
            ..Controls::default()
        },
    );
    assert!(w.set_ballast(id, BallastControl::Pilot));
    w.supply_pumps(id, 1000.0);
    for _ in 0..120 {
        w.step(&Land::sea());
    }
    let held = w.ballast_status(id).unwrap();
    assert!(held.flow.abs() < 1e-5 && held.used_power > 0.0, "{held:?}");
    w.supply_pumps(id, 0.0);
    w.step(&Land::sea());
    let stopped = w.ballast_status(id).unwrap();
    assert!(stopped.requested_power > 0.0);
    assert_eq!(stopped.used_power, 0.0);
    assert_eq!(stopped.mass, held.mass);
    w.supply_pumps(id, 1000.0);
    assert!(w.set_ballast(id, BallastControl::Flow(1.0)));
    w.step(&Land::sea());
    let pumped = w.ballast_status(id).unwrap().mass;
    assert!(pumped > held.mass);
    assert_eq!(w.hydro_status(id).unwrap().flood_mass, 0.0);
    assert!(w.set_ballast(id, BallastControl::Off));
    assert!(w.set_hatch(id, [0, 1, 1], true));
    w.step(&Land::sea());
    assert_eq!(w.ballast_status(id).unwrap().mass, pumped);
    let flood = w.hydro_status(id).unwrap().flood_mass;
    assert!(flood > 0.0);
    assert!((w.status(id).unwrap().mass - 27.0 - pumped - flood).abs() < 1e-4);
}

#[test]
fn split_preserves_each_tanks_water_and_hatch_without_copying_external_power() {
    let mut grid = Grid::new();
    let block = Cell::block(1.0, 100.0);
    for x in [1, 5] {
        fill(&mut grid, [x - 1, 0, 0], [x + 1, 2, 2], block);
        grid.remove([x, 1, 1]);
        grid.set([x, 0, 1], Cell::part(1.0, 100.0, Part::Pump));
        grid.set([x, 2, 1], Cell::part(1.0, 100.0, Part::Ballast));
    }
    grid.set([5, 2, 2], Cell::part(1.0, 100.0, Part::Ballast));
    grid.set([6, 1, 1], Cell::part(1.0, 100.0, Part::Hatch));
    grid.set([3, 1, 1], block);
    let mut w = physics();
    let id = w.add(grid, &at(0.0, -7.5, 0.0)).unwrap();
    assert!(w.set_ballast(id, BallastControl::Flow(1.0)));
    w.supply_pumps(id, 1000.0);
    for _ in 0..12 {
        w.step(&Land::sea());
    }
    assert!(w.set_hatch(id, [6, 1, 1], true));
    let mass = w.status(id).unwrap().mass;
    w.edit(id, [3, 1, 1], None).unwrap();
    let second = w.ids().find(|&x| x != id).unwrap();
    // 两台泵 0.1 秒注入 0.3 格³，主块一格，断块两格。拆走的连接件重一格水。
    assert!((w.ballast_status(id).unwrap().mass - 0.1).abs() < 1e-5);
    assert!((w.ballast_status(second).unwrap().mass - 0.2).abs() < 1e-5);
    assert!(
        (w.status(id).unwrap().mass + w.status(second).unwrap().mass + 1.0 - mass).abs() < 1e-4
    );
    w.step(&Land::sea());
    assert!(w.hydro_status(second).unwrap().flood_mass > 0.0);
    assert_eq!(w.hydro_status(id).unwrap().flood_mass, 0.0);
    assert_eq!(w.ballast_status(second).unwrap().requested_power, 0.0);
    assert!(w.set_ballast(second, BallastControl::Flow(1.0)));
    w.step(&Land::sea());
    let detached = w.ballast_status(second).unwrap();
    assert!(detached.requested_power > 0.0);
    assert_eq!(detached.used_power, 0.0);
    assert!((detached.volume - 0.2).abs() < 1e-5);
}
