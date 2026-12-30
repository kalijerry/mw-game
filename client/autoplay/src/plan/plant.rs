//! `--plan` 的整厂工序兜底展开：直接读取 `mw_play::source_book` 中来自
//! `mw_factory_host::plant_steps()` 的 `ui.source.plant` 条目，避免重复手写配方。
//!
//! 注意：`SourceBook` 只记录物品投料与工位方块，不包含流体投料、产出件数与工时；
//! 因此该路径仅用于 `--plan` 展示，不改动 `know::Book` 的运行时估价。

use mw_autoplay::bot::Bot;
use mw_items::source::{Source, SourceBook, Way as SourceWay};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

const MAX_DEPTH: usize = 12;
const PLANT_NOTE: &str = "ui.source.plant";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct StepNode {
    pub(super) label: String,
    pub(super) inputs: Vec<(String, u32)>,
}

/// 解析 `ui.source.plant` 条目：末项为工位方块，其余按出现次数汇总为物品投料。
pub(super) fn decode_plant_source(source: &Source) -> Option<(&str, Vec<(String, u32)>)> {
    if source.way != SourceWay::Plant || source.note != PLANT_NOTE || source.needs.is_empty() {
        return None;
    }
    let (station, raw_inputs) = source.needs.split_last()?;
    let mut counts: BTreeMap<&str, u32> = BTreeMap::new();
    for item in raw_inputs {
        *counts.entry(item.as_str()).or_default() += 1;
    }
    let inputs = counts
        .into_iter()
        .map(|(key, count)| (key.to_owned(), count))
        .collect();
    Some((station.as_str(), inputs))
}

/// 按确定性规则挑选不与 `visiting` 形成循环的整厂工序。
pub(super) fn pick_plant_node(
    sources: &SourceBook,
    item: &str,
    visiting: &BTreeSet<String>,
) -> Option<StepNode> {
    let mut candidates: Vec<(&str, Vec<(String, u32)>)> = sources
        .of(item)
        .iter()
        .filter_map(decode_plant_source)
        .filter(|(_, inputs)| inputs.iter().all(|(k, _)| !visiting.contains(k)))
        .collect();
    if candidates.is_empty() {
        return None;
    }
    candidates.sort_by(|(station_a, inputs_a), (station_b, inputs_b)| {
        let total = |list: &[(String, u32)]| list.iter().map(|(_, n)| *n).sum::<u32>();
        (inputs_a.len(), total(inputs_a), *station_a).cmp(&(
            inputs_b.len(),
            total(inputs_b),
            *station_b,
        ))
    });
    let (station, inputs) = candidates.remove(0);
    Some(StepNode {
        label: format!("（整厂工序）← Plant(\"{station}\")"),
        inputs,
    })
}

/// 结合 `bot.book` 与 `mw_play::source_book` 渲染 `item` 的做法树。
pub(super) fn format_plan_with_plants(bot: &Bot, sources: &SourceBook, item: &str) -> String {
    format_plan(item, &|name, visiting| {
        let cost = bot.book.cost(name);
        if cost.is_finite() {
            let best = bot.book.ways(name).iter().min_by(|a, b| {
                bot.book
                    .way_cost(&bot.items, a)
                    .total_cmp(&bot.book.way_cost(&bot.items, b))
            })?;
            return Some(StepNode {
                label: format!("（约 {cost:.0} 秒）← {:?}", best.how),
                inputs: best.inputs.clone(),
            });
        }
        if let Some(plant) = pick_plant_node(sources, name, visiting) {
            return Some(plant);
        }
        let best = bot.book.ways(name).iter().min_by(|a, b| {
            bot.book
                .way_cost(&bot.items, a)
                .total_cmp(&bot.book.way_cost(&bot.items, b))
        })?;
        Some(StepNode {
            label: format!("（约 {cost:.0} 秒）← {:?}", best.how),
            inputs: best.inputs.clone(),
        })
    })
}

fn format_plan(item: &str, pick: &impl Fn(&str, &BTreeSet<String>) -> Option<StepNode>) -> String {
    let mut out = String::new();
    let mut visiting = BTreeSet::new();
    write_plan(&mut out, item, 0, pick, &mut visiting);
    out
}

fn write_plan(
    out: &mut String,
    item: &str,
    depth: usize,
    pick: &impl Fn(&str, &BTreeSet<String>) -> Option<StepNode>,
    visiting: &mut BTreeSet<String>,
) {
    let pad = "  ".repeat(depth);
    if !visiting.insert(item.to_owned()) {
        let _ = writeln!(out, "{pad}{item}（检测到循环）");
        return;
    }
    let Some(node) = pick(item, visiting) else {
        let _ = writeln!(out, "{pad}{item}：没有来源");
        visiting.remove(item);
        return;
    };
    let _ = writeln!(out, "{pad}{item}{}", node.label);
    if depth < MAX_DEPTH {
        for (k, n) in &node.inputs {
            let _ = writeln!(out, "{pad}  ×{n}");
            write_plan(out, k, depth + 1, pick, visiting);
        }
    }
    visiting.remove(item);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_only_plant_note_and_counts_duplicate_inputs() {
        let mut book = SourceBook::default();
        book.add(
            "profile_aluminum",
            SourceWay::Plant,
            &["ingot_aluminum", "ingot_aluminum", "alum_profile_press_t4"],
            PLANT_NOTE,
        );
        book.add(
            "profile_aluminum",
            SourceWay::Plant,
            &["ingot_aluminum", "alumworks"],
            "ui.source.byproduct",
        );
        let decoded = decode_plant_source(&book.of("profile_aluminum")[0]).expect("valid plant");
        assert_eq!(
            decoded,
            ("alum_profile_press_t4", vec![("ingot_aluminum".into(), 2)])
        );
        assert!(decode_plant_source(&book.of("profile_aluminum")[1]).is_none());
    }

    #[test]
    fn avoids_cyclic_plant_candidate_and_prefers_fewer_inputs() {
        let mut book = SourceBook::default();
        book.add(
            "ingot_aluminum",
            SourceWay::Plant,
            &["profile_aluminum", "scrap_recast"],
            PLANT_NOTE,
        );
        book.add(
            "ingot_aluminum",
            SourceWay::Plant,
            &["alumina", "coke", "alum_cell_t4"],
            PLANT_NOTE,
        );
        let visiting = BTreeSet::from(["profile_aluminum".to_owned()]);
        let picked = pick_plant_node(&book, "ingot_aluminum", &visiting).expect("acyclic pick");
        assert_eq!(picked.label, "（整厂工序）← Plant(\"alum_cell_t4\")");
        assert_eq!(
            picked.inputs,
            vec![("alumina".into(), 1), ("coke".into(), 1)]
        );
    }

    #[test]
    fn format_plan_falls_back_to_plant_and_breaks_cycles() {
        let mut book = SourceBook::default();
        book.add(
            "profile_aluminum",
            SourceWay::Plant,
            &["ingot_aluminum", "ingot_aluminum", "alum_profile_press_t4"],
            PLANT_NOTE,
        );
        let out = format_plan("profile_aluminum", &|name, visiting| {
            if name == "ingot_aluminum" {
                return Some(StepNode {
                    label: "（约 10 秒）← Grid(\"mock_ingot\")".into(),
                    inputs: Vec::new(),
                });
            }
            pick_plant_node(&book, name, visiting)
        });
        assert!(
            out.contains("profile_aluminum（整厂工序）← Plant(\"alum_profile_press_t4\")"),
            "{out}"
        );
        assert!(out.contains("  ×2\n  ingot_aluminum（约 10 秒）"), "{out}");
    }
}
