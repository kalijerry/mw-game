//! 轻量战斗反馈 HUD 只读快照：受击方向弧、护盾充能与精英目标血条。
//!
//! 启用 `combat` 特性时只读汇集护盾与瞄准精英目标状态；关闭 `combat` 特性时
//! [`VoxelGame::combat_hud_view`] 恒返 `None`，前端零绘制且不直接依赖 `mw-combat`。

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

/// 局内轻量战斗反馈 HUD 快照（无活跃战斗状态时整体为 `None`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CombatHudView {
    /// 受击方向相对方位角（弧度，`0` 为正前，正值向右）与衰减强度（`0.0..=1.0`）。
    pub hit_arc: Option<(f32, f32)>,
    /// `(当前护盾值, 护盾上限, 是否处于举盾态)`；仅未满或举盾时下发。
    pub shield: Option<(u32, u32, bool)>,
    /// 当前准星注视的精英敌怪目标。
    pub elite: Option<EliteTargetView>,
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
        #[cfg(feature = "factory")]
        let shield = self.life.shield.as_ref().and_then(|s| {
            let (cur, max) = s.status(self.dim.simulation.now_ms());
            (cur < max).then_some((cur, max, false))
        });
        #[cfg(not(feature = "factory"))]
        let shield: Option<(u32, u32, bool)> = None;

        let (eye, way) = self.gaze();
        let limit = target.map_or(self.player().cfg.reach, |h| h.distance);
        let elite = self
            .hit_actor(eye.as_vec3().to_array(), way.to_array(), limit)
            .and_then(|actor| {
                let packs = &self.dim.simulation.state().packs;
                packs
                    .iter()
                    .find_map(|pack| pack.combat_elite_target(actor.id, &actor.kind_name))
            });

        if hit_arc.is_none() && shield.is_none() && elite.is_none() {
            return None;
        }
        Some(CombatHudView {
            hit_arc,
            shield,
            elite,
        })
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
}
