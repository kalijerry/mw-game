//! 生物下落：悬空的生物和敌怪按底座统一重力往下掉（#3351）。
use crate::{creative, world, World};
use mw_net_glue::Stepper;
use mw_player::FrameInput;
use mw_world::{Coord, AIR};
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

/// 只走帧、不推进世界，让客户端收齐服务端此刻的生物。生物每 250 毫秒问一次。
pub(super) fn catch_up(b: &mut Stepper) {
    let until = Instant::now() + Duration::from_millis(600);
    while Instant::now() < until {
        b.frame(FrameInput::default());
    }
}

fn ids(b: &Stepper, kind: &str) -> BTreeSet<u64> {
    let all = b.game.actor_instances(1.0);
    all.iter()
        .filter(|a| a.kind_name == kind)
        .map(|a| a.id)
        .collect()
}

/// 在相对出生点的一格里召一只常驻生物。返回编号和脚位（毫米）。
pub(super) fn summon(b: &mut Stepper, kind: &str, rel: [i32; 3]) -> (u64, [Coord; 3]) {
    let p = b.at(rel[0], rel[1], rel[2]);
    let mm = [p.x * 1_000 + 500, p.y * 1_000, p.z * 1_000 + 500];
    let before = ids(b, kind);
    let [x, z] = [p.x, p.z].map(|v| v as f64 + 0.5);
    let line = format!("/summon {kind} {x} {} {z} persistent", p.y);
    let mut found = None;
    b.command(line, |b| {
        found = ids(b, kind).difference(&before).next().copied();
        found.is_some()
    })
    .unwrap();
    (found.unwrap(), mm)
}

/// 生物的脚位（毫米）和速度（毫米每秒）。
pub(super) fn pose(b: &Stepper, id: u64) -> ([Coord; 3], [i32; 3]) {
    let pose = b.game.actor_record(id).expect("还在").pose;
    (pose.pos_mm, pose.vel_mm_s)
}

/// 创造模式（敌怪不追人），出生点上方清空。
fn open_sky() -> World {
    let mut w = world(2026);
    let b = &mut w.bench;
    creative(b);
    for dx in -2..=2 {
        for dz in -2..=2 {
            for dy in 3..=10 {
                b.set([dx, dy, dz], "base:air").unwrap();
            }
        }
    }
    assert_eq!(b.game.block(b.at(0, 8, 0)), Some(AIR));
    w
}

#[test]
fn creatures_and_mobs_gain_speed_at_the_shared_gravity() {
    let mut w = open_sky();
    let b = &mut w.bench;
    let kinds = [("base:wanderer", 2), ("base:mob_wanderer", -2)];
    let spawned = kinds.map(|(kind, dx)| (kind, summon(b, kind, [dx, 8, 0])));
    b.beats(10).unwrap();
    catch_up(b);
    for (kind, (id, mm)) in spawned {
        let (at, vel) = pose(b, id);
        let dropped = mm[1] - at[1];
        // 半秒自由落体 2.5 格、速度 10 格每秒；积分步界错开时差一步。
        assert!((2_000..=3_100).contains(&dropped), "{kind} 掉了 {dropped}");
        let vy = vel[1];
        assert!((-11_000..=-9_000).contains(&vy), "{kind} 速度 {vy}");
    }
}

#[test]
fn a_mob_left_in_the_air_drops_to_the_ground() {
    let mut w = open_sky();
    let b = &mut w.bench;
    let (id, mm) = summon(b, "base:mob_wanderer", [2, 8, 0]);
    b.beats(1).unwrap();
    catch_up(b);
    assert!(pose(b, id).0[1] < mm[1], "这一步就开始往下掉");
    b.beats(60).unwrap();
    catch_up(b);
    let landed = pose(b, id).0[1];
    assert!(landed < mm[1] - 3_000, "掉了下来：{landed}");
    b.beats(10).unwrap();
    catch_up(b);
    let later = pose(b, id).0[1];
    assert!((later - landed).abs() <= 1_000, "落地后不再下坠");
}
