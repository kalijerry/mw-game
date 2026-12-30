//! 主维度村落劫掠胜利结算：英雄增益与胜利序号一起写入村庄域。

use super::DOMAIN;
use crate::authority::handoff::Ledger;
use crate::authority::handoff_hook::Part;
use crate::authority::state::{AuthorityState, SimRequest};
use crate::authority::AuthorityService;
use crate::dimension::DimensionId;
use anyhow::{ensure, Context, Result};
use mw_combat::{village_hero_reward, wave_spec_for, RaidPhase, VillageRaidSnapshot};
use mw_journal::Handoff;
use mw_session::{Digest, OpId, PlayerId};
use mw_village::HeroBuff;
use std::sync::mpsc;

const RAID_TICK_MS: u64 = 50;

impl AuthorityService {
    /// 在模拟线程结算主维度一次真实劫掠胜利，持久化参战玩家的限时村落英雄折扣。
    ///
    /// 仅由可信宿主提交其权威胜利快照。宿主须按胜利结算顺序从 1 连续编号，并持久化
    /// 序号和原始环境模拟时刻 `victory_sim_ms`，重试时沿用这两个值。已结算序号返回
    /// `Ok(false)`，缺号返回错误；成功登记新序号返回 `Ok(true)`。
    pub fn settle_village_raid_victory(
        &self,
        victory_seq: u64,
        victory_sim_ms: u64,
        snapshot: VillageRaidSnapshot,
    ) -> Result<bool> {
        let (reply, result) = mpsc::channel();
        let job = Box::new(move |state: &mut AuthorityState| {
            let _ = reply.send(state.settle_village_raid(victory_seq, victory_sim_ms, &snapshot));
        });
        ensure!(
            self.queue.control(SimRequest::Stage(job)),
            "authority stopped"
        );
        result.recv().context("authority stopped")?
    }
}

impl AuthorityState {
    fn settle_village_raid(
        &mut self,
        victory_seq: u64,
        victory_sim_ms: u64,
        snapshot: &VillageRaidSnapshot,
    ) -> Result<bool> {
        ensure!(
            self.route.cur_dim == DimensionId::main(),
            "village raid rewards require the main dimension"
        );
        ensure!(victory_seq > 0, "invalid village raid victory sequence");
        let village = &self.wildlife.village;
        if victory_seq <= village.settled_hero_victory {
            return Ok(false);
        }
        ensure!(
            victory_seq == village.settled_hero_victory + 1,
            "missing earlier village raid victory"
        );
        snapshot.validate()?;
        let raid = snapshot.state;
        let total_enemies: u32 = (1..=raid.total_waves)
            .filter_map(|wave| wave_spec_for(raid.omen_level, wave))
            .map(|wave| wave.total_enemies())
            .sum();
        ensure!(
            raid.phase == RaidPhase::Victory
                && raid.current_wave == raid.total_waves
                && raid.total_kills == total_enemies
                && raid.elapsed_ticks < raid.timeout_ticks,
            "village raid has not been won"
        );
        let now = self.wildlife.environment().sim_ms();
        ensure!(
            victory_sim_ms <= now,
            "village raid victory is in the future"
        );
        let reward = village_hero_reward(raid.omen_level);
        let buff = HeroBuff {
            level: reward.level,
            until_ms: victory_sim_ms.saturating_add(reward.duration_ticks * RAID_TICK_MS),
        };

        let mut next = village.clone();
        if buff.until_ms > now {
            for player in &snapshot.participants {
                if player.participated_waves_mask == 0 {
                    continue;
                }
                // 晚到的旧战役不能缩短玩家已经持有的增益。
                let saved = next.heroes.entry(player.player_id).or_default();
                if (saved.until_ms, saved.level) < (buff.until_ms, buff.level) {
                    *saved = buff;
                }
            }
        }
        next.settled_hero_victory = victory_seq;
        next.rev = village
            .rev
            .checked_add(1)
            .context("village rev exhausted")?;
        let part = Part {
            name: DOMAIN.to_owned(),
            pre: village.rev,
            post: next.rev,
            stage: next.encode(),
        };
        let who = (
            PlayerId(0),
            OpId(victory_seq),
            self.world.now_ms(),
            Digest(0),
        );
        self.log_parts(Ledger::Server, who, Handoff::None, vec![part], &[])?;
        self.wildlife.village = next;
        Ok(true)
    }
}

#[cfg(test)]
mod tests;
