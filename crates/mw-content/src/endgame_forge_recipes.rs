//! 熔星炉的生存配方（暂定，待平衡）。
//!
//! 时代：熔星炉是“超越”时代的标志建筑，本体用智能时代（6 档）的料造，点燃即算进入超越；
//! 等离子舱用 7 档的料。成千上万格的结构块只收便宜材料，贵料只放在核心部件上。
//! 控制器的配方在终局分档提量里（`endgame_scale`），不在这张表。
//! 星熔合金要靠它才炼得出，所以这里哪一项都不收星熔合金。
//! 钨（`ore_tungsten`）由远外域矿床产出并在 `furnace_t2` 熔炼（`source_recipes.rs`）；
//! 铂（`ingot_platinum`）按决策 0014 D5 暂不设原生矿方块，经 `centrifuge_t2` 从镍锭离心获得；
//! 钛液（`molten_titanium`）可由 `electrolyzer_t4` 电解砂产出（`shell_chem.json`）。

use crate::shard_items::{assembled_cost, energy_for_time, PROVISIONAL_PREFIX};
use serde_json::{json, Value};

/// 装配工位。
const STATION: &str = "assembler";
/// 工时按几档装配件算：部件主要是智能时代的料。
const TIER: u8 = 6;

pub(crate) type Inputs = &'static [(&'static str, u64)];

macro_rules! drill {
    ($o:literal, $c:literal, $d:literal, $b:literal) => {
        ($o, 1, &[($c, 2), ($d, 1), ($b, 1)])
    };
}

/// `(产出, 份数, 配料)`。
pub const FORGE_RECIPES: &[(&str, u64, Inputs)] = &[
    // 区域取芯钻：各级用同级机壳、传动件和控制板。
    drill!("core_drill_t1", "casing_t1", "drive_t1", "control_board_t1"),
    drill!("core_drill_t2", "casing_t2", "drive_t2", "control_board_t2"),
    drill!("core_drill_t3", "casing_t3", "drive_t3", "control_board_t3"),
    drill!("core_drill_t4", "casing_t4", "drive_t4", "control_board_t4"),
    drill!("core_drill_t5", "casing_t5", "drive_t5", "control_board_t5"),
    drill!("core_drill_t6", "casing_t6", "drive_t6", "control_board_t6"),
    drill!("core_drill_t7", "casing_t7", "drive_t7", "control_board_t7"),
    // 结构与装饰块。
    ("deco_vault_pillar", 16, &[("stone", 8), ("iron_plate", 1)]),
    ("deco_vault_plinth", 16, &[("stone", 16)]),
    (
        "deco_star_ceramic_block",
        16,
        &[("brick", 8), ("quartz", 2)],
    ),
    ("deco_star_ceramic_brick", 16, &[("brick", 12)]),
    (
        "deco_star_ceramic_pillar",
        16,
        &[("brick", 8), ("stone", 8)],
    ),
    (
        "deco_stellar_alloy_block",
        16,
        &[("stone", 8), ("plate_tungsten", 1)],
    ),
    (
        "deco_stellar_alloy_grate",
        16,
        &[("iron_plate", 4), ("plate_tungsten", 1)],
    ),
    (
        "deco_primal_alloy_block",
        16,
        &[("stone", 8), ("iron_plate", 4)],
    ),
    ("deco_star_forge_catwalk", 16, &[("iron_plate", 4)]),
    ("fence_steel", 16, &[("plate_steel", 2)]),
    (
        "deco_void_glass_block",
        8,
        &[("glass", 8), ("iron_plate", 1)],
    ),
    ("deco_star_lamp", 8, &[("glass", 4), ("wire", 4)]),
    (
        "deco_resolver_ring_lamp",
        8,
        &[("glass", 4), ("wire", 4), ("quartz", 1)],
    ),
    (
        "deco_star_forge_sun_model",
        8,
        &[("glass", 8), ("wire", 2), ("brick", 2)],
    ),
    // 炉心与线圈。
    (
        "catalyst_forge_coil_t6",
        1,
        &[("wire", 8), ("plate_tungsten", 1), ("polyimide_film", 2)],
    ),
    (
        "star_forge_core_shell",
        8,
        &[("iron_plate", 8), ("plate_tungsten", 1)],
    ),
    (
        "star_forge_core",
        1,
        &[("casing_t6", 8), ("control_board_t6", 4)],
    ),
    // 控制台、口与舱。
    (
        "star_forge_module_socket",
        1,
        &[("casing_t6", 1), ("iron_plate", 4)],
    ),
    (
        "star_forge_ignitor",
        1,
        &[("casing_t6", 2), ("control_board_t6", 2)],
    ),
    (
        "star_forge_burn_console",
        1,
        &[("casing_t6", 2), ("control_board_t6", 3)],
    ),
    (
        "star_forge_upgrade_console",
        1,
        &[("casing_t6", 3), ("control_board_t6", 2)],
    ),
    (
        "star_forge_fuel_port",
        1,
        &[("casing_t6", 2), ("drive_t6", 1)],
    ),
    (
        "star_forge_item_in",
        1,
        &[("casing_t6", 2), ("actuator_t6", 1)],
    ),
    (
        "star_forge_item_out",
        1,
        &[("casing_t6", 2), ("actuator_t6", 1), ("iron_plate", 1)],
    ),
    (
        "star_forge_hot_out",
        1,
        &[("casing_t6", 2), ("actuator_t6", 1), ("brick", 4)],
    ),
    (
        "star_forge_fluid_in",
        1,
        &[("casing_t6", 2), ("drive_t6", 1), ("glass", 4)],
    ),
    (
        "star_forge_molten_out",
        1,
        &[("casing_t6", 2), ("drive_t6", 1), ("brick", 4)],
    ),
    (
        "dense_compressor",
        1,
        &[
            ("casing_t5", 4),
            ("control_board_t5", 2),
            ("actuator_t5", 4),
        ],
    ),
    (
        "particle_collector",
        1,
        &[("casing_t5", 4), ("control_board_t5", 4), ("drive_t5", 2)],
    ),
    (
        "star_fuel_synthesizer",
        1,
        &[
            ("casing_t6", 4),
            ("control_board_t6", 2),
            ("actuator_t6", 2),
        ],
    ),
    (
        "star_fuel_feedstock",
        10,
        &[("powder_coal", 4), ("powder_sulfur", 1)],
    ),
    (
        "resolver_medium_mixer",
        1,
        &[("casing_t5", 4), ("control_board_t5", 2), ("drive_t5", 2)],
    ),
    (
        "hot_medium_cooler",
        1,
        &[
            ("casing_t5", 4),
            ("control_board_t5", 2),
            ("actuator_t5", 2),
        ],
    ),
    (
        "star_forge_plasma_out",
        1,
        &[("casing_t6", 2), ("drive_t6", 2)],
    ),
    (
        "star_forge_energy_port_t6",
        1,
        &[("casing_t6", 2), ("control_board_t6", 1)],
    ),
    (
        "star_forge_smelt_bay",
        1,
        &[
            ("casing_t6", 4),
            ("control_board_t6", 2),
            ("actuator_t6", 2),
        ],
    ),
    (
        "star_forge_molten_bay",
        1,
        &[("casing_t6", 4), ("control_board_t6", 2), ("drive_t6", 2)],
    ),
    (
        "star_forge_plasma_bay",
        1,
        &[
            ("casing_t7", 4),
            ("control_board_t7", 2),
            ("actuator_t7", 2),
        ],
    ),
];

