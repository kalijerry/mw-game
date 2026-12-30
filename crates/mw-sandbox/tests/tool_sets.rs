//! 手工具成套：每种材质的镐、斧、铲、剑、锄以及木盾都登记了，而且都有配方。

/// 走合成台的工具材质；青铜工具走砂床浇铸，不在此列。
const MATERIALS: [&str; 4] = ["wooden", "stone", "copper", "iron"];

#[test]
fn every_material_has_a_craftable_tool_set() {
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    let mut missing = Vec::new();
    for material in MATERIALS {
        for tool in ["pick", "axe", "shovel", "sword", "hoe"] {
            let key = format!("{material}_{tool}");
            if items.id(&key).is_none_or(|i| recipes.makers(i).is_empty()) {
                missing.push(key);
            }
        }
    }
    if items
        .id("shield_wood")
        .is_none_or(|i| recipes.makers(i).is_empty())
    {
        missing.push("shield_wood".to_owned());
    }
    assert!(missing.is_empty(), "缺物品或配方：{missing:?}");
}

#[test]
fn tools_follow_legacy_items_and_keep_existing_pack_positions() {
    let (plain, _) = mw_sandbox::builtin().unwrap();
    // 前面的主题共 292 项，旧工具后紧接爆破主题，万象仪、七件核心、15 样地貌带特产、蜂蜡块和三样金制品排在工具组之前。
    for (key, index) in [
        ("tnt", 126),
        ("sanctum_trophy", 288),
        ("wooden_sword", 317),
        ("wooden_hoe", 321),
        ("shield_wood", 325),
    ] {
        assert_eq!(plain.id(key), Some(mw_items::ItemId(index)), "{key}");
    }

    // 模拟玩法包已在原位置提供锄，收尾只补剑和盾，重复收尾也不产生重复配方。
    let mut catalog = mw_items::Catalog::default();
    mw_sandbox::append_items(&mut catalog).unwrap();
    let hoes = include_str!("../data/themes/hoes.json");
    catalog.append(hoes, hoes).unwrap();
    mw_sandbox::append_tool_tail(&mut catalog).unwrap();
    mw_sandbox::append_tool_tail(&mut catalog).unwrap();
    let (mixed, recipes) = catalog.build().unwrap();
    assert_eq!(mixed.id("wooden_hoe"), Some(mw_items::ItemId(317)));
    assert_eq!(mixed.id("wooden_sword"), Some(mw_items::ItemId(321)));
    assert_eq!(mixed.len(), plain.len());
    assert_eq!(recipes.makers(mixed.id("iron_hoe").unwrap()).len(), 1);
}

#[test]
fn wooden_shield_pattern_makes_one_shield() {
    use mw_items::{Grid, ItemStack};
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    let mut grid = Grid::new(3, 3);
    for slot in [0, 1, 2, 3, 4, 5, 7] {
        let key = if slot == 1 { "stick" } else { "plank" };
        grid.cells
            .set(slot, Some(ItemStack::new(items.id(key).unwrap(), 1)));
    }
    let made = grid.craft_once(&items, &recipes).unwrap();
    assert_eq!(made, ItemStack::new(items.id("shield_wood").unwrap(), 1));
}
