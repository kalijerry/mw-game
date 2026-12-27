//! 铂族分离与稀土强磁的物品和物品配方（数量全部暂定，待平衡）。
//!
//! 铂族：铜电解的阳极泥 → 硫酸脱贱金属 → 盐酸浸出沉钯铂 → 硝酸蒸锇钌 → 盐酸分铑铱。
//! 稀土：重砂（由矿石处理提供）→ 硫酸酸解 → 溶剂萃取分轻重组 → 单一氧化物 → 磁钢。
//! 带流体的工序在化工表与机器壳表里（见 `tests/platinum_rare_earth.rs`），这里只有物品和纯固体工序。

use serde_json::{json, Value};

use super::balance::{energy_for, station_balance, PROVISIONAL_PREFIX, STEP_MS};

/// 本专题新增的物品：键、中文名、颜色。
const ITEMS: &[(&str, &str, u32)] = &[
    ("anode_slime", "阳极泥", 0x4a_3f_4f),
    ("slime_residue", "脱铜阳极泥", 0x5c_50_58),
    ("pgm_insoluble", "难溶铂族渣", 0x55_55_60),
    ("rhodium_iridium_residue", "铑铱渣", 0x66_60_6e),
    ("powder_palladium", "钯粉", 0xc8_c4_bc),
    ("powder_rhodium", "铑粉", 0xd8_c8_c8),
    ("powder_iridium", "铱粉", 0xe0_e4_d8),
    ("powder_osmium", "锇粉", 0x8a_9c_b8),
    ("powder_ruthenium", "钌粉", 0xa8_a8_b4),
    ("rare_earth_concentrate", "稀土精矿", 0x9a_80_60),
    ("light_earth_mix", "轻稀土混合料", 0xb0_90_80),
    ("heavy_earth_mix", "重稀土混合料", 0x80_70_90),
    ("oxide_neodymium", "氧化钕", 0xa8_90_c8),
    ("oxide_cerium", "氧化铈", 0xe8_d8_a0),
    ("oxide_dysprosium", "氧化镝", 0xa0_c8_b0),
    ("oxide_yttrium", "氧化钇", 0xe8_e8_f0),
    ("magnet_blank", "磁钢毛坯", 0x70_70_78),
    ("magnet_rare_earth", "稀土磁钢", 0x50_58_68),
    ("motor_rare_earth", "稀土永磁电机", 0x60_78_90),
    ("pt_catalyst", "铂催化剂", 0xc0_b8_a0),
    ("spent_pt_catalyst", "失活铂催化剂", 0x60_58_50),
    ("oxide_praseodymium", "氧化镨", 0x80_b0_70),
    ("oxide_samarium", "氧化钐", 0xe0_c8_b8),
    ("oriented_compact", "取向磁坯", 0x68_68_74),
    ("magnet_flake", "磁钢速凝片", 0x80_80_8c),
    ("magnet_powder", "磁钢粉", 0x58_58_60),
    ("magnet_samarium", "钐铁磁钢", 0x78_70_60),
    ("magnetic_bearing", "磁悬浮轴承", 0x90_a8_c0),
    ("linear_motor", "直线电机", 0xc8_8a_58),
];

/// `(编号后缀, 工位, 产出与件数, 配料, 工时毫秒)`。
type Row = (
    &'static str,
    &'static str,
    (&'static str, u32),
    &'static [(&'static str, u32)],
    u64,
);

