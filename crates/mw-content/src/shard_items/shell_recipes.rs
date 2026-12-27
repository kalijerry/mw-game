//! 机器壳放置物品的暂定合成配方（待平衡、待设计）。
//! 有行为映射且有上一档同类机器的壳（高档加工机、储能、光伏）给工作台升级配方：
//! 中心放上一档机器，外圈放本档电缆、铁板、齿轮与联动件（四档起为继电器），数量取自 [`super::balance`]。
//! 二至五档加工机另用一个同档机壳顶掉一块铁板。
//! 其余壳（控制器、端口、外壳、结构件等）暂无结构行为，给装配机配方使其可获得，
//! 数量与工时按档位递增，板和齿轮用所属时代的金属。编号前缀与机器配方相同，为 `shardm_shell_`。
//! 盖厂房的结构件、采光件、过滤单元和排风扇另按批做，见 `building_recipes`。

mod information_shells;

use std::collections::BTreeSet;

use serde_json::{json, Value};

use super::balance::press_line::{press_line_part, STAND_PERCENT};
use super::balance::{assembled_cost, energy_for_time, PROVISIONAL_PREFIX, UPGRADE_PARTS};
use super::building_recipes::building_shell;
use super::shell_era::{era_metal, shell_era, NOT_CRAFTED};
use crate::content_shell::SHELL_JSON;
use crate::data::Tier1;
use information_shells::information_machine;

/// 有升级链的同类机器：`(键中的类名, 一档机器的物品键)`。二档的前一档就是一档机器。
const FAMILIES: &[(&str, &str)] = &[
    ("press", "press"),
    ("crusher", "crusher"),
    ("lathe", "lathe_t1"),
    ("wire_drawer", "wire_drawer_t1"),
    ("former", "former_t1"),
    ("assembler", "assembler"),
    ("battery", "battery"),
    ("solar_panel", "solar_panel_t1"),
    ("washer", "washer_t1"),
    ("separator", "separator_t3"),
    ("furnace", "furnace"),
    ("cooler", "cooler_t2"),
    ("alloyer", "alloyer_t1"),
    ("recycler", "recycler_t2"),
    ("mixer", "mixer_t2"),
    ("centrifuge", "centrifuge_t2"),
];

/// 一批机器壳配方的数量统计。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShellRecipeCount {
    /// 工作台配方数：升级机器，以及水车和风车。
    pub workbench: usize,
    /// 装配机配方数。
    pub assembler: usize,
}

/// 机器壳的档位：取键里的 `_t数字` 段，没有时按一档计。
pub fn shell_tier(key: &str) -> u8 {
    key.split('_')
        .filter_map(|s| s.strip_prefix('t')?.parse::<u8>().ok())
        .next()
        .unwrap_or(1)
        .min(7)
}

/// 行为映射里的方块键（加工机、发电与储能，不含电缆）。
pub fn mapped_shell_keys() -> BTreeSet<String> {
    let d: Tier1 = serde_json::from_str(SHELL_JSON).expect("机器壳行为映射可解析");
    let strip = |b: &str| b.strip_prefix("base:").unwrap_or(b).to_owned();
    d.machines
        .iter()
        .map(|m| strip(&m.block))
        .chain(d.generators.iter().map(|g| strip(&g.block)))
        .chain(d.storages.iter().map(|s| strip(&s.block)))
        .collect()
}

/// 上一档同类机器的物品键。
fn predecessor(key: &str) -> Option<String> {
    let (stem, tier) = key.rsplit_once("_t")?;
    let tier: u8 = tier.parse().ok()?;
    let (_, first) = FAMILIES.iter().find(|(s, _)| *s == stem)?;
    match tier {
        0 | 1 => None,
        // 起始档不是一档的系列（回收机从二档起），起始档自己没有上一档。
        2 => (*first != key).then(|| (*first).to_owned()),
        n => Some(format!("{stem}_t{}", n - 1)),
    }
}

/// 升级时要用同档机壳的档位。六档机壳的钨要坐远行舱去远外域挖；七档要铂和收集器的星际微粒。
const CASED_TIERS: [u8; 6] = [2, 3, 4, 5, 6, 7];
/// 不用机壳的系列：浇铸机壳本身要靠它们供电。
const UNCASED: &[&str] = &["solar_panel", "battery"];

/// 铁器、蒸汽时代（二、三档）的加工机靠联动件传动作，电气时代起换继电器。
/// 储能是电气设备，各档都用继电器。
fn logic_part(key: &str, tier: u8) -> &'static str {
    if tier < 4 && !UNCASED.iter().any(|f| key.starts_with(f)) {
        "linkage"
    } else {
        "circuit"
    }
}

