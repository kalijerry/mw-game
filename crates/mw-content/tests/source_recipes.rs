//! 终局压缩用的原料都要有做法。清单按致密核分片的十三种材料手写，不从被测配方表推出。

use mw_content::shard_items::source_recipes;

#[test]
fn every_absorbed_material_without_a_drop_has_a_source() {
    let recipes = source_recipes(&|_| true);
    let makes = |key: &str| {
        recipes
            .iter()
            .any(|r| r["output"]["item"].as_str() == Some(key))
    };
    // 铁、铜已有熔炼，玄武岩粉在终局配方里，赤晶靠开采掉落。
    for key in [
        "ingot_tin",
        "ingot_zinc",
        "ingot_nickel",
        "ingot_lead",
        "ingot_gold",
        "powder_coal",
        "powder_sulfur",
        "powder_quartz",
        "powder_resin",
        "boule_quartz",
        "tube_resin",
    ] {
        assert!(makes(key), "{key} 没有来源");
    }
}

#[test]
fn missing_items_skip_their_recipes() {
    assert!(source_recipes(&|key| key != "tin_ore")
        .iter()
        .all(|r| r["inputs"][0]["item"] != "tin_ore"));
}

/// 走完循环只补三分之一的铀：做九根要 9 × 2 = 18 根铀杆，九根冷却燃料棒收回 12 根。
#[test]
fn recycling_nine_rods_returns_two_thirds_of_their_uranium() {
    let recipes = mw_content::shard_items::fuel_recipes(&|_| true);
    let by = |key: &str| {
        recipes
            .iter()
            .find(|r| r["output"]["item"] == key)
            .unwrap_or_else(|| panic!("缺 {key}"))
    };
    let fresh = by("fission_rod_fresh");
    assert_eq!(fresh["inputs"][0]["item"], "rod_uranium");
    assert_eq!(fresh["inputs"][0]["count"], 2);
    let back = by("rod_uranium");
    assert_eq!(back["inputs"][0]["item"], "fission_rod_cooled");
    assert_eq!(back["inputs"][0]["count"], 9);
    assert_eq!(back["output"]["count"], 12);
    // 陈化燃料棒收回的一样多，编号不能和上一条重。
    let aged = recipes
        .iter()
        .find(|r| r["inputs"][0]["item"] == "fission_rod_aged")
        .unwrap();
    assert_eq!(aged["inputs"][0]["count"], 9);
    assert_eq!(aged["output"], back["output"]);
    assert_ne!(aged["id"], back["id"]);
    // 铀锭也要有来源，否则第一批燃料做不出来。
    assert_eq!(by("ingot_uranium")["inputs"][0]["item"], "tailings");
}

#[test]
fn extended_base_ores_have_unique_direct_smelt_recipes_and_item_mapping() {
    use std::collections::BTreeSet;
    let recipes = source_recipes(&|_| true);
    let mut ids = BTreeSet::new();
    for r in &recipes {
        let id = r["id"].as_str().unwrap();
        assert!(ids.insert(id.to_owned()), "重复配方编号 {id}");
    }
    let (items, loaded) = mw_content::default_items().unwrap();
    for (block, item, ingot) in [
        ("base:ore_gold", "ore_gold", "ingot_gold"),
        ("base:ore_lead", "ore_lead", "ingot_lead"),
        ("base:ore_silver", "ore_silver", "ingot_silver"),
    ] {
        assert!(items.id(item).is_some(), "缺少物品 {item}");
        assert_eq!(
            mw_sandbox::mapping::drop_for_block(&items, block).as_deref(),
            Some(item),
            "{block} 挖掘掉落须匹配 {item}"
        );
        let maker = loaded
            .makers(items.id(ingot).unwrap())
            .into_iter()
            .any(|r| {
                r.station == "furnace_t2"
                    && r.ingredients()
                        .iter()
                        .any(|s| items.get(s.item).key == item)
            });
        assert!(maker, "{item} 须可由 furnace_t2 直熔为 {ingot}");
    }
}
