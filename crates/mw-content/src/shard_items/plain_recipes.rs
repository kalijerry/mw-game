//! 不进装配报告计数的各组手写配方，按固定顺序接在一起。新的一组在这里加一行。

use serde_json::Value;

use super::*;

/// `harvest` 还认装入前就有的收获物，磨坊配方用。
pub(super) fn plain_recipes(
    exists: &impl Fn(&str) -> bool,
    harvest: &impl Fn(&str) -> bool,
) -> Vec<Value> {
    [
        drawer_recipes::drawer_recipes(exists),
        lab_recipes::lab_recipes(exists),
        controller_recipes::controller_recipes(exists),
        building_recipes::building_recipes(exists),
        set_recipes::set_recipes(exists),
        workbench::workbench_recipes(exists),
        refinery_recipes::refinery_recipes(exists),
        cell_recipes::cell_recipes(exists),
        station_recipes::station_recipes(exists),
        car_recipes::car_recipes(exists),
        alum_recipes::alum_recipes(exists),
        era_recipes::era_recipes(harvest),
        forging_recipes::forging_recipes(exists),
        suit_recipes::suit_recipes(exists),
        gear_parts::recipes(exists),
        catalytic_recipes::catalytic_recipes(exists),
        special_steel_recipes::special_steel_recipes(exists),
        superheavy_recipes::superheavy_recipes(exists),
        quantum_recipes::quantum_recipes(exists),
    ]
    .concat()
}
