//! 纯底座农耕、林木、骨粉与堆肥桶的右键分类与接线入口。
//!
//! 可选农耕包（`farm`）启用时优先由 `farm::plan::plan_use` 裁决，其余纯底座独有操作
//! （如堆肥桶、骨粉、海带、发光浆果垂藤、树干木耳）以及纯底座关闭 `farm` 时的全部
//! 锄地、种植、树苗与采摘均由本模块处理。

mod apply_use;
pub(in crate::authority) mod plan_use;
pub(in crate::authority) mod specs;

pub(in crate::authority) use plan_use::{begin, plan_use_any, settle};

use mw_mod_voxel_sim::{compost_chance_permille, parse_crop_stage};

/// 右键交互对应的纯底座农耕动作。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::authority) enum BaseUse {
    /// 锄地为 `base:farmland`。
    Till,
    /// 在耕地上种植作物 `crop`（消耗 `seed`）。
    PlantCrop {
        /// 作物短名，对应 `base:crop_<crop>_s1`。
        crop: &'static str,
        /// 种子物品键名。
        seed: &'static str,
    },
    /// 在邻水土/沙上种植甘蔗。
    PlantCane,
    /// 在土/沙上种植竹子。
    PlantBamboo,
    /// 在水下固体地面上种植海带。
    PlantKelp,
    /// 在土壤上栽种树苗。
    PlantSapling {
        /// 树苗方块名。
        block: &'static str,
        /// 树苗物品键名。
        item: &'static str,
    },
    /// 在实心顶面或已有垂藤下方悬挂发光浆果垂藤。
    HangGlowBerry,
    /// 在原木旁放置树干木耳。
    PlaceTrunkFungus,
    /// 采摘野生甜浆果丛。
    PickBerry,
    /// 采摘发光浆果垂藤。
    PickGlowBerry,
    /// 右键成熟作物原地收割并回退到 `s1`。
    HarvestCrop {
        /// 收获物物品键名。
        produce: &'static str,
        /// 种子物品键名。
        seed: &'static str,
        /// 作物短名。
        crop: &'static str,
    },
    /// 施用骨粉催熟。
    BoneMeal,
    /// 向堆肥桶投入有机物。
    CompostAdd {
        /// 投入的物品键名。
        item: String,
    },
    /// 从已就绪（8 级）的堆肥桶取出骨粉。
    CompostHarvest,
}

/// 底座锄头物品键名。
pub(in crate::authority) fn is_hoe(item: &str) -> bool {
    matches!(
        item,
        "wooden_hoe" | "stone_hoe" | "copper_hoe" | "bronze_hoe" | "iron_hoe"
    )
}

/// 可被锄成耕地的地表方块名。
pub(in crate::authority) fn is_tillable(block: &str) -> bool {
    matches!(
        block,
        "base:dirt" | "base:grass" | "base:mycelium" | "base:topsoil_loam"
    ) || block.starts_with("base:biome_surface_")
}

/// 适合栽种树苗的土壤方块名。
pub(in crate::authority) fn is_soil(block: &str) -> bool {
    matches!(
        block,
        "base:dirt" | "base:grass" | "base:moss_block" | "base:mycelium" | "base:topsoil_loam"
    ) || block.starts_with("base:biome_surface_")
}

fn crop_seed_info(item: &str) -> Option<(&'static str, &'static str)> {
    Some(match item {
        "seed_wheat" => ("wheat", "seed_wheat"),
        "seed_carrot" => ("carrot", "seed_carrot"),
        "seed_potato" => ("potato", "seed_potato"),
        "seed_beet" => ("beet", "seed_beet"),
        "seed_pumpkin" => ("pumpkin", "seed_pumpkin"),
        "seed_melon" => ("melon", "seed_melon"),
        _ => return None,
    })
}

fn crop_produce_info(crop: &str) -> Option<(&'static str, &'static str)> {
    Some(match crop {
        "wheat" => ("produce_wheat", "seed_wheat"),
        "carrot" => ("produce_carrot", "seed_carrot"),
        "potato" => ("produce_potato", "seed_potato"),
        "beet" => ("produce_beet", "seed_beet"),
        _ => return None,
    })
}

