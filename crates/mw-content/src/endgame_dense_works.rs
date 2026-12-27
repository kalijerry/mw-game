//! 致密核多步链的物品、方块和固体配方（数量全部暂定）。
//!
//! 五族原料各走各的前处理变成净粉，和粉套一起进分级压机压成坯，再进约束烧结炉定取向、烧结。
//! 储能向就是原来的致密核；承重向给批量钻机，导热向给并行熔炉。压机和烧结炉的规则在
//! `mw-endgame::dense_works`，站点在 `mw-mod-dense`；前处理带流体，在 `data/topics/dense_works.json`。
//!
//! 粗致密坯是另一条路：一万件整批压成，只给储能塔一类的核架用，保住那几件终局建筑的分档总量。
//! 它不是致密核，别的设备都不认。

use crate::endgame_forge_recipes::Inputs;
use crate::endgame_recipes::COMPRESSOR_STATION;
use crate::shard_items::{assembled_cost, energy_for, energy_for_time, station_balance};
use crate::shard_items::{PROVISIONAL_PREFIX, STEP_MS};
use serde_json::{json, Value};

/// 一种原料：键、中文名、净粉颜色、是不是金属、另一个取向。
struct Material {
    key: &'static str,
    name: &'static str,
    color: u32,
    metal: bool,
    aim: Option<(&'static str, &'static str)>,
}

const BEARING: Option<(&str, &str)> = Some(("bearing", "承重"));
const THERMAL: Option<(&str, &str)> = Some(("thermal", "导热"));

const fn row(
    key: &'static str,
    name: &'static str,
    color: u32,
    metal: bool,
    aim: Option<(&'static str, &'static str)>,
) -> Material {
    Material {
        key,
        name,
        color,
        metal,
        aim,
    }
}

const MATERIALS: [Material; 13] = [
    row("iron", "铁", 0xC8_CC_D4, true, BEARING),
    row("copper", "铜", 0xE0_90_60, true, BEARING),
    row("tin", "锡", 0xD0_D8_E0, true, THERMAL),
    row("zinc", "锌", 0xB8_C8_D0, true, THERMAL),
    row("lead", "铅", 0x78_80_98, true, None),
    row("nickel", "镍", 0xD0_CC_A8, true, THERMAL),
    row("gold", "金", 0xF4_CC_50, true, THERMAL),
    row("quartz", "石英", 0xF0_EC_F8, false, BEARING),
    row("red_crystal", "红晶", 0xE0_48_50, false, None),
    row("basalt", "玄武岩", 0x5A_5C_68, false, None),
    row("sulfur", "硫", 0xEC_E0_60, false, None),
    row("resin", "树脂", 0xD8_A0_48, false, None),
    row("coal", "煤", 0x40_44_4C, false, BEARING),
];

/// 核架吃的五种粗致密坯。
const COMPACTS: [&str; 5] = ["iron", "copper", "tin", "zinc", "nickel"];
/// 一个粗致密坯吃多少锭、压多久，和从前压一枚核一样。
const COMPACT: (u64, u64) = (10_000, 100_000);

/// 本专题的物品行。
pub(crate) fn item_rows() -> Vec<Value> {
    let item = |key: String, name: String, color: u32| json!({"key": key, "name": name, "category": "material", "max_stack": 64, "color": color});
    let mut out = vec![
        item("powder_sleeve".into(), "粉套".into(), 0x90_98_A8),
        item("powder_sleeve_hot".into(), "热粉套".into(), 0xE8_78_40),
    ];
    for m in &MATERIALS {
        let (key, name, color) = (m.key, m.name, m.color);
        if m.metal {
            out.push(item(
                format!("superfine_{key}"),
                format!("{name}超细粉"),
                color,
            ));
        }
        out.push(item(format!("clean_{key}"), format!("{name}净粉"), color));
        out.push(item(
            format!("dense_blank_{key}"),
            format!("{name}压坯"),
            color,
        ));
        if let Some((aim, word)) = m.aim {
            out.push(item(
                format!("{aim}_core_{key}"),
                format!("{word}{name}致密核"),
                color,
            ));
        }
        if COMPACTS.contains(&key) {
            out.push(item(
                format!("bulk_compact_{key}"),
                format!("粗致密{name}坯"),
                color,
            ));
        }
    }
    out
}

/// 粉套：一个坯一套，水冷后接着用。
const SLEEVE: Inputs = &[("plate_steel", 4), ("plate_copper", 2)];

/// 固体配方。
pub(crate) fn recipes() -> Vec<Value> {
    let stack = |k: &str, n: u64| json!({"item": k, "count": n});
    let ms = assembled_cost(3).time_ms;
    let mut out = vec![json!({
        "id": format!("{PROVISIONAL_PREFIX}endgame_powder_sleeve"),
        "station": "assembler",
        "output": stack("powder_sleeve", 1),
        "inputs": SLEEVE.iter().map(|&(k, n)| stack(k, n)).collect::<Vec<_>>(),
        "time_ms": ms,
        "energy": energy_for_time(ms),
    })];
    let Some(balance) = station_balance(COMPRESSOR_STATION) else {
        return out;
    };
    let (ingots, ms) = COMPACT;
    debug_assert_eq!(ms % STEP_MS, 0);
    out.extend(COMPACTS.map(|key| {
        json!({
            "id": format!("{PROVISIONAL_PREFIX}endgame_bulk_compact_{key}"),
            "station": COMPRESSOR_STATION,
            "output": stack(&format!("bulk_compact_{key}"), 1),
            "inputs": [stack(&format!("ingot_{key}"), ingots)],
            "time_ms": ms,
            "energy": energy_for(balance, ms),
        })
    }));
    out
}

/// 拆开一颗核收回多少普通粉：净粉用量的一半。
pub(crate) fn refund(core: &str) -> Option<(String, u64)> {
    let key = core.strip_prefix("dense_core_")?;
    let (powder, half) = match key {
        "iron" | "copper" => (format!("{key}_dust"), 500),
        "basalt" => ("basalt_dust".to_owned(), 250),
        "red_crystal" => (key.to_owned(), 250),
        "gold" => ("powder_gold".to_owned(), 100),
        "quartz" | "sulfur" | "resin" => (format!("powder_{key}"), 250),
        _ => (format!("powder_{key}"), 500),
    };
    Some((powder, half))
}
