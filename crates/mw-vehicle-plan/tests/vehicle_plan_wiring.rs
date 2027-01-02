use std::collections::{BTreeMap, BTreeSet};

use mw_vehicle_plan::{item_of, plan, plan_of, Cell, Plan, CORE, PLANS};

const PLANK: &str = "base:planks";
const IRON: &str = "base:iron_block";
const GLASS: &str = "base:glass";
const ENVELOPE: &str = "base:vehicle_envelope";
const ENGINE: &str = "base:vehicle_engine";
const WHEEL: &str = "base:vehicle_wheel";
const PROPELLER: &str = "base:vehicle_propeller";
const WING: &str = "base:vehicle_wing";
const FIN: &str = "base:vehicle_fin";
const BURNER: &str = "base:vehicle_burner";
const GYRO: &str = "base:vehicle_gyro";
const HATCH: &str = "base:vehicle_hatch";
const BALLAST: &str = "base:vehicle_ballast";
const PUMP: &str = "base:vehicle_pump";

const KNOWN_BLOCKS: &[&str] = &[
    CORE, PLANK, IRON, GLASS, ENVELOPE, ENGINE, WHEEL, PROPELLER, WING, FIN, BURNER, GYRO, HATCH,
    BALLAST, PUMP,
];

fn cell_map(p: &Plan) -> BTreeMap<Cell, &'static str> {
    p.cells().collect()
}

fn neighbor_offsets() -> impl Iterator<Item = Cell> {
    (-1..=1).flat_map(|dx| (-1..=1).flat_map(move |dy| (-1..=1).map(move |dz| [dx, dy, dz])))
}

#[test]
fn plans_catalog_is_unique_and_resolvable() {
    let mut seen = BTreeSet::new();
    for id in PLANS {
        assert!(!id.is_empty(), "plan id must not be empty");
        assert!(seen.insert(id), "duplicate plan id: {id}");
        assert!(plan(id).is_some(), "missing plan for id: {id}");
    }

    let invalid = [
        "",
        "CAR",
        "car ",
        " car",
        "unknown",
        "cart",
        "vehicle_kit_car",
    ];
    for id in invalid {
        assert_eq!(plan(id), None, "unexpected plan for {id:?}");
    }
}

#[test]
fn item_key_round_trip_and_rejection() {
    let mut items = BTreeSet::new();
    for id in PLANS {
        let key = item_of(id);
        assert!(key.starts_with("vehicle_kit_"), "bad key prefix: {key}");
        assert!(items.insert(key.clone()), "duplicate item key: {key}");
        assert_eq!(plan_of(&key), Some(id));
    }

    let invalid = [
        "",
        "vehicle_kit_",
        "vehicle_kit_CAR",
        "vehicle_kit_unknown",
        "vehicle_kit_car ",
        "car",
        "kit_car",
        "base:vehicle_kit_car",
    ];
    for key in invalid {
        assert_eq!(plan_of(key), None, "unexpected plan_of({key:?})");
    }
}

#[test]
fn default_plan_is_empty_and_safe() {
    let empty = Plan::default();
    assert_eq!(empty.cells().count(), 0);
    assert!(empty.parts().is_empty());
    assert_eq!(empty.core(), [0, 0, 0]);
}

#[test]
fn every_plan_is_deterministic_grounded_with_valid_parts() {
    let known: BTreeSet<&str> = KNOWN_BLOCKS.iter().copied().collect();

    for id in PLANS {
        let first = plan(id).unwrap();
        let second = plan(id).unwrap();
        assert_eq!(first, second, "{id} plan must be deterministic");

        let first_cells: Vec<_> = first.cells().collect();
        let second_cells: Vec<_> = second.cells().collect();
        assert_eq!(first_cells, second_cells, "{id} cell order");
        assert!(!first_cells.is_empty(), "{id} plan must not be empty");

        let min_y = first_cells.iter().map(|(c, _)| c[1]).min().unwrap();
        assert_eq!(min_y, 0, "{id} must be grounded at y = 0");

        let parts = first.parts();
        assert_eq!(parts, second.parts(), "{id} parts must be deterministic");
        assert_eq!(parts.get(CORE).copied(), Some(1), "{id} must have one core");

        let core = first.core();
        assert_eq!(core, second.core(), "{id} core must be deterministic");
        let map = cell_map(&first);
        assert_eq!(map.get(&core).copied(), Some(CORE), "{id} core cell");

        let mut total = 0u64;
        for (block, count) in &parts {
            assert!(*count > 0, "{id} part count must be positive for {block}");
            assert!(known.contains(block), "{id} uses unexpected block: {block}");
            total += u64::from(*count);
        }
        assert_eq!(total, first_cells.len() as u64, "{id} part sum");
    }
}

#[test]
fn every_plan_is_bilaterally_symmetric_and_strictly_ordered() {
    for id in PLANS {
        let p = plan(id).unwrap();
        let map = cell_map(&p);
        let mut prev: Option<Cell> = None;

        for (cell, name) in p.cells() {
            if let Some(last) = prev {
                assert!(cell > last, "{id} cells must be strictly ordered");
            }
            prev = Some(cell);

            let mirrored = [-cell[0], cell[1], cell[2]];
            assert_eq!(
                map.get(&mirrored).copied(),
                Some(name),
                "{id} cell {cell:?} missing symmetric counterpart"
            );
        }
    }
}

