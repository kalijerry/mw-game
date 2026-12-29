//! 从 `glide` 拆出：`Body` 的张翼切换与滑翔物理步进。

use super::{can_toggle_glide, step_aero_glide, wall_impact_damage, FireworkBoost, WallImpact};
use crate::body::{Body, StepReport};
use crate::climb;
use crate::collide::{supported, sweep};
use crate::config::PlayerConfig;
use crate::input::MoveInput;
use crate::movement::{move_horizontal, stride};
use crate::voxel::VoxelView;

impl Body {
    /// 触发或续期烟花火箭推进。未在滑翔时忽略。
    pub fn set_glide_boost(&mut self, boost: FireworkBoost) -> bool {
        if !self.gliding {
            return false;
        }
        self.glide_boost = Some(boost);
        true
    }

    /// 立即收翼并清除火箭推进。
    pub fn stop_gliding(&mut self) {
        self.gliding = false;
        self.glide_boost = None;
    }

    /// 空中二次按跳切换张翼/收翼；不满足条件或失去翼装时自动收翼。
    pub(crate) fn update_glide_toggle(
        &mut self,
        c: &PlayerConfig,
        i: &MoveInput,
        airborne: bool,
        pressed: bool,
        ladder: bool,
        rep: &mut StepReport,
    ) {
        if !c.aero_glide || self.on_ground || self.in_liquid || ladder || self.can_fly {
            if self.gliding {
                self.stop_gliding();
                rep.glide_toggled = Some(false);
            }
            return;
        }
        if pressed && can_toggle_glide(airborne, false, false, false, true) && !i.sneak {
            self.gliding = !self.gliding;
            if self.gliding {
                self.crouching = false;
                self.prone = true;
            } else {
                self.glide_boost = None;
            }
            rep.glide_toggled = Some(self.gliding);
        }
    }

    /// 执行一步气动滑翔移动、碰撞与撞墙伤害判定。
    pub(crate) fn glide_step<V: VoxelView + ?Sized>(
        &mut self,
        v: &V,
        c: &PlayerConfig,
        yaw: f32,
        pitch: f32,
        dt: f32,
        rep: &mut StepReport,
    ) {
        self.crouching = false;
        self.prone = true;
        self.vel = step_aero_glide(
            self.vel,
            yaw,
            pitch,
            &c.glide_cfg,
            self.glide_boost.as_mut(),
            dt,
        );
        if self.glide_boost.is_some_and(|b| b.remaining_s <= 0.0) {
            self.glide_boost = None;
        }
        let speed_before = self.vel.length();
        let dy = self.vel.y * dt;
        let ay = sweep(v, &self.aabb(c), 1, f64::from(dy));
        self.pos.y += ay;
        let mut hit_axis: Option<u8> = None;
        if (ay - f64::from(dy)).abs() > 1e-6 {
            hit_axis = Some(1);
            self.vel.y = 0.0;
        }
        let h = c.height_of(crate::Posture::Prone);
        let d = stride(v, self.pos, self.vel, dt);
        let (res, _) = move_horizontal(v, c, self.pos, h, d, false, false);
        self.pos = res.pos;
        if res.blocked[0] {
            self.vel.x = 0.0;
            hit_axis = Some(0);
        }
        if res.blocked[1] {
            self.vel.z = 0.0;
            hit_axis = Some(2);
        }
        if let Some(axis) = hit_axis {
            let speed_after = self.vel.length();
            let dmg = wall_impact_damage(speed_before, speed_after, &c.glide_cfg);
            if dmg > 0 {
                rep.wall_impact = Some(WallImpact {
                    speed_drop: (speed_before - speed_after).max(0.0),
                    damage: dmg,
                    axis,
                });
            }
        }
        self.on_ground = supported(v, &self.aabb(c), 0.003);
        let ladder = climb::ladder_at(v, &self.aabb(c));
        if self.on_ground || self.in_liquid || ladder {
            self.stop_gliding();
            rep.glide_toggled = Some(false);
        }
        self.apex_y = self.pos.y;
        let eye = c.eye_of(self.posture());
        self.eye_height = crate::body_report::toward_f(self.eye_height, eye, c.eye_speed * dt);
        let boost_fov = ((self.vel.length() - 8.0) / 24.0).clamp(0.0, 1.0);
        self.fov_boost = crate::body_report::toward_f(self.fov_boost, boost_fov, c.fov_rate * dt);
    }
}
