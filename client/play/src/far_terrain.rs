//! 当前游戏局的远处地表取样适配：核心实现位于 `mw-far-terrain`。

use crate::VoxelGame;
pub use mw_far_terrain::{FarTerrain, HamletClearings};
use mw_worldgen::versioning::DEFAULT_PRESET;
use mw_worldgen::FLAT_PRESET;

impl VoxelGame {
    /// 仅在本机存档装配时绑定，不从网络接受文件名。
    pub fn bind_city_horizon(&mut self, dir: &std::path::Path) {
        let path = dir.join("city.horizon");
        self.city_horizon = path.is_file().then_some(path);
    }

    /// 仅主世界的本地视野使用城市轮廓。
    pub fn city_horizon(&self) -> Option<&std::path::Path> {
        self.city_horizon
            .as_deref()
            .filter(|_| self.active_dimension().is_main())
    }

    /// 稳定标识主世界的自然地表取样，返回种子、生成器版本及超平坦标志。
    /// 未知生成器版本或缺少远端种子时，不能复用磁盘上的样本。
    pub fn far_terrain_cache_identity(&self) -> Option<(i64, u32, bool)> {
        if self.city_horizon().is_some() {
            return None;
        }
        self.far_terrain_identity()
            .filter(|&(_, version, _)| matches!(version, 1 | 2))
    }

    /// 远端提供过地形快照时，摘要包含预设标识、版本和全部展开参数。
    pub fn far_landscape_digest(&self) -> Option<u64> {
        let (_, digest) = self.remote_edits.as_ref()?.landscape.as_ref()?;
        Some(*digest)
    }

    fn far_terrain_identity(&self) -> Option<(i64, u32, bool)> {
        if !self.active_dimension().is_main() {
            return None;
        }
        if let Some(edits) = &self.remote_edits {
            let far = edits.far?;
            if edits.landscape.is_some() && (far.2 || far.1 != 1) {
                return None;
            }
            return Some(far);
        }
        let (version, preset) = self.generator();
        let flat = preset == FLAT_PRESET;
        ((preset == DEFAULT_PRESET || flat) && matches!(version, 1 | 2))
            .then(|| (self.seed(), version, flat))
    }

    /// 当前主世界的远处地表。无法重建同一套地形定义时不显示远景。
    pub fn far_terrain(&self) -> Option<FarTerrain> {
        if self.city_horizon().is_some() {
            return FarTerrain::new(0, true, 1);
        }
        let (seed, version, flat) = self.far_terrain_identity()?;
        if let Some((definition, _)) = self
            .remote_edits
            .as_ref()
            .and_then(|e| e.landscape.as_ref())
        {
            return FarTerrain::mountains(seed, version, definition).ok();
        }
        FarTerrain::new(seed, flat, version)
    }
}
