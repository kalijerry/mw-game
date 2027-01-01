//! 液压快照按公开字段重建，核对停机、重新供电及定深控制的续算。
mod common;
use common::{at, slab, Land};
use mw_vehicle::{
    BallastControl, BallastStatus, Cell, Controls, HydraulicMemory, Part, Tune, World, LONGEST,
    ROOMIEST,
};

fn round_trip(h: &HydraulicMemory) -> HydraulicMemory {
    HydraulicMemory::try_new(
        h.control(),
        h.available(),
        h.status(),
        h.displacement(),
        h.open_hatches().to_vec(),
    )
    .unwrap()
}

fn physics() -> World {
    World::new(
        1.0 / 120.0,
        Tune {
            water: 1.25,
            ..Tune::default()
        },
    )
}

#[test]
fn pilot_restarts_with_the_same_trim_and_no_free_power() {
    let mut g = slab([3, 1, 1], Cell::part(0.75, 100.0, Part::Ballast));
    g.set([1, 0, 0], Cell::part(0.5, 100.0, Part::Pump));
    let sea = Land::sea();
    let mut w = physics();
    let id = w.add(g.clone(), &at(-1.5, -8.5, -0.5)).unwrap();
    w.control(
        id,
        Controls {
            manned: true,
            ..Controls::default()
        },
    );
    w.supply_pumps(id, 1000.0);
    assert!(w.set_ballast(id, BallastControl::Pilot));
    for _ in 0..30 {
        w.step(&sea);
    }
    // 本拍已经结算，此刻断电。快照应保留新供电及上一拍的实耗。
    w.supply_pumps(id, 0.0);
    let mut saved = w.memory(id).unwrap();
    let h = saved.hydraulics.as_deref().unwrap();
    assert_eq!(h.control(), BallastControl::Pilot);
    assert_eq!(h.available(), 0.0);
    assert_eq!(h.displacement(), 3.0);
    assert!(h.status().mass > h.status().volume);
    assert!(h.status().used_power > 0.0);
    assert_eq!(h.status().target_depth, Some(8.0));
    saved.hydraulics = Some(Box::new(round_trip(h)));
    let mut resumed = physics();
    let other = resumed.add(g, &w.pose(id).unwrap()).unwrap();
    resumed.recall(other, &saved);
    assert_eq!(resumed.memory(other), Some(saved));
    assert_eq!(
        resumed.status(other).unwrap().mass,
        w.status(id).unwrap().mass
    );
    let mut peak = 0.0_f64;
    for tick in 0..120 {
        if tick == 1 {
            w.supply_pumps(id, 1000.0);
            resumed.supply_pumps(other, 1000.0);
        }
        w.step(&sea);
        resumed.step(&sea);
        assert_eq!(w.ballast_status(id), resumed.ballast_status(other));
        // 存档记录格子原点速度，刚体以质心速度积分。两次单精度叉积换算有舍入，
        // 只对运动分量限定绝对误差，上面的泵、压载水和深度读数仍要求逐步相等。
        let a = w.pose(id).unwrap();
        let b = resumed.pose(other).unwrap();
        let left =
            a.at.into_iter()
                .chain(a.velocity)
                .chain(a.spin)
                .chain(a.turn.0);
        let right =
            b.at.into_iter()
                .chain(b.velocity)
                .chain(b.spin)
                .chain(b.turn.0);
        for (x, y) in left.zip(right) {
            let error = (x - y).abs();
            assert!(error < 1e-9, "第 {tick} 步，运动分量 {x} 与 {y}");
            peak = peak.max(error);
        }
        if tick == 0 {
            assert_eq!(resumed.ballast_status(other).unwrap().used_power, 0.0);
        }
    }
    eprintln!("断电再供电，120 步运动分量最大绝对误差 {peak:e}");
}

