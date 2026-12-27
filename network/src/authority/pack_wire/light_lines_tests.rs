//! 轻量版的魔法、农牧、蜂场和战斗：基础设备不靠二档以上机器，也不吃工业中后段材料。

use mw_content::survival::{reachable_from, HOME_RAW, VAULT_RAW};
use mw_items::{ItemRegistry, RecipeRegistry};
use std::collections::BTreeSet;

/// 本文件核对的差异。
const FILES: [&str; 3] = [
    include_str!("../../../../crates/mw-packs/data/editions/light/recipes/magic.json"),
    include_str!("../../../../crates/mw-packs/data/editions/light/recipes/bio.json"),
    include_str!("../../../../crates/mw-packs/data/editions/light/recipes/combat.json"),
];

/// 这几条线的站点前缀。
const LINES: [&str; 9] = [
    "base:essence_",
    "base:infusion_",
    "base:apiary_",
    "base:farm_",
    "base:greenhouses",
    "base:kitchen_",
    "base:culture",
    "base:flower_generator",
    "base:beam_",
];

/// 站点在用、两个版本都还没有合成配方的方块，由各线的内容单补。
const NO_RECIPE: [&str; 2] = ["farm_manager_t2", "apiary_industrial_t3"];

/// 只当加工设备用、没有站点的农牧和基因设备。
const BENCHES: [&str; 9] = [
    "centrifuge_t1",
    "sawmill_t1",
    "drying_rack",
    "spinner",
    "loom",
    "sampler_t2",
    "injector_t2",
    "incubator_t2",
    "acclimator_t3",
];

fn light_without(pack: Option<&str>) -> (ItemRegistry, RecipeRegistry) {
    let mut ordered = mw_packs::builtin().manifests();
    ordered.retain(|m| Some(m.id) != pack);
    ordered.extend(mw_packs::Edition::Light.manifest());
    super::build(&mw_runtime::PackPlan { ordered }).unwrap()
}

/// 这几条线的全部设备方块：上面各站点绑定的方块，加魔法站点和加工设备。
fn devices() -> BTreeSet<String> {
    let sites = mw_packs::pack_sites().sites;
    let mine = sites.iter().filter(|s| {
        LINES.iter().any(|p| s.target.starts_with(p))
            || (s.target.ends_with("_site") && s.target != "base:ritual_altar_site")
            || s.block == "base:ritual_altar"
    });
    let blocks = mine.filter_map(|s| s.block.strip_prefix("base:"));
    blocks
        .chain(BENCHES)
        .filter(|b| !NO_RECIPE.contains(b))
        .map(str::to_owned)
        .collect()
}

#[test]
fn line_devices_need_no_second_tier_machine() {
    let (items, recipes) = light_without(None);
    let raw = HOME_RAW
        .split_whitespace()
        .chain(VAULT_RAW.split_whitespace());
    let first_tier = |s: &str| !(2..=7).any(|t| s.ends_with(&format!("_t{t}")));
    let have = reachable_from(&items, &recipes, raw, first_tier).unwrap();
    let devices = devices();
    assert!(devices.len() > 60, "设备清单只剩 {}", devices.len());
    let missing: Vec<_> = devices.iter().filter(|k| !have.contains(*k)).collect();
    assert!(missing.is_empty(), "做不出来：{missing:?}");
}

#[test]
fn rewritten_recipes_drop_later_industrial_parts() {
    let banned = [
        "bronze",
        "brass",
        "steel",
        "aluminum",
        "titanium",
        "control_board",
    ];
    for file in FILES {
        let value: serde_json::Value = serde_json::from_str(file).unwrap();
        for entry in value["replace"].as_array().unwrap() {
            for key in entry["shapeless"].as_array().unwrap() {
                let key = key.as_str().unwrap();
                assert!(!banned.iter().any(|b| key.contains(b)), "{entry}");
            }
        }
    }
}

/// 可关的玩法包关掉以后，差异仍然对得上配方表。
#[test]
fn overrides_apply_with_optional_packs_off() {
    for pack in ["magic", "farm", "husbandry", "combat"] {
        light_without(Some(pack));
    }
}
