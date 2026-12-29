use mw_core::i18n::{BUILTIN_EN_US, BUILTIN_ZH_CN};
use mw_items::Category;
use std::collections::HashSet;
use std::path::Path;

fn parse_lang_keys(text: &str) -> HashSet<String> {
    text.lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                return None;
            }
            trimmed.split_once('=').map(|(k, _)| k.trim().to_owned())
        })
        .collect()
}

#[test]
fn every_registered_creature_has_egg_icon_lang_and_no_recipe() {
    let (items, recipes) = mw_play::default_items().expect("default items build");
    let mut enabled = Vec::new();
    if cfg!(feature = "husbandry") {
        enabled.push("husbandry");
    }
    if cfg!(feature = "combat") {
        enabled.push("combat");
    }
    let expected = mw_packs::spawn_eggs::entries_for_ids(&enabled);
    assert!(!expected.is_empty(), "at least base creatures expected");

    let zh_keys = parse_lang_keys(BUILTIN_ZH_CN);
    let en_keys = parse_lang_keys(BUILTIN_EN_US);
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/packs/default");

    for spec in &expected {
        let id = items
            .id(&spec.item_key)
            .unwrap_or_else(|| panic!("missing spawn egg item {} for {}", spec.item_key, spec.kind));
        let def = items.get(id);
        assert_eq!(def.category, Category::SpawnEgg, "{}", spec.item_key);
        assert!(
            recipes.makers(id).is_empty(),
            "spawn egg {} must not have crafting recipes",
            spec.item_key
        );
        let lang_key = format!("item.{}", spec.item_key);
        assert!(zh_keys.contains(&lang_key), "missing zh_cn {lang_key}");
        assert!(en_keys.contains(&lang_key), "missing en_us {lang_key}");
        assert!(
            pack.join("models/icons")
                .join(format!("{}.json", spec.item_key))
                .is_file(),
            "missing icon manifest for {}",
            spec.item_key
        );
        assert!(
            pack.join("textures/item")
                .join(format!("{}.png", spec.item_key))
                .is_file(),
            "missing icon texture for {}",
            spec.item_key
        );
    }

    let alias_hits: HashSet<String> = mw_items::lookup::search(&items, "刷怪蛋")
        .into_iter()
        .map(|id| items.get(id).key.clone())
        .collect();
    for spec in &expected {
        assert!(
            alias_hits.contains(&spec.item_key),
            "alias search for 刷怪蛋 missed {}",
            spec.item_key
        );
    }
    assert!(zh_keys.contains("ui.creative.tab.spawn_egg"));
    assert!(en_keys.contains("ui.creative.tab.spawn_egg"));
    assert!(zh_keys.contains("ui.tips.cat.spawn_egg"));
    assert!(en_keys.contains("ui.tips.cat.spawn_egg"));
}
