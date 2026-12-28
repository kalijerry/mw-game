//! 厂房里的每一样方块，生存模式都要造得出来：设备、终端、配套柜子和图纸上的每一格。
//!
//! 加了设备或图纸而没给配方、或者配料从原料走不通，这里会点名。

use std::collections::BTreeSet;

use mw_items::{ItemRegistry, RecipeRegistry};

use super::{plant_steps, shared, PLANTS};
use crate::hall_print::HALL_PRINTS;

/// 图纸上的方块名对应哪种物品：去掉朝向；点亮的灯放的是灯本身。
fn item_key(name: &str) -> &str {
    let base = name.split_once(':').map_or(name, |(base, _)| base);
    mw_world::glow::base_name(base)
}

/// 全部厂房用得到的方块名，不带 `base:` 和朝向。
fn plant_blocks() -> BTreeSet<&'static str> {
    let mut out: BTreeSet<_> = shared::MODULES.iter().map(|m| m.0).collect();
    for plant in PLANTS {
        out.insert(plant.terminal);
        out.extend(plant.steps.iter().map(|s| s.block));
    }
    for print in HALL_PRINTS {
        let names = print.layout().into_values();
        out.extend(names.map(item_key));
    }
    out
}

/// 生存模式下的整张物品表和配方表。
pub(super) fn survival_table() -> (ItemRegistry, RecipeRegistry) {
    let extra = super::tests::vehicle_items();
    mw_content::plant_items_with(&extra).unwrap()
}

/// 配方表拿得到的东西，再加上设备和投料都齐了的工位配方和厂房工序产物，推到不动点。
/// 只看物品，不看流体、电力和洁净度。
pub(super) fn have_with_plants(items: &ItemRegistry, recipes: &RecipeRegistry) -> BTreeSet<String> {
    let mut raw: BTreeSet<&str> = mw_content::survival::RAW.split_whitespace().collect();
    // 尾砂是洗矿副产，不在单产物配方表里，当外部供料（重砂从它淘出来）。
    raw.insert("tailings");
    // 工艺图纸由时代工程结给，不在配方表里；工程要的货够不够得到由客户端 era_parts 查。
    raw.extend([
        "era_plan_electric",
        "era_plan_info",
        "era_plan_smart",
        "era_plan_beyond",
    ]);
    // 白桦树皮卷在世界里采，灰釉（瓷绝缘子用）从它烧出来。
    raw.insert("specialty_birch_curl");
    let stations = mw_content::station_book().unwrap();
    loop {
        let seeds = raw.iter().copied();
        let have = mw_content::survival::reachable_from(items, recipes, seeds, |_| true).unwrap();
        let before = raw.len();
        for f in stations.fluids() {
            let station = stations.worker(f).unwrap_or(&f.station);
            if have.contains(station) && f.items_in.iter().all(|(k, _)| have.contains(k)) {
                let made = f.items_out.iter().map(|(k, _)| k.as_str());
                raw.extend(made.filter_map(|k| items.id(k).map(|i| items.get(i).key.as_str())));
            }
        }
        for step in plant_steps() {
            if have.contains(step.block) && step.inputs.iter().all(|(k, _)| have.contains(*k)) {
                let made = step.outputs.iter().map(|(k, _)| *k);
                raw.extend(made.filter(|k| items.id(k).is_some()));
            }
        }
        if raw.len() == before {
            return have;
        }
    }
}

#[test]
fn every_plant_block_can_be_built_in_survival() {
    let (items, recipes) = survival_table();
    let have = have_with_plants(&items, &recipes);
    let lost: Vec<_> = plant_blocks()
        .into_iter()
        .filter(|b| !have.contains(*b))
        .collect();
    assert!(lost.is_empty(), "生存里造不出来：{lost:?}");
}
