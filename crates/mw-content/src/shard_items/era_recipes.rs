//! 石器与青铜时代的土窑（`earth_kiln`）和磨坊（`grain_mill`）暂定配方（待平衡）。
//!
//! 两者均无需电力（能级 0、功率 0），靠手工或水力/畜力驱动，只用石器时代原料在工作台制作。
//! - 土窑：由黏土（及沙）烧制砖与陶器、釉陶砖、瓷砖；
//! - 磨坊：把谷物磨成粉并副产 1/4 份麸皮（4 份谷物出 4 份粉和 1 份麸皮），也可磨咖啡豆和可可豆，
//!   以及把圆石磨成砾石再磨成细沙、把骨头磨成骨粉。
//!
//! 物品配方只有一个产出，麸皮由 [`era_byproducts`] 并入机器配方；编号带 `shardm_era_` 前缀。
//! 已有 `shardm_source_brick_furnace` 等已合配方保持不动。

use serde_json::{json, Value};

use super::balance::{energy_for, station_balance, PROVISIONAL_PREFIX};

mod bronze;
mod early;
use super::iron_age_recipes;
use super::waterwork_recipes;
mod lime;
mod water_mill;
pub(super) use lime::wall;

/// 土窑工位名。
pub const EARTH_KILN_STATION: &str = "earth_kiln";
/// 磨坊工位名。
pub const GRAIN_MILL_STATION: &str = "grain_mill";

