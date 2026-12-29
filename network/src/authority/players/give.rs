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
    let carry = Carry {
        health: s.health,
        air_ms: s.air_ms,
        diet: s.diet,
        base_rev: s.revision.max(1),
        dimension: s.dimension,
        at: s.at.into_iter().collect(),
        extra_rev: 0,
        bound_chest: s.bound_chest,
    };
    (core, carry)
}

pub(super) fn to_store(id: u64, core: &PlayerCore, carry: &Carry, rev: u64) -> PlayerState {
    PlayerState {
        player: PlayerId(id),
        // 读入时 insert 把本进程修订记为 1，所以存盘修订 = 分片修订 + 本进程修订 - 1。
        revision: carry.base_rev.max(1) + rev.saturating_sub(1) + carry.extra_rev,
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
    }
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

    /// 自上次落盘以来变化的玩家快照。
    pub(in super::super) fn dirty(&self) -> Vec<(PlayerState, u64)> {
        self.state
            .ids()
            .filter(|id| self.saved.get(id) != Some(&self.mark(*id)))
            .filter_map(|id| {
                let core = self.state.core(id)?;
                let carry = self.carry.get(&id)?;
                let rev = self.state.rev(id);
                Some((to_store(id, core, carry, rev), self.mark(id)))
            })
            .collect()
    }

    /// 落盘成功后登记已存修订。
    pub(in super::super) fn mark_saved(&mut self, saved: &[(PlayerState, u64)]) {
        for (s, rev) in saved {
            self.saved.insert(s.player.0, *rev);
        }
    }
}
