//! 创造模式里点一下清掉任何生物。
use crate::{creative, world};
use mw_net_glue::Stepper;
use mw_player::FrameInput;

/// 在脚前两格召唤一只常驻生物，返回编号。
fn summon(b: &mut Stepper, kind: &str) -> u64 {
    let at = b.at(2, 0, 0);
    let line = format!(
        "/summon {kind} {} {} {} persistent",
        at.x as f64 + 0.5,
        at.y,
        at.z as f64 + 0.5
    );
    let seen = b.net.replies.len();
    b.command(line, |b| b.net.replies.len() > seen).unwrap();
    let (ok, message) = &b.net.replies[seen];
    assert!(ok, "{message}");
    let id = message.strip_prefix("summoned ").expect("回执带编号");
    id.parse().unwrap()
}

/// 瞄准它，只按一帧攻击，等它消失。
fn one_click_clears(b: &mut Stepper, kind: &str) {
    let id = summon(b, kind);
    b.beats_until("召唤的生物出现", 40, |b| {
        b.game.actor_record(id).is_some()
    })
    .unwrap();
    let pos = b.game.actor_record(id).unwrap().pose.pos_mm;
    let origin = b.at(0, 0, 0);
    let rel =
        |mm: mw_world::Coord, from: mw_world::Coord| (mm as f64 / 1_000.0 - from as f64) as f32;
    b.aim([
        rel(pos[0], origin.x),
        rel(pos[1], origin.y) + 0.4,
        rel(pos[2], origin.z),
    ]);
    b.frame(FrameInput {
        attack_held: true,
        ..Default::default()
    });
    b.settle().unwrap();
    b.beats_until("一下清掉", 40, |b| b.game.actor_record(id).is_none())
        .unwrap();
}

#[test]
fn one_creative_attack_removes_a_hound_and_a_wanderer() {
    let mut w = world(2026);
    let b = &mut w.bench;
    creative(b);
    for kind in ["base:fauna_work_hound", "base:mob_wanderer"] {
        one_click_clears(b, kind);
        // 走过近战冷却。
        b.beats(10).unwrap();
    }
}
