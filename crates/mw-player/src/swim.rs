//! 液体里的水平分速、俯仰三维游泳、潜行加速下沉与入水缓冲。

use crate::body::toward_f;
use crate::config::{LiquidFeel, PlayerConfig};
use crate::input::MoveInput;

/// 液体中的目标水平速率。允许疾跑且沿俯仰游泳时，按 `cos(pitch)` 分配水平与竖直分量。
pub(crate) fn horizontal_speed(
    c: &PlayerConfig,
    feel: LiquidFeel,
    sprinting: bool,
    pitch: f32,
    i: &MoveInput,
    amount: f32,
) -> f32 {
    let base = if sprinting && feel.allow_sprint {
        if i.forward > 0.1 && !i.jump && !i.sneak {
            feel.sprint_speed * pitch.cos().abs()
        } else {
            feel.sprint_speed
        }
    } else {
        feel.speed
    };
    base * amount * c.speed_scale * c.gear_scale
}

/// 推进液体中的竖直速度：入水超阈值先做缓冲衰减，再按跳跃/潜行/俯仰/自然下沉趋近目标。
#[allow(clippy::too_many_arguments)]
pub(crate) fn step_vertical(
    mut vel_y: f32,
    c: &PlayerConfig,
    feel: LiquidFeel,
    sprinting: bool,
    head_in_liquid: bool,
    entered_liquid: bool,
    pitch: f32,
    i: &MoveInput,
    dt: f32,
) -> f32 {
    if entered_liquid && vel_y < -c.plunge_speed_threshold {
        vel_y = (vel_y * c.plunge_damp).max(-c.plunge_max_speed);
    }
    let up = if i.jump {
        if head_in_liquid {
            feel.up_speed
        } else {
            0.0
        }
    } else if i.sneak {
        -feel.sink_speed * 2.0
    } else if sprinting && feel.allow_sprint && i.forward > 0.1 {
        let raw = (pitch.sin() * feel.sprint_speed * c.speed_scale * c.gear_scale)
            .clamp(-feel.up_speed, feel.up_speed);
        if head_in_liquid {
            raw
        } else {
            raw.min(0.0)
        }
    } else {
        -feel.sink_speed
    };
    toward_f(vel_y, up, feel.vertical_accel * dt)
}
