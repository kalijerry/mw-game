//! Cross-module wiring tests for `mw-plant-hall`:
//! `census` -> `evaluate` -> `Assessment::supply` -> `Air` -> `mw_yield`,
//! incremental scanning, step-size determinism, clamping, and 64-bit `Coord`.

use std::collections::BTreeMap;

use mw_enclosure::{Interior, Run};
use mw_plant_hall::{
    census, depths, evaluate, inner_minimum, Air, Capability, Census, HallType, Missing, Need, Per,
    Points, Size, Supply, DOOR_DROP_TO, FILTER_GRADES, MAX_DEPTH, MAX_RISE_MILLI,
};
use mw_world::{BlockPos, Coord};
use mw_yield::{grade, Reading, CLEANLINESS};

const ONE_POINT: u64 = 1_000_000;

fn need(capability: Capability, amount: u64, per: Per) -> Need {
    Need {
        capability,
        amount,
        per,
    }
}

fn hall(name: &str, min_cleanliness: u8, needs: Vec<Need>, produces: bool) -> HallType {
    HallType {
        name: name.into(),
        min_cleanliness,
        needs,
        produces,
    }
}

fn box_room(
    x0: Coord,
    y0: Coord,
    z0: Coord,
    w: Coord,
    d: Coord,
    h: Coord,
    hole: Option<(Coord, Coord, Coord)>,
) -> Interior {
    let skip = |x: Coord, z: Coord| {
        hole.is_some_and(|(hx, hz, s)| (hx..hx + s).contains(&x) && (hz..hz + s).contains(&z))
    };
    Interior::from_runs((x0..x0 + w).flat_map(|x| {
        (z0..z0 + d)
            .filter(move |&z| !skip(x, z))
            .map(move |z| Run {
                x,
                z,
                lo: y0,
                hi: y0 + h - 1,
            })
    }))
}

fn strip_room(cols: usize) -> Interior {
    Interior::from_runs((0..cols as Coord).map(|x| Run {
        x,
        z: 0,
        lo: 0,
        hi: 0,
    }))
}

#[test]
fn census_evaluate_supply_air_and_yield_end_to_end() {
    let interior = box_room(0, 0, 0, 4, 4, 2, None); // 16 columns, 32 cells
    let mut provided = BTreeMap::new();
    for x in 0..4 as Coord {
        for z in 0..4 as Coord {
            provided.insert(BlockPos::new(x, -1, z), (Capability::Antistatic, 1));
        }
    }
    provided.insert(BlockPos::new(-1, 0, 0), (Capability::Filter(2), 32));
    provided.insert(BlockPos::new(0, 0, 0), (Capability::Exhaust, 1));
    provided.insert(BlockPos::new(1, 0, 0), (Capability::Climate, 8));

    let points = census(&interior, |pos| provided.get(&pos).copied());
    let spec = hall(
        "clean-line",
        99,
        vec![
            need(Capability::Antistatic, 1, Per::Columns(1)),
            need(Capability::Exhaust, 1, Per::Hall),
            need(Capability::Climate, 2, Per::Cells(10)),
        ],
        true,
    );
    let assessment = evaluate(&spec, &interior, &points, 1);
    assert_eq!(
        (assessment.size, assessment.ceiling, assessment.airflow),
        (Size::Small, FILTER_GRADES[1], 32)
    );
    assert!(assessment.missing.is_empty());

    let sealed_powered = assessment.supply(&interior, true, true);
    assert_eq!(sealed_powered.rise_milli(), 1_000);
    let mut air = Air::at(0);
    air.advance(99_000, sealed_powered);
    assert_eq!(air.percent(), 99);
    let r = Reading {
        scale: &CLEANLINESS,
        value: u32::from(air.percent()),
    };
    assert_eq!(grade(8, &[r]).map(|b| b.good), Some(8));

    let ms_to_drop = air.unpowered_ms_until_below(spec.min_cleanliness).unwrap();
    assert_eq!(ms_to_drop, 1);
    let unpowered = assessment.supply(&interior, true, false);
    let mut at_edge = air;
    at_edge.advance(ms_to_drop - 1, unpowered);
    assert!(at_edge.percent() >= spec.min_cleanliness);
    at_edge.advance(1, unpowered);
    assert!(at_edge.percent() < spec.min_cleanliness);
}

#[test]
fn incremental_census_matches_single_pass_across_budgets() {
    let empty = Interior::from_runs([]);
    assert!(Census::new(&empty).done());
    assert_eq!(
        census(&empty, |_| Some((Capability::BlastProof, 9))),
        Points::default()
    );

    let interior = box_room(0, 0, 0, 4, 3, 2, None);
    let provider = |p: BlockPos| match (p.x, p.y, p.z) {
        (0, -1, _) => Some((Capability::Antistatic, 3)),
        (-1, 0, _) => Some((Capability::Scrubbing, 2)),
        (2, 1, 1) => Some((Capability::Pressure, 4)),
        (3, 0, 2) => Some((Capability::BlastProof, 5)),
        _ => None,
    };

    let full = census(&interior, provider);
    for budget in [1_u64, 3, 7, u64::MAX] {
        let mut scan = Census::new(&interior);
        assert!(!scan.done());
        let mut found = BTreeMap::new();
        while !scan.done() {
            let seen = scan.step(&interior, budget, |pos| {
                if let Some(item) = provider(pos) {
                    found.insert(pos, item);
                }
            });
            assert!(seen > 0);
        }
        assert_eq!(found.into_values().collect::<Points>(), full);
    }
}

fn sup(powered: bool, airflow: u64, volume: u64, ceiling: u8) -> Supply {
    Supply {
        sealed: true,
        powered,
        airflow,
        volume,
        ceiling,
    }
}

