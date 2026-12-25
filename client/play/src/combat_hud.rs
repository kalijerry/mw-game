//! 轻量战斗反馈 HUD 只读快照：受击方向弧、护盾充能、精英目标血条与试炼波次/首领进度。
//!
//! 启用 `combat` 特性时优先从战斗玩法包只读汇集护盾、波次/首领与通关摘要
//! （不依赖 `factory` 特性）；未装入战斗护盾且启用 `factory` 时回退谐盾护符状态。
//! 关闭 `combat` 特性时 [`VoxelGame::combat_hud_view`] 恒返 `None`，前端零绘制且不直接依赖 `mw-combat`。

use crate::game::VoxelGame;
use mw_player::Hit;

/// 精英目标只读快照（用于顶部居中精英血条）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EliteTargetView {
    /// 目标本地化显示名。
    pub name: String,
    /// 词缀短标识列表（如 `base:affix_sturdy`）。
    pub affixes: Vec<String>,
    /// 当前生命值。
    pub hp: u32,
    /// 最大生命值。
    pub max_hp: u32,
}

/// 试炼波次与首领阶段只读快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrialHudPhase {
    /// 准备阶段（倒计时毫秒）。
    Prep {
        /// 距首波开始的剩余游戏毫秒。
        remaining_ms: u64,
    },
    /// 波次进攻阶段（当前波、总波数、剩余毫秒）。
    Wave {
        /// 当前波序号（`1` 起算）。
        index: u32,
        /// 总波数。
        total: u32,
        /// 距下一波或首领降临的剩余游戏毫秒。
        remaining_ms: u64,
    },
    /// 首领阶段（当前阶段、生命、词缀与狂暴剩余毫秒）。
    Boss {
        /// 当前阶段（`1` 起算）。
        phase: u8,
        /// 当前生命值。
        hp: u32,
        /// 最大生命值。
        max_hp: u32,
        /// 词缀短标识列表。
        affixes: Vec<String>,
        /// 距狂暴超时的剩余游戏毫秒。
        enrage_remaining_ms: u64,
    },
}

/// 战斗试炼通关结算只读摘要（按 `run_id` 幂等触发弹窗）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CombatVictorySummary {
    /// 本次试炼场次编号。
    pub run_id: u64,
    /// 是否为当前存档首次通关。
    pub first_clear: bool,
    /// 通关游戏时刻（毫秒）。
    pub cleared_at_ms: u64,
    /// 累计击倒敌人数。
    pub kills: u64,
    /// 本场次奖励物品总件数。
    pub reward_items: u32,
}

/// 局内轻量战斗反馈 HUD 快照（无活跃战斗状态时整体为 `None`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CombatHudView {
    /// 受击方向相对方位角（弧度，`0` 为正前，正值向右）与衰减强度（`0.0..=1.0`）。
    pub hit_arc: Option<(f32, f32)>,
    /// `(当前护盾值, 护盾上限, 是否处于举盾态)`；未满、举盾或需松开时下发。
    pub shield: Option<(u32, u32, bool)>,
    /// 护盾耗尽后是否需要松开再举（供静音/灰度/大字号无障碍提示）。
    pub shield_needs_release: bool,
    /// 当前准星注视的精英敌怪目标。
    pub elite: Option<EliteTargetView>,
    /// 当前活跃的防线试炼波次或首领阶段。
    pub trial: Option<TrialHudPhase>,
}

/// 组装纯护盾快照元组（供纯 `combat` 模式与单元测试复用）。
#[cfg(any(feature = "combat", test))]
pub(crate) fn pack_shield_to_hud(
    cur: u32,
    max: u32,
    raised: bool,
    needs_release: bool,
) -> Option<((u32, u32, bool), bool)> {
    if max == 0 || (!raised && !needs_release && cur >= max) {
        return None;
    }
    Some(((cur, max, raised), needs_release))
}

