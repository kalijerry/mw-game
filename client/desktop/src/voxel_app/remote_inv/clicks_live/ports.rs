//! 导入口和导出口的加速卡：手持卡右键装入，潜行空手右键取出。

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
    for _ in 0..4 {
        rig.frame(input.clone());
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
