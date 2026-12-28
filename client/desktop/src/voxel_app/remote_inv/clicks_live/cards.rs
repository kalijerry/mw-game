//! 容量卡、反相卡和增程件：手持右键装进去，接口名单跟着变，接入点够得更远。

use super::rig::*;
use mw_net::RemotePage;
use mw_player::FrameInput;
use mw_ui::Screen;
use mw_world::{BlockRegistry, Coord};

const PORT_IN: [i32; 3] = [3, 0, 2];
const PORT_OUT: [i32; 3] = [-3, 0, 2];
const POINT: [i32; 3] = [-2, 1, 3];

fn list(rig: &mut Rig, port: [i32; 3]) -> (u8, bool, Vec<String>) {
    match rig.server_view(port).page {
        Some(RemotePage::Port {
            slots,
            invert,
            items,
            ..
        }) => (slots, invert, items),
        other => panic!("不是接口内容：{other:?}"),
    }
}

fn set(rig: &mut Rig, rel: [i32; 3], block: &str) {
    let pos = rig.at(rel);
    let id = rig.game.registry().lookup(block).expect(block);
    let line = format!("/setblock {} {} {} {block}", pos.x, pos.y, pos.z);
    rig.command(line, |r| r.game.block(pos) == Some(id));
}

/// 手持 `key` 右键一次。
fn use_with(rig: &mut Rig, key: &str, port: [i32; 3]) {
    rig.hold(key, 1);
    rig.use_block(port);
    rig.beats(10);
}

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

fn build(rig: &mut Rig) {
    rig.build();
    for x in [-3, 3] {
        set(rig, [x, 0, 3], "base:vault_line_light");
    }
    set(rig, PORT_IN, "base:vault_port_in");
    set(rig, PORT_OUT, "base:vault_port_out");
    set(rig, POINT, "base:vault_wireless_point");
    rig.beats(10);
}

#[test]
fn capacity_and_invert_cards_change_the_port_lists() {
    let mut rig = Rig::open();
    build(&mut rig);

    // 没装容量卡时只有一格，换一样就顶掉原来的。
    use_with(&mut rig, "dirt", PORT_OUT);
    use_with(&mut rig, "stone", PORT_OUT);
    assert_eq!(list(&mut rig, PORT_OUT), (1, false, vec!["stone".into()]));

    use_with(&mut rig, "vault_card_cap", PORT_OUT);
    assert_eq!(rig.count("vault_card_cap"), 0);
    use_with(&mut rig, "dirt", PORT_OUT);
    assert_eq!(list(&mut rig, PORT_OUT).2, ["stone", "dirt"]);
    // 两格占满，第三样加不进。
    use_with(&mut rig, "cobble", PORT_OUT);
    assert_eq!(list(&mut rig, PORT_OUT).2, ["stone", "dirt"]);

    // 反相卡只有导入口收。
    use_with(&mut rig, "vault_card_invert", PORT_OUT);
    assert_eq!(rig.count("vault_card_invert"), 1);
    use_with(&mut rig, "dirt", PORT_IN);
    use_with(&mut rig, "vault_card_invert", PORT_IN);
    assert_eq!(list(&mut rig, PORT_IN), (1, true, vec!["dirt".into()]));
    assert_eq!(rig.count("vault_card_invert"), 0);

    // 潜行空手取回卡，多出来的指定格一起收回。
    rig.empty_hand();
    sneak_use(&mut rig, PORT_OUT);
    rig.until("容量卡回背包", |r| r.count("vault_card_cap") == 1);
    assert_eq!(list(&mut rig, PORT_OUT), (1, false, vec!["stone".into()]));
}

#[test]
fn a_range_card_lets_the_pocket_terminal_reach_further() {
    let mut rig = Rig::open();
    build(&mut rig);
    // 没有枢纽核的小网最多 6 台设备，拆掉用不着的。
    for rel in [PORT_IN, PORT_OUT, [0, 1, 3], ENCODER, FEED, CABINET] {
        set(&mut rig, rel, "base:air");
    }
    rig.beats(20);
    let at = rig.at([0, 0, -15]);
    let floor = rig.at([0, -1, -15]);
    let stone = rig.game.registry().lookup("base:stone").unwrap();
    let click = FrameInput {
        use_pressed: true,
        use_held: true,
        ..FrameInput::default()
    };
    let walk_off = |rig: &mut Rig, to: [Coord; 3]| {
        let line = format!("/tp {} {} {}", to[0], to[1], to[2]);
        rig.command(line, |r| {
            (r.game.player().body.pos.z - to[2] as f64).abs() < 1.0
        });
        rig.beats(10);
    };
    let home = rig.at([0, 0, 0]);
    rig.command(
        format!("/setblock {} {} {} base:stone", floor.x, floor.y, floor.z),
        |r| r.game.block(floor) == Some(stone),
    );

    rig.hold("vault_tool_pocket", 1);
    let point = rig.at(POINT);
    walk_off(&mut rig, [at.x, at.y, at.z]);
    rig.until("接入点那块载入", |r| r.game.block(point).is_some());
    rig.frame(click);
    rig.beats(20);
    assert!(
        !matches!(rig.vui.ui.ui.screen, Screen::Vault(_)),
        "超过 16 格够不着"
    );

    walk_off(&mut rig, [home.x, home.y, home.z]);
    use_with(&mut rig, "vault_card_range", POINT);
    assert_eq!(rig.count("vault_card_range"), 0);
    assert!(
        !matches!(rig.vui.ui.ui.screen, Screen::Vault(_)),
        "装卡不开终端"
    );

    rig.hold("vault_tool_pocket", 0);
    walk_off(&mut rig, [at.x, at.y, at.z]);
    rig.until("接入点那块载入", |r| r.game.block(point).is_some());
    rig.frame(click);
    rig.until("开终端", |r| {
        matches!(r.vui.ui.ui.screen, Screen::Vault(_))
    });
}
