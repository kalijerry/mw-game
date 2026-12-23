//! 窗口提交的测试（续）：锁定、丢出、创造取物、副手。
//! 只核对预测撤销和排出的动作；动作怎么结算由 `mw-actions` 和服务端的测试核对。

use super::tests::{click, dirt, push_op};
use super::*;
use crate::test_world;
use mw_play::{Action, InvOp, FROM_CURSOR};
use mw_ui::slot_ops::{KIND_CLICK, KIND_LOCK, KIND_PALETTE, KIND_THROW};
use mw_ui::slots::Region;

/// 站稳的联机局和它的界面。
fn setup() -> (VoxelGame, VoxelUi) {
    let g = test_world::standing();
    let vui = VoxelUi::new(&g).unwrap();
    (g, vui)
}

/// 背包操作对应的动作。
fn inv(kind: u8, slot: u16, slot2: u16, button: u8) -> Action {
    Action::Inv(InvOp {
        kind,
        slot,
        slot2,
        button,
    })
}

#[test]
fn an_offhand_click_in_the_inventory_window_goes_through_the_action() {
    let (mut g, mut vui) = setup();
    let stack = dirt(&vui, 5);
    vui.ui.with_survival(|s| s.inv.cursor.0 = Some(stack));
    vui.ui.ui.open_inventory(false);
    vui.snapshot_window(&mut g);
    vui.ui.with_survival(|s| {
        s.inv.cursor.0 = None;
        s.inv.off.set(0, Some(stack));
    });
    let mut op = click(Region::Off, KIND_CLICK);
    op.slot = 0;
    push_op(&mut vui, op);
    vui.stage_window_ops(&mut g);
    // 分区点选是种类 4，选区 0 是副手。
    assert_eq!(vui.local.staged, [inv(4, 0, 0, 0)]);
    assert_eq!(vui.ui.player().off.get(0), None, "预测被撤销");
}

#[test]
fn locking_a_slot_goes_through_the_action() {
    let (mut g, mut vui) = setup();
    vui.ui.ui.open_inventory(false);
    vui.snapshot_window(&mut g);
    vui.ui.with_survival(|s| s.inv.toggle_lock(12));
    let mut op = click(Region::Player, KIND_LOCK);
    op.slot = 12;
    push_op(&mut vui, op);
    vui.stage_window_ops(&mut g);
    // 切换锁定是种类 6。
    assert_eq!(vui.local.staged, [inv(6, 12, 0, 0)]);
    assert!(vui.ui.player().locked.is_empty(), "预测被撤销");
}

#[test]
fn dropping_the_cursor_outside_the_panel_goes_through_a_throw_action() {
    let (mut g, mut vui) = setup();
    let stack = dirt(&vui, 5);
    vui.ui.with_survival(|s| s.inv.cursor.0 = Some(stack));
    vui.ui.ui.open_inventory(false);
    vui.snapshot_window(&mut g);
    let aim = g.throw_aim();
    // 界面的预测：光标上丢出 2 件，余 3 件。
    vui.ui
        .with_survival(|s| s.inv.cursor.0 = Some(stack.with_count(3)));
    let mut op = click(Region::Player, KIND_THROW);
    op.count = 2;
    push_op(&mut vui, op);
    vui.stage_window_ops(&mut g);
    let throw = Action::Throw {
        from: FROM_CURSOR,
        count: 2,
        aim,
    };
    assert_eq!(vui.local.staged, [throw]);
    assert_eq!(vui.ui.player().cursor.0, Some(stack), "预测被撤销");
    assert!(
        vui.swallow_drop(stack.with_count(2)),
        "随后的 Drop 事件不再直接丢"
    );
    assert!(!vui.swallow_drop(stack.with_count(2)), "只销一次");
}

#[test]
fn a_creative_palette_click_goes_through_the_palette_action() {
    let (mut g, mut vui) = setup();
    assert!(vui.ui.set_mode(crate::survival::Mode::Creative));
    vui.ui.ui.set_creative(true);
    vui.ui.ui.open_inventory(false);
    assert!(vui.ui.window_open(), "创造物品栏也是窗口");
    vui.snapshot_window(&mut g);
    let id = vui.ui.items().id("dirt").unwrap();
    let full = ItemStack::new(id, vui.ui.items().max_stack(id));
    vui.ui.with_survival(|s| s.inv.cursor.0 = Some(full));
    let mut op = click(Region::Player, KIND_PALETTE);
    (op.slot, op.slot2) = ((id.0 & 0xffff) as u16, (id.0 >> 16) as u16);
    push_op(&mut vui, op);
    vui.stage_window_ops(&mut g);
    let take = Action::Palette {
        item: id.0,
        button: 0,
    };
    assert_eq!(vui.local.staged, [take]);
    assert_eq!(vui.ui.player().cursor.0, None, "预测被撤销");
}

