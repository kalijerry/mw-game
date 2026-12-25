//! 排队情况上报，和身边区块的提早重取。
use super::{Queue, NEAR, NEAR_UNREADABLE};
use crate::flow::ChunkFlow;
use crate::worker::chunks::CooldownKind;
use mw_world::ChunkPos;
use std::time::Duration;

impl Queue {
    pub(in crate::worker::fetcher) fn report(&self, flow: &ChunkFlow) {
        flow.pending(self.wanted.len(), self.flying.len(), self.cooling.len());
    }

    /// 判断 `pos` 是否在当前或服务端中心附近的 `NEAR` 范围内。
    pub(in crate::worker::fetcher) fn is_near(&self, pos: ChunkPos) -> bool {
        self.center.or(self.server_center).is_some_and(|c| {
            let d = [pos.x - c.x, pos.y - c.y, pos.z - c.z].map(i64::from);
            d.iter().map(|v| v * v).sum::<i64>() <= NEAR
        })
    }

    /// 身边读不出的区块缩短冷却，其余原样。回流后按远近排队，自然排在前面。
    pub(in crate::worker::fetcher) fn sooner(
        &self,
        pos: ChunkPos,
        (wait, kind): (Duration, CooldownKind),
    ) -> (Duration, CooldownKind) {
        match kind {
            CooldownKind::Unreadable if self.is_near(pos) => (wait.min(NEAR_UNREADABLE), kind),
            _ => (wait, kind),
        }
    }
}
