//! 种子确定性的地形与世界生成。
//!
//! 全部算法只用整数，结果由种子、生成器版本和坐标决定，与线程数、区块加载顺序无关。
//! 各来源（高度、气候、矿床）和阶段（地形、洞穴、矿床、树木）都在 trait 之后，可单独替换。
//! 通过 [`mw_world::ChunkSource`] 接入体素世界，生成器本身不依赖图形或运行框架。
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

pub mod abundance;
pub mod access;
pub mod biome;
pub mod cave_aquifer;
pub mod cave_basalt;
mod cave_basalt_tube;
pub mod cave_blocks_v2;
mod cave_corridor;
pub mod cave_ecology_blocks;
pub mod cave_ecology_city;
mod cave_ecology_dress;
pub mod cave_ecology_pass;
pub mod cave_flora;
pub mod cave_geode;
mod cave_geode_spec;
pub mod cave_graph;
pub mod cave_karst;
mod cave_karst_geom;
pub mod cave_mask;
pub mod cave_micro;
pub mod cave_pipeline;
pub mod cave_tectonic;
pub mod cave_thermal;
pub mod cave_zones;
pub mod caves;
pub mod climate;
pub mod columns;
pub mod decor;
pub mod decor_stage;
pub mod deep_compat;
pub mod dimension;
pub mod dispatch;
pub mod envelope;
pub mod fault_ore_hook;
pub mod flat;
pub mod fluid_markers;
pub mod fluids;
pub mod generator;
pub mod guarantee;
pub mod habitat;
mod harvest;
pub mod hash;
pub mod home_ores;
pub mod land;
pub mod landforms;
pub mod landscape;
pub mod late_caves;
pub mod late_landmarks;
pub mod late_terrain;
pub mod lattice;
pub mod lava;
pub mod lava_v2;
pub mod mainline;
pub mod mainline_cinder;
pub mod mainline_ore;
pub mod mainline_sanctum;
pub mod mainline_void;
pub mod massif;
pub mod mountains;
pub mod newworld;
pub mod ores;
pub mod outcrop;
pub mod outer;
pub mod palette;
mod palette_fluid;
pub mod palette_ore;
pub mod palette_rock;
pub mod portal_carve;
mod portal_geom;
pub mod portals;
pub mod preset_spawn;
pub mod presets;
pub mod province;
pub mod rare_ore;
pub mod realm;
mod relief;
pub mod scatter;
pub mod skyblock;
pub mod smooth_noise;
pub mod spawn;
pub mod specialty;
pub mod specialty_wild;
pub mod stages;
mod starter;
mod starter_flora;
mod strata;
pub mod support;
pub mod surface_ctx;
pub mod surface_v2;
pub mod terrain;
pub mod tree_growth;
pub mod tree_shapes;
pub mod trees;
pub mod v2_dispatch;
pub mod vein_capsule;
pub mod vein_chimney;
pub mod vein_clues;
pub mod vein_colocation;
pub mod vein_fault;
pub mod vein_flora_clues;
pub mod vein_grade;
pub mod vein_host;
pub mod vein_layout;
pub mod vein_paragenesis;
pub mod vein_pipeline_v2;
pub mod vein_pocket;
pub mod vein_shapes;
pub mod vein_stage;
pub mod vein_types;
pub mod vents;
pub mod versioning;
pub mod vista;
pub mod water_tone;
pub mod woodland;
pub mod world_biome_catalog_later;
pub mod world_misc_later;
pub mod world_region_environments;
pub mod world_terrain_generation_later;

pub use access::{digest, ChunkAccess, Slab};
pub use deep_compat::DEEP_CONTINUATION_PRESET;
pub use dispatch::{SerialDispatch, WorkDispatch};
pub use flat::{FLAT_PRESET, FLAT_SURFACE};
pub use fluids::LatticeFields;
pub use generator::{GenCtx, Stage, WorldGen};
pub use hash::{seed_from_text, GENERATOR_VERSION};
pub use late_caves::LateCaveStage;
pub use late_terrain::{LateBlocks, LateTerrainStage};
pub use mainline::{
    dress_overworld, MainlineBlocks, SanctumAnchor, CINDER_LAVA_LEVEL, CINDER_RIFT_PRESET,
    CINDER_RIFT_SPAWN, CINDER_TERRACE_Y, SANCTUM_CHAMBER_HEIGHT, SANCTUM_CHAMBER_SIZE,
    SANCTUM_PEDESTAL_OFFSETS, VOID_ARENA_CENTER, VOID_ARENA_RADIUS, VOID_CRYSTAL_POSITIONS,
    VOID_CRYSTAL_RADIUS, VOID_CRYSTAL_Y, VOID_PILLAR_BASE_Y, VOID_PILLAR_TOP_Y,
    VOID_SANCTUM_PRESET, VOID_SANCTUM_SPAWN,
};
pub use mainline_cinder::{
    cinder_citadel_center, cinder_citadel_guard_spawns, cinder_rift_world, CINDER_CITADEL_HALF,
    CINDER_CITADEL_MAX_DIST, CINDER_CITADEL_MIN_DIST, CINDER_CITADEL_Y, CINDER_ROOF_Y,
    CINDER_TERRACE_RADIUS,
};
pub use mainline_ore::{
    MainlineOreStage, DEEP_CRYSTAL_MAX_Y, DEEP_CRYSTAL_MIN_Y, RIFT_STONE_MAX_Y, RIFT_STONE_MIN_Y,
};
pub use mainline_sanctum::MainlineSanctumStage;
pub use mainline_void::void_sanctum_world;
pub use newworld::{
    decode_overrides, encode_overrides, new_world, new_world_with, restore_world, NewWorld,
};
pub use palette::Palette;
pub use preset_spawn::find_preset_spawn;
pub use presets::{
    flat_surface_y, palette_block, parse_flat_layers, parse_flat_preset, parse_single_biome,
    AmplifiedTerrain, FlatLayerSpec, FlatLayersStage, SingleBiomeClimate, AMPLIFIED_PRESET,
    FLAT_PRESET_PREFIX, LARGE_BIOMES_PRESET, SINGLE_BIOME_PREFIX,
};
pub use skyblock::SKYBLOCK_PRESET;
pub use spawn::{find_spawn, Reject, Spawn, SpawnFailure, SpawnPreset};
pub use starter::{check_starter_v2, starter_ores_v2, starter_sites, StarterOre, StarterV2Report};
pub use vista::Vista;
