//! 样板：编码终端里写卡，供料终端里放进装配台、取出、放回。

use super::rig::*;
use mw_net::RemotePage;
use mw_ui::Screen;

const BLANK: &str = "vault_rcard_blank";
const CARD: &str = "vault_rcard_asm";

/// 在编码终端窗口里摆出“两块木板出木棍”并点写入。
fn write_stick_card(rig: &mut Rig) {
    rig.hold(BLANK, 1);
    rig.use_block(ENCODER);
    rig.until("开编码窗口", |r| {
        matches!(r.vui.ui.ui.screen, Screen::Pattern(_))
    });
    let plank = rig.game.items().id("plank").unwrap();
    let name = mw_play::i18n::item_def_name(rig.game.items().get(plank));
    let search = pattern(rig).search_rect();
    rig.click(search);
    rig.type_text(&name);
    // 搜索结果里同名的不止一种，逐个点到放进去的确实是木板为止。
    let picked = (0..18).any(|i| {
        let (pick, cell) = (pattern(rig).pick_rect(i), pattern(rig).input_rect(0));
        rig.click(pick);
        rig.click(cell);
        pattern(rig).cells().inputs[0] == Some((plank.0, 1))
    });
    assert!(picked, "搜不到木板");
    let below = pattern(rig).input_rect(3);
    rig.click(below);
    rig.until("预览出成品", |r| pattern(r).status().result.is_some());
    let write = pattern(rig).write_rect();
    rig.click(write);
    rig.until("卡写好", |r| r.count(CARD) == 1);
    assert_eq!(rig.count(BLANK), 0);
    rig.close_window();
}

fn pattern(rig: &mut Rig) -> &mw_ui::PatternScreen {
    match &rig.vui.ui.ui.screen {
        Screen::Pattern(s) => s,
        _ => panic!("编码窗口没开"),
    }
}

/// 点装配台的第一个卡槽。
fn click_card_slot(rig: &mut Rig) {
    let rect = match &rig.vui.ui.ui.screen {
        Screen::Providers(s) => s.slot_rect(0, 0),
        _ => panic!("供料窗口没开"),
    };
    rig.click(rect);
}

fn card_in_provider(rig: &mut Rig) -> bool {
    match rig.server_view(FEED).page {
        Some(RemotePage::Providers(list)) => list[0].cards[0].is_some(),
        other => panic!("不是供料内容：{other:?}"),
    }
}

/// 窗口按定时刷新换内容；看到卡槽变了再点下一下。
fn shows_card(rig: &mut Rig, filled: bool) {
    rig.until("窗口里的卡槽更新", |r| match &r.vui.ui.ui.screen {
        Screen::Providers(s) => s.groups()[0].slots[0].is_some() == filled,
        _ => false,
    });
}

/// 写一张木棍卡并点进装配台，供料窗口留着开。
pub(super) fn load_stick_card(rig: &mut Rig) {
    write_stick_card(rig);
    rig.hold(CARD, 1);
    rig.use_block(FEED);
    rig.until("开供料窗口", |r| {
        matches!(r.vui.ui.ui.screen, Screen::Providers(_))
    });
    click_card_slot(rig);
    rig.until("卡放进去", |r| r.count(CARD) == 0);
}

#[test]
fn clicks_write_a_pattern_card_take_it_out_and_put_it_back() {
    let mut rig = Rig::open();
    rig.build();
    load_stick_card(&mut rig);
    assert!(card_in_provider(&mut rig));
    shows_card(&mut rig, true);
    click_card_slot(&mut rig);
    rig.until("卡取回来", |r| r.count(CARD) == 1);
    assert!(!card_in_provider(&mut rig));
    shows_card(&mut rig, false);
    click_card_slot(&mut rig);
    rig.until("卡放回去", |r| r.count(CARD) == 0);
    assert!(card_in_provider(&mut rig));
    rig.close_window();
}

/// 另放一台挨着线缆的装配台，正面朝着玩家。
const ASM: [i32; 3] = [-3, 0, 2];

fn asm_filled(rig: &mut Rig, filled: bool) {
    rig.until("装配台窗口里的卡位", |r| {
        match &r.vui.ui.ui.screen {
            Screen::Providers(s) => s.is_home() && s.groups()[0].slots[0].is_some() == filled,
            _ => false,
        }
    });
}

#[test]
fn a_card_goes_into_an_assembler_by_hand_and_from_its_own_window() {
    let mut rig = Rig::open();
    rig.build();
    rig.set_block(ASM, "base:vault_assembler");
    rig.set_block([-3, 0, 3], "base:vault_line_light");
    rig.beats(10);
    write_stick_card(&mut rig);
    rig.hold(CARD, 1);
    rig.use_block(ASM);
    rig.until("右键直接放进去", |r| r.count(CARD) == 0);

    rig.empty_hand();
    rig.use_block(ASM);
    asm_filled(&mut rig, true);
    click_card_slot(&mut rig);
    rig.until("卡取回背包", |r| r.count(CARD) == 1);
    asm_filled(&mut rig, false);

    // 从背包里拿起卡，点到空卡位上。
    let card = rig.game.items().id(CARD).unwrap();
    let held = rig.vui.ui.with_survival(|s| {
        (0..s.inv.inv.len()).find(|&i| s.inv.inv.get(i).is_some_and(|st| st.item == card))
    });
    let rect = match &rig.vui.ui.ui.screen {
        Screen::Providers(s) => s.bag_slot_rect(held.expect("卡在背包里")),
        _ => None,
    };
    rig.click(rect.expect("窗口带背包"));
    click_card_slot(&mut rig);
    rig.until("卡从背包放进去", |r| r.count(CARD) == 0);
    asm_filled(&mut rig, true);
    rig.close_window();
}

#[test]
fn a_terminal_off_the_network_says_why() {
    let mut rig = Rig::open();
    rig.build();
    rig.set_block([-3, 1, 2], "base:vault_term_feed");
    rig.set_block([-3, 0, 2], "base:vault_term");
    rig.beats(10);
    rig.empty_hand();
    rig.use_block([-3, 0, 2]);
    rig.until("说出没接上的原因", |r| {
        r.notices.iter().any(|n| n.contains("没接上库网"))
    });
}
