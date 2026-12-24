//! 单机世界的加载票宿主接线：存读档、到期清理、出生区票配置与内部临时票接口。
//!
//! 只按整数游戏毫秒推进到期清理，不读取墙钟；游戏暂停时 `time.to` 不前进，
//! 临时票剩余时长不会流失。

use crate::dimension::DimensionInstance;
use crate::game::VoxelGame;
use mw_world::{LoadTickets, TicketBudget};

/// 单机默认本地玩家所有者编号。
pub const LOCAL_TICKET_OWNER: u64 = 1;

/// 维度持有的加载票与“是否尚未初始化出生区票”标记（避免重载存档时把已关闭的 `0` 重设为 `1`）。
#[derive(Clone, Debug)]
pub(crate) struct PlayTickets {
    pub(crate) inner: LoadTickets,
}

impl Default for PlayTickets {
    fn default() -> Self {
        Self {
            inner: LoadTickets::new(TicketBudget::default()),
        }
    }
}

impl DimensionInstance {
    /// 把当前维度的加载票区块并集同步到流式加载器与有效强制模拟集合（保留外部叠加项）。
    pub(crate) fn sync_ticket_sets(&mut self) {
        let forced = self.tickets.inner.forced_chunks();
        self.streamer.set_tickets(forced.iter().copied());
        if self.manual_forced_sim_chunks.is_empty() {
            if self.forced_sim_chunks != *forced {
                self.forced_sim_chunks.clone_from(forced);
            }
            return;
        }
        let mut next = forced.clone();
        next.extend(self.manual_forced_sim_chunks.iter().copied());
        if self.forced_sim_chunks != next {
            self.forced_sim_chunks = next;
        }
    }
}

impl VoxelGame {
    /// 当前维度的整数游戏毫秒时钟（供调用方计算临时票到期时刻）。
    pub fn sim_now_ms(&self) -> u64 {
        self.dim.simulation.now_ms()
    }

    /// 按当前整数游戏毫秒清理过期票据，并把并集推送到区块流式加载器与有效模拟集合。
    pub(crate) fn sync_load_tickets(&mut self, now_ms: u64) {
        let _ = self.dim.tickets.inner.expire(now_ms);
        self.dim.sync_ticket_sets();
    }
}
