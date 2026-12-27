//! 酸与硝化线在物品侧的部分（暂定）：硝化中间体和纯碱，拿硝化中间体配炸药、拿纯碱熔玻璃。
//! 化工控制器上的流体配方在 `data/acid_chem.json`。

use serde_json::{json, Value};

use super::super::balance::PROVISIONAL_PREFIX;

/// 硝化中间体和制磷酸副产石膏的物品行。纯碱沿用玻璃厂已有的物品。
pub(in crate::shard_items) fn acid_item_rows() -> Vec<Value> {
    vec![
        json!({"key": "nitro_compound", "name": "硝化中间体", "category": "material",
        "max_stack": super::super::DEFAULT_STACK, "color": 0xD8_B0_60}),
        json!({"key": "xray_film", "name": "射线胶片", "category": "material",
        "max_stack": super::super::DEFAULT_STACK, "color": 0x50_60_70}),
        json!({"key": "gypsum", "name": "石膏", "category": "material",
        "max_stack": super::super::DEFAULT_STACK, "color": 0xE8_E4_D8}),
    ]
}

/// 装配机熔纯碱玻璃：一批出的玻璃比单烧沙子多（暂定）。
const SODA_GLASS: u32 = 6;

/// 石膏抹墙：不用熟石灰灰浆，石膏配木板直接出白灰墙（暂定）。
const GYPSUM_WALL: u32 = 8;

/// 硝化中间体配炸药、纯碱熔玻璃、石膏做白灰墙；缺任何一种料或成品的那条不给。
pub(super) fn acid_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let all = |keys: &[&str]| keys.iter().all(|k| exists(k));
    let mut out = Vec::new();
    if all(&["nitro_compound", "sand", "tnt"]) {
        out.push(
            json!({"id": format!("{PROVISIONAL_PREFIX}tnt_nitro"), "station": "workbench",
            "shape": ["SNS", "NSN", "SNS"], "key": {"S": "sand", "N": "nitro_compound"},
            "output": {"item": "tnt", "count": 8}}),
        );
    }
    if all(&["soda_ash", "sand", "glass"]) {
        out.push(
            json!({"id": format!("{PROVISIONAL_PREFIX}soda_glass"), "station": "assembler",
            "output": {"item": "glass", "count": SODA_GLASS},
            "inputs": [{"item": "soda_ash", "count": 1}, {"item": "sand", "count": 4}],
            "time_ms": 4000, "energy": 120}),
        );
    }
    if all(&["gypsum", "plank", "lime_plaster_wall"]) {
        out.push(
            json!({"id": format!("{PROVISIONAL_PREFIX}gypsum_wall"), "station": "assembler",
            "output": {"item": "lime_plaster_wall", "count": GYPSUM_WALL},
            "inputs": [{"item": "gypsum", "count": 1}, {"item": "plank", "count": 4}],
            "time_ms": 4000, "energy": 80}),
        );
    }
    out
}
