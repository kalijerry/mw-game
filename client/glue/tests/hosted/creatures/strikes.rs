//! 敌怪近战打到玩家：击退、护甲抗性、受击表现，创造与死亡时不挨打，复活后的庇护（原单机用例，#3351）。
use super::motion::catch_up;
use crate::{creative, feet, World};
use glam::Vec3;
use mw_net_glue::{Stepper, Window};
use mw_network::authority::{create_world_with, NewWorldSpec};
use mw_play::{FxEvent, Mode, Survival, MOB_WANDERER_KIND};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_ui::slot_ops::{SlotOp, KIND_QUICK};
use mw_ui::slots::Region;
use mw_world::{BlockPos, Coord};
use std::time::{Duration, Instant};

/// 超平坦场地上的正午，不刷别的敌怪。
fn arena(seed: i64) -> World {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    let spec = NewWorldSpec {
        preset: "flat".into(),
        ..NewWorldSpec::new(seed)
    };
    create_world_with(&dir, &spec).unwrap();
    let view = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..Default::default()
    };
    let mut bench = Stepper::open(&dir, view).unwrap();
    bench
        .command("/time set noon".into(), |b| {
            !b.game.environment_view().is_night
        })
        .unwrap();
    bench.beats(40).unwrap();
    World {
        bench,
        dir,
        _tmp: tmp,
    }
}

/// 在脚东侧 `east` 格召一只游走敌怪，等客户端看到。
fn summon_east(b: &mut Stepper, at: BlockPos, east: f64) -> u64 {
    let x = at.x as f64 + 0.5 + east;
    let z = at.z as f64 + 0.5;
    let line = format!("/summon {MOB_WANDERER_KIND} {x} {} {z} persistent", at.y);
    let seen = b.net.replies.len();
    b.command(line, |b| b.net.replies.len() > seen).unwrap();
    let (ok, message) = b.net.replies[seen].clone();
    assert!(ok, "{message}");
    let id: u64 = message
        .strip_prefix("summoned ")
        .expect("回执带编号")
        .parse()
        .unwrap();
    b.until("敌怪出现", |b| b.game.actor_record(id).is_some())
        .unwrap();
    id
}

/// 瞄着它轻击一次，结束进世界时的新手保护。
fn strike(b: &mut Stepper, id: u64) {
    let pos = b.game.actor_record(id).unwrap().pose.pos_mm;
    let o = b.at(0, 0, 0);
    let rel = |mm: Coord, from: Coord| (mm as f64 / 1_000.0 - from as f64) as f32;
    b.aim([rel(pos[0], o.x), rel(pos[1], o.y) + 0.9, rel(pos[2], o.z)]);
    b.frame(FrameInput {
        attack_held: true,
        ..Default::default()
    });
    b.settle().unwrap();
}

/// 和 [`Stepper::frame`] 一样走一帧，另交回收包后、走动前的速度和本帧表现事件。
fn step(b: &mut Stepper) -> (Vec3, Vec<FxEvent>) {
    b.net.receive(&mut b.game, &b.items, &mut b.inv);
    let vel = b.game.player().body.vel;
    let mut survival = Survival {
        inv: &mut b.inv,
        items: &b.items,
        mode: b.mode,
    };
    let out = b
        .game
        .frame_with(&FrameInput::default(), 0.05, &mut survival);
    b.net.send(&mut b.game, 0.05);
    std::thread::sleep(Duration::from_millis(2));
    (vel, out.fx_events)
}

/// 轻击引来反击，返回挨到第一下时的速度、扣血量和来源。
fn first_mob_hit(armored: bool) -> (Vec3, u32, Option<[f64; 3]>) {
    let mut w = arena(404);
    let b = &mut w.bench;
    if armored {
        for part in ["helmet", "chestplate", "leggings", "boots"] {
            let key = format!("heavy_iron_{part}");
            b.hold(&key, 1).unwrap();
            let op = SlotOp {
                region: Region::Player,
                kind: KIND_QUICK,
                slot: b.inv.selected as u16,
                slot2: 0,
                button: 0,
                count: 1,
            };
            b.slots(Window::Inventory, &[op]).unwrap();
            b.until("穿上护甲", |b| b.count(&key) == 0).unwrap();
        }
        b.beats(2).unwrap();
    }
    let at = feet(b);
    let id = summon_east(b, at, 1.6);
    strike(b, id);
    let mut ticks = 0;
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        let (vel, events) = step(b);
        for e in events {
            if let FxEvent::Hurt { amount, from, .. } = e {
                return (vel, amount, from);
            }
        }
        // 游戏时间最多走 5 秒，之后只等回话。
        if ticks < 100 {
            b.net.tick().unwrap();
            ticks += 1;
        }
    }
    panic!("mob should hit survival player within 5s (armored={armored})");
}