fn upgrade(key: &str, pred: &str, exists: &impl Fn(&str) -> bool) -> Option<Value> {
    let tier = shell_tier(key);
    let cable = link_part(key, tier);
    let cells: Vec<char> = if key.starts_with("solar_panel") {
        // 四块上一档面板在四角，四个边格放继电器，电缆居中。
        return Some(json!({"id": format!("{PROVISIONAL_PREFIX}shell_{key}"),
            "station": "workbench", "shape": ["SCS", "CKC", "SCS"],
            "key": {"S": pred, "C": "circuit", "K": cable},
            "output": {"item": key, "count": 1}}));
    } else {
        let &(_, plates, gears, circuits) = UPGRADE_PARTS.iter().find(|p| p.0 == tier)?;
        let mut v = vec!['K'];
        v.extend(std::iter::repeat_n('C', circuits as usize));
        v.extend(std::iter::repeat_n('G', gears as usize));
        v.extend(std::iter::repeat_n('P', plates as usize));
        if CASED_TIERS.contains(&tier)
            && !UNCASED.iter().any(|f| key.starts_with(f))
            && exists(&format!("casing_t{tier}"))
        {
            if let Some(last) = v.last_mut() {
                *last = 'H';
            }
        }
        v
    };
    let mut grid = ['M'; 9];
    for (slot, c) in [0, 1, 2, 3, 5, 6, 7, 8].into_iter().zip(cells) {
        grid[slot] = c;
    }
    let row = |r: usize| grid[r * 3..r * 3 + 3].iter().collect::<String>();
    let mut parts = json!({"M": pred, "K": cable, "C": logic_part(key, tier),
        "G": "gear", "P": "iron_plate"});
    if grid.contains(&'H') {
        parts["H"] = json!(format!("casing_t{tier}"));
    }
    Some(json!({"id": format!("{PROVISIONAL_PREFIX}shell_{key}"),
        "station": "workbench", "shape": [row(0), row(1), row(2)],
        "key": parts, "output": {"item": key, "count": 1}}))
}

/// 水车、风车和石器时代的工位在工作台上用早期材料做，不经装配机。
fn wheel(key: &str) -> Option<Value> {
    let (shape, parts) = match key {
        "waterwheel_t0" => (
            ["PSP", "SLS", "PSP"],
            json!({"P": "plank", "S": "stick", "L": "linkage"}),
        ),
        "waterwheel_t1" => (
            ["BGB", "GWG", "BGB"],
            json!({"B": "plate_bronze", "G": "gear", "W": "waterwheel_t0"}),
        ),
        "wind_hub" => (
            ["PSP", "SGS", "PLP"],
            json!({"P": "plank", "S": "stick", "G": "gear", "L": "linkage"}),
        ),
        k if k.starts_with("wind_turbine_") => (
            [" B ", " H ", "B B"],
            json!({"B": k.replace("wind_turbine", "blade"), "H": "wind_hub"}),
        ),
        "anvil" => (["III", " I ", "III"], json!({"I": "iron_ingot"})),
        "earth_kiln" => (["CCC", "C C", "KKK"], json!({"C": "clay", "K": "cobble"})),
        "tanning_vat" => (["P P", "P P", "CPC"], json!({"P": "plank", "C": "cobble"})),
        "bloomery" => (
            ["BCB", "B F", "BBB"],
            json!({"B":"brick","C":"clay","F":"hand_bellows"}),
        ),
        "wheel_blast" => (
            ["BFB", "GLG", "BSB"],
            json!({"B":"brick","F":"hand_bellows","G":"gear","L":"linkage","S":"drive_shaft"}),
        ),
        "shaft_workshop" => (
            ["PGP", "SLI", "PPP"],
            json!({"P":"plank","G":"gear","S":"drive_shaft","L":"linkage","I":"iron_ingot"}),
        ),
        "bone_bench" => (["CCC", "L L", "L L"], json!({"C": "cobble", "L": "log"})),
        "lime_kiln" => (
            ["CCC", "C C", "CFC"],
            json!({"C": "cobble", "F": "furnace"}),
        ),
        "crucible_furnace" => (["K K", "KFK", "KKK"], json!({"K": "clay", "F": "furnace"})),
        "lime_pit" => (["C C", "C C", "CCC"], json!({"C": "cobble"})),
        "sieve" => (["S S", "FFF", "S S"], json!({"S": "stick", "F": "fiber"})),
        "grain_mill" => (
            ["SSS", "CCC", "PLP"],
            json!({"S": "stick", "C": "cobble", "P": "plank", "L": "log"}),
        ),
        _ => return super::era_recipes::wall(key),
    };
    Some(
        json!({"id": format!("{PROVISIONAL_PREFIX}shell_{key}"), "station": "workbench",
        "shape": shape, "key": parts, "output": {"item": key, "count": 1}}),
    )
}

