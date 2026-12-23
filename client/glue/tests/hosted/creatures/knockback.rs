//! 敌怪打中生存玩家时扣血，并把人朝背离它的方向推开。
use crate::world;
use mw_player::FrameInput;

#[test]
fn a_mob_hit_pushes_the_player_away_from_it() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.beats(10).unwrap();
    let at = b.at(1, 0, 0);
    let line = format!(
        "/summon base:mob_wanderer {} {} {} persistent",
        at.x as f64 + 0.8,
        at.y,
        at.z as f64 + 0.5
    );
    let seen = b.net.replies.len();
    b.command(line, |b| b.net.replies.len() > seen).unwrap();
    let (ok, message) = b.net.replies[seen].clone();
    assert!(ok, "{message}");
    let id: u64 = message
        .strip_prefix("summoned ")
        .expect("回执带编号")
        .parse()
        .unwrap();
    b.beats_until("敌怪出现", 40, |b| b.game.actor_record(id).is_some())
        .unwrap();
    let start = b.game.player().body.pos;
    let health = b.game.vitals_view().health;
    // 打一下提前结束开局保护。
    let pos = b.game.actor_record(id).unwrap().pose.pos_mm;
    let origin = b.at(0, 0, 0);
    b.aim([
        (pos[0] as f64 / 1_000.0 - origin.x as f64) as f32,
        (pos[1] as f64 / 1_000.0 - origin.y as f64) as f32 + 0.9,
        (pos[2] as f64 / 1_000.0 - origin.z as f64) as f32,
    ]);
    b.frame(FrameInput {
        attack_held: true,
        ..Default::default()
    });
    b.beats_until("挨打", 200, |b| b.game.vitals_view().health < health)
        .unwrap();
    b.beats_until("向西退开", 40, |b| {
        b.game.player().body.pos.x < start.x - 0.15
    })
    .unwrap();
}
