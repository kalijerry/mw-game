//! 不装任何玩法包的世界：能跳能落地，掉落物停在台面上，冰面比石面滑得远。
use crate::view;
use mw_net_glue::{window_cmd, Stepper};
use mw_network::authority::{create_world_with, NewWorldSpec};
use mw_play::Action;
use mw_player::{FrameInput, MoveInput};

/// 从出生点往东把台面铺到 `east`，台面用 `floor`，上面清空。
fn pave(b: &mut Stepper, east: i32, floor: &str) {
    for dx in -2..=east {
        for dz in -2..=2 {
            for dy in 0..3 {
                b.set([dx, dy, dz], "base:air").unwrap();
            }
            b.set([dx, -1, dz], floor).unwrap();
        }
    }
    b.beats(40).unwrap();
}

/// 给一个向东的初速，走一段后返回滑出的距离。
///
/// 服务端按墙钟判走得快不快，一拍要真的过这么久，否则滑得远的那次会被拉回。
fn slide(b: &mut Stepper) -> f64 {
    b.game.player_mut().body.vel = glam::Vec3::new(4.0, 0.0, 0.0);
    let x0 = b.game.player().body.pos.x;
    for _ in 0..26 {
        b.beats(1).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    b.game.player().body.pos.x - x0
}

#[test]
fn a_world_without_packs_jumps_lands_and_slides_on_ice() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    let spec = NewWorldSpec {
        packs: Some(Vec::new()),
        ..NewWorldSpec::new(11)
    };
    create_world_with(&dir, &spec).unwrap();
    let mut b = Stepper::open(&dir, view()).unwrap();
    assert!(b.game.pack_plan().ordered.is_empty(), "装配计划应为空");

    pave(&mut b, 12, "base:stone");
    assert!(b.game.player().body.on_ground);
    let y0 = b.game.player().body.pos.y;
    b.frame(FrameInput {
        movement: MoveInput {
            jump: true,
            ..Default::default()
        },
        ..Default::default()
    });
    assert!(b.game.player().body.pos.y > y0, "空装配计划下也能起跳");
    b.beats(40).unwrap();
    assert!(b.game.player().body.on_ground, "应当稳稳落地");

    // 朝东丢一块石头，落到台面上停住。
    b.hold("stone", 1).unwrap();
    b.aim([8.0, 1.5, 0.5]);
    let from = b.inv.selected as u8;
    let aim = b.game.throw_aim();
    let cmd = window_cmd(
        Action::Throw {
            from,
            count: 1,
            aim,
        },
        aim,
    )
    .unwrap();
    b.net.command(cmd).unwrap();
    b.until("石头出手", |b| b.game.loose_items().next().is_some())
        .unwrap();
    // 掉落物的位置随区块同步到，走满拍数时手里未必是最后一份。
    let resting = |b: &mut Stepper| {
        let drop = b.game.loose_items().next();
        drop.is_some_and(|d| d.vel == [0.0; 3] && d.pos[1] < b.at(0, 1, 0).y as f64)
    };
    b.beats_until("石头停稳", 400, resting).unwrap();
    let top = b.at(0, 0, 0).y as f64;
    let drop = b.game.loose_items().next().expect("石头还在台面上");
    assert!(
        drop.pos[1] >= top - 0.05 && drop.pos[1] <= top + 0.5,
        "掉落物应停在台面 {top} 上，实际 {:?}",
        drop.pos
    );
    let speed = drop.vel.iter().map(|v| v * v).sum::<f32>().sqrt();
    assert!(speed < 0.05, "掉落物应停稳，实际速度 {:?}", drop.vel);

    let on_stone = slide(&mut b);
    pave(&mut b, 16, "base:ice");
    let on_ice = slide(&mut b);
    assert!(
        on_ice > on_stone * 3.0,
        "冰面应滑得远得多：冰 {on_ice}，石 {on_stone}"
    );
}
