use std::collections::HashSet;

use mw_items::Catalog;
use mw_wiki::{default_export, export, to_script, FORMAT};
use serde_json::{json, Value};

fn build_sample_catalog() -> (mw_items::ItemRegistry, mw_items::RecipeRegistry) {
    let items_json = json!({
        "items": [
            { "key": "test_tool", "name": "测试工具", "category": "tool", "max_stack": 1, "color": 111 },
            { "key": "test_furnace", "name": "测试熔炉", "category": "device", "max_stack": 16, "color": 222 },
            { "key": "test_block", "name": "测试方块", "category": "block", "max_stack": 64, "color": 333 },
            { "key": "test_ore", "name": "测试矿石", "category": "material", "max_stack": 64, "color": 444 },
            { "key": "test_ingot", "name": "测试锭", "category": "other", "max_stack": 32, "color": 555 },
            { "key": "test_egg", "name": "测试卵", "category": "spawn_egg", "max_stack": 8, "color": 666 }
        ]
    })
    .to_string();
    let recipes_json = json!({
        "recipes": [
            {
                "id": "r_shaped",
                "station": "workbench",
                "shape": ["AB", " B"],
                "key": { "A": "test_ingot", "B": "test_ore" },
                "output": { "item": "test_tool", "count": 1 }
            },
            {
                "id": "r_shapeless",
                "station": "hand",
                "shapeless": ["test_ore", "test_ore", "test_ingot"],
                "output": { "item": "test_block", "count": 2 }
            },
            {
                "id": "r_process",
                "station": "test_furnace",
                "inputs": [{ "item": "test_ore", "count": 3 }],
                "time_ms": 2500,
                "energy": 40,
                "output": { "item": "test_ingot", "count": 1 }
            }
        ]
    })
    .to_string();

    let mut catalog = Catalog::default();
    catalog.append(&items_json, &recipes_json).unwrap();
    catalog.build().unwrap()
}

#[test]
fn export_empty_catalog_has_empty_collections() {
    let (items, recipes) = Catalog::default().build().unwrap();
    let out = export(&items, &recipes);
    assert_eq!(out["format"], FORMAT);
    assert_eq!(out["items"], json!([]));
    assert_eq!(out["recipes"], json!([]));
    assert_eq!(out["stations"], json!({}));
}

#[test]
fn export_maps_all_item_categories_and_fields() {
    let (items, recipes) = build_sample_catalog();
    let out = export(&items, &recipes);
    let list = out["items"].as_array().unwrap();
    assert_eq!(list.len(), 6);

    let expected = [
        ("test_tool", "测试工具", "tool", 1u64, 111u64),
        ("test_furnace", "测试熔炉", "device", 16, 222),
        ("test_block", "测试方块", "block", 64, 333),
        ("test_ore", "测试矿石", "material", 64, 444),
        ("test_ingot", "测试锭", "other", 32, 555),
        ("test_egg", "测试卵", "spawn_egg", 8, 666),
    ];
    for (entry, (key, name, cat, stack, color)) in list.iter().zip(expected) {
        assert_eq!(entry["key"], key);
        assert_eq!(entry["name"], name);
        assert_eq!(entry["category"], cat);
        assert_eq!(entry["stack"], stack);
        assert_eq!(entry["color"], color);
    }
}

