//! 随身带的库网工具：便携存储盘和压缩炮。全程用鼠标键盘操作。
use crate::{feet, world, World};
use mw_net_glue::Stepper;
use mw_play::MOB_WANDERER_KIND;
use mw_player::{FrameInput, MoveInput};
use mw_world::Coord;

fn idle(b: &mut Stepper, input: FrameInput, frames: usize) {
    for _ in 0..frames {
        b.frame(input);
    }
    b.settle().unwrap();
}

#[test]
fn a_pocket_disk_takes_the_main_bag_and_gives_it_back() {
    let World { bench: mut b, .. } = world(2026);
    b.hold("vault_pocket_disk", 1).unwrap();
    // 先把快捷栏占满，后面给的才落进主背包。
    b.command("/give dirt 512".into(), |b| b.count("dirt") == 512)
        .unwrap();
    b.command("/give stone 40".into(), |b| b.count("stone") == 40)
        .unwrap();
    b.command("/give cobble 100".into(), |b| b.count("cobble") == 100)
        .unwrap();

    b.net.told.clear();
    b.click().unwrap();
    b.beats_until("主背包收进盘里", 100, |b| b.count("stone") == 0)
        .unwrap();
    assert_eq!(b.count("cobble"), 0);
    assert_eq!(b.count("dirt"), 512, "快捷栏不收");
    assert_eq!(b.count("vault_pocket_disk"), 1);
    b.beats_until("告诉本人收了多少", 40, |b| {
        let said = |t: &String| t.contains("收进便携存储盘 140 件");
        b.net.told.iter().any(said)
    })
    .unwrap();

    let sneak = FrameInput {
        movement: MoveInput {
            sneak: true,
            ..Default::default()
        },
        ..Default::default()
    };
    // 让服务端先知道人蹲下了。
    for _ in 0..30 {
        b.frame(sneak);
        b.net.tick().unwrap();
    }
    b.frame(FrameInput {
        use_pressed: true,
        use_held: true,
        ..sneak
    });
    b.until("倒回背包", |b| b.count("stone") == 40).unwrap();
    assert_eq!(b.count("cobble"), 100);
}

#[test]
fn a_cannon_spends_matter_balls_and_hurts_what_it_hits() {
    let World { bench: mut b, .. } = world(2026);
    b.hold("vault_tool_cannon", 1).unwrap();
    b.net.told.clear();
    b.notices.clear();
    b.click().unwrap();
    assert!(
        b.notices
            .contains(&mw_play::i18n::tr("play.combat.no_balls")),
        "{:?}",
        b.notices
    );
    b.command("/give vault_matter_ball 8".into(), |b| {
        b.count("vault_matter_ball") == 8
    })
    .unwrap();
    // 召一只敌怪在东边，对着它一发一发打到倒下。
    idle(&mut b, FrameInput::default(), 20);
    let at = feet(&b);
    let (x, z) = (at.x as f64 + 6.5, at.z as f64 + 0.5);
    let line = format!("/summon {MOB_WANDERER_KIND} {x} {} {z} persistent", at.y);
    let seen = b.net.replies.len();
    b.command(line, |b| b.net.replies.len() > seen).unwrap();
    let message = b.net.replies[seen].1.clone();
    let id: u64 = message.strip_prefix("summoned ").unwrap().parse().unwrap();
    b.until("敌怪出现", |b| b.game.actor_record(id).is_some())
        .unwrap();
    let mut shots = 0;
    while b.game.actor_record(id).is_some() {
        assert!(b.count("vault_matter_ball") > 0, "打光了还没倒下");
        let pos = b.game.actor_record(id).map(|a| a.pose.pos_mm).unwrap();
        let o = b.at(0, 0, 0);
        let rel = |mm: Coord, from: Coord| (mm as f64 / 1_000.0 - from as f64) as f32;
        b.aim([rel(pos[0], o.x), rel(pos[1], o.y) + 0.9, rel(pos[2], o.z)]);
        b.click().unwrap();
        shots += 1;
        b.beats(24).unwrap();
    }
    assert!(shots >= 1);
    assert_eq!(b.count("vault_matter_ball"), 8 - shots, "一发扣一颗");
}
