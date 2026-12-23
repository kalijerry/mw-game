//! 区块顺序无关的两阶段世界结构生成核心包。
//!
//! 阶段一（[`plan`] / [`sieve`]）以纯整数分层网格与无环两轮筛除计算宏观站点；
//! 阶段二（[`ir`] / [`cache`] / [`stage`]）将站点编译为按 `16×16×16` 区块分桶的紧凑原语，
//! 在 `SiteStage` 中按固定 6 遍顺序栅格化；[`vista`] 提供零区块加载的远景轮廓查询。
#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod cache;
pub mod canopy;
pub mod compile;
pub mod dungeon_mats;
pub mod dungeon_mats_ext;
pub mod dungeons;
pub mod ext;
pub mod foundation;
pub mod grammar;
pub mod grammar_ops;
pub mod graph;
pub mod graph_expand;
pub mod hut_mats;
pub mod huts;
pub mod ir;
pub mod ir_tags;
pub mod loot_dungeons;
pub mod loot_huts;
pub mod loot_towers;
pub mod loot_wonders;
pub mod metrics;
pub mod palette;
pub mod palette_ext;
pub mod plan;
pub mod roads;
pub mod roads_path;
pub mod roads_raster;
pub mod settlement;
pub mod settlement_ops;
pub mod settlement_types;
pub mod sieve;
mod sieve_bounds;
pub mod smoke;
pub mod socket;
pub mod socket_solve;
pub mod stage;
pub mod stage_dispatch;
pub mod stitch;
pub mod stitch_emit;
pub mod stitch_path;
pub mod templates;
pub mod themes;
pub mod tower_mats;
pub mod towers;
pub mod village_mats;
pub mod villages;
pub mod vista;
mod vista_wonders;
pub mod water_adapt;
pub mod weather;
pub mod weather_mats;
pub mod wonder_mats;
pub mod wonders;

