//! 野外采样建档与模拟舱培植的物品和配方（数量暂定），数据在 `data/sample_items.json`。
//! 哪种生物出哪份档案由 `mw-mod-husbandry` 决定，采样本身在服务端结算。

use serde::Deserialize;
use serde_json::{json, Value};

use super::super::balance::{energy_for, station_balance, PROVISIONAL_PREFIX};

/// 生物模拟舱工位名。
const POD_STATION: &str = "sim_pod_t4";
/// 培植一批要的培养基。
const MEDIUM: &str = "culture_medium";

/// `(产出, 件数, 原料)`，都在工作台上无序合成。
type Row = (&'static str, u32, &'static [(&'static str, usize)]);

const BENCH: [Row; 4] = [
    (
        "tool_sampling_needle",
        4,
        &[("iron_ingot", 1), ("glass", 1)],
    ),
    (
        "tool_hive_locator",
        1,
        &[("iron_ingot", 2), ("glass", 1), ("beeswax", 2)],
    ),
    (
        "sim_pod_t4",
        1,
        &[
            ("iron_ingot", 4),
            ("glass", 2),
            ("control_board_t1", 1),
            ("culture_medium", 1),
        ],
    ),
    ("bone_meal", 3, &[("bone_shard", 2)]),
];

#[derive(Deserialize)]
struct Data {
    items: Vec<Value>,
    /// `(档案, 培植出什么, 几件)`。
    pod: Vec<(String, String, u32)>,
}

fn data() -> Data {
    serde_json::from_str(include_str!("../../../data/sample_items.json"))
        .expect("内置采样表应能解析")
}

pub(in crate::shard_items) fn item_rows() -> Vec<Value> {
    data().items
}

fn pod_id(archive: &str) -> String {
    format!("{PROVISIONAL_PREFIX}pod_{archive}")
}

fn pod_rows(exists: &impl Fn(&str) -> bool) -> impl Iterator<Item = (String, String, u32)> + '_ {
    data()
        .pod
        .into_iter()
        .filter(|(archive, out, _)| exists(archive) && exists(out) && exists(MEDIUM))
}

/// 模拟舱和手边的几条配方。原料或产出未登记的整条跳过。
pub(super) fn sample_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let bench = BENCH
        .iter()
        .filter(|(out, _, inputs)| exists(out) && inputs.iter().all(|(k, _)| exists(k)))
        .map(|(out, n, inputs)| {
            let list: Vec<&str> = inputs
                .iter()
                .flat_map(|(k, n)| std::iter::repeat_n(*k, *n))
                .collect();
            json!({"id": format!("{PROVISIONAL_PREFIX}sample_{out}"), "station": "workbench",
                "shapeless": list, "output": {"item": out, "count": n}})
        });
    let mut rows: Vec<Value> = bench.collect();
    let Some(b) = station_balance(POD_STATION) else {
        return rows;
    };
    rows.extend(pod_rows(exists).map(|(archive, out, n)| {
        json!({"id": pod_id(&archive), "station": POD_STATION,
            "output": {"item": out, "count": n},
            "inputs": [{"item": archive, "count": 1}, {"item": MEDIUM, "count": 1}],
            "time_ms": b.default_ms, "energy": energy_for(b, b.default_ms)})
    }));
    rows
}

/// 档案不消耗：每批连同产物原样吐回。
pub fn sample_byproducts(exists: &impl Fn(&str) -> bool) -> Vec<(String, String, u32)> {
    pod_rows(exists)
        .map(|(archive, _, _)| (pod_id(&archive), archive, 1))
        .collect()
}
