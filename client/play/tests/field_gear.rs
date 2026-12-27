//! 从世界材料、动物掉落和已有的加工件走到成品，穿戴后检查实际效果。
#![cfg(feature = "factory")]

use mw_items::{ItemStack, PlayerInv};

#[test]
fn field_kits_and_tower_are_reachable() {
    let (items, recipes) = mw_play::default_items().unwrap();
    let raw = [
        "stone",
        "fiber",
        "rope",
        "stick",
        "cloth",
        "fat",
        "antler",
        "glass",
        "resin",
        "pipe",
        "iron_plate",
        "iron_rod",
        "gear",
        "wire",
        "circuit",
        "plate_titanium",
        "plate_aluminum",
        "rod_titanium",
        "plate_tungsten",
    ];
    let have = mw_content::survival::reachable_from(&items, &recipes, raw, |_| true).unwrap();
    for key in [
        "area_upgrade_blank",
        "area_upgrade_saving",
        "area_upgrade_rate",
        "precision_kit",
        "turret_upgrade_range",
        "turret_upgrade_efficiency",
        "turret_power_expander",
        "guard_turret_t3",
        "chitin",
        "membrane",
        "wool",
        "field_bedroll",
        "pack_hose",
        "holo_glasses",
        "wand_wood",
        "suit_battery_t3",
        "suit_drill_t3",
        "nano_vial",
        "suit_medkit_t4",
        "suit_shield_chest_t4",
    ] {
        assert!(have.contains(key), "缺少制作路径 {key}");
    }
}

#[test]
fn powered_chest_needs_a_battery_and_retains_parts_when_removed() {
    let (reg, _) = mw_play::default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&reg);
    let stack = |key| ItemStack::new(reg.id(key).unwrap(), 1);
    inv.cursor.0 = Some(stack("suit_shield_chest_t4"));
    inv.click_armor(&reg, 1);
    inv.cursor.0 = Some(stack("suit_drill_t3"));
    inv.click_armor(&reg, 1);
    assert!(inv.cursor.0.is_some());
    for key in ["suit_battery_t3", "suit_drill_t3", "suit_medkit_t4"] {
        inv.cursor.0 = Some(stack(key));
        inv.click_armor(&reg, 1);
        assert!(inv.cursor.0.is_none(), "{key}");
    }
    let active = inv.loadout(&reg);
    assert!(active.shielded() && active.nourished());
    assert_eq!(active.dig_efficiency(100), 130);
    inv.click_armor(&reg, 1);
    assert!(!inv.loadout(&reg).shielded());
    assert_eq!(reg.work_modules(inv.cursor.0.unwrap()).len(), 3);
    inv.off.set(0, Some(stack("field_bedroll")));
    assert_eq!(inv.loadout(&reg).fall_damage(10), 5);
    inv.off.set(0, Some(stack("holo_glasses")));
    assert_eq!(inv.loadout(&reg).reach_bonus(), 1);
    inv.off.set(0, Some(stack("pack_hose")));
    assert_eq!(inv.loadout(&reg).breath_ms(1000), 1000);
    inv.back.set(0, Some(stack("pack_expedition")));
    assert_eq!(inv.loadout(&reg).breath_ms(1000), 3000);
}
