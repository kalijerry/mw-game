//! 世界里机器上方的停工提示：附近哪些机器没在生产、属于哪一类。
//! 只有单机（本机跑工厂线）有数据；联机时服务端的原因在机器窗口里看。

use crate::game::VoxelGame;
use mw_player::cell_at;
use mw_world::BlockPos;

impl VoxelGame {
    /// 附近的产线自己动起来了，判法见 `Industry::line_running`。联机用服务端回的。
    pub fn line_running(&self) -> bool {
        if let Some(life) = &self.remote_life {
            return life.marks.running;
        }
        let at = cell_at(self.player().body.pos);
        let at = BlockPos::new(at.x, at.y, at.z);
        let factory = self.dim.simulation.state().factory.as_ref();
        factory.is_some_and(|f| f.industry.line_running(at))
    }
}