#[test]
fn a_mob_attack_applies_armor_reduced_knockback_and_hurt_fx() {
    let (bare_vel, bare_dmg, bare_from) = first_mob_hit(false);
    assert!(bare_dmg > 0, "裸装应扣血");
    assert!(
        bare_from.is_some(),
        "敌怪命中应携带来源坐标用于定向镜头反馈"
    );
    assert!(
        bare_vel.x < -2.0 && bare_vel.y > 1.0,
        "东侧敌怪应把玩家向西(-X)且略向上(+Y)击退: {bare_vel:?}"
    );
    let (armored_vel, armored_dmg, armored_from) = first_mob_hit(true);
    assert!(armored_dmg > 0 && armored_from.is_some());
    assert!(
        armored_vel.x.abs() < bare_vel.x.abs() * 0.7,
        "重铁全套(60% 击退抗性)应显著减弱水平击退: armored={armored_vel:?} bare={bare_vel:?}"
    );
}

/// 走 `beats` 拍，期间不得有受击表现，也不得被击退。
fn untouched(b: &mut Stepper, beats: usize) {
    for _ in 0..beats {
        let (vel, events) = step(b);
        assert!(!events.iter().any(|e| matches!(e, FxEvent::Hurt { .. })));
        assert!(vel.x.abs() < 0.01 && b.game.player().body.vel.x.abs() < 0.01);
        b.net.tick().unwrap();
    }
}

#[test]
fn creative_and_dead_players_get_no_mob_knockback_or_hurt_fx() {
    let mut w = arena(405);
    let b = &mut w.bench;
    creative(b);
    let at = feet(b);
    summon_east(b, at, 1.2);
    untouched(b, 40);
    // 中间不走拍，敌怪没有机会先出手。
    b.command("/gamemode survival".into(), |_| true).unwrap();
    b.mode = Mode::Survival;
    b.command("/kill".into(), |b| b.game.vitals_view().dead)
        .unwrap();
    b.frame(FrameInput::default());
    untouched(b, 10);
}

/// 不推进世界，让体征和生物到手。
fn settle_view(b: &mut Stepper) {
    catch_up(b);
    catch_up(b);
}

fn mobs(b: &Stepper) -> usize {
    let all = b.game.actor_instances(1.0);
    all.iter()
        .filter(|a| a.kind_name == MOB_WANDERER_KIND)
        .count()
}

#[test]
fn reviving_clears_the_campers_then_shelters_for_a_minute() {
    let mut w = arena(303);
    let b = &mut w.bench;
    let at = feet(b);
    let start = b.game.player().body.pos;
    let id = summon_east(b, at, 2.0);
    strike(b, id);
    let full = b.game.vitals_view().health;
    b.beats(80).unwrap();
    settle_view(b);
    assert!(b.game.vitals_view().health < full, "出过手，怪会打人");

    b.command("/kill".into(), |b| b.game.vitals_view().dead)
        .unwrap();
    assert!(b.game.request_remote_respawn());
    b.until("复活", |b| !b.game.vitals_view().dead).unwrap();
    let line = format!("/tp {} {} {}", start.x, start.y, start.z);
    b.command(line, |b| (b.game.player().body.pos - start).length() < 1.0)
        .unwrap();
    b.beats(1).unwrap();
    settle_view(b);
    assert_eq!(mobs(b), 0, "守在复活点旁的怪没了");
    summon_east(b, at, 2.0);
    b.beats(400).unwrap();
    settle_view(b);
    assert_eq!(b.game.vitals_view().health, full, "刚复活，新来的怪不盯人");
    b.beats(1000).unwrap();
    settle_view(b);
    assert!(b.game.vitals_view().health < full, "庇护过了照常追打");
}
