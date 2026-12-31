//! 当前游戏局的远处地表取样适配：核心实现位于 `mw-far-terrain`。

use crate::VoxelGame;
pub use mw_far_terrain::{FarTerrain, HamletClearings};
use mw_worldgen::versioning::DEFAULT_PRESET;
use mw_worldgen::FLAT_PRESET;

impl VoxelGame {
    /// 稳定标识主世界的自然地表取样，返回种子、生成器版本及超平坦标志。
    /// 未知生成器版本或缺少远端种子时，不能复用磁盘上的样本。
    pub fn far_terrain_cache_identity(&self) -> Option<(i64, u32, bool)> {
        self.far_terrain_identity()
            .filter(|&(_, version, _)| matches!(version, 1 | 2))
    }

    fn far_terrain_identity(&self) -> Option<(i64, u32, bool)> {
        if !self.active_dimension().is_main() {
            return None;
        }
        if let Some(edits) = &self.remote_edits {
            return edits.far;
        }
        let (version, preset) = self.generator();
        let flat = preset == FLAT_PRESET;
        ((preset == DEFAULT_PRESET || flat) && matches!(version, 1 | 2))
            .then(|| (self.seed(), version, flat))
    }

    /// 当前世界的远处地表。只有默认或超平坦预设的主世界给得出来，其余返回 `None`；
    /// 联机时还要服务端给了种子。
    pub fn far_terrain(&self) -> Option<FarTerrain> {
        let (seed, version, flat) = self.far_terrain_identity()?;
        FarTerrain::new(seed, flat, version)
    }
}
