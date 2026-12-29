//! 窗口提交的测试。

use super::*;
use crate::test_world;
use mw_items::ItemStack;
use mw_play::{Action, ContainerOp, InvOp};
use mw_ui::slot_ops::{SlotOp, KIND_CLICK, KIND_OTHER, KIND_QUICK};
use mw_ui::slots::Region;
use mw_world::Coord;

/// 联机局里脚边的一格。
fn beside(g: &VoxelGame) -> BlockPos {
    let feet = g.player().body.pos;
    BlockPos::new(feet.x as Coord + 2, feet.y as Coord, feet.z as Coord)
}

/// 联机局，脚边是一个内容已到的空箱子。
fn remote_chest() -> (VoxelGame, VoxelUi, BlockPos) {
    let mut g = test_world::standing();
    let at = beside(&g);
    test_world::place_chest(&mut g, at);
    let vui = VoxelUi::new(&g).unwrap();
    (g, vui, at)
}

/// 箱子或熔炉上的一次格子操作对应的动作。
fn container(at: BlockPos, kind: u8, slot: u16, count: u32) -> Action {
    Action::Container {
        pos: [at.x, at.y, at.z],
        op: ContainerOp { kind, slot, count },
    }
}

pub(super) fn dirt(vui: &VoxelUi, n: u32) -> ItemStack {
    ItemStack::new(vui.ui.items().id("dirt").unwrap(), n)
}

pub(super) fn push_op(vui: &mut VoxelUi, op: SlotOp) {
    match &mut vui.ui.ui.screen {
        mw_ui::Screen::Machine(s) => s.panel.ops.push(op),
        mw_ui::Screen::Inventory(s) => s.panel.ops.push(op),
        mw_ui::Screen::Creative(s) => s.ops.push(op),
        _ => {}
    }
}

pub(super) fn click(region: Region, kind: u8) -> SlotOp {
    SlotOp {
        region,
        kind,
        slot: 0,
        slot2: 0,
        button: 0,
        count: 0,
    }
}

/// 模拟界面的预测：箱格 0 的整堆拿到光标，并记一条左键点选。
fn predict_pick_up(g: &mut VoxelGame, vui: &mut VoxelUi, at: BlockPos, stack: ItemStack) {
    g.chest_at(at).unwrap().write().unwrap().set_slot(0, None);
    vui.ui.with_survival(|s| s.inv.cursor.0 = Some(stack));
    push_op(vui, click(Region::Machine, KIND_CLICK));
}

#[test]
fn a_clean_chest_click_is_undone_and_staged_as_an_action() {
    let (mut g, mut vui, at) = remote_chest();
    let stack = dirt(&vui, 8);
    g.chest_at(at)
        .unwrap()
        .write()
        .unwrap()
        .set_slot(0, Some(stack));
    vui.open_chest(&mut g, at);
    vui.snapshot_window(&mut g);
    predict_pick_up(&mut g, &mut vui, at, stack);
    vui.stage_window_ops(&mut g);
    let slot = |g: &mut VoxelGame| g.chest_at(at).unwrap().read().unwrap().slots()[0];
    assert_eq!(slot(&mut g), Some(stack), "预测被撤销，箱子回到原样");
    assert_eq!(vui.ui.player().cursor.0, None);
    // 箱格左键点选的种类编号是 2，件数不带。
    assert_eq!(vui.local.staged, [container(at, 2, 0, 0)]);
}

#[test]
fn quick_moving_a_slot_into_the_chest_goes_through_the_container_domain() {
    let (mut g, mut vui, at) = remote_chest();
    let stack = dirt(&vui, 8);
    vui.ui.with_survival(|s| s.inv.inv.set(3, Some(stack)));
    vui.open_chest(&mut g, at);
    vui.snapshot_window(&mut g);
    // 界面的预测：背包格 3 清空，整堆进了箱格 0。
    vui.ui.with_survival(|s| s.inv.inv.set(3, None));
    g.chest_at(at)
        .unwrap()
        .write()
        .unwrap()
        .set_slot(0, Some(stack));
    let mut op = click(Region::Player, KIND_QUICK);
    (op.slot, op.count) = (3, 8);
    push_op(&mut vui, op);
    vui.stage_window_ops(&mut g);
    // 整格移进箱子的种类编号是 5，槽号是主背包格。
    assert_eq!(
        vui.local.staged,
        [container(at, 5, 3, 8)],
        "只动了主格和箱格，预测被撤销"
    );
    assert_eq!(g.chest_at(at).unwrap().read().unwrap().slots()[0], None);
    assert_eq!(vui.ui.player().inv.get(3), Some(stack));
}

