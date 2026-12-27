//! 宝库材料沿装配配方逐步解锁。奖励台来自电路交互，不能直接合成。
use std::collections::BTreeSet;

#[test]
fn assemble_puzzles_and_display_the_prize() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let id = |k: &str| items.id(k).unwrap_or_else(|| panic!("缺少 {k}"));
    let mut have: BTreeSet<_> = [
        "stone",
        "iron_plate",
        "copper_plate",
        "glass",
        "wire",
        "iron_ingot",
        "circuit",
    ]
    .into_iter()
    .map(id)
    .collect();
    for key in [
        "vault_wall",
        "vault_floor",
        "vault_ceiling",
        "vault_board_border",
        "vault_lamp",
        "vault_board_sequence",
        "vault_board_sweep",
        "vault_board_sudoku",
        "vault_board_circuit",
        "vault_source",
        "vault_wire_straight",
        "vault_wire_corner",
        "vault_wire_tee",
        "vault_wire_cross",
        "trophy_plinth",
        "trophy_plaque",
    ] {
        if key == "trophy_plinth" {
            assert!(recipes.makers(id("vault_pedestal")).is_empty());
            have.insert(id("vault_pedestal"));
        }
        let r = recipes
            .all()
            .iter()
            .find(|r| r.output.item == id(key) && r.station == "assembler")
            .unwrap_or_else(|| panic!("装配机缺少 {key}"));
        assert!(!r.ingredients().is_empty());
        assert!(
            r.ingredients().iter().all(|s| have.contains(&s.item)),
            "{key} 缺料"
        );
        have.insert(id(key));
    }
}

#[test]
fn retired_stations_keep_world_blocks_but_have_no_inventory_entry() {
    use mw_world::{BlockRegistry, Registry};
    let (items, _) = mw_content::default_items().unwrap();
    let mut reg = Registry::new();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    for key in [
        "quest_submit_station",
        "quest_observe_station",
        "notice_board",
        "pattern_chest",
        "exchange_machine",
        "vault_room_sequence",
        "vault_room_circuit",
        "vault_room_sweep",
    ] {
        assert!(items.id(key).is_none());
        assert!(reg.lookup(&format!("base:{key}")).is_some());
    }
    for key in mw_content::retired_keys()
        .filter(|k| k.starts_with("trophy_") || k.starts_with("reward_bag_"))
    {
        assert!(items.id(&key).is_none());
    }
}
