use super::*;
use mw_coord::coord;
use mw_items::{ItemRegistry, ItemStack};
use mw_mod_containers::Chest;
use mw_sites::{
    CHEST_AQUEDUCT_VAULT, CHEST_BEACON_SUPPLY, CHEST_CITADEL_TREASURY, CHEST_FISHERY_MAIN,
    DUNGEON_EXTRA_BLOCKS, EXTRA_BLOCKS, FRONTIER_PRESET, OPTIONAL_BLOCKS, WONDER_EXTRA_BLOCKS,
};
use mw_worldgen::Palette;
use std::collections::BTreeSet;
use std::sync::Arc;

fn chest_registry(keys: impl IntoIterator<Item = &'static str>) -> Arc<ItemRegistry> {
    let mut unique = BTreeSet::new();
    for key in keys {
        unique.insert(key);
    }
    unique.insert("stone");
    let items: Vec<serde_json::Value> = unique
        .into_iter()
        .map(|key| {
            serde_json::json!({
                "key": key,
                "name": key,
                "category": "material",
                "max_stack": 64
            })
        })
        .collect();
    let text = serde_json::json!({ "items": items }).to_string();
    Arc::new(ItemRegistry::from_json(&text).unwrap())
}

fn four_chest_kinds() -> [FrontierChestKind; 4] {
    [
        FrontierChestKind::Hut {
            chest_tag: CHEST_FISHERY_MAIN,
        },
        FrontierChestKind::Tower {
            chest_tag: CHEST_BEACON_SUPPLY,
        },
        FrontierChestKind::Dungeon {
            archetype: 1,
            room_tag: CHEST_AQUEDUCT_VAULT,
        },
        FrontierChestKind::Wonder {
            archetype: 0,
            room_tag: CHEST_CITADEL_TREASURY,
        },
    ]
}

fn items_for_cases(seed: i64, pos: [Coord; 3], ext: &mw_sites::SitePackExt) -> Arc<ItemRegistry> {
    let site_id = chest_site_id(seed, pos);
    let mut keys = Vec::new();
    for kind in four_chest_kinds() {
        for entry in resolve_frontier_loot(FRONTIER_PRESET, seed, site_id, kind, ext) {
            keys.push(entry.item);
        }
    }
    chest_registry(keys)
}

#[test]
fn collect_site_ids_includes_dungeon_and_optional_blocks() {
    let mut reg = Registry::new();
    Palette::register(&mut reg).unwrap();
    for &name in EXTRA_BLOCKS
        .iter()
        .chain(DUNGEON_EXTRA_BLOCKS.iter())
        .chain(WONDER_EXTRA_BLOCKS.iter())
        .chain(OPTIONAL_BLOCKS.iter())
    {
        if reg.lookup(name).is_none() {
            reg.register(BlockDef::solid(name, 1)).unwrap();
        }
    }
    let mut orig = Registry::new();
    Palette::register(&mut orig).unwrap();
    let ids = collect_site_ids(&mut orig, &reg).unwrap();
    for &name in DUNGEON_EXTRA_BLOCKS
        .iter()
        .chain(WONDER_EXTRA_BLOCKS.iter())
        .chain(OPTIONAL_BLOCKS.iter())
    {
        assert!(ids.contains_key(name), "collect_site_ids 遗漏方块 {name}");
    }
}

#[test]
fn fill_is_deterministic_across_all_four_structure_kinds() {
    let seed = 2026_i64;
    let base_pos = [coord(128), coord(64), coord(-256)];
    let ext = mw_sites::SitePackExt::default();
    let items = items_for_cases(seed, base_pos, &ext);

    for (idx, kind) in four_chest_kinds().into_iter().enumerate() {
        let mut ledger_a = LootChestLedger::default();
        let mut containers_a = Containers::new(Arc::clone(&items));
        let out_a = try_fill_loot_chest(
            FRONTIER_PRESET,
            seed,
            base_pos,
            kind,
            &ext,
            &mut ledger_a,
            &mut containers_a,
            1000 + idx as u64,
        )
        .unwrap();

        let mut ledger_b = LootChestLedger::default();
        let mut containers_b = Containers::new(Arc::clone(&items));
        let out_b = try_fill_loot_chest(
            FRONTIER_PRESET,
            seed,
            base_pos,
            kind,
            &ext,
            &mut ledger_b,
            &mut containers_b,
            2000 + idx as u64,
        )
        .unwrap();

        assert!(
            matches!(out_a, LootFillOutcome::Filled(n) if n > 0),
            "kind {kind:?} should fill non-empty loot, got {out_a:?}"
        );
        assert_eq!(out_a, out_b);
        let chest_a = containers_a.get(base_pos).unwrap();
        let chest_b = containers_b.get(base_pos).unwrap();
        assert_eq!(chest_a.keyed(), chest_b.keyed());
    }
}