#[test]
fn an_untranslatable_operation_keeps_the_prediction() {
    let (mut g, mut vui, at) = remote_chest();
    let stack = dirt(&vui, 8);
    g.chest_at(at)
        .unwrap()
        .write()
        .unwrap()
        .set_slot(0, Some(stack));
    vui.open_chest(&mut g, at);
    vui.snapshot_window(&mut g);
    predict_pick_up(&mut g, &mut vui, at, stack);
    push_op(&mut vui, click(Region::Player, KIND_OTHER));
    vui.stage_window_ops(&mut g);
    assert!(vui.local.staged.is_empty());
    assert_eq!(vui.ui.player().cursor.0, Some(stack), "预测原样保留");
    assert_eq!(g.chest_at(at).unwrap().read().unwrap().slots()[0], None);
}

#[test]
fn a_prediction_that_touched_other_fields_keeps_the_prediction() {
    let (mut g, mut vui, at) = remote_chest();
    let stack = dirt(&vui, 8);
    g.chest_at(at)
        .unwrap()
        .write()
        .unwrap()
        .set_slot(0, Some(stack));
    vui.open_chest(&mut g, at);
    vui.snapshot_window(&mut g);
    predict_pick_up(&mut g, &mut vui, at, stack);
    vui.ui.with_survival(|s| s.inv.selected = 5);
    vui.stage_window_ops(&mut g);
    assert!(vui.local.staged.is_empty());
    assert_eq!(vui.ui.player().selected, 5);
}

#[test]
fn a_main_grid_click_in_the_inventory_window_becomes_an_action_too() {
    let mut g = test_world::standing();
    let mut vui = VoxelUi::new(&g).unwrap();
    let stack = dirt(&vui, 5);
    vui.ui.with_survival(|s| s.inv.inv.set(3, Some(stack)));
    vui.ui.ui.open_inventory(false);
    vui.snapshot_window(&mut g);
    // 预测：左键点第 3 格，整堆拿到光标。
    vui.ui.with_survival(|s| {
        s.inv.inv.set(3, None);
        s.inv.cursor.0 = Some(stack);
    });
    let mut op = click(Region::Player, KIND_CLICK);
    op.slot = 3;
    push_op(&mut vui, op);
    vui.stage_window_ops(&mut g);
    assert_eq!(vui.ui.player().inv.get(3), Some(stack), "预测被撤销");
    let click = Action::Inv(InvOp {
        kind: 0,
        slot: 3,
        slot2: 0,
        button: 0,
    });
    assert_eq!(vui.local.staged, [click]);
}

#[test]
fn a_fuel_click_in_the_furnace_window_goes_through_the_container_domain() {
    let mut g = test_world::standing();
    let at = beside(&g);
    test_world::place_furnace(&mut g, at);
    let mut vui = VoxelUi::new(&g).unwrap();
    let coal = ItemStack::new(vui.ui.items().id("coal").unwrap(), 4);
    vui.ui.with_survival(|s| s.inv.cursor.0 = Some(coal));
    vui.open_furnace(&mut g, at);
    vui.snapshot_window(&mut g);
    // 预测：左键点燃料格（2 号），光标上的煤放进去。
    g.furnace_at(at)
        .unwrap()
        .write()
        .unwrap()
        .set_slot(2, Some(coal), 64);
    vui.ui.with_survival(|s| s.inv.cursor.0 = None);
    let mut op = click(Region::Machine, KIND_CLICK);
    op.slot = 2;
    push_op(&mut vui, op);
    vui.stage_window_ops(&mut g);
    let fuel = |g: &mut VoxelGame| g.furnace_at(at).unwrap().read().unwrap().fuel;
    assert_eq!(fuel(&mut g), None, "预测被撤销");
    assert_eq!(vui.ui.player().cursor.0, Some(coal));
    assert_eq!(vui.local.staged, [container(at, 2, 2, 0)]);
}

#[test]
fn online_fill_and_chain_leave_container_selection_to_the_server() {
    let (g, mut vui, _at) = remote_chest();
    vui.local.online = true;
    vui.queue_fill_recipe(&g, "plank".into(), 2, mw_items::fill_plan::FillMode::Once);
    vui.queue_chain_craft(
        &g,
        mw_items::craft_plan::ChainCraftSpec {
            dim: 2,
            steps: vec![mw_items::craft_plan::ChainStepSpec {
                recipe_id: "plank".into(),
                runs: 1,
            }],
            containers: vec![[1, 2, 3]],
            reuse_held: true,
        },
    );
    assert_eq!(vui.local.refill.len(), 2);
    assert!(matches!(
        &vui.local.refill[0],
        Action::FillGrid { containers, .. } if containers.is_empty()
    ));
    assert!(matches!(
        &vui.local.refill[1],
        Action::ChainCraft(spec) if spec.containers.is_empty()
    ));
}
