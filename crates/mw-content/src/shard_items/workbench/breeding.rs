//! 纤维编篮与彩绘玻璃。篮子使用农耕背包规则，玻璃沿用已有的透光方块。
use super::super::balance::PROVISIONAL_PREFIX;
use serde_json::{json, Value};

pub(super) fn recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    [
        ("tool_basket", ["S S", "FSF", "FFF"], "fiber", "stick", 1),
        (
            "glass_pigmented",
            [" F ", "FSF", " F "],
            "glass",
            "dye_red",
            4,
        ),
    ]
    .into_iter()
    .filter(|(out, _, a, b, _)| exists(out) && exists(a) && exists(b))
    .map(|(out, shape, a, b, n)| {
        json!({"id": format!("{PROVISIONAL_PREFIX}{out}"), "station": "workbench",
            "shape": shape, "key": {"F": a, "S": b}, "output": {"item": out, "count": n}})
    })
    .collect()
}
