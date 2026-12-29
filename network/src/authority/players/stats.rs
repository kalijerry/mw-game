//! 玩家统计与进度里程碑账本的存取与脏标记辅助。

use super::{Carry, Players};
use mw_packs::quests::{AdvProgress, PlayerStats};
use mw_session::PlayerId;

impl Players {
    /// 只读访问指定玩家的进度里程碑账本。
    pub(in crate::authority) fn advancements(&self, player: PlayerId) -> AdvProgress {
        self.carry
            .get(&player.0)
            .map(|c| c.advancements.clone())
            .unwrap_or_default()
    }

    /// 只读访问指定玩家的行为统计账本。
    pub(in crate::authority) fn stats(&self, player: PlayerId) -> PlayerStats {
        self.carry
            .get(&player.0)
            .map(|c| c.stats.clone())
            .unwrap_or_default()
    }

    /// 可写修改玩家统计账本，并按需递增分片修订以触发安全边界落盘。
    pub(in crate::authority) fn with_stats_mut<R>(
        &mut self,
        player: PlayerId,
        mark_dirty: bool,
        f: impl FnOnce(&mut PlayerStats) -> R,
    ) -> Option<R> {
        let c = self.carry.get_mut(&player.0)?;
        let out = f(&mut c.stats);
        if mark_dirty {
            c.extra_rev = c.extra_rev.saturating_add(1);
        }
        Some(out)
    }

    /// 可写修改玩家进度里程碑账本；传入 `mark_dirty` 为真时递增分片修订。
    pub(in crate::authority) fn with_advancements_mut<R>(
        &mut self,
        player: PlayerId,
        mark_dirty: bool,
        f: impl FnOnce(&mut AdvProgress) -> R,
    ) -> Option<R> {
        let c = self.carry.get_mut(&player.0)?;
        let out = f(&mut c.advancements);
        if mark_dirty {
            c.extra_rev = c.extra_rev.saturating_add(1);
        }
        Some(out)
    }

    /// 记录一次游戏时间增量（纯游戏毫秒，零墙钟）；每累计 10 秒标记一次分片脏写。
    pub(in crate::authority) fn add_play_time(&mut self, player: PlayerId, world_ms: u64) {
        let Some(c) = self.carry.get_mut(&player.0) else {
            return;
        };
        if let Some(prev) = c.last_play_ms {
            let delta = world_ms.saturating_sub(prev);
            if delta > 0 {
                c.stats.add_play_time_ms(delta);
                if world_ms.saturating_sub(c.last_play_flushed_ms) >= 10_000 {
                    c.extra_rev = c.extra_rev.saturating_add(1);
                    c.last_play_flushed_ms = world_ms;
                }
            }
        } else {
            c.last_play_flushed_ms = world_ms;
        }
        c.last_play_ms = Some(world_ms);
    }

    /// 显式标记玩家统计/进度已变更（供测试及事务提交后调用）。
    pub(in crate::authority) fn mark_stats_dirty(&mut self, player: PlayerId) {
        if let Some(c) = self.carry.get_mut(&player.0) {
            c.extra_rev = c.extra_rev.saturating_add(1);
        }
    }
}

impl Carry {
    /// 安全解码分片中的统计与进度尾段；损坏字节记日志并回退为空默认避免阻塞登录。
    pub(super) fn decode_ledgers(stats_raw: &[u8], adv_raw: &[u8]) -> (PlayerStats, AdvProgress) {
        let stats = match PlayerStats::decode_bytes(stats_raw) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("mw-network: corrupt player stats ledger reset: {e}");
                PlayerStats::default()
            }
        };
        let adv = match AdvProgress::decode_bytes(adv_raw) {
            Ok(a) => a,
            Err(e) => {
                eprintln!("mw-network: corrupt player advancements ledger reset: {e}");
                AdvProgress::default()
            }
        };
        (stats, adv)
    }
}
