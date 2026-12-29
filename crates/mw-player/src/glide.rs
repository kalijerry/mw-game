//! 气动滑翔翼真实俯仰升力飞行、烟花火箭推进与撞墙动能伤害规则。
//!
//! 只依赖游戏时间 `dt`，单机客户端与联机服务端共用同一套速度上限和撞击伤害公式。
//! 滑翔时身体保持低姿（[`crate::Posture::Prone`]，`0.6` 格高），可穿过 `1` 格高孔洞。

mod body_step;

use glam::{Vec2, Vec3};

/// 无火箭推进时气动滑翔允许的最大合速度（格每秒）。
pub const MAX_AERO_GLIDE_SPEED: f32 = 45.0;
/// 有烟花火箭推进时允许的最大合速度（格每秒）。
pub const MAX_AERO_BOOST_SPEED: f32 = 60.0;

/// 气动滑翔物理与撞墙伤害参数。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AeroGlideConfig {
    /// 等效重力加速度（格每平方秒），驱动俯冲加速与抬头减速。
    pub gravity_accel: f32,
    /// 抬头爬升时的升力转换系数。
    pub lift_factor: f32,
    /// 俯冲势能转化为前飞速度的系数。
    pub dive_conversion: f32,
    /// 抬头爬升消耗前飞动能的效率（小于 1.0，保证不会凭空生能）。
    pub climb_cost: f32,
    /// 气动阻尼系数（每秒）。
    pub drag: f32,
    /// 失速速度阈值（格每秒）：水平速度低于该值时升力衰减并自然下沉。
    pub stall_speed: f32,
    /// 失速时的额外下沉加速度（格每平方秒）。
    pub stall_sink_accel: f32,
    /// 无燃料平飞的最低下沉速度（格每秒），避免永久零耗悬浮。
    pub min_sink: f32,
    /// 无推进时的速度上限（格每秒）。
    pub max_speed: f32,
    /// 烟花火箭推进时的速度上限（格每秒）。
    pub max_boost_speed: f32,
    /// 滑翔转向响应速度（每秒）。
    pub turn_blend: f32,
    /// 低角擦墙免伤的速度损失阈值（格每秒）。
    pub impact_safe_drop: f32,
    /// 撞墙伤害系数（每超出阈值 1 格/秒的速度损失）。
    pub impact_damage_scale: f32,
}

impl Default for AeroGlideConfig {
    fn default() -> Self {
        Self {
            gravity_accel: 24.0,
            lift_factor: 1.0,
            dive_conversion: 1.35,
            climb_cost: 0.92,
            drag: 0.04,
            stall_speed: 6.5,
            stall_sink_accel: 12.0,
            min_sink: 1.2,
            max_speed: MAX_AERO_GLIDE_SPEED,
            max_boost_speed: MAX_AERO_BOOST_SPEED,
            turn_blend: 6.5,
            impact_safe_drop: 10.0,
            impact_damage_scale: 0.55,
        }
    }
}

/// 烟花火箭推进状态（运行时态，不落盘）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FireworkBoost {
    /// 剩余推进时长（秒）。
    pub remaining_s: f32,
    /// 目标巡航推进速度（格每秒）。
    pub speed: f32,
    /// 推进加速度（格每平方秒）。
    pub accel: f32,
    /// 火箭飞行时长档位（`1..=3`）。
    pub tier: u8,
    /// 尾迹 RGB 颜色（`0..=1`）。
    pub color: [f32; 3],
}

impl FireworkBoost {
    /// 按 1–3 档飞行时长构造标准烟花火箭推进参数。
    pub fn from_tier(tier: u8, color: [f32; 3]) -> Self {
        let clamped = tier.clamp(1, 3);
        let (duration_s, speed, accel) = match clamped {
            1 => (1.0, 26.0, 48.0),
            2 => (2.0, 30.0, 52.0),
            _ => (3.2, 34.0, 56.0),
        };
        Self {
            remaining_s: duration_s,
            speed,
            accel,
            tier: clamped,
            color,
        }
    }
}

/// 滑翔撞墙或高速俯冲撞地的动能冲击事件。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallImpact {
    /// 撞击瞬间的速度损失（格每秒）。
    pub speed_drop: f32,
    /// 建议结算的整数撞击伤害（已按阈值过滤）。
    pub damage: u32,
    /// 撞击轴：`0` 为 X，`1` 为 Y，`2` 为 Z。
    pub axis: u8,
}

/// 判断当前状态是否允许在空中切换张翼。
pub fn can_toggle_glide(
    airborne: bool,
    in_liquid: bool,
    on_ladder: bool,
    can_fly: bool,
    has_usable_wing: bool,
) -> bool {
    airborne && !in_liquid && !on_ladder && !can_fly && has_usable_wing
}

