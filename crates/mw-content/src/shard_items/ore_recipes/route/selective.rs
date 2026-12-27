//! 浮选换药剂和阳极铸板（暂定值）。
//!
//! 浮选默认用黄药（`flotation_reagent`）捞本金属。换活化剂能从铅矿洗矿里捞锌、锌矿里捞铅，
//! 换抑制剂压住不要的矿物：铁矿反浮选多出精矿但没有伴生，镍矿里捞铜带出钴。
//! 焙砂铸成阳极板后电解精炼，出的锭和直接熔炼一样多，另得阳极泥（贵金属从泥里回收，
//! 工序在 `data/hydromet_chem.json`）。

use super::{row, Row, ASSEMBLER, FLOTATION};
use crate::shard_items::ore_recipes::FURNACE_STATION;

/// 本专题新增的物品：键、中文名、颜色。
const ITEMS: &[(&str, &str, u32)] = &[
    ("reagent_activator", "浮选活化剂", 0x3a_8f_a0),
    ("reagent_depressant", "浮选抑制剂", 0xd8_d4_c0),
    ("anode_nickel", "镍阳极板", 0x9a_a0_8c),
    ("anode_lead", "铅阳极板", 0x6c_70_80),
    ("lead_slime", "铅阳极泥", 0x45_40_52),
];

/// 物品行，接在分片物品之后。
pub(crate) fn item_rows() -> Vec<serde_json::Value> {
    ITEMS
        .iter()
        .map(|&(key, name, color)| {
            serde_json::json!({"key": key, "name": name, "category": "material",
                "max_stack": crate::shard_items::DEFAULT_STACK, "color": color})
        })
        .collect()
}

pub(super) fn selective_rows() -> Vec<Row> {
    let a =
        |tail, inputs: &[(&'static str, u32)], main| row(tail, ASSEMBLER, inputs, main, None, 4000);
    let f = |tail, washed, n, reagent, main, side| {
        row(
            tail,
            FLOTATION,
            &[(washed, n), (reagent, 1)],
            main,
            side,
            6000,
        )
    };
    vec![
        a(
            "activator",
            &[("powder_copper", 1), ("powder_sulfur", 1)],
            ("reagent_activator", 4),
        ),
        a(
            "depressant",
            &[("limestone", 2), ("charcoal", 1)],
            ("reagent_depressant", 4),
        ),
        f(
            "activate_lead",
            "washed_lead",
            8,
            "reagent_activator",
            ("concentrate_zinc", 5),
            Some(("powder_silver", 1)),
        ),
        f(
            "activate_zinc",
            "washed_zinc",
            8,
            "reagent_activator",
            ("concentrate_lead", 5),
            Some(("powder_germanium", 1)),
        ),
        f(
            "depress_iron",
            "washed_iron",
            8,
            "reagent_depressant",
            ("concentrate_iron", 10),
            None,
        ),
        f(
            "depress_nickel",
            "washed_nickel",
            8,
            "reagent_depressant",
            ("concentrate_copper", 5),
            Some(("powder_cobalt", 1)),
        ),
        row(
            "cast_anode_nickel",
            FURNACE_STATION,
            &[("roasted_nickel", 4)],
            ("anode_nickel", 4),
            None,
            6000,
        ),
        row(
            "cast_anode_lead",
            FURNACE_STATION,
            &[("roasted_lead", 4)],
            ("anode_lead", 4),
            None,
            6000,
        ),
        a(
            "residue_germanium",
            &[("leach_residue", 8), ("lye", 1)],
            ("powder_germanium", 1),
        ),
    ]
}
