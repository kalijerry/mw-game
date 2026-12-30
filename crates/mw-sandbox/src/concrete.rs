//! 纯底座混凝土粉末与同色混凝土的登记。

use crate::building_palette::DyeColor;
use crate::construction::solid;
use mw_items::{Catalog, DataError};
use mw_world::{BlockRegistry, HarvestReq, Registry, ToolKind};

pub(crate) const THEME: (&str, &str) =
    ("concrete", include_str!("../data/themes/concrete.json"));

/// 在已有方块之后幂等追加十六色混凝土粉末与混凝土。
pub fn register_blocks(reg: &mut Registry) -> Result<(), String> {
    for color in DyeColor::ALL {
        let powder = color.concrete_powder_block();
        if reg.lookup(&powder).is_none() {
            let mut def = solid(reg, &powder, None)?;
            def.falling = true;
            reg.register(def)?;
        }

        let concrete = color.concrete_block();
        if reg.lookup(&concrete).is_none() {
            let mut def = solid(reg, &concrete, None)?;
            def.harvest = Some(HarvestReq {
                kind: ToolKind::Pickaxe,
                min_tier: 0,
            });
            reg.register(def)?;
        }
    }
    Ok(())
}

/// 在其余底座物品之后追加混凝土物品与粉末配方。
pub fn append_items(catalog: &mut Catalog) -> Result<(), DataError> {
    let (_, data) = THEME;
    catalog.append_missing(data, data)
}
