//! 走路的帮手：主世界里朝一点走，环上按格子坐标走。
use super::super::clicks_ring::step;
use super::AT;
use glam::{Vec2, Vec3};
use mw_net_glue::Stepper;
use mw_player::{FrameInput, MoveInput};

/// 造型脚本里的水平坐标换到世界。脚本以炉心正下方为原点，格子中心是整数。
pub(super) fn spot(x: f32, z: f32) -> Vec2 {
    Vec2::new(AT.x as f32 + 0.5 + x, AT.z as f32 + 0.5 - 50.0 + z)
}

pub(super) fn forward(jump: bool) -> FrameInput {
    FrameInput {
        movement: MoveInput {
            forward: 1.0,
            jump,
            ..MoveInput::default()
        },
        ..FrameInput::default()
    }
}

/// 朝主世界里的一点走，到了返回真。
pub(super) fn walk_to(b: &mut Stepper, to: Vec2, frames: u32) -> bool {
    for _ in 0..frames {
        let p = b.game.player().body.pos.as_vec3();
        let way = to - Vec2::new(p.x, p.z);
        if way.length() < 0.3 {
            return true;
        }
        b.game.player_mut().look.yaw = way.x.atan2(-way.y);
        b.game.player_mut().look.pitch = 0.0;
        step(b, forward(false));
    }
    false
}

/// 在环上朝格子坐标的 `way` 方向走一帧。外面看不到格子里的视角，按上一帧实际走的方向纠偏。
pub(super) fn steer(b: &mut Stepper, way: Vec2) {
    let Some((_, from)) = b.game.on_space() else {
        return;
    };
    step(b, forward(false));
    let Some((_, to)) = b.game.on_space() else {
        return;
    };
    let gone = Vec2::new((to.x - from.x) as f32, (to.z - from.z) as f32);
    if (0.02..1.0).contains(&gone.length()) {
        // 视角角度加大时，从 -z 转向 +x。
        let turn = way.x.atan2(-way.y) - gone.x.atan2(-gone.y);
        let turn = turn.sin().atan2(turn.cos());
        b.game.player_mut().look.yaw += turn * 0.4;
    }
}

pub(super) fn on(b: &Stepper) -> Option<Vec3> {
    b.game.on_space().map(|(_, p)| p.as_vec3())
}

/// 走向环上一点。掉头快慢看环转到哪，每次不同，所以不限总帧数：三秒没有更靠近才算卡住。
pub(super) fn walk_to_local(b: &mut Stepper, target: Vec2) {
    let (mut nearest, mut stuck) = (f32::INFINITY, 0);
    while stuck < 60 {
        let p = on(b).expect("前往环顶途中不应脱离");
        let diff = target - Vec2::new(p.x, p.z);
        let wrap_dx = (diff.x + 240.0).rem_euclid(480.0) - 240.0;
        let far = wrap_dx.hypot(diff.y);
        if far < 0.4 {
            return;
        }
        stuck = if far < nearest - 0.01 { 0 } else { stuck + 1 };
        nearest = nearest.min(far);
        steer(b, Vec2::new(wrap_dx, diff.y));
    }
    panic!("没走到目标局部坐标 {target:?}，当前 {:?}", on(b));
}
