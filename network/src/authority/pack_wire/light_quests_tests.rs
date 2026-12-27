//! 轻量版工厂支线任务：要的东西在轻量版装配出的配方里真做得出来，每类机器都有“做出来”和“用起来”。

use mw_packs::survival::{reachable_from, FAR_RAW, HOME_RAW, VAULT_RAW};
use serde_json::Value;

/// 主世界矿脉里能挖到、但通用原料表没列的矿。
const VEIN_ORES: [&str; 3] = ["ore_gold", "ore_lead", "ore_silver"];

/// 配方之外、靠探索、养殖和采集得到的料，通用原料表没列。后三样是乏燃料水池、干式贮存场和催化熔炉的产物。
const GATHERED: [&str; 13] = [
    "ore_chromium",
    "ore_uranium",
    "deep_crystal",
    "resin",
    "bone",
    "comb_sugar",
    "comb_bone",
    "comb_compost",
    "cell_t2_empty",
    "cell_t3_empty",
    "fission_rod_cooled",
    "fission_rod_aged",
    "catalyst_alloy_ingot",
];

/// 工厂支线各章里每条完成条件点名的物品或方块；任选项只要有一个做得出来。
/// 种地、养蜂、狩猎和仪式的产出不在配方表里，这些章节由客户端的 `quest_data` 按全部来源核对。
fn wanted() -> Vec<(String, Vec<String>)> {
    let mut out = Vec::new();
    for text in mw_packs::Edition::Light.quest_layers() {
        let layer: Value = serde_json::from_str(text).unwrap();
        for quest in layer["quests"].as_array().into_iter().flatten() {
            let id = quest["id"].as_str().unwrap();
            let chapter = quest["chapter"].as_str().unwrap_or_default();
            if !chapter.starts_with("light:fac_") {
                continue;
            }
            for task in quest["tasks"].as_array().unwrap() {
                let target = [&task["item"], &task["block"]];
                let target = target.into_iter().find(|v| !v.is_null());
                let keys = match target {
                    Some(Value::String(key)) => vec![key.clone()],
                    Some(Value::Array(keys)) => keys
                        .iter()
                        .filter_map(|k| k.as_str().map(str::to_owned))
                        .collect(),
                    _ => continue,
                };
                out.push((id.to_owned(), keys));
            }
        }
    }
    out
}

#[test]
fn every_factory_quest_item_is_reachable() {
    let mut ordered = mw_packs::builtin().manifests();
    ordered.extend(mw_packs::Edition::Light.manifest());
    let (items, recipes) = super::build(&mw_runtime::PackPlan { ordered }).unwrap();
    let raw = [HOME_RAW, VAULT_RAW, FAR_RAW];
    let raw = raw.iter().flat_map(|list| list.split_whitespace());
    let raw = raw.chain(VEIN_ORES).chain(GATHERED);
    let have = reachable_from(&items, &recipes, raw, |_| true).unwrap();
    let wanted = wanted();
    assert!(wanted.len() > 300, "工厂支线只读到 {} 条条件", wanted.len());
    let missing: Vec<_> = wanted
        .into_iter()
        .filter(|(_, keys)| !keys.iter().any(|k| have.contains(k)))
        .collect();
    assert!(missing.is_empty(), "任务要的东西做不出来：{missing:?}");
}
