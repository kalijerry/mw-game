//! 世界生成器 v1/v2 分流装配与防重复挂载辅助函数。
//!
//! - `v1 / standard` 保持历史阶段顺序与逐格散列不变；
//! - `v2 / standard` 默认接通 [`LateCaveStage`] 与 [`LateTerrainStage`]（依赖 `Palette::late`），
//!   并标记版本为 [`GENERATOR_VERSION`] 供地貌省、地质域、入口契约与远景包络分流使用；
//! - 外部扩展包（如 `mw-mod-worldext`）可通过 [`insert_stage_once`] 避免重复挂载同名阶段。

use crate::cave_flora::CaveFloraStage;
use crate::caves::CaveStage;
use crate::climate::LatticeClimate;
use crate::columns::ColumnCache;
use crate::decor_stage::DecorStage;
use crate::generator::{Stage, WorldGen};
use crate::hash::{GENERATOR_VERSION, LEGACY_GENERATOR_VERSION};
use crate::late_caves::LateCaveStage;
use crate::late_terrain::LateTerrainStage;
use crate::ores::ScatteredDeposits;
use crate::palette::Palette;
use crate::rare_ore::RareOreStage;
use crate::scatter::ScatterStage;
use crate::specialty::SpecialtyStage;
use crate::stages::{OreStage, TerrainStage};
use crate::terrain::LayeredTerrain;
use crate::trees::TreeStage;

/// 构造逐格兼容的 `v1 / standard` 世界生成器。
pub fn build_standard_v1(seed: i64, palette: Palette) -> WorldGen {
    let deposits = ScatteredDeposits::native_default(&palette);
    WorldGen {
        seed,
        palette,
        height: Box::new(LayeredTerrain::default()),
        climate: Box::new(LatticeClimate::default()),
        deposits: Box::new(deposits),
        stages: vec![
            Box::new(TerrainStage),
            Box::new(CaveStage::default()),
            Box::new(crate::lava::LavaStage),
            Box::new(OreStage),
            Box::new(ScatterStage::default()),
            Box::new(RareOreStage::default()),
            Box::new(TreeStage),
            Box::new(crate::fluid_markers::FluidMarkerStage),
            Box::new(DecorStage),
            Box::new(CaveFloraStage::default()),
            Box::new(SpecialtyStage),
            Box::new(crate::support::SupportStage),
        ],
        columns: ColumnCache::for_version(LEGACY_GENERATOR_VERSION),
    }
}

/// 构造默认接通 [`LateCaveStage`] 与 [`LateTerrainStage`] 的 `v2 / standard` 世界生成器。
pub fn build_standard_v2(seed: i64, palette: Palette) -> WorldGen {
    let late = palette.late;
    let mut gen = build_standard_v1(seed, palette);
    gen.columns = ColumnCache::for_version(GENERATOR_VERSION);
    if let Some(blocks) = late {
        insert_stage_once(&mut gen, "lava", Box::new(LateCaveStage::new(blocks)));
        insert_stage_once(
            &mut gen,
            "cave-flora",
            Box::new(LateTerrainStage::new(blocks)),
        );
    }
    gen
}

/// 若生成流程中尚不存在同名阶段，则在 `after` 之后插入并返回 `true`；否则跳过并返回 `false`。
pub fn insert_stage_once(gen: &mut WorldGen, after: &str, stage: Box<dyn Stage>) -> bool {
    if gen.stages.iter().any(|s| s.name() == stage.name()) {
        return false;
    }
    gen.insert_after(after, stage);
    true
}

/// 按显式版本号构造标准世界生成器，未知版本直接报错而不回退。
pub fn build_by_version(version: u32, seed: i64, palette: Palette) -> Result<WorldGen, String> {
    match version {
        LEGACY_GENERATOR_VERSION => Ok(build_standard_v1(seed, palette)),
        GENERATOR_VERSION => Ok(build_standard_v2(seed, palette)),
        _ => Err(format!("不支持的世界生成器版本: {version}")),
    }
}
