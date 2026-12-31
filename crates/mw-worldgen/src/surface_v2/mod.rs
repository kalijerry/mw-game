//! 版本化地表生物群系扩展预设（`version = 2` / `surface_biomes_v2`）。
//!
//! 本模块在不修改既有 18 个 `v1` [`crate::biome::Biome`]、[`crate::climate::BIOME_TABLE`]
//! 与 [`crate::Palette::register`] 的前提下，通过独立阶段挂载 17 个新增地表群系、
//! 可选新方块表（缺失时零恐慌回退至基础调色板）以及对应的确定性装饰与规则契约。
//! 全部散列与噪声显式绑定 [`SURFACE_BIOME_VERSION`] 并占用预留盐段 `0xF40..=0xF7F`，
//! 不触碰 `vein_*.rs` 工业矿脉分布算法。

pub mod blocks;
pub mod blocks_slot;
pub mod catalog;
mod catalog_sample;
pub mod features;
mod features_grove;
mod ground_detail;
pub mod rules;
pub mod stage_decor;
pub mod stage_terrain;

pub use blocks::{
    lookup_surface_blocks_v2, register_surface_blocks_v2, SurfaceBlockFallback, SurfaceBlockSpec,
    SurfaceBlocksV2, SURFACE_BLOCK_SPECS,
};
pub use catalog::{
    chunk_surface_biomes_v2, chunk_water_tones_v2, sample_surface_biome, surface_vista_sample,
    SurfaceBiome,
};
pub use rules::{
    bounce_fungus_grow, bounce_velocity_mm_s, can_spawn_hostile_in, eyebloom_phase_at,
    pale_guard_is_frozen, should_spawn_pale_guard, BounceFungusSize, EyebloomPhase,
    PaleHeartBinding, PetalKind, PALE_HEART_DROPS,
};
pub use stage_decor::SurfaceDecorStageV2;
pub use stage_terrain::{FilteredV1TreeStage, SurfaceBiomeStageV2};

use crate::generator::WorldGen;
use crate::palette::Palette;
use crate::versioning::{GeneratorCatalog, GeneratorPin};

/// 新地表群系预设使用的生成器版本号。
pub const SURFACE_BIOME_VERSION: u32 = 2;

/// 新地表群系版本化预设名称。
pub const SURFACE_BIOME_PRESET: &str = "surface_biomes_v2";

/// 地表群系地形覆写阶段名称。
pub const SURFACE_BIOME_STAGE_NAME: &str = "surface-biomes-v2";

/// 地表群系氛围与生态结构阶段名称。
pub const SURFACE_DECOR_STAGE_NAME: &str = "surface-decor-v2";

/// 返回默认钉选参数 `(version = 2, preset = "surface_biomes_v2")`。
pub fn surface_biomes_v2_pin() -> GeneratorPin {
    GeneratorPin::new(SURFACE_BIOME_VERSION, SURFACE_BIOME_PRESET)
        .expect("surface biomes v2 pin constants are valid")
}

/// 构造挂载了 `surface-biomes-v2` 与 `surface-decor-v2` 的世界生成器。
///
/// 在 `WorldGen::standard` 阶段表上于 `terrain` 之后插入地表覆写阶段、
/// 用 [`FilteredV1TreeStage`] 过滤不适配新群系的旧树，并于 `decor` 之后插入群系自然细节阶段，
/// 不改动旧版 `v1` 生成路径与矿脉阶段。
pub fn surface_biomes_v2(seed: i64, palette: Palette, blocks: SurfaceBlocksV2) -> WorldGen {
    let mut gen = WorldGen::standard(seed, palette);
    gen.insert_after("terrain", Box::new(SurfaceBiomeStageV2::new(blocks)));
    if let Some(idx) = gen.stages.iter().position(|s| s.name() == "trees") {
        gen.stages[idx] = Box::new(FilteredV1TreeStage);
    }
    gen.insert_after("decor", Box::new(SurfaceDecorStageV2::new(blocks)));
    gen
}

/// 纯底座默认入口：所有可选方块槽位保持 `None`，自动回退至基础 [`Palette`]。
pub fn surface_biomes_v2_default(seed: i64, palette: Palette) -> WorldGen {
    surface_biomes_v2(seed, palette, SurfaceBlocksV2::default())
}

/// 按预设名称构建 `v2` 地表群系生成器；遇到未知预设时返回错误而不回退。
pub fn build_surface_v2(
    seed: i64,
    preset: &str,
    palette: Palette,
    blocks: SurfaceBlocksV2,
) -> Result<WorldGen, String> {
    if preset != SURFACE_BIOME_PRESET {
        return Err(format!("不支持的地表群系 v2 预设: {preset}"));
    }
    Ok(surface_biomes_v2(seed, palette, blocks))
}

/// 判断生成器是否已挂载全部两个 `surface_v2` 阶段。
pub fn has_surface_biomes_v2(gen: &WorldGen) -> bool {
    let names = gen.stage_names();
    names.contains(&SURFACE_BIOME_STAGE_NAME) && names.contains(&SURFACE_DECOR_STAGE_NAME)
}

/// 向 [`GeneratorCatalog`] 注册 `version = 2` 地表群系工厂（调用方负责预留版本号）。
pub fn register_surface_v2_catalog(
    catalog: &mut GeneratorCatalog<WorldGen>,
    palette: Palette,
    blocks: SurfaceBlocksV2,
) -> Result<(), String> {
    catalog.register(SURFACE_BIOME_VERSION, move |seed, preset| {
        build_surface_v2(seed, preset, palette.clone(), blocks)
    })
}