pub use cache::{RegionPlan, SiteCache, COMPILED_PER_GEN, MACRO_PER_GEN, REGION_SIZE};
pub use canopy::{clear_canopy_for_site, clear_canopy_in_chunk, CanopyShape, ClearCanopy};
pub use dungeon_mats::{DungeonMats, DUNGEON_EXTRA_BLOCKS};
pub use dungeons::{
    build_dungeon_output, dungeon_age_profile, dungeon_bounds, dungeon_p_eff_permille,
    select_dungeon_archetype, DungeonArchetype, DungeonOutput, DungeonParams, DUNGEON_WEIGHTS,
};
pub use ext::{ArchetypeDef, LootHookFn, LootPoolId, RoomModuleDef, SitePackExt};
pub use foundation::{
    bridge_ops, build_dock_ops, build_entrance_throat, build_foundation_ops, footprint_relief,
    near_fire, BridgeLayout, BridgeSpec, CarveVolume, FoundationPolicy, DOCK_DECK_Y,
    NAVIGABLE_SOFFIT_Y,
};
pub use grammar::{
    arch_curve_y, arch_height, compile_all_pieces, isqrt_i64, rasterize_piece, ring_points,
    spiral_stair_steps, Rect2, RoofStyle, ShapeGrammar,
};
pub use graph::{
    expand_grammar, simplified_fallback, AbstractGraph, DungeonSize, EdgeKind, GraphEdge,
    GraphNode, NodeKind, GRAPH_MAX_NODES,
};
pub use hut_mats::HutMats;
pub use huts::{
    build_hut_ops, hut_age_profile, p_eff_permille, select_hut_archetype, waymarker_in_cell,
    HutArchetype, HutOutput, WaymarkerKind, HUT_WEIGHTS, WAYMARKER_CELL,
};
pub use ir::{
    compile_site_pieces, smoke_pieces, Axis2, ChunkOp, CompiledSite, FixtureKind, MarkerKind, Pass,
    Piece, PlotMeta, PlotZone, Rot4, SignalRole, SlotFallback, Tag, VillageBlueprintMeta,
    FLAG_CARVE_OPENING,
};
pub use loot_dungeons::{
    dungeon_chest_loot, CHEST_AQUEDUCT_CISTERN, CHEST_AQUEDUCT_VAULT, CHEST_CATACOMB_CRYPT,
    CHEST_CATACOMB_VAULT, CHEST_CLASSIC_T1, CHEST_CLASSIC_T2, CHEST_CLASSIC_T3, CHEST_CLASSIC_T4,
    CHEST_FUNGAL_ALTAR, CHEST_FUNGAL_GALLERY, CHEST_GLACIAL_CORE, CHEST_GLACIAL_SIDE,
    CHEST_MINE_SHACK, CHEST_MINE_VAULT, CHEST_VOLCANIC_CORE, CHEST_VOLCANIC_PUMP,
};
pub use loot_huts::{
    hut_chest_loot, LootEntry, CHEST_CANOPY_SUPPLY, CHEST_FISHERY_MAIN, CHEST_FISHERY_SUNKEN,
    CHEST_KILN_FUEL, CHEST_QUARRY_ORE, CHEST_TUNDRA_LARDER, CHEST_WINDCATCHER_WATER,
};
pub use loot_towers::{
    tower_chest_loot, CHEST_BEACON_SUPPLY, CHEST_GEOTHERMAL_CACHE, CHEST_OBS_ARCHIVE,
    CHEST_SKYWATCH_TOP_A, CHEST_SKYWATCH_TOP_B, CHEST_VIADUCT_HANGING,
};
pub use loot_wonders::{
    wonder_chest_loot, wonder_chest_loot_with_ext, CHEST_ARCH_CARGO, CHEST_ARCH_INN,
    CHEST_CITADEL_BARRACKS, CHEST_CITADEL_TREASURY, CHEST_OBELISK_RELIC, CHEST_RING_VAULT,
};
pub use palette::{
    BiomeTheme, BlockPalette, LateCavePalette, MatToken, SignalPalette, EXTRA_BLOCKS,
    OPTIONAL_BLOCKS, UNBREAKABLE_CONTRACT_BLOCKS,
};
pub use plan::{
    candidate_in_cell, sample_metrics, Dir4, ExclusionSet, SiteCandidate, SiteMetrics, Tier,
    TierSpec, DEFAULT_PAD, DUNGEON_HAZARD_MIN_RADIUS, DUNGEON_VILLAGE_MIN_DIST, KEEP_CLEAR,
    OVERRIDE_PAD, SITE_VERSION, SNOW_LINE, TIER_SPECS, TOWER_VILLAGE_MIN_DIST,
    WONDER_VILLAGE_MIN_DIST,
};
pub use roads::{
    apply_roads_in_chunk, astar_coarse, gabriel_circle, gabriel_edge_in_world, gabriel_edge_kept,
    gabriel_edges, is_road_tier, plan_connector, plan_roads_in_rect, rasterize_connector_in_chunk,
    smooth_chaikin_int, ConnectorPlan, EdgeKey, RoadSpan, RoadsideAnchor, RoadsideKind, SpanKind,
    COARSE_STEP, DEEP_OCEAN_Y, MAX_EDGE_LEN, MAX_EDGE_LEN_SQ, MAX_GRID_SIDE, WINDOW_PAD,
};
pub use settlement::{
    build_settlement_ops, plan_settlement, Plot, PlotRect, SettlementAnchorKind, SettlementPlan,
    SettlementRoadKind, SettlementRoadTile, SETTLEMENT_MAX_RADIUS,
};
pub use sieve::{dist_sq_i128, site_in_cell, sites_in_padded_rect, PlanCtx, PlannedSite, Rank};
pub use socket::{
    aabb_intersects_padded, embed_dungeon, manhattan3, rotate_xz, rotated_bounds, Dir6, DockedLink,
    Embedding, PlacedModule, Port, SocketClass, ALL_ROT4, LEVEL_HEIGHT, MAX_BACKTRACKS, MAX_NODES,
};
pub use stage::SiteStage;
pub use stitch::{assemble_dungeon, layout_pieces, DungeonLayout, RoomVariant, TunnelSegment};
pub use templates::{template_for, ModuleTemplate, MODULE_TEMPLATES};
pub use tower_mats::{TowerMats, TOWER_EXTRA_BLOCKS};
pub use towers::{
    build_tower_ops, select_tower_archetype, tower_age_profile, tower_bounds, tower_p_eff_permille,
    TowerArchetype, TowerOutput, TowerParams, SKYWATCH_MIN_RADIUS, TOWER_WEIGHTS,
};
pub use village_mats::VillageMats;
pub use villages::{
    build_village_ops, build_village_output, select_village_archetype, village_age_profile,
    village_bounds, VillageArchetype, VillageOutput, VILLAGE_WEIGHTS,
};
pub use vista::{sites_in_rect, CoarseBox, SiteSummary};
pub use weather::{apply_safety_to_chunk, weather_ops, AgeProfile, WeatherCtx, WeatherMats};
pub use wonder_mats::{WonderMats, WONDER_EXTRA_BLOCKS};
pub use wonders::{
    build_wonder_output, select_wonder_archetype, wonder_age_profile, wonder_bounds,
    wonder_p_eff_permille, WonderArchetype, WonderOutput, WonderParams, CITADEL_MIN_RADIUS,
    OBELISK_MIN_RADIUS, RING_MIN_RADIUS, WONDER_WEIGHTS,
};