/// 由水车、风车带动的一档加工机：用联动件和传动轴，不用继电器和电缆。
const SHAFT_DRIVEN: &[&str] = &[
    "washer_t1",
    "alloyer_t1",
    "sieve_t2",
    "shaking_table_t2",
    "jig_t3",
    "roaster_t3",
];

/// 只有这些是电气设备。其余蒸汽时代及以前的机器一律经传动轴，配方里不要电缆。
const ELECTRIC: &[&str] = &[
    "generator",
    "turbine",
    "transformer",
    "battery",
    "solar_panel",
];
/// 蒸汽时代的档位。
const STEAM_ERA: u8 = 3;

/// 这台机器造的时候用什么传力：电缆，或蒸汽时代及以前的传动轴。
fn link_part(key: &str, tier: u8) -> String {
    let electric = ELECTRIC.iter().any(|w| key.contains(w));
    if electric || shell_era(key) > STEAM_ERA {
        format!("cable_t{tier}")
    } else {
        "drive_shaft".to_owned()
    }
}

/// 电气时代的传感和开关器件用真空管做逻辑件，不用继电器。
const TUBE_LOGIC: &[&str] = &["sensor_stock", "threshold_switch"];

fn assembled(key: &str) -> Value {
    let tier = shell_tier(key);
    let c = assembled_cost(tier);
    let (plate, gear) = era_metal(shell_era(key));
    let part = link_part(key, tier);
    let (logic, link) = if SHAFT_DRIVEN.contains(&key) {
        ("linkage", "drive_shaft")
    } else if TUBE_LOGIC.iter().any(|k| key.starts_with(k)) {
        ("vacuum_tube", part.as_str())
    } else {
        ("circuit", part.as_str())
    };
    let inputs = [
        (plate, c.plates),
        (gear, c.gears),
        (logic, c.circuits),
        (link, 1),
    ]
    .map(|(item, count)| json!({"item": item, "count": count}));
    json!({"id": format!("{PROVISIONAL_PREFIX}shell_{key}"), "station": "assembler",
        "output": {"item": key, "count": 1}, "inputs": inputs,
        "time_ms": c.time_ms, "energy": energy_for_time(c.time_ms)})
}

/// 五档压板机是压板线的主机架，造价同一台加装机架，不从四档压板机升级。
fn line_stand(key: &str) -> Option<Value> {
    let inputs = (key == "press_t5").then(|| press_line_part(STAND_PERCENT))?;
    let time_ms = assembled_cost(5).time_ms;
    Some(
        json!({"id": format!("{PROVISIONAL_PREFIX}shell_{key}"), "station": "assembler",
        "output": {"item": key, "count": 1},
        "inputs": inputs.map(|(item, count)| json!({"item": item, "count": count})),
        "time_ms": time_ms, "energy": energy_for_time(time_ms)}),
    )
}

/// 为 `shells` 里的每个机器壳放置物品生成一条配方。`exists` 判断物品键是否已登记。
pub fn shell_recipes(
    shells: &[String],
    exists: &impl Fn(&str) -> bool,
) -> (Vec<Value>, ShellRecipeCount) {
    let mapped = mapped_shell_keys();
    let mut count = ShellRecipeCount::default();
    let mut out = Vec::with_capacity(shells.len());
    for key in shells {
        if NOT_CRAFTED.contains(&key.as_str()) {
            continue;
        }
        if let Some(r) = line_stand(key).or_else(|| building_shell(key)) {
            count.assembler += 1;
            out.push(r);
            continue;
        }
        let on_bench = wheel(key);
        let upgraded = mapped
            .contains(key)
            .then(|| predecessor(key))
            .flatten()
            .filter(|p| exists(p))
            .and_then(|p| upgrade(key, &p, exists));
        match on_bench.or(upgraded) {
            Some(r) => {
                count.workbench += 1;
                out.push(r);
            }
            None => {
                count.assembler += 1;
                out.push(
                    information_machine(key, shell_tier(key), &mapped, exists)
                        .unwrap_or_else(|| assembled(key)),
                );
            }
        }
    }
    (out, count)
}
