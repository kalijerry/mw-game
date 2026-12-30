//! 数据驱动包清单校验、加载顺序叠加与事务化 `/reload` 回滚的确定性集成测试。

use std::collections::BTreeSet;

use mw_cheats::datapack::{
    validate_entry_id, validate_pack_id, DataPack, DataPackEntry, DataPackError, DataPackManifest,
    PackOrder, ReloadableRegistry, ResourceCategory, CURRENT_PACK_FORMAT,
};

fn make_pack(
    id: &str,
    format_version: u32,
    enabled: bool,
    categories: &[ResourceCategory],
    entries: &[(&str, ResourceCategory, &str)],
) -> DataPack {
    let mut cat_set = BTreeSet::new();
    for cat in categories {
        cat_set.insert(*cat);
    }
    DataPack {
        manifest: DataPackManifest {
            id: id.to_owned(),
            format_version,
            description: format!("test pack {id}"),
            enabled,
            categories: cat_set,
        },
        entries: entries
            .iter()
            .map(|(eid, cat, payload)| DataPackEntry {
                category: *cat,
                id: (*eid).to_owned(),
                payload: (*payload).to_owned(),
            })
            .collect(),
    }
}

fn parse_non_empty(_cat: ResourceCategory, _id: &str, payload: &str) -> Result<String, String> {
    if payload.trim().is_empty() {
        return Err("empty payload".to_owned());
    }
    if payload.starts_with("INVALID") {
        return Err("syntax error".to_owned());
    }
    Ok(payload.to_owned())
}

#[test]
fn validates_manifest_ids_and_categories() {
    for cat in ResourceCategory::ALL {
        assert_eq!(ResourceCategory::from_word(cat.word()), Some(cat));
    }
    assert_eq!(ResourceCategory::from_word("unknown"), None);

    assert!(validate_pack_id("base_pack-1").is_ok());
    assert!(validate_pack_id("").is_err());
    assert!(validate_pack_id("UpperCase").is_err());
    assert!(validate_pack_id("has space").is_err());

    assert!(validate_entry_id("core:stone_slab").is_ok());
    assert!(validate_entry_id("custom/recipe_a").is_ok());
    assert!(validate_entry_id("core:../escape").is_err());
    assert!(validate_entry_id(":missing_ns").is_err());
    assert!(validate_entry_id("ns:").is_err());
    assert!(validate_entry_id("a:b:c").is_err());

    let valid = make_pack(
        "core_data",
        CURRENT_PACK_FORMAT,
        true,
        &[ResourceCategory::Recipes, ResourceCategory::Tags],
        &[("core:iron_gear", ResourceCategory::Recipes, "gear_v1")],
    );
    assert!(valid.validate(CURRENT_PACK_FORMAT).is_ok());

    let undeclared = make_pack(
        "bad_cat",
        CURRENT_PACK_FORMAT,
        true,
        &[ResourceCategory::Tags],
        &[("core:drop_a", ResourceCategory::LootTables, "loot_v1")],
    );
    assert_eq!(
        undeclared.validate(CURRENT_PACK_FORMAT),
        Err(DataPackError::UndeclaredCategory {
            pack_id: "bad_cat".to_owned(),
            category: ResourceCategory::LootTables,
        })
    );
}

#[test]
fn rejects_duplicate_pack_ids_and_incompatible_versions() {
    let p1 = make_pack("dup", CURRENT_PACK_FORMAT, true, &[], &[]);
    let p2 = make_pack("dup", CURRENT_PACK_FORMAT, false, &[], &[]);
    let order = PackOrder::new(vec!["dup".to_owned()]);
    assert_eq!(
        order.resolve(&[p1, p2], CURRENT_PACK_FORMAT),
        Err(DataPackError::DuplicatePackId("dup".to_owned()))
    );

    let wrong_ver = make_pack("future_pack", CURRENT_PACK_FORMAT + 1, true, &[], &[]);
    assert_eq!(
        order.resolve(&[wrong_ver], CURRENT_PACK_FORMAT),
        Err(DataPackError::InvalidFormatVersion {
            pack_id: "future_pack".to_owned(),
            found: CURRENT_PACK_FORMAT + 1,
            expected: CURRENT_PACK_FORMAT,
        })
    );
}

