//! 信号卡、制作卡和模糊卡：手持右键装进接口，搬运跟着变。

use super::orders::{open_terminal, stocked, PLANKS};
use super::ports::dig;
use super::rig::*;
use mw_world::BlockRegistry;

const PORT_OUT: [i32; 3] = [-3, 0, 2];
const CHEST: [i32; 3] = [-3, 1, 2];

fn add_port(rig: &mut Rig) {
    rig.set_block([-3, 0, 3], "base:vault_line_light");
    rig.set_block(PORT_OUT, "base:vault_port_out");
    rig.set_block(CHEST, "base:chest");
    rig.beats(10);
}

/// 手持 `key` 右键接口一次。
fn use_on_port(rig: &mut Rig, key: &str) {
    rig.hold(key, 1);
    rig.use_block(PORT_OUT);
    rig.beats(10);
}

#[test]
fn a_signal_card_holds_the_port_until_the_lever_is_on() {
    let mut rig = stocked();
    add_port(&mut rig);
    use_on_port(&mut rig, "vault_card_signal");
    assert_eq!(rig.count("vault_card_signal"), 0);
    use_on_port(&mut rig, "plank");
    rig.beats(40);
    assert_eq!(rig.stored("plank"), PLANKS, "拉杆没开，一块不动");

    // 拉杆放在接口正面，只占格子中间靠下的一小块。
    rig.set_block([-3, 0, 1], "base:lever");
    rig.beats(10);
    rig.empty_hand();
    rig.aim([-2.5, 0.15, 1.5]);
    rig.right_click();
    let lever = rig.at([-3, 0, 1]);
    let on = rig.game.registry().lookup("base:lever_on").unwrap();
    rig.until("拉杆扳开", |r| r.game.block(lever) == Some(on));
    rig.beats(60);
    assert!(rig.stored("plank") < PLANKS, "拉杆开了就送");
}

#[test]
fn a_craft_card_orders_what_the_port_runs_out_of() {
    let mut rig = stocked();
    add_port(&mut rig);
    use_on_port(&mut rig, "stick");
    rig.beats(40);
    assert_eq!(rig.stored("plank"), PLANKS, "没装卡不下单");

    use_on_port(&mut rig, "vault_card_craft");
    assert_eq!(rig.count("vault_card_craft"), 0);
    rig.until("自动下单扣料", |r| r.stored("plank") < PLANKS);
    for _ in 0..40 {
        rig.beats(10);
    }
    // 做出来的都送进箱子，不会一直往下单把料耗光。
    assert!(rig.stored("plank") > 0, "只补一小批");
}

fn picks(rig: &mut Rig) -> u64 {
    let view = rig.server_view(TERM);
    let ours = view
        .lines
        .iter()
        .filter(|l| l.key.starts_with("stone_pick"));
    ours.map(|l| l.count).sum()
}

#[test]
fn a_fuzzy_card_also_sends_used_tools() {
    let mut rig = stocked();
    add_port(&mut rig);
    rig.hold("stone_pick", 1);
    rig.set_block([2, 0, 0], "base:stone");
    dig(&mut rig, [2, 0, 0]);
    rig.beats(10);
    open_terminal(&mut rig);
    let held = rig.vui.ui.with_survival(|s| s.inv.selected);
    let (bag, grid) = match &rig.vui.ui.ui.screen {
        mw_ui::Screen::Vault(s) => (s.bag_rect(held).unwrap(), s.grid_rect()),
        _ => panic!("终端窗口没开"),
    };
    rig.click(bag);
    rig.click(grid);
    rig.until("用过的镐存进去", |r| r.count("stone_pick") == 0);
    rig.close_window();

    use_on_port(&mut rig, "stone_pick");
    rig.beats(40);
    assert_eq!(picks(&mut rig), 1, "没装卡只认全新的");
    use_on_port(&mut rig, "vault_card_fuzzy");
    rig.until("旧镐送出去", |r| picks(r) == 0);
    assert_eq!(rig.count("stone_pick"), 1, "手里指定用的那把还在");
}