#[test]
fn hatches_are_serialized_by_cell_instead_of_transient_hold_number() {
    let mut g = slab([3, 3, 5], Cell::block(1.0, 100.0));
    let (first, second) = ([2, 1, 1], [0, 1, 3]);
    for p in [first, second] {
        g.remove([1, 1, p[2]]);
        g.set(p, Cell::part(1.0, 100.0, Part::Hatch));
    }
    let mut w = physics();
    let id = w.add(g.clone(), &at(0.0, -7.0, 0.0)).unwrap();
    assert!(!w.is_hatch_open(id, first));
    assert!(w.set_hatch(id, first, true));
    assert!(w.set_hatch(id, second, true));
    w.supply_pumps(id, 42.0);
    let m = w.memory(id).unwrap();
    let h = m.hydraulics.as_deref().unwrap();
    assert_eq!(h.open_hatches(), &[second, first]);
    assert!(h.is_hatch_open(first));
    assert!(!h.is_hatch_open([0; 3]));
    assert_eq!(h, &round_trip(h));
    let mut restored = physics();
    let other = restored.add(g, &w.pose(id).unwrap()).unwrap();
    restored.recall(other, &m);
    assert_eq!(restored.memory(other), Some(m));
    assert!(restored.is_hatch_open(other, second));
    assert!(restored.set_hatch(other, second, false));
    assert!(!restored.is_hatch_open(other, second));
    assert!(restored.is_hatch_open(other, first));
}

#[test]
fn full_bank_survives_edit_even_when_retained_fraction_rounds_up() {
    let mut g = slab([13, 1, 1], Cell::part(1.0, 100.0, Part::Ballast));
    g.set([0, 1, 0], Cell::part(1.0, 100.0, Part::Pump));
    let mut w = physics();
    let id = w.add(g, &at(0.0, -6.0, 0.0)).unwrap();
    let mut memory = w.memory(id).unwrap();
    let status = BallastStatus {
        capacity: 13.0,
        volume: 13.0,
        mass: 16.25,
        ..BallastStatus::default()
    };
    memory.hydraulics = Some(Box::new(
        HydraulicMemory::try_new(BallastControl::Off, 0.0, status, 0.0, vec![]).unwrap(),
    ));
    w.recall(id, &memory);
    let removed: Vec<_> = (7..13).map(|x| ([x, 0, 0], None)).collect();
    w.edit_many(id, &removed).unwrap();
    // (7 / 13) * 13 在单精度下略大于 7，不能把有效快照写成超容积。
    let h = w.memory(id).unwrap().hydraulics.unwrap();
    assert_eq!(h.status().volume, 7.0);
    assert_eq!(*h, round_trip(&h));
}

#[test]
fn snapshot_rejects_invalid_numbers_and_duplicate_or_out_of_bounds_ports() {
    let valid = BallastStatus {
        capacity: 1.0,
        mass: 0.7,
        volume: 0.6,
        depth: Some(-1.0),
        target_depth: Some(-0.9),
        ..BallastStatus::default()
    };
    let new =
        |status, open| HydraulicMemory::try_new(BallastControl::Pilot, 1.0, status, 1.5, open);
    let end = 4 * LONGEST;
    let edge = [end, -end, 0];
    assert!(new(valid, vec![edge]).is_ok());
    assert!(new(valid, vec![edge, edge]).is_err());
    assert!(new(valid, vec![[end + 1, 0, 0]]).is_err());
    assert!(new(valid, vec![[0; 3], [LONGEST, 0, 0]]).is_err());
    for status in [
        BallastStatus {
            capacity: 0.75,
            ..valid
        },
        BallastStatus {
            capacity: ROOMIEST as f32 + 1.0,
            ..valid
        },
        BallastStatus {
            volume: 1.1,
            ..valid
        },
        BallastStatus {
            volume: 0.0,
            ..valid
        },
        BallastStatus {
            mass: -1.0,
            ..valid
        },
        BallastStatus {
            depth: Some(f32::INFINITY),
            ..valid
        },
        BallastStatus {
            target_depth: Some(f32::NAN),
            ..valid
        },
        BallastStatus {
            requested_power: -1.0,
            ..valid
        },
        BallastStatus {
            used_power: 2.0,
            ..valid
        },
        BallastStatus {
            flow: f32::NEG_INFINITY,
            ..valid
        },
    ] {
        assert!(new(status, vec![]).is_err());
    }
    for (control, power, displacement) in [
        (BallastControl::Flow(1.01), 1.0, 1.0),
        (BallastControl::Depth(-1.0), 1.0, 1.0),
        (BallastControl::Pilot, f32::NAN, 1.0),
        (BallastControl::Pilot, 0.0, -1.0),
    ] {
        assert!(HydraulicMemory::try_new(control, power, valid, displacement, vec![]).is_err());
    }
}
