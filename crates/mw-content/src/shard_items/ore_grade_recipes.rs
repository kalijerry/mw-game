//! 核心多金属（铁/铜/锡/锌/铅/银/铝土/铬/铀）洗选、尾砂分离与分级 `ore_chunk_*` 衔接配方。
//!
//! 遵循决策 0014 D3 与爆破不增产护栏：
//! - 铁/铜既有洗选与熔炼基准保留在 [`super::ore_recipes`]，本模块不改动任何铁/铜既有配方数值；
//! - 本模块补齐锡/锌/铅/银/铝土/铬/铀的洗选（3 → 2 精粉 + 1 尾砂）与铜及上述七金属的尾砂分离（4 → 1）；
//! - 导出四级品位 `Q10` 倍率、330 微份基准与九种核心金属到 `mw-mod-plant` 终端的全链路映射表，
//!   避免死端资源并保持质量守恒（不新增 `furnace_t2` 捷径绕过 T4 铝厂/化工流程）。

use serde_json::{json, Value};

use super::balance::{energy_for, station_balance, PROVISIONAL_PREFIX};
use super::ore_recipes::{
    SEPARATOR_STATION, SEP_INPUT, SEP_MAIN, SEP_MS, WASHER_STATION, WASH_INPUT, WASH_MAIN, WASH_MS,
    WASH_SIDE,
};

/// 单块常规矿石标准当量（微份）：与 `mw-worldgen::vein_grade` 及 `world-excavation-rig` 对齐。
pub const ORE_BASE_MICRO: u32 = 330;
/// 爆破破坏掉落上限（微份）：常规四分之一，禁止品位放大。
pub const ORE_BLAST_CAP_MICRO: u32 = ORE_BASE_MICRO / 4;

/// 四级品位壳层对应的定点采掘倍率（`Q10 = 1024` 为 1.00×）。
pub const GRADE_MULTIPLIERS_Q10: [(&str, u32, u32); 4] = [
    ("alteration", 0, 0),
    ("low_grade", 768, 248),
    ("standard", 1024, ORE_BASE_MICRO),
    ("rich", 1792, 578),
];

