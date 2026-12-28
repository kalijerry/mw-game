//! 基础内容数据：哪些方块是电缆、机器、发电和储能设备，以及它们的数值。
//!
//! First-tier content: which blocks are cables, machines, generators and storage,
//! with their numbers, read from `data/tier1.json`. Machine recipes come from the
//! shared recipe table (`Process` recipes), so one recipe is written once.
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

use mw_items::{Catalog, DataError, ItemRegistry, RecipeRegistry};

mod additive_items;
mod aircraft_items;
mod antimatter_items;
mod beam_items;
mod bio_items;
mod board_items;
pub mod catalog;
mod cement_items;
mod ceramic_items;
mod chem_extra;
mod coke_items;
mod cold_items;
mod composite_items;
mod content;
mod content_bus;
mod content_cooler;
mod content_fluid_gen;
mod content_lent;
mod content_lines;
mod content_recipes;
mod content_shell;
mod content_unmade;
mod contract_items;
mod copperworks_items;
pub mod cross_pack_synergy;
mod crystal_items;
mod data;
mod datacenter_items;
mod defaults;
mod dense_works_items;
mod display_items;
mod disposal;
mod disposal_items;
mod endgame_catalyst_recipes;
mod endgame_degenerate;
mod endgame_dense_works;
pub mod endgame_forge_recipes;
mod endgame_gate;
pub mod endgame_recipes;
mod endgame_resolver_recipes;
mod endgame_scale;
mod endgame_vault_parts;
mod endgame_warp_parts;
mod era_device_items;
mod isotope_items;
mod launch_stack_items;
mod textile_mill_items;
pub use endgame_warp_parts::GATE_PIECES;
mod driveline_items;
pub mod endgame_warp_recipes;
mod endgame_warp_sectors;
mod endgame_works;
pub mod extraction;
mod extraction_items;
mod fluids;
mod gate_items;
mod gather_items;
mod giant_items;
mod gridline_items;
mod gridworks_items;
mod haul_items;
mod instrument_items;
pub mod logistics_blocks;
mod nanocarbon_items;
mod optics_items;
mod orbit_station_items;
mod orbital_items;
mod orbital_works_items;
mod paper_items;
mod park_items;
mod photovoltaic_items;
mod power_shard;
pub mod precision;
mod press_line_items;
mod process_items;
mod quantum_items;
mod railway_items;
mod rare_earth_items;
mod reactor_material_items;
mod refractory_items;
mod resolver_atlas;
mod retrofit_items;
mod rf_items;
mod rig_stage_items;
mod robot_items;
mod rocket_items;
mod seawater_items;
mod secondary_items;
mod server_items;
pub mod shard;
pub mod shard_alias;
pub mod shard_blocks;
pub mod shard_extra;
mod shard_extra_gear;
mod shard_extra_textile;
pub mod shard_items;
mod steam_water_items;
mod superheavy_items;
mod switchyard_items;
mod tape_items;
mod tether_items;
mod timber_items;
// 设计清单的验收用。
pub use contract_items::{CONTRACT_BOOKS, CONTRACT_SERVICES};
pub use shard_items::retired_keys;
pub mod shard_names;
mod station_book;
mod steelworks_items;
pub mod survival;
mod topics;
pub use topics::topic_given;
mod chip_sort_items;
mod waterworks_items;
mod welding_items;
pub mod whole_machines;

pub use content::{Content, ContentError, CHEM1_JSON, TIER1_JSON};
pub use content_cooler::chem_fluid_id;
pub use content_shell::{shell_window_blocks, SHELL_JSON};
pub use defaults::{DefaultRecipes, DEFAULT_RECIPES_JSON};
pub use power_shard::POWER_SHARD_JSON;
pub use shard::*;
pub use station_book::station_book;

/// 给基础沙盒追加遗迹与外域的可采集物以及封门配方。
pub fn append_region_items(catalog: &mut Catalog) -> Result<(), DataError> {
    mw_sandbox::append_ruins(catalog)?;
    catalog.append(
        include_str!("../data/region_items.json"),
        include_str!("../data/ruin_seals.json"),
    )
}

/// 组装现有试玩世界的完整物品与配方表。桌面、工场与电网必须共用这份顺序。
/// 基础沙盒可单独调用 `mw_sandbox::builtin`。
pub fn default_items() -> Result<(ItemRegistry, RecipeRegistry), DataError> {
    default_items_with(r#"{"items": []}"#)
}

/// [`default_items`] 再加 `extra` 声明的物品。上层玩法包声明的物品这里不认识，
/// 不依赖玩法包的模块用它补上自己核对时要的那几件。
pub fn default_items_with(extra: &str) -> Result<(ItemRegistry, RecipeRegistry), DataError> {
    let known = catalog_base()?.build()?.0;
    let mut catalog = catalog_base()?;
    shard_items::append_shard_items(&mut catalog, &known, shard_items::INDUSTRY_GROUPS)?;
    // 终局、魔法的分片物品接在工业分片之后，顺序与 mw-packs 注册表一致（终局在前）。
    shard_extra::append_extra_items(&mut catalog, &known, shard_items::ENDGAME_GROUPS)?;
    shard_extra::append_extra_items(&mut catalog, &known, shard_items::MAGIC_GROUPS)?;
    // 各厂的中间料和成品由终局包声明，这里同样补上。
    whole_machines::append_goods(&mut catalog)?;
    catalog.append(extra, r#"{"recipes": []}"#)?;
    catalog.build()
}

/// [`default_items_with`] 再加整件放下的大型设备，核对厂房图纸用。
pub fn plant_items_with(extra: &str) -> Result<(ItemRegistry, RecipeRegistry), DataError> {
    let known = catalog_base()?.build()?.0;
    let mut catalog = catalog_base()?;
    shard_items::append_shard_items(&mut catalog, &known, shard_items::INDUSTRY_GROUPS)?;
    shard_extra::append_extra_items(&mut catalog, &known, shard_items::ENDGAME_GROUPS)?;
    whole_machines::append_items(&mut catalog)?;
    endgame_recipes::append_endgame_recipes(&mut catalog)?;
    catalog.append(extra, r#"{"recipes": []}"#)?;
    catalog.build()
}

/// [`default_items`] 再加终局包的机器配方与中间件，装配方式与终局玩法包一致。
pub fn endgame_items() -> Result<(ItemRegistry, RecipeRegistry), DataError> {
    let known = catalog_base()?.build()?.0;
    let mut catalog = catalog_base()?;
    shard_items::append_shard_items(&mut catalog, &known, shard_items::INDUSTRY_GROUPS)?;
    shard_extra::append_extra_items(&mut catalog, &known, shard_items::ENDGAME_GROUPS)?;
    // 跃迁门分段吃各大厂的成品。
    whole_machines::append_goods(&mut catalog)?;
    endgame_recipes::append_endgame_recipes(&mut catalog)?;
    catalog.build()
}

fn catalog_base() -> Result<Catalog, DataError> {
    let mut catalog = Catalog::default();
    mw_sandbox::append_items(&mut catalog)?;
    append_region_items(&mut catalog)?;
    mw_machine::append_items(&mut catalog)?;
    mw_vault::append_items(&mut catalog)?;
    Ok(catalog)
}

impl Content {
    /// 将已装配的配方表交给排产器建立索引。移出后 recipes_for 返回空切片。
    pub fn take_recipes(
        &mut self,
    ) -> std::collections::BTreeMap<mw_world::BlockId, Vec<mw_machine::Recipe>> {
        std::mem::take(&mut self.recipes)
    }
}
