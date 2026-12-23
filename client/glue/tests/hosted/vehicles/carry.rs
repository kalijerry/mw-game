//! 载具用例共用：平地世界、铺方块、按键开一段、找实体。
use glam::Vec3;
use mw_net_glue::Stepper;
use mw_network::authority::{create_world_with, NewWorldSpec};
use mw_player::{FrameInput, MoveInput};
use mw_stream::StreamConfig;
use std::time::Duration;

/// 整车落地要一大块地方，视距比别的用例大一圈。
pub(super) fn view() -> StreamConfig {
    StreamConfig {
        radius_h: 4,
        ..crate::view()
    }
}

/// 一路平到底的世界。高 0 那一层是草皮，人站在高 1。
pub(super) fn plain() -> crate::World {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    let spec = NewWorldSpec {
        preset: "flat".into(),
        ..NewWorldSpec::new(2026)
    };
    create_world_with(&dir, &spec).unwrap();
    let mut bench = Stepper::open(&dir, view()).unwrap();
    bench.beats(20).unwrap();
    crate::World {
        bench,
        dir,
        _tmp: tmp,
    }
}

/// 把一个长方体铺成 `block`，两头的格子都算。
pub(super) fn fill(b: &mut Stepper, from: [i32; 3], to: [i32; 3], block: &str) {
    let id = b.block_id(block);
    let row = |x: i32, y: i32| (from[2]..=to[2]).map(move |z| [x, y, z]);
    for x in from[0]..=to[0] {
        for y in from[1]..=to[1] {
            for cell in row(x, y) {
                let at = b.at(cell[0], cell[1], cell[2]);
                if b.game.block(at) != Some(id) {
                    let line = format!("/setblock {} {} {} {block}", at.x, at.y, at.z);
                    b.net.server_command(line);
                }
            }
            b.until("铺好一行", |b| {
                row(x, y).all(|c| b.game.block(b.at(c[0], c[1], c[2])) == Some(id))
            })
            .unwrap();
        }
    }
}

/// 出生点那一格的角，世界坐标。
pub(super) fn corner(b: &Stepper) -> Vec3 {
    let o = b.at(0, 0, 0);
    Vec3::new(o.x as f32, o.y as f32, o.z as f32)
}

/// 玩家脚底，相对出生点那一格的角。
pub(super) fn stood(b: &Stepper) -> Vec3 {
    b.game.player().body.pos.as_vec3() - corner(b)
}

pub(super) fn moving(forward: f32, sneak: bool) -> FrameInput {
    FrameInput {
        movement: MoveInput {
            forward,
            sneak,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// 按住前进若干拍。服务端按墙钟判走得快不快，所以一拍要真的过这么久。
pub(super) fn drive(b: &mut Stepper, beats: usize) {
    for _ in 0..beats {
        b.frame(moving(1.0, false));
        b.net.tick().unwrap();
        std::thread::sleep(Duration::from_millis(50));
    }
}
