//! 四档电缆要橡胶绝缘：撤下只用电缆和继电器的装配配方，换上带橡胶板的。
//!
//! 橡胶板起步用树脂慢做，量大时用石脑油硫化（单机混合机或整座炼化厂）。缺橡胶板的精简内容
//! 仍用机器包自带的配方。

use mw_items::{Catalog, DataError};
use serde_json::json;

use super::super::balance::PROVISIONAL_PREFIX;

pub(super) fn wait_for_rubber(
    catalog: &mut Catalog,
    exists: &impl Fn(&str) -> bool,
) -> Result<(), DataError> {
    let parts = ["cable_t3", "cable_t4", "circuit", "plate_rubber"];
    if !parts.iter().all(|k| exists(k)) {
        return Ok(());
    }
    catalog.drop_recipe("asm_cable_t4");
    let recipe = json!({"id": format!("{PROVISIONAL_PREFIX}cable_t4"), "station": "assembler",
        "output": {"item": "cable_t4", "count": 1},
        "inputs": [{"item": "cable_t3", "count": 2}, {"item": "circuit", "count": 4},
                   {"item": "plate_rubber", "count": 1}],
        "time_ms": 4000, "energy": 160});
    catalog.append(
        r#"{"items":[]}"#,
        &json!({ "recipes": [recipe] }).to_string(),
    )
}
