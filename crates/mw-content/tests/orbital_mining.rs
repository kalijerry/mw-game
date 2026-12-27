//! 轨道采矿的装配链：从板材和成品火箭到八种采矿火箭，每一步的料都有来处。

use mw_content::plant_items_with;
use std::collections::BTreeSet;

/// 发射场带回来的东西，配方表里没有。
const FLOWN: [&str; 9] = [
    "clump_chart_a",
    "clump_chart_b",
    "clump_chart_c",
    "clump_chart_d",
    "ore_chunk_clump_a",
    "ore_chunk_clump_b",
    "ore_chunk_clump_c",
    "ore_chunk_clump_d",
    "vehicle_drone_used",
];

/// 本链之外的料：别处的工序或厂房产出。
const OUTSIDE: [&str; 9] = [
    "pv_cell_fine",
    "ic_g3",
    "rocket_sounding",
    "rocket_carrier",
    "ingot_tungsten",
    "plate_titanium",
    "plate_aluminum",
    "battery_pack_t2",
    "propellant_can",
];

#[test]
fn every_orbital_part_can_be_built_from_outside_goods_and_flown_returns() {
    let (items, recipes) = plant_items_with(r#"{"items": []}"#).unwrap();
    let id = |k: &str| items.id(k).unwrap_or_else(|| panic!("没有物品 {k}"));
    let mut have: BTreeSet<_> = FLOWN
        .iter()
        .chain(&OUTSIDE)
        .chain(&["ingot_titanium", "ingot_chromium"])
        .map(|k| id(k))
        .collect();
    loop {
        let before = have.len();
        for r in recipes.all() {
            let inputs = r.ingredients();
            if !inputs.is_empty() && inputs.iter().all(|s| have.contains(&s.item)) {
                have.insert(r.output.item);
            }
        }
        if have.len() == before {
            break;
        }
    }
    let made = [
        "rocket_survey",
        "drill_bit",
        "drill_bit_heavy",
        "vehicle_drone",
        "station_shuttle",
        "station_fuel",
        "vehicle_shuttle",
        "mat_thruster_alloy",
        "mat_clump_a",
        "mat_clump_b",
        "mat_clump_c",
        "mat_clump_d",
    ];
    for key in made {
        assert!(have.contains(&id(key)), "{key}");
    }
    for c in ["a", "b", "c", "d"] {
        for bit in ["", "_heavy"] {
            let key = format!("rocket_miner_{c}{bit}");
            assert!(have.contains(&id(&key)), "{key}");
        }
    }
}