/// 一条暂定配方：编号后缀、工位、输入列表、主产出、第二产出、工时（毫秒）。
pub(super) struct Row {
    tag: &'static str,
    station: &'static str,
    inputs: &'static [(&'static str, u32)],
    main: (&'static str, u32),
    side: Option<(&'static str, u32)>,
    ms: u64,
}

pub(super) const fn row(
    tag: &'static str,
    station: &'static str,
    inputs: &'static [(&'static str, u32)],
    main: (&'static str, u32),
    side: Option<(&'static str, u32)>,
    ms: u64,
) -> Row {
    Row {
        tag,
        station,
        inputs,
        main,
        side,
        ms,
    }
}

/// 暂定配方表。
const ROWS: &[Row] = &[
    // 土窑：烧砖与陶器（无需电力）
    row(
        "kiln_brick",
        EARTH_KILN_STATION,
        &[("clay", 1)],
        ("brick", 1),
        None,
        4_000,
    ),
    row(
        "kiln_clay_pot",
        EARTH_KILN_STATION,
        &[("clay", 3)],
        ("cookware_clay_pot", 1),
        None,
        5_000,
    ),
    row(
        "kiln_flower_pot",
        EARTH_KILN_STATION,
        &[("clay", 2)],
        ("flower_pot", 1),
        None,
        4_000,
    ),
    row(
        "kiln_tile_ceramic",
        EARTH_KILN_STATION,
        &[("clay", 2)],
        ("tile_ceramic", 4),
        None,
        4_000,
    ),
    row(
        "kiln_ceramic_tile",
        EARTH_KILN_STATION,
        &[("clay", 2), ("sand", 1)],
        ("ceramic_tile", 4),
        None,
        5_000,
    ),
    // 磨坊：谷物磨粉并出 1/4 麸皮（无需电力）
    row(
        "mill_wheat",
        GRAIN_MILL_STATION,
        &[("produce_wheat", 4)],
        ("flour_wheat", 4),
        Some(("bran", 1)),
        3_000,
    ),
    row(
        "mill_rye",
        GRAIN_MILL_STATION,
        &[("produce_rye", 4)],
        ("flour_rye", 4),
        Some(("bran", 1)),
        3_000,
    ),
    row(
        "mill_rice",
        GRAIN_MILL_STATION,
        &[("produce_rice", 4)],
        ("flour_rice", 4),
        Some(("bran", 1)),
        3_000,
    ),
    row(
        "mill_maize",
        GRAIN_MILL_STATION,
        &[("produce_maize", 4)],
        ("flour_maize", 4),
        Some(("bran", 1)),
        3_000,
    ),
    row(
        "mill_barley",
        GRAIN_MILL_STATION,
        &[("produce_barley", 4)],
        ("flour_barley", 4),
        Some(("bran", 1)),
        3_000,
    ),
    row(
        "mill_coffee",
        GRAIN_MILL_STATION,
        &[("produce_coffee", 1)],
        ("coffee_ground", 1),
        None,
        2_000,
    ),
    row(
        "mill_cocoa",
        GRAIN_MILL_STATION,
        &[("produce_cocoa", 1)],
        ("cocoa_powder", 1),
        None,
        2_000,
    ),
    // 磨坊：石料一路磨细，骨头磨粉比徒手多出一份。漏斗能喂料接成品。
    row(
        "mill_bone",
        GRAIN_MILL_STATION,
        &[("bone", 1)],
        ("bone_meal", 3),
        None,
        3_000,
    ),
    row(
        "mill_cobble",
        GRAIN_MILL_STATION,
        &[("cobble", 1)],
        ("gravel", 1),
        None,
        3_000,
    ),
    row(
        "mill_gravel",
        GRAIN_MILL_STATION,
        &[("gravel", 1)],
        ("sand", 1),
        None,
        3_000,
    ),
];

fn usable(exists: &impl Fn(&str) -> bool) -> impl Iterator<Item = &'static Row> + '_ {
    let rows = ROWS.iter().chain(iron_age_recipes::IRON);
    rows.chain(waterwork_recipes::TRIP).filter(move |r| {
        r.inputs.iter().all(|(k, _)| exists(k))
            && exists(r.main.0)
            && r.side.is_none_or(|(k, _)| exists(k))
    })
}

fn id(r: &Row) -> String {
    format!("{PROVISIONAL_PREFIX}era_{}", r.tag)
}

/// 土窑与磨坊的暂定配方。`exists` 判断物品键是否已登记，缺料或缺产物的配方跳过。
pub fn era_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    usable(exists)
        .filter_map(|r| {
            let b = station_balance(r.station)?;
            let inputs: Vec<Value> = r
                .inputs
                .iter()
                .map(|&(item, count)| json!({"item": item, "count": count}))
                .collect();
            Some(json!({
                "id": id(r),
                "station": r.station,
                "output": {"item": r.main.0, "count": r.main.1},
                "inputs": inputs,
                "time_ms": r.ms,
                "energy": energy_for(b, r.ms),
            }))
        })
        .chain(early::recipes(exists))
        .chain(iron_age_recipes::bellows(exists))
        .collect()
}

/// 陶罐（`clay_jar`）归属魔法后期分组 `magic-life-essence-altar-later`，
/// 在 `shard_extra` 接入该分组后再挂到土窑配方下。
pub fn clay_jar_recipe(exists: &impl Fn(&str) -> bool) -> Option<Value> {
    if !exists("clay") || !exists("clay_jar") {
        return None;
    }
    let b = station_balance(EARTH_KILN_STATION)?;
    let ms = 4_000;
    Some(json!({
        "id": format!("{PROVISIONAL_PREFIX}era_kiln_clay_jar"),
        "station": EARTH_KILN_STATION,
        "output": {"item": "clay_jar", "count": 1},
        "inputs": [{"item": "clay", "count": 2}],
        "time_ms": ms,
        "energy": energy_for(b, ms),
    }))
}

/// 磨坊配方的第二产出（麸皮）：`(配方编号, 物品键, 数量)`。与 [`era_recipes`] 同源。
pub fn era_byproducts(exists: &impl Fn(&str) -> bool) -> Vec<(String, String, u32)> {
    usable(exists)
        .filter_map(|r| r.side.map(|(k, n)| (id(r), k.to_owned(), n)))
        .chain(early::byproducts(exists))
        .collect()
}
