//! 玩家统计与进度里程碑账本的存取与脏标记辅助。
//!
//! 统计与进度脏写仅递增 `ledger_rev`（计入分片修订以防 `shards.rs` 同修订异文），
//! 绝不改动 `extra_rev` / `stable_rev`，保障交接日志崩溃重放修订严格一致。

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

    /// 返回指定玩家历练发奖事务的当前修订号。
    pub(in crate::authority) fn advancement_reward_rev(&self, player: PlayerId) -> u64 {
        self.carry
            .get(&player.0)
            .map_or(0, |c| c.advancements.reward_rev)
    }

    /// 可写修改玩家统计账本，并按需递增 `ledger_rev` 以触发安全边界落盘。
    pub(in crate::authority) fn with_stats_mut<R>(
        &mut self,
        player: PlayerId,
        mark_dirty: bool,
        f: impl FnOnce(&mut PlayerStats) -> R,
    ) -> Option<R> {
        let c = self.carry.get_mut(&player.0)?;
        let out = f(&mut c.stats);
        if mark_dirty {
            c.ledger_rev = c.ledger_rev.saturating_add(1);
        }
        Some(out)
    }

    /// 可写修改玩家进度里程碑账本；传入 `mark_dirty` 为真时仅递增 `ledger_rev`。
    pub(in crate::authority) fn with_advancements_mut<R>(
        &mut self,
        player: PlayerId,
        mark_dirty: bool,
        f: impl FnOnce(&mut AdvProgress) -> R,
    ) -> Option<R> {
        let c = self.carry.get_mut(&player.0)?;
        let out = f(&mut c.advancements);
        if mark_dirty {
            c.ledger_rev = c.ledger_rev.saturating_add(1);
        }
        Some(out)
    }

    /// 应用已入账或正在重放的历练发奖事务结果（幂等写入 `rewarded` 与 `reward_rev`）。
    pub(in crate::authority) fn apply_advancement_reward(
        &mut self,
        player: PlayerId,
        post_rev: u64,
        ids: &[String],
    ) {
        if let Some(c) = self.carry.get_mut(&player.0) {
            for id in ids {
                c.advancements.mark_rewarded(id);
            }
            c.advancements.reward_rev = c.advancements.reward_rev.max(post_rev);
            c.ledger_rev = c.ledger_rev.saturating_add(1);
        }
    }

    /// 记录一次游戏时间增量（纯游戏毫秒，零墙钟）；每累计 10 秒递增 `ledger_rev`。
    pub(in crate::authority) fn add_play_time(&mut self, player: PlayerId, world_ms: u64) {
        let Some(c) = self.carry.get_mut(&player.0) else {
            return;
        };
        if let Some(prev) = c.last_play_ms {
            let delta = world_ms.saturating_sub(prev);
            if delta > 0 {
                c.stats.add_play_time_ms(delta);
                if world_ms.saturating_sub(c.last_play_flushed_ms) >= 10_000 {
                    c.ledger_rev = c.ledger_rev.saturating_add(1);
                    c.last_play_flushed_ms = world_ms;
                }
            }
        } else {
            c.last_play_flushed_ms = world_ms;
        }
        c.last_play_ms = Some(world_ms);
    }

    /// 显式标记玩家统计/进度已变更（仅递增 `ledger_rev`，不动 `stable_rev`）。
    pub(in crate::authority) fn mark_stats_dirty(&mut self, player: PlayerId) {
        if let Some(c) = self.carry.get_mut(&player.0) {
            c.ledger_rev = c.ledger_rev.saturating_add(1);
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