/// 单条核心金属加工桥接配方描述。
struct BridgeRecipe {
    tail: &'static str,
    station: &'static str,
    input: (&'static str, u32),
    main: (&'static str, u32),
    side: Option<(&'static str, u32)>,
    time_ms: u64,
}

/// 一条核心金属从矿脉采掘到工业终端的全链路说明。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoreMetalPath {
    /// 金属键名。
    pub metal: &'static str,
    /// 采掘矿块/矿石块（原矿或 `rig_*` 输出）。
    pub mined_item: &'static str,
    /// 洗选精粉产出键名。
    pub powder_item: &'static str,
    /// 尾砂副产键名。
    pub tailings_item: &'static str,
    /// 冶炼或下游工业终端键名。
    pub terminal: &'static str,
}

/// 九种核心金属全链路表（确保零死端资源）。
pub const CORE_METAL_PATHS: &[CoreMetalPath] = &[
    CoreMetalPath {
        metal: "iron",
        mined_item: "ore_chunk_iron",
        powder_item: "iron_dust",
        tailings_item: "tailings",
        terminal: "works_blast_furnace",
    },
    CoreMetalPath {
        metal: "copper",
        mined_item: "ore_chunk_copper",
        powder_item: "copper_dust",
        tailings_item: "tailings",
        terminal: "copper_charge",
    },
    CoreMetalPath {
        metal: "tin",
        mined_item: "ore_chunk_tin",
        powder_item: "powder_tin",
        tailings_item: "tailings",
        terminal: "ingot_tin",
    },
    CoreMetalPath {
        metal: "zinc",
        mined_item: "ore_chunk_zinc",
        powder_item: "powder_zinc",
        tailings_item: "tailings",
        terminal: "ingot_zinc",
    },
    CoreMetalPath {
        metal: "lead",
        mined_item: "ore_chunk_lead",
        powder_item: "powder_lead",
        tailings_item: "tailings",
        terminal: "ingot_lead",
    },
    CoreMetalPath {
        metal: "silver",
        mined_item: "ore_chunk_silver",
        powder_item: "powder_silver",
        tailings_item: "tailings",
        terminal: "ingot_silver",
    },
    CoreMetalPath {
        metal: "bauxite",
        mined_item: "ore_bauxite",
        powder_item: "powder_aluminum",
        tailings_item: "tailings",
        terminal: "alum_digester_t4",
    },
    CoreMetalPath {
        metal: "chromium",
        mined_item: "ore_chromium",
        powder_item: "powder_chromium",
        tailings_item: "tailings",
        terminal: "ingot_chromium",
    },
    CoreMetalPath {
        metal: "uranium",
        mined_item: "ore_uranium",
        powder_item: "powder_uranium",
        tailings_item: "tailings",
        terminal: "ingot_uranium",
    },
];

const fn wash(tail: &'static str, input: &'static str, main: &'static str) -> BridgeRecipe {
    BridgeRecipe {
        tail,
        station: WASHER_STATION,
        input: (input, WASH_INPUT),
        main: (main, WASH_MAIN),
        side: Some(("tailings", WASH_SIDE)),
        time_ms: WASH_MS,
    }
}

const fn sep(tail: &'static str, main: &'static str) -> BridgeRecipe {
    BridgeRecipe {
        tail,
        station: SEPARATOR_STATION,
        input: ("tailings", SEP_INPUT),
        main: (main, SEP_MAIN),
        side: None,
        time_ms: SEP_MS,
    }
}

const RECIPES: &[BridgeRecipe] = &[
    // 铜尾砂补收（铜洗选已在 ore_recipes.rs）。
    sep("sep_copper", "copper_dust"),
    // 锡：矿石块洗选 + 尾砂分离。
    wash("wash_tin", "ore_chunk_tin", "powder_tin"),
    sep("sep_tin", "powder_tin"),
    // 锌：矿石块洗选 + 尾砂分离。
    wash("wash_zinc", "ore_chunk_zinc", "powder_zinc"),
    sep("sep_zinc", "powder_zinc"),
    // 铅：矿石块洗选 + 尾砂分离。
    wash("wash_lead", "ore_chunk_lead", "powder_lead"),
    sep("sep_lead", "powder_lead"),
    // 银：矿石块洗选 + 尾砂分离。
    wash("wash_silver", "ore_chunk_silver", "powder_silver"),
    sep("sep_silver", "powder_silver"),
    // 铝土矿：洗选 + 尾砂分离（主工业终端仍为 alum_digester_t4）。
    wash("wash_bauxite", "ore_bauxite", "powder_aluminum"),
    sep("sep_bauxite", "powder_aluminum"),
    // 铬：原矿洗选 + 尾砂分离。
    wash("wash_chromium", "ore_chromium", "powder_chromium"),
    sep("sep_chromium", "powder_chromium"),
    // 铀：原矿洗选 + 尾砂分离。
    wash("wash_uranium", "ore_uranium", "powder_uranium"),
    sep("sep_uranium", "powder_uranium"),
];

fn recipe_id(r: &BridgeRecipe) -> String {
    format!("{PROVISIONAL_PREFIX}grade_{}", r.tail)
}

fn usable(r: &BridgeRecipe, exists: &impl Fn(&str) -> bool) -> bool {
    [Some(r.input.0), Some(r.main.0), r.side.map(|s| s.0)]
        .into_iter()
        .flatten()
        .all(exists)
}

/// 可接入的多金属洗选与尾砂分离桥接配方（单一主产出，质量守恒）。
pub fn ore_grade_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    RECIPES
        .iter()
        .filter(|r| usable(r, exists))
        .filter_map(|r| {
            let b = station_balance(r.station)?;
            Some(json!({
                "id": recipe_id(r),
                "station": r.station,
                "output": {"item": r.main.0, "count": r.main.1},
                "inputs": [{"item": r.input.0, "count": r.input.1}],
                "time_ms": r.time_ms,
                "energy": energy_for(b, r.time_ms),
            }))
        })
        .collect()
}

/// 多金属洗选配方的第二产出（尾砂）：`(配方编号, 物品键, 数量)`。
pub fn ore_grade_byproducts() -> Vec<(String, String, u32)> {
    RECIPES
        .iter()
        .filter_map(|r| r.side.map(|(k, n)| (recipe_id(r), k.to_owned(), n)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grade_table_respects_blast_guard_and_mass_conservation() {
        assert_eq!(GRADE_MULTIPLIERS_Q10[2], ("standard", 1024, 330));
        const {
            assert!(ORE_BLAST_CAP_MICRO <= ORE_BASE_MICRO / 4);
        }
        assert_eq!(CORE_METAL_PATHS.len(), 9);
        for r in RECIPES {
            let out_sum = r.main.1 + r.side.map_or(0, |s| s.1);
            if r.station == WASHER_STATION {
                assert_eq!(r.input.1, out_sum, "洗选质量守恒 {}", r.tail);
            } else {
                assert!(out_sum <= r.input.1, "分离不凭空增产 {}", r.tail);
            }
        }
    }
}
