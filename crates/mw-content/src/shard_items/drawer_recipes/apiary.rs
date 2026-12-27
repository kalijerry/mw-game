//! 蜂框、蜂场模块与诱变剂的暂定合成配方（待平衡）。
//! 蜂框是四块木板加蜂蜡和一件特征材料；模块是四个铁锭加一件特征材料。

use serde_json::{json, Value};

use super::PROVISIONAL_PREFIX;

/// 产物与它在底料之外的特征材料。
const FRAMES: [(&str, &str); 6] = [
    ("hive_frame_life", "beeswax"),
    ("hive_frame_yield", "copper_ingot"),
    ("hive_frame_mutate", "mutagen"),
    ("hive_frame_stable", "iron_ingot"),
    ("hive_frame_humid", "sand"),
    ("hive_frame_climate", "coal"),
];
const MODULES: [(&str, &str); 9] = [
    ("apiary_module_mutate", "mutagen"),
    ("apiary_module_stable", "beeswax"),
    ("apiary_module_pollinate", "pollen_cluster"),
    ("apiary_module_sieve", "copper_ingot"),
    ("apiary_module_yield", "control_board_t1"),
    ("apiary_module_life", "royal_jelly"),
    ("apiary_module_temp", "ice_shard"),
    ("apiary_module_humid", "clay"),
    ("apiary_module_loop", "gear"),
];

/// 工业蜂场、实验室三台部件和刻录用的空数据卡。木蜂箱与终端的配方在工作台那张表里。
const MACHINES: [(&str, &[(&str, usize)]); 5] = [
    (
        "apiary_industrial_t3",
        &[
            ("apiary_wood", 1),
            ("iron_ingot", 4),
            ("control_board_t1", 1),
            ("glass", 2),
        ],
    ),
    (
        "mutagen_chamber_t4",
        &[
            ("iron_ingot", 4),
            ("glass", 2),
            ("control_board_t1", 1),
            ("mutagen", 1),
        ],
    ),
    (
        "template_writer_t4",
        &[
            ("iron_ingot", 4),
            ("control_board_t1", 2),
            ("wire_copper", 2),
        ],
    ),
    (
        "growth_vat_t5",
        &[("iron_ingot", 4), ("glass", 4), ("control_board_t1", 1)],
    ),
    ("data_card", &[("wire_copper", 2), ("glass", 1)]),
];

fn row(out: &str, inputs: Vec<&str>) -> Value {
    json!({"id": format!("{PROVISIONAL_PREFIX}{out}"), "station": "workbench",
        "shapeless": inputs, "output": {"item": out, "count": 1}})
}

/// 产物或任一原料未登记的配方整条跳过。
pub(super) fn apiary_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let frames = FRAMES.iter().map(|(out, mark)| {
        (
            *out,
            vec!["plank", "plank", "plank", "plank", "beeswax", *mark],
        )
    });
    let modules = MODULES.iter().map(|(out, mark)| {
        let base = ["iron_ingot"; 4];
        (*out, base.into_iter().chain([*mark]).collect())
    });
    let mutagen = (
        "mutagen",
        vec!["pollen_cluster", "pollen_cluster", "beeswax"],
    );
    let machines = MACHINES.iter().map(|(out, parts)| {
        let inputs = parts
            .iter()
            .flat_map(|&(item, n)| std::iter::repeat_n(item, n));
        (*out, inputs.collect())
    });
    frames
        .chain(modules)
        .chain([mutagen])
        .chain(machines)
        .filter(|(out, inputs)| exists(out) && inputs.iter().all(|k| exists(k)))
        .map(|(out, inputs)| row(out, inputs))
        .collect()
}
