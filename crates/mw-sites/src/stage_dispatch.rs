//! `SiteStage` 站点命中分发与空区块路网/微点栅格化辅助。

use crate::cache::SiteCache;
use crate::canopy::{clear_canopy_for_site, clear_canopy_in_chunk};
use crate::compile::{ChunkOp, CompiledSite};
use crate::dungeons::{build_dungeon_output, dungeon_age_profile, DungeonArchetype};
use crate::foundation::footprint_relief;
use crate::huts::waymarker::{build_waymarker_ops, waymarker_in_cell, WAYMARKER_CELL};
use crate::huts::{build_hut_ops, hut_age_profile, HutArchetype};
use crate::ir::Pass;
use crate::palette::BlockPalette;
use crate::plan::{ExclusionSet, Tier};
use crate::roads::{apply_roads_in_chunk, ConnectorPlan};
use crate::sieve::PlannedSite;
use crate::towers::{build_tower_ops, tower_age_profile, TowerArchetype};
use crate::villages::{build_village_output, village_age_profile, VillageArchetype};
use crate::weather::{apply_safety_to_chunk, weather_ops, WeatherCtx};
use crate::wonders::{build_wonder_output, wonder_age_profile, WonderArchetype};
use mw_worldgen::access::SIZE;
use mw_worldgen::{ChunkAccess, GenCtx};
use std::collections::BTreeMap;

pub(crate) fn apply_empty_chunk(
    ctx: &GenCtx<'_>,
    palette: &BlockPalette,
    exclusions: &ExclusionSet,
    region_sites: &[PlannedSite],
    roads: &[ConnectorPlan],
    chunk: &mut dyn ChunkAccess,
) {
    let (ox, oy, oz) = chunk.origin();
    let in_chunk = |w: [i64; 3]| {
        (ox..ox + SIZE).contains(&w[0])
            && (oy..oy + SIZE).contains(&w[1])
            && (oz..oz + SIZE).contains(&w[2])
    };
    if !roads.is_empty() {
        apply_roads_in_chunk(ctx.seed, roads, ctx.height, palette, chunk);
    }
    let wx0 = (ox - 3).div_euclid(WAYMARKER_CELL);
    let wx1 = (ox + SIZE + 2).div_euclid(WAYMARKER_CELL);
    let wz0 = (oz - 3).div_euclid(WAYMARKER_CELL);
    let wz1 = (oz + SIZE + 2).div_euclid(WAYMARKER_CELL);
    for cz in wz0..=wz1 {
        for cx in wx0..=wx1 {
            if let Some(m) = waymarker_in_cell(
                ctx.seed,
                cx,
                cz,
                ctx.height,
                ctx.climate,
                exclusions,
                region_sites,
            ) {
                if m.anchor[1] + 3 >= oy && m.anchor[1] < oy + SIZE {
                    for op in build_waymarker_ops(m, palette) {
                        if in_chunk(op.world) {
                            chunk.set(op.world[0], op.world[1], op.world[2], op.block);
                        }
                    }
                }
            }
        }
    }
}