#[test]
fn air_step_determinism_and_boundary_clamping() {
    assert_eq!(Air::from_units(u64::MAX).units(), 100 * ONE_POINT);
    assert_eq!(Air::at(250).percent(), 100);
    assert_eq!(sup(true, 500, 0, 99).rise_milli(), 0);
    let huge = sup(true, u64::MAX, 1, 150);
    assert_eq!(huge.rise_milli(), MAX_RISE_MILLI);

    let mut rising = Air::at(0);
    rising.advance(u64::MAX, huge);
    assert_eq!(rising.percent(), 100);
    rising.advance(u64::MAX, sup(false, u64::MAX, 1, 150));
    assert_eq!(rising.percent(), 0);

    let mut low = Air::at(DOOR_DROP_TO - 10);
    let before = low;
    low.advance(0, huge);
    assert_eq!(low, before);
    low.open_door();
    assert_eq!(low, before);
    low.breach();
    assert_eq!(low.units(), 0);

    assert_eq!(Air::at(50).unpowered_ms_until_below(0), None);
    assert_eq!(Air::at(50).unpowered_ms_until_below(51), None);
    assert_eq!(Air::at(50).unpowered_ms_until_below(50), Some(1));
    assert_eq!(Air::at(52).unpowered_ms_until_below(50), Some(2_001));

    let low_cap = sup(true, 100, 100, 80);
    let mut over = Air::at(95);
    over.advance(5_000, low_cap);
    assert_eq!(over.percent(), 90);
    over.advance(30_000, low_cap);
    assert_eq!(over.percent(), 80);

    let mut whole = Air::at(40);
    whole.advance(12_345, huge);
    let mut parts = Air::at(40);
    let chunks = [1_u64, 17, 50, 333, 1_000, 2_500, 8_444];
    assert_eq!(chunks.iter().sum::<u64>(), 12_345);
    for ms in chunks {
        parts.advance(ms, huge);
    }
    assert_eq!(parts.units(), whole.units());
}

#[test]
fn evaluate_ceiling_selection_size_tiers_and_zero_divisors() {
    let interior = box_room(0, 0, 0, 5, 5, 2, None); // 25 columns, 50 cells
    let open = hall(
        "warehouse",
        0,
        vec![
            need(Capability::BlastProof, 3, Per::Cells(0)),
            need(Capability::Pressure, 2, Per::Columns(0)),
        ],
        false,
    );
    assert_eq!(open.needs[0].required(&interior), 150);
    assert_eq!(open.needs[1].required(&interior), 50);

    let empty_eval = evaluate(&open, &interior, &Points::default(), MAX_DEPTH);
    assert_eq!((empty_eval.ceiling, empty_eval.airflow), (0, 0));
    assert!(!empty_eval
        .missing
        .iter()
        .any(|m| matches!(m, Missing::Grade { .. } | Missing::TooDeep(_))));

    let mut mixed = Points::default();
    mixed.add(Capability::Filter(1), 10);
    mixed.add(Capability::Filter(3), 20);
    assert_eq!(mixed.airflow(4), 0);
    let c1 = evaluate(&open, &interior, &mixed, 1).ceiling;
    assert_eq!(c1, FILTER_GRADES[0]);

    mixed.add(Capability::Filter(2), 30);
    let c2 = evaluate(&open, &interior, &mixed, 1).ceiling;
    assert_eq!(c2, FILTER_GRADES[1]);

    let bare = hall("shell", 0, vec![], false);
    assert_eq!(
        evaluate(&bare, &strip_room(999), &Points::default(), 1).size,
        Size::Small
    );
    assert_eq!(
        evaluate(&bare, &strip_room(1_000), &Points::default(), 1).size,
        Size::Medium
    );
    assert_eq!(
        evaluate(&bare, &strip_room(10_000), &Points::default(), 1).size,
        Size::Large
    );
}

#[test]
fn nesting_depths_boundaries_and_inner_minimum() {
    assert!(depths(&[]).is_empty());

    let outer = box_room(0, 0, 0, 10, 10, 4, Some((2, 2, 6)));
    let flush = box_room(0, 0, 2, 2, 2, 2, None);
    let empty = Interior::from_runs([]);
    let inside = box_room(3, 0, 3, 4, 4, 2, None);
    assert_eq!(depths(&[&outer, &flush, &empty, &inside]), [1, 1, 1, 2]);

    assert_eq!(inner_minimum(95, &[90, 92]), 95);
    assert_eq!(inner_minimum(80, &[94, 85]), 95);
    assert_eq!(inner_minimum(50, &[100, 99]), 100);
}

#[test]
fn far_64bit_coords_census_and_nesting() {
    let bx: Coord = 5_000_000_000;
    let bz: Coord = -5_000_000_000;
    let outer = box_room(bx, 10, bz, 12, 12, 5, Some((bx + 2, bz + 2, 8)));
    let inner = box_room(bx + 3, 10, bz + 3, 4, 4, 3, None);
    assert_eq!(depths(&[&outer, &inner]), [1, 2]);

    let floor_pos = BlockPos::new(bx + 3, 9, bz + 3);
    let wall_pos = BlockPos::new(bx + 2, 10, bz + 3);
    let points = census(&inner, |pos| match pos {
        p if p == floor_pos => Some((Capability::Antistatic, 16)),
        p if p == wall_pos => Some((Capability::Filter(3), 48)),
        _ => None,
    });
    let spec = hall(
        "far-lab",
        100,
        vec![need(Capability::Antistatic, 1, Per::Columns(1))],
        true,
    );
    let assessment = evaluate(&spec, &inner, &points, 2);
    assert_eq!((assessment.ceiling, assessment.airflow), (100, 48));
    assert!(assessment.missing.is_empty());
}
