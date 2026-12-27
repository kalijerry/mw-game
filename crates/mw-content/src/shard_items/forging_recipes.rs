//! 铁器时代锻砧（`base:anvil`）的暂定锻打配方（待平衡）。
//!
//! 玩家在通电或蒸汽机器之前，可在锻砧上把金属锭手工打成板、杆等半成品：
//! - 锻板：3 锭成 2 板（与 `mw-machine::industry_materials_8::hammer_plates` 一致）；
//! - 锻杆：1 锭成 1 杆（与 `mw-machine::industry_materials_8::file_rods` 一致）。
//!
//! 锻砧为 0 档无电工位（功率 0、能耗 0）；损耗碎粉返还数量与耗时待设计确认，
//! 这里不编造副产碎粉数量，也不改动任何已合入的机器配方。编号带 `shardm_forge_` 前缀。

use serde_json::{json, Value};

use super::balance::{energy_for, station_balance, PROVISIONAL_PREFIX};

/// 锻砧工位名。
pub const ANVIL_STATION: &str = "anvil";

/// 锻板每批投入的锭数。
pub const FORGE_PLATE_INGOTS: u32 = 3;
/// 锻板每批产出的板数。
pub const FORGE_PLATE_OUTPUT: u32 = 2;
/// 锻板暂定工时，单位毫秒。
pub const FORGE_PLATE_MS: u64 = 3_000;

/// 锻杆每批投入的锭数。
pub const FORGE_ROD_INGOTS: u32 = 1;
/// 锻杆每批产出的杆数。
pub const FORGE_ROD_OUTPUT: u32 = 1;
/// 锻杆暂定工时，单位毫秒。
pub const FORGE_ROD_MS: u64 = 2_000;

/// 蒸汽锤工位名：和锻砧同一套料率，接传动轴自己打。
pub const HAMMER_STATION: &str = "steam_hammer_t3";

/// 可在锻砧上锻打的铁器/过渡金属：`(金属短名, 锭键, 板键, 杆键)`。
/// 覆盖基础十种材料（copper/tin/lead/zinc/bronze/iron/gold/silver/nickel/steel）
/// 以及蒸汽过渡所需的黄铜（brass）。
const METALS: &[(&str, &str, &str, &str)] = &[
    ("iron", "iron_ingot", "iron_plate", "iron_rod"),
    ("copper", "copper_ingot", "copper_plate", "copper_rod"),
    ("tin", "ingot_tin", "plate_tin", "rod_tin"),
    ("lead", "ingot_lead", "plate_lead", "rod_lead"),
    ("zinc", "ingot_zinc", "plate_zinc", "rod_zinc"),
    ("bronze", "ingot_bronze", "plate_bronze", "rod_bronze"),
    ("brass", "ingot_brass", "plate_brass", "rod_brass"),
    ("gold", "ingot_gold", "plate_gold", "rod_gold"),
    ("silver", "ingot_silver", "plate_silver", "rod_silver"),
    ("nickel", "ingot_nickel", "plate_nickel", "rod_nickel"),
    ("steel", "ingot_steel", "plate_steel", "rod_steel"),
];

/// 生成锻砧与蒸汽锤的锻板、锻杆配方。`exists` 判断物品键是否已登记，缺料的条目跳过。
pub fn forging_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let mut out = Vec::with_capacity(METALS.len() * 4);
    // 锻砧的编号保持原样，蒸汽锤的另加前缀。
    for (station, tag, speed) in [(ANVIL_STATION, "forge", 1), (HAMMER_STATION, "hammer", 2)] {
        let Some(b) = station_balance(station) else {
            continue;
        };
        let (plate_ms, rod_ms) = (FORGE_PLATE_MS / speed, FORGE_ROD_MS / speed);
        for &(metal, ingot, plate, rod) in METALS {
            if !exists(ingot) {
                continue;
            }
            if exists(plate) {
                out.push(json!({
                    "id": format!("{PROVISIONAL_PREFIX}{tag}_{metal}_plate"),
                    "station": station,
                    "inputs": [{"item": ingot, "count": FORGE_PLATE_INGOTS}],
                    "output": {"item": plate, "count": FORGE_PLATE_OUTPUT},
                    "time_ms": plate_ms,
                    "energy": energy_for(b, plate_ms),
                }));
            }
            if exists(rod) {
                out.push(json!({
                    "id": format!("{PROVISIONAL_PREFIX}{tag}_{metal}_rod"),
                    "station": station,
                    "inputs": [{"item": ingot, "count": FORGE_ROD_INGOTS}],
                    "output": {"item": rod, "count": FORGE_ROD_OUTPUT},
                    "time_ms": rod_ms,
                    "energy": energy_for(b, rod_ms),
                }));
            }
        }
    }
    out
}
