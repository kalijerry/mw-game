//! 手提篮窗口的单机打开、存取、防嵌套、存档与联机命令翻译测试。

use super::*;
use mw_items::save::{player_from_json, player_to_json};
use mw_items::ItemStack;
use mw_play::basket::{read_basket, write_basket, BASKET, BASKET_SLOTS, BASKET_SYSTEM};
use mw_play::RemoteCmd;
use mw_ui::slot_ops::{SlotOp, KIND_CLICK, KIND_PLACE, KIND_QUICK};
use mw_ui::slots::Region;

#[test]
fn basket_opens_from_hand_persists_in_player_save_and_translates_online_ops() {
    let dir = tempfile::tempdir().unwrap();
    let mut b = bench(dir.path());
    let mut vui = VoxelUi::new(&b.game).unwrap();
    let (basket_id, seed_id, bread_id, stone_id) = {
        let items = vui.ui.items();
        (
            items.id(BASKET).unwrap(),
            items.id("seed_wheat").unwrap(),
            items.id("bread").unwrap(),
            items.id("stone").unwrap(),
        )
    };
    let mut slots = vec![None; BASKET_SLOTS];
    slots[0] = Some(ItemStack::new(seed_id, 9));
    let filled = write_basket(vui.ui.items(), ItemStack::new(basket_id, 1), &slots).unwrap();

    vui.ui.with_survival(|s| {
        s.inv.inv.set(0, Some(filled));
        s.inv.inv.set(1, Some(ItemStack::new(bread_id, 4)));
        s.inv.inv.set(2, Some(ItemStack::new(stone_id, 8)));
        s.inv.inv.set(3, Some(ItemStack::new(basket_id, 1)));
    });

    // 右键手持手提篮开窗。
    vui.frame(
        &mut b.game,
        &FrameInput {
            slot_key: Some(0),
            use_pressed: true,
            ..Default::default()
        },
        0.016,
    );
    assert_eq!(vui.open_basket_slot(), Some(0));
    assert!(vui.take_actions().contains(&UiAction::Opened));

    // 玩家存档往返保留手提篮里的种子。
    let saved = player_to_json(vui.ui.items(), vui.ui.player());
    let loaded = player_from_json(vui.ui.items(), &saved).unwrap();
    let got = read_basket(vui.ui.items(), loaded.inv.get(0).unwrap()).unwrap();
    assert_eq!(got[0], Some(ItemStack::new(seed_id, 9)));

    // 联机格子操作翻成 farm_basket 意图命令；跳过打开中的篮子自身槽位。
    let ops = [
        SlotOp {
            region: Region::Machine,
            slot: 0,
            slot2: 0,
            button: 0,
            count: 0,
            kind: KIND_CLICK,
        },
        SlotOp {
            region: Region::Machine,
            slot: 1,
            slot2: 0,
            button: 1,
            count: 0,
            kind: KIND_CLICK,
        },
        SlotOp {
            region: Region::Machine,
            slot: 2,
            slot2: 0,
            button: 0,
            count: 3,
            kind: KIND_PLACE,
        },
        SlotOp {
            region: Region::Machine,
            slot: 3,
            slot2: 0,
            button: 0,
            count: 4,
            kind: KIND_QUICK,
        },
        SlotOp {
            region: Region::Player,
            slot: 1,
            slot2: 0,
            button: 0,
            count: 4,
            kind: KIND_QUICK,
        },
        SlotOp {
            region: Region::Player,
            slot: 0,
            slot2: 0,
            button: 0,
            count: 1,
            kind: KIND_QUICK,
        },
    ];
    let cmds = vui.translate_basket_ops(0, &ops, [0, 0]);
    let intent = |verb: &str, arg: &str| RemoteCmd::Intent {
        system: BASKET_SYSTEM.into(),
        verb: verb.into(),
        arg: arg.into(),
    };
    assert_eq!(
        cmds,
        vec![
            intent("left", "0 0"),
            intent("right", "0 1"),
            intent("place", "0 2 3"),
            intent("take", "0 3"),
            intent("put", "0 1"),
        ]
    );
}

#[test]
fn basket_finish_error_rolls_back_player_inventory_without_losing_items() {
    let dir = tempfile::tempdir().unwrap();
    let b = bench(dir.path());
    let mut vui = VoxelUi::new(&b.game).unwrap();
    let (basket_stack, huge_seed) = {
        let items = vui.ui.items();
        let basket = ItemStack::new(items.id(BASKET).unwrap(), 1);
        let seed = ItemStack::new(items.id("seed_wheat").unwrap(), 1);
        // 超过 MAX_BASKET_BYTES（16 KiB），模拟 write_basket 失败。
        let huge = items.with_entry(seed, "farm.traits", Some(vec![7u8; 20 * 1024]));
        (basket, huge)
    };
    vui.ui.with_survival(|s| {
        s.inv.inv.set(0, Some(basket_stack));
        s.inv.cursor.0 = Some(huge_seed);
    });
    let pre = vui.ui.player().clone();
    // 模拟 ui.run_with 已把光标里的超大种子移出到 adapter。
    let adapter =
        crate::voxel_ui::basket::test_adapter_with_slot(vui.ui.items(), basket_stack, 0, huge_seed);
    vui.ui.with_survival(|s| {
        s.inv.cursor.0 = None;
    });
    assert!(!crate::voxel_ui::basket::commit_basket_or_rollback(
        &mut vui.ui,
        adapter,
        0,
        basket_stack,
        pre.clone(),
    ));
    assert_eq!(vui.ui.player(), &pre);
}
