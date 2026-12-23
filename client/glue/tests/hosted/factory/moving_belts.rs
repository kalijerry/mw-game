//! 机械臂、传送带和采石机手放下去，四个朝向：刚放下和存档重开后货都要走到头（#3699）。
use super::moving_kit::{reopen, DIRS, WAYS};
use crate::kit::{fill, held, run_ms};
use crate::world;
use mw_net_glue::Stepper;

/// 手拿 `name` 点 `point` 所在的面，应当在 `cell` 放出朝 `way` 的那个变体。
fn place_by_hand(b: &mut Stepper, way: usize, point: [f32; 3], cell: [i32; 3], name: &str) {
    b.hold(name, 1).unwrap();
    b.aim(point);
    b.click().unwrap();
    let pos = b.at(cell[0], cell[1], cell[2]);
    let want = b.block_id(&format!("base:{name}{}", WAYS[way]));
    b.until("手放的朝向", |b| b.game.block(pos) == Some(want))
        .unwrap();
}

/// 人站在原地面朝货物去向：机械臂、传送带、机械臂从远往近点地面放，再摆两头的箱子。
fn line(way: usize, reload: bool) {
    let mut w = world(7);
    let dir = DIRS[way];
    let cell = |k: i32, y: i32| [dir[0] * k, y, dir[2] * k];
    let side = [dir[2].abs(), 0, dir[0].abs()];
    let b = &mut w.bench;
    for k in 1..=5 {
        b.set(cell(k, -1), "base:stone").unwrap();
        for y in 0..=2 {
            b.set(cell(k, y), "base:air").unwrap();
        }
    }
    let parts = [(4, "robot_arm"), (3, "conveyor"), (2, "robot_arm")];
    for (k, name) in parts {
        let at = cell(k, 0);
        let floor = [at[0] as f32 + 0.5, 0.0, at[2] as f32 + 0.5];
        place_by_hand(b, way, floor, at, name);
    }
    b.set(cell(1, 0), "base:chest").unwrap();
    b.set(cell(5, 0), "base:chest").unwrap();
    let hub = [dir[0] * 3 + side[0], 0, dir[2] * 3 + side[2]];
    b.set(hub, "base:wind_hub").unwrap();
    let (a, z) = (cell(1, 0), cell(5, 0));
    let (from, to) = (b.at(a[0], a[1], a[2]), b.at(z[0], z[1], z[2]));
    fill(b, from, "iron_ore", 8);
    if reload {
        run_ms(b, 2_000);
        w = reopen(w);
    }
    let b = &mut w.bench;
    run_ms(b, 60_000);
    // 远端箱子被机械臂挡着看不见，运完把中间拆掉再数。
    for (k, _) in parts {
        b.set(cell(k, 0), "base:air").unwrap();
    }
    assert_eq!(held(b, from, "iron_ore"), 0, "原料箱应当搬空");
    assert_eq!(held(b, to, "iron_ore"), 8, "货应当运到另一头");
}

#[test]
fn a_hand_placed_belt_line_carries_north_variant() {
    line(0, false);
}
#[test]
fn a_hand_placed_belt_line_carries_east_variant() {
    line(1, false);
}
#[test]
fn a_hand_placed_belt_line_carries_south_variant() {
    line(2, false);
}
#[test]
fn a_hand_placed_belt_line_carries_west_variant() {
    line(3, false);
}
#[test]
fn a_reopened_belt_line_keeps_carrying_north_variant() {
    line(0, true);
}
#[test]
fn a_reopened_belt_line_keeps_carrying_east_variant() {
    line(1, true);
}
#[test]
fn a_reopened_belt_line_keeps_carrying_south_variant() {
    line(2, true);
}
#[test]
fn a_reopened_belt_line_keeps_carrying_west_variant() {
    line(3, true);
}

/// 点身前一块石头的近侧面放下采石机，再把石头换成箱子。脚下那一层只摆三块石头，三块圆石都要进箱子。
fn quarry(way: usize, reload: bool) {
    let mut w = world(7);
    let dir = DIRS[way];
    let b = &mut w.bench;
    let at = [dir[0] * 2, 1, dir[2] * 2];
    let out = [dir[0] * 3, 1, dir[2] * 3];
    for k in 1..=2 {
        for y in 0..=2 {
            b.set([dir[0] * k, y, dir[2] * k], "base:air").unwrap();
        }
    }
    // 箱子右键会打开，先用石头当靠背。
    b.set(out, "base:stone").unwrap();
    let face = [
        out[0] as f32 + 0.5 - 0.5 * dir[0] as f32,
        1.4,
        out[2] as f32 + 0.5 - 0.5 * dir[2] as f32,
    ];
    place_by_hand(b, way, face, at, "quarry");
    b.set(out, "base:air").unwrap();
    b.set(out, "base:chest").unwrap();
    for [x, z] in [[2, -2], [2, 2], [-2, 2]] {
        b.set([at[0] + x, 0, at[2] + z], "base:stone").unwrap();
    }
    b.set(
        [at[0] + dir[2].abs(), 1, at[2] + dir[0].abs()],
        "base:wind_hub",
    )
    .unwrap();
    if reload {
        w = reopen(w);
    }
    let b = &mut w.bench;
    run_ms(b, 12_000);
    let to = b.at(out[0], out[1], out[2]);
    for [x, z] in [[2, -2], [2, 2], [-2, 2]] {
        let p = b.at(at[0] + x, 0, at[2] + z);
        b.sync(p).unwrap();
        assert_eq!(b.game.block(p), Some(mw_world::AIR), "三块石头都该挖掉");
    }
    // 往下挖还会碰到天然石层，所以只查下限。
    assert!(held(b, to, "cobble") >= 3, "三块圆石要进箱子");
}

#[test]
fn a_hand_placed_quarry_delivers_in_each_direction() {
    for way in 0..4 {
        quarry(way, false);
    }
}
#[test]
fn a_reopened_quarry_delivers_in_each_direction() {
    for way in 0..4 {
        quarry(way, true);
    }
}