#[test]
fn equipping_a_strap_goes_through_the_action() {
    let (mut g, mut vui) = setup();
    let strap = ItemStack::new(vui.ui.items().id("strap").unwrap(), 1);
    vui.ui.with_survival(|s| s.inv.cursor.0 = Some(strap));
    vui.ui.ui.open_inventory(false);
    vui.snapshot_window(&mut g);
    let base = vui.ui.player().inv.len();
    // 预测：背带落进升级槽，主背包随之扩容。
    vui.ui.with_survival(|s| {
        s.inv.cursor.0 = None;
        s.inv.upgrades.set(0, Some(strap));
        s.inv.sync(s.items);
    });
    let mut op = click(Region::Upgrade, KIND_CLICK);
    op.slot = 0;
    push_op(&mut vui, op);
    vui.stage_window_ops(&mut g);
    // 分区点选是种类 4，选区 2 是升级槽。
    assert_eq!(vui.local.staged, [inv(4, 0, 2, 0)]);
    assert_eq!(vui.ui.player().inv.len(), base, "预测被撤销");
}

#[test]
fn taking_a_crafting_result_goes_through_the_craft_action() {
    let (mut g, mut vui) = setup();
    let id = |k: &str| vui.ui.items().id(k).unwrap();
    let (log, plank) = (id("log"), id("plank"));
    vui.ui
        .with_survival(|s| s.inv.grid.set(0, Some(ItemStack::new(log, 2))));
    vui.ui.ui.open_inventory(false);
    vui.snapshot_window(&mut g);
    // 预测：一份成品放到光标，格里少一块。
    vui.ui.with_survival(|s| {
        s.inv.grid.set(0, Some(ItemStack::new(log, 1)));
        s.inv.cursor.0 = Some(ItemStack::new(plank, 4));
    });
    let mut op = click(Region::Result, mw_ui::slot_ops::KIND_CRAFT);
    op.slot2 = 2;
    push_op(&mut vui, op);
    vui.stage_window_ops(&mut g);
    assert_eq!(vui.local.staged, [Action::Craft { dim: 2, mode: 0 }]);
    assert_eq!(vui.ui.player().cursor.0, None, "预测被撤销");
    assert_eq!(vui.ui.player().grid.get(0), Some(ItemStack::new(log, 2)));
}

#[test]
fn closing_the_window_returns_the_grid_through_grid_clear() {
    let (mut g, mut vui) = setup();
    let log = vui.ui.items().id("log").unwrap();
    let stack = ItemStack::new(log, 3);
    vui.ui.with_survival(|s| s.inv.grid.set(1, Some(stack)));
    vui.ui.ui.open_inventory(false);
    vui.snapshot_window(&mut g);
    // 预测：关窗时格里的物品直接回到背包。
    vui.ui.with_survival(|s| {
        s.inv.grid.set(1, None);
        s.inv.give(s.items, stack);
    });
    let mut op = click(Region::Grid, mw_ui::slot_ops::KIND_GRID_CLEAR);
    op.slot = 0;
    push_op(&mut vui, op);
    vui.stage_window_ops(&mut g);
    // 合成格退回背包是种类 7。
    assert_eq!(vui.local.staged, [inv(7, 0, 0, 0)]);
    assert!(vui.swallow_drop(stack), "放不下的直接丢出被压下");
    assert_eq!(vui.ui.player().grid.get(1), Some(stack), "预测被撤销");
}

#[test]
fn a_drag_over_scattered_cells_goes_through_place_actions() {
    let (mut g, mut vui) = setup();
    let stack = dirt(&vui, 6);
    vui.ui.with_survival(|s| s.inv.cursor.0 = Some(stack));
    vui.ui.ui.open_inventory(false);
    vui.snapshot_window(&mut g);
    vui.ui.with_survival(|s| {
        s.inv.cursor.0 = None;
        s.inv.inv.set(10, Some(stack.with_count(3)));
        s.inv.inv.set(14, Some(stack.with_count(3)));
    });
    for slot in [10, 14] {
        let mut op = click(Region::Player, mw_ui::slot_ops::KIND_PLACE);
        (op.slot, op.count) = (slot, 3);
        push_op(&mut vui, op);
    }
    vui.stage_window_ops(&mut g);
    // 放下是种类 8，选区 5 是主背包，末位是件数。
    assert_eq!(vui.local.staged, [inv(8, 10, 5, 3), inv(8, 14, 5, 3)]);
    assert_eq!(vui.ui.player().inv.get(10), None, "预测被撤销");
}
