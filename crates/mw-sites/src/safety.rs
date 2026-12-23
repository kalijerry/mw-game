//! Pass F 区块级安全守卫、受保护设施标记与完整管线编译入口。

use crate::compile::{bucket_ops, rasterize_pieces, ChunkOp, CompiledSite};
use crate::foundation::{build_foundation, select_foundation_policy};
use crate::ir::Piece;
use crate::palette::BlockPalette;
use crate::plan::Tier;
use crate::sieve::PlannedSite;
use crate::weather::{apply_site_weather_and_safety, AgeProfile, WeatherCtx};
use mw_worldgen::terrain::HeightSource;
use mw_worldgen::ChunkAccess;
use std::collections::BTreeSet;

/// `Piece::Fixture::tag` 受保护标记位（风化与安全 pass 严禁覆盖）。
pub const FIXTURE_TAG_PROTECTED: u16 = 1;

/// 完整管线编译：在原语栅格化基础上接入 Pass B（坡地地基）、Pass E（确定性风化）与 Pass F（安全）。
pub fn compile_site_weathered(
    site: &PlannedSite,
    pieces: &[Piece],
    palette: &BlockPalette,
    seed: i64,
    height: &dyn HeightSource,
    age: AgeProfile,
) -> CompiledSite {
    let biome = site.metrics.dominant_biome;
    let mut protected = BTreeSet::new();
    let mut required_path = BTreeSet::new();
    let mut hearths = Vec::new();
    let mut grid = rasterize_pieces(
        site,
        pieces,
        palette,
        &mut protected,
        &mut required_path,
        &mut hearths,
    );

    if site.tier != Tier::Dungeon {
        let [bmin, bmax] = site.bounds;
        let policy = select_foundation_policy(
            site.metrics.relief,
            site.metrics.water_permille,
            biome,
            false,
        );
        let floor_y = site.anchor[1];
        for op in build_foundation(
            policy,
            [
                bmin[0].max(site.anchor[0] - 4),
                bmin[2].max(site.anchor[2] - 4),
            ],
            [
                bmax[0].min(site.anchor[0] + 4),
                bmax[2].min(site.anchor[2] + 4),
            ],
            floor_y,
            biome,
            seed,
            height,
            palette,
            &hearths,
        ) {
            grid.entry(op.world).or_insert((op.pass, op.block));
        }
    }

    let mut wctx = WeatherCtx::new(seed, age, biome, palette);
    wctx.protected_positions = protected;
    wctx.required_path = required_path;
    wctx.hearth_positions = hearths;
    wctx.underground = site.tier == Tier::Dungeon;
    wctx.interior_bounds = Some(site.bounds);
    apply_site_weather_and_safety(&mut grid, &wctx);

    bucket_ops(
        site,
        grid.into_iter()
            .map(|(world, (pass, block))| ChunkOp { pass, world, block }),
    )
}

/// 区块级 Pass F 安全守卫：对非淹没室内清除水/熔岩，对非陷阱区将重力方块转为实心石块，
/// 严格跳过 `UNBREAKABLE` 契约块与受保护设施。
pub fn guard_chunk_safety(chunk: &mut dyn ChunkAccess, ctx: &WeatherCtx<'_>) {
    let Some([mn, mx]) = ctx.interior_bounds else {
        return;
    };
    let (ox, oy, oz) = chunk.origin();
    let x0 = mn[0].max(ox);
    let x1 = mx[0].min(ox + 15);
    let y0 = mn[1].max(oy);
    let y1 = mx[1].min(oy + 15);
    let z0 = mn[2].max(oz);
    let z1 = mx[2].min(oz + 15);
    let w = &ctx.palette.weather;
    for y in y0..=y1 {
        for z in z0..=z1 {
            for x in x0..=x1 {
                let pos = [x, y, z];
                let Some(id) = chunk.get(x, y, z) else {
                    continue;
                };
                if ctx.is_protected(pos, id) {
                    continue;
                }
                if !ctx.flooded && w.is_fluid(id) {
                    chunk.set(x, y, z, ctx.palette.air);
                } else if !ctx.in_trap_zone(pos) {
                    if let Some(solid) = w.falling_replacement(id) {
                        chunk.set(x, y, z, solid);
                    }
                }
            }
        }
    }
}
