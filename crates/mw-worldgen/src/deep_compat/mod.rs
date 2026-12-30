//! 实验性深层兼容续生成地形预设 `deep_continuation`。
//!
//! 本模块采用完全独立的纯整数 Q12 定点噪声实现，仅对齐宏观互操作尺度
//! （高度段 `Y = -64..=319`、海平面 `62`、底部基岩与 `Y = 0` 附近岩层向深层岩过渡），
//! 不对任何第三方实现做同种子地形复刻，也不修改既有 v1/v2 生成流程。

pub mod height;
pub mod terrain;
pub mod underground;

pub use height::{DeepCompatClimate, DeepCompatHeight, MAX_Y, MIN_Y, Q12, SEA_LEVEL};
pub use terrain::DeepCompatTerrainStage;
pub use underground::{DeepCompatUndergroundStage, DEEP_LAVA_LEVEL};

use crate::generator::WorldGen;
use crate::ores::ScatteredDeposits;
use crate::palette::Palette;

/// 存档里钉选深层兼容续生成地形预设的名称。
pub const DEEP_CONTINUATION_PRESET: &str = "deep_continuation";

impl WorldGen {
    /// 深层兼容续生成地形预设（宏观高度 `Y = -64..=319`、海平面 `62`）。
    ///
    /// 该预设为洁净室原创实现，独立于既有 v1/v2 默认流程，不改变既有世界摘要。
    pub fn deep_continuation(seed: i64, palette: Palette) -> Self {
        let deposits = ScatteredDeposits::native_default(&palette);
        WorldGen {
            seed,
            palette,
            height: Box::new(DeepCompatHeight),
            climate: Box::new(DeepCompatClimate),
            deposits: Box::new(deposits),
            stages: vec![
                Box::new(DeepCompatTerrainStage),
                Box::new(DeepCompatUndergroundStage),
            ],
            columns: Default::default(),
        }
    }
}

#[cfg(test)]
mod tests;
