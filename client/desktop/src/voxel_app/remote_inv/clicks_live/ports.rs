//! 导入口和导出口的加速卡：手持卡右键装入，潜行空手右键取出；装着卡也能直接拆。

use super::rig::*;
use mw_net::RemotePage;
use mw_player::FrameInput;
use mw_world::BlockRegistry;

const PORT_IN: [i32; 3] = [3, 0, 2];
const PORT_OUT: [i32; 3] = [-3, 0, 2];
const CARD: &str = "vault_card_speed";

fn cards(rig: &mut Rig, port: [i32; 3]) -> u8 {
    match rig.server_view(port).page {
        Some(RemotePage::Port { cards, .. }) => cards,
        other => panic!("不是接口内容：{other:?}"),
    }
}

fn set(rig: &mut Rig, rel: [i32; 3], block: &str) {
    let pos = rig.at(rel);
    let id = rig.game.registry().lookup(block).expect(block);
    let line = format!("/setblock {} {} {} {block}", pos.x, pos.y, pos.z);
    rig.command(line, |r| r.game.block(pos) == Some(id));
}

/// 按住潜行对着设备正面按右键。
fn sneak_use(rig: &mut Rig, rel: [i32; 3]) {
    let [x, y, z] = rel.map(|v| v as f32);
    rig.aim([x + 0.5, y + 0.5, z]);
    let mut input = FrameInput::default();
    input.movement.sneak = true;
    // 服务端要先收到潜行的位姿，右键才按潜行算。位姿走另一条通道、服务端走拍时才收，
    // 所以边按住边走拍，和常开的服务端一样。
    for _ in 0..10 {
        rig.frame(input);
        rig.server_tick();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    input.use_pressed = true;
    input.use_held = true;
    rig.frame(input);
    rig.beats(4);
}

#[test]
fn clicks_fit_speed_cards_into_ports_and_take_them_back() {
    let mut rig = Rig::open();
    rig.build();
    for x in [-3, 3] {
        set(&mut rig, [x, 0, 3], "base:vault_line_light");
    }
    set(&mut rig, PORT_IN, "base:vault_port_in");
    set(&mut rig, PORT_OUT, "base:vault_port_out");
    rig.beats(10);

    for port in [PORT_IN, PORT_OUT] {
        rig.hold(CARD, 5);
        let before = rig.count(CARD);
        for n in 1..=4 {
            rig.use_block(port);
            rig.until("卡装进去", |r| r.count(CARD) == before - n);
        }
        // 装满了，再点不扣卡。
        rig.use_block(port);
        rig.beats(10);
        assert_eq!(rig.count(CARD), before - 4);
        assert_eq!(cards(&mut rig, port), 4);
        rig.until("提示速度", |r| {
            r.notices
                .iter()
                .any(|n| n.contains("4/4") && n.contains("128"))
        });

        rig.empty_hand();
        sneak_use(&mut rig, port);
        rig.until("卡回背包", |r| r.count(CARD) == before);
        assert_eq!(cards(&mut rig, port), 0);
        rig.notices.clear();
    }
}

/// 走到接口那格上把地上的东西捡起来。
fn walk_onto(rig: &mut Rig, rel: [i32; 3]) {
    let p = rig.at(rel);
    let (x, z) = (p.x as f64 + 0.5, p.z as f64 + 0.5);
    let line = format!("/tp {x} {} {z}", p.y);
    rig.command(line, |r| {
        let at = r.game.player().body.pos;
        (at.x - x).abs() < 0.1 && (at.z - z).abs() < 0.1
    });
    rig.beats(20);
}

/// 对着接口按住左键，直到它没了。
pub(super) fn dig(rig: &mut Rig, rel: [i32; 3]) {
    let [x, y, z] = rel.map(|v| v as f32);
    let pos = rig.at(rel);
    rig.aim([x + 0.5, y + 0.5, z]);
    // 不用 until：它插的空白帧会松开按住的键，挖掘进度归零。
    for _ in 0..600 {
        rig.frame(FrameInput {
            attack_held: true,
            ..Default::default()
        });
        rig.server_tick();
        if rig.game.block(pos) == Some(mw_world::AIR) {
            return;
        }
    }
    panic!("没拆掉；提示：{:?}", rig.notices);
}

#[test]
fn ports_holding_cards_can_be_mined_or_wrenched_off_and_drop_them() {
    let mut rig = Rig::open();
    rig.build();
    for x in [-3, 3] {
        set(&mut rig, [x, 0, 3], "base:vault_line_light");
    }
    set(&mut rig, PORT_IN, "base:vault_port_in");
    set(&mut rig, PORT_OUT, "base:vault_port_out");
    rig.beats(10);

    rig.hold(CARD, 7);
    for (port, n) in [(PORT_IN, 4), (PORT_OUT, 3)] {
        for _ in 0..n {
            let before = rig.count(CARD);
            rig.use_block(port);
            rig.until("卡装进去", |r| r.count(CARD) == before - 1);
        }
    }
    assert_eq!(rig.count(CARD), 0);

    // 空手按住左键挖掉导入口。
    rig.empty_hand();
    dig(&mut rig, PORT_IN);
    rig.beats(10);
    walk_onto(&mut rig, PORT_IN);
    rig.until("挖下来的卡捡回来", |r| r.count(CARD) == 4);

    // 拿扳手潜行右键拆掉导出口。
    walk_onto(&mut rig, [0, 0, 0]);
    rig.hold("wrench", 1);
    let pos = rig.at(PORT_OUT);
    sneak_use(&mut rig, PORT_OUT);
    rig.until("接口拆下", |r| r.game.block(pos) == Some(mw_world::AIR));
    rig.beats(10);
    walk_onto(&mut rig, PORT_OUT);
    rig.until("扳手拆下的卡捡回来", |r| r.count(CARD) == 7);
    rig.beats(20);
    assert_eq!(rig.count(CARD), 7, "不多");

    // 库网扳手潜行右键也一样。
    walk_onto(&mut rig, [0, 0, 0]);
    set(&mut rig, PORT_IN, "base:vault_port_in");
    rig.beats(10);
    rig.hold(CARD, 1);
    for _ in 0..2 {
        let before = rig.count(CARD);
        rig.use_block(PORT_IN);
        rig.until("卡装进去", |r| r.count(CARD) == before - 1);
    }
    rig.hold("vault_tool_wrench", 1);
    let pos = rig.at(PORT_IN);
    sneak_use(&mut rig, PORT_IN);
    rig.until("接口拆下", |r| r.game.block(pos) == Some(mw_world::AIR));
    rig.beats(10);
    walk_onto(&mut rig, PORT_IN);
    rig.until("库网扳手拆下的卡捡回来", |r| r.count(CARD) == 7);
}