pub(crate) fn try_apply_special_site(
    ctx: &GenCtx<'_>,
    site: &PlannedSite,
    palette: &BlockPalette,
    cache: &SiteCache,
    chunk: &mut dyn ChunkAccess,
) -> bool {
    if let Some(clear) = clear_canopy_for_site(site) {
        clear_canopy_in_chunk(ctx, &clear, chunk);
    }
    let (ox, oy, oz) = chunk.origin();
    let in_chunk = |w: [i64; 3]| {
        (ox..ox + SIZE).contains(&w[0])
            && (oy..oy + SIZE).contains(&w[1])
            && (oz..oz + SIZE).contains(&w[2])
    };
    let [bmin, bmax] = site.bounds;
    if site.tier == Tier::Wonder {
        if let Some(arch) = WonderArchetype::from_u16(site.archetype) {
            if bmin[1] < oy + SIZE && bmax[1] >= oy {
                let compiled = cache.compiled(ctx.seed, site.id, || {
                    let w = build_wonder_output(ctx.seed, site, arch, ctx.height, palette);
                    let wctx = WeatherCtx {
                        seed: ctx.seed,
                        age: wonder_age_profile(site.id),
                        biome: site.metrics.dominant_biome,
                        underground: arch == WonderArchetype::CavernCitadel,
                        protected: &w.protected,
                        fire_sources: &w.fires,
                    };
                    let mut wops = weather_ops(&wctx, &w.ops, palette);
                    wops.retain(|op| !w.protected.contains(&op.world));
                    let mut buckets: BTreeMap<(i64, i64, i64), Vec<ChunkOp>> = BTreeMap::new();
                    for op in w.ops.into_iter().chain(wops) {
                        let key = (
                            op.world[0].div_euclid(SIZE),
                            op.world[1].div_euclid(SIZE),
                            op.world[2].div_euclid(SIZE),
                        );
                        buckets.entry(key).or_default().push(op);
                    }
                    for ops in buckets.values_mut() {
                        ops.sort_by_key(|op| (op.pass, op.world[1], op.world[2], op.world[0]));
                    }
                    CompiledSite {
                        id: site.id,
                        tier: site.tier,
                        buckets,
                    }
                });
                for op in compiled.bucket(ox, oy, oz) {
                    if in_chunk(op.world) {
                        chunk.set(op.world[0], op.world[1], op.world[2], op.block);
                    }
                }
                apply_safety_to_chunk(chunk, palette, site.bounds, false, arch.allows_water());
            }
            return true;
        }
    }
    if site.tier == Tier::Village {
        if bmin[1] < oy + SIZE && bmax[1] >= oy {
            let compiled = cache.compiled(ctx.seed, site.id, || {
                let v = build_village_output(ctx.seed, site, ctx.height, palette);
                let wctx = WeatherCtx {
                    seed: ctx.seed,
                    age: village_age_profile(site.id),
                    biome: site.metrics.dominant_biome,
                    underground: false,
                    protected: &v.protected,
                    fire_sources: &v.fires,
                };
                let mut wops = weather_ops(&wctx, &v.ops, palette);
                wops.retain(|op| !v.protected.contains(&op.world));
                let mut buckets: BTreeMap<(i64, i64, i64), Vec<ChunkOp>> = BTreeMap::new();
                for op in v.ops.into_iter().chain(wops) {
                    let key = (
                        op.world[0].div_euclid(SIZE),
                        op.world[1].div_euclid(SIZE),
                        op.world[2].div_euclid(SIZE),
                    );
                    buckets.entry(key).or_default().push(op);
                }
                for ops in buckets.values_mut() {
                    ops.sort_by_key(|op| (op.pass, op.world[1], op.world[2], op.world[0]));
                }
                CompiledSite {
                    id: site.id,
                    tier: site.tier,
                    buckets,
                }
            });
            for op in compiled.bucket(ox, oy, oz) {
                if in_chunk(op.world) {
                    chunk.set(op.world[0], op.world[1], op.world[2], op.block);
                }
            }
            let allow_water = VillageArchetype::from_u16(site.archetype)
                .is_none_or(VillageArchetype::allows_water);
            apply_safety_to_chunk(chunk, palette, site.bounds, false, allow_water);
        }
        return true;
    }
    if site.tier == Tier::Outpost {
        if let Some(arch) = HutArchetype::from_u16(site.archetype) {
            if bmin[1] < oy + SIZE && bmax[1] >= oy {
                let hut = build_hut_ops(ctx.seed, site, arch, ctx.height, palette);
                let wctx = WeatherCtx {
                    seed: ctx.seed,
                    age: hut_age_profile(site.id),
                    biome: site.metrics.dominant_biome,
                    underground: false,
                    protected: &hut.protected,
                    fire_sources: &hut.fires,
                };
                let mut wops = weather_ops(&wctx, &hut.ops, palette);
                wops.retain(|op| !hut.protected.contains(&op.world) && in_chunk(op.world));
                for pass in Pass::ALL {
                    for op in hut.ops.iter().chain(wops.iter()) {
                        if op.pass == pass && in_chunk(op.world) {
                            chunk.set(op.world[0], op.world[1], op.world[2], op.block);
                        }
                    }
                }
                apply_safety_to_chunk(chunk, palette, site.bounds, false, arch.allows_water());
            }
            return true;
        }
    }
    if site.tier == Tier::Tower {
        if let Some(arch) = TowerArchetype::from_u16(site.archetype) {
            let (min_h, _, _, _) =
                footprint_relief(ctx.seed, ctx.height, bmin[0], bmin[2], bmax[0], bmax[2]);
            let eff_min_y = min_h.saturating_sub(2).max(1).min(bmin[1]);
            if eff_min_y < oy + SIZE && bmax[1] >= oy {
                let tw = build_tower_ops(ctx.seed, site, arch, ctx.height, palette);
                let wctx = WeatherCtx {
                    seed: ctx.seed,
                    age: tower_age_profile(site.id),
                    biome: site.metrics.dominant_biome,
                    underground: false,
                    protected: &tw.protected,
                    fire_sources: &tw.fires,
                };
                let mut wops = weather_ops(&wctx, &tw.ops, palette);
                wops.retain(|op| !tw.protected.contains(&op.world) && in_chunk(op.world));
                for pass in Pass::ALL {
                    for op in tw.ops.iter().chain(wops.iter()) {
                        if op.pass == pass && in_chunk(op.world) {
                            chunk.set(op.world[0], op.world[1], op.world[2], op.block);
                        }
                    }
                }
                apply_safety_to_chunk(chunk, palette, site.bounds, false, arch.allows_water());
            }
            return true;
        }
    }
    if site.tier == Tier::Dungeon {
        if let Some(arch) = DungeonArchetype::from_u16(site.archetype) {
            if bmin[1] < oy + SIZE && bmax[1] >= oy {
                let compiled = cache.compiled(ctx.seed, site.id, || {
                    let d = build_dungeon_output(ctx.seed, site, arch, ctx.height, palette);
                    let wctx = WeatherCtx {
                        seed: ctx.seed,
                        age: dungeon_age_profile(site.id),
                        biome: site.metrics.dominant_biome,
                        underground: true,
                        protected: &d.protected,
                        fire_sources: &d.fires,
                    };
                    let mut wops = weather_ops(&wctx, &d.ops, palette);
                    wops.retain(|op| !d.protected.contains(&op.world));
                    let mut buckets: BTreeMap<(i64, i64, i64), Vec<ChunkOp>> = BTreeMap::new();
                    for op in d.ops.into_iter().chain(wops) {
                        let key = (
                            op.world[0].div_euclid(SIZE),
                            op.world[1].div_euclid(SIZE),
                            op.world[2].div_euclid(SIZE),
                        );
                        buckets.entry(key).or_default().push(op);
                    }
                    for ops in buckets.values_mut() {
                        ops.sort_by_key(|op| (op.pass, op.world[1], op.world[2], op.world[0]));
                    }
                    CompiledSite {
                        id: site.id,
                        tier: site.tier,
                        buckets,
                    }
                });
                for op in compiled.bucket(ox, oy, oz) {
                    if in_chunk(op.world) {
                        chunk.set(op.world[0], op.world[1], op.world[2], op.block);
                    }
                }
                apply_safety_to_chunk(
                    chunk,
                    palette,
                    site.bounds,
                    arch.has_trap_gravity(),
                    arch.allows_water(),
                );
            }
            return true;
        }
    }
    false
}
