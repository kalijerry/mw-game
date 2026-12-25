//! 本机这一帧向服务端报什么姿态。
use mw_net::{Aboard, HandUse, LiftDir, PlayerPose};
use mw_play::VoxelGame;

pub(in crate::voxel_app) fn pose(game: &VoxelGame, swinging: bool) -> PlayerPose {
    let player = game.player();
    PlayerPose {
        feet: player.body.pos.to_array(),
        yaw: player.look.yaw.rem_euclid(std::f32::consts::TAU),
        pitch: player.look.pitch,
        aboard: game.deck_pose().map(|d| Aboard {
            space: d.space,
            feet: d.feet,
            yaw: d.yaw.rem_euclid(std::f32::consts::TAU),
            pitch: d.pitch,
        }),
        lift: game.lift_report().map(|up| match up {
            true => LiftDir::Up,
            false => LiftDir::Down,
        }),
        crouching: player.body.crouching,
        prone: player.body.prone,
        swinging,
        hand: hand(game),
    }
}

/// 拉弓进度只分八档报，免得每帧都发。
fn hand(game: &VoxelGame) -> HandUse {
    if game.hunger_view().eating > 0. {
        return HandUse::Eating;
    }
    match (game.bow_draw().clamp(0., 1.) * 8.).ceil() as u8 {
        0 => HandUse::Idle,
        n => HandUse::Drawing(n.saturating_mul(32).saturating_sub(1)),
    }
}
