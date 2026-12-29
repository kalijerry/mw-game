//! 致密核多步链（分级压机 `dense_press` 与约束烧结炉 `constraint_furnace`）的来源登记。
//!
//! 原料清单、净粉用量与取向与 `crates/mw-endgame/src/dense_works.rs` 一致；
//! 普通粉物品键与 `crates/mw-mod-dense/src/ids.rs` 一致。

use crate::know::{How, Way};
use mw_items::ItemRegistry;
use std::collections::BTreeMap;

/// 粉套物品键。
const SLEEVE: &str = "powder_sleeve";
/// 分级压机工位键。
const PRESS: &str = "dense_press";
/// 约束烧结炉工位键。
const FURNACE: &str = "constraint_furnace";
/// 压制或烧结单件的粗估耗时（秒），仅用于规划排序。
const STEP_SECS: f64 = 120.0;

/// 致密核原料条目：`(原料键, 净粉份数, 附加取向前缀)`。
const DENSE_MATERIALS: [(&str, u32, Option<&str>); 13] = [
    ("iron", 1_000, Some("bearing")),
    ("copper", 1_000, Some("bearing")),
    ("tin", 1_000, Some("thermal")),
    ("zinc", 1_000, Some("thermal")),
    ("lead", 1_000, None),
    ("nickel", 1_000, Some("thermal")),
    ("gold", 200, Some("thermal")),
    ("quartz", 500, Some("bearing")),
    ("red_crystal", 500, None),
    ("basalt", 500, None),
    ("sulfur", 500, None),
    ("resin", 500, None),
    ("coal", 1_000, Some("bearing")),
];

/// 普通粉物品键（与 `mw_mod_dense::DenseIds::ordinary` 一致）。
fn ordinary_powder(key: &str) -> String {
    match key {
        "iron" | "copper" | "basalt" => format!("{key}_dust"),
        "red_crystal" => key.to_owned(),
        _ => format!("powder_{key}"),
    }
}

/// 将 `dense_press` 压坯与 `constraint_furnace` 烧核配方记入来源表（仅登记当前物品表中存在的条目）。
pub(crate) fn dense_ways(items: &ItemRegistry, ways: &mut BTreeMap<String, Vec<Way>>) {
    let has = |key: &str| items.id(key).is_some();
    let has_press = has(PRESS) && has(SLEEVE);
    let has_furnace = has(FURNACE);
    if !has_press && !has_furnace {
        return;
    }
    for (key, clean_qty, alt_aim) in DENSE_MATERIALS {
        let blank = format!("dense_blank_{key}");
        if !has(&blank) {
            continue;
        }
        if has_press {
            let clean = format!("clean_{key}");
            if has(&clean) {
                ways.entry(blank.clone()).or_default().push(Way {
                    how: How::Machine(PRESS.to_owned(), format!("{PRESS}:{key}:pure")),
                    inputs: vec![(clean, clean_qty), (SLEEVE.to_owned(), 1)],
                    out: 1,
                    secs: STEP_SECS,
                });
            }
            let raw = ordinary_powder(key);
            if has(&raw) {
                ways.entry(blank.clone()).or_default().push(Way {
                    how: How::Machine(PRESS.to_owned(), format!("{PRESS}:{key}:raw")),
                    inputs: vec![(raw, clean_qty * 5 / 2), (SLEEVE.to_owned(), 1)],
                    out: 1,
                    secs: STEP_SECS,
                });
            }
        }
        if has_furnace {
            for aim in std::iter::once("dense").chain(alt_aim) {
                let core = format!("{aim}_core_{key}");
                if has(&core) {
                    ways.entry(core).or_default().push(Way {
                        how: How::Machine(FURNACE.to_owned(), format!("{FURNACE}:{aim}:{key}")),
                        inputs: vec![(blank.clone(), 1)],
                        out: 1,
                        secs: STEP_SECS,
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_items(keys: &[&str]) -> ItemRegistry {
        let rows: Vec<String> = keys
            .iter()
            .map(|k| {
                format!(r#"{{"key":"{k}","name":"{k}","category":"material","max_stack":64}}"#)
            })
            .collect();
        let json = format!(r#"{{"items":[{}]}}"#, rows.join(","));
        ItemRegistry::from_json(&json).expect("valid test items json")
    }

    #[test]
    fn registers_dense_press_and_constraint_furnace_ways_for_iron_and_gold() {
        let items = make_items(&[
            PRESS,
            FURNACE,
            SLEEVE,
            "clean_iron",
            "iron_dust",
            "dense_blank_iron",
            "dense_core_iron",
            "bearing_core_iron",
            "clean_gold",
            "powder_gold",
            "dense_blank_gold",
            "dense_core_gold",
            "thermal_core_gold",
            "red_crystal",
            "basalt_dust",
            "powder_coal",
        ]);
        let mut ways = BTreeMap::new();
        dense_ways(&items, &mut ways);

        let blank_iron = &ways["dense_blank_iron"];
        assert_eq!(blank_iron.len(), 2);
        assert_eq!(blank_iron[0].inputs[0], ("clean_iron".into(), 1_000));
        assert_eq!(blank_iron[1].inputs[0], ("iron_dust".into(), 2_500));

        assert_eq!(
            ways["dense_core_iron"][0].how,
            How::Machine(FURNACE.into(), "constraint_furnace:dense:iron".into())
        );
        assert_eq!(
            ways["bearing_core_iron"][0].how,
            How::Machine(FURNACE.into(), "constraint_furnace:bearing:iron".into())
        );
        assert_eq!(
            ways["thermal_core_gold"][0].inputs,
            vec![("dense_blank_gold".into(), 1)]
        );
        assert_eq!(ordinary_powder("basalt"), "basalt_dust");
        assert_eq!(ordinary_powder("red_crystal"), "red_crystal");
        assert_eq!(ordinary_powder("coal"), "powder_coal");
    }

    #[test]
    fn skips_dense_ways_when_stations_are_absent() {
        let items = make_items(&["dense_core_iron", "dense_blank_iron", "iron_dust"]);
        let mut ways = BTreeMap::new();
        dense_ways(&items, &mut ways);
        assert!(ways.is_empty());
    }
}
