//! 从 `players` 拆出：`give`、`dirty`、`mark_saved` 等。

use super::*;

pub(super) fn from_store(s: PlayerState) -> (PlayerCore, Carry) {
    let core = PlayerCore {
        mode: match s.mode {
            StoreMode::Survival => Mode::Survival,
            StoreMode::Creative => Mode::Creative,
            StoreMode::Adventure => Mode::Adventure,
            StoreMode::Spectator => Mode::Spectator,
        },
        pose: Pose {
            pos: s.position,
            yaw: s.yaw,
            pitch: s.pitch,
        },
        respawn: s.respawn.map(|r| Respawn {
            pos: r.position,
            bed: r.bed,
        }),
        survival: s.survival,
        creative: s.creative,
        progress: s.progress,
    };
    let base_rev = s.revision.max(1);
    let base_journal_rev = s.journal_rev.unwrap_or(s.revision).max(1);
    let (stats, advancements) = Carry::decode_ledgers(&s.stats, &s.advancements);
    let carry = Carry {
        health: s.health,
        air_ms: s.air_ms,
        diet: s.diet,
        base_rev,
        base_journal_rev,
        dimension: s.dimension,
        at: s.at.into_iter().collect(),
        extra_rev: 0,
        bound_chest: s.bound_chest,
        ledger_rev: 0,
        stats,
        advancements,
        last_play_ms: None,
        last_play_flushed_ms: 0,
    };
    (core, carry)
}

pub(super) fn to_store(
    id: u64,
    core: &PlayerCore,
    carry: &Carry,
    rev: u64,
) -> Result<PlayerState, String> {
    let delta = rev.saturating_sub(1);
    // 分片修订含未进交接日志的统计/进度脏标以防 `shards.rs` 同修订异文冲突；
    // `journal_rev` 单独记录交接日志对应的稳定修订，保障崩溃重放不失配。
    let shard_rev = carry
        .base_rev
        .max(1)
        .saturating_add(delta)
        .saturating_add(carry.extra_rev)
        .saturating_add(carry.ledger_rev);
    let journal_rev = carry
        .base_journal_rev
        .max(1)
        .saturating_add(delta)
        .saturating_add(carry.extra_rev);
    let stats = carry.stats.encode_bytes()?;
    let advancements = carry.advancements.encode_bytes()?;
    Ok(PlayerState {
        player: PlayerId(id),
        revision: shard_rev,
        position: core.pose.pos,
        yaw: core.pose.yaw,
        pitch: core.pose.pitch,
        respawn: core.respawn.map(|r| StoreRespawn {
            position: r.pos,
            bed: r.bed,
        }),
        mode: match core.mode {
            Mode::Survival => StoreMode::Survival,
            Mode::Creative => StoreMode::Creative,
            Mode::Adventure => StoreMode::Adventure,
            Mode::Spectator => StoreMode::Spectator,
        },
        survival: core.survival.clone(),
        creative: core.creative.clone(),
        health: carry.health,
        air_ms: carry.air_ms,
        diet: carry.diet.clone(),
        dimension: if carry.dimension.is_empty() {
            mw_player_store::MAIN_DIMENSION.to_owned()
        } else {
            carry.dimension.clone()
        },
        at: carry.at.iter().map(|(k, v)| (k.clone(), *v)).collect(),
        progress: core.progress,
        bound_chest: carry.bound_chest.clone(),
        stats,
        advancements,
        journal_rev: (journal_rev != shard_rev).then_some(journal_rev),
    })
}

impl Players {
    #[cfg(test)]
    pub(in super::super) fn give(
        &mut self,
        player: PlayerId,
        item: &str,
        count: u32,
        now_ms: u64,
    ) -> Result<u64> {
        let stage = self.plan_give(player, item, count)?;
        Ok(self.commit_player(player, stage, now_ms))
    }

    /// 自上次落盘以来变化的玩家快照；编码越界或失败时显式报错，绝不覆盖为空字节。
    pub(in super::super) fn dirty(&self) -> Result<Vec<(PlayerState, u64)>, String> {
        let mut out = Vec::new();
        for id in self.state.ids() {
            let mark = self.mark(id);
            if self.saved.get(&id) == Some(&mark) {
                continue;
            }
            let (Some(core), Some(carry)) = (self.state.core(id), self.carry.get(&id)) else {
                continue;
            };
            let rev = self.state.rev(id);
            out.push((to_store(id, core, carry, rev)?, mark));
        }
        Ok(out)
    }

    /// 落盘成功后登记已存修订。
    pub(in super::super) fn mark_saved(&mut self, saved: &[(PlayerState, u64)]) {
        for (s, rev) in saved {
            self.saved.insert(s.player.0, *rev);
        }
    }
}
