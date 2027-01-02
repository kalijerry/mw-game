//! 体素世界里的一局游戏：世界生成、区块流式加载、玩家和方块编辑串成每帧一次的调用。本包不含窗口、输入设备和 GPU。默认启用 `factory` 和 `vault` 玩法包；关闭后仍是可建世界、采集、合成、建造、使用箱子的纯方块沙盒。

// 模块按名称排序，新模块插到对应位置；对外的名称写进 exports.rs。
mod access;
mod actions;
mod actor_fall;
mod actor_glide;
mod actor_look;
mod actors;
mod actors_api;
mod actors_ops;
mod actors_reg;
mod actors_view;
mod admin;
mod area_tool;
#[cfg(feature = "factory")]
mod arrow_use;
mod base_state;
#[cfg(feature = "farm")]
pub mod basket;
mod beds;
pub mod bench;
mod blocks;
mod booms;
mod boss_cue;
#[cfg(feature = "combat")]
mod bow;
mod bucket_use;
pub mod build_qol;
pub mod build_tool;
mod camera_view;
pub mod cartography;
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
mod collapse_fx;
mod combat_hud;
mod combat_motion;
#[cfg(feature = "factory")]
mod conduits;
mod conduits_api;
mod container_edits;
#[cfg(feature = "factory")]
mod containers;
#[cfg(feature = "factory")]
mod core_sample;
mod creative;
pub mod crew_api;
mod crew_status;
mod cutaway;
mod debug_probe;
pub mod dimension;
mod dimension_api;
mod dimension_landing;
mod dimension_remote;
mod dimension_travel;
mod discovery_log;
pub mod disposal;
pub mod docks;
mod doors;
mod drop_look;
mod drop_smooth;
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
mod glide;
mod gravity;
#[cfg(feature = "factory")]
mod hall_print;
mod hand_light;
/// 合成器窗口的格数：3×3 合成格加一个成品格。
pub use mw_mod_containers::crafter::CRAFTER_SLOTS;
mod dwell;
#[cfg(test)]
mod dwell_tests;
mod horn;
mod host;
pub mod hotbar_presets;
mod hunger;
pub mod i18n;
mod keep_loaded;
#[cfg(feature = "factory")]
mod labeler_use;
mod life;
mod life_respawn;
mod life_run;
mod lit_ground;
mod load_tickets;
mod look_aim;
mod look_culture;
mod look_extra;
#[cfg(feature = "factory")]
mod look_factory;
mod look_harvest;
mod look_info;
mod look_pack;
mod look_pin;
#[cfg(feature = "factory")]
mod look_probe;
mod look_signal;
pub use look_pin::AimTarget;
pub mod bio_hud;
pub mod expedition_hud;
mod hive_bees;
#[cfg(feature = "vault")]
mod hive_locator;
mod instrument;
mod jukebox_look;
#[cfg(feature = "factory")]
mod look_power;
mod look_remote;
mod loose;
mod loose_accept;
mod loose_api;
mod loose_ground;
pub mod magic_hud;
#[cfg(test)]
mod magic_hud_tests;
pub mod mainline_hud;
mod measure;
#[cfg(feature = "factory")]
pub mod megabuild;
mod models;
mod omni;
mod openable;
mod ore_audio_cue;
mod output;
mod pack;
mod pack_exports;
mod pack_factory;
mod pack_manifest;
pub use mw_pack_view::packs;
mod fishing_view;
#[cfg(feature = "vault")]
mod pattern_preview;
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
mod production;
mod production_api;
mod quick_machine;
mod registry_setup;
mod remote;
mod remote_deaths;
mod remote_drops;
mod remote_ecology;
mod remote_life;
mod remote_step;
mod rig_stands;
mod rope_use;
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
#[cfg(feature = "vault")]
mod vault_api;
#[cfg(feature = "vault")]
mod vault_cards;
#[cfg(feature = "vault")]
mod vault_disks;
#[cfg(feature = "vault")]
mod vault_memory;
#[cfg(feature = "vault")]
mod vault_online;
#[cfg(feature = "vault")]
mod vault_pocket;
#[cfg(feature = "vault")]
mod vault_port;
#[cfg(feature = "vault")]
mod vault_region;
#[cfg(feature = "vault")]
mod vault_tools;
pub mod vehicles;
mod view_distance;
pub mod village;
mod water_tone;
mod weather_storm;
#[cfg(feature = "factory")]
mod well_survey;
mod whole_machine;
mod window_reach;
#[cfg(feature = "factory")]
pub mod window_text;
mod works;
mod world_feed;

pub use exports::*;
use mw_runtime::actors_save;
pub use pack_exports::*;
