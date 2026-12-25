//! 自定义玩法包在新单机上接得通（#4049）：按键发出现成命令，服务端回调触发。

use super::custom_pack_probe::{packs, BLOCK, BRICK, BRICK_BLOCK, CRITTER, GEM, LAMP};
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

/// 本局到现在没有一条被拒的命令，服务端也没有回话。
fn assert_quiet(b: &Stepper) {
    let refused: Vec<_> = b.net.outcomes.values().filter(|o| o.is_err()).collect();
    assert!(refused.is_empty(), "{refused:?}");
    assert!(b.net.told.is_empty(), "{:?}", b.net.told);
}

#[test]
fn bare_and_tool_clicks_on_built_in_blocks_reach_the_pack_quietly() {
    let (mut b, seen, _tmp) = open();
    b.set([0, 0, -2], "base:stone").unwrap();
    let at = b.at(0, 0, -2);
    b.aim([0.5, 0.5, -1.0]);
    b.click().unwrap();
    assert_eq!(seen.lock().unwrap().passed, [at]);

    b.hold("wooden_hoe", 1).unwrap();
    b.click().unwrap();
    assert_eq!(seen.lock().unwrap().passed, [at, at]);
    assert_quiet(&b);
}

#[test]
fn holding_a_block_on_a_usable_block_asks_the_pack_and_places_nothing() {
    let (mut b, seen, _tmp) = open();
    b.set([2, -1, 0], "base:farmland").unwrap();
    b.set([2, 0, 0], "base:crop_stick_double").unwrap();
    let at = b.at(2, 0, 0);
    b.hold("cobble", 3).unwrap();
    let (min, max) = b.game.outline_groups([at.x, at.y, at.z])[0][0];
    let mid = |i: usize, c: f32| c + (min[i] + max[i]) / 2.;
    b.aim([mid(0, 2.), mid(1, 0.), mid(2, 0.)]);
    b.click().unwrap();
    b.beats(5).unwrap();
    assert_eq!(seen.lock().unwrap().passed, [at]);
    assert_eq!(b.count("cobble"), 3);
    assert_quiet(&b);
}

#[test]
fn a_click_that_opens_a_window_does_not_ask_the_pack() {
    let (mut b, seen, _tmp) = open();
    b.aim([0.5, 0.5, -1.0]);
    for block in ["base:chest", "base:workbench", "base:crusher"] {
        b.set([0, 0, -2], block).unwrap();
        b.beats(5).unwrap();
        b.click().unwrap();
        b.beats(5).unwrap();
        assert_eq!(seen.lock().unwrap().passed, [], "{block}");
    }
    assert_quiet(&b);
}

#[test]
fn an_item_places_the_custom_block_of_the_same_name() {
    let (mut b, _seen, _tmp) = open();
    b.set([0, -1, -2], "base:stone").unwrap();
    b.hold(BRICK, 2).unwrap();
    b.aim([0.5, 0.0, -1.5]);
    b.click().unwrap();
    b.until("扣一块", |b| b.count(BRICK) == 1).unwrap();
    let at = b.at(0, 0, -2);
    b.sync(at).unwrap();
    let brick = b.game.registry_arc().lookup(BRICK_BLOCK);
    assert_eq!(b.game.block(at), brick);
    assert_quiet(&b);
}

#[test]
fn namespaced_custom_item_places_its_matching_block() {
    let (mut b, _seen, _tmp) = open();
    b.set([0, -1, -2], "base:stone").unwrap();
    b.hold(LAMP, 2).unwrap();
    b.aim([0.5, 0.0, -1.5]);
    b.click().unwrap();
    b.until("扣一盏灯", |b| b.count(LAMP) == 1).unwrap();
    let at = b.at(0, 0, -2);
    b.sync(at).unwrap();
    let lamp = b.game.registry_arc().lookup(LAMP);
    assert_eq!(b.game.block(at), lamp);
    assert_quiet(&b);
}

#[test]
fn without_custom_packs_a_bare_click_sends_nothing() {
    let mut w = world(7);
    let b = &mut w.bench;
    b.set([0, 0, -2], "base:stone").unwrap();
    b.aim([0.5, 0.5, -1.0]);
    let before = b.net.outcomes.len();
    b.click().unwrap();
    assert_eq!(b.net.outcomes.len(), before);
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
