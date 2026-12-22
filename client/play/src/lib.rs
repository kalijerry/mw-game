//! 体素世界里的一局游戏：世界生成、区块流式加载、玩家和方块编辑串成每帧一次的调用。本包不含窗口、输入设备和 GPU。默认启用 `factory` 和 `vault` 玩法包；关闭后仍是可建世界、采集、合成、建造、使用箱子和存读档的纯方块沙盒。
mod access;
mod actions;
mod actor_host;
mod actor_look;
mod actors;
mod actors_api;
mod actors_ops;
mod actors_reg;
mod actors_view;
mod exports;
#[cfg(feature = "factory")]
mod sites_api;
use mw_runtime::actors_save;
mod admin;
#[cfg(feature = "factory")]
mod arrow_use;
#[cfg(feature = "factory")]
mod expedition;
#[cfg(feature = "farm")]
mod farm_watch;
pub use mw_worldgen::vista::{View as VistaView, Vista};
mod base_state;
pub mod bench;
mod blocks;
mod bucket_use;
pub mod build_tool;
mod camera_view;
mod chests;
mod chests_api;
mod chests_convert;
mod chests_drawer;
mod chests_kinds;
mod chests_save;
mod chests_stack;
#[cfg(feature = "factory")]
mod conduits;
mod conduits_api;
mod container_codec;
mod container_edits;
mod container_legacy;
mod container_migration;
#[cfg(feature = "factory")]
mod containers;
#[cfg(feature = "factory")]
mod containers_api;
mod creative;
pub mod crew_api;
mod debug_probe;
pub mod dimension;
mod dimension_api;
pub mod disposal;
mod drawer_use;
#[cfg(feature = "factory")]
mod pipe_cargo;
mod quick_machine;
#[cfg(feature = "factory")]
mod site_api;
#[cfg(feature = "factory")]
pub mod sorter_api;
mod sweep;
#[cfg(feature = "factory")]
mod tank_api;
mod tile_use;
mod tool_use;
#[cfg(feature = "factory")]
mod vacuum;
#[cfg(feature = "factory")]
mod valve_api;
pub mod vehicles;
pub use dimension_api::main_dimension_slug;
mod dimension_clock;
mod dimension_landing;
mod dimension_make;
mod dimension_records;
mod dimension_save;
mod dimension_travel;
mod far_terrain;
pub use dimension_travel::{
    parse_dimension_name, Arrival, DimensionRegistry, DimensionTransfer, Landing,
};
pub mod casting;
mod circuit;
pub mod docks;
mod doors;
mod drop_look;
mod dropped;
mod environment;
#[cfg(feature = "factory")]
mod factory_exports;
#[cfg(feature = "factory")]
pub use factory_exports::*;
pub mod casting;
mod circuit;
#[cfg(feature = "factory")]
mod factory_state;
#[cfg(feature = "factory")]
mod fluid_pipes;
#[cfg(feature = "factory")]
mod frequency;
mod furnaces;
mod furnaces_api;
mod furnaces_save;
mod furnaces_sim;
mod game;
mod game_budget;
mod game_edit;
mod game_edit_finish;
mod game_interact;
mod game_step;
mod game_stream;
mod hopper;
mod horn;
mod host;
#[cfg(feature = "factory")]
mod hub_store;
mod hunger;
pub mod i18n;
#[cfg(feature = "factory")]
mod labeler_use;
mod life;
mod life_respawn;
mod life_run;
mod look_extra;
#[cfg(feature = "factory")]
mod look_factory;
mod look_harvest;
mod look_info;
#[cfg(feature = "factory")]
mod look_power;
mod loose;
mod loose_api;
#[cfg(feature = "factory")]
pub mod megabuild;
mod models;
mod openable;
mod output;
mod overlap;
#[cfg(feature = "factory")]
mod plates;
mod puzzle;
mod trinket_effects;
mod utility;
mod works;
pub use overlap::FrameTiming;
pub mod first_line;
mod pack;
mod pack_ctx;
mod pack_dispatch;
mod pack_exports;
mod pack_factory;
mod pack_manifest;
pub mod packs;
mod physics_api;
mod physics_host;
mod pick;
#[cfg(feature = "factory")]
mod pipes;
mod placement;
mod player_host;
mod player_record;
mod production;
mod production_api;
mod production_hooks;
mod registry_setup;
mod remote;
mod remote_life;
mod remote_step;
mod saving;
mod saving_meta;
mod saving_packs;
mod session_save;
mod set_block;
#[cfg(feature = "factory")]
pub mod stall_marks;
mod step_times;
#[cfg(feature = "factory")]
mod structure_view;
mod survival;
#[cfg(feature = "factory")]
mod tanks;
#[cfg(feature = "vault")]
mod vault;
#[cfg(feature = "vault")]
mod vault_api;
#[cfg(feature = "vault")]
mod vault_cabinet;
#[cfg(feature = "vault")]
mod vault_craft;
#[cfg(feature = "vault")]
mod vault_disks;
#[cfg(feature = "vault")]
mod vault_drive;
#[cfg(feature = "vault")]
mod vault_online;
#[cfg(feature = "vault")]
mod vault_region;
#[cfg(feature = "vault")]
mod vault_tools;
mod view_distance;
mod water_tone;
#[cfg(all(test, feature = "factory"))]
mod wells;
#[cfg(feature = "factory")]
pub mod window_text;
mod world_feed;
pub use exports::*;
pub use pack_exports::*;
