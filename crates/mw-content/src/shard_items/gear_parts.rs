//! 背囊和模块装备的物品定义、部件配方。

use mw_items::tools_expedition_pack_later::PACK_SLOTS;
use serde_json::{json, Value};

mod armor;
mod tool;

/// 背囊、护甲胚、工具胚补上各自要带的定义；其他物品原样返回。
pub(super) fn frame_item(key: &str, mut item: Value) -> Value {
    if key == "pack_expedition" {
        item["category"] = json!("tool");
        item["max_stack"] = json!(1);
        item["expand"] = json!({"kind": "pack", "slots": PACK_SLOTS});
        return item;
    }
    tool::frame_item(key, armor::frame_item(key, item))
}

/// 两套部件的配方。`exists` 判断物品键是否已登记，缺料的跳过。
pub(super) fn recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let mut out = armor::armor_part_recipes(exists);
    out.extend(tool::tool_part_recipes(exists));
    out
}
