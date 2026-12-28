//! 一格的机器按造型挡人：人走得到它看得见的那一面，也站得到它顶上，服务端认同一份位置。
use super::machine_kit::{frame, place};
use crate::{world, World};
use mw_player::FrameInput;

/// 从南边朝北走（按不按跳），走 `n` 帧后停下，返回脚相对出生点的位置。
///
/// 走路时一帧配一拍、步子按虚拟时钟记：按墙钟记的话，测试里帧挨得太近会漏步，
/// 服务端只拿到首尾两点，跳上去的弧线就被当成穿过了机器。
fn walk_north(w: &mut World, jump: bool, n: usize) -> [f32; 3] {
    let b = &mut w.bench;
    b.net.enable_virtual_clock();
    b.aim([0.5, 1.62, -20.]);
    let mut input = FrameInput::default();
    input.movement.forward = 1.;
    input.movement.jump = jump;
    for _ in 0..n {
        frame(b, input);
        b.net.tick().unwrap();
    }
    for _ in 0..20 {
        frame(b, FrameInput::default());
        b.net.tick().unwrap();
    }
    b.settle().unwrap();
    b.beats(10).unwrap();
    for _ in 0..10 {
        frame(b, FrameInput::default());
    }
    let feet = b.game.player().body.pos;
    let origin = b.at(0, 0, 0);
    let origin = [origin.x, origin.y, origin.z].map(|v| v as f64);
    [0, 1, 2].map(|i| (feet.to_array()[i] - origin[i]) as f32)
}

/// 天线座的正面缩在格子里：人能贴到它跟前，比整格方块近。
#[test]
fn a_player_walks_right_up_to_the_face_of_a_small_machine() {
    let mut w = world(7);
    place(&mut w.bench, [0, 0, -2], "base:antenna_low");
    let [_, y, z] = walk_north(&mut w, false, 60);
    // 整格会停在 z = -0.7（南面 -1，加半个身宽）。
    assert!(y < 0.3, "最多踩上底座，y={y}");
    assert!(z < -0.9 && z > -1.4, "停在造型跟前，z={z}");
}

/// 跳上一片压板机：脚踩在机器顶上，低于一格。
#[test]
fn a_player_stands_on_top_of_a_small_machine_at_its_own_height() {
    let mut w = world(7);
    for x in -1..=1 {
        for z in -5..=-2 {
            place(&mut w.bench, [x, 0, z], "base:press");
        }
    }
    let [_, y, z] = walk_north(&mut w, true, 10);
    assert!(z < -1. && z > -5., "走到了机器上方，z={z}");
    assert!((y - 0.625).abs() < 0.02, "站在造型顶上，y={y}");
}
