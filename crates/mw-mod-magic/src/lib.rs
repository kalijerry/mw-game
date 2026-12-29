//! 成分锅与仪式的宿主接口。物品成分、配方和摆放由宿主校验，玩家不直接填写配方。
//!
//! `brew rigid 20 flow 12` 投入一件物品的完整成分表，锅在规则时长后入账。
//! `rite 配方名 法阵半径 最低阶 罐距 加工毫秒 rigid 8 flow 2` 依次提供配方需求。
//! 未集齐时保留已经投入的成分，等待锅再次出料。集齐后按供料速率和加工时间预约。
//! 完成时只增加该配方的可领份数，`collect 配方名` 每次领取一份。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]
mod altar_field;
mod altar_later;
mod altar_rites;
mod altar_summon;
mod altar_view;
mod arm;
mod arm_codec;
mod augment;
mod base_spectra;
mod beam;
mod beam_view;
mod brew;
mod brew_product;
mod burner;
mod charger;
mod charm;
mod codec;
mod desk;
mod distill;
mod distill_links;
mod dye;
mod enrich;
mod furnace;
pub mod garden;
mod garden_codec;
mod gate_rules;
mod gates;
mod gear;
mod gear_codec;
mod generator;
mod generator_kind;
mod generator_view;
mod infusion_gear;
mod infusion_industry;
mod intent;
mod lattice;
mod life_area;
mod life_codec;
mod life_core;
mod life_modules;
mod life_parts;
mod life_reactor;
mod life_view;
mod manifest;
mod net;
mod net_attach;
mod net_bench;
mod net_bench_codec;
mod net_codec;
pub mod net_lab;
mod net_link;
mod net_pipe;
mod net_port;
mod net_tank;
mod net_view;
mod out_tray;
mod planter;
mod planter_view;
mod pot;
mod research;
mod research_codec;
mod research_later;
mod research_progress;
mod rite_altar;
mod rite_codec;
mod sewing;
mod sigils;
mod site_modules;
mod site_modules_flower;
mod store;
mod store_codec;
mod table;
mod table_codec;
mod table_craft;
#[cfg(test)]
mod tests_later_rules;
#[cfg(test)]
mod tests_research_victory;
mod transmute;
mod tuning;
mod victory;
mod warp_guard;

