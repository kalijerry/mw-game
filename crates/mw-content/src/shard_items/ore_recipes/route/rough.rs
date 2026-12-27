//! 铁器与蒸汽两个时代的选矿，和钢渣的两条去路（暂定值）。
//!
//! 原矿上筛分机得筛分矿，比直接水洗多出金属，但要多过一道机器。蒸汽锤也能砸出筛分矿，
//! 快一半、少出一份、不带尾砂。之后二选一：
//! 洗净再上重选台（多淘出重砂），或直接进跳汰机（少一道水洗，收率低，带一样伴生）。
//! 铜、铅、锌、镍的精矿先焙烧脱硫能多出锭，硫收回来做浮选药剂或制酸。
//! 筛分矿只能从原矿来，和洗矿同一条规矩，免得无限回收。

use super::{row, Row, ASSEMBLER};
use crate::shard_items::ore_recipes::{FURNACE_STATION, SEPARATOR_STATION, WASHER_STATION};

const SIEVE: &str = "sieve_t2";
const TABLE: &str = "shaking_table_t2";
const JIG: &str = "jig_t2";
const ROASTER: &str = "roaster_t2";
const HAMMER: &str = "steam_hammer_t2";

/// 能上筛分机的金属：原矿、筛分矿、洗矿、精矿、跳汰带出的伴生。
#[rustfmt::skip]
const SIZED: [[&str; 5]; 5] = [
    ["iron_ore", "sized_iron", "washed_iron", "concentrate_iron", "powder_quartz"],
    ["copper_ore", "sized_copper", "washed_copper", "concentrate_copper", "powder_gold"],
    ["tin_ore", "sized_tin", "washed_tin", "concentrate_tin", "heavy_sand"],
    ["zinc_ore", "sized_zinc", "washed_zinc", "concentrate_zinc", "powder_germanium"],
    ["ore_lead", "sized_lead", "washed_lead", "concentrate_lead", "powder_silver"],
];

/// 重选台收的洗矿：`(洗矿, 精矿)`。比重分离对八种矿都管用。
#[rustfmt::skip]
const GRAVITY: [(&str, &str); 8] = [
    ("washed_iron", "concentrate_iron"), ("washed_copper", "concentrate_copper"),
    ("washed_tin", "concentrate_tin"), ("washed_zinc", "concentrate_zinc"),
    ("washed_nickel", "concentrate_nickel"), ("washed_lead", "concentrate_lead"),
    ("washed_silver", "concentrate_silver"), ("washed_gold", "concentrate_gold"),
];

/// 硫化矿：`(精矿, 焙砂, 锭)`。
#[rustfmt::skip]
const SULFIDES: [(&str, &str, &str); 4] = [
    ("concentrate_copper", "roasted_copper", "copper_ingot"),
    ("concentrate_lead", "roasted_lead", "ingot_lead"),
    ("concentrate_zinc", "roasted_zinc", "ingot_zinc"),
    ("concentrate_nickel", "roasted_nickel", "ingot_nickel"),
];

pub(super) fn rough_rows() -> Vec<Row> {
    let mut rows = Vec::new();
    for [ore, sized, washed, conc, side] in SIZED {
        let tail = |step: &str| format!("{step}_{sized}");
        rows.push(row(
            tail("sieve"),
            SIEVE,
            &[(ore, 4)],
            (sized, 7),
            Some(("tailings", 1)),
            3000,
        ));
        // 蒸汽锤砸得快，碎屑收不回：比筛分快，少出一份。
        rows.push(row(
            tail("hammer"),
            HAMMER,
            &[(ore, 4)],
            (sized, 6),
            None,
            2000,
        ));
        rows.push(row(
            tail("wash"),
            WASHER_STATION,
            &[(sized, 7)],
            (washed, 7),
            Some(("tailings", 1)),
            4000,
        ));
        rows.push(row(
            tail("jig"),
            JIG,
            &[(sized, 5)],
            (conc, 4),
            Some((side, 1)),
            4000,
        ));
    }
    for (washed, conc) in GRAVITY {
        rows.push(row(
            format!("table_{washed}"),
            TABLE,
            &[(washed, 8)],
            (conc, 8),
            Some(("heavy_sand", 1)),
            8000,
        ));
    }
    for (conc, roasted, ingot) in SULFIDES {
        rows.push(row(
            format!("roast_{conc}"),
            ROASTER,
            &[(conc, 4)],
            (roasted, 4),
            Some(("powder_sulfur", 1)),
            6000,
        ));
        rows.push(row(
            format!("smelt_{roasted}"),
            FURNACE_STATION,
            &[(roasted, 4)],
            (ingot, 5),
            Some(("soot", 1)),
            8000,
        ));
    }
    // 钢渣两条路：水淬成渣粒拌混凝土，或缓冷后磁选回铁。提钒那条在主表里。
    rows.push(row(
        "quench_slag",
        WASHER_STATION,
        &[("slag", 4)],
        ("granulated_slag", 4),
        None,
        3000,
    ));
    rows.push(row(
        "slag_concrete",
        ASSEMBLER,
        &[("granulated_slag", 4), ("sand", 2)],
        ("concrete", 8),
        None,
        4000,
    ));
    rows.push(row(
        "slag_iron",
        SEPARATOR_STATION,
        &[("slag", 6)],
        ("iron_dust", 2),
        Some(("tailings", 3)),
        6000,
    ));
    rows
}
