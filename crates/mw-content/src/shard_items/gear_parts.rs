//! 模块护甲与模块工具：胚件在物品表里的定义，和部件配方。

use serde_json::Value;

mod armor;
mod tool;

/// 护甲胚、工具胚补上各自要带的定义；其他物品原样返回。
pub(super) fn frame_item(key: &str, item: Value) -> Value {
    tool::frame_item(key, armor::frame_item(key, item))
}

/// 两套部件的配方。`exists` 判断物品键是否已登记，缺料的跳过。
pub(super) fn recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let mut out = armor::armor_part_recipes(exists);
    out.extend(tool::tool_part_recipes(exists));
    out
}
