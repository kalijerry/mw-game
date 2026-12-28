//! 终端里下单：存料、看计划、开始、做完入网；中途撤单不丢料。

use super::patterns::load_stick_card;
use super::rig::*;
use mw_network::authority::RemoteOrder;
use mw_play::OrderState;
use mw_ui::{OrderPage, Screen};

/// 够下一张 100 根的单，撤单时才有还没开的批次。
pub(super) const PLANKS: u64 = 64;

/// 插盘、装好木棍卡，在终端窗口里把一组木板点进网络。
pub(super) fn stocked() -> Rig {
    let mut rig = Rig::open();
    rig.build();
    rig.hold("vault_disk_1", 1);
    rig.use_block(RACK);
    rig.until("盘离手", |r| r.count("vault_disk_1") == 0);
    load_stick_card(&mut rig);
    rig.close_window();
    rig.hold("plank", PLANKS as u32);
    open_terminal(&mut rig);
    let held = rig.vui.ui.with_survival(|s| s.inv.selected);
    let screen = vault(&rig);
    let (bag, grid) = (screen.bag_rect(held).unwrap(), screen.grid_rect());
    rig.click(bag);
    rig.click(grid);
    rig.until("木板存进去", |r| r.count("plank") == 0);
    rig.beats(5);
    assert_eq!(rig.stored("plank"), PLANKS);
    rig.close_window();
    rig
}

pub(super) fn open_terminal(rig: &mut Rig) {
    rig.use_block(TERM);
    rig.until("开终端", |r| {
        matches!(r.vui.ui.ui.screen, Screen::Vault(_))
    });
}

fn vault(rig: &Rig) -> &mw_ui::VaultScreen {
    match &rig.vui.ui.ui.screen {
        Screen::Vault(s) => s,
        _ => panic!("终端窗口没开"),
    }
}

fn order(rig: &mut Rig) -> &mut mw_ui::OrderScreen {
    rig.vui.ui.ui.order_screen().expect("下单窗口没开")
}

/// 终端里搜出木棍点它那一格，数量页（默认 1 根，可点“加一百”）确认，计划页开始；停在订单列表。
fn order_sticks(rig: &mut Rig, plus_hundred: bool) {
    open_terminal(rig);
    let stick = rig.game.items().id("stick").unwrap();
    let name = mw_play::i18n::item_def_name(rig.game.items().get(stick));
    let search = vault(rig).search_rect();
    rig.click(search);
    rig.type_text(&name);
    rig.beats(5);
    // 网络里没有存货、能做的物品列在网格里，点一下就是下单。
    let cell = vault(rig).cell_rect(0);
    rig.click(cell);
    assert!(
        matches!(rig.vui.ui.ui.screen, Screen::Order(_)),
        "没进下单窗口"
    );
    if plus_hundred {
        let step = order(rig).step_rect(6);
        rig.click(step);
    }
    let confirm = order(rig).confirm_rect();
    rig.click(confirm);
    rig.until("计划算好", |r| {
        matches!(order(r).page(), OrderPage::Plan { ready: true, .. })
    });
    assert!(rig.server_view(TERM).orders.is_empty(), "看计划还不开工");
    let confirm = order(rig).confirm_rect();
    rig.click(confirm);
    rig.until(
        "订单出现",
        |r| matches!(order(r).page(), OrderPage::Jobs(lines) if !lines.is_empty()),
    );
    assert_eq!(rig.server_view(TERM).orders[0].item, "stick");
}

/// 推着服务端走，直到订单到了想要的样子。
fn finish(rig: &mut Rig, what: &str, done: impl Fn(&[RemoteOrder]) -> bool) {
    for _ in 0..60 {
        if done(&rig.server_view(TERM).orders) {
            return;
        }
        rig.beats(10);
    }
    panic!("{what}没等到：{:?}", rig.server_view(TERM).orders);
}

#[test]
fn clicks_order_in_the_terminal_and_the_product_lands_in_the_network() {
    let mut rig = stocked();
    order_sticks(&mut rig, false);
    assert!(rig.stored("plank") < PLANKS, "开工时扣料");
    finish(&mut rig, "订单做完", |orders| {
        orders.iter().all(|o| o.done >= o.total)
    });
    let made = rig.stored("stick");
    assert!(made >= 1, "成品入网");
    assert_eq!(PLANKS - rig.stored("plank"), made / 2, "两块木板出四根木棍");
}

#[test]
fn clicks_cancel_an_order_and_lose_nothing() {
    let mut rig = stocked();
    order_sticks(&mut rig, true);
    let cancel = order(&mut rig).cancel_rect(0);
    rig.click(cancel);
    // 撤单不开新批次；已经进机器的那批照常做完入网，其余退料。
    finish(&mut rig, "订单撤掉", |orders| {
        orders.iter().all(|o| o.state == OrderState::Cancelled)
    });
    let (planks, sticks) = (rig.stored("plank"), rig.stored("stick"));
    assert_eq!(planks + sticks / 2, PLANKS, "两块木板出四根，一块不少");
    assert!(sticks < 100, "撤了单就不该把一百根都做出来：{sticks}");
}
