//! 创造飞行撞上停着的载具：两边对挡不挡要一致，不能一撞就被拉回。
use super::cabin_ice::{build, get_up, launch};
use super::carry::plain;
use super::clicks_ring::{stay, step};
use crate::creative;
use mw_player::{FrameInput, MoveInput};

#[test]
fn flying_into_a_parked_hull_is_not_pulled_back() {
    let crate::World {
        bench: mut b, _tmp, ..
    } = plain();
    creative(&mut b);
    // 一堵 7 宽 6 高的木墙，带车核，当作搁浅的船身。
    let mut parts = vec![([0, 0, 0], "base:vehicle_core:south")];
    for x in -3i32..=3 {
        for y in 0i32..6 {
            parts.push(([x, y, -1], "base:planks"));
        }
    }
    let core = b.at(0, 1, -5);
    build(&b, core, parts);
    launch(&mut b, core);
    b.beats(20).unwrap();
    get_up(&mut b);
    let start = b.at(0, 4, 4);
    b.net
        .server_command(format!("/tp {} {} {}", start.x, start.y, start.z));
    stay(&mut b, 20);
    b.game.allow_flight(true);
    let jump = |down| FrameInput {
        movement: MoveInput {
            jump: down,
            ..Default::default()
        },
        ..Default::default()
    };
    for down in [true, false, true, false] {
        step(&mut b, jump(down));
    }
    assert!(b.game.flying());
    let before = b.net.corrections;
    let forward = FrameInput {
        movement: MoveInput {
            forward: 1.0,
            sprint: true,
            ..Default::default()
        },
        ..Default::default()
    };
    for _ in 0..40 {
        step(&mut b, forward);
    }
    stay(&mut b, 20);
    let pos = b.game.player().body.pos;
    assert_eq!(b.net.corrections, before, "被拉回了，停在 {pos:?}");
}
