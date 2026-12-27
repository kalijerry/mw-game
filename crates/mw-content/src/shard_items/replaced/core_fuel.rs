//! 裂变堆芯的燃料棒（待平衡）：富集铀烧成的芯块装进钛包壳。池式堆仍烧天然铀杆。
//!
//! 烧完的乏燃料棒与池式堆的是同一种物品，泡凉后离心回收铀杆。
//! 没有芯块或钛板的精简内容保留原配方。

use mw_items::{Catalog, DataError};
use serde_json::json;

/// 分片按整机壳通用料生成的旧配方。
const SHELL: &str = "shardm_shell_fission_fuel_rod";

pub(super) fn fill_with_uranium(
    catalog: &mut Catalog,
    exists: &impl Fn(&str) -> bool,
) -> Result<(), DataError> {
    const NEEDED: [&str; 3] = ["uranium_pellet", "plate_titanium", "fission_fuel_rod"];
    if !NEEDED.iter().all(|k| exists(k)) {
        return Ok(());
    }
    // 沿用原编号：每个整机方块仍恰好有一条壳配方。
    catalog.drop_recipe(SHELL);
    let recipe = json!({"id": SHELL,
        "station": "assembler", "output": {"item": "fission_fuel_rod", "count": 1},
        "inputs": [{"item": "uranium_pellet", "count": 2}, {"item": "plate_titanium", "count": 1}],
        "time_ms": 6000, "energy": 120});
    catalog.append(r#"{"items":[]}"#, &json!({"recipes": [recipe]}).to_string())
}
