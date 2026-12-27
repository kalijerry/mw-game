//! 地貌带特产各自的一道工序（数量与工时全部暂定）。赤晶和胶汁藤的压碎配方在 `source_recipes`。

use serde_json::{json, Value};

use super::super::balance::{energy_for, station_balance, PROVISIONAL_PREFIX};

/// `(特产名称, 工位, 投料件数, 产物, 产出件数)`；投料是 `specialty_<名称>`。
const RECIPES: &[(&str, &str, u32, &str, u32)] = &[
    ("frost_moss", "furnace", 4, "fertilizer", 2),
    ("resin_knot", "press", 2, "glue", 1),
    ("saltbush", "furnace_t2", 2, "soda_ash", 1),
    ("blue_flax", "wire_drawer_t1", 2, "fiber", 6),
    ("heather", "centrifuge_t2", 4, "dye_violet", 4),
    ("water_willow", "press", 4, "paper", 4),
    ("peat_clod", "furnace_t2", 2, "powder_carbon", 4),
    ("snow_salt", "washer_t1", 2, "salt", 4),
    ("magnet_weed", "separator_t3", 4, "iron_dust", 4),
    ("oil_spike", "centrifuge_t2", 4, "fat", 2),
    ("nectar_cup", "centrifuge_t2", 2, "sugar", 3),
    ("tannin_bark", "press", 3, "insulation_layer", 1),
    ("latex_gourd", "centrifuge_t2", 3, "powder_rubber", 2),
    ("wax_berry", "furnace", 3, "candle", 2),
    ("birch_curl", "former_t1", 4, "insulator", 2),
    ("gilt_fungus", "crusher", 2, "fertilizer_rich", 1),
];

/// 工时毫秒。
const TIME_MS: u64 = 4000;

/// 可接入的特产工序。缺料或缺工位的跳过。
pub(super) fn recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    RECIPES
        .iter()
        .filter_map(|&(name, station, count, out, made)| {
            let input = format!("specialty_{name}");
            if !exists(&input) || !exists(out) {
                return None;
            }
            // 基础熔炉烧燃料，不耗电。
            let energy = if station == "furnace" {
                0
            } else {
                energy_for(station_balance(station)?, TIME_MS)
            };
            Some(json!({
                "id": format!("{PROVISIONAL_PREFIX}specialty_{name}"),
                "station": station,
                "output": {"item": out, "count": made},
                "inputs": [{"item": input, "count": count}],
                "time_ms": TIME_MS,
                "energy": energy
            }))
        })
        .collect()
}