impl VoxelGame {
    /// 读取本帧战斗反馈 HUD 快照。
    ///
    /// - `target`: 本帧主世界方块射线命中结果（用于限制瞄准生物的最远距离）。
    /// - `hit_arc`: 桌面表现层维护的受击方向弧 `(方位角弧度, 衰减强度)`。
    #[cfg(feature = "combat")]
    pub fn combat_hud_view(
        &self,
        target: Option<Hit>,
        hit_arc: Option<(f32, f32)>,
    ) -> Option<CombatHudView> {
        let hit_arc = hit_arc.filter(|(_, strength)| strength.is_finite() && *strength > 0.01);
        let now_ms = self.dim.simulation.now_ms();
        let packs = &self.dim.simulation.state().packs;

        let mut shield_needs_release = false;
        #[cfg_attr(not(feature = "factory"), allow(unused_mut))]
        let mut shield = packs
            .iter()
            .find_map(|pack| pack.combat_shield_status(crate::actions::LOCAL_PLAYER, now_ms))
            .and_then(|(cur, max, raised, needs_release)| {
                pack_shield_to_hud(cur, max, raised, needs_release)
            })
            .map(|(tuple, needs_release)| {
                shield_needs_release = needs_release;
                tuple
            });

        #[cfg(feature = "factory")]
        if shield.is_none() {
            shield = self.life.shield.as_ref().and_then(|s| {
                let (cur, max) = s.status(now_ms);
                (cur < max).then_some((cur, max, false))
            });
        }

        let trial = packs.iter().find_map(|pack| pack.combat_trial_hud(now_ms));

        let (eye, way) = self.gaze();
        let limit = target.map_or(self.player().cfg.reach, |h| h.distance);
        let elite = self
            .hit_actor(eye.to_array(), way.to_array(), limit)
            .and_then(|actor| {
                packs
                    .iter()
                    .find_map(|pack| pack.combat_elite_target(actor.id, &actor.kind_name))
            });

        if hit_arc.is_none() && shield.is_none() && elite.is_none() && trial.is_none() {
            return None;
        }
        Some(CombatHudView {
            hit_arc,
            shield,
            shield_needs_release,
            elite,
            trial,
        })
    }

    /// 读取已通关的战斗试炼结算摘要（未通关或关闭 `combat` 特性时为 `None`）。
    #[cfg(feature = "combat")]
    pub fn combat_victory_summary(&self) -> Option<CombatVictorySummary> {
        self.dim
            .simulation
            .state()
            .packs
            .iter()
            .find_map(|pack| pack.combat_victory_summary())
    }

    /// 关闭 `combat` 特性时固定返回 `None`，前端零绘制、零依赖。
    #[cfg(not(feature = "combat"))]
    pub fn combat_hud_view(
        &self,
        _target: Option<Hit>,
        _hit_arc: Option<(f32, f32)>,
    ) -> Option<CombatHudView> {
        None
    }

    /// 关闭 `combat` 特性时固定返回 `None`。
    #[cfg(not(feature = "combat"))]
    pub fn combat_victory_summary(&self) -> Option<CombatVictorySummary> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::pack_shield_to_hud;

    #[test]
    fn shield_visibility_decoupled_from_factory_covers_all_states() {
        // 满盾未举盾：隐藏。
        assert_eq!(pack_shield_to_hud(20, 20, false, false), None);
        // 举盾态即使满盾也显示。
        assert_eq!(
            pack_shield_to_hud(20, 20, true, false),
            Some(((20, 20, true), false))
        );
        // 受击充能中：显示。
        assert_eq!(
            pack_shield_to_hud(12, 20, false, false),
            Some(((12, 20, false), false))
        );
        // 耗尽需松开：显示并携带 needs_release 标志。
        assert_eq!(
            pack_shield_to_hud(0, 20, false, true),
            Some(((0, 20, false), true))
        );
        // 上限为 0：隐藏。
        assert_eq!(pack_shield_to_hud(0, 0, true, true), None);
    }
}
