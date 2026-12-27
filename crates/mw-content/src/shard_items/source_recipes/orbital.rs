//! 轨道采回来的矿块怎么处理（数量全部暂定）：先压碎成矿团材料，四类各有去处。
//!
//! 金属质出铂粉、做推进合金；硅质直接长成硅晶锭；碳质压成碳粉；冰质在火箭厂的灌装架上
//! 做轨道站燃料。推进合金另有一条不靠矿团的做法，第一艘往返梭和重型钻头不会卡住。

use serde_json::{json, Value};

use super::super::balance::{energy_for, station_balance, PROVISIONAL_PREFIX};

/// `(编号后缀, 工位, 投料, 产物与件数, 工时毫秒)`。
type Row = (
    &'static str,
    &'static str,
    &'static [(&'static str, u32)],
    (&'static str, u32),
    u64,
);

const RECIPES: &[Row] = &[
    (
        "clump_a",
        "crusher",
        &[("ore_chunk_clump_a", 4)],
        ("mat_clump_a", 1),
        2000,
    ),
    (
        "clump_b",
        "crusher",
        &[("ore_chunk_clump_b", 4)],
        ("mat_clump_b", 1),
        2000,
    ),
    (
        "clump_c",
        "crusher",
        &[("ore_chunk_clump_c", 4)],
        ("mat_clump_c", 1),
        2000,
    ),
    (
        "clump_d",
        "crusher",
        &[("ore_chunk_clump_d", 4)],
        ("mat_clump_d", 1),
        2000,
    ),
    (
        "clump_platinum",
        "centrifuge_t2",
        &[("mat_clump_a", 4)],
        ("powder_platinum", 2),
        8000,
    ),
    (
        "clump_silicon",
        "furnace_t2",
        &[("mat_clump_b", 1)],
        ("boule_silicon", 2),
        6000,
    ),
    (
        "clump_carbon",
        "crusher",
        &[("mat_clump_c", 1)],
        ("powder_carbon", 8),
        2000,
    ),
    (
        "thruster_alloy",
        "alloyer_t1",
        &[("ingot_titanium", 3), ("ingot_chromium", 1)],
        ("mat_thruster_alloy", 4),
        8000,
    ),
    (
        "thruster_alloy_clump",
        "alloyer_t1",
        &[("mat_clump_a", 2), ("ingot_titanium", 2)],
        ("mat_thruster_alloy", 4),
        8000,
    ),
];

/// 可接入的矿团加工配方。`exists` 判断物品键是否已登记，缺料或缺工位的配方跳过。
pub(super) fn recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    RECIPES
        .iter()
        .filter(|(_, _, inputs, out, _)| exists(out.0) && inputs.iter().all(|i| exists(i.0)))
        .filter_map(|&(id, station, inputs, out, time_ms)| {
            let energy = energy_for(station_balance(station)?, time_ms);
            Some(json!({
                "id": format!("{PROVISIONAL_PREFIX}orbital_{id}"),
                "station": station,
                "output": {"item": out.0, "count": out.1},
                "inputs": inputs.iter().map(|&(k, n)| json!({"item": k, "count": n})).collect::<Vec<_>>(),
                "time_ms": time_ms,
                "energy": energy
            }))
        })
        .collect()
}
