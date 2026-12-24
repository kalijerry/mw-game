//! 实用方块：弹跳垫免伤并弹起，升降台跳跃上行。
use crate::{world, World};
use mw_net_glue::Stepper;
use mw_player::{FrameInput, MoveInput};

/// `/tp` 到相对出生点的一点，等客户端挪过去。
fn tp(b: &mut Stepper, rel: [f32; 3]) {
    let o = b.at(0, 0, 0);
    let to = [
        o.x as f64 + f64::from(rel[0]),
        o.y as f64 + f64::from(rel[1]),
        o.z as f64 + f64::from(rel[2]),
    ];
    let line = format!("/tp {} {} {}", to[0], to[1], to[2]);
    b.command(line, |b| (b.game.player().body.pos.y - to[1]).abs() < 1.0)
        .unwrap();
}

/// 在高处搭一块 `name` 平台，从它上方 8 格落下。返回（落前生命，世界，最低高度）。
fn fall_onto(name: &str) -> (u32, World) {
    let mut w = world(7);
    let b = &mut w.bench;
    for dx in -1..=1 {
        for dz in -1..=1 {
            b.set([dx, 6, dz], name).unwrap();
            // 清出平台上方的空间：出生点附近可能有树冠。
            for dy in 7..=16 {
                b.set([dx, dy, dz], "base:air").unwrap();
            }
        }
    }
    let hp = b.game.vitals_view().health;
    tp(b, [0.5, 15.0, 0.5]);
    (hp, w)
}

#[test]
fn a_bounce_pad_takes_the_fall_damage_and_throws_the_player_up() {
    let (hp, mut plain) = fall_onto("base:stone");
    plain
        .bench
        .beats_until(
            "对照：同样的落差落在石头上要受伤",
            150,
            |b| b.game.vitals_view().health < hp,
        )
        .unwrap();
    let (hp, mut pad) = fall_onto("base:bounce_pad");
    let b = &mut pad.bench;
    let top = b.at(0, 0, 0).y as f64 + 7.0;
    let mut lowest = f64::MAX;
    for _ in 0..120 {
        b.beats(1).unwrap();
        lowest = lowest.min(b.game.player().body.pos.y);
    }
    assert!(lowest < top + 1.0, "确实落到了垫子上：{lowest}");
    assert_eq!(b.game.vitals_view().health, hp, "弹跳垫免坠落伤害");
}

#[test]
fn a_lift_pad_jumps_to_the_next_pad_in_the_column() {
    let mut w = world(7);
    let b = &mut w.bench;
    // 玩家站的那一格放下面一块，七格之上放另一块，中间和上面清空。
    for dy in 3..=10 {
        b.set([0, dy, 0], "base:air").unwrap();
    }
    b.set([0, 0, 0], "base:lift_pad").unwrap();
    b.set([0, 7, 0], "base:lift_pad").unwrap();
    tp(b, [0.5, 0.3, 0.5]);
    b.beats(30).unwrap();
    // 台架的方块没有造型：本机能走进这一格，服务端按薄板把人往上纠正，落地状态会来回跳。
    // 正式材质包两边造型一致（mw-trials 的 lift 用例），这里等到踩住的那一拍再跳。
    for _ in 0..100 {
        if b.game.player().body.on_ground {
            break;
        }
        b.beats(1).unwrap();
    }
    assert!(b.game.player().body.on_ground, "先站稳在下面那块上");
    let movement = MoveInput {
        jump: true,
        ..Default::default()
    };
    b.frame(FrameInput {
        movement,
        ..Default::default()
    });
    let top = b.game.player().body.pos.y as f32;
    let y = b.at(0, 0, 0).y as f32;
    assert!((top - (y + 7.0 + 1.0)).abs() < 0.1, "到了上面那块：{top}");

    // 潜行回到下面那块：换层不是掉下去的，不扣血。
    b.beats(20).unwrap();
    let hp = b.game.vitals_view().health;
    let sneak = FrameInput {
        movement: MoveInput {
            sneak: true,
            ..Default::default()
        },
        ..Default::default()
    };
    // 一帧和一个物理步一样长，偶尔有一帧不走物理步，多按一帧。
    for _ in 0..2 {
        b.frame(sneak);
    }
    b.beats(20).unwrap();
    // 台架的方块没有造型，台面按整格算，只看回没回到这一层。
    let low = b.game.player().body.pos.y as f32;
    assert!(low < y + 1.5, "回到下面那块：{low}");
    assert_eq!(b.game.vitals_view().health, hp, "乘升降台不算摔落");
}
