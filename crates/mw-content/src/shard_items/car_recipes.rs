//! 汽车厂要的橡胶板、涂料和一级电池组从哪来（待平衡）。
//!
//! 橡胶板和涂料各有两条路：塑料粉来自炼化厂，是快的；树脂到处都有，是慢的。一级电池组可以用铅板
//! 直接装，也可以拿电池厂的二级电池组拆分。编号带 `shardm_` 前缀。

use serde_json::{json, Value};

use super::balance::PROVISIONAL_PREFIX;

/// 工时（毫秒）与能耗。
const TIME_MS: u64 = 4000;
const ENERGY: u64 = 80;

/// 编号后缀、产物与件数、配料；都在装配机里做。
type Row = (
    &'static str,
    (&'static str, u32),
    &'static [(&'static str, u32)],
);

const ROWS: [Row; 6] = [
    (
        "rubber_from_plastic",
        ("plate_rubber", 4),
        &[("powder_plastic", 2), ("powder_coal", 1)],
    ),
    (
        "rubber_from_resin",
        ("plate_rubber", 1),
        &[("resin", 2), ("powder_coal", 1)],
    ),
    (
        "paint_from_plastic",
        ("paint_white", 4),
        &[("powder_plastic", 1), ("dye_white", 1)],
    ),
    (
        "paint_from_resin",
        ("paint_white", 1),
        &[("resin", 1), ("dye_white", 1)],
    ),
    (
        "pack_from_lead",
        ("battery_pack_t1", 1),
        &[("plate_lead", 4), ("copper_plate", 2)],
    ),
    (
        "pack_split",
        ("battery_pack_t1", 4),
        &[("battery_pack_t2", 1), ("plate_steel", 1)],
    ),
];

/// 逐条给出；缺任何一样料或产物没登记的那一条跳过。
pub(super) fn car_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    ROWS.iter()
        .filter(|(_, out, inputs)| exists(out.0) && inputs.iter().all(|i| exists(i.0)))
        .map(|&(key, (item, count), inputs)| {
            let inputs: Vec<_> = inputs
                .iter()
                .map(|&(item, count)| json!({"item": item, "count": count}))
                .collect();
            json!({"id": format!("{PROVISIONAL_PREFIX}{key}"), "station": "assembler",
                "output": {"item": item, "count": count},
                "inputs": inputs, "time_ms": TIME_MS, "energy": ENERGY})
        })
        .collect()
}
