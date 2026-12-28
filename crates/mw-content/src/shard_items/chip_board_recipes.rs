//! 用成品芯片装控制板的暂定配方：五档和七档各一条，一枚芯片、一张板、两根线出两块，
//! 比不用芯片的配方省一半金属和四分之三的线。不用芯片的配方保留，没有封装厂也能升档。
//! 七档那条是时代入口，在星铂熔接炉上做。

use serde_json::{json, Value};

use super::balance::{PROVISIONAL_PREFIX, STEP_MS};
use super::component_recipes::{METALS, PIECE_MS};

/// 控制板档位减去芯片代数。
const TIER_ABOVE_GENERATION: usize = 3;

/// 芯片控制板配方。要排在不用芯片的配方前面：装配机默认取第一条开得了工的，放了芯片就该用上。
pub fn chip_board_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    [5usize, 7]
        .into_iter()
        .filter_map(|tier| {
            let chip = format!("ic_g{}", tier - TIER_ABOVE_GENERATION);
            let board = format!("control_board_t{tier}");
            let [plate, ..] = METALS[tier - 1];
            let known = [chip.as_str(), &board, plate, "wire"]
                .iter()
                .all(|k| exists(k));
            known.then(|| {
                json!({
                    "id": format!("{PROVISIONAL_PREFIX}chip_{board}"),
                    "station": if tier == 7 { "star_fuser_t7" } else { "assembler" },
                    "output": {"item": board, "count": 2},
                    "inputs": [
                        {"item": chip, "count": 1},
                        {"item": plate, "count": 1},
                        {"item": "wire", "count": 2},
                    ],
                    "time_ms": PIECE_MS,
                    "energy": PIECE_MS / STEP_MS,
                })
            })
        })
        .collect()
}

/// 电路板和水处理的单机物料。
pub(super) fn materials() -> impl Iterator<Item = Value> {
    [
        ("via_bit", "微孔钻头", "iron_rod"),
        ("via_seed", "沉铜底层", "iron_plate"),
        ("via_copper", "孔壁电镀", "plate"),
        ("via_resist", "抗蚀图膜", "plate"),
        ("via_ink", "阻焊油墨", "bucket_crude_oil"),
        ("smd_resistor", "碳膜电阻", "wire"),
        ("smd_cap", "叠层电容", "plate"),
        ("smd_choke", "绕线电感", "gear"),
        ("smd_diode", "硅二极管", "circuit"),
        ("smd_tape", "定位料带", "wire"),
        ("smd_loaded", "贴装板", "circuit"),
        ("smd_warm", "均温板", "circuit"),
        ("smd_hot", "峰温焊板", "circuit"),
        ("smd_fault", "虚焊板", "iron_plate"),
        ("smd_stripped", "拆焊底板", "plate"),
        ("smd_rework", "返修板", "circuit"),
        ("smd_panel", "控制面板", "circuit"),
        ("ion_fibre", "反渗透膜", "wire"),
        ("ion_beads", "离子交换树脂", "iron_dust"),
    ]
    .into_iter()
    .map(|(key, name, icon)| {
        json!({"key": key, "name": name, "category": "material",
            "max_stack": super::DEFAULT_STACK, "color": 0x47_97_87, "icon": icon})
    })
}
