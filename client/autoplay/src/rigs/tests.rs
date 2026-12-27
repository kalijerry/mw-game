use super::*;
use std::collections::{BTreeSet, VecDeque};

fn manhattan(a: BlockPos, b: BlockPos) -> Coord {
    (a.x - b.x).abs() + (a.y - b.y).abs() + (a.z - b.z).abs()
}

fn is_connected_with_origin(origin: BlockPos, positions: &[BlockPos]) -> bool {
    let mut nodes = BTreeSet::new();
    nodes.insert(origin);
    for &p in positions {
        nodes.insert(p);
    }
    let mut seen = BTreeSet::new();
    let mut queue = VecDeque::new();
    seen.insert(origin);
    queue.push_back(origin);
    while let Some(cur) = queue.pop_front() {
        for &cand in &nodes {
            if !seen.contains(&cand) && manhattan(cur, cand) == 1 {
                seen.insert(cand);
                queue.push_back(cand);
            }
        }
    }
    seen.len() == nodes.len()
}

#[test]
fn all_26_specs_plan_without_overlap_and_stay_connected() {
    assert_eq!(RIG_SPECS.len(), 26);
    let origins = [
        BlockPos::new(0, 64, 0),
        BlockPos::new(1_000_000_000_000, -40, -2_000_000_000_000),
    ];
    for origin in origins {
        for spec in RIG_SPECS {
            let plan = plan_rig_layout(spec.station, origin).expect("spec must plan");
            assert_eq!(plan.len(), spec.modules.len(), "{}", spec.station);
            let mut used = BTreeSet::new();
            used.insert(origin);
            let mut coords = Vec::with_capacity(plan.len());
            for p in &plan {
                assert!(
                    used.insert(p.pos),
                    "{} overlapped at {:?}",
                    spec.station,
                    p.pos
                );
                coords.push(p.pos);
            }
            assert!(
                is_connected_with_origin(origin, &coords),
                "{} layout disconnected",
                spec.station
            );
        }
    }
}

#[test]
fn covers_key_stations_and_grid_rule() {
    for key in [
        "assembler_t5",
        "assembler_t6",
        "assembler_t7",
        "dense_compressor",
        "star_fuel_synthesizer",
        "bulk_drill_t1",
        "bulk_drill_t2",
        "bulk_drill_t3",
        "transformer_t5",
        "transformer_t6",
        "transformer_t7",
    ] {
        assert!(is_rig_station(key), "{key}");
        assert!(is_rig_station(&format!("base:{key}")), "base:{key}");
    }
    for tx in ["transformer_t5", "transformer_t6", "transformer_t7"] {
        assert!(is_grid_station(tx), "{tx}");
        assert!(!required_module_keys(tx).contains(&"plant_power"));
    }
    assert!(required_module_keys("star_fuel_synthesizer").contains(&"ring_injector"));
    assert!(required_module_keys("star_fuel_synthesizer").contains(&"fuel_canner"));
    assert!(required_module_keys("dense_compressor").contains(&"press_pump"));
    assert!(required_module_keys("dense_compressor").contains(&"seed_loader"));
    assert!(required_module_keys("bulk_drill_t3").contains(&"drill_power"));
    assert!(required_module_keys("bulk_drill_t3").contains(&"drill_shaker"));
    assert!(!is_rig_station("assembler_t1"));
    assert!(plan_rig_layout("furnace", BlockPos::new(0, 64, 0)).is_none());
}

#[test]
fn vault_helpers_and_cluster_layout_are_valid() {
    for name in VAULT_BASE_STATIONS {
        assert!(is_vault_station(name), "{name}");
        assert!(is_vault_station(&format!("base:{name}")), "base:{name}");
    }
    assert!(is_vault_terminal("base:vault_term"));
    assert!(is_vault_terminal("vault_term_craft"));
    assert!(is_vault_terminal("vault_wireless_point"));
    assert!(!is_vault_terminal("vault_rack"));
    assert!(is_vault_rack("base:vault_rack"));
    assert!(!is_vault_station("base:furnace"));

    let origin = BlockPos::new(-5_000_000_000, 72, 9_000_000_000);
    let cluster = vault_cluster_layout(origin);
    assert_eq!(cluster.len(), 3);
    let unique: BTreeSet<BlockPos> = cluster.iter().map(|(_, p)| *p).collect();
    assert_eq!(unique.len(), 3);
    let others: Vec<BlockPos> = cluster.iter().skip(1).map(|(_, p)| *p).collect();
    assert!(is_connected_with_origin(origin, &others));
}

#[test]
fn strip_ns_keeps_the_key_of_facing_variants() {
    assert_eq!(strip_ns("base:bed_head:south"), "bed_head");
    assert_eq!(strip_ns("base:generator:east"), "generator");
    assert_eq!(strip_ns("base:campfire"), "campfire");
    assert_eq!(strip_ns("bed"), "bed");
}
