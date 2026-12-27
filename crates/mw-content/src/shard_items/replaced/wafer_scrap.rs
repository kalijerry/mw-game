//! 碎晶回收（待平衡）：分级少出的裸片返还成硅碎晶，粉碎提纯后重新拉晶。
//!
//! 十六份碎晶还一份多晶硅，按晶圆折算不多于投入，回收不会凭空增料。

use mw_items::{Catalog, DataError};
use serde_json::json;

pub(super) fn crush_fines(
    catalog: &mut Catalog,
    exists: &impl Fn(&str) -> bool,
) -> Result<(), DataError> {
    if !["fines_silicon", "polysilicon"].iter().all(|k| exists(k)) {
        return Ok(());
    }
    let recipe = json!({"id": "shardm_wafer_scrap",
        "station": "crusher", "output": {"item": "polysilicon", "count": 1},
        "inputs": [{"item": "fines_silicon", "count": 16}],
        "time_ms": 8000, "energy": 160});
    catalog.append(r#"{"items":[]}"#, &json!({"recipes": [recipe]}).to_string())
}
