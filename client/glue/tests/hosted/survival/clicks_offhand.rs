//! 主副手互换键（原单机规则：两叠互换并随存档保存），互换后服务端背包应一致。
use crate::{right_click, view, world, World};
use mw_items::ItemStack;
use mw_net_glue::{translate_each, window_cmd, Stepper, Window};
use mw_ui::{Data, Key, Settings, Ui, UiEvent};

/// 在游戏画面上按互换键：走界面的按键处理，再照桌面端把界面记下的操作发出去。
fn press_swap(b: &mut Stepper) {
    let (items, recipes) = b.game.shared_catalog();
    let data = Data {
        items: &items,
        recipes: &recipes,
    };
    let mut ui = Ui::new((640.0, 360.0), Settings::default());
    ui.event(&UiEvent::Key(Key::SwapHands), &data, &mut b.inv, None);
    let aim = b.game.throw_aim();
    for action in translate_each(&ui.take_slot_ops(), Window::Inventory) {
        let cmd = window_cmd(action, aim).expect("窗口操作是命令");
        b.net.command(cmd).expect("发出");
    }
    b.settle().unwrap();
}

fn stack(b: &Stepper, key: &str, n: u32) -> Option<ItemStack> {
    Some(ItemStack::new(b.items.id(key).expect(key), n))
}

/// 让服务端下发一份新背包，盖掉客户端本机的样子。
fn refresh(b: &mut Stepper) {
    let want = b.count("stick") + 1;
    b.command("/give stick 1".into(), |b| b.count("stick") >= want)
        .unwrap();
    b.beats(5).unwrap();
}

#[test]
fn swapped_hands_survive_a_server_update_and_a_reopen() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(2026);
    // 泥土经背包界面放进副手，手里换成石头。
    b.hold("dirt", 3).unwrap();
    press_swap(&mut b);
    b.hold("stone", 5).unwrap();
    let (dirt, stone) = (stack(&b, "dirt", 3), stack(&b, "stone", 5));
    assert_eq!(b.inv.off_held(), dirt, "第一次互换：泥土在副手");
    assert_eq!(b.inv.held(), stone);

    press_swap(&mut b);
    assert_eq!((b.inv.held(), b.inv.off_held()), (dirt, stone));
    refresh(&mut b);
    assert_eq!(
        (b.inv.held(), b.inv.off_held()),
        (dirt, stone),
        "服务端的背包也换过了"
    );

    b.close(&dir).unwrap();
    let mut b = Stepper::open(&dir, view()).unwrap();
    b.until("背包到了", |b| b.net.inventories > 0).unwrap();
    assert_eq!((b.inv.held(), b.inv.off_held()), (dirt, stone), "重开后");
}

#[test]
fn a_block_swapped_to_the_off_hand_is_placed_from_there() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.hold("dirt", 3).unwrap();
    press_swap(b);
    assert!(b.inv.held().is_none());
    let above = b.at(0, 0, -2);
    b.aim([0.5, 0.0, -1.5]);
    right_click(b, above);
    assert_eq!(b.game.block(above), Some(b.block_id("base:dirt")));
    b.beats(5).unwrap();
    assert!(b.inv.held().is_none(), "主手仍是空的：{:?}", b.inv.held());
    assert_eq!(b.inv.off_held(), stack(b, "dirt", 2));
}
