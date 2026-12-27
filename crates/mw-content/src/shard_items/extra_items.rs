//! 由代码直接给出的额外物品：冷却器的热锭、混合机的混合粉、机房的算力单元、扩充的蜂巢、钨处理线的中间料。
//!
//! 它们没有对应的分片条目，所以不从分片读，而是在这里追加到物品表尾部；物品表里已有同名物品则不重复追加。

mod smart;

use std::collections::BTreeSet;

use serde_json::Value;

mod carbon_items;
mod catalytic_items;
mod driveworks;
mod electric_items;
mod machining;
mod motor;
mod photonic;
mod plating;
mod special_steel_items;
mod superalloy;
mod well_items;

use super::chem::item_rows as chem_item_rows;
use super::{
    cooler::hot_item_rows, mix_recipes::mix_item_rows, platinum_recipes,
    refine_items::push_refine_items, ShardReport,
};

/// 追加热锭与混合粉物品行，并记入 `report`。`shell_keys` 是已追加物品键的集合，用来避免重复。
pub(super) fn push_extra_items(
    items: &mut Vec<Value>,
    shell_keys: &mut BTreeSet<String>,
    is_known: &impl Fn(&str) -> bool,
    report: &mut ShardReport,
) {
    for (rows, hot) in [
        (hot_item_rows(), true),
        (mix_item_rows(), false),
        (chem_item_rows(), false),
    ] {
        for row in rows {
            let key = row["key"].as_str().unwrap_or_default().to_owned();
            if is_known(&key) || !shell_keys.insert(key) {
                continue;
            }
            items.push(row);
            if hot {
                report.hot_items_added += 1;
            } else {
                report.mix_items_added += 1;
            }
        }
    }
    for row in platinum_recipes::item_rows()
        .into_iter()
        .chain(super::workbench::acid_recipes::acid_item_rows())
        .chain(super::bee_combs::comb_item_rows())
        .chain(super::workbench::coke_recipes::item_rows())
        .chain(super::lab_recipes::sample_item_rows())
        .chain(super::ore_recipes::selective_item_rows())
        .chain(super::mine_recipes::item_rows())
        .chain(superalloy::superalloy_item_rows())
        .chain(photonic::photonic_item_rows())
        .chain(super::superheavy_recipes::item_rows())
        .chain(super::quantum_recipes::item_rows())
        .chain(super::textile_recipes::item_rows())
        .chain(super::era_gates::item_rows())
    {
        let key = row["key"].as_str().unwrap_or_default().to_owned();
        if !is_known(&key) && shell_keys.insert(key) {
            items.push(row);
        }
    }
    push_refine_items(items, shell_keys, is_known);
    for row in super::chip_board_recipes::materials() {
        let key = row["key"].as_str().unwrap_or_default();
        if !is_known(key) && shell_keys.insert(key.to_owned()) {
            items.push(row);
        }
    }
    electric_items::push_electric_items(items, shell_keys, is_known);
    well_items::push_well_items(items, shell_keys, is_known);
    catalytic_items::push_catalytic_items(items, shell_keys, is_known);
    special_steel_items::push_special_steel_items(items, shell_keys, is_known);
    carbon_items::push_carbon_items(items, shell_keys, is_known);
    // 钨处理线和总装线。
    for (key, name, color, icon) in [
        ("tungsten_concentrate", "钨精矿", 0x5A_5F_55),
        ("tungsten_oxide", "钨氧粉", 0xC9_B4_3C),
    ]
    .into_iter()
    .map(|(key, name, color)| (key, name, color, key))
    .chain(smart::MATERIALS.iter().copied())
    {
        if !is_known(key) && shell_keys.insert(key.to_owned()) {
            items.push(
                serde_json::json!({"key": key, "name": name, "category": "material",
                "max_stack": super::DEFAULT_STACK, "color": color, "icon": icon}),
            );
        }
    }
    // 机房控制器的产出记号；宿主每次推进后取走交给研究台，玩家手里一般见不到。
    let key = "compute_unit".to_owned();
    if !is_known(&key) && shell_keys.insert(key.clone()) {
        items.push(
            serde_json::json!({"key": key, "name": "算力单元", "category": "material",
            "max_stack": super::DEFAULT_STACK, "color": 0x3A_7B_D5}),
        );
    }
}
