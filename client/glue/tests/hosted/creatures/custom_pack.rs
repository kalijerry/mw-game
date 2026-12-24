//! 自定义玩法包在新单机上接得通（#4049）：按键发出现成命令，服务端回调触发。

use super::custom_pack_probe::{packs, BLOCK, CRITTER, GEM};
use super::motion::catch_up;
use crate::{view, world};
use mw_net_glue::Stepper;
use mw_player::FrameInput;
use mw_world::{BlockRegistry, Coord};

fn open() -> (
    Stepper,
    std::sync::Arc<std::sync::Mutex<super::custom_pack_probe::Seen>>,
    tempfile::TempDir,
) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    mw_network::authority::create_world(&dir, 7).unwrap();
    let (custom, seen) = packs();
    let mut b = Stepper::open_packs(&dir, view(), custom).unwrap();
    b.level().unwrap();
    b.beats(40).unwrap();
    (b, seen, tmp)
}

/// 在面前两格召出一只测试生物，返回编号。
fn summon(b: &mut Stepper) -> u64 {
    let at = b.at(0, 0, -2);
    let line = format!(
        "/summon {CRITTER} {} {} {}",
        at.x as f64 + 0.5,
        at.y,
        at.z as f64 + 0.5
    );
    b.net.server_command(line);
    let mut found = None;
    b.beats_until("生物出现", 100, |b| {
        let seen = b.game.actor_instances(1.0);
        found = seen.iter().find(|a| a.kind_name == CRITTER).map(|a| a.id);
        found.is_some()
    })
    .unwrap();
    catch_up(b);
    found.unwrap()
}

fn aim_actor(b: &mut Stepper, id: u64) {
    let pos = b.game.actor_record(id).unwrap().pose.pos_mm;
    let origin = b.at(0, 0, 0);
    let rel = |mm: Coord, from: Coord| ((mm - from * 1_000) as f64 / 1_000.0) as f32;
    b.aim([
        rel(pos[0], origin.x),
        rel(pos[1], origin.y) + 0.45,
        rel(pos[2], origin.z),
    ]);
}

/// 按住左键两拍。
fn hit_two_beats(b: &mut Stepper) {
    for _ in 0..2 {
        b.frame(FrameInput {
            attack_held: true,
            ..Default::default()
        });
        b.net.tick().unwrap();
    }
    b.settle().unwrap();
}

#[test]
fn custom_actor_takes_attack_use_and_step_moves_it() {
    let (mut b, seen, _tmp) = open();
    let id = summon(&mut b);
    aim_actor(&mut b, id);
    hit_two_beats(&mut b);
    assert_eq!(seen.lock().unwrap().attacked, [id]);
    b.beats(9).unwrap();
    hit_two_beats(&mut b);
    assert_eq!(seen.lock().unwrap().attacked, [id, id]);

    aim_actor(&mut b, id);
    b.click().unwrap();
    assert_eq!(seen.lock().unwrap().handled, [id]);

    let steps = seen.lock().unwrap().steps;
    b.beats(3).unwrap();
    assert!(seen.lock().unwrap().steps >= steps + 3);
    let x = b.game.actor_record(id).unwrap().pose.pos_mm[0];
    seen.lock().unwrap().shift = Some(id);
    b.beats_until("生物跨区块", 100, |b| {
        let now = b.game.actor_record(id);
        now.is_some_and(|a| a.pose.pos_mm[0] == x + 16_000)
    })
    .unwrap();
    assert_eq!(seen.lock().unwrap().moved, [id]);
}

#[test]
fn custom_block_takes_use_and_break() {
    let (mut b, seen, _tmp) = open();
    // 物品序号和服务端一样排在全部内置物品之后，创造物品栏按序号取物。
    assert_eq!(b.items.id(GEM).unwrap().0 as usize, b.items.len() - 1);
    b.set([0, 0, -2], BLOCK).unwrap();
    let at = b.at(0, 0, -2);
    b.hold(GEM, 1).unwrap();
    // 点朝向自己的那一面（+z）。
    b.aim([0.5, 0.5, -1.0]);
    b.click().unwrap();
    assert_eq!(seen.lock().unwrap().used, [(at, 4)]);

    b.dig([0, 0, -2]).unwrap();
    assert_eq!(seen.lock().unwrap().broken, [at]);
    b.beats_until("掉出试件", 100, |b| {
        let lying = b.game.drop_instances().len();
        b.count(GEM) > 1 || lying > 0
    })
    .unwrap();
}

#[test]
fn world_without_the_pack_has_no_block_item_or_kind() {
    let mut w = world(7);
    let b = &mut w.bench;
    assert!(b.game.registry_arc().lookup(BLOCK).is_none());
    assert!(b.items.id(GEM).is_none());
    b.net.replies.clear();
    b.net.server_command(format!("/summon {CRITTER}"));
    b.until("回执", |b| !b.net.replies.is_empty()).unwrap();
    assert!(!b.net.replies[0].0, "{:?}", b.net.replies);
}
