//! 原料来源的暂定机器配方（待平衡、待设计）：让每种冶炼与压缩原料都能从世界里拿到。
//!
//! - 锡、锌、镍矿石直接出锭；铝土矿在混合机溶出后，铝酸钠浆在这里焙烧成氧化铝；
//! - 铅、金、铬、银矿方块（`base:ore_{lead,gold,chromium,silver}`）现已在 S02 对齐收口；
//!   暂保留炉渣/尾砂/铅锭离心兼容路径直到 S04/S08 切换；铂（`platinum`）按决策 0014 D5 暂留镍锭阳极泥副产；
//! - 金、铅、银的矿石块（富集台的进料）从尾砂、炉渣和铅锭里分出来；
//! - 煤、硫、石英、树脂藤经压碎机出粉；石英另可熔成晶锭，树脂粉可压成管料和板料。
//!
//! 编号带 `shardm_source_` 前缀。赤晶由开采赤晶簇直接掉落（见 `mw_sandbox::mapping`）。

use serde_json::{json, Value};

use super::balance::{energy_for, station_balance, PROVISIONAL_PREFIX};

mod orbital;
mod specialty;
mod specialty_mix;

/// 基础熔炉的工位名。
const HEARTH: &str = "furnace";

/// `(工位, 输入, 件数, 产出, 工时毫秒)`，产出都是一件。
const RECIPES: &[(&str, &str, u32, &str, u64)] = &[
    ("furnace", "tin_ore", 1, "ingot_tin", 4000),
    ("furnace", "zinc_ore", 1, "ingot_zinc", 4000),
    ("furnace", "nickel_ore", 1, "ingot_nickel", 4000),
    // 钨不直接出锭：先碎成精矿，再经化工浸出、氢还原和烧结（`shell_chem.json`）。
    ("crusher", "ore_tungsten", 1, "tungsten_concentrate", 4000),
    ("separator_t3", "ore_iridium", 1, "mat_iridium", 8000),
    // 外域地表：玻化岩是现成的玻璃料，钛矿碎成矿块给大型熔炉用。
    ("furnace", "glassy_rock", 1, "glass", 4000),
    ("crusher", "ore_titanium", 1, "ore_chunk_titanium", 4000),
    // 钨矿另可洗成原矿块，给大型熔炉用；主线仍走粉碎出精矿。
    ("washer_t1", "ore_tungsten", 1, "ore_chunk_tungsten", 4000),
    // 外域特产植物：粉碎出可用的采集料，料的去处见 `suit_recipes`。
    (
        "crusher",
        "specialty_near_spore_bloom",
        1,
        "harvest_near_spore",
        2000,
    ),
    (
        "crusher",
        "specialty_near_rime_flower",
        1,
        "harvest_near_rime",
        2000,
    ),
    (
        "crusher",
        "specialty_far_ash_cap",
        1,
        "harvest_far_ash",
        2000,
    ),
    (
        "crusher",
        "specialty_far_slag_bloom",
        1,
        "harvest_far_slag",
        2000,
    ),
    (
        "crusher",
        "specialty_deep_glow_lichen",
        1,
        "harvest_deep_glow",
        2000,
    ),
    // 浮礁带：两种礁矿和三种特产。
    (
        "crusher",
        "ore_reef_crystal",
        1,
        "ore_chunk_reef_crystal",
        4000,
    ),
    ("crusher", "ore_reef_slag", 1, "ore_chunk_reef_slag", 4000),
    (
        "crusher",
        "specialty_reef_crystal",
        1,
        "harvest_reef_crystal",
        2000,
    ),
    (
        "crusher",
        "specialty_reef_slag",
        1,
        "harvest_reef_slag",
        2000,
    ),
    (
        "crusher",
        "specialty_reef_tundra",
        1,
        "harvest_reef_tundra",
        2000,
    ),
    (
        "furnace",
        "ore_chunk_reef_crystal",
        1,
        "mat_reef_crystal",
        4000,
    ),
    ("furnace", "ore_chunk_reef_slag", 1, "mat_reef_slag", 4000),
    ("furnace_t2", "slag", 1, "ingot_lead", 4000),
    // 单机铝线的焙烧：铝酸钠浆烧成氧化铝（前接溶出，后接电解）。
    ("furnace_t2", "alum_liquor", 2, "alumina", 4000),
    ("centrifuge_t2", "tailings", 4, "ingot_gold", 4000),
    ("separator_t3", "slag", 4, "ingot_chromium", 5000),
    ("separator_t3", "ingot_lead", 4, "ingot_silver", 5000),
    ("centrifuge_t2", "ingot_nickel", 8, "ingot_platinum", 8000),
    // 浸矿菌剩下的渣焙成炉渣，接着走炉渣那条回收。
    ("furnace_t2", "leach_residue", 2, "slag", 4000),
    ("crusher", "coal", 1, "powder_coal", 2000),
    ("crusher", "charcoal", 1, "powder_carbon", 2000),
    // 六档机壳要把钨锭打成粉再烧结。
    ("crusher", "ingot_tungsten", 1, "powder_tungsten", 4000),
    // 七档部件的半成品：钨铂粉压坯、烧结坯精锻，转子坯上车床磨圆。烧结和浇注在化工表里。
    (
        "press",
        "tungsten_platinum_powder",
        8,
        "tungsten_platinum_green",
        6000,
    ),
    (
        "forming_controller_t2",
        "tungsten_platinum_billet",
        1,
        "tungsten_platinum_shell",
        8000,
    ),
    ("lathe_t1", "rotor_blank", 1, "rotor_ground", 8000),
    ("crusher", "ore_sulfur", 1, "powder_sulfur", 2000),
    ("crusher", "quartz", 1, "powder_quartz", 2000),
    ("crusher", "specialty_resin_vine", 1, "powder_resin", 2000),
    ("furnace", "quartz", 1, "boule_quartz", 4000),
    ("former_t1", "powder_resin", 2, "tube_resin", 3000),
    ("former_t1", "powder_plastic", 2, "tube_plastic", 3000),
    ("former_t1", "powder_rubber", 2, "tube_rubber", 3000),
    ("press", "powder_resin", 2, "plate_resin", 3000),
    ("furnace", "clay", 1, "brick", 4000),
    ("furnace", "glass", 1, "boule_glass", 4000),
    ("crusher", "specialty_red_crystal", 1, "red_crystal", 2000),
    // 富集台收的金、铅、银矿石块：比直接出锭多费一倍料，经富集台能碎出三份粉。
    ("centrifuge_t2", "tailings", 8, "ore_chunk_gold", 6000),
    ("centrifuge_t2", "slag", 2, "ore_chunk_lead", 4000),
    ("separator_t3", "ingot_lead", 8, "ore_chunk_silver", 6000),
];

