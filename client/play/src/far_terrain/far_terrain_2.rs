//! 从 `far_terrain` 拆出：`far_terrain`。

use super::*;

impl VoxelGame {
    /// 当前世界的远处地表。只有默认或超平坦预设的主世界给得出来，其余返回 `None`；
    /// 联机时还要服务端给了种子。
    pub fn far_terrain(&self) -> Option<FarTerrain> {
        if let Some(edits) = &self.remote_edits {
            let (seed, version, flat) = edits.far.filter(|_| self.active_dimension().is_main())?;
            return FarTerrain::new(seed, flat, version);
        }
        let (version, preset) = self.generator();
        let flat = preset == FLAT_PRESET;
        let usual = (preset == DEFAULT_PRESET || flat) && matches!(version, 1 | 2);
        if !usual || !self.active_dimension().is_main() {
            return None;
        }
        FarTerrain::new(self.seed(), flat, version)
    }
}