#[test]
fn export_serializes_shaped_shapeless_and_process_recipes() {
    let (items, recipes) = build_sample_catalog();
    let out = export(&items, &recipes);
    let list = out["recipes"].as_array().unwrap();
    assert_eq!(list.len(), 3);

    let shaped = &list[0];
    assert_eq!(shaped["id"], "r_shaped");
    assert_eq!(shaped["station"], "workbench");
    assert_eq!(shaped["type"], "shaped");
    assert_eq!(shaped["w"], 2);
    assert_eq!(shaped["h"], 2);
    assert_eq!(
        shaped["cells"],
        json!(["test_ingot", "test_ore", null, "test_ore"])
    );
    assert_eq!(shaped["output"], json!({ "item": "test_tool", "n": 1 }));

    let shapeless = &list[1];
    assert_eq!(shapeless["id"], "r_shapeless");
    assert_eq!(shapeless["station"], "hand");
    assert_eq!(shapeless["type"], "shapeless");
    assert_eq!(
        shapeless["inputs"],
        json!([
            { "item": "test_ore", "n": 2 },
            { "item": "test_ingot", "n": 1 }
        ])
    );
    assert_eq!(shapeless["output"], json!({ "item": "test_block", "n": 2 }));

    let process = &list[2];
    assert_eq!(process["id"], "r_process");
    assert_eq!(process["station"], "test_furnace");
    assert_eq!(process["type"], "process");
    assert_eq!(process["inputs"], json!([{ "item": "test_ore", "n": 3 }]));
    assert_eq!(process["time_ms"], 2500);
    assert_eq!(process["energy"], 40);
    assert_eq!(process["output"], json!({ "item": "test_ingot", "n": 1 }));
}

#[test]
fn export_stations_only_includes_stations_matching_items() {
    let (items, recipes) = build_sample_catalog();
    let out = export(&items, &recipes);
    let stations = out["stations"].as_object().unwrap();
    assert_eq!(stations.len(), 1);
    assert_eq!(stations["test_furnace"], "测试熔炉");
    assert!(!stations.contains_key("hand"));
    assert!(!stations.contains_key("workbench"));
}

#[test]
fn default_export_is_deterministic_and_script_roundtrips() {
    let first = default_export().unwrap();
    let second = default_export().unwrap();
    assert_eq!(first, second);

    let script = to_script(&first);
    let payload = script
        .strip_prefix("window.MW_WIKI = ")
        .and_then(|s| s.strip_suffix(";\n"))
        .expect("script must wrap JSON in window.MW_WIKI assignment");
    let parsed: Value = serde_json::from_str(payload).unwrap();
    assert_eq!(parsed, first);
}

#[test]
fn default_export_satisfies_schema_invariants() {
    let data = default_export().unwrap();
    let items = data["items"].as_array().unwrap();
    let recipes = data["recipes"].as_array().unwrap();
    let stations = data["stations"].as_object().unwrap();

    let valid_cats: HashSet<&str> = ["tool", "device", "block", "material", "other", "spawn_egg"]
        .into_iter()
        .collect();
    let mut item_names = std::collections::HashMap::new();
    for item in items {
        let key = item["key"].as_str().unwrap();
        let name = item["name"].as_str().unwrap();
        let cat = item["category"].as_str().unwrap();
        let stack = item["stack"].as_u64().unwrap();
        assert!(!key.is_empty());
        assert!(!name.is_empty());
        assert!(valid_cats.contains(cat), "unexpected category: {cat}");
        assert!(stack > 0, "item {key} has zero stack");
        assert!(
            item_names.insert(key, name).is_none(),
            "duplicate item key: {key}"
        );
    }

    assert!(!stations.is_empty());
    for (station_key, station_name) in stations {
        let expected_name = item_names
            .get(station_key.as_str())
            .expect("station key must exist in items");
        assert_eq!(station_name.as_str().unwrap(), *expected_name);
    }

    let mut recipe_ids = HashSet::new();
    for r in recipes {
        let id = r["id"].as_str().unwrap();
        assert!(recipe_ids.insert(id), "duplicate recipe id: {id}");
        assert!(r["output"]["n"].as_u64().unwrap() > 0);
        match r["type"].as_str().unwrap() {
            "shaped" => {
                let w = r["w"].as_u64().unwrap() as usize;
                let h = r["h"].as_u64().unwrap() as usize;
                let cells = r["cells"].as_array().unwrap();
                assert_eq!(cells.len(), w * h, "recipe {id} cell count mismatch");
            }
            "shapeless" => {
                assert!(r["inputs"].as_array().is_some());
            }
            "process" => {
                assert!(r["inputs"].as_array().is_some());
                assert!(r["time_ms"].as_u64().is_some());
                assert!(r["energy"].as_u64().is_some());
            }
            other => panic!("unexpected recipe type for {id}: {other}"),
        }
    }
}
