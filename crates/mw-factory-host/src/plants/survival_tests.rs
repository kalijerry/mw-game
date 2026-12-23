//! 厂房里的每一样方块，生存模式都要造得出来：设备、终端、配套柜子和图纸上的每一格。
//!
//! 加了设备或图纸而没给配方、或者配料从原料走不通，这里会点名。

use std::collections::BTreeSet;

use super::{shared, PLANTS};
use crate::hall_print::HALL_PRINTS;

/// 全部厂房用得到的方块名，不带 `base:` 和朝向。
fn plant_blocks() -> BTreeSet<&'static str> {
    let mut out: BTreeSet<_> = shared::MODULES.iter().map(|m| m.0).collect();
    for plant in PLANTS {
        out.insert(plant.terminal);
        out.extend(plant.steps.iter().map(|s| s.block));
    }
    for print in HALL_PRINTS {
        let names = print.layout().into_values();
        out.extend(names.map(|n| n.split_once(':').map_or(n, |(base, _)| base)));
    }
    out
}

#[test]
fn every_plant_block_can_be_built_in_survival() {
    let extra = super::car::tests::vehicle_items();
    let (items, recipes) = mw_content::plant_items_with(&extra).unwrap();
    let have = mw_content::survival::reachable(&items, &recipes, |_| true).unwrap();
    let lost: Vec<_> = plant_blocks()
        .into_iter()
        .filter(|b| !have.contains(*b))
        .collect();
    assert!(lost.is_empty(), "生存里造不出来：{lost:?}");
}

/// 一张图纸的结构件成千上万，照配方做的批数要在玩家做得动的范围里。
#[test]
fn a_hall_does_not_take_thousands_of_batches() {
    let extra = super::car::tests::vehicle_items();
    let (items, recipes) = mw_content::plant_items_with(&extra).unwrap();
    for print in HALL_PRINTS {
        let layout = print.layout();
        let batches: usize = layout
            .values()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .map(|name| {
                let used = layout.values().filter(|n| *n == name).count();
                let key = name.split_once(':').map_or(*name, |(base, _)| base);
                let makers = recipes.makers(items.id(key).unwrap());
                used.div_ceil(makers[0].output.count as usize)
            })
            .sum();
        assert!(batches <= layout.len() / 8 + 100, "{}: {batches}", print.id);
    }
}

/// 一台设备拆成几个工位摆，一个工位不能按整台收料。大型组件有自己的价目表，不在这里核对。
#[test]
fn a_station_costs_less_than_a_whole_machine() {
    let extra = super::car::tests::vehicle_items();
    let (items, recipes) = mw_content::plant_items_with(&extra).unwrap();
    for step in PLANTS.iter().flat_map(|p| p.steps) {
        if step.modules.is_empty() {
            continue;
        }
        for r in recipes.makers(items.id(step.block).unwrap()) {
            if !r.id.starts_with("shardm_shell_") {
                continue;
            }
            let c = mw_content::shard_items::assembled_cost(step.tier);
            let whole = c.plates + c.gears + c.circuits + 1;
            let used: u32 = r.ingredients().iter().map(|s| s.count).sum();
            assert!(
                used * 2 <= whole,
                "{} 用料 {used}，整台 {whole}",
                step.block
            );
        }
    }
}