#[test]
fn every_plan_is_connected_to_core() {
    for id in PLANS {
        let p = plan(id).unwrap();
        let map = cell_map(&p);
        let core = p.core();
        let mut visited = BTreeSet::from([core]);
        let mut stack = vec![core];

        while let Some(at) = stack.pop() {
            let at_is_envelope = map.get(&at) == Some(&ENVELOPE);
            for offset in neighbor_offsets() {
                let step = offset.iter().filter(|d| **d != 0).count();
                if step == 0 || step > 2 {
                    continue;
                }
                let next = [at[0] + offset[0], at[1] + offset[1], at[2] + offset[2]];
                let Some(next_block) = map.get(&next) else {
                    continue;
                };
                let joined = step == 1 || (step == 2 && at_is_envelope && *next_block == ENVELOPE);
                if joined && visited.insert(next) {
                    stack.push(next);
                }
            }
        }

        assert_eq!(visited.len(), map.len(), "{id} has disconnected cells");
    }
}

#[test]
fn plans_contain_expected_domain_parts() {
    let count = |p: &Plan, block: &str| p.parts().get(block).copied().unwrap_or(0);
    for id in ["car", "truck", "digger"] {
        let p = plan(id).unwrap();
        assert!(count(&p, WHEEL) >= 4 && count(&p, ENGINE) >= 1, "{id}");
        for forbidden in [ENVELOPE, WING, BURNER] {
            assert_eq!(count(&p, forbidden), 0, "{id} forbids {forbidden}");
        }
    }

    let boat = plan("boat").unwrap();
    for required in [PROPELLER, FIN, ENGINE] {
        assert!(count(&boat, required) >= 1, "boat needs {required}");
    }
    for forbidden in [WHEEL, WING, ENVELOPE] {
        assert_eq!(count(&boat, forbidden), 0, "boat forbids {forbidden}");
    }

    let airship = plan("airship").unwrap();
    for required in [ENVELOPE, BURNER, PROPELLER, FIN, ENGINE] {
        assert!(count(&airship, required) >= 1, "airship needs {required}");
    }
    for forbidden in [WING, WHEEL, GYRO] {
        assert_eq!(count(&airship, forbidden), 0, "airship forbids {forbidden}");
    }

    let plane = plan("plane").unwrap();
    for required in [WING, PROPELLER, FIN, GYRO, ENGINE] {
        assert!(count(&plane, required) >= 1, "plane needs {required}");
    }
    assert_eq!(count(&plane, WHEEL), 3);
    for forbidden in [ENVELOPE, BURNER] {
        assert_eq!(count(&plane, forbidden), 0, "plane forbids {forbidden}");
    }
}

#[test]
fn wheel_layouts_sit_on_ground_layer() {
    let wheels_of = |p: &Plan| -> Vec<Cell> {
        p.cells()
            .filter_map(|(c, n)| (n == WHEEL).then_some(c))
            .collect()
    };

    for (id, expected) in [("car", 4), ("truck", 6), ("digger", 6)] {
        let wheels = wheels_of(&plan(id).unwrap());
        assert_eq!(wheels.len(), expected, "{id} wheel count");
        assert!(wheels.iter().all(|w| w[1] == 0 && w[0] != 0), "{id}");
    }

    let plane = plan("plane").unwrap();
    let core = plane.core();
    let wheels = wheels_of(&plane);
    assert_eq!(wheels.len(), 3, "plane tricycle gear");
    assert!(wheels.iter().all(|w| w[1] == 0), "plane wheels grounded");
    let nose = wheels
        .iter()
        .filter(|w| w[0] == 0 && w[2] < core[2])
        .count();
    let mains = wheels.iter().filter(|w| w[0] != 0).count();
    assert_eq!((nose, mains), (1, 2));
}

#[test]
fn airship_envelope_is_hollow_shell_above_gondola() {
    let airship = plan("airship").unwrap();
    let map = cell_map(&airship);
    let core = airship.core();
    let faces = [
        [1, 0, 0],
        [-1, 0, 0],
        [0, 1, 0],
        [0, -1, 0],
        [0, 0, 1],
        [0, 0, -1],
    ];

    let mut count = 0usize;
    for (cell, block) in airship.cells() {
        if block != ENVELOPE {
            continue;
        }
        count += 1;
        assert!(cell[1] > core[1], "envelope {cell:?} must sit above core");
        let surrounded = faces
            .iter()
            .all(|d| map.get(&[cell[0] + d[0], cell[1] + d[1], cell[2] + d[2]]) == Some(&ENVELOPE));
        assert!(!surrounded, "envelope {cell:?} must be on outer shell");
    }
    assert!(count > 0);
}

#[test]
fn all_plans_are_pairwise_distinct() {
    let plans: Vec<Plan> = PLANS.iter().map(|id| plan(id).unwrap()).collect();
    for i in 0..plans.len() {
        for j in (i + 1)..plans.len() {
            assert_ne!(
                plans[i], plans[j],
                "plans {} and {} must differ",
                PLANS[i], PLANS[j]
            );
        }
    }
}
