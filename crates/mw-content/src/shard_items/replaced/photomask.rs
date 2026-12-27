//! 掩模基板（待平衡）：玻璃镀铬，送进晶圆厂的直写机写图形。
//!
//! 缺玻璃或铬粉的精简内容不接这条配方。

use mw_items::{Catalog, DataError};
use serde_json::json;

pub(super) fn coat_blanks(
    catalog: &mut Catalog,
    exists: &impl Fn(&str) -> bool,
) -> Result<(), DataError> {
    const NEEDED: [&str; 3] = ["glass", "powder_chromium", "mask_blank"];
    if !NEEDED.iter().all(|k| exists(k)) {
        return Ok(());
    }
    let recipe = json!({"id": "shardm_mask_blank",
        "station": "assembler", "output": {"item": "mask_blank", "count": 1},
        "inputs": [{"item": "glass", "count": 2}, {"item": "powder_chromium", "count": 1}],
        "time_ms": 6000, "energy": 120});
    catalog.append(r#"{"items":[]}"#, &json!({"recipes": [recipe]}).to_string())
}
