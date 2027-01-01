//! 载入器的生成器版本 1 预设目录装配与自定义/景观预设分发。

use anyhow::Result;
use mw_world::BlockId;
use mw_worldgen::mainline::MainlineBlocks;
use mw_worldgen::specialty::Override;
use mw_worldgen::versioning::{GeneratorCatalog, DEFAULT_PRESET};
use mw_worldgen::{restore_world, Palette, WorldGen};
use std::collections::BTreeMap;

/// 装配版本 1 预设生成器目录所需的注册表映射与覆盖记录。
pub(super) struct PresetDeps {
    pub(super) landscape: Option<mw_worldgen::landscape::Definition>,
    pub(super) palette: Palette,
    pub(super) hamlet_ids: BTreeMap<&'static str, BlockId>,
    pub(super) site_ids: BTreeMap<&'static str, BlockId>,
    pub(super) mainline_blocks: MainlineBlocks,
    pub(super) home_ores: [Option<BlockId>; mw_worldgen::home_ores::HOME_ORE_BLOCKS.len()],
    pub(super) overrides: Vec<Override>,
}

/// 构造并注册版本 1 的全部内置与自定义世界预设。
///
/// `deep_continuation` 无条件识别（不依赖实验开关状态），避免既有存档无法打开。
pub(super) fn build_catalog(deps: PresetDeps) -> Result<GeneratorCatalog<WorldGen>> {
    let PresetDeps {
        landscape,
        palette,
        hamlet_ids,
        site_ids,
        mainline_blocks,
        home_ores,
        overrides,
    } = deps;
    let mut catalog = GeneratorCatalog::new();
    catalog
        .register(1, move |seed, preset| match preset {
            DEFAULT_PRESET => {
                let mut world = mw_hamlet::dress(
                    mw_ruins::dress_home(
                        restore_world(seed, palette.clone(), overrides.clone()),
                        preset,
                    ),
                    preset,
                    |n| hamlet_ids.get(n).copied(),
                );
                let anchor = (!mainline_blocks.is_empty()).then(|| {
                    mw_worldgen::mainline::SanctumAnchor::from_array(
                        mw_mainline::sanctum::sanctum_anchor(seed),
                    )
                });
                mw_worldgen::mainline::dress_overworld(&mut world, mainline_blocks, anchor);
                mw_worldgen::home_ores::mount(&mut world, home_ores);
                mw_worldgen::abundance::mount(&mut world);
                Ok(world)
            }
            mw_worldgen::mainline::CINDER_RIFT_PRESET => {
                Ok(mw_worldgen::mainline_cinder::cinder_rift_world(
                    seed,
                    palette.clone(),
                    mainline_blocks,
                ))
            }
            mw_worldgen::mainline::VOID_SANCTUM_PRESET => {
                Ok(mw_worldgen::mainline_void::void_sanctum_world(
                    seed,
                    palette.clone(),
                    mainline_blocks,
                ))
            }
            mw_sites::FRONTIER_PRESET => {
                let mut world = mw_sites::dress_frontier(
                    restore_world(seed, palette.clone(), overrides.clone()),
                    preset,
                    |n| site_ids.get(n).copied(),
                );
                mw_worldgen::abundance::mount(&mut world);
                Ok(world)
            }
            // 功能试玩等单机存档钉选的超平坦预设，服务端同样能续生成。
            mw_worldgen::FLAT_PRESET => Ok(WorldGen::flat(seed, palette.clone())),
            mw_worldgen::LARGE_BIOMES_PRESET => Ok(WorldGen::large_biomes(seed, palette.clone())),
            mw_worldgen::AMPLIFIED_PRESET => Ok(WorldGen::amplified(seed, palette.clone())),
            mw_worldgen::SKYBLOCK_PRESET => Ok(WorldGen::skyblock(seed, palette.clone())),
            mw_worldgen::DEEP_CONTINUATION_PRESET => {
                Ok(WorldGen::deep_continuation(seed, palette.clone()))
            }
            mw_ruins::PLOT_PRESET => mw_ruins::plot_dim_world(seed, palette.clone()),
            other if other.contains(":presets/") => {
                let def = landscape
                    .as_ref()
                    .filter(|d| d.id == other)
                    .ok_or("缺少已校验的地形定义")?;
                let world = WorldGen::mountains(seed, palette.clone(), def)?;
                Ok(mw_hamlet::dress(world, preset, |n| {
                    hamlet_ids.get(n).copied()
                }))
            }
            other => custom_or_vista(seed, palette.clone(), other),
        })
        .map_err(anyhow::Error::msg)?;
    Ok(catalog)
}

fn custom_or_vista(seed: i64, palette: Palette, preset: &str) -> Result<WorldGen, String> {
    if let Some(parsed) = mw_worldgen::parse_flat_preset(preset) {
        return WorldGen::flat_custom(seed, palette, &parsed?);
    }
    if let Some(parsed) = mw_worldgen::parse_single_biome(preset) {
        return Ok(WorldGen::single_biome(seed, palette, parsed?));
    }
    match mw_voyage::capsule::Ship::of_preset(preset) {
        Some(ship) => (ship.world)(seed, palette),
        None => mw_worldgen::Vista::from_preset(preset)
            .map(|v| v.generator(seed, palette))
            .ok_or_else(|| format!("unsupported preset {preset}")),
    }
}
