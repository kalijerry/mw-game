//! `goals_factory` 单元测试。

use super::*;
use std::collections::BTreeSet;

#[test]
fn covers_all_eight_eras_and_ends_with_victory_goal() {
    let mut eras = Vec::new();
    for g in FACTORY_GOALS {
        if eras.last() != Some(&g.era) {
            eras.push(g.era);
        }
    }
    assert_eq!(eras.len(), FACTORY_ERA_COUNT);
    assert_eq!(
        eras,
        vec!["石器", "青铜", "铁器", "蒸汽", "电气", "信息", "智能", "超越"]
    );
    let last = FACTORY_GOALS.last().expect("non-empty goals");
    assert_eq!(last.name, FACTORY_ENDGAME_GOAL);
    assert!(last.items.contains(&("warp_gate_core", 1)));
    assert!(last.items.contains(&("star_core_fuel", 10)));
}

#[test]
fn far_voyage_dispatch_and_endgame_rigs_align() {
    assert!(needs_factory_vault_order("信息", FACTORY_VAULT_ORDER_GOAL));
    assert!(!needs_factory_vault_order("电气", FACTORY_VAULT_ORDER_GOAL));
    assert!(!needs_factory_vault_order("信息", "四档机壳"));
    assert!(FACTORY_GOALS
        .iter()
        .any(|g| g.era == "信息" && g.name == FACTORY_VAULT_ORDER_GOAL));

    assert!(needs_far_voyage("智能", FACTORY_FAR_VOYAGE_GOAL));
    assert!(!needs_far_voyage("石器", "工作台"));
    assert!(!needs_far_voyage("超越", FACTORY_ENDGAME_GOAL));

    assert!(era_rig_stations("石器").is_empty());
    let stations = era_rig_stations("智能");
    assert_eq!(stations, era_rig_stations("超越"));
    for &station in stations {
        assert!(crate::rigs::is_rig_station(station), "{station}");
    }
}

#[test]
fn electric_milestones_cover_key_chains_and_are_unique() {
    let electric: Vec<_> = FACTORY_GOALS.iter().filter(|g| g.era == "电气").collect();
    let mut names = BTreeSet::new();
    let mut items = BTreeSet::new();
    for g in &electric {
        assert!(names.insert(g.name), "duplicate electric goal: {}", g.name);
        assert!(!g.items.is_empty(), "empty items in {}", g.name);
        assert!(g.minutes > 0, "zero minutes in {}", g.name);
        for &(item, count) in g.items {
            assert!(count > 0, "zero count for {item} in {}", g.name);
            items.insert(item);
        }
    }

    // 关键环节覆盖：电网分档/变压器/发电机、铝与电解链、石油与化工起步、不锈钢、真空管
    for required in [
        "generator",
        "cable_cutter",
        "cable_t1",
        "cable_t2",
        "cable_t3",
        "cable_t4",
        "generator_t2",
        "gas_generator_t2",
        "transformer_t3",
        "battery",
        "battery_t2",
        "electrolyzer_t3",
        "ore_bauxite",
        "alumina",
        "anode_block",
        "ingot_aluminum",
        "plate_aluminum",
        "wire_aluminum",
        "tube_aluminum",
        "powder_sulfur",
        "lubricating_grease",
        "raw_rubber",
        "plate_rubber",
        "part_seal_ring",
        "ingot_stainless",
        "vacuum_tube",
    ] {
        assert!(
            items.contains(required),
            "missing electric item: {required}"
        );
    }

    // 顺序约束：二档电缆、三档电缆与三档变压器排在电解机前；铝链依次递增
    let pos = |name: &str| {
        electric
            .iter()
            .position(|g| g.name == name)
            .unwrap_or_else(|| panic!("missing goal {name}"))
    };
    assert!(pos("二档电缆") < pos("三档电缆"));
    assert!(pos("三档电缆") < pos("三档变压器"));
    assert!(pos("三档变压器") < pos("电解机"));
    assert!(pos("铝土矿") < pos("氧化铝"));
    assert!(pos("氧化铝") < pos("铝锭"));
    assert!(pos("阳极块") < pos("铝锭"));
    assert!(pos("铝锭") < pos("铝板"));
    assert!(pos("生胶") < pos("橡胶板"));
}
