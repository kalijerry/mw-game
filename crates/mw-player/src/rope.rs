//! 把单边绳索接到玩家身体。锚点与身体都用外层坐标，受力点取脚底中心。

use crate::collide::{supported, sweep};
use crate::{Body, CellVec, Landing, Medium, MoveInput, PlayerConfig, StepReport, VoxelView};
use glam::{DVec3, Vec3};
use mw_physics::pendulum::{self, RopeInput, MIN_LENGTH, REEL_SPEED};
use mw_physics::{InertialState, FIXED_DT};

mod snapshot;

/// 固定端的身份。重新读档时重新查询实物，不缓存旧姿态。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RopeAnchor {
    /// 静止世界实心格的中心。
    Cell(CellVec),
    /// 附着空间的格子坐标，可带小数。
    Space {
        /// 宿主的持久空间编号。
        key: u32,
        /// 空间内局部格子位置。
        local: DVec3,
    },
}

impl RopeAnchor {
    fn samples<V: VoxelView + ?Sized>(self, view: &V, tick: u64) -> Option<[InertialState; 2]> {
        match self {
            Self::Cell(cell) if view.in_bounds(cell) && view.medium(cell) == Medium::Solid => {
                let pos = (cell.as_dvec3() + DVec3::splat(0.5)).to_array();
                Some([InertialState { pos, vel: [0.0; 3] }; 2])
            }
            Self::Space { key, local } if local.is_finite() => view.rope_anchors(key, local, tick),
            _ => None,
        }
    }
}

/// 当前绳索。物理步序号随绳索快照持久化，供宿主查相邻的权威姿态。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rope {
    /// 固定端。
    pub anchor: RopeAnchor,
    /// 当前绳长（格）。
    pub length: f64,
    /// 物理步序号。
    pub tick: u64,
    /// 上一步是否触及绳长上限。
    pub taut: bool,
}

// 水平最远处双精度相邻值约差 0.000015 格。
const SKIN: f64 = 0.00002;
// 限制每步每轴扫掠跨度，快照与物理步使用同一上限。
const MAX_TRAVEL: f64 = 4.0;

fn valid_velocity(vel: Vec3) -> bool {
    vel.is_finite() && vel.abs().max_element() <= (MAX_TRAVEL / FIXED_DT) as f32
}

impl Body {
    /// 从当前外层位置挂绳。绳不够长、锚点不存在或不在外层坐标中时拒绝。
    /// 此后按 120 Hz 调用 [`Body::step`] 或 [`crate::Player::update`]，方向键驱动摆荡，
    /// 跳跃收绳，潜行放绳。切换坐标系、飞行、传送或锚点失效时自动解绳。
    pub fn attach_rope<V: VoxelView + ?Sized>(
        &mut self,
        view: &V,
        anchor: RopeAnchor,
        length: f64,
        tick: u64,
    ) -> bool {
        if !length.is_finite()
            || length < MIN_LENGTH
            || tick == u64::MAX
            || self.flying
            || !valid_velocity(self.vel)
            || view.bend().is_some()
        {
            return false;
        }
        let Some([start, _]) = anchor.samples(view, tick) else {
            return false;
        };
        let distance = self.pos.distance(DVec3::from(start.pos));
        if !distance.is_finite() || distance > length + SKIN {
            return false;
        }
        self.reset_rope_motion();
        self.rope = Some(Rope {
            anchor,
            length,
            tick,
            taut: distance >= length - SKIN,
        });
        true
    }

    /// 查看绳索状态。
    pub fn rope(&self) -> Option<Rope> {
        self.rope
    }

    /// 解绳，不改变位置或世界线速度。
    pub fn release_rope(&mut self) {
        self.rope = None;
    }

    /// 在正常移动前取得本步的运动权。解绳后交还给正常移动路径。
    pub(crate) fn swing<V: VoxelView + ?Sized>(
        &mut self,
        view: &V,
        cfg: &PlayerConfig,
        wish: Vec3,
        input: &MoveInput,
        dt: f32,
        report: &mut StepReport,
    ) -> bool {
        let Some(mut rope) = self.rope.take() else {
            return false;
        };
        if dt != FIXED_DT as f32 || view.bend().is_some() || rope.tick == u64::MAX {
            return false;
        }
        let Some(anchors) = rope.anchor.samples(view, rope.tick) else {
            return false;
        };
        let body = InertialState {
            pos: self.pos.to_array(),
            vel: self.vel.as_dvec3().to_array(),
        };
        let control = RopeInput {
            reel: (f64::from(input.sneak) - f64::from(input.jump)) * REEL_SPEED,
            drive: (wish * cfg.air_accel).as_dvec3().to_array(),
            damping: f64::from(cfg.air_drag) * 0.04,
        };
        let g = (view.down() * cfg.gravity).as_dvec3().to_array();
        let Some(step) = pendulum::step(body, anchors, rope.length, g, control) else {
            return false;
        };
        let delta = DVec3::from(step.body.pos) - self.pos;
        let mut vel = DVec3::from(step.body.vel).as_vec3();
        // 锚点瞬移或损坏的快照不能触发跨世界扫掠。
        if !delta.is_finite() || delta.abs().max_element() > MAX_TRAVEL || !valid_velocity(vel) {
            return false;
        }

        let mut bounds = self.aabb(cfg);
        let mut moved = DVec3::ZERO;
        let mut blocked = false;
        let mut landed = false;
        for axis in [1, 0, 2] {
            let allowed = sweep(view, &bounds, axis, delta[axis]);
            moved[axis] = allowed;
            bounds.min[axis] += allowed;
            bounds.max[axis] += allowed;
            if allowed != delta[axis] {
                blocked = true;
                landed |= axis == 1 && delta.y < 0.0;
                vel[axis] = 0.0;
            }
        }
        let mut pos = self.pos + moved;
        let limit = rope.length.max(step.length);
        rope.tick += 1;
        rope.length = step.length;
        rope.taut = step.taut;
        if blocked {
            let end = DVec3::from(anchors[1].pos);
            let mut distance = pos.distance(end);
            if distance > limit + SKIN {
                // 滑墙会拉长绳子时保留上个安全位置。仅当移动端也把它拖出范围才解绳。
                distance = self.pos.distance(end);
                if distance > limit + SKIN {
                    return false;
                }
                pos = self.pos;
                bounds = self.aabb(cfg);
                vel = Vec3::ZERO;
                landed = false;
            }
            // 绞盘受阻则只结算实际收绳量，抵消未完成的收绳带来的增速。
            if distance > step.length {
                rope.length = distance.min(limit);
                vel *= (step.length / rope.length) as f32;
            }
            rope.taut = distance >= rope.length - SKIN;
        }
        if landed && !self.on_ground && !self.in_liquid {
            report.landed = Some(Landing {
                speed: (-step.body.vel[1]).max(0.0) as f32,
                fall: (self.apex_y - pos.y).max(0.0) as f32,
            });
        }
        self.rope = Some(rope);
        self.pos = pos;
        self.vel = vel;
        self.on_ground = landed || (vel.y == 0.0 && supported(view, &bounds, 0.003));
        self.apex_y = if self.on_ground || rope.taut || self.in_liquid {
            pos.y
        } else {
            self.apex_y.max(pos.y)
        };
        self.jump_down = input.jump;
        self.eye_height = crate::body::toward_f(
            self.eye_height,
            cfg.eye_of(self.posture()),
            cfg.eye_speed * dt,
        );
        self.fov_boost = crate::body::toward_f(self.fov_boost, 0.0, cfg.fov_rate * dt);
        true
    }
}
