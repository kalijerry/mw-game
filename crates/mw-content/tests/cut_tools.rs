//! 遗迹封门切割工具的生存可达性：t1..t3 均有工作台合成配方且全部原料可追溯至基础来源或配方。

mod legacy_support;

use legacy_support::base_sources;
use mw_content::default_items;
use std::collections::BTreeSet;

#[test]
fn cut_tools_have_workbench_recipes_with_reachable_ingredients() {
    let (items, recipes) = default_items().unwrap();
    let base = base_sources();
    let expected: [(&str, &[&str]); 3] = [
        ("cut_tool_t1", &["iron_ingot", "copper_ingot", "stick"]),
        (
            "cut_tool_t2",
            &["plate_steel", "copper_ingot", "cut_tool_t1"],
        ),
        ("cut_tool_t3", &["plate_aluminum", "circuit", "cut_tool_t2"]),
    ];

    for (key, req_keys) in expected {
        let id = items.id(key).unwrap_or_else(|| panic!("缺少物品 {key}"));
        let makers = recipes.makers(id);
        let wb = makers
            .iter()
            .find(|r| r.station == "workbench")
            .unwrap_or_else(|| panic!("{key} 应有工作台合成配方"));
        let ingredients = wb.ingredients();
        let inputs: BTreeSet<&str> = ingredients
            .iter()
            .map(|s| items.get(s.item).key.as_str())
            .collect();
        for &req in req_keys {
            assert!(
                inputs.contains(req),
                "{key} 配方应包含 {req}，实际: {inputs:?}"
            );
        }
        // 每种原料要么属于基础来源，要么本身存在合成/加工配方。
        for stack in &ingredients {
            let ing_key = items.get(stack.item).key.as_str();
            let reachable = base.contains(ing_key) || !recipes.makers(stack.item).is_empty();
            assert!(reachable, "{key} 的原料 {ing_key} 无生存来源");
        }
    }
}