use mw_world::BlockId;
use mw_worldgen::WorldGen;

/// 新一代两阶段结构生成预设名称。
pub const FRONTIER_PRESET: &str = "frontier";

/// 将 `SiteStage` 挂载到 `"frontier"` 预设生成器上（使用空排除集）。
///
/// 挂载位置严格位于 `"specialty"` 之后、`"support"` 之前；非 `"frontier"` 预设原样返回。
pub fn dress_frontier(
    gen: WorldGen,
    preset: &str,
    lookup: impl Fn(&str) -> Option<BlockId>,
) -> WorldGen {
    dress_frontier_with(gen, preset, ExclusionSet::empty(), lookup)
}

/// 将带显式排除集（如出生点保护圈、特产保底 `Override` 与保留矩形）的 `SiteStage`
/// 挂载到 `"frontier"` 预设生成器上；非 `"frontier"` 预设原样返回。
pub fn dress_frontier_with(
    gen: WorldGen,
    preset: &str,
    exclusions: ExclusionSet,
    lookup: impl Fn(&str) -> Option<BlockId>,
) -> WorldGen {
    dress_frontier_with_ext(
        gen,
        preset,
        exclusions,
        std::sync::Arc::new(SitePackExt::default()),
        lookup,
    )
}

/// 将带显式排除集与可选只读扩展 [`SitePackExt`] 的 `SiteStage` 挂载到 `"frontier"` 预设生成器上。
pub fn dress_frontier_with_ext(
    mut gen: WorldGen,
    preset: &str,
    exclusions: ExclusionSet,
    ext: std::sync::Arc<SitePackExt>,
    lookup: impl Fn(&str) -> Option<BlockId>,
) -> WorldGen {
    if preset == FRONTIER_PRESET {
        let mut palette = BlockPalette::from_lookup(&gen.palette, &lookup);
        if let Some(sig) = SignalPalette::from_lookup(&lookup) {
            palette = palette.with_signals(sig);
        }
        if let Some(late) = LateCavePalette::from_lookup(&lookup) {
            palette = palette.with_late_cave(late);
        }
        let stage = SiteStage::new(palette, exclusions).with_ext(ext);
        gen.insert_after("specialty", Box::new(stage));
    }
    gen
}
