//! 扩充蜂种的蜂巢和后加的培养菌种：物品和离心去处（数量暂定），数据在 `data/bee_items.json`。
//! 品系与突变在 `mw-husbandry` 的蜂数据里，两张表由 `mw-mod-husbandry` 的测试对照。

use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
struct Data {
    /// 新蜂巢和菌种的物品行。
    items: Vec<Value>,
    /// `(蜂巢, 离心出什么, 几件)`，含早先就登记、当时还没有去处的那几种。
    spins: Vec<(String, String, u32)>,
}

fn data() -> Data {
    serde_json::from_str(include_str!("../../data/bee_items.json")).expect("内置蜂巢表应能解析")
}

pub(super) fn comb_item_rows() -> Vec<Value> {
    data().items
}

pub(super) fn spins() -> Vec<(String, String, u32)> {
    data().spins
}