/// 识别纯底座农耕、骨粉与堆肥桶右键动作。
/// `farm_active` 为真时跳过已由 `farm` 包接管的耕地作物/树苗交互。
pub(in crate::authority) fn classify(
    block: &str,
    held: Option<&str>,
    composter_level: u8,
    farm_active: bool,
) -> Option<BaseUse> {
    if block == mw_mod_voxel_sim::COMPOSTER_BLOCK {
        if composter_level >= mw_mod_voxel_sim::COMPOSTER_READY {
            return Some(BaseUse::CompostHarvest);
        }
        if let Some(item) = held {
            if composter_level < mw_mod_voxel_sim::COMPOSTER_FULL
                && compost_chance_permille(item).is_some()
            {
                return Some(BaseUse::CompostAdd {
                    item: item.to_owned(),
                });
            }
        }
        return None;
    }

    if held == Some("bone_meal") {
        let managed = farm_active
            && (block.starts_with("base:sapling_")
                || parse_crop_stage(block).is_some_and(|(c, _)| !matches!(c, "cane" | "bamboo")));
        if !managed
            && (block.starts_with("base:sapling_")
                || parse_crop_stage(block).is_some()
                || matches!(
                    block,
                    "base:wild_berry_bush_picked"
                        | "base:glow_berry_vine"
                        | "base:trunk_fungus"
                        | "base:flora_kelp"
                        | "base:grass"
                        | "base:moss_block"
                        | "base:cactus"
                ))
        {
            return Some(BaseUse::BoneMeal);
        }
    }

    if block == "base:wild_berry_bush" {
        return Some(BaseUse::PickBerry);
    }
    if block == "base:glow_berry_vine_lit" {
        return Some(BaseUse::PickGlowBerry);
    }
    if let Some(item) = held {
        if item == "kelp" && block != "base:water" {
            return Some(BaseUse::PlantKelp);
        }
        if item == "glow_berry"
            && (block == "base:glow_berry_vine"
                || block == "base:glow_berry_vine_lit"
                || is_solid_ceiling_candidate(block))
        {
            return Some(BaseUse::HangGlowBerry);
        }
        if item == "trunk_fungus" && block.starts_with("base:log") {
            return Some(BaseUse::PlaceTrunkFungus);
        }
        if item == "seed_cane" && (is_soil(block) || matches!(block, "base:sand" | "base:red_sand"))
        {
            return Some(BaseUse::PlantCane);
        }
        if item == "seed_bamboo"
            && (is_soil(block) || matches!(block, "base:sand" | "base:red_sand"))
        {
            return Some(BaseUse::PlantBamboo);
        }
    }

    if farm_active {
        return None;
    }

    if let Some((crop, 4)) = parse_crop_stage(block) {
        if let Some((produce, seed)) = crop_produce_info(crop) {
            let owned = match crop {
                "wheat" => "wheat",
                "carrot" => "carrot",
                "potato" => "potato",
                "beet" => "beet",
                _ => return None,
            };
            return Some(BaseUse::HarvestCrop {
                produce,
                seed,
                crop: owned,
            });
        }
    }

    let item = held?;
    if is_hoe(item) && is_tillable(block) {
        return Some(BaseUse::Till);
    }
    if block == "base:farmland" {
        if let Some((crop, seed)) = crop_seed_info(item) {
            return Some(BaseUse::PlantCrop { crop, seed });
        }
    }
    if is_soil(block) {
        if let Some(suffix) = item.strip_prefix("sapling_") {
            let full = format!("base:sapling_{suffix}");
            if let Some(spec) = mw_mod_voxel_sim::sapling_spec(&full) {
                return Some(BaseUse::PlantSapling {
                    block: spec.0,
                    item: spec.0.strip_prefix("base:").unwrap_or(spec.0),
                });
            }
        }
    }
    None
}

fn is_solid_ceiling_candidate(block: &str) -> bool {
    !matches!(block, "base:air" | "base:water" | "base:lava")
        && !block.starts_with("base:crop_")
        && !block.starts_with("base:sapling_")
}