#[test]
fn repeat_open_is_idempotent_even_after_emptying() {
    let seed = 42_i64;
    let pos = [
        mw_coord::from_i64(10_000_000_005).unwrap(),
        coord(72),
        mw_coord::from_i64(-10_000_000_009).unwrap(),
    ];
    let ext = mw_sites::SitePackExt::default();
    let items = items_for_cases(seed, pos, &ext);
    let kind = FrontierChestKind::Dungeon {
        archetype: 1,
        room_tag: CHEST_AQUEDUCT_VAULT,
    };

    let mut ledger = LootChestLedger::default();
    let mut containers = Containers::new(Arc::clone(&items));
    let first = try_fill_loot_chest(
        FRONTIER_PRESET,
        seed,
        pos,
        kind,
        &ext,
        &mut ledger,
        &mut containers,
        10,
    )
    .unwrap();
    assert!(matches!(first, LootFillOutcome::Filled(n) if n > 0));
    let snapshot = containers.get(pos).unwrap().keyed();

    let second = try_fill_loot_chest(
        FRONTIER_PRESET,
        seed,
        pos,
        kind,
        &ext,
        &mut ledger,
        &mut containers,
        20,
    )
    .unwrap();
    assert_eq!(second, LootFillOutcome::AlreadyFilled);
    assert_eq!(containers.get(pos).unwrap().keyed(), snapshot);

    // Emptying the chest must not allow a refill.
    let empty_slots = vec![None; CHEST_SLOTS];
    containers.set_slots(pos, empty_slots);
    let third = try_fill_loot_chest(
        FRONTIER_PRESET,
        seed,
        pos,
        kind,
        &ext,
        &mut ledger,
        &mut containers,
        30,
    )
    .unwrap();
    assert_eq!(third, LootFillOutcome::AlreadyFilled);
    assert!(containers
        .get(pos)
        .unwrap()
        .slots()
        .iter()
        .all(Option::is_none));
}

#[test]
fn does_not_overwrite_existing_items_and_marks_ledger() {
    let seed = 99_i64;
    let pos = [coord(32), coord(48), coord(64)];
    let ext = mw_sites::SitePackExt::default();
    let items = items_for_cases(seed, pos, &ext);
    let stone_id = items.id("stone").unwrap();

    let mut containers = Containers::new(Arc::clone(&items));
    let mut chest = Chest::new(CHEST_SLOTS, Arc::clone(&items));
    chest.set_slot(0, Some(ItemStack::new(stone_id, 7)));
    containers.insert(pos, chest);
    let before = containers.get(pos).unwrap().keyed();

    let mut ledger = LootChestLedger::default();
    let out = try_fill_loot_chest(
        FRONTIER_PRESET,
        seed,
        pos,
        FrontierChestKind::Hut {
            chest_tag: CHEST_FISHERY_MAIN,
        },
        &ext,
        &mut ledger,
        &mut containers,
        50,
    )
    .unwrap();
    assert_eq!(out, LootFillOutcome::AlreadyOccupied);
    assert!(ledger.is_filled(pos));
    assert_eq!(containers.get(pos).unwrap().keyed(), before);
}

#[test]
fn non_frontier_preset_leaves_chest_empty_and_marks_ledger() {
    let seed = 7_i64;
    let pos = [coord(1), coord(2), coord(3)];
    let ext = mw_sites::SitePackExt::default();
    let items = chest_registry([]);
    let mut ledger = LootChestLedger::default();
    let mut containers = Containers::new(items);

    let out = try_fill_loot_chest(
        "default",
        seed,
        pos,
        FrontierChestKind::Tower {
            chest_tag: CHEST_BEACON_SUPPLY,
        },
        &ext,
        &mut ledger,
        &mut containers,
        10,
    )
    .unwrap();
    assert_eq!(out, LootFillOutcome::EmptyLoot);
    assert!(ledger.is_filled(pos));
    assert!(containers.get(pos).is_none());
}
