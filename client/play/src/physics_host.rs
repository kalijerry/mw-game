//! 单机的物理宿主：流体、下落与支撑由 `mw-mod-voxel-sim` 独占，本文件只做接线。
//!
//! - 时间：钩子拿到的整数游戏毫秒区间直接交给 [`PhysicsState::advance`]（流体每 50 ms 一步，
//!   下落与支撑每 60 ms 一步，一次调度含补算至多 4 和 3 步，见 `simulation-hosts.md` 第 5 节），
//!   不再有 `f32` 累加器，帧率与卡顿不改变追到同一游戏时刻的结果。
//! - 写格子：拟议的格子变化 [`Proposed::sets`] 经地形域 [`mw_mod_terrain::commit`] 写进区块世界，
//!   碎掉的方块 [`Proposed::broke`] 走原有的掉落路径。
//! - 事件：玩家与别处的方块变化经 `notify_changed_many` 成批入队；物理自己写的格子在推进里已入队，
//!   下一帧回流的同一事件要跳过，否则按到达帧补一次会让队列随帧率不同。
//! - 存档：状态域 [`PHYSICS_DOMAIN`] 每个维度各存一份，与区块同一代提交。没有该域但有
//!   `runtime_local` 的是旧档，首个会话里每载入一个区块就按坐标并入一次（`adopt_chunks`）。
//! - 维度停放期间不推进；恢复活动时 [`PhysicsState::skip_to`] 跳过停放的那段，与此前一致。
//! - 载入存档时放弃欠下的步数（[`PhysicsState::drop_backlog`]），队列保留。

pub(crate) mod blast;
mod drops;

use blast::Blast;
use mw_mod_voxel_sim::PhysicsState;
mod observe;

/// 一个维度实例的物理状态。
pub(crate) struct Physics {
    state: PhysicsState,
    /// 引信与冲击波，和下落、流体同一个时钟。
    pub(crate) blast: Blast,
}

impl Physics {
    /// 空状态，时钟从 `now_ms` 起：新世界和没有存档目录的会话。
    pub(crate) fn fresh(now_ms: u64) -> Self {
        Self {
            state: PhysicsState::at(now_ms),
            blast: Blast::fresh(now_ms),
        }
    }

    pub(crate) fn state(&self) -> &PhysicsState {
        &self.state
    }

    pub(crate) fn set_gravity(&mut self, gravity: [f64; 3]) {
        self.state.set_gravity(gravity);
    }

    pub(crate) fn gravity(&self) -> [f64; 3] {
        self.state.gravity()
    }
}
