//! 小船从头到尾：放出去、右键上去、开一段、潜行下来、左键收回背包。
use super::carry::{corner, drive, fill, moving, plain, stood};
use crate::World;
use glam::Vec3;
use mw_net_glue::Stepper;
use mw_play::vehicles::BOAT_KIND;
use mw_player::FrameInput;

fn actor(b: &Stepper, kind: &str) -> Option<(u64, Vec3)> {
    let all = b.game.actor_instances(1.0);
    let found = all.iter().find(|a| a.kind_name == kind)?;
    Some((found.id, glam::DVec3::from(found.pos).as_vec3()))
}

/// 准星对准 `kind` 的那一个。
fn aim_at(b: &mut Stepper, kind: &str) {
    let (_, at) = actor(b, kind).expect(kind);
    b.aim((at + Vec3::Y * 0.3 - corner(b)).to_array());
}

/// 把手里的 `item` 放到 `aim`，再右键坐上去。
fn put_and_board(b: &mut Stepper, item: &str, kind: &str, aim: [f32; 3]) -> u64 {
    b.hold(item, 1).unwrap();
    b.aim(aim);
    b.click().unwrap();
    b.until("放下了", |b| {
        actor(b, kind).is_some() && b.count(item) == 0
    })
    .unwrap();
    b.beats(5).unwrap();
    let (id, _) = actor(b, kind).unwrap();
    aim_at(b, kind);
    b.click().unwrap();
    b.until("上去了", |b| b.game.riding() == Some(id)).unwrap();
    id
}

/// 潜行下来，它留在原处；再左键收回背包。
fn leave_and_take_back(b: &mut Stepper, kind: &str, item: &str) {
    b.frame(moving(0.0, true));
    b.until("下来了", |b| b.game.riding().is_none()).unwrap();
    b.beats(20).unwrap();
    aim_at(b, kind);
    b.frame(FrameInput {
        attack_held: true,
        ..Default::default()
    });
    b.until("收回背包", |b| {
        actor(b, kind).is_none() && b.count(item) == 1
    })
    .unwrap();
}

#[test]
fn a_boat_is_placed_rowed_left_and_taken_back() {
    let World {
        bench: mut b, _tmp, ..
    } = plain();
    fill(&mut b, [-2, 0, -9], [2, 0, -1], "base:water");
    // 向北俯视水面放船。
    let id = put_and_board(&mut b, "boat", BOAT_KIND, [0.5, 0.9, -2.5]);

    let start = stood(&b);
    drive(&mut b, 40);
    let now = stood(&b);
    assert!(start.z - now.z > 3.0, "{start} -> {now}");
    let (same, at) = actor(&b, BOAT_KIND).unwrap();
    assert_eq!(same, id);
    let apart = (at - corner(&b)).distance(now);
    assert!(apart < 0.8, "人要在船上，差了 {apart}");

    leave_and_take_back(&mut b, BOAT_KIND, "boat");
}
