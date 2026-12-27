//! 放在单独数据文件里的化工流体配方：和化工表 `shell_chem.json` 用同一批机器与流体清单。
//!
//! 配方接在化工表之后编号，已有配方编号不变。新开一块化工内容时写自己的数据文件，在 [`FILES`] 末尾加一行。

use serde::Deserialize;

use crate::content_shell::SHELL_CHEM_JSON;
use crate::data::{FluidRecipeDef, MachineDef, Tier1};

/// 追加配方的数据文件，顺序即编号顺序。
const FILES: &[&str] = &[
    include_str!("../data/air_chem.json"),
    include_str!("../data/polymer_chem.json"),
    include_str!("../data/motor_chem.json"),
];

#[derive(Deserialize)]
struct Extra {
    #[serde(default)]
    machines: Vec<MachineDef>,
    fluid_recipes: Vec<FluidRecipeDef>,
}

/// 只在追加文件里的配方。
pub(crate) fn extra_recipes() -> Result<Vec<FluidRecipeDef>, serde_json::Error> {
    let mut out = Vec::new();
    for text in FILES {
        out.extend(serde_json::from_str::<Extra>(text)?.fluid_recipes);
    }
    out.extend(crate::disposal::recipes()?);
    Ok(out)
}

/// 追加文件里自带的设备。
pub(crate) fn extra_machines() -> Result<Vec<MachineDef>, serde_json::Error> {
    let mut out = Vec::new();
    for text in FILES {
        out.extend(serde_json::from_str::<Extra>(text)?.machines);
    }
    Ok(out)
}

/// 化工表连同追加配方。
pub(crate) fn shell_chem_def() -> Result<Tier1, serde_json::Error> {
    let mut d: Tier1 = serde_json::from_str(SHELL_CHEM_JSON)?;
    d.machines.extend(extra_machines()?);
    d.fluid_recipes.extend(extra_recipes()?);
    Ok(d)
}
