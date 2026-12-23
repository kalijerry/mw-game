//! 主世界以外照样刷敌怪、打得到、挤得了奶，重开后生物还在（#3724）。
use super::motion::summon;
use crate::view;
use mw_net_glue::Stepper;
use mw_network::authority::{create_world_with, NewWorldSpec};
use mw_play::{ANIMAL_DAIRY_KIND, MOB_WANDERER_KIND};
use mw_player::FrameInput;
use mw_save::manage::set_record;
use std::path::PathBuf;

const NETHER: &str = "base:nether";

fn world_with_nether() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    let spec = NewWorldSpec {
        preset: "flat".into(),
        ..NewWorldSpec::new(2026)
    };
    let [x, y, z] = create_world_with(&dir, &spec).unwrap();
    let spawn = format!("{x} {y} {z}");
    for (key, value) in [
        ("dimensions", NETHER),
        ("dim.base-nether.generator.version", "1"),
        ("dim.base-nether.generator.preset", "flat"),
        ("dim.base-nether.spawn", spawn.as_str()),
    ] {
        set_record(&dir, key, value).unwrap();
    }
    (tmp, dir)
}

fn say(b: &mut Stepper, line: &str) {
    let seen = b.net.replies.len();
    b.command(line.into(), |b| b.net.replies.len() > seen)
        .unwrap();
}

/// 对着生物的身子。
fn face(b: &mut Stepper, id: u64) {
    let pos = b.game.actor_record(id).expect("还在").pose.pos_mm;
    let o = b.at(0, 0, 0);
    let rel = |mm: mw_world::Coord, from: mw_world::Coord| (mm as f64 / 1e3 - from as f64) as f32;
    b.aim([rel(pos[0], o.x), rel(pos[1], o.y) + 0.6, rel(pos[2], o.z)]);
}

fn has(b: &Stepper, kind: &str) -> bool {
    let all = b.game.actor_instances(1.0);
    all.iter().any(|a| a.kind_name == kind)
}

#[test]
fn an_outer_dimension_spawns_fights_and_tends_like_the_main_one() {
    let (_tmp, dir) = world_with_nether();
    let mut b = Stepper::open(&dir, view()).unwrap();
    say(&mut b, &format!("/dim {NETHER}"));
    b.until("换到下层", |b| {
        b.game.active_dimension().as_str() == NETHER && b.game.landed()
    })
    .unwrap();
    b.beats(5).unwrap();
    assert!(!has(&b, MOB_WANDERER_KIND));

    // 挤奶。
    let (cow, _) = summon(&mut b, ANIMAL_DAIRY_KIND, [0, 1, -2]);
    b.hold("bucket", 1).unwrap();
    face(&mut b, cow);
    b.click().unwrap();
    b.until("挤到奶", |b| b.count("milk") >= 1).unwrap();

    // 打敌怪。
    let (mob, _) = summon(&mut b, MOB_WANDERER_KIND, [2, 1, 0]);
    b.hold("iron_sword", 1).unwrap();
    for _ in 0..6 {
        if b.game.actor_record(mob).is_none() {
            break;
        }
        face(&mut b, mob);
        b.frame(FrameInput {
            attack_held: true,
            ..Default::default()
        });
        b.settle().unwrap();
        b.beats(12).unwrap();
    }
    assert!(b.game.actor_record(mob).is_none(), "两剑应当打倒");
    b.until("拿到骨头", |b| b.count("bone") >= 1).unwrap();

    // 夜里自己刷出来。
    say(&mut b, "/time set midnight");
    b.beats_until("下层刷怪", 600, |b| has(b, MOB_WANDERER_KIND))
        .unwrap();

    b.close(&dir).unwrap();
    let mut b = Stepper::open(&dir, view()).unwrap();
    assert_eq!(b.game.active_dimension().as_str(), NETHER);
    b.until("牲畜还在", |b| b.game.actor_record(cow).is_some())
        .unwrap();
}
