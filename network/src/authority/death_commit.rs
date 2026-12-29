//! 伤害与死亡的提交：每一步先落交接日志，再提交世界里的唯一写者，最后提交玩家、容器与体征。
//!
//! 顺序与 `exec_act_commit` 一致：日志写失败则这一步什么都不改；世界提交（遗物箱的地形，或散落的掉落）
//! 失败则写作废标记，状态未变；其后玩家、容器、体征的提交对已核对的修订不可失败。
//! 第一步带体征写入与会话回执，失败整次拒绝、没有任何状态改变；之后只有散落时才有的后续步
//! （每种物品一步）失败只停下，没散的留在身上。回执字节由调用方在提交前给出，写进第一步的日志，
//! 重放后与崩溃前一致。

use super::death_query::DeathNotice;
use super::death_scatter::DEATH_WRITER;
use super::handoff::Ledger;
use super::state::AuthorityState;
use super::terrain::TERRAIN_ID;
use anyhow::{anyhow, bail, Context, Result};
use mw_coord::Coord;
use mw_journal::Handoff;
use mw_mod_containers::ContainersStage;
use mw_mod_diet::DietStage;
use mw_mod_drops::DROPS_ID;
use mw_mod_player::PlayerStage;
use mw_mod_vitals::{DamageSource, VitalsStage};
use mw_runtime::RawCmd;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{BlockId, ChunkPos};
mod commit_step;

/// 一次伤害推演的结果，等待提交：按序的若干步，第一步含体征写入。
pub(super) struct HurtPlan {
    pub(super) steps: Vec<Step>,
    pub(super) notice: Option<DeathNotice>,
    pub(super) died: bool,
    pub(super) hit_landed: bool,
    pub(super) taken: u32,
    pub(super) cause: DamageSource,
}

impl Default for HurtPlan {
    fn default() -> Self {
        Self {
            steps: Vec::new(),
            notice: None,
            died: false,
            hit_landed: false,
            taken: 0,
            cause: DamageSource::Other,
        }
    }
}

/// 受击附带的击退速度与攻击来源坐标（毫米）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct HurtImpact {
    pub(super) knockback_mm_s: [i32; 3],
    pub(super) from_mm: Option<[Coord; 3]>,
}

impl HurtPlan {
    /// 没有任何写入（创造模式免伤等）。
    pub(super) fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }
}

/// 一次可单独落日志、单独提交的写入。
pub(super) struct Step {
    pub(super) player: PlayerStage,
    pub(super) vitals: Option<(VitalsStage, Option<DeathNotice>)>,
    pub(super) diet: Option<DietStage>,
    pub(super) terrain: Vec<([Coord; 3], BlockId)>,
    pub(super) drops: Option<Vec<u8>>,
    pub(super) containers: ContainersStage,
    pub(super) handoff: Handoff,
}

impl Default for Step {
    fn default() -> Self {
        Self {
            player: PlayerStage::default(),
            vitals: None,
            diet: None,
            terrain: Vec::new(),
            drops: None,
            containers: ContainersStage::default(),
            handoff: Handoff::None,
        }
    }
}

/// 一次伤害的可观察结论，供调用方（命令、生物、坠落）使用。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hurt {
    /// 没有生效（创造模式免伤）。
    Ignored,
    /// 受伤但活着。
    Survived,
    /// 死亡并已办完遗物，附通知。
    Died(DeathNotice),
}

impl AuthorityState {
    /// 提交一份伤害计划。`who` 是日志记录的归属：玩家为受伤的玩家，`receipt` 空表示没有会话回执要重建。
    pub(super) fn commit_hurt(
        &mut self,
        plan: HurtPlan,
        who: (PlayerId, OpId, u64, Digest),
        ledger: Ledger,
        receipt: &[u8],
    ) -> Result<Hurt> {
        self.commit_hurt_with(plan, who, ledger, receipt, HurtImpact::default())
    }

    /// 同 [`Self::commit_hurt`]，在命中确实生效时记录同步受击事件并对存活玩家放行击退速度。
    pub(super) fn commit_hurt_with(
        &mut self,
        plan: HurtPlan,
        who: (PlayerId, OpId, u64, Digest),
        ledger: Ledger,
        receipt: &[u8],
        impact: HurtImpact,
    ) -> Result<Hurt> {
        let (notice, died, hit_landed, taken, cause) = (
            plan.notice,
            plan.died,
            plan.hit_landed,
            plan.taken,
            plan.cause,
        );
        let death_at = self.player_feet(who.0);
        let aboard = self.aboard(who.0);
        for (i, step) in plan.steps.into_iter().enumerate() {
            let done = self.commit_step(step, who, ledger, if i == 0 { receipt } else { &[] });
            match done {
                Ok(()) => {}
                Err(e) if i == 0 => return Err(e),
                // 后续步失败：已办完的不回滚，没散的物品留在身上，一件不丢。
                Err(e) => {
                    eprintln!("mw-network: death scatter stopped: {e:#}");
                    break;
                }
            }
        }
        self.board_relic(who.0, aboard, notice);
        if hit_landed {
            let kb = if died { [0; 3] } else { impact.knockback_mm_s };
            self.life
                .vitals
                .record_hurt(who.0 .0, cause, taken, kb, impact.from_mm);
            if !died && kb != [0; 3] {
                let now_ms = self.world.now_ms();
                self.presence.grant_knockback(who.0, now_ms, kb);
            }
        }
        if let (true, Some(at)) = (died, death_at) {
            let dim = self.route.dims.current(who.0).dim.as_str().to_owned();
            if let Some(w) = self.packs.waypoints.as_mut() {
                w.record_death(who.0 .0, &dim, at);
            }
            self.tools.cartography.record_death(who.0 .0, &dim, at);
        }
        if died {
            if self.server.srv_world.world_options.hardcore {
                self.server.srv_world.hardcore_fallen.insert(who.0 .0);
            }
            self.announce_death(who.0, cause);
            self.story.mainline.note_death();
            super::quest::advancements::record_death(self, who.0, cause);
            self.notify_players_changed();
        }
        if !hit_landed {
            return Ok(Hurt::Ignored);
        }
        Ok(match notice.filter(|_| died) {
            Some(n) => Hurt::Died(n),
            None => Hurt::Survived,
        })
    }

    /// 向其他在线玩家的聊天栏播报死讯。死者自己那行由客户端写（带坐标），这里不重复发。
    fn announce_death(&mut self, dead: PlayerId, cause: DamageSource) {
        if !self.server.srv_world.gamerules.show_death_messages {
            return;
        }
        let name = self.grants.display_name(dead);
        let name = name.unwrap_or_else(|| format!("玩家 #{}", dead.0));
        let text = format!("{name} {}", cause.cause());
        for other in self.online_players() {
            if other == dead.0 {
                continue;
            }
            if let Err(e) = self.online.chat.tell(PlayerId(other), text.clone()) {
                eprintln!("mw-network: death notice skipped: {e:#}");
            }
        }
    }
}
