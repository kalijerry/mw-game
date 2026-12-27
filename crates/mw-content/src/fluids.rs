//! 流体登记：全部流体键名只写在 `data/fluids.json` 一处，各配方表按键名引用。
//!
//! 流体编号是清单里的位置加一，装载时得出。新流体写 `data/topics/` 的主题文件。

use crate::content::{err, ContentError};
use std::collections::BTreeSet;
use std::sync::OnceLock;

/// 流体清单。
const FLUIDS_JSON: &str = include_str!("../data/fluids.json");

/// 读出一份流体清单；重名或空键名报错。
fn parse(text: &str) -> Result<Vec<String>, ContentError> {
    let keys: Vec<String> =
        serde_json::from_str(text).map_err(|e| ContentError(format!("fluid list: {e}")))?;
    let mut seen = BTreeSet::new();
    for k in &keys {
        if k.is_empty() {
            return err("empty fluid key".to_owned());
        }
        if !seen.insert(k.as_str()) {
            return err(format!("duplicate fluid {k}"));
        }
    }
    Ok(keys)
}

/// 全部流体键名，按编号顺序。清单只解析一次。
pub(crate) fn keys() -> Result<&'static [String], ContentError> {
    static KEYS: OnceLock<Vec<String>> = OnceLock::new();
    if let Some(keys) = KEYS.get() {
        return Ok(keys);
    }
    let mut parsed = parse(FLUIDS_JSON)?;
    for key in &crate::topics::all().fluids {
        if parsed.contains(key) {
            return err(format!("duplicate fluid {key}"));
        }
        parsed.push(key.clone());
    }
    Ok(KEYS.get_or_init(|| parsed))
}

/// 键名在 `keys` 里的编号（从 1 起）；未登记报错。
pub(crate) fn id_in(keys: &[String], key: &str) -> Result<u32, ContentError> {
    keys.iter()
        .position(|k| k == key)
        .map(|i| i as u32 + 1)
        .ok_or_else(|| ContentError(format!("unknown fluid {key}")))
}

#[cfg(test)]
mod tests {
    use super::{id_in, keys, parse};
    use crate::data::Tier1;
    use crate::{CHEM1_JSON, POWER_SHARD_JSON, SHELL_JSON, TIER1_JSON};

    const TABLES: &[&str] = &[
        TIER1_JSON,
        CHEM1_JSON,
        SHELL_JSON,
        crate::content_shell::SHELL_CHEM_JSON,
        crate::content_shell::ACID_CHEM_JSON,
        crate::content_shell::COKE_CHEM_JSON,
        crate::content_shell::TIMBER_CHEM_JSON,
        crate::content_shell::OPTICS_CHEM_JSON,
        crate::content_shell::SERVER_CHEM_JSON,
        crate::content_shell::COLD_CHEM_JSON,
        crate::content_shell::EXTRACTION_CHEM_JSON,
        crate::content_shell::STEAM_WATER_JSON,
        crate::content_shell::RF_CHEM_JSON,
        crate::content_shell::SMART_JSON,
        crate::content_shell::PARK_JSON,
        POWER_SHARD_JSON,
    ];

    #[test]
    fn duplicate_and_empty_keys_are_errors() {
        let e = parse(r#"["water","steam","water"]"#).unwrap_err();
        assert_eq!(e.0, "duplicate fluid water");
        assert!(parse(r#"["water",""]"#).is_err());
    }

    #[test]
    fn an_unknown_key_is_an_error() {
        let e = id_in(keys().unwrap(), "no_such_fluid").unwrap_err();
        assert_eq!(e.0, "unknown fluid no_such_fluid");
    }

    #[test]
    fn every_table_refers_to_registered_fluids_only() {
        let keys = keys().unwrap();
        for &text in TABLES
            .iter()
            .chain([&crate::shard_items::seawater_recipes::json()])
        {
            let d: Tier1 = serde_json::from_str(text).unwrap();
            let recipes = d
                .fluid_recipes
                .iter()
                .flat_map(|r| r.inputs.iter().chain(&r.outputs))
                .map(|(k, _)| k.as_str());
            let burners = d.fluid_generators.iter().flat_map(|g| {
                let reagents = g.oxidizer.iter().chain(&g.product);
                let fuels = g.fuels.keys().map(String::as_str);
                fuels.chain(reagents.map(|r| r.fluid.as_str()))
            });
            for key in recipes.chain(burners) {
                assert!(id_in(keys, key).is_ok(), "未登记的流体 {key}");
            }
        }
    }

    #[test]
    fn no_table_keeps_its_own_fluid_list() {
        for &text in TABLES
            .iter()
            .chain([&crate::shard_items::seawater_recipes::json()])
        {
            let v: serde_json::Value = serde_json::from_str(text).unwrap();
            assert!(v.get("fluids").is_none(), "流体只写在 data/fluids.json");
        }
    }
}
