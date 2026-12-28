//! 带耐久的工具：用点击放进外接箱子，在终端里看到、取出、再存进盘，耐久不变。

use super::rig::*;
use mw_items::{ItemStack, TOOL_WEAR_KEY};
use mw_player::FrameInput;
use mw_ui::slots::{Region, Target};
use mw_ui::{Rect, Screen, VaultScreen};

/// 铜矿锤只在合成时掉耐久，这里用同样带耐久的铜镐（copper_pick），敲一下就有损耗。
const TOOL: &str = "copper_pick";
const PORT: [i32; 3] = [-3, 0, 3];
const BOX: [i32; 3] = [-3, 0, 2];

fn vault(rig: &Rig) -> &VaultScreen {
    match &rig.vui.ui.ui.screen {
        Screen::Vault(s) => s,
        _ => panic!("终端窗口没开"),
    }
}

/// 终端网格里工具那一格。
fn row(rig: &Rig) -> Option<usize> {
    let name = tool_name(rig);
    vault(rig).rows().iter().position(|r| r.name == name)
}

fn tool_name(rig: &Rig) -> String {
    let id = rig.game.items().id(TOOL).unwrap();
    mw_play::i18n::item_def_name(rig.game.items().get(id))
}

fn open_terminal(rig: &mut Rig) {
    rig.empty_hand();
    rig.use_block(TERM);
    rig.until("开终端", |r| {
        matches!(r.vui.ui.ui.screen, Screen::Vault(_))
    });
}

/// 背包里那把工具所在的格和内容。
fn carried(rig: &mut Rig) -> Option<(usize, ItemStack)> {
    let id = rig.game.items().id(TOOL).unwrap();
    rig.vui.ui.with_survival(|s| {
        let slots = s.inv.inv.slots().iter().enumerate();
        slots
            .filter_map(|(i, s)| Some((i, (*s)?)))
            .find(|(_, s)| s.item == id)
    })
}

fn wear(rig: &mut Rig) -> Vec<u8> {
    let (_, stack) = carried(rig).expect("工具在背包里");
    rig.game
        .items()
        .entry(stack, TOOL_WEAR_KEY)
        .expect("有损耗")
}

/// 箱子窗口里某一格的位置。
fn slot_rect(rig: &Rig, region: Region, index: usize) -> Rect {
    let Screen::Machine(s) = &rig.vui.ui.ui.screen else {
        panic!("箱子窗口没开");
    };
    let want = Target { region, index };
    let found = s.panel.slots.iter().find(|(_, t)| *t == want);
    found.expect("有这一格").0
}

fn click_row(rig: &mut Rig) {
    let cell = vault(rig).cell_rect(row(rig).expect("终端里列出了工具"));
    rig.click(cell);
    rig.until("工具进背包", |r| carried(r).is_some());
}

#[test]
fn a_worn_tool_shows_in_the_terminal_and_survives_taking_and_storing() {
    let mut rig = Rig::open();
    rig.build();
    rig.command(
        format!("/setblock {} base:vault_port_ext", xyz(&rig, PORT)),
        |r| r.game.block(r.at(PORT)).is_some_and(|b| b != mw_world::AIR),
    );
    rig.command(format!("/setblock {} base:chest", xyz(&rig, BOX)), |r| {
        r.game.block(r.at(BOX)).is_some_and(|b| b != mw_world::AIR)
    });
    rig.hold("vault_disk_1", 1);
    rig.use_block(RACK);
    rig.until("盘离手", |r| r.count("vault_disk_1") == 0);

    // 拿工具敲一块石头，让它掉点耐久。
    rig.hold(TOOL, 1);
    let floor = rig.at([0, -1, 1]);
    rig.aim([0.5, 0.0, 1.5]);
    // 不用 until：它在两次判断之间插空白帧，按住的键一松挖掘进度就归零。
    let held_tool = rig.vui.ui.with_survival(|s| mw_play::held_mining_tool(&s));
    for _ in 0..400 {
        // 正式客户端由远端推进补上手持工具，这里的单帧要自己带。
        rig.frame(FrameInput {
            attack_held: true,
            held_tool,
            ..Default::default()
        });
        rig.server_tick();
        if rig.game.block(floor) == Some(mw_world::AIR) {
            break;
        }
    }
    assert_eq!(rig.game.block(floor), Some(mw_world::AIR), "石头没敲掉");
    let worn_in_bag = |r: &mut Rig| {
        let held = carried(r).map(|(_, s)| s);
        held.is_some_and(|s| r.game.items().entry(s, TOOL_WEAR_KEY).is_some())
    };
    for _ in 0..50 {
        if worn_in_bag(&mut rig) {
            break;
        }
        rig.beats(1);
    }
    let worn = wear(&mut rig);

    // 用鼠标把工具放进箱子。
    let from = carried(&mut rig).unwrap().0;
    rig.empty_hand();
    // 刚挖完就右键会撞上服务端的操作冷却。
    rig.beats(30);
    rig.use_block(BOX);
    rig.until("开箱子", |r| {
        matches!(r.vui.ui.ui.screen, Screen::Machine(_))
    });
    let pick = slot_rect(&rig, Region::Player, from);
    rig.click(pick);
    let put = slot_rect(&rig, Region::Machine, 0);
    rig.click(put);
    rig.until("工具离开背包", |r| carried(r).is_none());
    rig.beats(5);
    rig.close_window();

    // 终端看得到箱子里这把，点一下取出来。
    open_terminal(&mut rig);
    rig.until("终端列出工具", |r| row(r).is_some());
    click_row(&mut rig);
    assert_eq!(wear(&mut rig), worn);
    rig.until("终端里没有了", |r| row(r).is_none());

    // 点背包格拿起来，点网格存进盘。
    let held = carried(&mut rig).unwrap().0;
    let (bag, grid) = (vault(&rig).bag_rect(held).unwrap(), vault(&rig).grid_rect());
    rig.click(bag);
    rig.click(grid);
    rig.until("存进盘", |r| carried(r).is_none() && row(r).is_some());
    rig.close_window();
    open_terminal(&mut rig);
    rig.until("重开后还在", |r| row(r).is_some());
    click_row(&mut rig);
    assert_eq!(wear(&mut rig), worn);
    rig.close_window();
}

fn xyz(rig: &Rig, rel: [i32; 3]) -> String {
    let p = rig.at(rel);
    format!("{} {} {}", p.x, p.y, p.z)
}
