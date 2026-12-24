//! 本机这一帧向服务端报什么姿态。
use mw_net::{Aboard, LiftDir, PlayerPose};
use mw_play::VoxelGame;

pub(super) fn pose(game: &VoxelGame, swinging: bool) -> PlayerPose {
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
    }
}
