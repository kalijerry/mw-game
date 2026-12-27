//! 两三种地貌带特产合起来的工序（数量与工时全部暂定）：同样的主料出得更多。
//! 产物都是已有物品，常规做法照旧，不合特产也能通关。

use serde_json::{json, Value};

use super::super::balance::PROVISIONAL_PREFIX;

/// `(编号, 投料, 产物, 产出件数)`；都在装配机上做。
type Mix = (
    &'static str,
    &'static [(&'static str, u32)],
    &'static str,
    u32,
);

const RECIPES: &[Mix] = &[
    (
        "enamel_wire",
        &[
            ("specialty_blue_flax", 1),
            ("specialty_tannin_bark", 1),
            ("copper_ingot", 2),
        ],
        "wire",
        6,
    ),
    (
        "resin_board",
        &[
            ("specialty_resin_knot", 4),
            ("specialty_magnet_weed", 2),
            ("iron_ingot", 2),
            ("wire", 2),
        ],
        "circuit",
        4,
    ),
    (
        "vine_seal",
        &[("specialty_resin_vine", 2), ("specialty_tannin_bark", 1)],
        "part_seal_ring",
        8,
    ),
    (
        "gourd_sheet",
        &[("specialty_latex_gourd", 3), ("specialty_peat_clod", 1)],
        "plate_rubber",
        4,
    ),
    (
        "waxed_cloth",
        &[("specialty_blue_flax", 3), ("specialty_wax_berry", 1)],
        "cloth",
        4,
    ),
    (
        "oil_reagent",
        &[("specialty_oil_spike", 1), ("specialty_peat_clod", 1)],
        "flotation_reagent",
        6,
    ),
    (
        "flux_glass",
        &[
            ("specialty_saltbush", 1),
            ("specialty_snow_salt", 1),
            ("sand", 4),
        ],
        "glass",
        8,
    ),
    (
        "greased_plate",
        &[
            ("specialty_oil_spike", 1),
            ("specialty_wax_berry", 1),
            ("iron_ingot", 4),
        ],
        "iron_plate",
        6,
    ),
    (
        "sand_cast_gear",
        &[
            ("specialty_magnet_weed", 1),
            ("specialty_peat_clod", 1),
            ("iron_ingot", 6),
        ],
        "gear",
        4,
    ),
    (
        "peat_smelt",
        &[
            ("specialty_saltbush", 1),
            ("specialty_peat_clod", 1),
            ("iron_ore", 4),
        ],
        "iron_ingot",
        6,
    ),
    (
        "lined_shaft",
        &[
            ("specialty_birch_curl", 1),
            ("specialty_resin_knot", 1),
            ("iron_ingot", 1),
        ],
        "drive_shaft",
        8,
    ),
    (
        "bark_torch",
        &[("specialty_wax_berry", 1), ("specialty_birch_curl", 1)],
        "torch",
        12,
    ),
    (
        "marsh_rope",
        &[("specialty_heather", 2), ("specialty_water_willow", 2)],
        "rope",
        6,
    ),
    (
        "flower_compost",
        &[
            ("specialty_frost_moss", 2),
            ("specialty_gilt_fungus", 1),
            ("specialty_nectar_cup", 1),
        ],
        "fertilizer_rich",
        4,
    ),
    (
        "crystal_signal",
        &[("specialty_red_crystal", 1), ("copper_ingot", 2)],
        "signal_wire",
        12,
    ),
];

const STATION: &str = "assembler";
/// 工时毫秒。
const TIME_MS: u64 = 4000;
/// 耗能与其他装配配方一致。
const ENERGY: u64 = 120;

/// 可接入的组合工序。缺料的跳过。
pub(super) fn recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    RECIPES
        .iter()
        .filter(|(_, inputs, out, _)| exists(out) && inputs.iter().all(|(i, _)| exists(i)))
        .map(|&(name, inputs, out, made)| {
            let inputs: Vec<Value> = inputs
                .iter()
                .map(|&(item, count)| json!({"item": item, "count": count}))
                .collect();
            json!({
                "id": format!("{PROVISIONAL_PREFIX}blend_{name}"),
                "station": STATION,
                "output": {"item": out, "count": made},
                "inputs": inputs,
                "time_ms": TIME_MS,
                "energy": ENERGY
            })
        })
        .collect()
}
