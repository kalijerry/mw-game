//! 放在单独数据文件里的化工流体配方：和化工表 `shell_chem.json` 用同一批机器与流体清单。
//!
//! 配方接在化工表之后编号，已有配方编号不变。新设备、工具和配方写 `data/topics/` 的主题文件，不用改这里。

use serde::Deserialize;

use crate::content_shell::SHELL_CHEM_JSON;
use crate::data::{BathDef, BathPartDef, FluidRecipeDef, MachineDef, Tier1, ToolDef};

/// 追加配方的数据文件，顺序即编号顺序。
const FILES: &[&str] = &[
    include_str!("../data/air_chem.json"),
    include_str!("../data/gate_chem.json"),
    include_str!("../data/polymer_chem.json"),
    include_str!("../data/residue_chem.json"),
    include_str!("../data/plastic_grade_chem.json"),
    include_str!("../data/rare_gas_chem.json"),
    include_str!("../data/roast_chem.json"),
    include_str!("../data/power_device_chem.json"),
    include_str!("../data/fluorine_chem.json"),
    include_str!("../data/motor_chem.json"),
    include_str!("../data/plating_chem.json"),
    include_str!("../data/hydromet_chem.json"),
    include_str!("../data/machining_chem.json"),
    include_str!("../data/era_device_chem.json"),
];

#[derive(Deserialize)]
struct Extra {
    #[serde(default)]
    machines: Vec<MachineDef>,
    fluid_recipes: Vec<FluidRecipeDef>,
    #[serde(default)]
    baths: Vec<BathDef>,
    #[serde(default)]
    bath_parts: Vec<BathPartDef>,
    #[serde(default)]
    tools: Vec<ToolDef>,
}

/// 只在追加文件里的配方。
pub(crate) fn extra_recipes() -> Result<Vec<FluidRecipeDef>, serde_json::Error> {
    let mut out = Vec::new();
    for text in FILES {
        out.extend(serde_json::from_str::<Extra>(text)?.fluid_recipes);
    }
    for recipe in &crate::topics::all().fluid_recipes {
        out.push(serde_json::from_value(recipe.clone())?);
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
    for machine in &crate::topics::all().machines {
        out.push(serde_json::from_value(machine.clone())?);
    }
    Ok(out)
}

/// 化工表连同追加配方。
pub(crate) fn shell_chem_def() -> Result<Tier1, serde_json::Error> {
    let mut d: Tier1 = serde_json::from_str(SHELL_CHEM_JSON)?;
    d.machines.extend(extra_machines()?);
    d.fluid_recipes.extend(extra_recipes()?);
    for text in FILES {
        let extra: Extra = serde_json::from_str(text)?;
        d.baths.extend(extra.baths);
        d.bath_parts.extend(extra.bath_parts);
        d.tools.extend(extra.tools);
    }
    for tool in &crate::topics::all().tools {
        d.tools.push(serde_json::from_value(tool.clone())?);
    }
    Ok(d)
}