pub use altar_later::{
    area_in_bounds, calc_level_column, estimate_portable_ms, orb_account_cap, portable_cap_ml,
    portable_speed_per_s, reactor_can_withdraw, run_area_level_fill, run_area_place, stasis_slots,
    stasis_spoil_ms, AreaGrower, EssenceJar,
};
pub use altar_view::AltarView;
pub use arm::{ArmView, InfusionArm, ARM_ID};
pub use augment::{
    AugmentPodModule, AugmentPodView, AugmentSpec, AUGMENT_BLOCK, AUGMENT_ESSENCES, AUGMENT_ID,
    AUGMENT_SLOTS, AUGMENT_SPECS,
};
pub use beam::{BeamRelay, BEAM_ID};
pub use beam_view::{BeamKind, BeamView};
pub use brew::{BrewCauldron, BrewView, BREW_ID};
pub use burner::{
    verify_base_spectra_no_arbitrage, verify_no_arbitrage, BurnerView, EssenceBurner, BURNER_ID,
};
pub use charger::{ChargerView, CHARGER_ID};
pub use charm::{NourishCharm, ShieldCharm};
pub use desk::{ResearchDesk, DESK_ID};
pub use distill::{DistillView, HerbDistillery, DISTILL_ID};
pub use dye::{dye_item, DyeView, DYE_COLORS, DYE_ID};
pub use enrich::{EnrichView, ENRICH_ID, ENRICH_ORES};
pub use furnace::{EssenceFurnace, FurnaceView, FURNACE_ID};
pub use gates::{required_research, UNLOCKS};
pub use gear::{MagicGear, MagicGearModule, PlayerGear, GEAR_ID};
pub use generator::{FlowerGenerator, GENERATOR_ID};
pub use generator_kind::{GeneratorKind, ASH_ENERGY, DECAY_CAP, GENERATOR_FUEL_CAP};
pub use generator_view::GeneratorView;
pub use intent::{base_material_items, translate_intent};
pub use lattice::{LatticeCore, LatticeView, CELL_BLOCK, GEN_MS, LATTICE_ID};
pub use life_core::{LifeCore, CORE_ID, LIFE_RECIPES};
pub use life_modules::{LifeCoreModule, LifeReactorModule, CORE_BLOCKS, REACTOR_BLOCK};
pub use life_reactor::{LifeReactor, ReactorView, REACTOR_ID};
pub use life_view::CoreView;
pub use manifest::MANIFEST;
pub use net::EssenceNet;
pub use net_bench::BenchStage;
pub use net_pipe::Dir;
pub use net_port::PortKind;
pub use net_tank::TankKind;
pub use net_view::{BenchView, CraftOrder, NetView, PortView, TankView};
pub use out_tray::OutTray;
pub use planter::{AreaPlanter, PLANTER_ID, PLANTER_SEEDS};
pub use planter_view::PlanterView;
pub use pot::{Brew, MagicModule, MagicSnapshot, RiteFinished, Ritual, MAGIC_ID};
pub use research::{research_need, TeamResearch, RESEARCH_ID};
pub use research_later::{
    begin_crystal_infusion, check_crystal_layout, check_crystal_stability_min,
    crystal_requirements, default_guide_entries, guide_states, guide_states_for_team,
    missing_for_unlocks, read_nine_zones, unlocks_from_research, SurveyReport,
};
pub use research_progress::{
    HarmonyPlant, HarmonyPlantKind, MilestoneTracker, StableRunTracker, ALL_MILESTONE_EVENTS,
};
pub use rite_altar::{RiteAltar, ALTAR_ID};
pub use sewing::{SewingView, SEWING_ID, SEWING_MATERIALS};
pub use sigils::{
    apply_compress_sigil, apply_sigil_click, apply_water_sigil, charge_account, sigil_click_cost,
    SigilHaste, SigilKind,
};
pub use site_modules::{
    BrewCauldronModule, DistillModule, EssenceStoreModule, FlowerGeneratorModule, FurnaceModule,
    InfusionArmModule, InfusionTableModule, ResearchDeskModule, ResearchSiteModule,
    RiteAltarModule, SlowTransmuterModule, ALTAR_BLOCK, ARM_BLOCKS, BENCH_BLOCK, BREW_BLOCK,
    DISTILL_BLOCK, FURNACE_BLOCK, GENERATOR_BLOCKS, PIPE_BLOCKS, PORT_BLOCKS, RESEARCH_BLOCK,
    STORE_BLOCK, TABLE_BLOCKS, TANK_BLOCKS, TRANSMUTER_BLOCK,
};
pub use site_modules::{ChargerModule, CHARGER_BLOCK};
pub use site_modules::{DyeModule, EnrichModule, SewingModule};
pub use site_modules::{DYE_BLOCK, ENRICH_BLOCK, SEWING_BLOCK};
pub use site_modules_flower::{
    BeamModule, LatticeModule, PlanterModule, BEAM_BLOCKS, LATTICE_BLOCK, PLANTER_BLOCK,
};
pub use store::{EssenceStore, StoreView, STORE_ID};
pub use store_codec::kind_key;
pub use table::{InfusionTable, TableView, TABLE_ID};
pub use table_craft::{recipe_ingredients, stability_of, INFUSION_RECIPES};
pub use transmute::{SlowTransmuter, TransmuteView, TRANSMUTE_ID};
pub use tuning::{
    AREA_DEVICE_SIDE, AUGMENT_ESSENCE_CAP, BURNER_ENERGY_PER_HEAT, BURNER_FUEL_CAP,
    BURNER_MAX_PER_S, CHARGER_CAP, CRYSTAL_REQUIRED_STABILITY, DISTILL_HERB_CAP,
    DISTILL_WATER_CAP_ML, GROWER_COST_ML, GROWER_PERIOD_MS, GROW_MIN_FIELD_PCT, HARMONY_CROP_MS,
    HARMONY_SAPLING_MS, HASTE_SIGIL_ML_PER_S, JAR_CAP_ML, LINK_RANGE, MAGIC_VICTORY_CRITERIA_COUNT,
    MAX_CELLS, MAX_OFFERING_KINDS, MAX_SAMPLES, ORB_RUNE_BONUS_PCT, ORB_RUNE_MAX_COUNT,
    PORTABLE_ALTAR_CAP_ML, PORTABLE_ALTAR_SPEED_PER_S, PORT_BUFFER, RESEARCH_NEEDS,
    STABLE_RUN_TARGET_MS, STASIS_BOX_SLOTS, SURVEY_ZONE_COUNT, TABLE_TANK_T1, TABLE_TANK_T2,
    VICTORY_CORE_RESEARCHES, VICTORY_HIGH_RITUAL_COUNT, VICTORY_LIFE_CORE_TIER,
    VICTORY_MIN_MILESTONES, VICTORY_MIN_SURVEYED_ZONES, WARP_STOP_AT, WARP_WARN_AT,
};
pub use victory::{
    core_research_progress, evaluate_magic_victory, MagicVictoryInput, MagicVictoryReport,
    MagicVictorySettled, MagicVictorySnapshot, MagicVictoryState, MAGIC_VICTORY_ID,
};
pub use warp_guard::{WarpGuard, WarpView};