/// 原矿方块直熔的暂定配方（与既有炉渣/尾砂兼容路径并行，使用独立配方编号避免冲突）。
const ORE_RECIPES: &[(&str, &str, u32, &str, u64)] = &[
    ("furnace_t2", "ore_gold", 1, "ingot_gold", 4000),
    ("furnace_t2", "ore_lead", 1, "ingot_lead", 4000),
    ("furnace_t2", "ore_silver", 1, "ingot_silver", 4000),
];

fn build_row(
    id: String,
    station: &str,
    input: &str,
    count: u32,
    output: &str,
    time_ms: u64,
) -> Option<Value> {
    // 基础熔炉烧燃料，不耗电，与沙盒的铁、铜冶炼一致。
    let energy = if station == HEARTH {
        0
    } else {
        energy_for(station_balance(station)?, time_ms)
    };
    Some(json!({
        "id": id,
        "station": station,
        "output": {"item": output, "count": 1},
        "inputs": [{"item": input, "count": count}],
        "time_ms": time_ms,
        "energy": energy
    }))
}

/// 可接入的原料来源配方。`exists` 判断物品键是否已登记，缺料或缺工位的配方跳过。
pub fn source_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let base = RECIPES
        .iter()
        .filter(|(_, input, _, output, _)| exists(input) && exists(output))
        .filter_map(|&(station, input, count, output, time_ms)| {
            let id = format!("{PROVISIONAL_PREFIX}source_{output}_{station}");
            build_row(id, station, input, count, output, time_ms)
        });
    let ores = ORE_RECIPES
        .iter()
        .filter(|(_, input, _, output, _)| exists(input) && exists(output))
        .filter_map(|&(station, input, count, output, time_ms)| {
            let id = format!("{PROVISIONAL_PREFIX}source_{input}_to_{output}");
            build_row(id, station, input, count, output, time_ms)
        });
    base.chain(ores)
        .chain(orbital::recipes(exists))
        .chain(specialty::recipes(exists))
        .chain(specialty_mix::recipes(exists))
        .collect()
}
