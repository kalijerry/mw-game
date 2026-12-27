//! 控制台的停工信号：范围内有要人处理的停工时，控制台经信号口送出满强度，否则为零。
//!
//! 每秒查一次。只记控制台位置，读档后随区块流入重新认出，所以没有存档。

use crate::block_spots::BlockSpots;
use crate::site_signal::Ports;
use mw_mod_machine::Workshop;
use mw_mod_powerplant::{CONSOLE_BLOCK, STATION_RADIUS};
use mw_world::{BlockPos, BlockRegistry, World, WorldEvent};
use std::collections::BTreeMap;

/// 两次检查之间的游戏时间（毫秒）。
const PERIOD_MS: u64 = 1_000;
/// 有停工时送出的强度。
const ALARM: u8 = 15;
/// 六面全开。
const ALL: u8 = 0x3f;

#[derive(Default)]
pub(crate) struct ConsoleAlarm {
    spots: BlockSpots,
    levels: BTreeMap<BlockPos, u8>,
    due_ms: u64,
}

impl ConsoleAlarm {
    pub(crate) fn new(registry: &dyn BlockRegistry) -> Self {
        Self {
            spots: BlockSpots::new(registry.lookup(CONSOLE_BLOCK).into_iter().collect()),
            ..Self::default()
        }
    }

    pub(crate) fn apply(&mut self, world: &World, events: &[WorldEvent]) {
        if self.spots.apply(world, events) {
            let spots = &self.spots;
            self.levels.retain(|&p, _| spots.contains(p));
        }
    }

    /// 到点就重查每座控制台。
    pub(crate) fn refresh(&mut self, shop: &Workshop, now_ms: u64) {
        if now_ms < self.due_ms {
            return;
        }
        self.due_ms = now_ms.saturating_add(PERIOD_MS);
        for pos in self.spots.positions() {
            let view = shop.overview(pos, STATION_RADIUS, |_| true);
            let level = if view.needs_attention() { ALARM } else { 0 };
            self.levels.insert(pos, level);
        }
    }

    /// 把控制台登记成只出的信号端口。
    pub(crate) fn ports(&self, out: &mut Ports) {
        for (&pos, &level) in &self.levels {
            out.insert(pos, (ALL, 0, level));
        }
    }
}
