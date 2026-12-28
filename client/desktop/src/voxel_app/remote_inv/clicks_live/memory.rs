//! 记忆卡：潜行右键抄下一个导出口或巨库的指定，右键贴给另一个。

use super::rig::*;
use mw_net::RemotePage;
use mw_player::FrameInput;
use mw_world::BlockRegistry;

const FROM: [i32; 3] = [3, 0, 2];
const TO: [i32; 3] = [-3, 0, 2];
const SIGNAL: [i32; 3] = [2, 1, 3];
const CORE: [i32; 3] = [-2, 1, 3];
const OTHER_CORE: [i32; 3] = [-1, 1, 3];
const CARD: &str = "vault_tool_memory";

fn locked(rig: &mut Rig, core: [i32; 3]) -> String {
    match rig.server_view(core).page {
        Some(RemotePage::Bulk { item, .. }) => item,
        other => panic!("不是巨库内容：{other:?}"),
    }
}

fn sends(rig: &mut Rig, port: [i32; 3]) -> String {
    match rig.server_view(port).page {
        Some(RemotePage::Port { items, .. }) => items.concat(),
        other => panic!("不是接口内容：{other:?}"),
    }
}

fn watches(rig: &mut Rig) -> String {
    match rig.server_view(SIGNAL).page {
        Some(RemotePage::Signal { item, .. }) => item,
        other => panic!("不是信号口内容：{other:?}"),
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
    for _ in 0..4 {
        rig.frame(input);
    }
    input.use_pressed = true;
    input.use_held = true;
    rig.frame(input);
    rig.beats(4);
}

#[test]
fn a_memory_card_copies_one_port_setup_onto_another() {
    let mut rig = Rig::open();
    rig.build();
    for x in [-3, 3] {
        set(&mut rig, [x, 0, 3], "base:vault_line_light");
    }
    set(&mut rig, FROM, "base:vault_port_out");
    set(&mut rig, TO, "base:vault_port_out");
    set(&mut rig, SIGNAL, "base:vault_port_signal");
    set(&mut rig, CORE, "base:vault_bulk_core");
    set(&mut rig, OTHER_CORE, "base:vault_bulk_core");
    rig.beats(10);

    rig.hold("dirt", 1);
    rig.use_block(FROM);
    rig.beats(10);
    assert_eq!(sends(&mut rig, FROM), "dirt");
    assert_eq!(sends(&mut rig, TO), "");

    rig.hold(CARD, 1);
    // 空卡贴不出东西。
    rig.use_block(TO);
    rig.beats(10);
    assert_eq!(sends(&mut rig, TO), "");

    sneak_use(&mut rig, FROM);
    rig.beats(10);
    assert_eq!(sends(&mut rig, FROM), "dirt", "抄卡不改来源");
    rig.use_block(TO);
    rig.beats(10);
    assert_eq!(sends(&mut rig, TO), "dirt");
    assert_eq!(rig.count(CARD), 1);

    // 导出口的设置贴不到信号口上。
    rig.use_block(SIGNAL);
    rig.beats(10);
    assert_eq!(watches(&mut rig), "");

    // 巨库的指定物品同样能抄贴。
    rig.hold("stone", 1);
    rig.use_block(CORE);
    rig.until("巨库指定", |r| locked(r, CORE) == "stone");
    rig.hold(CARD, 1);
    sneak_use(&mut rig, CORE);
    rig.beats(10);
    rig.use_block(OTHER_CORE);
    rig.until("贴到另一座", |r| locked(r, OTHER_CORE) == "stone");
}
