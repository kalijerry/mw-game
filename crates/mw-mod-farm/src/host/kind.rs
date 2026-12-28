//! 手持物与目标方块决定的农耕与植物交互。

use super::can::WATERING_CAN;
use super::crops::{crop_of_seed, FieldCrop};
use super::data::{crop_stage_of, COMPOST, CROP_STICK, FARMLAND_BLOCK};
use super::data::{BRONZE_HOE, COPPER_HOE, IRON_HOE, STONE_HOE, WOODEN_HOE};
use super::gather::{dig_kind, gather_kind, TRANSPLANT_SPADE};
use super::probe::SOIL_PROBE;
use super::sapling::{is_sapling_block, sapling_for_item};
use super::scoop::{HIVE_SCOOP, WILD_HIVE_PREFIX};
use super::wild_plant::WildPlantKind;

/// 手持物与目标方块决定的交互种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UseKind {
    /// 锄头点泥土或草地：开垦成耕地。
    Till,
    /// 露天作物的种子点耕地：种下，上方须为空气。
    Plant(&'static FieldCrop),
    /// 洒水壶点耕地或作物：浇周围一片。
    Water,
    /// 取巢勺点野生蜂巢：舀出蜂，巢保留。
    Scoop,
    /// 土壤探针点耕地或作物：读这块地。
    Probe,
    /// 作物架点耕地：在上方立一根空架，等相邻成熟作物杂交。
    PlaceStick,
    /// 点结着东西的野生植物：采下来。
    Gather(WildPlantKind),
    /// 移栽铲点野生植物：挖走得种子。
    Dig(WildPlantKind),
    /// 点作物方块：收获。
    Harvest,
    /// 树苗点泥土或草地：种在上方。
    PlantSapling(&'static str),
    /// 自然植物（仙人掌、藤蔓、芦苇）种植。
    PlantWild(WildPlantKind),
    /// 堆肥点耕地或作物：给这块地补养分或催熟。
    Feed,
    /// 堆肥点树苗：催熟。
    FeedSapling,
    /// 堆肥点自然植物：催熟。
    FeedWild,
}

impl UseKind {
    /// 种下去的东西放在被点格上方（`1`）还是下方（`-1`）的那一格；不是种植返回 `None`。
    /// 那一格不空时不算农活，按普通放置处理。
    pub fn plant_dy(self) -> Option<i32> {
        match self {
            Self::Plant(_) | Self::PlaceStick | Self::PlantSapling(_) => Some(1),
            Self::PlantWild(WildPlantKind::Vine) => Some(-1),
            Self::PlantWild(_) => Some(1),
            _ => None,
        }
    }
}

/// 这个手持物能不能开垦。
pub fn is_hoe(held: &str) -> bool {
    [WOODEN_HOE, STONE_HOE, COPPER_HOE, BRONZE_HOE, IRON_HOE].contains(&held)
        // 灌质钢锄由魔法内容登记。
        || matches!(held, "infused_hoe_t2" | "infused_hoe_t3" | "multi_tool_t3")
}

/// 按目标方块名与手持物键名分类交互，不查农田状态。
pub fn use_kind(block: &str, held: Option<&str>) -> Option<UseKind> {
    if let Some(kind) = dig_kind(block).filter(|_| held == Some(TRANSPLANT_SPADE)) {
        return Some(UseKind::Dig(kind));
    }
    if let Some(kind) = gather_kind(block, held) {
        return Some(UseKind::Gather(kind));
    }
    if held == Some(HIVE_SCOOP) && block.starts_with(WILD_HIVE_PREFIX) {
        return Some(UseKind::Scoop);
    }
    let soil = is_sapling_soil(block);
    if let Some(sapling) = held.and_then(sapling_for_item).filter(|_| soil) {
        return Some(UseKind::PlantSapling(sapling));
    }
    let field = block == FARMLAND_BLOCK || crop_stage_of(block).is_some();
    if held == Some(COMPOST) {
        if field {
            return Some(UseKind::Feed);
        }
        if is_sapling_block(block) {
            return Some(UseKind::FeedSapling);
        }
        if WildPlantKind::from_block(block).is_some() {
            return Some(UseKind::FeedWild);
        }
    }
    if field && held == Some(SOIL_PROBE) {
        return Some(UseKind::Probe);
    }
    if field && held == Some(WATERING_CAN) {
        return Some(UseKind::Water);
    }
    if let Some(kind) = held.and_then(WildPlantKind::from_item) {
        if kind.is_base_ok(block) {
            return Some(UseKind::PlantWild(kind));
        }
    }
    if matches!(block, "base:dirt" | "base:grass") && held.is_some_and(is_hoe) {
        Some(UseKind::Till)
    } else if held == Some(CROP_STICK) && block == FARMLAND_BLOCK {
        Some(UseKind::PlaceStick)
    } else if let Some(crop) = held
        .and_then(crop_of_seed)
        .filter(|_| block == FARMLAND_BLOCK)
    {
        Some(UseKind::Plant(crop))
    } else if crop_stage_of(block).is_some() {
        Some(UseKind::Harvest)
    } else {
        None
    }
}

#[cfg(test)]
mod hoe_tests {
    use super::*;

    #[test]
    fn every_material_hoe_has_a_recipe_and_tills_soil() {
        for material in ["wooden", "stone", "copper", "iron"] {
            let key = format!("{material}_hoe");
            let recipe = format!(r#""item": "{key}""#);
            assert!(super::super::FARM_RECIPES_JSON.contains(&recipe), "{key}");
            assert_eq!(use_kind("base:dirt", Some(&key)), Some(UseKind::Till));
        }
    }
}

/// 树苗能在上面长成树的土。
pub fn is_sapling_soil(block: &str) -> bool {
    matches!(block, "base:dirt" | "base:grass" | "base:topsoil_loam")
}
