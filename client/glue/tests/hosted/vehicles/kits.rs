//! “整车”物品：右键空地放下，坐上去就能开；放不下时物品还在手里。
use super::carry::{corner, drive, fill, plain};
use crate::World;
use mw_net_glue::Stepper;

/// 对着 `aim` 右键放下手里的整车，等它落稳。
pub(super) fn put_down(b: &mut Stepper, kit: &str, aim: [f32; 3]) {
    b.hold(kit, 1).unwrap();
    b.aim(aim);
    b.click().unwrap();
    b.until("放下了", |b| {
        !b.game.vehicles().is_empty() && b.count(kit) == 0
    })
    .unwrap();
    assert_eq!(b.game.vehicles().len(), 1, "只该有一辆");
    b.beats(60).unwrap();
}

/// 场上唯一那一辆的位置。
fn place(b: &Stepper) -> [f64; 3] {
    let key = b.game.vehicles()[0];
    b.game.vehicle_pose(key).unwrap().at
}

/// 站到场上唯一那一辆的驾驶座旁边，对准它右键坐上去。
pub(super) fn board(b: &mut Stepper) {
    let key = b.game.vehicles()[0];
    let near = |b: &Stepper, at| b.game.deck_point(key.0, at).unwrap().as_vec3();
    let [x, y, z] = near(b, [1.5, 0.05, 0.5]).to_array();
    b.command(format!("/tp {x} {y} {z}"), |b| b.game.on_space().is_some())
        .unwrap();
    // 传送上去不穿过地板，也不落到别处。
    let (on, at) = b.game.on_space().unwrap();
    let off = at.distance(glam::dvec3(1.5, 0.0, 0.5));
    assert!(on == key && off < 0.2, "落在 {on:?} 的 {at}");
    b.beats(10).unwrap();
    let seat = near(b, [0.5, 0.5, 0.5]) - corner(b);
    b.aim(seat.to_array());
    b.click().unwrap();
    b.until("坐上去", |b| b.game.driving() == Some(key))
        .unwrap();
}

/// 坐上去往前（北）开 `beats` 拍，返回开之前和之后的位置。
pub(super) fn board_and_drive(b: &mut Stepper, beats: usize) -> [[f64; 3]; 2] {
    board(b);
    let start = place(b);
    drive(b, beats);
    let now = place(b);
    assert!(now[2] < start[2] - 2.0, "没往前开：{start:?} -> {now:?}");
    [start, now]
}

#[test]
fn a_truck_kit_becomes_a_truck_you_can_drive() {
    let World {
        bench: mut b, _tmp, ..
    } = plain();
    put_down(&mut b, "vehicle_kit_truck", [0.5, 1.0, -2.5]);
    board_and_drive(&mut b, 40);
}

/// 造船厂交出来的就是这件“整船”：站在岸上对着水面右键下水，浮得住，能往前开。
#[test]
fn a_boat_kit_is_launched_from_the_quay_and_sails() {
    let World {
        bench: mut b, _tmp, ..
    } = plain();
    // 岸和水面一样高，水深三格。
    fill(&mut b, [-6, -2, -30], [6, 0, -1], "base:water");
    put_down(&mut b, "vehicle_kit_boat", [0.5, 1.0, -2.5]);
    // 沉到底的话，核心会在池底附近。
    let surface = f64::from(corner(&b).y) + 1.0;
    let [start, now] = board_and_drive(&mut b, 60);
    for at in [start, now] {
        assert!(at[1] > surface - 2.0, "没浮住：{at:?}，水面 {surface}");
    }
}

#[test]
fn a_blocked_kit_stays_in_hand() {
    let World {
        bench: mut b, _tmp, ..
    } = plain();
    fill(&mut b, [-1, 1, -6], [1, 12, -6], "base:stone");
    b.hold("vehicle_kit_car", 1).unwrap();
    b.aim([0.5, 1.0, -2.5]);
    b.click().unwrap();
    b.until("说明为什么放不下", |b| !b.notices.is_empty())
        .unwrap();
    assert_eq!(b.count("vehicle_kit_car"), 1);
    assert!(b.game.vehicles().is_empty());
}
