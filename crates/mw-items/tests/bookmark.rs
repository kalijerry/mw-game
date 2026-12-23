//! 收藏仓库、配方组与导入导出方案的确定性序列化、边界钳制、迁移与容错测试。

use mw_items::{
    BookmarkEntry, BookmarkError, BookmarkStore, GroupMode, ItemRegistry, PresetError, RecipeGroup,
    RecipeGroupPreset, RecipeRegistry, BOOKMARK_STORE_VERSION, MAX_BATCH_MULTIPLIER,
    MAX_PRESET_BYTES, MAX_PRESET_ENTRIES, MAX_SEARCH_HISTORY,
};
use std::collections::BTreeMap;

fn sample_registries() -> (ItemRegistry, RecipeRegistry) {
    let items_json = r#"{
        "items": [
            {"key": "iron_ingot", "name": "iron_ingot", "category": "material"},
            {"key": "gear", "name": "gear", "category": "material"},
            {"key": "copper_ingot", "name": "copper_ingot", "category": "material"}
        ]
    }"#;
    let recipes_json = r#"{
        "recipes": [
            {
                "id": "gear_hand",
                "station": "hand",
                "shapeless": ["iron_ingot", "iron_ingot"],
                "output": {"item": "gear", "count": 1}
            }
        ]
    }"#;
    let items = ItemRegistry::from_json(items_json).unwrap();
    let recipes = RecipeRegistry::from_json(&items, recipes_json).unwrap();
    (items, recipes)
}

#[test]
fn bookmark_store_round_trip_is_byte_deterministic() {
    let mut a = BookmarkStore::new();
    let g1 = a.create_group("line-alpha", GroupMode::ChainMode);
    let mut pins_a = BTreeMap::new();
    pins_a.insert(2, "copper_ingot".into());
    pins_a.insert(0, "iron_ingot".into());
    a.add_saved_recipe(Some(&g1), "gear_hand", "gear", 4, pins_a);
    a.toggle_item(Some(&g1), "iron_ingot");
    a.set_preferred("gear", "gear_hand");
    a.set_preferred("copper_ingot", "smelt_copper");
    a.push_search_history("iron");

    let mut b = BookmarkStore::new();
    let g2 = b.create_group("line-alpha", GroupMode::ChainMode);
    let mut pins_b = BTreeMap::new();
    pins_b.insert(0, "iron_ingot".into());
    pins_b.insert(2, "copper_ingot".into());
    b.add_saved_recipe(Some(&g2), "gear_hand", "gear", 4, pins_b);
    b.toggle_item(Some(&g2), "iron_ingot");
    // 故意按相反顺序写入首选配方，BTreeMap 必须产出相同字节。
    b.set_preferred("copper_ingot", "smelt_copper");
    b.set_preferred("gear", "gear_hand");
    b.push_search_history("iron");

    let json_a = a.to_json();
    let json_b = b.to_json();
    assert_eq!(json_a, json_b);
    assert_eq!(BookmarkStore::from_json(&json_a).unwrap(), a);
}

#[test]
fn multiplier_and_target_counts_clamp_and_bad_versions_fail() {
    let mut store = BookmarkStore::new();
    let gid = store.create_group("clamp-test", GroupMode::ListMode);
    assert!(store.scale_group_count(&gid, 0));
    assert_eq!(store.group(&gid).unwrap().batch_multiplier, 1);
    assert!(store.scale_group_count(&gid, u32::MAX));
    assert_eq!(
        store.group(&gid).unwrap().batch_multiplier,
        MAX_BATCH_MULTIPLIER
    );
    assert!(!store.scale_group_count("missing", 5));

    let raw = r#"{
        "version": 1,
        "groups": [{
            "id": "g1",
            "name": "g1",
            "mode": "chain_mode",
            "batch_multiplier": 0,
            "entries": [
                {"kind": "pinned_item", "item_key": "gear", "target_count": 0},
                {"kind": "saved_recipe", "recipe_id": "gear_hand", "output_key": "gear", "target_count": 0}
            ]
        }]
    }"#;
    let parsed = BookmarkStore::from_json(raw).unwrap();
    assert_eq!(parsed.groups[0].batch_multiplier, 1);
    for entry in &parsed.groups[0].entries {
        match entry {
            BookmarkEntry::PinnedItem { target_count, .. }
            | BookmarkEntry::SavedRecipe { target_count, .. } => assert_eq!(*target_count, 1),
        }
    }

    let wrong_ver = r#"{"version": 99, "groups": []}"#;
    assert_eq!(
        BookmarkStore::from_json(wrong_ver),
        Err(BookmarkError::UnsupportedVersion {
            found: 99,
            expected: BOOKMARK_STORE_VERSION
        })
    );
}