/// 按撞击前后的速度损失计算撞墙/硬着陆动能伤害。
///
/// 低角擦墙时速度损失低于 [`AeroGlideConfig::impact_safe_drop`]，返回 `0`。
pub fn wall_impact_damage(speed_before: f32, speed_after: f32, cfg: &AeroGlideConfig) -> u32 {
    let drop = (speed_before - speed_after).max(0.0);
    if !drop.is_finite() || drop <= cfg.impact_safe_drop {
        return 0;
    }
    let raw = ((drop - cfg.impact_safe_drop) * cfg.impact_damage_scale).round();
    (raw as u32).clamp(1, 40)
}

/// 计算单步气动滑翔速度（只依赖当前速度、视角、配置、火箭推进与 `dt`）。
///
/// `yaw = 0` 朝 `-Z`，`pitch > 0` 抬头，`pitch < 0` 俯冲。
pub fn step_aero_glide(
    mut vel: Vec3,
    yaw: f32,
    pitch: f32,
    cfg: &AeroGlideConfig,
    boost: Option<&mut FireworkBoost>,
    dt: f32,
) -> Vec3 {
    if !dt.is_finite() || dt <= 0.0 {
        return vel;
    }
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let look = Vec3::new(sy * cp, sp, -cy * cp).normalize_or_zero();
    let horiz_look = Vec2::new(sy, -cy).normalize_or_zero();
    let mut boosting = false;
    if let Some(b) = boost {
        if b.remaining_s > 0.0 {
            boosting = true;
            b.remaining_s = (b.remaining_s - dt).max(0.0);
            let target = look * b.speed.min(cfg.max_boost_speed);
            let delta = target - vel;
            let step = b.accel * dt;
            vel += if delta.length() <= step {
                delta
            } else {
                delta.normalize_or_zero() * step
            };
        }
    }
    let horiz = Vec2::new(vel.x, vel.z);
    let h_speed = horiz.length();
    let total_speed = vel.length();
    if sp < 0.0 && !boosting {
        let dive = -sp;
        let gain = dive * cfg.gravity_accel * cfg.dive_conversion * dt;
        let next_speed = (total_speed + gain).min(cfg.max_speed.max(total_speed));
        let blend = (cfg.turn_blend * dt).clamp(0.0, 1.0);
        let dir = vel
            .normalize_or_zero()
            .lerp(look, blend)
            .normalize_or_zero();
        vel = dir * next_speed;
        let next_h = Vec2::new(vel.x, vel.z).length();
        if next_h < horiz_look.length() * (h_speed + gain * 0.25) && cp > 0.1 {
            let push = horiz_look * (gain * 0.25 * cp);
            vel.x += push.x;
            vel.z += push.y;
        }
    } else if !boosting {
        let lift_ratio = (h_speed / cfg.stall_speed.max(0.1)).clamp(0.0, 1.0);
        if h_speed > cfg.stall_speed && total_speed > cfg.stall_speed {
            let climb_eff = ((h_speed - cfg.stall_speed) / 14.0).clamp(0.0, 1.0);
            let decel = sp * (cfg.gravity_accel / cfg.climb_cost.max(0.1)) * dt;
            let next_speed = (total_speed - decel).max(0.0);
            let blend = (cfg.turn_blend * dt * (0.65 + 0.35 * climb_eff)).clamp(0.0, 1.0);
            let target_vel = look * next_speed * cfg.lift_factor;
            vel = vel.lerp(target_vel, blend);
            if sp > 0.05 && next_speed > cfg.stall_speed {
                vel.y = vel.y.max(sp * next_speed * 0.72);
            }
            vel.y -= (1.0 - climb_eff) * cfg.stall_sink_accel * 0.35 * dt;
        } else {
            let sink = cfg.gravity_accel * (1.0 - lift_ratio * 0.65)
                + cfg.stall_sink_accel * (1.0 - lift_ratio);
            vel.y -= sink * dt;
            let recover = horiz_look * (cfg.gravity_accel * 0.22 * dt);
            vel.x += recover.x;
            vel.z += recover.y;
        }
    } else {
        // 火箭推进期间沿视线稳定维持高度与方向，避免低速起推瞬间失速下坠。
        let blend = (cfg.turn_blend * dt).clamp(0.0, 1.0);
        vel = vel.lerp(look * vel.length().max(h_speed), blend);
    }
    let damp = (1.0 - cfg.drag * dt).max(0.0);
    vel *= damp;
    if !boosting && sp.abs() < 0.08 {
        vel.y = vel.y.min(-cfg.min_sink);
    }
    let cap = if boosting {
        cfg.max_boost_speed
    } else {
        cfg.max_speed
    };
    let len = vel.length();
    if len > cap && len > 0.0 {
        vel *= cap / len;
    }
    vel
}
