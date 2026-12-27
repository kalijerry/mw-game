//! 库网自动下单的部件（待平衡）：装了工业内容时各多要一枚成品芯片，排在存取终端之后。
//!
//! 下单要有编样板的终端写卡、装配机或供料口放卡，所以只改这三样；存取与合成终端照旧。
//! 只装库网、没有封装厂的芯片时，仍用库网自带的配方。

use mw_items::{Catalog, DataError};
use serde_json::json;

/// 封装厂的成品芯片。
const CHIP: &str = "ic_g2";
/// 产物与库网自带配方里的料；撤下的旧配方编号与产物同名，新配方沿用。
const PARTS: [(&str, &[&str]); 3] = [
    (
        "vault_term_card",
        &["vault_term", "vault_rcard_blank", "vault_proc_orch"],
    ),
    (
        "vault_assembler",
        &[
            "assembler",
            "vault_proc_count",
            "vault_core_form",
            "vault_silicon",
        ],
    ),
    (
        "vault_port_feed",
        &["vault_core_form", "vault_proc_count", "vault_line_light"],
    ),
];

pub(super) fn wait_for_chips(
    catalog: &mut Catalog,
    exists: &impl Fn(&str) -> bool,
) -> Result<(), DataError> {
    for (item, base) in PARTS {
        if ![CHIP, item].iter().chain(base).all(|k| exists(k)) {
            continue;
        }
        if !catalog.drop_recipe(item) {
            continue;
        }
        let mut parts = base.to_vec();
        parts.push(CHIP);
        let recipe = json!({"id": item, "station": "workbench", "shapeless": parts,
            "output": {"item": item, "count": 1}});
        catalog.append(
            r#"{"items":[]}"#,
            &json!({ "recipes": [recipe] }).to_string(),
        )?;
    }
    Ok(())
}
