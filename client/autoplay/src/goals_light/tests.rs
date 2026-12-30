//! 里程碑要盖住订单任务的全部前置，并守住下单与终局七件核心的数据契约。

use super::{LIGHT_GOALS, LIGHT_ORDER_GOAL};
use crate::vault_order::ORDER_QUEST;
use std::collections::{BTreeMap, BTreeSet};

/// 玩家基础背包格数（与 `crates/mw-items/src/player.rs` 的 `PLAYER_SLOTS` 一致）。
const BASE_BAG_SLOTS: usize = 36;
/// 轻量版终局七件核心名（任务为 `light:core_<name>`，物品为 `omni_core_<name>`）。
const OMNI_CORES: [&str; 7] = [
    "factory",
    "magic",
    "kitchen",
    "apiary",
    "expedition",
    "voyage",
    "village",
];
/// 轻量版终局配方覆盖文件。
const ULTIMATE_RECIPE_LAYERS: [&str; 4] = [
    include_str!("../../../../crates/mw-packs/data/editions/light/recipes/ultimate.json"),
    include_str!("../../../../crates/mw-packs/data/editions/light/recipes/ultimate_magic.json"),
    include_str!("../../../../crates/mw-packs/data/editions/light/recipes/ultimate_farm.json"),
    include_str!("../../../../crates/mw-packs/data/editions/light/recipes/ultimate_husbandry.json"),
];

fn quests() -> BTreeMap<String, serde_json::Value> {
    mw_packs::Edition::Light
        .quest_layers()
        .iter()
        .flat_map(|text| {
            let layer: serde_json::Value = serde_json::from_str(text).expect("任务层能读");
            layer["quests"].as_array().cloned().unwrap_or_default()
        })
        .map(|q| (q["id"].as_str().expect("有标识").to_owned(), q))
        .collect()
}

fn recipe_adds() -> Vec<serde_json::Value> {
    ULTIMATE_RECIPE_LAYERS
        .iter()
        .flat_map(|text| {
            let layer: serde_json::Value = serde_json::from_str(text).expect("终局配方层能读");
            layer["add"].as_array().cloned().unwrap_or_default()
        })
        .collect()
}

#[test]
fn milestones_cover_every_item_the_order_quest_depends_on() {
    let quests = quests();
    let mut todo = vec![ORDER_QUEST.to_owned()];
    let mut seen = BTreeSet::new();
    while let Some(id) = todo.pop() {
        if !seen.insert(id.clone()) {
            continue;
        }
        let quest = &quests[&id];
        for r in quest["requires"].as_array().into_iter().flatten() {
            todo.push(r.as_str().expect("前置是标识").to_owned());
        }
        for task in quest["tasks"].as_array().into_iter().flatten() {
            if task["type"] != "have" {
                continue;
            }
            let item = &task["item"];
            let choices: Vec<&str> = match item.as_array() {
                Some(list) => list.iter().filter_map(|v| v.as_str()).collect(),
                None => item.as_str().into_iter().collect(),
            };
            let want = task["count"].as_u64().unwrap_or(1);
            // 多选一或多种合计：任一样在里程碑里够数即可。
            let got = LIGHT_GOALS
                .iter()
                .flat_map(|g| g.items)
                .any(|(k, n)| choices.contains(k) && u64::from(*n) >= want);
            assert!(got, "{id} 要 {choices:?} ×{want}，里程碑里没有");
        }
    }
    assert_eq!(LIGHT_GOALS.last().expect("非空").name, LIGHT_ORDER_GOAL);
}

#[test]
fn milestones_are_unique_positive_and_fit_player_bag() {
    let mut names = BTreeSet::new();
    let mut unique_items = BTreeSet::new();
    let last_idx = LIGHT_GOALS.len() - 1;
    for (idx, goal) in LIGHT_GOALS.iter().enumerate() {
        assert!(names.insert(goal.name), "重复里程碑名：{}", goal.name);
        assert!(goal.minutes > 0, "里程碑时限必须大于 0：{}", goal.name);
        if idx == last_idx {
            assert_eq!(goal.name, LIGHT_ORDER_GOAL);
            assert!(goal.items.is_empty(), "最终下单步不应以持有物品判完成");
        } else {
            assert!(!goal.items.is_empty(), "前置里程碑缺少物品：{}", goal.name);
            for &(item, count) in goal.items {
                assert!(count > 0, "{} 的 {item} 件数必须大于 0", goal.name);
                unique_items.insert(item);
            }
        }
    }
    assert!(
        unique_items.len() <= BASE_BAG_SLOTS,
        "下单前去重物品数 {} 超过基础背包 {} 格，成品开局会溢包",
        unique_items.len(),
        BASE_BAG_SLOTS
    );
}

#[test]
fn order_quest_signal_and_requires_match_light_data() {
    let quests = quests();
    let order = &quests[ORDER_QUEST];
    let has_signal = order["tasks"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|t| t["type"] == "signal" && t["key"] == "vault:order_done" && t["count"] == 1);
    assert!(has_signal, "{ORDER_QUEST} 应等待 vault:order_done ×1");
    let reqs: BTreeSet<&str> = order["requires"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|v| v.as_str().expect("前置是标识"))
        .collect();
    let expected: BTreeSet<&str> = [
        "light:card_term",
        "light:maker",
        "light:feed",
        "light:feed_term",
    ]
    .into_iter()
    .collect();
    assert_eq!(reqs, expected, "{ORDER_QUEST} 的必选前置与预期不一致");
    assert_eq!(
        quests["light:brain"]["optional"],
        serde_json::Value::Bool(true),
        "light:brain 应为可选任务，不应阻断首单验收"
    );
}

#[test]
fn omni_quest_and_seven_cores_match_light_recipes() {
    let quests = quests();
    let omni = &quests["light:omni"];
    let omni_reqs: BTreeSet<&str> = omni["requires"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|v| v.as_str().expect("前置是标识"))
        .collect();
    let recipes = recipe_adds();
    let mut expected_cores = BTreeSet::new();
    for core in OMNI_CORES {
        let qid = format!("light:core_{core}");
        let item = format!("omni_core_{core}");
        assert!(omni_reqs.contains(qid.as_str()), "light:omni 缺少 {qid}");
        let has_core_task = quests[&qid]["tasks"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|t| t["type"] == "have" && t["item"] == item.as_str());
        assert!(has_core_task, "{qid} 缺少持有 {item} 的任务");
        let recipe = recipes
            .iter()
            .find(|r| r["output"]["item"] == item.as_str())
            .unwrap_or_else(|| panic!("终局配方层缺少 {item}"));
        assert_eq!(recipe["station"], "assembler", "{item} 应在组装机合成");
        assert!(
            recipe["inputs"]
                .as_array()
                .is_some_and(|inputs| !inputs.is_empty()),
            "{item} 缺少直接用料"
        );
        expected_cores.insert(item);
    }
    let instrument = recipes
        .iter()
        .find(|r| r["output"]["item"] == "omni_instrument")
        .expect("缺少 omni_instrument 配方");
    assert_eq!(instrument["station"], "workbench");
    assert_eq!(instrument["choose"], 5);
    let choices: BTreeSet<String> = instrument["shapeless"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|v| v.as_str().expect("核心键是字符串").to_owned())
        .collect();
    assert_eq!(choices, expected_cores, "万象仪应从全部七件核心里选五件");
}
