//! 矿井工程的物品和物品配方（数量全部暂定，待平衡）。
//!
//! 采石机怎么用这两样料见 `mw-mod-logistics` 的传送带下挖（`site/conveyor/dig.rs`）。
//! 充填料用现成的回填料，尾矿和钢渣渣粒拌一拌是它的另一条做法，爆破药包用木炭、硫和沙。

use serde_json::{json, Value};

/// 本专题新增的物品（充填料用现成的 `backfill`，这里只多给它一条做法）：键、中文名、颜色。
const ITEMS: &[(&str, &str, u32)] = &[("mining_charge", "爆破药包", 0xa8_40_38)];

/// `(编号后缀, 产出与件数, 配料)`，都在装配机上做。
type Row = (
    &'static str,
    (&'static str, u32),
    &'static [(&'static str, u32)],
);

const RECIPES: &[Row] = &[
    (
        "mine_backfill",
        ("backfill", 8),
        &[("tailings", 6), ("granulated_slag", 2)],
    ),
    (
        "mine_charge",
        ("mining_charge", 8),
        &[("charcoal", 2), ("powder_sulfur", 1), ("sand", 1)],
    ),
];

const TIME_MS: u64 = 4000;

/// 物品行，接在分片物品之后。
pub(super) fn item_rows() -> Vec<Value> {
    ITEMS
        .iter()
        .map(|&(key, name, color)| {
            json!({"key": key, "name": name, "category": "material",
                   "max_stack": super::DEFAULT_STACK, "color": color})
        })
        .collect()
}

/// 接上本专题的配方；缺任何一种料或成品的那条不给。
pub(super) fn apply(recipes: &mut Vec<Value>, exists: &impl Fn(&str) -> bool) {
    let usable = RECIPES
        .iter()
        .filter(|(_, out, inputs)| exists(out.0) && inputs.iter().all(|i| exists(i.0)));
    recipes.extend(usable.map(|&(id, out, inputs)| {
        let inputs: Vec<Value> = inputs
            .iter()
            .map(|(k, n)| json!({"item": k, "count": n}))
            .collect();
        json!({"id": format!("{}{id}", super::balance::PROVISIONAL_PREFIX),
            "station": "assembler", "output": {"item": out.0, "count": out.1},
            "inputs": inputs, "time_ms": TIME_MS, "energy": super::energy_for_time(TIME_MS)})
    }));
}
