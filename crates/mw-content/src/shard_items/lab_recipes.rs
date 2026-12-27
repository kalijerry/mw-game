//! 基因实验室耗材的暂定配方（待平衡）：菌种、蜂蜜、果泥、骨粉、生物质与耐温/耐湿驯化剂，都是徒手配方。
//!
//! 分片只登记了这些物品，没有给来处；缺了它们实验室在生存里无法开工，或强依赖蜂巢副产才能起手。

use serde_json::Value;

use super::balance::PROVISIONAL_PREFIX;
use super::hand_recipes;
use super::HAND_STATION;

mod sample;
pub(super) use sample::item_rows as sample_item_rows;
pub use sample::sample_byproducts;

/// 产出、件数、材料。
type Row = (&'static str, u64, &'static [(&'static str, u64)]);

const ROWS: [Row; 14] = [
    ("honey", 2, &[("comb_field", 1)]),
    ("fruit_puree", 2, &[("berry", 2)]),
    ("bone_meal", 2, &[("bone", 1)]),
    ("strain_yeast", 1, &[("fruit_puree", 2), ("sawdust", 1)]),
    ("strain_enzyme", 1, &[("honey", 2), ("bone_meal", 1)]),
    ("strain_culture", 1, &[("bone_meal", 2), ("sawdust", 2)]),
    ("strain_leach", 1, &[("strain_culture", 1), ("tailings", 4)]),
    ("strain_fixer", 1, &[("strain_culture", 1), ("biomass", 2)]),
    (
        "strain_cellulose",
        1,
        &[("strain_yeast", 1), ("sawdust", 4)],
    ),
    (
        "strain_lactic",
        1,
        &[("strain_yeast", 1), ("honey", 1), ("bone_meal", 1)],
    ),
    (
        "strain_acetic",
        1,
        &[("strain_yeast", 1), ("fruit_puree", 2)],
    ),
    ("biomass", 2, &[("sawdust", 2), ("bone_meal", 1)]),
    ("acclimation_temp", 4, &[("honey", 2), ("sawdust", 2)]),
    ("acclimation_humid", 4, &[("honey", 2), ("fruit_puree", 2)]),
];

/// 材料或产出未登记的配方整条跳过。连同采样建档那一组。
pub(super) fn lab_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    ROWS.iter()
        .filter(|(out, _, inputs)| exists(out) && inputs.iter().all(|(k, _)| exists(k)))
        .map(|(out, n, inputs)| {
            let inputs: Vec<(String, u64)> =
                inputs.iter().map(|(k, n)| ((*k).to_owned(), *n)).collect();
            let id = format!("{PROVISIONAL_PREFIX}lab_{out}");
            let out = ((*out).to_owned(), *n);
            hand_recipes::row(&id, HAND_STATION, &inputs, &out, 0, 0)
        })
        .chain(sample::sample_recipes(exists))
        .collect()
}
