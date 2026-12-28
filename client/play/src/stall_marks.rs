//! 机器上叠的画面：手上在做的料，和产线是不是自己动起来了。
//!
//! 原因由服务端说了算（和机器动作同一条查询 `MWM1`），单机联机走同一条路。
//! 画成什么样由桌面客户端决定。

use crate::game::VoxelGame;
pub use mw_factory_host::Motion;
use mw_player::cell_at;
use mw_world::BlockPos;

/// 只露离玩家这么远（格）以内的料。
pub const MATERIAL_RADIUS: f64 = 48.;
/// 一次最多露这么多处料。
const MOST_MATERIALS: usize = 256;

impl VoxelGame {
    /// 「看得见的生产」总开关：露料等新增画面一起开关。默认开，环境变量
    /// `MW_VISIBLE=0` 关掉，量性能时对比用。
    pub fn set_visible_production(&mut self, on: bool) {
        self.hide_production = !on;
    }

    pub fn visible_production(&self) -> bool {
        !self.hide_production
    }

    /// 附近机器料位上该露的料：位置和颜色。总开关关着时为空。
    pub fn materials(&self) -> Vec<([f64; 3], u32)> {
        if self.hide_production {
            return Vec::new();
        }
        let eye = self.player().body.pos;
        let factory = self.dim.simulation.state().factory.as_ref();
        let local = |pos| factory.map(|f| f.working_color(pos));
        let near = |(at, _): &([f64; 3], u32)| {
            glam::DVec3::from_array(*at).distance(eye) <= MATERIAL_RADIUS
        };
        let all = self.dim.rigs.materials(local).filter(near);
        all.take(MOST_MATERIALS).collect()
    }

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
