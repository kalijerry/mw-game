//! 矿石多级处理与副产的暂定配方（待平衡）。
//!
//! 原矿在洗选机出洗矿与尾砂，洗矿在浮选机、磁选（尾砂分离机）、热离心（离心机）里三选一得精矿，
//! 三条路的伴生各不相同，按缺什么选。洗矿只能从原矿来，锭和粉回不去，免得伴生无限回收。
//! 另有冶炼渣回收（钒、钴、镓、烟尘里的锌）、尾砂淘重砂、尾砂与赤泥制建材。
//! 第二产出由 [`ore_route_byproducts`] 给出；编号带 `shardm_route_` 前缀。

mod rough;
mod selective;

pub(crate) use selective::item_rows as selective_item_rows;

use serde_json::{json, Value};

use super::super::balance::{energy_for, station_balance, PROVISIONAL_PREFIX};
use super::{FURNACE_STATION, SEPARATOR_STATION, WASHER_STATION};

/// 浮选机工位键名。
const FLOTATION: &str = "flotation_t3";
const CENTRIFUGE: &str = "centrifuge_t2";
const ASSEMBLER: &str = "assembler";

/// 一种可走三条精选路线的金属。
struct Metal {
    /// 原矿、洗矿、精矿、锭的物品键。
    keys: [&'static str; 4],
    /// 浮选、磁选、热离心各自的伴生。
    side: [&'static str; 3],
}

macro_rules! metal {
    ($name:literal, $ore:literal, $ingot:literal, $side:expr) => {
        Metal {
            keys: [
                $ore,
                concat!("washed_", $name),
                concat!("concentrate_", $name),
                $ingot,
            ],
            side: $side,
        }
    };
}

#[rustfmt::skip]
const METALS: [Metal; 8] = [
    metal!("iron", "iron_ore", "iron_ingot", ["powder_sulfur", "powder_quartz", "powder_nickel"]),
    metal!("copper", "copper_ore", "copper_ingot", ["powder_gold", "iron_dust", "powder_silver"]),
    metal!("tin", "tin_ore", "ingot_tin", ["powder_zinc", "iron_dust", "heavy_sand"]),
    metal!("zinc", "zinc_ore", "ingot_zinc", ["powder_lead", "iron_dust", "powder_germanium"]),
    metal!("nickel", "nickel_ore", "ingot_nickel", ["copper_dust", "iron_dust", "powder_sulfur"]),
    metal!("lead", "ore_lead", "ingot_lead", ["powder_silver", "powder_sulfur", "powder_zinc"]),
    metal!("silver", "ore_silver", "ingot_silver", ["powder_lead", "powder_gold", "copper_dust"]),
    metal!("gold", "ore_gold", "ingot_gold", ["powder_silver", "iron_dust", "powder_quartz"]),
];

/// 一条配方：编号尾、工位、投入、主产出、第二产出、工时（毫秒）。
struct Row {
    tail: String,
    station: &'static str,
    inputs: Vec<(&'static str, u32)>,
    main: (&'static str, u32),
    side: Option<(&'static str, u32)>,
    time_ms: u64,
}

fn row(
    tail: impl Into<String>,
    station: &'static str,
    inputs: &[(&'static str, u32)],
    main: (&'static str, u32),
    side: Option<(&'static str, u32)>,
    time_ms: u64,
) -> Row {
    Row {
        tail: tail.into(),
        station,
        inputs: inputs.to_vec(),
        main,
        side,
        time_ms,
    }
}

/// 一种金属的洗选、三条精选路线和精矿熔炼。
fn metal_rows(m: &Metal) -> Vec<Row> {
    let [ore, washed, conc, ingot] = m.keys;
    let [float, magnet, heat] = m.side;
    let tail = |step: &str| format!("{step}_{washed}");
    vec![
        row(
            tail("wash"),
            WASHER_STATION,
            &[(ore, 2)],
            (washed, 3),
            Some(("tailings", 1)),
            3000,
        ),
        row(
            tail("float"),
            FLOTATION,
            &[(washed, 4), ("flotation_reagent", 1)],
            (conc, 4),
            Some((float, 1)),
            5000,
        ),
        row(
            tail("magnet"),
            SEPARATOR_STATION,
            &[(washed, 4)],
            (conc, 4),
            Some((magnet, 1)),
            5000,
        ),
        row(
            tail("heat"),
            CENTRIFUGE,
            &[(washed, 4)],
            (conc, 4),
            Some((heat, 1)),
            8000,
        ),
        row(
            tail("smelt"),
            FURNACE_STATION,
            &[(conc, 2)],
            (ingot, 2),
            Some(("soot", 1)),
            4000,
        ),
    ]
}

/// 药剂、冶炼渣回收、重砂、伴生的去处和建材。
#[rustfmt::skip]
fn other_rows() -> Vec<Row> {
    let a = |tail, inputs: &[(&'static str, u32)], main| row(tail, ASSEMBLER, inputs, main, None, 4000);
    vec![
        a("reagent", &[("charcoal", 1), ("powder_sulfur", 1)], ("flotation_reagent", 4)),
        row("gold_dust", FURNACE_STATION, &[("powder_gold", 1)], ("ingot_gold", 1), None, 4000),
        row("nickel_dust", FURNACE_STATION, &[("powder_nickel", 1)], ("ingot_nickel", 1), None, 4000),
        row("vanadium", ASSEMBLER, &[("slag", 8), ("lye", 1)], ("powder_vanadium", 1), None, 6000),
        row("matte", ASSEMBLER, &[("concentrate_nickel", 4), ("powder_sulfur", 1)], ("nickel_matte", 4), None, 5000),
        row("cobalt", SEPARATOR_STATION, &[("nickel_matte", 4)], ("ingot_nickel", 4), Some(("powder_cobalt", 1)), 6000),
        row("gallium", ASSEMBLER, &[("red_mud", 8), ("lye", 1)], ("powder_gallium", 1), None, 6000),
        row("soot_zinc", SEPARATOR_STATION, &[("soot", 8)], ("powder_zinc", 2), None, 5000),
        row("tailings_wash", WASHER_STATION, &[("tailings", 8)], ("heavy_sand", 1), Some(("powder_quartz", 2)), 4000),
        row("heavy_sand", SEPARATOR_STATION, &[("heavy_sand", 4)], ("iron_dust", 2), Some(("powder_tin", 1)), 5000),
        a("vanadium_gear", &[("ingot_steel", 4), ("powder_vanadium", 1)], ("gear_steel", 2)),
        row("cobalt_alloy", ASSEMBLER, &[("ingot_nickel", 4), ("ingot_chromium", 1), ("powder_cobalt", 1)], ("ingot_nichrome", 8), None, 5000),
        a("gallium_circuit", &[("wire", 4), ("glass", 2), ("powder_gallium", 1)], ("circuit", 6)),
        a("germanium_parts", &[("wire", 4), ("powder_germanium", 1)], ("discrete_part", 8)),
        a("tailings_brick", &[("tailings", 4), ("clay", 1)], ("brick", 4)),
        a("tailings_concrete", &[("tailings", 6), ("cobble", 2)], ("concrete", 8)),
        a("mud_brick", &[("red_mud", 4), ("clay", 1)], ("brick", 4)),
    ]
}

fn rows() -> Vec<Row> {
    METALS
        .iter()
        .flat_map(metal_rows)
        .chain(other_rows())
        .chain(rough::rough_rows())
        .chain(selective::selective_rows())
        .collect()
}

fn recipe_id(r: &Row) -> String {
    format!("{PROVISIONAL_PREFIX}route_{}", r.tail)
}

/// 装配机按固定功率计能耗，其余按工位平衡表。
fn energy(r: &Row) -> Option<u64> {
    if r.station == ASSEMBLER {
        return Some(super::super::energy_for_time(r.time_ms));
    }
    Some(energy_for(station_balance(r.station)?, r.time_ms))
}

fn usable(r: &Row, exists: &impl Fn(&str) -> bool) -> bool {
    r.inputs
        .iter()
        .chain([&r.main])
        .chain(&r.side)
        .all(|p| exists(p.0))
}

/// 可接入的矿石路线配方（单一主产出）；缺料的跳过。
pub fn ore_route_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    rows()
        .iter()
        .filter(|r| usable(r, exists))
        .filter_map(|r| {
            let inputs: Vec<Value> = r
                .inputs
                .iter()
                .map(|(k, n)| json!({"item": k, "count": n}))
                .collect();
            Some(json!({"id": recipe_id(r), "station": r.station,
                "output": {"item": r.main.0, "count": r.main.1}, "inputs": inputs,
                "time_ms": r.time_ms, "energy": energy(r)?}))
        })
        .collect()
}

/// 路线配方的第二产出：`(配方编号, 物品键, 数量)`。
pub fn ore_route_byproducts() -> Vec<(String, String, u32)> {
    rows()
        .iter()
        .filter_map(|r| r.side.map(|(k, n)| (recipe_id(r), k.to_owned(), n)))
        .collect()
}
