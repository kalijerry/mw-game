//! 统一背包界面回归测试：生存与创造共享同一份 `PlayerInv`，
//! 创造取物页关闭清光标同步 `PALETTE_TRASH`，快捷栏右键复用 `mw_items::transfer::click_right`。

use mw_items::{ItemStack, PlayerInv};
use mw_ui::slot_ops::{KIND_PALETTE, PALETTE_TRASH};
use mw_ui::{Button, Data, Screen, Settings, Ui, UiEvent};
mod common;
use common::*;

fn screen(ui: &mut Ui) -> &mut mw_ui::creative_screen::CreativeScreen {
    let Screen::Creative(s) = &mut ui.screen else {
        panic!("没有打开创造物品栏")
    };
    s
}

#[test]
fn unified_inventory_persists_across_mode_switch_and_palette_close_syncs_trash() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let stone = w.items.id("stone").unwrap();
    let dirt = w.items.id("dirt").unwrap();
    let mut p = PlayerInv::new();
    p.inv.set(2, Some(ItemStack::new(stone, 7)));
    p.inv.set(14, Some(ItemStack::new(dirt, 11)));
    p.off.set(0, Some(ItemStack::new(stone, 2)));
    p.select(2);

    // 切到创造：背包内容与位置保持不变。
    let mut ui = Ui::new(SIZE, Settings::default());
    ui.set_creative(true);
    ui.event(&UiEvent::Key(mw_ui::Key::Inventory), &d, &mut p, None);
    assert_eq!(p.inv.get(2), Some(ItemStack::new(stone, 7)));
    assert_eq!(p.inv.get(14), Some(ItemStack::new(dirt, 11)));
    assert_eq!(p.off.get(0), Some(ItemStack::new(stone, 2)));
    assert_eq!(p.selected, 2);

    // 创造取物页 Shift+左键拿一整组新物品，左键拿上光标后按 Esc 关闭应同步 PALETTE_TRASH。
    let first = screen(&mut ui).shown()[0];
    let cell = screen(&mut ui).result_cell(0).unwrap();
    goto(&mut ui, &d, &mut p, cell);
    press(&mut ui, &d, &mut p, Button::Left, true);
    press(&mut ui, &d, &mut p, Button::Left, false);
    assert!(p.cursor.0.is_some());
    // 快捷栏右键放一件（复用 mw_items::transfer::click_right，不一次合并整组）。
    let hot = screen(&mut ui).hotbar_cell(2);
    if p.cursor.0.is_some_and(|c| c.item == stone) {
        goto(&mut ui, &d, &mut p, hot);
        press(&mut ui, &d, &mut p, Button::Right, false);
        assert_eq!(p.inv.get(2).map(|s| s.count), Some(8));
    }
    let _ = ui.take_slot_ops();
    let acts = ui.event(&UiEvent::Key(mw_ui::Key::Escape), &d, &mut p, None);
    assert!(acts.contains(&mw_ui::UiAction::Closed));
    assert!(p.cursor.0.is_none());
    let close_ops = ui.take_slot_ops();
    assert_eq!(
        close_ops.last().map(|o| (o.kind, o.button)),
        Some((KIND_PALETTE, PALETTE_TRASH)),
        "关闭创造取物页清掉光标时必须同步垃圾格操作"
    );

    // 切回生存：原物品位置不变且新取物品保留。
    ui.set_creative(false);
    ui.event(&UiEvent::Key(mw_ui::Key::Inventory), &d, &mut p, None);
    assert!(matches!(ui.screen, Screen::Inventory(_)));
    assert_eq!(p.inv.get(14), Some(ItemStack::new(dirt, 11)));
    assert_eq!(p.off.get(0), Some(ItemStack::new(stone, 2)));
    assert_eq!(p.selected, 2);
    assert!(p.inv.count(first) >= w.items.max_stack(first));
}
