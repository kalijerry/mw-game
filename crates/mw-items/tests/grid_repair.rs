//! 2×2 / 3×3 合成格双件同种损毁工具合修规则（+5% 最大耐久加成）回归测试。

use mw_items::{Grid, ItemRegistry, ItemStack, RecipeRegistry, TOOL_WEAR_KEY};

fn items_with_pick() -> ItemRegistry {
    ItemRegistry::from_json(
        r#"{
            "items": [
                {
                    "key": "iron_pick",
                    "name": "铁镐",
                    "category": "tool",
                    "max_stack": 1,
                    "tool": {"kind": "pickaxe", "tier": 2, "speed_pct": 200, "max_durability": 100}
                },
                {
                    "key": "stone_pick",
                    "name": "石镐",
                    "category": "tool",
                    "max_stack": 1,
                    "tool": {"kind": "pickaxe", "tier": 1, "speed_pct": 150, "max_durability": 60}
                },
                {
                    "key": "stick",
                    "name": "木棍",
                    "category": "material",
                    "max_stack": 64
                }
            ]
        }"#,
    )
    .unwrap()
}

fn damaged(reg: &ItemRegistry, key: &str, remaining: u32) -> ItemStack {
    let id = reg.id(key).unwrap();
    let max = reg.tool_durability(ItemStack::new(id, 1)).unwrap().1;
    let wear = max - remaining;
    reg.damage_tool(ItemStack::new(id, 1), wear).unwrap()
}

#[test]
fn pair_repair_in_2x2_adds_five_percent_bonus_and_consumes_both() {
    let reg = items_with_pick();
    let recipes = RecipeRegistry::from_json(&reg, r#"{"recipes":[]}"#).unwrap();
    let mut g = Grid::new(2, 2);
    g.cells.set(0, Some(damaged(&reg, "iron_pick", 30)));
    g.cells.set(3, Some(damaged(&reg, "iron_pick", 40)));

    // 30 + 40 + floor(100 * 5 / 100) = 75
    let preview = g.preview_with(&reg, &recipes).expect("应允许双件合修");
    assert_eq!(reg.tool_durability(preview), Some((75, 100)));

    let out = g.craft_once(&reg, &recipes).expect("合成应返回修补结果");
    assert_eq!(reg.tool_durability(out), Some((75, 100)));
    assert!((0..4).all(|i| g.cells.get(i).is_none()));
}

#[test]
fn pair_repair_in_3x3_caps_at_max_and_clears_wear_key() {
    let reg = items_with_pick();
    let recipes = RecipeRegistry::from_json(&reg, r#"{"recipes":[]}"#).unwrap();
    let mut g = Grid::new(3, 3);
    g.cells.set(0, Some(damaged(&reg, "iron_pick", 60)));
    g.cells.set(8, Some(damaged(&reg, "iron_pick", 60)));

    let out = g.craft_once(&reg, &recipes).unwrap();
    assert_eq!(reg.tool_durability(out), Some((100, 100)));
    assert_eq!(reg.entry(out, TOOL_WEAR_KEY), None);
    assert_eq!(out.data, None);
}

#[test]
fn pair_repair_rejects_full_mixed_triple_non_tool_and_extra_data() {
    let reg = items_with_pick();
    let recipes = RecipeRegistry::from_json(&reg, r#"{"recipes":[]}"#).unwrap();
    let pick = reg.id("iron_pick").unwrap();
    let stick = reg.id("stick").unwrap();

    // 两件满耐久工具不触发无意义合修
    let mut full = Grid::new(2, 2);
    full.cells.set(0, Some(ItemStack::new(pick, 1)));
    full.cells.set(1, Some(ItemStack::new(pick, 1)));
    assert_eq!(full.preview_with(&reg, &recipes), None);

    // 不同工具不合并
    let mut mixed = Grid::new(2, 2);
    mixed.cells.set(0, Some(damaged(&reg, "iron_pick", 30)));
    mixed.cells.set(1, Some(damaged(&reg, "stone_pick", 30)));
    assert_eq!(mixed.preview_with(&reg, &recipes), None);

    // 三件同种损毁工具不合并
    let mut triple = Grid::new(3, 3);
    triple.cells.set(0, Some(damaged(&reg, "iron_pick", 20)));
    triple.cells.set(1, Some(damaged(&reg, "iron_pick", 20)));
    triple.cells.set(2, Some(damaged(&reg, "iron_pick", 20)));
    assert_eq!(triple.preview_with(&reg, &recipes), None);

    // 非工具不合并
    let mut sticks = Grid::new(2, 2);
    sticks.cells.set(0, Some(ItemStack::new(stick, 1)));
    sticks.cells.set(1, Some(ItemStack::new(stick, 1)));
    assert_eq!(sticks.preview_with(&reg, &recipes), None);

    // 携带附魔或额外自定义数据的工具不在普通合成格合修，以免误丢词条
    let mut extra = Grid::new(2, 2);
    let ench_pick = reg.with_entry(
        damaged(&reg, "iron_pick", 30),
        mw_items::ENCH_DATA_KEY,
        Some(vec![1, 2, 3]),
    );
    extra.cells.set(0, Some(ench_pick));
    extra.cells.set(1, Some(damaged(&reg, "iron_pick", 30)));
    assert_eq!(extra.preview_with(&reg, &recipes), None);
}
