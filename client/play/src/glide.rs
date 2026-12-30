//! 气动滑翔翼客户端接线：胸甲槽检测、烟花火箭右键推进、尾迹/爆裂粒子事件与撞墙提示。

use crate::fx_events::FxEvent;
use crate::game::VoxelGame;
use crate::survival::Survival;
use mw_player::{FireworkBoost, FrameInput, WallImpact};
use mw_sandbox::glide::{is_usable_aero_glider, payload_of_stack, AERO_GLIDER_KEY};

/// 胸甲槽固定下标。
const CHEST_SLOT: usize = 1;

impl VoxelGame {
    /// 判断胸甲槽是否穿戴了未进入破损保护态的气动滑翔翼。
    pub(crate) fn has_usable_aero_glider(&self, survival: Option<&Survival<'_>>) -> bool {
        let Some(s) = survival else {
            return false;
        };
        let Some(stack) = s.inv.armor.get(CHEST_SLOT) else {
            return false;
        };
        is_usable_aero_glider(s.items, stack)
    }

    /// 胸甲槽物品键是否为气动滑翔翼（无论是否破损，供背负翼展模型显示）。
    pub(crate) fn wing_tile_from_armor(&self, chest: Option<&str>) -> Option<u16> {
        let key = chest?;
        let short = key.strip_prefix("base:").unwrap_or(key);
        (short == AERO_GLIDER_KEY)
            .then(|| self.armor_tile_of(key))
            .flatten()
    }

    /// 刷新穿戴效果并在滑翔中处理烟花火箭推进。
    pub(crate) fn wear_and_glide_effects(
        &mut self,
        input: &mut FrameInput,
        survival: Option<&Survival<'_>>,
        notes: &mut Vec<String>,
    ) {
        self.wear_effects(survival);
        self.tick_firework_boost(input, survival, notes);
    }

    /// 处理升降台、弹跳垫与滑翔撞墙动能冲击。
    pub(crate) fn tick_motion_events(
        &mut self,
        report: &mw_player::StepReport,
        notes: &mut Vec<String>,
    ) {
        self.tick_lift(report);
        self.notify_glide_impact(report.wall_impact, notes);
    }

    /// 滑翔中右键手持烟花火箭时触发喷射推进，并推送尾迹与爆裂粒子事件。
    pub(crate) fn tick_firework_boost(
        &mut self,
        input: &mut FrameInput,
        survival: Option<&Survival<'_>>,
        notes: &mut Vec<String>,
    ) {
        if let Some(active) = self.player.body.glide_boost {
            let at = self.player.body.pos + glam::DVec3::Y * 0.4;
            self.fx.push(FxEvent::FireworkTrail {
                at: at.to_array(),
                color: active.color,
            });
        }
        if !input.use_pressed || !self.player.body.gliding {
            return;
        }
        let Some(s) = survival else {
            return;
        };
        let Some(held) = s.inv.held() else {
            return;
        };
        let Some(payload) = payload_of_stack(s.items, held) else {
            return;
        };
        let color = payload.color.rgb_f32();
        let boost = FireworkBoost::from_tier(payload.flight, color);
        if self.player.body.set_glide_boost(boost) {
            let at = (self.player.body.pos + glam::DVec3::Y * 0.6).to_array();
            self.fx.push(FxEvent::FireworkTrail { at, color });
            self.fx.push(FxEvent::FireworkBurst {
                at,
                color,
                shape: payload.shape.index(),
                twinkle: payload.twinkle,
            });
            notes.push(format!("烟花火箭推进（{} 档）", payload.flight));
            input.use_pressed = false;
            input.use_held = false;
        }
    }

    /// 处理滑翔撞墙动能冲击提示（联机血量仍以服务端权威结算为准）。
    pub(crate) fn notify_glide_impact(
        &mut self,
        impact: Option<WallImpact>,
        notes: &mut Vec<String>,
    ) {
        if let Some(hit) = impact {
            let at = self.player.body.pos.to_array();
            self.fx.push(FxEvent::Hurt {
                at,
                amount: hit.damage,
                from: None,
            });
            notes.push(format!("滑翔撞击（-{}）", hit.damage));
        }
    }
}
