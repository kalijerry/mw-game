//! 农耕玩法包的宿主无关部分：常量与作物表、气候与灌溉采样、光照采样、存档编码和交互规则。
//! 单机（`mw-play`）与实时服务端（`mw-network`）都经此驱动 [`crate::FarmSystem`]，
//! 两边只负责把结果写回各自的世界：方块、掉落与背包。

mod basket;
mod basket_ops;
mod book;
mod can;
mod card;
mod crops;
mod data;
mod gather;
mod kind;
mod light;
mod night;
mod probe;
mod rules;
mod rules_actions;
mod rules_plants;
mod sapling;
mod save;
mod save_extras;
mod scoop;
#[cfg(test)]
mod sim_tests;
mod site;
mod sticks;
#[cfg(test)]
mod tests;
mod water;
mod wild_growth;
mod wild_plant;

pub use basket::{
    basket_allows, decode_basket, encode_basket, is_basket_key, BasketSlot, BASKET, BASKET_KEY,
    BASKET_SLOTS, BASKET_SYSTEM,
};
pub use basket_ops::{
    basket_left, basket_op_text, basket_place, basket_put, basket_right, parse_basket_op, BasketOp,
};
pub use can::WATERING_CAN;
pub use card::FarmCard;
pub use crops::{crop_blocks, crop_of_block, crop_of_seed, FieldCrop, FIELD_CROPS};
pub use data::{
    crop_stage_of, ensure_blocks, register_blocks, BERRY_BUSH, BERRY_BUSH_PICKED, COMPOST,
    CROP_STAGE_BLOCKS, CROP_STICK, CROP_STICK_BLOCK, FARMLAND_BLOCK, FARM_ITEMS_JSON, FARM_PACK_ID,
    FARM_PLOTS_DOMAIN, FARM_RECIPES_JSON, PRODUCE_WHEAT, SEED_WHEAT, WOODEN_HOE,
};
pub use gather::{
    broken_yield, dig_kind, dug_seed, gathered_block, FIBER_GRASS, FIBER_GRASS_CUT, RESIN_LOG,
    SCRAPER,
};
pub use kind::{is_sapling_soil, use_kind, UseKind};
pub use light::{has_adjacent_water, has_growth_light, has_water_within};
pub use mw_crops::plant::{CompostResult, PlantBlock};
pub use mw_crops::{mineral_fiber, PlotState};
pub use probe::{Readout, Stall, SOIL_PROBE};
pub use rules::{empty_farm, CropDrops, Env, FarmHost, Stepped};
pub use sapling::{
    grow_edits_varied, is_sapling_block, sapling_blocks, SaplingState, Saplings, SAPLING_RETRY_MS,
    SAPLING_STAGES,
};
pub use save::{decode, encode, WaterCache};
pub use save_extras::Extras;
pub use scoop::{HIVE_SCOOP, SCOOP_DRONES};
pub use site::{block_of, pos_of, rain_window, SharedSite};
pub use sticks::{seed_data, seed_traits, TRAITS_KEY};
pub use water::{sample_water, source_changed, water_changes, Grid, Water, WaterChanges, DRY};
pub use wild_growth::{growth_edit, WildGrowthStep};
pub use wild_plant::{WildPlantKind, WildPlantState, WildPlants};
