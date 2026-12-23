//! 主要金属洗选/尾砂分离与品位倍率精矿桥接配方（不改动铁/铜既有基准）。
//!
//! 覆盖核心矿种（铁/铜/锡/锌/铅/银/铝土/铬/铀）并复用 `ore_recipes` 共享平衡常量。
//! 严格遵循不增产爆破原则：爆破产出上限恒不超过常规四分之一。

use serde_json::{json, Value};

use super::balance::{energy_for, station_balance, PROVISIONAL_PREFIX};
use super::ore_recipes::{
    SEPARATE_TIME_MS, SMELT_TIME_MS, WASH_IN_COUNT, WASH_MAIN_COUNT, WASH_SIDE_COUNT, WASH_TIME_MS,
};

/// 单条多金属分级选矿桥接配方定义。
struct GradeRecipe {
    tail: &'static str,
    station: &'static str,
    input: (&'static str, u32),
    main: (&'static str, u32),
    side: Option<(&'static str, u32)>,
    time_ms: u64,
}

/// 除铁/铜外核心金属的洗选→粉→锭/尾砂路径（全部键名对齐 `known_items.txt`）。
const GRADE_RECIPES: &[GradeRecipe] = &[
    GradeRecipe {
        tail: "wash_tin",
        station: "washer_t1",
        input: ("tin_ore", WASH_IN_COUNT),
        main: ("powder_tin", WASH_MAIN_COUNT),
        side: Some(("tailings", WASH_SIDE_COUNT)),
        time_ms: WASH_TIME_MS,
    },
    GradeRecipe {
        tail: "wash_zinc",
        station: "washer_t1",
        input: ("zinc_ore", WASH_IN_COUNT),
        main: ("powder_zinc", WASH_MAIN_COUNT),
        side: Some(("tailings", WASH_SIDE_COUNT)),
        time_ms: WASH_TIME_MS,
    },
    GradeRecipe {
        tail: "wash_bauxite",
        station: "washer_t1",
        input: ("ore_bauxite", WASH_IN_COUNT),
        main: ("powder_aluminum", WASH_MAIN_COUNT),
        side: Some(("tailings", WASH_SIDE_COUNT)),
        time_ms: WASH_TIME_MS,
    },
    GradeRecipe {
        tail: "wash_chromium",
        station: "washer_t1",
        input: ("ore_chromium", WASH_IN_COUNT),
        main: ("powder_chromium", WASH_MAIN_COUNT),
        side: Some(("tailings", WASH_SIDE_COUNT)),
        time_ms: WASH_TIME_MS,
    },
    GradeRecipe {
        tail: "wash_uranium",
        station: "washer_t1",
        input: ("ore_uranium", WASH_IN_COUNT),
        main: ("powder_uranium", WASH_MAIN_COUNT),
        side: Some(("tailings", WASH_SIDE_COUNT)),
        time_ms: WASH_TIME_MS,
    },
    GradeRecipe {
        tail: "separate_lead",
        station: "separator_t3",
        input: ("tailings", 4),
        main: ("powder_lead", 1),
        side: None,
        time_ms: SEPARATE_TIME_MS,
    },
    GradeRecipe {
        tail: "separate_silver",
        station: "separator_t3",
        input: ("tailings", 4),
        main: ("powder_silver", 1),
        side: None,
        time_ms: SEPARATE_TIME_MS,
    },
    GradeRecipe {
        tail: "smelt_tin_powder",
        station: "furnace_t2",
        input: ("powder_tin", 3),
        main: ("ingot_tin", 2),
        side: Some(("slag", 1)),
        time_ms: SMELT_TIME_MS,
    },
    GradeRecipe {
        tail: "smelt_zinc_powder",
        station: "furnace_t2",
        input: ("powder_zinc", 3),
        main: ("ingot_zinc", 2),
        side: Some(("slag", 1)),
        time_ms: SMELT_TIME_MS,
    },
    GradeRecipe {
        tail: "smelt_lead_powder",
        station: "furnace_t2",
        input: ("powder_lead", 3),
        main: ("ingot_lead", 2),
        side: Some(("slag", 1)),
        time_ms: SMELT_TIME_MS,
    },
    GradeRecipe {
        tail: "smelt_silver_powder",
        station: "furnace_t2",
        input: ("powder_silver", 3),
        main: ("ingot_silver", 2),
        side: Some(("slag", 1)),
        time_ms: SMELT_TIME_MS,
    },
    GradeRecipe {
        tail: "smelt_chromium_powder",
        station: "furnace_t2",
        input: ("powder_chromium", 3),
        main: ("ingot_chromium", 2),
        side: Some(("slag", 1)),
        time_ms: SMELT_TIME_MS,
    },
    GradeRecipe {
        tail: "smelt_uranium_powder",
        station: "furnace_t2",
        input: ("powder_uranium", 3),
        main: ("ingot_uranium", 2),
        side: Some(("slag", 1)),
        time_ms: SMELT_TIME_MS,
    },
    GradeRecipe {
        tail: "smelt_aluminum_powder",
        station: "furnace_t2",
        input: ("powder_aluminum", 3),
        main: ("ingot_aluminum", 2),
        side: Some(("slag", 1)),
        time_ms: SMELT_TIME_MS,
    },
];

fn id_of(r: &GradeRecipe) -> String {
    format!("{PROVISIONAL_PREFIX}ore_grade_{}", r.tail)
}

/// 按 `Q10 = 1024` 品位倍率计算合法采掘产出（纯整数）；爆破路径强制封顶常规四分之一。
pub const fn grade_output_micro(base_micro: u32, multiplier_q10: u32, is_blast: bool) -> u32 {
    if is_blast {
        base_micro / 4
    } else {
        ((base_micro as u64 * multiplier_q10 as u64) / 1024) as u32
    }
}

/// 导出多金属洗选/分离/熔炼桥接配方（不改动铁/铜既有配方集）。
pub fn ore_grade_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    GRADE_RECIPES
        .iter()
        .filter(|r| {
            [Some(r.input.0), Some(r.main.0), r.side.map(|s| s.0)]
                .into_iter()
                .flatten()
                .all(exists)
        })
        .filter_map(|r| {
            let b = station_balance(r.station)?;
            Some(json!({
                "id": id_of(r),
                "station": r.station,
                "output": {"item": r.main.0, "count": r.main.1},
                "inputs": [{"item": r.input.0, "count": r.input.1}],
                "time_ms": r.time_ms,
                "energy": energy_for(b, r.time_ms),
            }))
        })
        .collect()
}

/// 多金属桥接配方的第二产出（尾砂/炉渣）。
pub fn ore_grade_byproducts() -> Vec<(String, String, u32)> {
    GRADE_RECIPES
        .iter()
        .filter_map(|r| r.side.map(|(k, n)| (id_of(r), k.to_owned(), n)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recipes_conserve_mass_cover_core_metals_and_cap_blast_yield() {
        for r in GRADE_RECIPES {
            let out = r.main.1 + r.side.map_or(0, |s| s.1);
            assert!(out <= r.input.1, "配方 {} 违反质量守恒", r.tail);
        }
        let all = ore_grade_recipes(&|_| true);
        assert_eq!(all.len(), GRADE_RECIPES.len());
        let outs: Vec<&str> = GRADE_RECIPES.iter().map(|r| r.main.0).collect();
        for need in [
            "ingot_tin",
            "ingot_zinc",
            "ingot_lead",
            "ingot_silver",
            "ingot_aluminum",
            "ingot_chromium",
            "ingot_uranium",
        ] {
            assert!(outs.contains(&need), "缺少核心金属闭环产出: {need}");
        }
        // 爆破绝不享受富矿倍率。
        assert_eq!(grade_output_micro(330, 1792, true), 82);
        assert!(grade_output_micro(330, 1792, false) > 330);
    }
}