#[test]
fn crud_move_entry_and_bounded_search_history_work() {
    let mut store = BookmarkStore::new();
    assert!(store.toggle_item(None, "iron_ingot"));
    assert!(store.toggle_item(None, "gear"));
    assert!(!store.toggle_item(None, "iron_ingot"));
    assert_eq!(store.legacy_item_keys(), vec!["gear".to_string()]);

    // 即使已有 default 组，显式传入不存在的 custom_id 也应创建对应分组。
    assert!(store.toggle_item(Some("custom"), "copper_ingot"));
    assert!(store.group("custom").is_some());
    assert!(store.remove_group("custom"));

    let chain_id = store.create_group("chain", GroupMode::ChainMode);
    let default_id = store.groups[0].id.clone();
    assert!(store.move_entry(&default_id, 0, &chain_id, 10));
    assert!(store.group(&default_id).unwrap().entries.is_empty());
    assert_eq!(store.group(&chain_id).unwrap().entries.len(), 1);
    assert!(store.remove_group(&default_id));
    assert!(!store.remove_group(&default_id));

    for i in 0..(MAX_SEARCH_HISTORY + 8) {
        store.push_search_history(&format!("q-{i}"));
    }
    assert_eq!(store.search_history.len(), MAX_SEARCH_HISTORY);
    assert_eq!(
        store.search_history[0],
        format!("q-{}", MAX_SEARCH_HISTORY + 7)
    );
    store.push_search_history("q-10");
    assert_eq!(store.search_history[0], "q-10");
    assert_eq!(store.search_history.len(), MAX_SEARCH_HISTORY);
}

#[test]
fn migrate_legacy_keys_deduplicates_skips_blank_and_is_idempotent() {
    let legacy = vec![
        "iron_ingot".into(),
        " ".into(),
        "gear".into(),
        "iron_ingot".into(),
    ];
    let first = BookmarkStore::migrate_legacy_keys(&legacy);
    assert_eq!(first.groups.len(), 1);
    assert_eq!(first.groups[0].mode, GroupMode::ListMode);
    assert_eq!(first.legacy_item_keys(), vec!["iron_ingot", "gear"]);

    let second = BookmarkStore::migrate_legacy_keys(&first.legacy_item_keys());
    assert_eq!(first, second);
    assert!(BookmarkStore::migrate_legacy_keys(&[]).is_empty());
}

#[test]
fn preset_tolerates_unknown_keys_and_enforces_limits() {
    let (items, recipes) = sample_registries();
    let mut group = RecipeGroup::new("g-1", "iron-line", GroupMode::ChainMode);
    group.batch_multiplier = 0;
    let mut pins = BTreeMap::new();
    pins.insert(0, "iron_ingot".into());
    pins.insert(1, "mod:unknown_plate".into());
    group.entries.push(BookmarkEntry::PinnedItem {
        item_key: "gear".into(),
        target_count: 2,
    });
    group.entries.push(BookmarkEntry::PinnedItem {
        item_key: "mod:missing_bolt".into(),
        target_count: 0,
    });
    group.entries.push(BookmarkEntry::SavedRecipe {
        recipe_id: "mod:missing_recipe".into(),
        output_key: "gear".into(),
        target_count: 3,
        pinned_inputs: pins,
    });

    let preset = RecipeGroupPreset::from_group(&group).unwrap();
    let encoded = preset.encode_json().unwrap();
    let report = RecipeGroupPreset::import_json(&encoded, &items, &recipes).unwrap();
    assert_eq!(report.group.batch_multiplier, 1);
    assert_eq!(report.group.entries.len(), 3);
    assert_eq!(
        report.unknown_items,
        vec!["mod:missing_bolt", "mod:unknown_plate"]
    );
    assert_eq!(report.unknown_recipes, vec!["mod:missing_recipe"]);

    // 版本不匹配与规模上限保护。
    let bad_ver = encoded.replace("\"version\": 1", "\"version\": 2");
    assert!(matches!(
        RecipeGroupPreset::import_json(&bad_ver, &items, &recipes),
        Err(PresetError::UnsupportedVersion {
            found: 2,
            expected: 1
        })
    ));

    let too_big = " ".repeat(MAX_PRESET_BYTES + 1);
    assert!(matches!(
        RecipeGroupPreset::decode_json(&too_big),
        Err(PresetError::PayloadTooLarge { .. })
    ));

    let mut huge = RecipeGroup::new("huge", "huge", GroupMode::ListMode);
    for i in 0..=MAX_PRESET_ENTRIES {
        huge.entries.push(BookmarkEntry::PinnedItem {
            item_key: format!("item_{i}"),
            target_count: 1,
        });
    }
    assert!(matches!(
        RecipeGroupPreset::from_group(&huge),
        Err(PresetError::TooManyEntries { .. })
    ));
}
