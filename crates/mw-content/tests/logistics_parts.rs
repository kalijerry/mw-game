//! 物流件（#4868）：主件做得出也用得上，封闭和宽口管从标准管做到成品，删掉的键不再登记。

use mw_items::{ItemId, ItemRegistry, RecipeRegistry};

const PARTS: [&str; 13] = [
    "part_seal_ring",
    "part_spring",
    "part_extract_head",
    "part_valve",
    "part_drawer_slide",
    "part_convert_core",
    "part_mesh",
    "part_vacuum_fan",
    "part_blast_plate",
    "part_route_chip",
    "part_cover_core_t0",
    "part_pump_core_t0",
    "part_big_cell_core",
];

fn id(items: &ItemRegistry, key: &str) -> ItemId {
    items.id(key).unwrap_or_else(|| panic!("没有物品 {key}"))
}

/// 做 `out` 的配方里用到了 `input`。
fn made_from(recipes: &RecipeRegistry, out: ItemId, input: ItemId) -> bool {
    recipes
        .all()
        .iter()
        .any(|r| r.output.item == out && r.ingredients().iter().any(|s| s.item == input))
}

#[test]
fn every_part_is_crafted_and_consumed() {
    let (items, recipes) = mw_content::default_items().unwrap();
    for key in PARTS {
        let part = id(&items, key);
        assert!(
            recipes.all().iter().any(|r| r.output.item == part),
            "{key} 没有配方"
        );
        let used = recipes
            .all()
            .iter()
            .any(|r| r.ingredients().iter().any(|s| s.item == part));
        assert!(used, "{key} 没有去处");
    }
}

#[test]
fn sealed_and_wide_pipes_build_on_the_same_tier() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let ring = id(&items, "part_seal_ring");
    for t in 0..8 {
        let plain = if t == 0 {
            "pipe".to_owned()
        } else {
            format!("pipe_t{t}")
        };
        let plain = id(&items, &plain);
        let sealed = id(&items, &format!("pipe_sealed_t{t}"));
        let wide = id(&items, &format!("pipe_wide_t{t}"));
        let both = id(&items, &format!("pipe_wide_sealed_t{t}"));
        assert!(made_from(&recipes, sealed, plain) && made_from(&recipes, sealed, ring));
        assert!(made_from(&recipes, wide, plain));
        assert!(made_from(&recipes, both, wide) && made_from(&recipes, both, ring));
    }
}

#[test]
fn merged_items_are_gone() {
    let (items, _) = mw_content::default_items().unwrap();
    for key in [
        "part_cover_core_t1",
        "part_chest_frame_t0",
        "vault_upgrade_t0",
        "chest_upgrade_t0",
        "barrel_expander",
    ] {
        assert!(items.id(key).is_none(), "{key} 应已删除");
    }
}

#[test]
fn every_live_cover_can_be_built_from_world_materials() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let have = mw_content::survival::reachable(&items, &recipes, |_| true).unwrap();
    for key in [
        "cover_push_t0",
        "cover_pump_t0",
        "cover_meter",
        "cover_signal",
        "cover_switch",
        "cover_readout",
    ] {
        assert!(have.contains(key), "无法制作 {key}");
    }
}

#[test]
fn legacy_fittings_keep_world_blocks_without_placement_items() {
    use mw_world::{BlockRegistry, Registry};

    let (items, _) = mw_content::default_items().unwrap();
    let mut reg = Registry::new();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    for key in ["dispatch_relay", "longhaul_pipe_item", "cosmetic_frame"] {
        assert!(reg.lookup(&format!("base:{key}")).is_some());
        assert!(items.id(key).is_none());
    }
}
