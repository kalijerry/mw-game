//! 从 `blast` 拆出：`blast_to`、`ignite_charges`、`set_blast_speed` 等。

use super::*;

impl VoxelGame {
    /// 点燃这些位置上的炸药，`fuse_ms` 游戏毫秒后起爆，返回新点着的个数。
    /// 不是炸药或已经点着的位置忽略。信号电路与管理工具走这里，一次可以传上万个。
    pub fn ignite_charges(&mut self, sites: &[[Coord; 3]], fuse_ms: u64) -> usize {
        let world = self.dim.streamer.world();
        let blast = &mut self.dim.physics.blast;
        blast.ignite(world, &self.registry, sites, fuse_ms)
    }

    /// 设定本维度连锁爆炸每秒往外传多少格，随存档保存。
    pub fn set_blast_speed(&mut self, cells_per_second: u16) {
        self.dim.physics.blast.state.set_speed(cells_per_second);
    }

    /// 覆盖联机或新版单机收到的附近引信列表（按先到期排序）。
    pub fn set_remote_fuses(&mut self, fuses: &[([Coord; 3], u64)]) {
        self.dim.physics.blast.remote_fuses.clear();
        self.dim.physics.blast.remote_fuses.extend_from_slice(fuses);
    }

    /// 换维或清空远端场景时丢弃旧维度的引信列表。
    pub(crate) fn clear_remote_fuses(&mut self) {
        self.dim.physics.blast.remote_fuses.clear();
    }

    /// 正在烧的引信里最先到头的 `most` 根：炸药的位置和还剩几游戏毫秒。
    /// 联机与新版单机显示服务端下发的引信列表，旧本地模式直接读本地爆炸状态。
    pub fn fuses(&self, most: usize) -> Vec<(CellVec, u64)> {
        if self.remote_edits.is_some() {
            return self
                .dim
                .physics
                .blast
                .remote_fuses
                .iter()
                .take(most)
                .map(|&(p, t)| (p.into(), t))
                .collect();
        }
        let soonest = self.dim.physics.blast.state.soonest();
        soonest.take(most).map(|(p, t)| (p.into(), t)).collect()
    }
}
