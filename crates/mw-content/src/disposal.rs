//! 火炬和废料处理炉的工序：没人接走的副产物在这里烧掉或处理掉，什么都拿不回来。
//!
//! 名单在 `data/disposal.json`：气体和油类进 `flare`，废酸废水进 `dump_fluids`，固体进 `dump_items`。
//! 新做出一种副产物的内容线在 `data/topics/` 自己的主题文件里登记。两台设备本身在 [`crate::disposal_items`]。

use serde::Deserialize;
use serde_json::json;

use crate::data::FluidRecipeDef;

const LIST: &str = include_str!("../data/disposal.json");

/// 烧气体和液体副产物的工位。
const FLARE: &str = "flare_t3";
/// 处理固体废料、废酸和废水的工位。
const DISPOSER: &str = "waste_disposer_t3";

/// 一批处理的流体毫升数、物品件数和工时（毫秒）。不耗电。
const BATCH_ML: u32 = 1000;
const BATCH_ITEMS: u32 = 4;
const TIME_MS: u32 = 4000;

#[derive(Deserialize)]
struct List {
    flare: Vec<String>,
    dump_fluids: Vec<String>,
    dump_items: Vec<String>,
}

/// 按名单逐条生成只进不出的工序。
pub(crate) fn recipes() -> Result<Vec<FluidRecipeDef>, serde_json::Error> {
    let mut list: List = serde_json::from_str(LIST)?;
    let topics = crate::topics::all();
    for (main, added) in [
        (&mut list.flare, &topics.flare),
        (&mut list.dump_fluids, &topics.dump_fluids),
        (&mut list.dump_items, &topics.dump_items),
    ] {
        main.extend(added.iter().cloned());
    }
    let mut seen = std::collections::BTreeSet::new();
    let keys = list.flare.iter().chain(&list.dump_fluids);
    for key in keys.chain(&list.dump_items) {
        assert!(seen.insert(key), "废料处理名单里 {key} 重复");
    }
    let fluid = |station: &str, key: &str| {
        json!({"key": format!("{station}_{key}"), "station": station,
            "inputs": [[key, BATCH_ML]], "outputs": [], "time_ms": TIME_MS, "energy": 0})
    };
    let item = |key: &String| {
        json!({"key": format!("{DISPOSER}_{key}"), "station": DISPOSER,
            "inputs": [], "outputs": [], "items": [[key, BATCH_ITEMS]],
            "time_ms": TIME_MS, "energy": 0})
    };
    let flare = list.flare.iter().map(|k| fluid(FLARE, k));
    let liquids = list.dump_fluids.iter().map(|k| fluid(DISPOSER, k));
    flare
        .chain(liquids)
        .chain(list.dump_items.iter().map(item))
        .map(serde_json::from_value)
        .collect()
}
