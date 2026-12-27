//! 机器包的内容声明：机器方块与物品，以及全部旧方块之后的分片物品与电力机器壳。

use crate::registry::{BlockStage, PackContent};
use mw_items::{Catalog, DataError, ItemRegistry};
use mw_world::Registry;

/// 机器包。
pub(crate) struct Machine;

impl PackContent for Machine {
    fn register_blocks_at(&self, stage: BlockStage, registry: &mut Registry) -> Result<(), String> {
        match stage {
            BlockStage::Foundation => mw_machine::register_machine_blocks(registry).map(drop),
            BlockStage::Tail => {
                mw_content::shard_blocks::register_shell_blocks(registry)?;
                mw_content::shard_blocks::register_glow_twins(registry).map(drop)
            }
            _ => Ok(()),
        }
    }

    fn append_items(&self, catalog: &mut Catalog) -> Result<(), DataError> {
        mw_content::append_region_items(catalog)?;
        mw_machine::append_items(catalog)
    }

    fn append_late_items(
        &self,
        catalog: &mut Catalog,
        known: &ItemRegistry,
    ) -> Result<(), DataError> {
        mw_content::shard_items::append_shard_items(
            catalog,
            known,
            mw_content::shard_items::INDUSTRY_GROUPS,
        )
        .map(drop)
    }
}

/// 有立体造型的机器方块和整机的占位方块（服务端据此有挖掘与放置规则）。
pub fn register_machine_bodies(registry: &mut Registry) -> Result<(), String> {
    mw_machine::machine_bodies::register_hulls(registry)
}

/// 无电手摇砂轮的方块名。
pub const GRINDSTONE: &str = "base:grindstone";

/// 手摇一件矿石或锭得到的全部产物（物品裸名、件数）。未登记材料不能磨。
pub fn grindstone_products(held: &str) -> Option<Vec<(String, u32)>> {
    use mw_machine::industry_materials_1::Form;
    use mw_machine::industry_materials_2::POWDER_MATERIALS;
    use mw_machine::industry_materials_3::FINES_MATERIALS;
    use mw_machine::industry_materials_4::INGOT_MATERIALS;
    use mw_machine::industry_misc_later::grind::{click, Piece};

    // 暂定手摇每块原矿回收 5 个四分之一份，介于直熔的 4 和洗选的 6 之间。
    const HAND_ORE_QUARTERS: u32 = 5;
    let key = held.strip_prefix("base:").unwrap_or(held);
    let (material, input) = if let Some(m) = key
        .strip_prefix("ingot_")
        .or_else(|| key.strip_suffix("_ingot"))
    {
        if !INGOT_MATERIALS.contains(&m) {
            return None;
        }
        (m, Piece::Form(Form::Ingot))
    } else {
        let m = key
            .strip_prefix("ore_chunk_")
            .or_else(|| key.strip_prefix("ore_"))
            .or_else(|| key.strip_suffix("_ore"))?;
        (m, Piece::Ore(HAND_ORE_QUARTERS))
    };
    let ground = click(input)?;
    if !POWDER_MATERIALS.contains(&material)
        || (ground.fines > 0 && !FINES_MATERIALS.contains(&material))
    {
        return None;
    }
    let mut out = Vec::new();
    if ground.powder > 0 {
        // 铁、铜沿用首件冶炼配方里的旧键。
        let powder = match material {
            "iron" | "copper" => format!("{material}_dust"),
            _ => format!("powder_{material}"),
        };
        out.push((powder, ground.powder));
    }
    if ground.fines > 0 {
        out.push((format!("fines_{material}"), ground.fines));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_ore_and_ingots_with_a_known_form_can_be_ground() {
        for item in ["base:iron_ore", "ore_chunk_iron"] {
            assert_eq!(
                grindstone_products(item),
                Some(vec![("iron_dust".into(), 1), ("fines_iron".into(), 1)])
            );
        }
        assert_eq!(
            grindstone_products("ore_gold"),
            Some(vec![("powder_gold".into(), 1), ("fines_gold".into(), 1)])
        );
        assert_eq!(
            grindstone_products("copper_ingot"),
            Some(vec![("copper_dust".into(), 1)])
        );
        for item in [
            "plate_tin",
            "copper_plate",
            "wire_iron",
            "iron_dust",
            "ore_bauxite",
            "ore_cluster_iron",
            "hot_copper_ingot",
        ] {
            assert!(grindstone_products(item).is_none(), "{item}");
        }
    }
}
