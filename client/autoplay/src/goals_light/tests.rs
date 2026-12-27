//! 里程碑要盖住订单任务的全部前置，主线改了这里跟着红。

use super::{LIGHT_GOALS, LIGHT_ORDER_GOAL};
use crate::vault_order::ORDER_QUEST;
use std::collections::{BTreeMap, BTreeSet};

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