/// 按结构件角色与最高用料档位区分工时/能耗。
pub(crate) fn recipe_tier(made: &str, inputs: Inputs) -> u8 {
    let suf = |k: &str| {
        k.rsplit_once("_t")
            .and_then(|(_, t)| t.parse().ok())
            .filter(|t| (1..=7).contains(t))
    };
    if made.starts_with("deco_") || matches!(made, "fence_steel" | "star_fuel_feedstock") {
        return 2;
    }
    if made == "star_forge_core_shell" {
        return 4;
    }
    inputs
        .iter()
        .filter_map(|&(k, _)| suf(k))
        .chain(suf(made))
        .max()
        .unwrap_or(TIER)
}

/// 上表的配方行，按档位计算 `time_ms` 与 `energy`。
pub fn forge_recipes() -> Vec<Value> {
    FORGE_RECIPES
        .iter()
        .chain(crate::endgame_resolver_recipes::RESOLVER_RECIPES)
        .chain(crate::endgame_catalyst_recipes::CATALYST_RECIPES)
        .map(|&(made, count, inputs)| {
            let time_ms = assembled_cost(recipe_tier(made, inputs)).time_ms;
            let inputs: Vec<Value> = inputs
                .iter()
                .map(|&(item, n)| json!({"item": item, "count": n}))
                .collect();
            json!({
                "id": format!("{PROVISIONAL_PREFIX}endgame_{made}"),
                "station": STATION,
                "output": {"item": made, "count": count},
                "inputs": inputs,
                "time_ms": time_ms,
                "energy": energy_for_time(time_ms),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recipes_scale_time_and_energy_by_tier() {
        let rows = forge_recipes();
        let f = |k: &str, s: &str| {
            let r = rows.iter().find(|v| v["output"]["item"] == k).unwrap();
            r[s].as_u64().unwrap()
        };
        assert!(f("deco_vault_plinth", "time_ms") < f("core_drill_t3", "time_ms"));
        assert!(f("core_drill_t1", "time_ms") < f("core_drill_t5", "time_ms"));
        assert!(f("core_drill_t5", "time_ms") < f("star_forge_smelt_bay", "time_ms"));
        assert!(f("star_forge_smelt_bay", "time_ms") < f("star_forge_plasma_bay", "time_ms"));
        assert!(f("star_forge_smelt_bay", "energy") < f("star_forge_plasma_bay", "energy"));
        assert_eq!(
            f("resolver_compress_ring_t1", "time_ms"),
            f("core_drill_t3", "time_ms")
        );
        assert_eq!(
            f("catalyst_precursor_t7", "time_ms"),
            f("core_drill_t7", "time_ms")
        );
    }
}
