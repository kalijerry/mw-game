//! 按住右键扫过去连续开垦，潜行时一次 3×3。
use crate::world;
use glam::Vec3;
use mw_net_glue::Stepper;
use mw_play::FARMLAND_BLOCK;
use mw_player::FrameInput;

/// 只改视线，不走帧：走一帧空输入就等于松开了右键。
fn look_at(b: &mut Stepper, rel: [i32; 3]) {
    let p = b.at(rel[0], rel[1], rel[2]);
    let player = b.game.player();
    let eye = player.body.eye().as_vec3();
    let top = Vec3::new(p.x as f32 + 0.5, p.y as f32 + 0.95, p.z as f32 + 0.5);
    let dir = (top - eye).normalize();
    b.game.player_mut().look.yaw = dir.x.atan2(-dir.z);
    b.game.player_mut().look.pitch = dir.y.clamp(-1.0, 1.0).asin();
}

#[test]
fn holding_use_tills_each_cell_swept_and_sneaking_tills_a_square() {
    let mut w = world(2026);
    let b = &mut w.bench;
    for dx in 0..=4 {
        for dz in -2..=2 {
            b.set([dx, -1, dz], "base:dirt").unwrap();
            b.set([dx, 0, dz], "base:air").unwrap();
            b.set([dx, 1, dz], "base:air").unwrap();
        }
    }
    b.hold("wooden_hoe", 1).unwrap();
    let dirt = b.block_id("base:dirt");
    let farmland = b.block_id(FARMLAND_BLOCK);
    let (first, second) = (b.at(3, -1, -2), b.at(3, -1, -1));
    let held = FrameInput {
        use_held: true,
        ..Default::default()
    };
    let press = FrameInput {
        use_pressed: true,
        ..held
    };
    look_at(b, [3, -1, -2]);
    b.frame(press);
    b.frame(FrameInput::default());
    b.settle().unwrap();
    b.sync(first).unwrap();
    assert_eq!(b.game.block(first), Some(farmland));
    assert_eq!(b.game.block(second), Some(dirt));

    look_at(b, [3, -1, -2]);
    b.frame(press);
    look_at(b, [3, -1, -1]);
    b.frame(held);
    b.frame(FrameInput::default());
    b.until("扫过的下一格也开垦", |b| {
        b.game.block(second) == Some(farmland)
    })
    .unwrap();

    // 潜行时眼睛会慢慢降下去，蹲稳了再对准。
    let mut crouched = FrameInput::default();
    crouched.movement.sneak = true;
    for _ in 0..20 {
        b.frame(crouched);
    }
    look_at(b, [3, -1, 1]);
    let mut sneaking = press;
    sneaking.movement.sneak = true;
    b.frame(sneaking);
    b.frame(FrameInput::default());
    let square: Vec<_> = (2..=4)
        .flat_map(|x| (0..=2).map(move |z| (x, z)))
        .map(|(x, z)| b.at(x, -1, z))
        .collect();
    b.until("潜行开垦 3×3", |b| {
        square.iter().all(|&at| b.game.block(at) == Some(farmland))
    })
    .unwrap();
}
