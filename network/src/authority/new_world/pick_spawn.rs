//! 新建世界时按预设生成器计算出生点与保底记录。

use anyhow::{anyhow, Context, Result};
use mw_sandbox::opening::{NEAR_ORES, STARTER_ORES};
use mw_world::{BlockDef, BlockRegistry, Registry};
use mw_worldgen::guarantee::{GuaranteePreset, NearOre};
use mw_worldgen::versioning::DEFAULT_PRESET;
use mw_worldgen::{
    encode_overrides, find_preset_spawn, new_world_with, Palette, SerialDispatch, SpawnPreset,
    StarterOre, WorldGen, FLAT_PRESET, FLAT_SURFACE, SKYBLOCK_PRESET,
};

fn pick_preset_spawn(wg: &WorldGen) -> Result<([i64; 3], String)> {
    let spawn = find_preset_spawn(wg)
        .map_err(|e| anyhow!("no spawn point after {} candidates", e.candidates))?;
    Ok(([spawn.x, spawn.y, spawn.z], encode_overrides(&[])))
}

/// 按预设定出生点和要记下的保底方块。超平坦、固定地图和景观的出生点是固定的；
/// 自定义地形预设使用各自的真实生成器搜点。
pub(super) fn pick_spawn(
    seed: i64,
    preset: &str,
    landscape: Option<&mw_worldgen::landscape::Definition>,
) -> Result<([i64; 3], String)> {
    let mut scratch = Registry::new();
    let palette = Palette::register(&mut scratch).map_err(anyhow::Error::msg)?;
    if let Some(def) = landscape {
        let palette = palette
            .with_loose_layers(&mut scratch)
            .map_err(anyhow::Error::msg)?;
        for name in mw_hamlet::BLOCKS.into_iter().skip(1) {
            if scratch.lookup(name).is_none() {
                scratch
                    .register(BlockDef::solid(name, 1))
                    .map_err(anyhow::Error::msg)?;
            }
        }
        let wg = WorldGen::mountains(seed, palette, def).map_err(anyhow::Error::msg)?;
        let wg = mw_hamlet::dress(wg, preset, |n| scratch.lookup(n));
        return pick_preset_spawn(&wg);
    }
    let fixed = |y: i64| Ok(([0, y, 0], encode_overrides(&[])));
    match preset {
        FLAT_PRESET | mw_packs::expedition::EXPEDITION_PRESET | SKYBLOCK_PRESET => {
            return fixed(FLAT_SURFACE)
        }
        mw_worldgen::LARGE_BIOMES_PRESET => {
            return pick_preset_spawn(&WorldGen::large_biomes(seed, palette))
        }
        mw_worldgen::AMPLIFIED_PRESET => {
            return pick_preset_spawn(&WorldGen::amplified(seed, palette))
        }
        mw_worldgen::DEEP_CONTINUATION_PRESET => {
            return pick_preset_spawn(&WorldGen::deep_continuation(seed, palette))
        }
        DEFAULT_PRESET => {}
        other => {
            if let Some(parsed) = mw_worldgen::parse_flat_preset(other) {
                let layers = parsed.map_err(anyhow::Error::msg)?;
                return fixed(mw_worldgen::flat_surface_y(&layers));
            }
            if let Some(parsed) = mw_worldgen::parse_single_biome(other) {
                let biome = parsed.map_err(anyhow::Error::msg)?;
                return pick_preset_spawn(&WorldGen::single_biome(seed, palette, biome));
            }
            let vista = mw_worldgen::Vista::from_preset(other)
                .with_context(|| format!("unsupported preset {other}"))?;
            return fixed(vista.ground(0, 0));
        }
    }
    let near = NEAR_ORES.map(|(block, radius)| NearOre {
        block: block.to_owned(),
        radius,
    });
    let search = |near_ores| {
        new_world_with(
            seed,
            palette.clone(),
            &SpawnPreset::default(),
            &GuaranteePreset {
                near_ores,
                starter_ores: STARTER_ORES
                    .map(|(block, distance)| StarterOre {
                        block: block.to_owned(),
                        distance,
                    })
                    .to_vec(),
                starter_flora: true,
                ..GuaranteePreset::default()
            },
            1,
            &SerialDispatch,
        )
    };
    // 个别种子附近凑不齐这些矿，从表头起逐项放宽。
    let world = (1..=near.len())
        .fold(search(near.to_vec()), |found, skip| {
            found.or_else(|_| search(near[skip..].to_vec()))
        })
        .map_err(|e| anyhow!("no spawn point after {} candidates", e.candidates))?;
    let spawn = [world.spawn.x, world.spawn.y, world.spawn.z].map(i64::from);
    Ok((spawn, encode_overrides(&world.overrides)))
}
