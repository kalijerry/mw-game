//! 推进之后的结算：冲击波对玩家和生物的伤害与推力。

use glam::Vec3;

/// 单次及叠加击退速度上限（米/秒），防止多源连续命中把玩家推出过远。
pub(crate) const MAX_KNOCKBACK_SPEED: f32 = 18.0;

/// 向玩家速度施加受击击退：水平方向累加，竖直向上取较大值，并将击退后的速度限幅。
pub(crate) fn apply_player_knockback(vel: &mut Vec3, kb: Vec3) {
    if kb.length_squared() <= 1e-8 {
        return;
    }
    let capped = if kb.length() > MAX_KNOCKBACK_SPEED {
        kb.normalize() * MAX_KNOCKBACK_SPEED
    } else {
        kb
    };
    vel.x += capped.x;
    vel.z += capped.z;
    if capped.y > 0.0 {
        vel.y = vel.y.max(capped.y);
    } else {
        vel.y += capped.y;
    }
    let speed = vel.length();
    if speed > MAX_KNOCKBACK_SPEED {
        *vel *= MAX_KNOCKBACK_SPEED / speed;
    }
}
