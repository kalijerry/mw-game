//! 阳极、橡胶配炼和真空管的分步工序；真空管的一步装配随之撤下。
//!
//! 缺中间物品的精简内容保持原样，仍用机器包自带的配方。

use mw_items::{Catalog, DataError};
use serde_json::json;

use super::super::balance::{energy_for, station_balance, PROVISIONAL_PREFIX};

/// 配方：名字、工位、产物与件数、用料。
pub(super) type Row = (
    &'static str,
    &'static str,
    (&'static str, u32),
    &'static [(&'static str, u32)],
);

const ROWS: &[Row] = &[
    (
        "anode_block",
        "assembler",
        ("anode_block", 2),
        &[("coke", 3), ("powder_coal", 1)],
    ),
    (
        "anode_butt_coke",
        "crusher",
        ("coke", 1),
        &[("anode_butt", 4)],
    ),
    (
        "carbon_black",
        "furnace_t2",
        ("carbon_black", 1),
        &[("powder_coal", 2)],
    ),
    (
        "compound_rubber",
        "assembler",
        ("plate_rubber", 4),
        &[("raw_rubber", 3), ("carbon_black", 1), ("powder_sulfur", 1)],
    ),
    (
        "rubber_gasket",
        "press",
        ("rubber_gasket", 4),
        &[("plate_rubber", 1)],
    ),
    ("tube_bulb", "former_t1", ("tube_bulb", 2), &[("glass", 1)]),
    (
        "tube_filament",
        "wire_drawer_t1",
        ("tube_filament", 4),
        &[("wire_nickel", 1)],
    ),
    (
        "tube_unaged",
        "assembler",
        ("tube_unaged", 4),
        &[
            ("tube_bulb", 4),
            ("tube_filament", 4),
            ("copper_plate", 2),
            ("rubber_gasket", 1),
        ],
    ),
    // 通电老化筛掉一支不合格的。
    (
        "age_tubes",
        "furnace_t2",
        ("vacuum_tube", 7),
        &[("tube_unaged", 8)],
    ),
];

const TIME_MS: u64 = 4_000;
const ASSEMBLY_ENERGY: u64 = 160;

pub(super) fn split_steps(
    catalog: &mut Catalog,
    exists: &impl Fn(&str) -> bool,
) -> Result<(), DataError> {
    let ready = ROWS
        .iter()
        .all(|(_, _, (out, _), inputs)| exists(out) && inputs.iter().all(|(item, _)| exists(item)));
    if !ready || !exists("vacuum_tube") {
        return Ok(());
    }
    catalog.drop_recipe("asm_vacuum_tube");
    append_rows(catalog, ROWS)
}

/// 把单产出的工序行接进目录。
pub(super) fn append_rows(catalog: &mut Catalog, rows: &[Row]) -> Result<(), DataError> {
    let mut recipes = Vec::with_capacity(rows.len());
    for &(id, station, (out, count), inputs) in rows {
        let inputs: Vec<_> = inputs
            .iter()
            .map(|&(item, count)| json!({"item": item, "count": count}))
            .collect();
        // 装配机没有站点平衡表，用电按固定值。
        let energy = station_balance(station).map_or(ASSEMBLY_ENERGY, |b| energy_for(b, TIME_MS));
        recipes.push(
            json!({"id": format!("{PROVISIONAL_PREFIX}{id}"), "station": station,
            "output": {"item": out, "count": count}, "inputs": inputs,
            "time_ms": TIME_MS, "energy": energy}),
        );
    }
    catalog.append(
        r#"{"items":[]}"#,
        &json!({ "recipes": recipes }).to_string(),
    )
}

/// 老化筛掉的那一支拆回一个玻壳：`(配方编号, 物品键, 数量)`。
pub fn electric_byproducts(exists: &impl Fn(&str) -> bool) -> Vec<(String, String, u32)> {
    let recipe = format!("{PROVISIONAL_PREFIX}age_tubes");
    let found = exists("tube_bulb").then(|| (recipe, "tube_bulb".to_string(), 1));
    let turned = super::machining::byproducts(exists);
    let turned = turned
        .into_iter()
        .chain(super::driveworks::byproducts(exists));
    found.into_iter().chain(turned).collect()
}
