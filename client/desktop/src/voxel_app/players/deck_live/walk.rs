//! 在环上走去捡东西再回来，以及另一人和服务端知不知道他在哪。
use super::{run, still, Client};
use glam::Vec3;
use mw_player::{FrameInput, MoveInput};
use mw_world::{BlockPos, AIR};

/// 走到 `at` 那一格的正中，捡到 `got` 为止，再退回原处。那一格是坑就掉进去捡，再跳出来。
pub(super) fn fetch(
    pair: &mut [Client; 2],
    what: &str,
    at: BlockPos,
    got: impl Fn(&mut Client) -> bool,
) {
    let home = pair[0].game.deck_pose().unwrap().feet;
    let go = |to: [f32; 2], jump: bool| {
        move |c: &mut Client| {
            // 面朝截面坐标变小的一边，右手是沿环坐标变大的一边。
            let feet = c.game.deck_pose().unwrap().feet;
            FrameInput {
                movement: MoveInput {
                    forward: ((feet[2] - to[1]) * 4.0).clamp(-1.0, 1.0),
                    right: ((to[0] - feet[0]) * 4.0).clamp(-1.0, 1.0),
                    // 只在坑里跳：环是斜的，在空中会往低处滑。
                    jump: jump && feet[1] < -0.1,
                    ..Default::default()
                },
                ..Default::default()
            }
        }
    };
    let spot = [at.x, at.z].map(|v| v as f32 + 0.5);
    run(pair, what, 60, go(spot, false), |p| got(&mut p[0]));
    let home = [home[0], home[2]];
    run(pair, "退回原处", 60, go(home, true), |p| {
        let [x, _, z] = p[0].game.deck_pose().unwrap().feet;
        (x - home[0]).hypot(z - home[1]) < 0.1
    });
    // 服务端忙时晚一会儿才知道他离开了缺口，那之前会当缺口里有人，不让补。
    run(pair, "站稳", 60, still, |p| {
        let on = p[0].game.deck_pose().unwrap();
        let told = told(&p[1]);
        p[0].game.player().body.on_ground
            && told.is_some_and(|at| at.distance(on.feet.into()) < 0.1)
    });
}

/// 低头看着 `at` 时把它挖掉，直到另一人也看到。自己这边没了就松手，不接着往下挖。
pub(super) fn dig_out(pair: &mut [Client; 2], what: &str, space: u32, at: BlockPos) {
    let gone = move |c: &Client| c.cell(space, at) == Some(AIR);
    let dig = |c: &mut Client| FrameInput {
        attack_held: !gone(c),
        ..Default::default()
    };
    run(pair, what, 60, dig, |pair| pair.iter().all(gone));
}

/// 服务端说他站在环的哪里，不管远近、画不画得到。
pub(super) fn told(other: &Client) -> Option<Vec3> {
    let him = other.peers.visible.get(&1)?;
    Some(him.current.aboard?.feet.into())
}

/// 另一人看到他站的地方，离他实际站的格子多远。
pub(super) fn strayed(pair: &mut [Client; 2]) -> Option<f32> {
    let on = pair[0].game.deck_pose()?;
    let spot = pair[1].game.deck_point(on.space, on.feet)?.as_vec3();
    let eye = pair[1].game.player().camera().eye.as_vec3();
    let (shown, _) = pair[1].peers.visible(&pair[1].game, eye);
    let him = shown.iter().find(|a| a.id == 1)?;
    Some(him.feet.distance(spot))
}
