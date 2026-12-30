//! 基础沙盒的内容。宿主显式选择本包后才装入随身制作、建造和日常用具。
#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod assay;
pub mod banner_placement;
pub mod bed;
pub mod blocks;
pub mod brewing;
pub mod brewing_recipes;
pub mod bucket;
pub mod building_palette;
mod building_palette_rules;
pub mod campfire;
pub mod campfire_cook;
pub mod camping;
pub mod cartography;
pub mod casting_bed;
pub mod cauldron;
pub mod cave_biomes;
mod cave_biomes_rules;
pub mod charge;
pub mod construction;
pub mod copper_golem;
pub mod crafter;
pub mod decor_book;
pub mod decor_display;
pub mod decor_props;
pub mod decor_storage;
pub mod deposit;
pub mod doors;
pub mod emitter;
pub mod enchant;
pub mod farming_blocks;
pub mod fishing;
mod glass;
pub mod glide;
pub mod hopper;
mod hull;
mod ice;
pub mod jukebox;
pub mod layout_card;
pub mod loom_banner;
mod loom_banner_patterns;
pub mod mainline_blocks;
pub mod mapping;
pub mod mapping_ores;
mod mapping_trees;
pub mod mobility;
pub mod mover;
pub mod omni;
pub mod opening;
pub mod rail;
pub mod signal_names;
pub mod stonecutter;
pub mod storage_blocks;
mod themes;
pub mod utility_blocks;
pub mod wand;

pub use themes::THEMES;

use mw_items::{Catalog, DataError, ItemRegistry, RecipeRegistry};

/// 追加基础沙盒的原有物品和配方。装完内置玩法包后再调 [`append_tool_tail`]。
pub fn append_items(catalog: &mut Catalog) -> Result<(), DataError> {
    for (name, data) in THEMES {
        if themes::tool_group(name).is_none() {
            catalog.append(data, data)?;
        }
    }
    Ok(())
}

/// 末尾补齐未由内置玩法包提供的剑、锄和木盾，已有整套工具及配方沿用原顺序。
pub fn append_tool_tail(catalog: &mut Catalog) -> Result<(), DataError> {
    for (name, data) in THEMES {
        let Some(keys) = themes::tool_group(name) else {
            continue;
        };
        if !keys.iter().all(|key| catalog.has_item(key)) {
            catalog.append(data, data)?;
        }
    }
    Ok(())
}

/// 地区包在装配分片前需要遗迹材料，纯底座则在工具之后追加，保留旧编号。
pub fn append_ruins(catalog: &mut Catalog) -> Result<(), DataError> {
    if !catalog.has_item("ruin_trace") {
        let data = include_str!("../data/themes/ruins.json");
        catalog.append(data, data)?;
    }
    Ok(())
}

/// 只装入基础沙盒，不读取其他玩法包的声明。
pub fn builtin() -> Result<(ItemRegistry, RecipeRegistry), DataError> {
    let mut catalog = Catalog::default();
    append_items(&mut catalog)?;
    append_tool_tail(&mut catalog)?;
    catalog.build()
}
