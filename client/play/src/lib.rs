//! 体素世界里的一局游戏：世界生成、区块流式加载、玩家和方块编辑串成每帧一次的调用。本包不含窗口、输入设备和 GPU。默认启用 `factory` 和 `vault` 玩法包；关闭后仍是可建世界、采集、合成、建造、使用箱子的纯方块沙盒。

// 模块按名称排序，新模块插到对应位置；对外的名称写进 exports.rs。
mod access;
mod actions;
#[allow(dead_code)]
mod actor_fall;
#[allow(dead_code)]
mod actor_glide;
#[allow(dead_code)]
mod actor_host;
#[allow(dead_code)]
mod actor_look;
#[allow(dead_code)]
mod actors;
#[allow(dead_code)]
mod actors_api;
#[allow(dead_code)]
mod actors_ops;
#[allow(dead_code)]
mod actors_reg;
#[allow(dead_code)]
mod actors_view;
mod admin;
mod area_tool;
#[cfg(feature = "factory")]
#[allow(dead_code)]
mod arrow_use;
mod base_state;
#[cfg(feature = "farm")]
pub mod basket;
mod beds;
pub mod bench;
mod blocks;
mod booms;
#[cfg(feature = "combat")]
mod bow;
mod bucket_use;
pub mod build_tool;
mod camera_view;
pub mod casting;
#[cfg(feature = "factory")]
mod charge_api;
mod chests;
mod chests_api;
mod chests_convert;
mod chests_drawer;
mod chests_kinds;
mod chests_stack;
mod chip;
mod chunk_cells;
#[allow(dead_code)]
mod circuit;
#[allow(dead_code)]
mod circuit_sense;
mod combat_hud;
mod combat_motion;
#[cfg(feature = "factory")]
mod conduits;
mod conduits_api;
mod container_edits;
#[cfg(feature = "factory")]
mod containers;
#[cfg(feature = "factory")]
mod containers_api;
#[cfg(feature = "factory")]
mod core_sample;
mod creative;
pub mod crew_api;
mod crew_status;
mod cutaway;
mod debug_probe;
pub mod dimension;
mod dimension_api;
mod dimension_clock;
mod dimension_landing;
mod dimension_remote;
mod dimension_travel;
pub mod disposal;
pub mod docks;
mod doors;
mod drop_look;
mod dropped;
mod environment;
#[cfg(feature = "factory")]
mod expedition;
mod exports;
#[cfg(feature = "factory")]
mod factory_state;
mod far_terrain;
mod figure_look;
pub mod first_line;
#[cfg(feature = "factory")]
mod fluid_pipes;
#[cfg(feature = "factory")]
mod frequency;
#[cfg(feature = "factory")]
mod furnace_device;
mod furnaces;
mod furnaces_api;
mod furnaces_sim;
mod fx_events;
mod game;
mod game_budget;
mod game_edit;
mod game_edit_finish;
mod game_step;
mod game_stream;
mod gravity;
#[cfg(feature = "factory")]
mod hall_print;
mod hamlets;
mod hand_light;
mod hopper;
/// 合成器窗口的格数：3×3 合成格加一个成品格。
pub use mw_mod_containers::crafter::CRAFTER_SLOTS;
mod dwell;
#[cfg(test)]
mod dwell_tests;
mod horn;
mod host;
#[cfg(feature = "factory")]
mod hub_store;
mod hunger;
pub mod i18n;
mod keep_loaded;
#[cfg(feature = "factory")]
mod labeler_use;
mod life;
mod life_respawn;
#[allow(dead_code)]
mod life_run;
mod lit_ground;
mod load_tickets;
mod look_aim;
mod look_extra;
#[cfg(feature = "factory")]
mod look_factory;
mod look_harvest;
mod look_info;
mod look_pin;
pub use look_pin::AimTarget;
#[cfg(feature = "factory")]
mod look_power;
mod look_remote;
mod loose;
mod loose_accept;
mod loose_api;
mod loose_ground;
#[cfg(feature = "factory")]
pub mod megabuild;
mod models;
#[allow(dead_code)]
mod openable;
mod ore_audio_cue;
mod output;
mod pack;
mod pack_ctx;
#[allow(dead_code)]
mod pack_dispatch;
mod pack_exports;
mod pack_factory;
mod pack_manifest;
#[allow(dead_code)]
pub mod packs;
mod physics_api;
mod physics_forces;
mod physics_host;
mod pick;
#[cfg(feature = "factory")]
mod pipe_cargo;
#[cfg(feature = "factory")]
mod pipes;
mod placement;
#[cfg(feature = "factory")]
mod plates;
mod player_host;
mod pockets;
mod precipitation;
#[cfg(feature = "factory")]
mod press_line_use;
#[allow(dead_code)]
mod production;
#[allow(dead_code)]
mod production_api;
mod production_hooks;
mod puzzle;
mod quick_machine;
mod registry_setup;
mod remote;
mod remote_deaths;
mod remote_drops;
mod remote_life;
mod remote_step;
mod rig_stands;
mod save_settle;
mod sculpt;
mod seated;
mod set_block;
#[cfg(feature = "factory")]
mod site_api;
#[cfg(feature = "factory")]
mod sites_api;
pub mod sky_towers;
#[cfg(feature = "factory")]
pub mod sorter_api;
#[cfg(feature = "factory")]
mod sources;
mod space_hud;
#[cfg(test)]
mod space_hud_tests;
pub mod spaces;
mod spectacle_view;
#[cfg(feature = "factory")]
pub mod stall_marks;
mod step_times;
#[cfg(feature = "factory")]
mod structure_view;
mod submerged;
mod survey_client;
mod survival;
#[cfg(feature = "factory")]
mod tag_plates;
#[cfg(feature = "factory")]
mod tank_api;
#[cfg(feature = "factory")]
mod tanks;
mod tile_use;
mod tool_use;
mod trinket_effects;
mod utility;
#[cfg(feature = "factory")]
mod vacuum;
#[cfg(feature = "factory")]
mod valve_api;
#[cfg(feature = "vault")]
#[allow(dead_code)]
mod vault;
#[cfg(feature = "vault")]
#[allow(dead_code)]
mod vault_api;
#[cfg(feature = "vault")]
#[allow(dead_code)]
mod vault_cabinet;
#[cfg(feature = "vault")]
#[allow(dead_code)]
mod vault_craft;
#[cfg(feature = "vault")]
#[allow(dead_code)]
mod vault_disks;
#[cfg(feature = "vault")]
#[allow(dead_code)]
mod vault_drive;
#[cfg(feature = "vault")]
#[allow(dead_code)]
mod vault_online;
#[cfg(feature = "vault")]
#[allow(dead_code)]
mod vault_pocket;
#[cfg(feature = "vault")]
#[allow(dead_code)]
mod vault_region;
#[cfg(feature = "vault")]
#[allow(dead_code)]
mod vault_tools;
pub mod vehicles;
mod view_distance;
pub mod village;
mod water_tone;
#[cfg(all(test, feature = "factory"))]
mod wells;
mod whole_machine;
mod window_reach;
#[cfg(feature = "factory")]
pub mod window_text;
mod works;
mod world_feed;

pub use exports::*;
use mw_runtime::actors_save;
pub use pack_exports::*;
