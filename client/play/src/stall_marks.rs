//! 机器上叠的提示：停工原因、手上在做的料，和产线是不是自己动起来了。
//!
//! 原因由服务端说了算（和机器动作同一条查询 `MWM1`），单机联机走同一条路。
//! 画成什么样由桌面客户端决定。

use crate::game::VoxelGame;
pub use mw_factory_host::Motion;
use mw_player::cell_at;
use mw_world::{BlockPos, BlockRegistry};

/// 只提示离玩家这么远（格）以内的机器。
pub const STALL_RADIUS: f64 = 48.;
/// 一次最多提示这么多台，近的优先。
const MOST: usize = 64;
/// 一次最多露这么多处料。
const MOST_MATERIALS: usize = 256;

/// 空着时不挂“缺料”箭头的方块：徒手喂料的小工位大多时候都空着，箭头只是挡视线。
const QUIET_WHEN_EMPTY: &[&str] = &["base:sieve"];

/// 一台停工机器的提示。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StallSign {
    /// 机器正上方的中点（机身顶面）。
    pub top: [f64; 3],
    pub why: Motion,
}

impl VoxelGame {
    /// 「看得见的生产」总开关：停工提示等新增画面一起开关。默认开，环境变量
    /// `MW_VISIBLE=0` 关掉，量性能时对比用。
    pub fn set_visible_production(&mut self, on: bool) {
        self.hide_production = !on;
    }

    pub fn visible_production(&self) -> bool {
        !self.hide_production
    }

    /// 附近停工的机器，从近到远。总开关关着时为空。
    pub fn stall_signs(&self) -> Vec<StallSign> {
        if self.hide_production {
            return Vec::new();
        }
        let eye = self.player().body.pos;
        let mut signs: Vec<(f64, StallSign)> = self
            .dim
            .rigs
            .stalled()
            .filter_map(|(pos, top, why)| {
                if why == Motion::Starved && self.quiet_when_empty(pos) {
                    return None;
                }
                let away = glam::DVec3::from_array(top).distance(eye);
                (away <= STALL_RADIUS).then_some((away, StallSign { top, why }))
            })
            .collect();
        signs.sort_by(|a, b| a.0.total_cmp(&b.0));
        signs.into_iter().take(MOST).map(|s| s.1).collect()
    }

    fn quiet_when_empty(&self, pos: BlockPos) -> bool {
        let block = self.block(pos);
        let name = block.and_then(|id| self.registry().def(id));
        name.is_some_and(|d| QUIET_WHEN_EMPTY.contains(&d.name.as_str()))
    }

    /// 附近机器料位上该露的料：位置和颜色。总开关关着时为空。
    pub fn materials(&self) -> Vec<([f64; 3], u32)> {
        if self.hide_production {
            return Vec::new();
        }
        let eye = self.player().body.pos;
        let factory = self.dim.simulation.state().factory.as_ref();
        let local = |pos| factory.map(|f| f.working_color(pos));
        let near =
            |(at, _): &([f64; 3], u32)| glam::DVec3::from_array(*at).distance(eye) <= STALL_RADIUS;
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