const RECIPES: &[Row] = &[
    (
        "smelt_platinum_powder",
        "furnace_t2",
        ("ingot_platinum", 1),
        &[("powder_platinum", 1)],
        8000,
    ),
    (
        "assemble_magnet",
        "assembler",
        ("magnet_rare_earth", 1),
        &[("magnet_blank", 1), ("wire", 2)],
        4000,
    ),
    (
        "assemble_magnet_motor",
        "assembler",
        ("motor_rare_earth", 1),
        &[("magnet_rare_earth", 2), ("wire", 8), ("rod_iron", 1)],
        4000,
    ),
    // 铂催化剂用在石脑油重整（化工控制器），失活后回收铂。
    (
        "load_pt_catalyst",
        "assembler",
        ("pt_catalyst", 4),
        &[("catalyst", 4), ("powder_platinum", 1)],
        4000,
    ),
    // 取向成形再充磁：同样的毛坯多出一半磁钢，代价是一份氧化镨。
    (
        "orient_compact",
        "press",
        ("oriented_compact", 6),
        &[("magnet_blank", 4), ("oxide_praseodymium", 1)],
        8000,
    ),
    // 速凝、氢碎出来的细粉晶粒齐，压型出坯更多（化工控制器两步见 magnet_powder.json）。
    (
        "orient_powder",
        "press",
        ("oriented_compact", 8),
        &[("magnet_powder", 4), ("oxide_praseodymium", 1)],
        8000,
    ),
    (
        "magnetize_compact",
        "assembler",
        ("magnet_rare_earth", 1),
        &[("oriented_compact", 1)],
        4000,
    ),
    (
        "assemble_samarium_magnet",
        "assembler",
        ("magnet_samarium", 1),
        &[("oxide_samarium", 1), ("iron_dust", 2)],
        4000,
    ),
    (
        "assemble_magnetic_bearing",
        "assembler",
        ("magnetic_bearing", 1),
        &[("magnet_samarium", 2), ("rod_iron", 2)],
        4000,
    ),
    // 直线电机：把转子摊平铺在导轨上，磁浮干线和投送导轨靠它推。
    (
        "assemble_linear_motor",
        "assembler",
        ("linear_motor", 1),
        &[("magnet_rare_earth", 2), ("guide_rail", 1), ("wire", 8)],
        8000,
    ),
    // 铈与钇的去处：废气催化剂和耐火砖各多一条做法。
    (
        "cerium_catalyst",
        "assembler",
        ("catalyst", 4),
        &[("oxide_cerium", 1), ("powder_clay", 2)],
        4000,
    ),
    (
        "yttria_brick",
        "assembler",
        ("refractory_brick", 8),
        &[("oxide_yttrium", 1), ("brick", 8)],
        4000,
    ),
];

/// 非它不可的去处：这些设备的配方在原有配料外再加一样，`(设备, 料, 件数)`。
pub(super) const NEEDED_BY: &[(&str, &str, u32)] = &[
    ("pcb_mounter_t5", "powder_palladium", 4),
    ("car_engine_line_t4", "powder_rhodium", 2),
    ("crystal_puller_t5", "powder_iridium", 4),
    ("wafer_stepper_t5", "powder_ruthenium", 4),
    ("wafer_saw_t6", "powder_osmium", 4),
    ("stacker_crane_t4", "motor_rare_earth", 2),
    ("wafer_saw_t6", "magnetic_bearing", 2),
];

/// 给已生成的设备配方补上 [`NEEDED_BY`] 的料，再接上本文件的固体工序。
pub(super) fn apply(recipes: &mut Vec<Value>, exists: &impl Fn(&str) -> bool) {
    for r in recipes.iter_mut() {
        for &(machine, part, n) in NEEDED_BY {
            if r["output"]["item"] != machine || !exists(part) {
                continue;
            }
            if let Some(inputs) = r["inputs"].as_array_mut() {
                inputs.push(json!({"item": part, "count": n}));
            }
        }
    }
    recipes.extend(platinum_recipes(exists));
}

/// 物品行，接在分片物品之后。
pub(super) fn item_rows() -> Vec<Value> {
    ITEMS
        .iter()
        .map(|&(key, name, color)| {
            json!({"key": key, "name": name, "category": "material",
                   "max_stack": super::DEFAULT_STACK, "color": color})
        })
        .collect()
}

/// 纯固体工序；缺任何一种料或成品的那条不给。
fn platinum_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    RECIPES
        .iter()
        .filter(|(_, _, out, inputs, _)| exists(out.0) && inputs.iter().all(|i| exists(i.0)))
        .filter_map(|&(id, station, out, inputs, time_ms)| {
            // 装配机没有平衡表行，按工时计能耗（与组件配方一致）。
            let energy = if station == "assembler" {
                time_ms / STEP_MS
            } else {
                energy_for(station_balance(station)?, time_ms)
            };
            let inputs: Vec<Value> = inputs
                .iter()
                .map(|(k, n)| json!({"item": k, "count": n}))
                .collect();
            Some(
                json!({"id": format!("{PROVISIONAL_PREFIX}{id}"), "station": station,
                "output": {"item": out.0, "count": out.1}, "inputs": inputs,
                "time_ms": time_ms, "energy": energy}),
            )
        })
        .collect()
}
