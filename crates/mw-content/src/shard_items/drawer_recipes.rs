//! 换算抽屉的暂定合成配方（待平衡）：四块木板、四根滑轨和一个换算芯。

use serde_json::{json, Value};

use super::balance::PROVISIONAL_PREFIX;

mod apiary;

/// 抽屉工作台配方与蜂场配件配方；缺料的整条跳过。
pub(super) fn drawer_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let mut rows = apiary::apiary_recipes(exists);
    if ![
        "drawer_convert",
        "plank",
        "part_drawer_slide",
        "part_convert_core",
    ]
    .iter()
    .all(|key| exists(key))
    {
        return rows;
    }
    rows.push(
        json!({"id": format!("{PROVISIONAL_PREFIX}drawer_convert"), "station": "workbench",
        "shape": ["PIP", "ICI", "PIP"],
        "key": {"P": "plank", "I": "part_drawer_slide", "C": "part_convert_core"},
        "output": {"item": "drawer_convert", "count": 1}}),
    );
    rows
}
