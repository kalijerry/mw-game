//! 合同台发放的时代工艺图纸来源登记（仅补齐配方表之外的图纸奖励）。
//!
//! 原料与工位与 `crates/mw-content/data/contracts/eras.json` 中的 `era_plan_*_print` 加印合同一致。

use crate::know::{How, Way};
use mw_items::ItemRegistry;
use std::collections::BTreeMap;

/// 合同台工位物品键。
const DESK: &str = "contract_desk";
/// 单张加印图纸的粗估耗时（秒），仅用于规划排序。
const PRINT_SECS: f64 = 60.0;

/// 加印合同条目。
struct EraPlanPrint {
    plan: &'static str,
    id: &'static str,
    inputs: &'static [(&'static str, u32)],
}

/// 由合同台发放的工艺图纸加印条目（与 `crates/mw-content/data/contracts/eras.json` 一致）。
const ERA_PLAN_PRINTS: [EraPlanPrint; 4] = [
    EraPlanPrint {
        plan: "era_plan_electric",
        id: "contract:era_plan_electric_print",
        inputs: &[("paper", 16), ("coal", 4)],
    },
    EraPlanPrint {
        plan: "era_plan_info",
        id: "contract:era_plan_info_print",
        inputs: &[("paper", 16), ("coal", 4)],
    },
    EraPlanPrint {
        plan: "era_plan_smart",
        id: "contract:era_plan_smart_print",
        inputs: &[("paper", 16), ("coal", 4)],
    },
    EraPlanPrint {
        plan: "era_plan_beyond",
        id: "contract:era_plan_beyond_print",
        inputs: &[("paper", 16), ("coal", 4)],
    },
];

/// 将合同台发放的工艺图纸来源记入来源表（仅登记当前物品表中存在的条目）。
pub(crate) fn contract_ways(items: &ItemRegistry, ways: &mut BTreeMap<String, Vec<Way>>) {
    let has = |key: &str| items.id(key).is_some();
    if !has(DESK) {
        return;
    }
    for entry in ERA_PLAN_PRINTS {
        if !has(entry.plan) || !entry.inputs.iter().all(|(k, _)| has(k)) {
            continue;
        }
        ways.entry(entry.plan.to_owned()).or_default().push(Way {
            how: How::Machine(DESK.to_owned(), entry.id.to_owned()),
            inputs: entry
                .inputs
                .iter()
                .map(|(k, n)| ((*k).to_owned(), *n))
                .collect(),
            out: 1,
            secs: PRINT_SECS,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::know::Book;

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
    fn registers_era_plan_prints_from_contract_desk() {
        let items = make_items(&[
            DESK,
            "era_plan_electric",
            "era_plan_info",
            "era_plan_smart",
            "era_plan_beyond",
            "paper",
            "coal",
        ]);
        let mut ways = BTreeMap::new();
        contract_ways(&items, &mut ways);
        for (plan, id) in [
            ("era_plan_electric", "contract:era_plan_electric_print"),
            ("era_plan_info", "contract:era_plan_info_print"),
            ("era_plan_smart", "contract:era_plan_smart_print"),
            ("era_plan_beyond", "contract:era_plan_beyond_print"),
        ] {
            let list = &ways[plan];
            assert_eq!(list.len(), 1);
            assert_eq!(list[0].how, How::Machine(DESK.into(), id.into()));
            assert_eq!(
                list[0].inputs,
                vec![("paper".into(), 16), ("coal".into(), 4)]
            );
        }
    }

    #[test]
    fn skips_contract_ways_when_desk_or_plan_is_absent() {
        let items = make_items(&["era_plan_electric", "paper", "coal"]);
        let mut ways = BTreeMap::new();
        contract_ways(&items, &mut ways);
        assert!(ways.is_empty());

        let no_plan = make_items(&[DESK, "paper", "coal"]);
        contract_ways(&no_plan, &mut ways);
        assert!(ways.is_empty());
    }

    #[test]
    fn boule_silicon_and_crystal_puller_price_finite_with_contract_plan() {
        let items = make_items(&[
            DESK,
            "paper",
            "coal",
            "era_plan_electric",
            "cable_winder",
            "cable",
            "cable_t5",
            "crystal_puller_t5",
            "boule_silicon",
        ]);
        let mut book = Book::empty();
        for raw in [DESK, "paper", "coal"] {
            book.add(raw, Way::bare(How::Grid(format!("raw_{raw}")), 1, 1.0));
        }
        book.add(
            "cable_winder",
            Way {
                how: How::Grid("shardm_shell_cable_winder".into()),
                inputs: vec![("era_plan_electric".into(), 1)],
                out: 1,
                secs: 1.0,
            },
        );
        book.add(
            "cable",
            Way::bare(
                How::Machine("cable_winder".into(), "shardm_cable".into()),
                4,
                2.0,
            ),
        );
        book.add(
            "cable_t5",
            Way {
                how: How::Grid("asm_cable_t5".into()),
                inputs: vec![("cable".into(), 1)],
                out: 1,
                secs: 3.0,
            },
        );
        book.add(
            "crystal_puller_t5",
            Way {
                how: How::Grid("shardm_shell_crystal_puller_t5".into()),
                inputs: vec![("cable_t5".into(), 1)],
                out: 1,
                secs: 9.0,
            },
        );
        book.add(
            "boule_silicon",
            Way::bare(
                How::Machine(
                    "crystal_puller_t5".into(),
                    "fluid:crystal_puller:boule_silicon".into(),
                ),
                1,
                24.0,
            ),
        );
        book.price(&items);
        assert!(book.cost("boule_silicon").is_infinite());

        let mut extra = BTreeMap::new();
        contract_ways(&items, &mut extra);
        for (item, list) in extra {
            for way in list {
                book.add(&item, way);
            }
        }
        book.price(&items);
        assert!(book.cost("era_plan_electric").is_finite());
        assert!(book.cost("crystal_puller_t5").is_finite());
        assert!(book.cost("boule_silicon").is_finite());
    }
}
