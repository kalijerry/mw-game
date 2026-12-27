//! 色环花：野外只长红、蓝、紫花和金花，其余颜色靠相邻两色配出来（配方暂定）。
//!
//! 蜂的花色突变要求蜂箱近旁摆着对应颜色的花。

use serde_json::{json, Value};

use super::super::balance::PROVISIONAL_PREFIX;

/// （产出的花，左料，右料，件数）。两个料写同一个时横排放两份。
const ROWS: &[(&str, &str, &str, u32)] = &[
    ("flower_yellow", "bloom_gold", "bloom_gold", 2),
    ("flower_orange", "flower_red", "flower_yellow", 2),
    ("flower_green", "flower_yellow", "flower_blue", 2),
    ("flower_lime", "flower_yellow", "flower_green", 2),
    ("flower_cyan", "flower_green", "flower_blue", 2),
    ("flower_teal", "flower_green", "flower_cyan", 2),
    ("flower_azure", "flower_cyan", "flower_blue", 2),
    ("flower_magenta", "flower_violet", "flower_red", 2),
    ("flower_rose", "flower_magenta", "flower_red", 2),
];

pub(super) fn flower_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    ROWS.iter()
        .filter(|(out, a, b, _)| exists(out) && exists(a) && exists(b))
        .map(|&(out, a, b, count)| {
            // 单放一朵金花出的是染料，所以黄花要并排两朵。
            let (shape, key) = if a == b {
                (["AA"], json!({"A": a}))
            } else {
                (["AB"], json!({"A": a, "B": b}))
            };
            json!({"id": format!("{PROVISIONAL_PREFIX}{out}"), "station": "workbench",
                "shape": shape, "key": key, "output": {"item": out, "count": count}})
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::ROWS;

    /// 蜂种条件里点名的每种花，都能从野外的花一路配出来。
    #[test]
    fn every_bee_flower_is_craftable_from_wild_ones() {
        let mut have = vec!["flower_red", "flower_blue", "flower_violet", "bloom_gold"];
        for &(out, a, b, _) in ROWS {
            assert!(
                have.contains(&a) && have.contains(&b),
                "{out} 的料排在它后面"
            );
            have.push(out);
        }
        let bees = include_str!("../../../../mw-husbandry/data/bees.json");
        for part in bees.split("\"base:flower_").skip(1) {
            let name = format!("flower_{}", part.split('"').next().unwrap_or_default());
            assert!(have.contains(&name.as_str()), "蜂要的 {name} 做不出来");
        }
    }
}
