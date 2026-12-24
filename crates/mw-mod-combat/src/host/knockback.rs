//! 击退冲量、受击无敌帧与服务端玩家攻速冷却的状态与推进（不入存档，仅依赖游戏时间）。
use mw_behavior::wet;
use mw_runtime::Coord;

use super::data::{weapon_damage, weapon_knockback, MOB_SPEC};
use super::driver::{CombatHost, Strike};
use super::ground::Ground;
use mw_combat::{
    blast_impulse, combine_knockback_vel, knockback_steps, melee_impulse, on_ground,
    step_knockback_body, KNOCKBACK_STEP_MS, KNOCKBACK_STUN_MS, MELEE_INVULN_MS,
    PLAYER_ATTACK_COOLDOWN_MS,
};
use mw_runtime::ActorPose;
use std::collections::{BTreeMap, BTreeSet};
mod apply_blast_impulse;

/// 单只生物的击退物理与硬直进度。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct KnockbackTrack {
    /// 最近一次已结算到的击退物理时刻（游戏毫秒）。
    pub at_ms: u64,
    /// AI 暂停主动移动的截止时刻（游戏毫秒）。
    pub stun_until_ms: u64,
}

/// 宿主持有的瞬态战斗反馈状态；`fork()` 时完整复制，不写入 `combat_state` 存档字节。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct KnockbackState {
    pub invuln_until: BTreeMap<u64, u64>,
    pub knocked: BTreeMap<u64, KnockbackTrack>,
    pub player_attack_at: BTreeMap<u64, u64>,
    pub swing_pace: BTreeMap<u64, super::cadence::Pace>,
}

/// 一次挥击的附带条件。
#[derive(Clone, Copy, Debug, Default)]
pub struct Swing {
    /// 是否在疾跑（击退更远）。
    pub sprinting: bool,
    /// 伤害加成百分比（菜肴增益），向上取整。
    pub bonus_percent: u32,
    /// 目标的受击无敌还剩这么久以内也算过了：联机请求会早到。
    pub early_ms: u64,
}

impl Swing {
    /// 按疾跑状态和加成百分比组一次挥击。
    pub fn new(sprinting: bool, bonus_percent: u32) -> Self {
        Self {
            sprinting,
            bonus_percent,
            early_ms: 0,
        }
    }

    /// 允许比受击无敌结束早 `early_ms`。
    pub fn early(self, early_ms: u64) -> Self {
        Self { early_ms, ..self }
    }
}

impl KnockbackState {
    pub(super) fn prune_gone(&mut self, live: &BTreeSet<u64>) {
        self.invuln_until.retain(|id, _| live.contains(id));
        self.knocked.retain(|id, _| live.contains(id));
    }
}

impl CombatHost {
    /// 离这名玩家上一次记下的挥击过了多少毫秒；还没打过是 `None`。
    pub fn since_player_attack(&self, now_ms: u64, player: u64) -> Option<u64> {
        let last = self.kb.player_attack_at.get(&player)?;
        Some(now_ms.saturating_sub(*last))
    }

    /// 玩家 `player` 在 `now_ms` 是否已过近战攻击冷却（[`PLAYER_ATTACK_COOLDOWN_MS`]）。
    pub fn player_can_attack(&self, now_ms: u64, player: u64) -> bool {
        self.kb
            .player_attack_at
            .get(&player)
            .is_none_or(|&last| now_ms >= last.saturating_add(PLAYER_ATTACK_COOLDOWN_MS))
    }

    /// 记录玩家 `player` 在 `now_ms` 完成了一次有效近战攻击。
    pub fn note_player_attack(&mut self, now_ms: u64, player: u64) {
        self.kb.player_attack_at.insert(player, now_ms);
    }

    /// 敌怪 `id` 在 `now_ms` 是否处于近战受击无敌窗口内。
    pub fn is_invulnerable(&self, now_ms: u64, id: u64) -> bool {
        self.kb
            .invuln_until
            .get(&id)
            .is_some_and(|&until| now_ms < until)
    }

    /// 敌怪 `id` 在 `now_ms` 是否仍处于击退硬直或滑行状态。
    pub fn is_knocked_back(&self, now_ms: u64, id: u64) -> bool {
        self.kb
            .knocked
            .get(&id)
            .is_some_and(|t| now_ms < t.stun_until_ms)
    }

    /// 查询敌怪 `id` 的击退抗性（千分比 `0..=1000`）。
    pub fn mob_resistance(&self, id: u64) -> u16 {
        self.view()
            .enemies
            .get(&id)
            .map_or(0, |e| self.sys.mob_table().knockback_resistance(&e.kind))
    }

    /// 一次近战挥击，没有伤害加成。
    pub fn melee_strike(
        &mut self,
        now_ms: u64,
        id: u64,
        pose: &ActorPose,
        held: Option<&str>,
        attacker_pos_mm: [Coord; 3],
        sprinting: bool,
    ) -> (Strike, Option<ActorPose>) {
        let swing = Swing {
            sprinting,
            bonus_percent: 0,
            early_ms: 0,
        };
        self.melee_strike_boosted(now_ms, id, pose, held, attacker_pos_mm, swing)
    }

    /// 玩家近战攻击敌怪：校验受击无敌帧、扣血并写入击退。
    /// 返回 `(打击结果, 击退后位姿)`；无敌中返回 `(Strike::Immune, None)`，不扣血不击退。
    pub fn melee_strike_boosted(
        &mut self,
        now_ms: u64,
        id: u64,
        pose: &ActorPose,
        held: Option<&str>,
        attacker_pos_mm: [Coord; 3],
        swing: Swing,
    ) -> (Strike, Option<ActorPose>) {
        let Swing {
            sprinting,
            bonus_percent,
            early_ms,
        } = swing;
        if self.is_invulnerable(now_ms.saturating_add(early_ms), id) {
            return (Strike::Immune, None);
        }
        let damage = (weapon_damage(held) * (100 + bonus_percent)).div_ceil(100);
        let strike = self.hurt(now_ms, id, pose, damage);
        match strike {
            Strike::Hit => {
                self.kb
                    .invuln_until
                    .insert(id, now_ms.saturating_add(MELEE_INVULN_MS));
                let res = self.mob_resistance(id);
                let impulse = melee_impulse(
                    attacker_pos_mm,
                    pose.pos_mm,
                    weapon_knockback(held),
                    sprinting,
                    res,
                );
                if impulse == [0, 0, 0] {
                    return (Strike::Hit, None);
                }
                self.kb.knocked.insert(
                    id,
                    KnockbackTrack {
                        at_ms: now_ms,
                        stun_until_ms: now_ms.saturating_add(KNOCKBACK_STUN_MS),
                    },
                );
                (
                    Strike::Hit,
                    Some(ActorPose {
                        vel_mm_s: impulse,
                        ..*pose
                    }),
                )
            }
            Strike::Killed { .. } => {
                self.kb.invuln_until.remove(&id);
                self.kb.knocked.remove(&id);
                (strike, None)
            }
            Strike::Void | Strike::Immune => (strike, None),
        }
    }
}
