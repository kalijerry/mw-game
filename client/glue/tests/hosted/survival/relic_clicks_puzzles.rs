//! 右键宝库谜题：导线转向点亮谜题灯，裂纹墙顶地要拿镐才凿得开。期望值按旧单机的板面规则手推。
use super::life_campfire::aim_block;
use crate::{creative, right_click, world};
use mw_net_glue::Stepper;
use mw_world::{BlockRegistry, AIR};

/// 一格现在是 `name`（先等客户端看到此刻为止的改动）。
fn is(b: &mut Stepper, rel: [i32; 3], name: &str) {
    let at = b.at(rel[0], rel[1], rel[2]);
    b.sync(at).unwrap();
    let got = b.game.block(at).and_then(|id| b.game.registry().def(id));
    assert_eq!(got.map(|d| d.name.as_str()), Some(name), "{rel:?}");
}

/// 对着 `rel` 右键一次。
fn click_at(b: &mut Stepper, rel: [i32; 3]) {
    aim_block(b, rel);
    let at = b.at(rel[0], rel[1], rel[2]);
    right_click(b, at);
}

/// 板面标记在 (-3,0,0)，第 0 行是 z=1、从 x=-2 起：灯、竖直线、电源、竖直线、灯。
/// 直线导线原本南北向，各转一次变东西向才接到两侧。
#[test]
fn clicking_wires_turns_them_until_every_lamp_is_lit() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.set([-3, 0, 0], "base:vault_board_circuit").unwrap();
    let row = [
        "base:vault_lamp",
        "base:vault_wire_straight",
        "base:vault_source",
        "base:vault_wire_straight",
        "base:vault_lamp",
    ];
    for (x, name) in (-2..).zip(row) {
        b.set([x, 0, 1], name).unwrap();
    }
    let (left, west, east, right) = ([-2, 0, 1], [-1, 0, 1], [1, 0, 1], [2, 0, 1]);

    click_at(b, west);
    is(b, west, "base:vault_wire_straight_r1");
    is(b, left, "base:vault_lamp_lit");
    is(b, right, "base:vault_lamp");

    click_at(b, east);
    is(b, east, "base:vault_wire_straight_r1");
    is(b, left, "base:vault_lamp_lit");
    is(b, right, "base:vault_lamp_lit");
    let solved = "全部灯都亮了，电路接通";
    b.until("接通提示", |b| b.net.told.iter().any(|t| t == solved))
        .unwrap();

    // 再转一次又成南北向，这一侧的灯灭掉。
    click_at(b, east);
    is(b, east, "base:vault_wire_straight_r2");
    is(b, right, "base:vault_lamp");
    is(b, left, "base:vault_lamp_lit");
}

const CRACKED: [&str; 3] = [
    "base:vault_wall_cracked",
    "base:vault_ceiling_cracked",
    "base:vault_floor_cracked",
];
const WALL: [i32; 3] = [1, 0, 0];

#[test]
fn cracked_surfaces_need_a_held_pickaxe() {
    let mut w = world(2026);
    let b = &mut w.bench;
    for name in CRACKED {
        b.set(WALL, name).unwrap();
        click_at(b, WALL);
        is(b, WALL, name);
    }
    b.hold("wooden_pick", 1).unwrap();
    for name in CRACKED {
        b.set(WALL, name).unwrap();
        click_at(b, WALL);
        let at = b.at(WALL[0], WALL[1], WALL[2]);
        assert_eq!(b.game.block(at), Some(AIR), "{name}");
    }
    b.until("凿开提示", |b| {
        b.net.told.iter().any(|t| t == "裂纹表面被凿开了")
    })
    .unwrap();
}

#[test]
fn creative_mode_counts_as_holding_a_pickaxe() {
    let mut w = world(2026);
    let b = &mut w.bench;
    creative(b);
    b.set(WALL, CRACKED[0]).unwrap();
    click_at(b, WALL);
    is(b, WALL, "base:air");
}