#[test]
fn overlays_by_load_order_and_skips_disabled_packs() {
    let low = make_pack(
        "base",
        CURRENT_PACK_FORMAT,
        true,
        &[
            ResourceCategory::Recipes,
            ResourceCategory::WorldgenOverrides,
        ],
        &[
            ("core:gear", ResourceCategory::Recipes, "base_gear"),
            ("core:plate", ResourceCategory::Recipes, "base_plate"),
            (
                "world:hills",
                ResourceCategory::WorldgenOverrides,
                "height=64",
            ),
        ],
    );
    let high = make_pack(
        "patch",
        CURRENT_PACK_FORMAT,
        true,
        &[ResourceCategory::Recipes, ResourceCategory::Milestones],
        &[
            ("core:gear", ResourceCategory::Recipes, "patch_gear"),
            ("core:start", ResourceCategory::Milestones, "step_1"),
        ],
    );
    let disabled = make_pack(
        "disabled_mod",
        CURRENT_PACK_FORMAT,
        false,
        &[ResourceCategory::Recipes],
        &[("core:gear", ResourceCategory::Recipes, "should_not_apply")],
    );

    let order = PackOrder::new(vec![
        "base".to_owned(),
        "disabled_mod".to_owned(),
        "patch".to_owned(),
    ]);
    let mut registry = ReloadableRegistry::new(CURRENT_PACK_FORMAT);
    let report = registry
        .reload(&order, &[high, disabled, low], parse_non_empty)
        .expect("reload should succeed");

    assert_eq!(report.generation, 1);
    assert_eq!(report.active_packs, vec!["base", "patch"]);
    assert_eq!(report.skipped_packs, vec!["disabled_mod"]);
    assert_eq!(report.entry_count, 4);
    assert_eq!(report.override_count, 1);

    let gear = registry
        .get(ResourceCategory::Recipes, "core:gear")
        .expect("gear should exist");
    assert_eq!(gear.pack_id, "patch");
    assert_eq!(gear.value, "patch_gear");

    let plate = registry
        .get(ResourceCategory::Recipes, "core:plate")
        .expect("plate should exist");
    assert_eq!(plate.pack_id, "base");
    assert_eq!(plate.value, "base_plate");

    let recipes = registry.category_entries(ResourceCategory::Recipes);
    assert_eq!(recipes.len(), 2);
    assert_eq!(recipes[0].0, "core:gear");
    assert_eq!(recipes[1].0, "core:plate");
}

#[test]
fn failed_reload_rolls_back_and_preserves_generation() {
    let v1 = make_pack(
        "base",
        CURRENT_PACK_FORMAT,
        true,
        &[ResourceCategory::Functions, ResourceCategory::Predicates],
        &[
            ("fn:greet", ResourceCategory::Functions, "say ok"),
            ("pred:day", ResourceCategory::Predicates, "time < 12000"),
        ],
    );
    let order = PackOrder::new(vec!["base".to_owned()]);
    let mut registry = ReloadableRegistry::new(CURRENT_PACK_FORMAT);

    let first = registry
        .reload(&order, &[v1], parse_non_empty)
        .expect("initial reload should succeed");
    assert_eq!(first.generation, 1);
    let old_snapshot = registry.snapshot().clone();

    let bad_v2 = make_pack(
        "base",
        CURRENT_PACK_FORMAT,
        true,
        &[ResourceCategory::Functions, ResourceCategory::Predicates],
        &[
            ("fn:greet", ResourceCategory::Functions, "say updated"),
            ("pred:day", ResourceCategory::Predicates, "INVALID syntax"),
        ],
    );
    let err = registry
        .reload(&order, &[bad_v2], parse_non_empty)
        .expect_err("invalid reload must fail");
    assert_eq!(
        err,
        DataPackError::ParseFailed {
            pack_id: "base".to_owned(),
            category: ResourceCategory::Predicates,
            entry_id: "pred:day".to_owned(),
            reason: "syntax error".to_owned(),
        }
    );

    assert_eq!(registry.generation(), 1);
    assert_eq!(registry.snapshot(), &old_snapshot);
    assert_eq!(
        registry
            .get(ResourceCategory::Functions, "fn:greet")
            .unwrap()
            .value,
        "say ok"
    );

    let good_v2 = make_pack(
        "base",
        CURRENT_PACK_FORMAT,
        true,
        &[ResourceCategory::Functions, ResourceCategory::Predicates],
        &[
            ("fn:greet", ResourceCategory::Functions, "say v2"),
            ("pred:day", ResourceCategory::Predicates, "time < 10000"),
        ],
    );
    let second = registry
        .reload(&order, &[good_v2], parse_non_empty)
        .expect("fixed reload should succeed");
    assert_eq!(second.generation, 2);
    assert_eq!(registry.generation(), 2);
    assert_eq!(
        registry
            .get(ResourceCategory::Functions, "fn:greet")
            .unwrap()
            .value,
        "say v2"
    );
}
